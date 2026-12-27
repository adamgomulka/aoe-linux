//! Sound through an audio queue of macOS. The system turns our samples into whatever the
//! loudspeakers take, and moves over by itself when headphones are plugged in.

use super::{BLOCK, Mix, RATE};
use std::ffi::c_void;
use std::sync::{Arc, Mutex};

/// AudioStreamBasicDescription
#[repr(C)]
struct Format {
    rate: f64,
    id: u32,
    flags: u32,
    packet_bytes: u32,
    packet_frames: u32,
    frame_bytes: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}
/// AudioQueueBuffer
#[repr(C)]
struct Buffer {
    room: u32,
    data: *mut c_void,
    size: u32,
    user: *mut c_void,
    packet_room: u32,
    packets: *mut c_void,
    packet_count: u32,
}
type Queue = *mut c_void;
type Refill = unsafe extern "C" fn(*mut c_void, Queue, *mut Buffer);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(f: *const Format, refill: Refill, user: *mut c_void, run_loop: *const c_void, mode: *const c_void, flags: u32, out: *mut Queue) -> i32;
    fn AudioQueueAllocateBuffer(q: Queue, bytes: u32, out: *mut *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(q: Queue, b: *mut Buffer, packets: u32, desc: *const c_void) -> i32;
    fn AudioQueueStart(q: Queue, when: *const c_void) -> i32;
    fn AudioQueueDispose(q: Queue, now: u8) -> i32;
}

/// Blocks waiting to be played: together 64 ms.
const AHEAD: usize = 3;
const BYTES: usize = BLOCK * 4;

pub struct Out {
    q: Queue,
    mix: *const Mutex<Mix>,
}

impl Drop for Out {
    fn drop(&mut self) {
        // SAFETY: made in `open` and disposed of only here. No refill runs once this returns,
        // so the share of the mix that the queue held can be given back.
        unsafe {
            AudioQueueDispose(self.q, 1);
            drop(Arc::from_raw(self.mix));
        }
    }
}

/// Called by the system, on a thread of its own, whenever a block has been played.
unsafe extern "C" fn refill(user: *mut c_void, q: Queue, b: *mut Buffer) {
    // SAFETY: `user` is the mix that `Out` keeps alive, and `b` one of the blocks allocated in
    // `open`: BYTES long, aligned for any sample, and ours until it is enqueued again.
    unsafe {
        let mix = &*user.cast::<Mutex<Mix>>();
        let out = std::slice::from_raw_parts_mut((*b).data.cast::<i16>(), BLOCK * 2);
        // Nothing may unwind into the system's code.
        let Ok(mut m) = mix.lock() else { return };
        if m.stop {
            return;
        }
        m.fill(out);
        drop(m);
        (*b).size = BYTES as u32;
        AudioQueueEnqueueBuffer(q, b, 0, std::ptr::null());
    }
}

pub fn open(mix: Arc<Mutex<Mix>>) -> Result<Out, String> {
    let ok = |r: i32, what: &str| if r == 0 { Ok(()) } else { Err(format!("{what} (CoreAudio {r})")) };
    // Linear PCM; signed and packed.
    let f = Format { rate: RATE as f64, id: u32::from_be_bytes(*b"lpcm"), flags: 4 | 8, packet_bytes: 4, packet_frames: 1, frame_bytes: 4, channels: 2, bits: 16, reserved: 0 };
    let mix = Arc::into_raw(mix);
    let mut q = std::ptr::null_mut();
    // SAFETY: the types above match AudioQueue.h, and everything passed lives through the call.
    // The mix is kept until `Out` has disposed of the queue.
    unsafe {
        if let Err(e) = ok(AudioQueueNewOutput(&f, refill, mix.cast_mut().cast(), std::ptr::null(), std::ptr::null(), 0, &mut q), "output format refused") {
            drop(Arc::from_raw(mix));
            return Err(e);
        }
        let out = Out { q, mix };
        for _ in 0..AHEAD {
            let mut b = std::ptr::null_mut();
            ok(AudioQueueAllocateBuffer(q, BYTES as u32, &mut b), "no memory for sound")?;
            refill(mix.cast_mut().cast(), q, b);
        }
        ok(AudioQueueStart(q, std::ptr::null()), "no output device")?;
        Ok(out)
    }
}
