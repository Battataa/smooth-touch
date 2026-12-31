//! Pure AZERTY French touch keyboard layout, shift/caps state machine, and accent tables.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyLayer {
    #[default]
    Letters,
    Numbers,
    Symbols,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShiftState {
    #[default]
    Off,
    Once,
    Caps,
}

impl ShiftState {
    pub fn upper(self) -> bool {
        self != ShiftState::Off
    }
    /// Tap Shift: Off -> Once -> Caps -> Off (iPadOS style).
    pub fn tap(self) -> Self {
        match self {
            ShiftState::Off => ShiftState::Once,
            ShiftState::Once => ShiftState::Caps,
            ShiftState::Caps => ShiftState::Off,
        }
    }
    /// After typing a character, one-shot shift returns to Off while Caps stays locked.
    pub fn after_char(self) -> Self {
        match self {
            ShiftState::Once => ShiftState::Off,
            other => other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    Char(char),
    Backspace,
    Enter,
    Space,
    Tab,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Shift,
    Layer(KeyLayer),
    Ctrl,
    Alt,
    Undo,
    Accents,
    Dictate,
    Clipboard,
    DockSide,
    Compact,
    Hide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyCap {
    pub label: &'static str,
    pub upper_label: &'static str,
    pub hint: Option<&'static str>,
    pub action: KeyAction,
    pub weight: f32,
}

impl KeyCap {
    const fn letter(lower: &'static str, upper: &'static str, ch: char, hint: Option<&'static str>) -> Self {
        Self { label: lower, upper_label: upper, hint, action: KeyAction::Char(ch), weight: 1.0 }
    }
    const fn sym(label: &'static str, ch: char, weight: f32) -> Self {
        Self { label, upper_label: label, hint: None, action: KeyAction::Char(ch), weight }
    }
    const fn act(label: &'static str, action: KeyAction, weight: f32) -> Self {
        Self { label, upper_label: label, hint: None, action, weight }
    }
    pub fn shown(&self, upper: bool) -> &'static str {
        if upper {
            self.upper_label
        } else {
            self.label
        }
    }
}

/// Full quick-access French accent strip shown when tapping `éàç`.
pub const FRENCH_ACCENTS: &[char] = &['é', 'è', 'ê', 'ë', 'à', 'â', 'ç', 'ù', 'û', 'ô', 'î', 'ï', 'œ', '€'];

/// Per-key long-press / right-click accent variants (iPadOS style).
pub fn accents_for(ch: char) -> &'static [char] {
    match ch.to_ascii_lowercase() {
        'e' => &['é', 'è', 'ê', 'ë', '€'],
        'a' => &['à', 'â', 'ä', 'æ'],
        'u' => &['ù', 'û', 'ü'],
        'o' => &['ô', 'ö', 'œ'],
        'i' => &['î', 'ï'],
        'c' => &['ç'],
        'y' => &['ÿ'],
        'n' => &['ñ'],
        '\'' => &['\'', '’', ',', '.', '?', '!', '«', '»', '"'],
        '-' => &['-', '–', '—', '_'],
        _ => &[],
    }
}

/// Uppercase transform that handles French accented characters cleanly.
pub fn apply_case(ch: char, upper: bool) -> char {
    if !upper {
        return ch;
    }
    match ch {
        'é' => 'É',
        'è' => 'È',
        'ê' => 'Ê',
        'ë' => 'Ë',
        'à' => 'À',
        'â' => 'Â',
        'ä' => 'Ä',
        'ç' => 'Ç',
        'ù' => 'Ù',
        'û' => 'Û',
        'ü' => 'Ü',
        'ô' => 'Ô',
        'ö' => 'Ö',
        'î' => 'Î',
        'ï' => 'Ï',
        'œ' => 'Œ',
        'æ' => 'Æ',
        'ÿ' => 'Ÿ',
        'ñ' => 'Ñ',
        c => c.to_ascii_uppercase(),
    }
}

pub const LETTERS_ROW1: &[KeyCap] = &[
    KeyCap::letter("a", "A", 'a', Some("à")),
    KeyCap::letter("z", "Z", 'z', None),
    KeyCap::letter("e", "E", 'e', Some("é")),
    KeyCap::letter("r", "R", 'r', None),
    KeyCap::letter("t", "T", 't', None),
    KeyCap::letter("y", "Y", 'y', None),
    KeyCap::letter("u", "U", 'u', Some("ù")),
    KeyCap::letter("i", "I", 'i', Some("î")),
    KeyCap::letter("o", "O", 'o', Some("ô")),
    KeyCap::letter("p", "P", 'p', None),
];

pub const LETTERS_ROW2: &[KeyCap] = &[
    KeyCap::letter("q", "Q", 'q', None),
    KeyCap::letter("s", "S", 's', None),
    KeyCap::letter("d", "D", 'd', None),
    KeyCap::letter("f", "F", 'f', None),
    KeyCap::letter("g", "G", 'g', None),
    KeyCap::letter("h", "H", 'h', None),
    KeyCap::letter("j", "J", 'j', None),
    KeyCap::letter("k", "K", 'k', None),
    KeyCap::letter("l", "L", 'l', None),
    KeyCap::letter("m", "M", 'm', None),
];

pub const LETTERS_ROW3: &[KeyCap] = &[
    KeyCap::act("⇧", KeyAction::Shift, 1.42),
    KeyCap::letter("w", "W", 'w', None),
    KeyCap::letter("x", "X", 'x', None),
    KeyCap::letter("c", "C", 'c', Some("ç")),
    KeyCap::letter("v", "V", 'v', None),
    KeyCap::letter("b", "B", 'b', None),
    KeyCap::letter("n", "N", 'n', None),
    KeyCap::sym("'", '\'', 1.0),
    KeyCap::act("⌫", KeyAction::Backspace, 1.42),
];

pub const LETTERS_ROW4: &[KeyCap] =
    &[KeyCap::act("123", KeyAction::Layer(KeyLayer::Numbers), 1.38), KeyCap::act("é", KeyAction::Accents, 1.08), KeyCap::act("FR", KeyAction::Space, 5.44), KeyCap::act("↵", KeyAction::Enter, 2.10)];

pub const NUMBERS_ROW1: &[KeyCap] = &[
    KeyCap::sym("1", '1', 1.0),
    KeyCap::sym("2", '2', 1.0),
    KeyCap::sym("3", '3', 1.0),
    KeyCap::sym("4", '4', 1.0),
    KeyCap::sym("5", '5', 1.0),
    KeyCap::sym("6", '6', 1.0),
    KeyCap::sym("7", '7', 1.0),
    KeyCap::sym("8", '8', 1.0),
    KeyCap::sym("9", '9', 1.0),
    KeyCap::sym("0", '0', 1.0),
];

pub const NUMBERS_ROW2: &[KeyCap] = &[
    KeyCap::sym("-", '-', 1.0),
    KeyCap::sym("/", '/', 1.0),
    KeyCap::sym(":", ':', 1.0),
    KeyCap::sym(";", ';', 1.0),
    KeyCap::sym("(", '(', 1.0),
    KeyCap::sym(")", ')', 1.0),
    KeyCap::sym("€", '€', 1.0),
    KeyCap::sym("&", '&', 1.0),
    KeyCap::sym("@", '@', 1.0),
    KeyCap::sym("\"", '"', 1.0),
];

pub const NUMBERS_ROW3: &[KeyCap] = &[
    KeyCap::act("#+=", KeyAction::Layer(KeyLayer::Symbols), 1.42),
    KeyCap::sym(".", '.', 1.0),
    KeyCap::sym(",", ',', 1.0),
    KeyCap::sym("?", '?', 1.0),
    KeyCap::sym("!", '!', 1.0),
    KeyCap::sym("'", '\'', 1.0),
    KeyCap::sym("_", '_', 1.0),
    KeyCap::sym("+", '+', 1.0),
    KeyCap::act("⌫", KeyAction::Backspace, 1.42),
];

pub const NUMBERS_ROW4: &[KeyCap] =
    &[KeyCap::act("ABC", KeyAction::Layer(KeyLayer::Letters), 1.38), KeyCap::act("é", KeyAction::Accents, 1.08), KeyCap::act("FR", KeyAction::Space, 5.44), KeyCap::act("↵", KeyAction::Enter, 2.10)];

pub const SYMBOLS_ROW1: &[KeyCap] = &[
    KeyCap::sym("[", '[', 1.0),
    KeyCap::sym("]", ']', 1.0),
    KeyCap::sym("{", '{', 1.0),
    KeyCap::sym("}", '}', 1.0),
    KeyCap::sym("#", '#', 1.0),
    KeyCap::sym("%", '%', 1.0),
    KeyCap::sym("^", '^', 1.0),
    KeyCap::sym("*", '*', 1.0),
    KeyCap::sym("+", '+', 1.0),
    KeyCap::sym("=", '=', 1.0),
];

pub const SYMBOLS_ROW2: &[KeyCap] = &[
    KeyCap::sym("_", '_', 1.0),
    KeyCap::sym("\\", '\\', 1.0),
    KeyCap::sym("|", '|', 1.0),
    KeyCap::sym("~", '~', 1.0),
    KeyCap::sym("<", '<', 1.0),
    KeyCap::sym(">", '>', 1.0),
    KeyCap::sym("$", '$', 1.0),
    KeyCap::sym("£", '£', 1.0),
    KeyCap::sym("¥", '¥', 1.0),
    KeyCap::sym("•", '•', 1.0),
];

pub const SYMBOLS_ROW3: &[KeyCap] = &[
    KeyCap::act("123", KeyAction::Layer(KeyLayer::Numbers), 1.42),
    KeyCap::sym(".", '.', 1.0),
    KeyCap::sym(",", ',', 1.0),
    KeyCap::sym("?", '?', 1.0),
    KeyCap::sym("!", '!', 1.0),
    KeyCap::sym("«", '«', 1.0),
    KeyCap::sym("»", '»', 1.0),
    KeyCap::sym("°", '°', 1.0),
    KeyCap::act("⌫", KeyAction::Backspace, 1.42),
];

pub fn rows(layer: KeyLayer) -> [&'static [KeyCap]; 4] {
    match layer {
        KeyLayer::Letters => [LETTERS_ROW1, LETTERS_ROW2, LETTERS_ROW3, LETTERS_ROW4],
        KeyLayer::Numbers => [NUMBERS_ROW1, NUMBERS_ROW2, NUMBERS_ROW3, NUMBERS_ROW4],
        KeyLayer::Symbols => [SYMBOLS_ROW1, SYMBOLS_ROW2, SYMBOLS_ROW3, NUMBERS_ROW4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_state_cycles_and_resets_after_char() {
        let s = ShiftState::Off.tap();
        assert_eq!(s, ShiftState::Once);
        assert_eq!(s.after_char(), ShiftState::Off);
        let caps = s.tap();
        assert_eq!(caps, ShiftState::Caps);
        assert_eq!(caps.after_char(), ShiftState::Caps);
        assert_eq!(caps.tap(), ShiftState::Off);
    }

    #[test]
    fn azerty_rows_and_french_accents() {
        let r = rows(KeyLayer::Letters);
        assert_eq!(r[0][0].label, "a");
        assert_eq!(r[0][1].label, "z");
        assert_eq!(r[1][0].label, "q");
        assert_eq!(r[2][1].label, "w");
        assert!(accents_for('e').contains(&'é'));
        assert!(accents_for('c').contains(&'ç'));
        assert_eq!(apply_case('é', true), 'É');
        assert_eq!(apply_case('ç', true), 'Ç');
    }
}
