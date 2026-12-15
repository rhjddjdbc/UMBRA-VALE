//! Input: maps crossterm key events to game actions.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Move(i32, i32),
    Confirm,
    Cancel,
    Inventory,
    Journal,
    Map,
    Herb,
    Eat,
    Drink,
    Fire,
    Build,
    /// a quick step with a moment of safety; (0, 0) = the way you face
    Dodge(i32, i32),
    /// open the lantern: a burst of light
    Flare,
    /// take up the next weapon
    Weapon,
    ToggleColor,
    /// cycle the sound: music and effects, effects only, off
    Sound,
    /// the volume, one step down (-1) or up (+1)
    Volume(i32),
    Brighter,
    Darker,
    Help,
    /// hold the world still, or let it go on
    Pause,
    /// Q: in the middle of a journey the game asks once before it ends
    Quit,
    /// Ctrl+C: the game ends at once
    QuitNow,
    None,
}

/// The key of the Latin keyboard that sits where this letter sits on a
/// Russian one (ЙЦУКЕН), in lower case; any other letter in lower case, and
/// everything else as it is. So W A S D are where they always are, whatever
/// the keyboard is set to write.
fn latin(ch: char) -> char {
    const CYRILLIC: &str = "йцукенгшщзфывапролдячсмитьбю";
    const LATIN: &str = "qwertyuiopasdfghjklzxcvbnm,.";
    let low = ch.to_lowercase().next().unwrap_or(ch);
    match CYRILLIC.chars().position(|c| c == low) {
        Some(k) => LATIN.chars().nth(k).unwrap_or(low),
        None => low,
    }
}

pub fn map_key(k: &KeyEvent) -> Action {
    if k.modifiers.contains(KeyModifiers::CONTROL) {
        if let KeyCode::Char(ch) = k.code {
            if latin(ch) == 'c' {
                return Action::QuitNow;
            }
        }
    }
    // Shift and an arrow: dodge that way.
    if k.modifiers.contains(KeyModifiers::SHIFT) {
        match k.code {
            KeyCode::Up => return Action::Dodge(0, -1),
            KeyCode::Down => return Action::Dodge(0, 1),
            KeyCode::Left => return Action::Dodge(-1, 0),
            KeyCode::Right => return Action::Dodge(1, 0),
            _ => {}
        }
    }
    match k.code {
        KeyCode::Up => Action::Move(0, -1),
        KeyCode::Down => Action::Move(0, 1),
        KeyCode::Left => Action::Move(-1, 0),
        KeyCode::Right => Action::Move(1, 0),
        KeyCode::Enter => Action::Confirm,
        KeyCode::Esc | KeyCode::Backspace => Action::Cancel,
        KeyCode::Tab => Action::Inventory,
        KeyCode::F(1) => Action::Help,
        // the signs, as they are written: on a Russian keyboard the comma
        // and the full stop are letters (see `latin`), not these
        KeyCode::Char(',') | KeyCode::Char('<') => Action::Volume(-1),
        KeyCode::Char('.') | KeyCode::Char('>') => Action::Volume(1),
        KeyCode::Char(ch) => match latin(ch) {
            'w' => Action::Move(0, -1),
            's' => Action::Move(0, 1),
            'a' => Action::Move(-1, 0),
            'd' => Action::Move(1, 0),
            'e' => Action::Confirm,
            ' ' => Action::Dodge(0, 0),
            'l' => Action::Flare,
            'x' => Action::Weapon,
            'i' => Action::Inventory,
            'j' => Action::Journal,
            'm' => Action::Map,
            'h' => Action::Herb,
            'g' => Action::Eat,
            't' => Action::Drink,
            'f' => Action::Fire,
            'b' => Action::Build,
            'c' => Action::ToggleColor,
            'v' => Action::Sound,
            'p' => Action::Pause,
            ',' => Action::Volume(-1),
            '.' => Action::Volume(1),
            '+' | '=' | ']' => Action::Brighter,
            '-' | '_' | '[' => Action::Darker,
            '?' => Action::Help,
            'q' => Action::Quit,
            _ => Action::None,
        },
        _ => Action::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(ch: char) -> Action {
        map_key(&KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE))
    }

    /// Every letter key does the same thing in lower case, in upper case and
    /// on a keyboard set to Russian.
    #[test]
    fn the_keys_are_where_they_are_on_a_russian_keyboard() {
        let pairs = [
            ('w', 'ц'),
            ('a', 'ф'),
            ('s', 'ы'),
            ('d', 'в'),
            ('e', 'у'),
            ('l', 'д'),
            ('x', 'ч'),
            ('i', 'ш'),
            ('j', 'о'),
            ('m', 'ь'),
            ('h', 'р'),
            ('g', 'п'),
            ('t', 'е'),
            ('f', 'а'),
            ('b', 'и'),
            ('c', 'с'),
            ('v', 'м'),
            ('p', 'з'),
            ('q', 'й'),
            (',', 'б'),
            ('.', 'ю'),
        ];
        for (en, ru) in pairs {
            let want = key(en);
            assert_ne!(want, Action::None, "{} does nothing", en);
            assert_eq!(key(ru), want, "{} is not {}", ru, en);
            for upper in en.to_uppercase().chain(ru.to_uppercase()) {
                assert_eq!(key(upper), want, "{} is not {}", upper, en);
            }
        }
        // the Latin c and the Cyrillic es look alike and are not the same
        assert_ne!('c', 'с');
    }

    #[test]
    fn the_keys_that_are_not_letters() {
        assert_eq!(key(' '), Action::Dodge(0, 0));
        assert_eq!(key('?'), Action::Help);
        assert_eq!(key('+'), Action::Brighter);
        assert_eq!(key('-'), Action::Darker);
        assert_eq!(key('<'), Action::Volume(-1));
        assert_eq!(key('>'), Action::Volume(1));
        assert_eq!(key('7'), Action::None);
        assert_eq!(key('я'), Action::None);
        let ctrl = |ch| map_key(&KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL));
        assert_eq!(ctrl('c'), Action::QuitNow);
        assert_eq!(ctrl('C'), Action::QuitNow);
        assert_eq!(ctrl('с'), Action::QuitNow);
        assert_eq!(key('q'), Action::Quit);
        let shift = |code| map_key(&KeyEvent::new(code, KeyModifiers::SHIFT));
        assert_eq!(shift(KeyCode::Left), Action::Dodge(-1, 0));
        assert_eq!(shift(KeyCode::Char('W')), Action::Move(0, -1));
    }
}
