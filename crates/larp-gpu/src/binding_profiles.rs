use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Context {
    #[default]
    Foot,
    Driver,
    Passenger,
    Aircraft,
}

impl Context {
    pub const ALL: [Self; 4] = [Self::Foot, Self::Driver, Self::Passenger, Self::Aircraft];

    pub const fn section(self) -> &'static str {
        match self {
            Self::Foot => "OnFoot",
            Self::Driver => "GroundVehicle",
            Self::Passenger => "Passenger",
            Self::Aircraft => "Aircraft",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Foot => "On foot",
            Self::Driver => "Ground vehicle",
            Self::Passenger => "Passenger",
            Self::Aircraft => "Aircraft",
        }
    }
}

pub const ACTIONS: [&str; 26] = [
    "MoveUp",
    "MoveDown",
    "MoveLeft",
    "MoveRight",
    "LookUp",
    "LookDown",
    "LookLeft",
    "LookRight",
    "PitchBack",
    "PitchForward",
    "LT",
    "RT",
    "A",
    "B",
    "X",
    "Y",
    "LB",
    "RB",
    "LS",
    "RS",
    "Menu",
    "View",
    "DpadUp",
    "DpadDown",
    "DpadLeft",
    "DpadRight",
];

pub const PITCH_DEFAULTS: [(&str, u8); 2] = [("PitchForward", 0xA0), ("PitchBack", 0xA2)];

pub fn action_allowed(context: Context, action: &str) -> bool {
    ACTIONS.contains(&action) && (!is_pitch(action) || context == Context::Driver)
}

fn is_pitch(action: &str) -> bool {
    matches!(action, "PitchForward" | "PitchBack")
}

pub fn key_code(name: &str) -> Option<u8> {
    let name = name.trim().to_ascii_uppercase();
    if let [letter] = name.as_bytes() {
        if letter.is_ascii_alphanumeric() {
            return Some(*letter);
        }
    }
    if let Some(hex) = name.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16)
            .ok()
            .filter(|v| *v > 0 && *v < 255);
    }
    Some(match name.as_str() {
        "MOUSE1" => 1,
        "MOUSE2" => 2,
        "MOUSE3" => 4,
        "MOUSE4" => 5,
        "MOUSE5" => 6,
        "WHEELUP" => 0x0E,
        "WHEELDOWN" => 0x0F,
        "BACKSPACE" => 8,
        "TAB" => 9,
        "ENTER" => 13,
        "SHIFT" => 16,
        "CTRL" => 17,
        "ALT" => 18,
        "ESC" => 27,
        "SPACE" => 32,
        "LEFT" => 37,
        "UP" => 38,
        "RIGHT" => 39,
        "DOWN" => 40,
        _ => return None,
    })
}

pub fn key_name(vk: u8) -> String {
    // Upper case and digits only: 0x61 to 0x7A are the numeric keypad and F2 to F11, which
    // as lower-case letters read back as the letter keys (F2 saved as Q).
    if vk.is_ascii_uppercase() || vk.is_ascii_digit() {
        return char::from(vk).to_string();
    }
    match vk {
        1 => "Mouse1",
        2 => "Mouse2",
        4 => "Mouse3",
        5 => "Mouse4",
        6 => "Mouse5",
        8 => "Backspace",
        9 => "Tab",
        13 => "Enter",
        0x0E => "WheelUp",
        0x0F => "WheelDown",
        16 => "Shift",
        17 => "Ctrl",
        18 => "Alt",
        27 => "Esc",
        32 => "Space",
        37 => "Left",
        38 => "Up",
        39 => "Right",
        40 => "Down",
        _ => return format!("0x{vk:02X}"),
    }
    .into()
}

pub fn key_caption(vk: u8) -> String {
    match vk {
        0xA0 => "L Shift",
        0xA1 => "R Shift",
        0xA2 => "L Ctrl",
        0xA3 => "R Ctrl",
        0xA4 => "L Alt",
        0xA5 => "R Alt",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        0xE2 => "<",
        0x70..=0x87 => return format!("F{}", vk - 0x6F),
        _ => return key_name(vk),
    }
    .into()
}

pub fn equivalent_key(binding: u8, held: u8) -> bool {
    binding == held
        || matches!(
            (binding, held),
            (16, 0xA0 | 0xA1) | (17, 0xA2 | 0xA3) | (18, 0xA4 | 0xA5)
        )
}

fn action_name(field: &str) -> Option<&'static str> {
    ACTIONS
        .into_iter()
        .find(|action| action.eq_ignore_ascii_case(field.trim()))
}

fn assignment(line: &str) -> Option<(&str, &str)> {
    let (field, value) = line.split('#').next()?.split_once('=')?;
    Some((field.trim(), value.trim()))
}

type Rows = BTreeMap<&'static str, Vec<u8>>;

#[derive(Clone, Default)]
pub struct Profiles {
    overrides: [Rows; 4],
}

impl Profiles {
    pub fn path(base: &Path) -> std::path::PathBuf {
        base.with_extension("profiles.ini")
    }

