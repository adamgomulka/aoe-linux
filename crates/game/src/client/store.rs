//! Settings and saved games on disk.

use super::reel::{REEL_TAG, Reel};
use crate::net::RULES;
use crate::render::world::Shadows;
use cc_sim::{Difficulty, Tale, World};
use cc_sim::world::{SAVE_TAG, seal};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Ends every file that carries a fingerprint of itself.
const SEAL: &[u8; 8] = b"CCSEALED";

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub shadows: Shadows,
    pub samples: u32,
    /// Share of the screen's lines the land is drawn with, or whatever the game thinks best.
    pub detail: Option<f32>,
    pub vsync: bool,
    pub fullscreen: bool,
    pub zoom: f32,
    pub sfx: f32,
    pub song: f32,
    pub edge: bool,
    /// Keep the pointer inside the window during a match.
    pub hold: bool,
    pub scroll: f32,
}
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Slot {
    Quick,
    Auto,
    New,
}
pub struct Saved {
    pub path: PathBuf,
    pub name: String,
    pub age: String,
    pub quick: bool,
    /// Written by another version of the game, which alone can open it.
    pub foreign: bool,
}
pub struct Store {
    config: PathBuf,
    /// Stories won, and how hard each was.
    tales: PathBuf,
    saves: PathBuf,
    /// Matches played to the end.
    shelf: PathBuf,
    /// Pictures of the game.
    album: PathBuf,
    cache: Option<Vec<std::rc::Rc<Saved>>>,
    played: Option<Vec<std::rc::Rc<Saved>>>,
    /// The page of saves shows past matches instead.
    pub past: bool,
}
/// How many matches are kept to be watched again.
const SHELF: usize = 20;

