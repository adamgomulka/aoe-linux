//! Clay & Crown: an original real-time strategy game for Linux and macOS.

mod audio;
mod client;
mod net;
mod render;
mod scene;
mod shell;
#[cfg(test)]
mod tests;

const USAGE: &str = "Clay & Crown, an original real-time strategy game

Usage: clay-and-crown [options]
       clay-and-crown bench [width height [percent]]
                                             time a large battle without a window, with the
                                             land drawn at that part of the resolution
       clay-and-crown sound FILE.wav         write every effect and a minute of music

Options:
  --window      start in a window
  --no-rt       do not use ray tracing hardware
  --rt          trace rays in the benchmark, on a Mac too
  --software    use the processor instead of a graphics card (slow)
  --mute        no sound
  --help        show this text";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    if flag("--help") || flag("-h") {
        println!("{USAGE}");
        return;
    }
    let words: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    if let Some(bad) = args.iter().find(|a| a.starts_with("--") && !["--window", "--no-rt", "--rt", "--software", "--mute"].contains(&a.as_str())) {
        eprintln!("unknown option {bad}\n\n{USAGE}");
        std::process::exit(2);
    }
    let opt = shell::Options { window: flag("--window"), rt: !flag("--no-rt"), traced: flag("--rt"), software: flag("--software"), mute: flag("--mute") };
    let r = match words.first().map(|w| w.as_str()) {
        None => shell::play(opt),
        Some("bench") => {
            let n = |i: usize, d: u32| words.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
            shell::bench(opt, n(1, 3840), n(2, 2160), words.get(3).and_then(|v| v.parse().ok()))
        }
        Some("sound") => match words.get(1) {
            Some(p) => std::fs::write(p, audio::wav(&audio::Audio::demo(60.0))).map_err(|e| format!("{p}: {e}")),
            None => Err("sound needs a file name".into()),
        },
        Some(w) => Err(format!("unknown command {w}\n\n{USAGE}")),
    };
    if let Err(e) = r {
        eprintln!("clay-and-crown: {e}");
        std::process::exit(1);
    }
}
