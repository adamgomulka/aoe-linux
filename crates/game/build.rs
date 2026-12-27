//! A fingerprint of the rules, so that only like versions play together: two machines that
//! disagree about any rule would soon disagree about everything.
use std::path::{Path, PathBuf};

fn files(d: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { files(&p, out) } else if p.extension().is_some_and(|x| x == "rs") { out.push(p) }
    }
}

fn main() {
    let mut list = vec![PathBuf::from("src/net.rs")];
    files(Path::new("../sim/src"), &mut list);
    list.sort();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for p in &list {
        println!("cargo:rerun-if-changed={}", p.display());
        for b in std::fs::read(p).unwrap_or_default() {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    println!("cargo:rerun-if-changed=../sim/src");
    println!("cargo:rustc-env=CC_RULES={h}");
}
