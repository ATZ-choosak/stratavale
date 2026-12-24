//! Which key does what. Players can change these on the controls screen.

use winit::keyboard::KeyCode;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bind {
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Down,
    Sprint,
    Inventory,
    Drop,
    Fly,
    Lamp,
    View,
    Craft,
}

impl Bind {
    pub const ALL: [Bind; 13] = [
        Bind::Forward,
        Bind::Back,
        Bind::Left,
        Bind::Right,
        Bind::Jump,
        Bind::Down,
        Bind::Sprint,
        Bind::Inventory,
        Bind::Drop,
        Bind::Fly,
        Bind::Lamp,
        Bind::View,
        Bind::Craft,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Bind::Forward => "Forward",
            Bind::Back => "Back",
            Bind::Left => "Left",
            Bind::Right => "Right",
            Bind::Jump => "Jump",
            Bind::Down => "Fly down",
            Bind::Sprint => "Sprint",
            Bind::Inventory => "Inventory",
            Bind::Drop => "Drop item",
            Bind::Fly => "Fly",
            Bind::Lamp => "Headlamp",
            Bind::View => "Camera view",
            Bind::Craft => "Crafting",
        }
    }

    fn default_key(self) -> KeyCode {
        match self {
            Bind::Forward => KeyCode::KeyW,
            Bind::Back => KeyCode::KeyS,
            Bind::Left => KeyCode::KeyA,
            Bind::Right => KeyCode::KeyD,
            Bind::Jump => KeyCode::Space,
            Bind::Down => KeyCode::ShiftLeft,
            Bind::Sprint => KeyCode::ControlLeft,
            Bind::Inventory => KeyCode::KeyE,
            Bind::Drop => KeyCode::KeyQ,
            Bind::Fly => KeyCode::KeyF,
            Bind::Lamp => KeyCode::KeyL,
            Bind::View => KeyCode::F3,
            Bind::Craft => KeyCode::KeyC,
        }
    }
}

macro_rules! keys {
    ($($code:ident $label:literal),* $(,)?) => {
        /// The keys that can be chosen. Escape, F11 and the digits are taken.
        const CHOICES: &[(KeyCode, &str, &str)] = &[$((KeyCode::$code, stringify!($code), $label)),*];
    };
}

keys!(
    KeyA "A", KeyB "B", KeyC "C", KeyD "D", KeyE "E", KeyF "F", KeyG "G", KeyH "H", KeyI "I",
    KeyJ "J", KeyK "K", KeyL "L", KeyM "M", KeyN "N", KeyO "O", KeyP "P", KeyQ "Q", KeyR "R",
    KeyS "S", KeyT "T", KeyU "U", KeyV "V", KeyW "W", KeyX "X", KeyY "Y", KeyZ "Z",
    Space "Space", ShiftLeft "Left Shift", ShiftRight "Right Shift", ControlLeft "Left Ctrl",
    ControlRight "Right Ctrl", AltLeft "Left Alt", AltRight "Right Alt", Tab "Tab",
    CapsLock "Caps Lock", Enter "Enter", Backspace "Backspace", ArrowUp "Up", ArrowDown "Down",
    ArrowLeft "Left arrow", ArrowRight "Right arrow", F1 "F1", F2 "F2", F3 "F3", F4 "F4",
    F5 "F5", F6 "F6", Minus "-", Comma ",", Period ".", Slash "/",
);

#[derive(Clone, PartialEq, Debug)]
pub struct Keys([KeyCode; Bind::ALL.len()]);

impl Default for Keys {
    fn default() -> Self {
        Self(Bind::ALL.map(Bind::default_key))
    }
}

impl Keys {
    pub fn key(&self, bind: Bind) -> KeyCode {
        self.0[bind as usize]
    }

    /// What `code` does, if anything.
    pub fn bound(&self, code: KeyCode) -> Option<Bind> {
        Bind::ALL.into_iter().find(|&b| self.key(b) == code)
    }

    /// Gives `bind` a new key. Whatever had it takes the old one, so no key
    /// ever does two things. False if the key cannot be chosen.
    pub fn set(&mut self, bind: Bind, code: KeyCode) -> bool {
        if !CHOICES.iter().any(|c| c.0 == code) {
            return false;
        }
        let old = self.key(bind);
        if let Some(other) = self.bound(code) {
            self.0[other as usize] = old;
        }
        self.0[bind as usize] = code;
        true
    }

    pub fn label(&self, bind: Bind) -> &'static str {
        CHOICES.iter().find(|c| c.0 == self.key(bind)).map_or("?", |c| c.2)
    }

    /// `key_<action>=<key>` lines.
    pub fn to_text(&self) -> String {
        let code = |b| CHOICES.iter().find(|c| c.0 == self.key(b)).map_or("", |c| c.1);
        Bind::ALL.into_iter().map(|b| format!("key_{b:?}={}\n", code(b))).collect()
    }

    pub fn read(&mut self, key: &str, value: &str) {
        let Some(bind) = Bind::ALL.into_iter().find(|b| key == format!("key_{b:?}")) else { return };
        if let Some(choice) = CHOICES.iter().find(|c| c.1 == value) {
            self.set(bind, choice.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_swap_and_round_trip() {
        let mut keys = Keys::default();
        assert_eq!(keys.label(Bind::Inventory), "E");
        assert!(keys.set(Bind::Inventory, KeyCode::KeyW));
        assert_eq!((keys.key(Bind::Inventory), keys.key(Bind::Forward)), (KeyCode::KeyW, KeyCode::KeyE));
        assert!(!keys.set(Bind::Drop, KeyCode::Escape));
        let mut read = Keys::default();
        for (key, value) in keys.to_text().lines().filter_map(|l| l.split_once('=')) {
            read.read(key, value);
        }
        assert_eq!(read, keys);
    }
}