impl Store {
    pub fn new(dir: Option<PathBuf>) -> Store {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into()));
        let xdg = |k: &str, d: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(d)).join("clay-and-crown");
        let (c, s, album) = match dir {
            Some(d) => (d.clone(), d.clone(), d.join("pictures")),
            None if cfg!(target_os = "macos") => {
                let d = home.join("Library/Application Support/Clay & Crown");
                (d.clone(), d, home.join("Pictures/Clay & Crown"))
            }
            None => (xdg("XDG_CONFIG_HOME", ".config"), xdg("XDG_DATA_HOME", ".local/share"), home.join("Pictures/Clay & Crown")),
        };
        Store { config: c.join("settings"), tales: c.join("stories"), saves: s.join("saves"), shelf: s.join("matches"), album, cache: None, played: None, past: false }
    }
    /// Unknown or damaged lines are ignored rather than fatal.
    pub fn settings(&self, rt: bool) -> Settings {
        // A Mac can trace rays, but an M1 takes seven times as long over a frame that way.
        let traced = rt && !cfg!(target_os = "macos");
        let mut s = Settings { shadows: if traced { Shadows::Traced } else { Shadows::Map }, samples: 4, detail: None, vsync: true, fullscreen: true, zoom: 1.0, sfx: 0.7, song: 0.5, edge: true, hold: true, scroll: 0.5 };
        let text = std::fs::read_to_string(&self.config).unwrap_or_default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            let f = v.parse::<f32>().ok().filter(|f| f.is_finite());
            let b = v == "true";
            match k {
                "shadows" => s.shadows = match v { "off" => Shadows::Off, "map" => Shadows::Map, "traced" if rt => Shadows::Traced, _ => s.shadows },
                "antialiasing" => s.samples = if v == "1" { 1 } else { 4 },
                "render_scale" => s.detail = f.map(|f| f.clamp(0.25, 1.0)),
                "vsync" => s.vsync = b,
                "fullscreen" => s.fullscreen = b,
                "edge_scroll" => s.edge = b,
                "hold_pointer" => s.hold = b,
                "interface_scale" => s.zoom = f.unwrap_or(s.zoom).clamp(0.7, 1.4),
                "sound" => s.sfx = f.unwrap_or(s.sfx).clamp(0.0, 1.0),
                "music" => s.song = f.unwrap_or(s.song).clamp(0.0, 1.0),
                "scroll_speed" => s.scroll = f.unwrap_or(s.scroll).clamp(0.0, 1.0),
                _ => {}
            }
        }
        s
    }
    pub fn save_settings(&self, s: &Settings) -> Result<(), String> {
        let sh = match s.shadows { Shadows::Off => "off", Shadows::Map => "map", Shadows::Traced => "traced" };
        let detail = s.detail.map_or("auto".to_string(), |d| format!("{d:.2}"));
        let t = format!(
            "shadows = {sh}\nantialiasing = {}\nrender_scale = {detail}\nvsync = {}\nfullscreen = {}\nedge_scroll = {}\nhold_pointer = {}\ninterface_scale = {:.2}\nsound = {:.2}\nmusic = {:.2}\nscroll_speed = {:.2}\n",
            s.samples, s.vsync, s.fullscreen, s.edge, s.hold, s.zoom, s.sfx, s.song, s.scroll
        );
        put(&self.config, t.as_bytes())
    }
    pub fn save(&mut self, w: &World, me: u8, slot: Slot, reel: Option<&Reel>) -> Result<(), String> {
        self.cache = None;
        let name = match slot {
            Slot::Quick => "Quick save".to_string(),
            Slot::Auto => "Autosave".to_string(),
            Slot::New => {
                fresh(&self.saves, &format!("{}, {} min", title(w, me), w.tick / cc_sim::TPS / 60), "ccsave")
            }
        };
        let p = self.saves.join(format!("{name}.ccsave"));
        if foreign(&p) {
            // Someone may still want to finish that match in the version it came from.
            let aside = (1..).map(|i| self.saves.join(if i == 1 { format!("{name}, earlier version.ccsave") } else { format!("{name}, earlier version ({i}).ccsave") }));
            if let Some(to) = aside.into_iter().find(|t| !t.exists()) {
                std::fs::rename(&p, to).map_err(|e| e.to_string())?;
            }
        }
        put(&p, &sealed(Reel::pack(w, reel)))
    }
    /// Keep a finished match, and let go of the oldest when there are many.
    pub fn shelve(&mut self, w: &World, r: &Reel) -> Result<(), String> {
        self.played = None;
        let how = if r.won == Some(true) { "won" } else { "lost" };
        let name = fresh(&self.shelf, &format!("{}, {how} after {} min", title(w, r.me), w.tick / cc_sim::TPS / 60), "ccmatch");
        put(&self.shelf.join(format!("{name}.ccmatch")), &sealed(r.save()))?;
        for old in self.matches().iter().skip(SHELF) {
            std::fs::remove_file(&old.path).map_err(|e| e.to_string())?;
        }
        self.played = None;
        Ok(())
    }
    /// Where the next picture of this match goes.
    pub fn picture(&self, w: Option<&World>, me: u8) -> PathBuf {
        let name = w.map_or("Clay & Crown".into(), |w| format!("{}, {} min", title(w, me), w.tick / cc_sim::TPS / 60));
        self.album.join(format!("{}.png", fresh(&self.album, &name, "png")))
    }
    /// The hardest this story has been won at.
    pub fn told(&self, t: Tale) -> Option<Difficulty> {
        let text = std::fs::read_to_string(&self.tales).ok()?;
        let won = text.lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim() == format!("{t:?}"));
        won.filter_map(|(_, v)| Difficulty::ALL.into_iter().find(|d| d.name() == v.trim())).max_by_key(|d| *d as u8)
    }
    pub fn tell(&self, t: Tale, at: Difficulty) -> Result<(), String> {
        let list = Tale::ALL.into_iter().filter_map(|k| {
            let had = self.told(k);
            let best = if k == t { had.into_iter().chain([at]).max_by_key(|d| *d as u8) } else { had };
            best.map(|d| format!("{k:?} = {}\n", d.name()))
        });
        put(&self.tales, list.collect::<String>().as_bytes())
    }
    pub fn load(&self, p: &Path) -> Result<(World, Option<Reel>), String> {
        let b = std::fs::read(p).map_err(|e| e.to_string())?;
        let b = opened(&b)?;
        let w = World::load(b)?;
        let r = Reel::unpack(b, &w);
        Ok((w, r))
    }
    /// A finished match, to be watched again.
    pub fn reel(&self, p: &Path) -> Result<Reel, String> {
        Reel::load(opened(&std::fs::read(p).map_err(|e| e.to_string())?)?)
    }
    pub fn forget(&mut self, p: &Path) -> Result<(), String> {
        self.rescan();
        std::fs::remove_file(p).map_err(|e| e.to_string())
    }
    /// Newest first.
    pub fn list(&mut self) -> Vec<std::rc::Rc<Saved>> {
        self.cache.get_or_insert_with(|| files(&self.saves, "ccsave", foreign)).clone()
    }
    /// Matches that can be watched again, newest first.
    pub fn matches(&mut self) -> Vec<std::rc::Rc<Saved>> {
        self.played.get_or_insert_with(|| files(&self.shelf, "ccmatch", other_rules)).clone()
    }
    pub fn rescan(&mut self) {
        (self.cache, self.played) = (None, None);
    }
}

