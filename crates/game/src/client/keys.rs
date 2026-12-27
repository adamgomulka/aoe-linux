//! What the keys of this machine are called, and what stands in for those it lacks.
//!
//! An Apple keyboard has no Home and no forward Delete, and its F-keys want fn held down as
//! well. There Command does the work of Ctrl, and with a letter that of an F-key.

use winit::keyboard::KeyCode;

pub const MAC: bool = cfg!(target_os = "macos");
pub const CTRL: &str = if MAC { "Cmd" } else { "Ctrl" };

/// A letter that means an F-key while Command is held, and what to call the two together.
const CHORDS: [(KeyCode, KeyCode, &str); 8] = [
    (KeyCode::Slash, KeyCode::F1, "Cmd+?"),
    (KeyCode::KeyI, KeyCode::F2, "Cmd+I"),
    (KeyCode::KeyT, KeyCode::F3, "Cmd+T"),
    (KeyCode::KeyS, KeyCode::F5, "Cmd+S"),
    (KeyCode::KeyU, KeyCode::F8, "Cmd+U"),
    (KeyCode::KeyL, KeyCode::F9, "Cmd+L"),
    (KeyCode::KeyF, KeyCode::F11, "Cmd+F"),
    (KeyCode::KeyP, KeyCode::F12, "Cmd+P"),
];

/// What a key means while Command is held.
pub fn chord(k: KeyCode) -> KeyCode {
    CHORDS.iter().find(|c| c.0 == k).map_or(k, |c| c.1)
}

/// What to call one of the F-keys above.
pub fn name(k: KeyCode) -> String {
    match CHORDS.iter().find(|c| c.1 == k) {
        Some(c) if MAC => c.2.into(),
        _ => format!("{k:?}"),
    }
}