    pub fn read(base: &Path) -> io::Result<Self> {
        match fs::read_to_string(Self::path(base)) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    fn parse(text: &str) -> io::Result<Self> {
        let mut result = Self::default();
        let mut context = None;
        for (i, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let invalid = || {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Invalid profile binding on line {}", i + 1),
                )
            };
            if let Some(section) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                context = Some(
                    Context::ALL
                        .into_iter()
                        .find(|c| c.section().eq_ignore_ascii_case(section))
                        .ok_or_else(invalid)?,
                );
                continue;
            }
            let context = context.ok_or_else(invalid)?;
            let (field, value) = assignment(line).ok_or_else(invalid)?;
            let action = action_name(field)
                .filter(|action| action_allowed(context, action))
                .ok_or_else(invalid)?;
            let keys = if value.is_empty() {
                Vec::new()
            } else {
                value
                    .split(',')
                    .map(|key| key_code(key).ok_or_else(invalid))
                    .collect::<io::Result<_>>()?
            };
            result.overrides[context as usize].insert(action, keys);
        }
        Ok(result)
    }

    pub fn write_text(&self) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        for context in Context::ALL {
            let rows = &self.overrides[context as usize];
            if rows.is_empty() {
                continue;
            }
            let _written = writeln!(out, "[{}]", context.section());
            for (action, keys) in rows {
                let names = keys
                    .iter()
                    .copied()
                    .map(key_name)
                    .collect::<Vec<_>>()
                    .join(", ");
                let _written = writeln!(out, "{action} = {names}");
            }
            out.push('\n');
        }
        out
    }

    pub fn set(&mut self, context: Context, action: &'static str, keys: Option<Vec<u8>>) {
        if !action_allowed(context, action) {
            return;
        }
        let rows = &mut self.overrides[context as usize];
        if let Some(keys) = keys {
            rows.insert(action, keys);
        } else {
            rows.remove(action);
        }
    }

    pub fn customized(&self, context: Context) -> bool {
        !self.overrides[context as usize].is_empty()
    }

    pub fn has_override(&self, context: Context, action: &str) -> bool {
        self.overrides[context as usize].contains_key(action)
    }

    /// The effective rows for the editor and the input parser, from the same data.
    pub fn effective(&self, base: &str, context: Context) -> Rows {
        let mut rows = Rows::new();
        for (field, value) in base.lines().filter_map(assignment) {
            if let Some(action) =
                action_name(field).filter(|action| action_allowed(context, action))
            {
                rows.entry(action)
                    .or_default()
                    .extend(value.split(',').filter_map(key_code));
            }
        }
        let overrides = &self.overrides[context as usize];
        if context == Context::Driver {
            for (name, key) in PITCH_DEFAULTS {
                rows.entry(name).or_insert_with(|| vec![key]);
            }
        }
        for (&action, keys) in overrides {
            rows.insert(action, keys.clone());
        }
        if context == Context::Driver {
            let pitch: Vec<_> = PITCH_DEFAULTS
                .iter()
                .flat_map(|(name, _)| rows[*name].iter().copied())
                .collect();
            for (&action, keys) in &mut rows {
                if !is_pitch(action) && !overrides.contains_key(action) {
                    keys.retain(|&key| {
                        !pitch
                            .iter()
                            .any(|&axis| equivalent_key(key, axis) || equivalent_key(axis, key))
                    });
                }
            }
        }
        rows
    }

    pub fn for_input(&self, base: &str, context: Context) -> String {
        use std::fmt::Write as _;
        let mut out = String::new();
        for (field, value) in base.lines().filter_map(assignment) {
            if field.eq_ignore_ascii_case("Sensitivity") {
                let _written = writeln!(out, "Sensitivity={value}");
            }
        }
        for (action, keys) in self.effective(base, context) {
            let names = keys.into_iter().map(key_name).collect::<Vec<_>>().join(",");
            let _written = writeln!(out, "{action}={names}");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_pitch_keys_do_not_press_inherited_buttons() {
        let base = "LS = C, 0xA2, Mouse5\nA = 0xA0, Enter\nMoveUp = W";
        let profiles = Profiles::default();
        let driver = profiles.effective(base, Context::Driver);
        assert_eq!(driver["LS"], [b'C', 6]);
        assert_eq!(driver["A"], [13]);
        assert_eq!(driver["PitchBack"], [0xA2]);
        assert_eq!(driver["MoveUp"], [b'W']);
        assert_eq!(
            profiles.effective(base, Context::Foot)["LS"],
            [b'C', 0xA2, 6]
        );
    }

    #[test]
    fn overrides_round_trip_and_clear_only_the_chosen_profile() {
        let base = "Y=F\nMoveUp=W\nSensitivity=0.135";
        let mut profiles = Profiles::default();
        profiles.set(Context::Aircraft, "MoveUp", Some(vec![b'I']));
        profiles.set(Context::Aircraft, "Y", Some(Vec::new()));
        let parsed = Profiles::parse(&profiles.write_text()).expect("saved bindings");
        assert_eq!(parsed.effective(base, Context::Foot)["MoveUp"], [b'W']);
        assert_eq!(parsed.effective(base, Context::Aircraft)["MoveUp"], [b'I']);
        assert!(parsed.effective(base, Context::Aircraft)["Y"].is_empty());
        assert!(
            parsed
                .for_input(base, Context::Aircraft)
                .contains("Sensitivity=0.135")
        );
        assert!(Profiles::parse("[Aircraft]\nPitchBack=Up").is_err());
    }

    #[test]
    fn function_and_keypad_keys_are_saved_as_themselves_not_as_letters() {
        for vk in [0x61, 0x6A, 0x71, 0x7A, b'Q', b'7'] {
            assert_eq!(key_code(&key_name(vk)), Some(vk), "{vk:#04X}");
        }
        let mut profiles = Profiles::default();
        profiles.set(Context::Foot, "A", Some(vec![b'F', 0x71]));
        let parsed = Profiles::parse(&profiles.write_text()).expect("saved bindings");
        assert_eq!(parsed.effective("A = F", Context::Foot)["A"], [b'F', 0x71]);
        assert!(parsed.for_input("A = F", Context::Foot).contains("A=F,0x71"));
    }
}