/// What a match is called.
fn title(w: &World, me: u8) -> String {
    match &w.story {
        Some(s) => s.tale.def().name.to_string(),
        None => format!("{}, {}", w.players[me as usize].civ.name(), w.map.kind.name()),
    }
}
/// This name, or one like it that is not taken.
fn fresh(dir: &Path, base: &str, ext: &str) -> String {
    let free = |n: &String| !dir.join(format!("{n}.{ext}")).exists();
    std::iter::once(base.to_string()).chain((2..).map(|i| format!("{base} ({i})"))).find(free).unwrap()
}
/// What is in a folder, newest first.
fn files(dir: &Path, ext: &str, foreign: fn(&Path) -> bool) -> Vec<std::rc::Rc<Saved>> {
    let mut v: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == ext))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    v.sort_by(|a, b| b.cmp(a));
    v.into_iter().map(|(t, path)| {
        let s = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
        let one = |n: u64, u: &str| format!("{n} {u}{} ago", if n == 1 { "" } else { "s" });
        let age = match s {
            0..60 => "just now".to_string(),
            60..3600 => one(s / 60, "minute"),
            3600..86400 => one(s / 3600, "hour"),
            _ => one(s / 86400, "day"),
        };
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        std::rc::Rc::new(Saved { quick: name == "Quick save", foreign: foreign(&path), path, name, age })
    }).collect()
}

/// A save this version cannot open.
fn foreign(p: &Path) -> bool {
    let mut b = [0; SAVE_TAG.len()];
    std::fs::File::open(p).is_ok_and(|mut f| f.read_exact(&mut b).is_err() || b != *SAVE_TAG)
}

/// A match played by rules that are no longer these.
fn other_rules(p: &Path) -> bool {
    let mut b = [0; 16];
    std::fs::File::open(p).is_ok_and(|mut f| f.read_exact(&mut b).is_err() || b[..8] != *REEL_TAG || b[8..] != RULES.to_le_bytes())
}

/// Like the clay around a tablet: a fingerprint of the contents, and a word to know it by.
fn sealed(mut b: Vec<u8>) -> Vec<u8> {
    b.extend(seal(&b).to_le_bytes());
    b.extend(SEAL);
    b
}
/// What is under the seal, if nobody has touched it. Older files have none, and are taken as they are.
fn opened(b: &[u8]) -> Result<&[u8], String> {
    match b.strip_suffix(&SEAL[..]).and_then(|b| b.split_last_chunk::<8>()) {
        Some((b, s)) if seal(b).to_le_bytes() == *s => Ok(b),
        Some(_) => Err("the file is damaged".into()),
        None => Ok(b),
    }
}

/// Write a picture down. Takes a moment, so not on the thread that draws.
pub fn paint(p: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let mut b = Vec::new();
    let mut e = png::Encoder::new(&mut b, w, h);
    // The window itself is solid, whatever was left in its fourth channel.
    e.set_color(png::ColorType::Rgb);
    e.set_compression(png::Compression::Fast);
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    e.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(|e| e.to_string())?;
    put(p, &b)
}

/// Write beside the target, then swap, so a crash never leaves half a file.
fn put(p: &Path, b: &[u8]) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(p.parent().ok_or("no folder")?).map_err(e)?;
    let t = p.with_extension("part");
    std::fs::write(&t, b).map_err(e)?;
    std::fs::rename(&t, p).map_err(e)
}
