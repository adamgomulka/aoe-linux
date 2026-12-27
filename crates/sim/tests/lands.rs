//! The same seed gives the same land on every machine and system.

use cc_sim::math::{cos, sin};
use cc_sim::*;

fn print(m: &Map) -> u64 {
    world::seal(&postcard::to_allocvec(m).unwrap())
}

/// Written down on a Mac with an M1. If a land is changed on purpose, write down the new number;
/// if this fails on one machine only, a land there depends on more than its seed.
#[test]
fn lands_are_the_same_everywhere() {
    let kinds = MapKind::ALL.map(|k| {
        let each: Vec<u8> = [(96, 2), (128, 4), (176, 6)].into_iter()
            .flat_map(|(n, p)| (0..12).map(move |seed| map::generate(k, n, p, seed * 7919 + 5)))
            .flat_map(|m| print(&m).to_le_bytes()).collect();
        world::seal(&each)
    });
    let tales = Tale::ALL.map(|t| print(&World::tell(t, Difficulty::Steady).map));
    assert_eq!(kinds, [0xdc228866f5ce375e, 0x7ec5a1c95360b7ef, 0xfa071fd8c8287e5a, 0x0209472905f6b7b5, 0x5776396558dc62be, 0x0a3a1e2409ef356e], "found {kinds:#x?}");
    assert_eq!(tales, [
        0x39741799a7a62476, 0x5bf80fe465fd05b5, 0xe9ca0e6f1c99e3da, 0xd6f0a1df60b57cb7, 0x7b0e0012b29f1e37, 0x15807c05336b4889, 0xcff7d730d9849ce3, 0x34c0a3577b653304,
    ], "found {tales:#x?}");
}

#[test]
fn sines_are_true() {
    let mut worst = 0;
    for i in -40_000..=40_000 {
        let x = i as f32 * 0.001;
        for (is, want) in [(sin(x), (x as f64).sin()), (cos(x), (x as f64).cos())] {
            assert!((is as f64 - want).abs() < 6e-8, "at {x}: {is} for {want}");
            worst += (is != want as f32) as i32;
        }
    }
    assert!(worst < 8, "{worst} of 160000 are not the nearest number");
    assert_eq!((sin(0.0), cos(0.0), sin(f32::MIN_POSITIVE)), (0.0, 1.0, f32::MIN_POSITIVE));
}
