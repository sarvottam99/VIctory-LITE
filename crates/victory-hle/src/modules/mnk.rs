// Configurable keyboard and mouse bindings for VIctory-LITE.
// The existing LITE mouse-look and cursor-lock implementation remains in gameinput.rs.

use super::{
    A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER,
    RIGHT_STICK, UP, VIEW, X, Y,
};
use std::sync::OnceLock;

const BUTTONS: &[(&str, u32)] = &[
    ("A", A),
    ("B", B),
    ("X", X),
    ("Y", Y),
    ("LB", LEFT_SHOULDER),
    ("RB", RIGHT_SHOULDER),
    ("LS", LEFT_STICK),
    ("RS", RIGHT_STICK),
    ("Menu", MENU),
    ("View", VIEW),
    ("DpadUp", UP),
    ("DpadDown", DOWN),
    ("DpadLeft", LEFT),
    ("DpadRight", RIGHT),
];

const AXES: [&str; 6] = ["LT", "RT", "MoveLeft", "MoveRight", "MoveDown", "MoveUp"];

const MOUSE_KEYS: [u8; 5] = [1, 2, 4, 5, 6];

#[derive(Clone, Debug)]
struct Bindings {
    buttons: Vec<(u8, u32)>,
    axes: [Vec<u8>; 6],
    sensitivity: f32,
}

fn key(name: &str) -> Option<Vec<u8>> {
    let name = name.trim().to_ascii_uppercase();

    if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(vec![name.as_bytes()[0]]);
    }

    if let Some(hex) = name.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16)
            .ok()
            .filter(|v| *v > 0 && *v < 255)
            .map(|v| vec![v]);
    }

    Some(match name.as_str() {
        "MOUSE1" => vec![1],
        "MOUSE2" => vec![2],
        "MOUSE3" => vec![4],
        "MOUSE4" => vec![5],
        "MOUSE5" => vec![6],
        "BACKSPACE" => vec![8],
        "TAB" => vec![9],
        "ENTER" => vec![13],
        "SHIFT" => vec![0xA0, 0xA1],
        "CTRL" => vec![0xA2, 0xA3],
        "ALT" => vec![0xA4, 0xA5],
        "LSHIFT" => vec![0xA0],
        "RSHIFT" => vec![0xA1],
        "LCTRL" => vec![0xA2],
        "RCTRL" => vec![0xA3],
        "ESC" => vec![27],
        "SPACE" => vec![32],
        "CAPSLOCK" => vec![0x14],
        "LEFT" => vec![37],
        "UP" => vec![38],
        "RIGHT" => vec![39],
        "DOWN" => vec![40],
        _ => return None,
    })
}

fn parse(file: &str) -> Result<Bindings, String> {
    let mut bindings = Bindings {
        buttons: Vec::new(),
        axes: std::array::from_fn(|_| Vec::new()),
        sensitivity: 0.135,
    };

    for (index, raw_line) in file.lines().enumerate() {
        let line = raw_line
            .trim_start_matches('\u{feff}')
            .split('#')
            .next()
            .unwrap_or("")
            .trim();

        if line.is_empty() {
            continue;
        }

        let error = || format!("Invalid binding on line {}: {}", index + 1, line);
        let (output, input) = line.split_once('=').ok_or_else(error)?;
        let output = output.trim();

        if output.eq_ignore_ascii_case("Sensitivity") {
            bindings.sensitivity = input
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
                .ok_or_else(error)?;
            continue;
        }

        let keys = input
            .split(',')
            .map(|name| key(name).ok_or_else(error))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();

        if let Some((_, bit)) = BUTTONS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(output))
        {
            bindings
                .buttons
                .extend(keys.into_iter().map(|vk| (vk, *bit)));
        } else if let Some(axis) = AXES
            .iter()
            .position(|name| name.eq_ignore_ascii_case(output))
        {
            bindings.axes[axis].extend(keys);
        } else {
            return Err(error());
        }
    }

    Ok(bindings)
}

fn load() -> Option<Bindings> {
    let path = std::env::var_os("VICTORY_MNK_BINDINGS")?;
    let contents = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) => {
            eprintln!("Could not read keyboard bindings: {error}");
            return None;
        }
    };

    match parse(&contents) {
        Ok(bindings) => Some(bindings),
        Err(error) => {
            eprintln!("Invalid keyboard bindings: {error}");
            None
        }
    }
}

fn config() -> Option<&'static Bindings> {
    static CONFIG: OnceLock<Option<Bindings>> = OnceLock::new();
    CONFIG.get_or_init(load).as_ref()
}

pub(super) fn keyboard_pad(keys: &[super::KeyState]) -> Option<PadState> {
    let bindings = config()?;

    let down = |vk: u8| keys.iter().any(|key| key.virtual_key == vk);
    let axis = |index: usize| {
        bindings.axes[index]
            .iter()
            .filter(|vk| **vk > 6)
            .any(|vk| down(*vk)) as u8 as f32
    };

    Some(PadState {
        buttons: bindings
            .buttons
            .iter()
            .filter(|(vk, _)| *vk > 6 && down(*vk))
            .fold(0, |all, (_, bit)| all | bit),
        left_trigger: axis(0),
        right_trigger: axis(1),
        left_x: axis(3) - axis(2),
        left_y: axis(5) - axis(4),
        // Retain LITE's existing keyboard fallback for the right stick.
        right_x: down(b'L') as u8 as f32 - down(b'J') as u8 as f32,
        right_y: down(b'I') as u8 as f32 - down(b'K') as u8 as f32,
    })
}

pub(super) fn mouse_pad(captured: &[bool; 5]) -> Option<PadState> {
    let bindings = config()?;

    let pressed = |vk: u8| {
        MOUSE_KEYS
            .iter()
            .position(|key| *key == vk)
            .is_some_and(|index| captured[index])
    };

    Some(PadState {
        buttons: bindings
            .buttons
            .iter()
            .filter(|(vk, _)| *vk <= 6 && pressed(*vk))
            .fold(0, |all, (_, bit)| all | bit),
        left_trigger: bindings.axes[0].iter().any(|vk| *vk <= 6 && pressed(*vk)) as u8 as f32,
        right_trigger: bindings.axes[1].iter().any(|vk| *vk <= 6 && pressed(*vk)) as u8 as f32,
        ..Default::default()
    })
}

pub(super) fn sensitivity() -> Option<f32> {
    config().map(|bindings| bindings.sensitivity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_bindings_parse() {
        let bindings = parse(include_str!("../../../../bindings.ini")).unwrap();

        assert!(bindings.buttons.contains(&(b'F', Y)));
        assert!(bindings.buttons.contains(&(0x14, RIGHT_STICK)));
        assert!(bindings.axes[0].contains(&2));
        assert!(bindings.axes[1].contains(&1));
        assert_eq!(bindings.sensitivity, 0.135);
    }

    #[test]
    fn invalid_keys_are_rejected() {
        assert!(parse("Y = NotARealKey").is_err());
        assert!(parse("UnknownButton = F").is_err());
        assert!(parse("RT = Mouse1\nSensitivity = NaN").is_err());
    }

    #[test]
    fn modifiers_expand_to_left_and_right_keys() {
        let bindings = parse("A = Shift\nLS = Ctrl").unwrap();

        assert!(bindings.buttons.contains(&(0xA0, A)));
        assert!(bindings.buttons.contains(&(0xA1, A)));
        assert!(bindings.buttons.contains(&(0xA2, LEFT_STICK)));
        assert!(bindings.buttons.contains(&(0xA3, LEFT_STICK)));
    }
}
