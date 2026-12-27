//! Settings and saved games on disk.

use crate::render::world::Shadows;
use cc_sim::{Difficulty, Tale, World};
use cc_sim::world::SAVE_TAG;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub shadows: Shadows,
    pub samples: u32,
    pub vsync: bool,
    pub fullscreen: bool,
    pub zoom: f32,
    pub sfx: f32,
    pub song: f32,
    pub edge: bool,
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
    cache: Option<Vec<std::rc::Rc<Saved>>>,
}

impl Store {
    pub fn new(dir: Option<PathBuf>) -> Store {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into()));
        let xdg = |k: &str, d: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(d)).join("clay-and-crown");
        let (c, s) = match dir {
            Some(d) => (d.clone(), d.join("saves")),
            None => (xdg("XDG_CONFIG_HOME", ".config"), xdg("XDG_DATA_HOME", ".local/share").join("saves")),
        };
        Store { config: c.join("settings"), tales: c.join("stories"), saves: s, cache: None }
    }
    /// Unknown or damaged lines are ignored rather than fatal.
    pub fn settings(&self, rt: bool) -> Settings {
        let mut s = Settings { shadows: if rt { Shadows::Traced } else { Shadows::Map }, samples: 4, vsync: true, fullscreen: true, zoom: 1.0, sfx: 0.7, song: 0.5, edge: true, scroll: 0.5 };
        let text = std::fs::read_to_string(&self.config).unwrap_or_default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            let f = v.parse::<f32>().ok().filter(|f| f.is_finite());
            let b = v == "true";
            match k {
                "shadows" => s.shadows = match v { "off" => Shadows::Off, "map" => Shadows::Map, "traced" if rt => Shadows::Traced, _ => s.shadows },
                "antialiasing" => s.samples = if v == "1" { 1 } else { 4 },
                "vsync" => s.vsync = b,
                "fullscreen" => s.fullscreen = b,
                "edge_scroll" => s.edge = b,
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
        let t = format!(
            "shadows = {sh}\nantialiasing = {}\nvsync = {}\nfullscreen = {}\nedge_scroll = {}\ninterface_scale = {:.2}\nsound = {:.2}\nmusic = {:.2}\nscroll_speed = {:.2}\n",
            s.samples, s.vsync, s.fullscreen, s.edge, s.zoom, s.sfx, s.song, s.scroll
        );
        put(&self.config, t.as_bytes())
    }
    pub fn save(&mut self, w: &World, me: u8, slot: Slot) -> Result<(), String> {
        self.cache = None;
        let name = match slot {
            Slot::Quick => "Quick save".to_string(),
            Slot::Auto => "Autosave".to_string(),
            Slot::New => {
                let what = match &w.story {
                    Some(s) => s.tale.def().name.to_string(),
                    None => format!("{}, {}", w.players[me as usize].civ.name(), w.map.kind.name()),
                };
                let base = format!("{what}, {} min", w.tick / cc_sim::TPS / 60);
                let mut n = base.clone();
                let mut i = 2;
                while self.saves.join(format!("{n}.ccsave")).exists() {
                    n = format!("{base} ({i})");
                    i += 1;
                }
                n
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
        put(&p, &w.save())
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
    pub fn load(&self, p: &Path) -> Result<World, String> {
        World::load(&std::fs::read(p).map_err(|e| e.to_string())?)
    }
    pub fn forget(&mut self, p: &Path) -> Result<(), String> {
        self.cache = None;
        std::fs::remove_file(p).map_err(|e| e.to_string())
    }
    /// Newest first.
    pub fn list(&mut self) -> Vec<std::rc::Rc<Saved>> {
        if let Some(c) = &self.cache {
            return c.clone();
        }
        let mut v: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(&self.saves).into_iter().flatten().flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "ccsave"))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        v.sort_by(|a, b| b.cmp(a));
        let v: Vec<_> = v.into_iter().map(|(t, path)| {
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
        }).collect();
        self.cache = Some(v.clone());
        v
    }
    pub fn rescan(&mut self) {
        self.cache = None;
    }
}

/// A save this version cannot open.
fn foreign(p: &Path) -> bool {
    let mut b = [0; SAVE_TAG.len()];
    std::fs::File::open(p).is_ok_and(|mut f| f.read_exact(&mut b).is_err() || b != *SAVE_TAG)
}

/// Write beside the target, then swap, so a crash never leaves half a file.
fn put(p: &Path, b: &[u8]) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(p.parent().ok_or("no folder")?).map_err(e)?;
    let t = p.with_extension("part");
    std::fs::write(&t, b).map_err(e)?;
    std::fs::rename(&t, p).map_err(e)
}
