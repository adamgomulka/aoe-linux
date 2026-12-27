//! Sound through libasound.

use super::{BLOCK, Mix, RATE};
use std::ffi::{CString, c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::sync::{Arc, Mutex};

/// The thread that plays stops by itself once the mix says so.
pub struct Out;

pub fn open(mix: Arc<Mutex<Mix>>) -> Result<Out, String> {
    let p = Pcm::open()?;
    std::thread::Builder::new().name("audio".into()).spawn(move || p.run(mix)).map(|_| Out).map_err(|e| e.to_string())
}

type WriteFn = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
type RecoverFn = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
struct Pcm {
    _lib: libloading::Library,
    h: *mut c_void,
    write: WriteFn,
    recover: RecoverFn,
}
// SAFETY: the handle is used by exactly one thread after construction.
unsafe impl Send for Pcm {}

impl Pcm {
    fn open() -> Result<Pcm, String> {
        // SAFETY: signatures match alsa-lib's stable C ABI (pcm.h), and the library is
        // kept loaded for as long as its function pointers are used.
        unsafe {
            let lib = libloading::Library::new("libasound.so.2").map_err(|e| e.to_string())?;
            let open: libloading::Symbol<unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int> = lib.get(b"snd_pcm_open").map_err(|e| e.to_string())?;
            let set: libloading::Symbol<unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int> = lib.get(b"snd_pcm_set_params").map_err(|e| e.to_string())?;
            let write: WriteFn = *lib.get(b"snd_pcm_writei").map_err(|e| e.to_string())?;
            let recover: RecoverFn = *lib.get(b"snd_pcm_recover").map_err(|e| e.to_string())?;
            let mut h = std::ptr::null_mut();
            let name = CString::new("default").unwrap();
            let r = open(&mut h, name.as_ptr(), 0, 0);
            if r < 0 {
                return Err(format!("no output device (alsa {r})"));
            }
            // S16_LE, interleaved, stereo, resampling allowed, 60 ms of buffer.
            let r = set(h, 2, 3, 2, RATE as c_uint, 1, 60_000);
            if r < 0 {
                return Err(format!("output format refused (alsa {r})"));
            }
            Ok(Pcm { _lib: lib, h, write, recover })
        }
    }
    fn run(self, mix: Arc<Mutex<Mix>>) {
        let mut buf = vec![0i16; BLOCK * 2];
        loop {
            {
                let mut m = mix.lock().unwrap();
                if m.stop {
                    return;
                }
                m.fill(&mut buf);
            }
            let mut at = 0;
            while at < BLOCK {
                // SAFETY: `buf` holds BLOCK stereo frames and `at` < BLOCK.
                let n = unsafe { (self.write)(self.h, buf.as_ptr().add(at * 2).cast(), (BLOCK - at) as c_ulong) };
                if n < 0 {
                    // SAFETY: valid handle; `n` is the error writei just returned.
                    if unsafe { (self.recover)(self.h, n as c_int, 1) } < 0 {
                        eprintln!("sound stopped (alsa {n})");
                        return;
                    }
                } else {
                    at += n as usize;
                }
            }
        }
    }
}
