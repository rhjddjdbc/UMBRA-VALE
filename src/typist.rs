//! How the words of a conversation come onto the page: key by key, the way
//! someone types on a typewriter, and never twice at the same pace.
//!
//! The letters of a word come in a run: quick when the two hands take
//! turns, slower when one finger has to go from key to key, a little slow
//! at the start of a word and quicker once it is under way. The thumb hits
//! the space bar quickly, and the next word takes a moment to begin: the
//! longer it is, the longer the moment, and a capital wants the shift key
//! first. A comma is a short pause, the end of a sentence a breath, dots
//! one after another are set down one by one. Now and then the typist stops
//! to think, before a word or in the middle of a long one, and the pace
//! drifts from word to word: some phrases come quicker than others.
//!
//! Everyone types in a hand of their own (`Hand`): faster or slower, even
//! or unsteady, sure of their words or not. The same page is always typed
//! alike: its dice are the page itself.
//!
//! Every key is heard (`audio::Key`): a letter, a capital (the shift key
//! first), the space bar, a mark. In a quick run not every letter is a
//! sound of its own, as fast typing runs together into a rattle, and a key
//! struck after a pause is struck harder than one in the middle of a run.

use crate::audio::Key;
use crate::engine::Rng;

/// The typist's hands on the keys, before the first letter of a page.
pub const START: f32 = 0.1;

/// One key after another in an even run, in seconds: about sixty a second,
/// quicker than anyone types, but a conversation must not keep you waiting.
const KEY: f32 = 0.017;

/// How someone types.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// 1 as most do; more is slower
    pub tempo: f32,
    /// how unlike one key is to the next (0 would be a machine)
    pub jitter: f32,
    /// how often they stop to think before a word
    pub think: f32,
}

impl Hand {
    pub const fn new(tempo: f32, jitter: f32, think: f32) -> Hand {
        Hand {
            tempo,
            jitter,
            think,
        }
    }
}

/// Someone typing a page: their dice, the pace of the moment, and how far
/// into the word at hand they are.
pub struct Typist {
    rng: Rng,
    /// the pace of the moment, as a power of e (0: their own pace)
    flow: f32,
    /// letters typed of the word at hand
    run: usize,
}

impl Typist {
    /// The typist of page `index`, whose text is `page`.
    pub fn new(page: &str, index: usize) -> Typist {
        Typist {
            rng: Rng::new(seed(page, index)),
            flow: 0.0,
            run: 0,
        }
    }

    /// Seconds from typing `c` until the next character appears; `rest` is
    /// what is left of the page after `c`.
    pub fn after(&mut self, c: char, rest: &str, hand: Hand) -> f32 {
        let r = &mut self.rng;
        let next = rest.chars().next();
        // the letters still to come of the word that `rest` begins with
        let to_come = || rest.chars().take_while(|c| c.is_alphanumeric()).count();
        // one key: never twice alike
        let key = KEY * (hand.jitter * gauss(r)).exp();
        let t = if c.is_alphanumeric() {
            self.run += 1;
            match next {
                Some(n) if n.is_alphanumeric() => {
                    let into = match self.run {
                        1 => 1.1,
                        2 | 3 => 1.0,
                        _ => 0.9,
                    };
                    let mut t = key * pair(c, n) * into;
                    if c.is_ascii_digit() || n.is_ascii_digit() {
                        t *= 1.2; // up to the row of numbers
                    }
                    // in the middle of a long word, now and then: how is it
                    // spelt?
                    let left = to_come();
                    if self.run >= 3
                        && left >= 3
                        && self.run + left >= 8
                        && r.chance(hand.think * 0.25)
                    {
                        t += between(r, 0.05, 0.12);
                    }
                    t
                }
                // the thumb is on the space bar quickly after a word
                Some(' ') | None => key * 0.9,
                // a mark after a word
                Some(_) => key * 1.25,
            }
        } else {
            self.run = 0;
            match c {
                // dots one after another, each one set down
                '.' if next == Some('.') => key + between(r, 0.07, 0.12),
                // the end of a sentence: a breath before the next one
                '.' | '!' | '?' | '…' if ends(next) => {
                    let mut p = key + between(r, 0.18, 0.3);
                    if r.chance(hand.think * 1.5) {
                        p += between(r, 0.1, 0.25);
                    }
                    p
                }
                ',' | ';' | ':' => key + between(r, 0.08, 0.14),
                '—' | '–' => key + between(r, 0.07, 0.12),
                ' ' => {
                    // the pace drifts from word to word
                    self.flow = 0.75 * self.flow + 0.08 * gauss(r);
                    // the next word takes a moment to begin, the longer the
                    // longer, and a capital wants the shift key first
                    let len = to_come();
                    let mut p = key + between(r, 0.012, 0.035) + 0.0025 * len.min(12) as f32;
                    if next.is_some_and(char::is_uppercase) {
                        p += 0.035;
                    }
                    // and now and then the typist stops to think
                    if r.chance(hand.think * (0.5 + len as f32 / 8.0)) {
                        p += between(r, 0.1, 0.3);
                    }
                    p
                }
                _ => key * 1.25,
            }
        };
        t * hand.tempo * self.flow.exp()
    }
}

/// Whether `next` (the character after a stop) ends a sentence there.
fn ends(next: Option<char>) -> bool {
    matches!(
        next,
        None | Some(' ' | '"' | '\'' | ')' | '»' | '«' | '“' | '”' | '„')
    )
}

/// The time from one letter of a word to the next, against an even run:
/// two hands one after the other are quick, one finger on two keys slow.
fn pair(c: char, n: char) -> f32 {
    if c.to_lowercase().eq(n.to_lowercase()) {
        return 0.9; // the same key again
    }
    match (finger(c), finger(n)) {
        (Some(a), Some(b)) if a / 4 != b / 4 => 0.82,
        (Some(a), Some(b)) if a == b => 1.3,
        (Some(_), Some(_)) => 1.0,
        _ => 1.1,
    }
}

/// The finger that types `c` (0 to 3 the left hand from the little finger
/// in, 4 to 7 the right hand from the forefinger out), on the keyboards of
/// the four languages; None for what has no key of its own.
fn finger(c: char) -> Option<u8> {
    let c = c.to_lowercase().next()?;
    Some(match c {
        // the Latin keyboards, their accents, and the German and Spanish
        // letters out at the little finger
        'q' | 'a' | 'z' | '1' | 'á' | 'à' | 'â' => 0,
        'w' | 's' | 'x' | '2' => 1,
        'e' | 'd' | 'c' | '3' | 'é' | 'è' | 'ê' | 'ç' => 2,
        'r' | 'f' | 'v' | 't' | 'g' | 'b' | '4' | '5' => 3,
        'y' | 'h' | 'n' | 'u' | 'j' | 'm' | '6' | '7' | 'ú' | 'ù' | 'û' => 4,
        'i' | 'k' | '8' | 'í' | 'ì' | 'î' => 5,
        'o' | 'l' | '9' | 'ó' | 'ò' | 'ô' => 6,
        'p' | '0' | 'ä' | 'ö' | 'ü' | 'ß' | 'ñ' => 7,
        // the Russian one
        'й' | 'ф' | 'я' | 'ё' => 0,
        'ц' | 'ы' | 'ч' => 1,
        'у' | 'в' | 'с' => 2,
        'к' | 'е' | 'а' | 'п' | 'м' | 'и' => 3,
        'н' | 'г' | 'р' | 'о' | 'т' | 'ь' => 4,
        'ш' | 'л' | 'б' => 5,
        'щ' | 'д' | 'ю' => 6,
        'з' | 'х' | 'ъ' | 'ж' | 'э' => 7,
        _ => return None,
    })
}

/// A number near 0, most often within ±1, now and then ±2 (a bell curve
/// near enough).
fn gauss(r: &mut Rng) -> f32 {
    (r.f32() + r.f32() + r.f32() - 1.5) * 2.0
}

fn between(r: &mut Rng, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * r.f32()
}

/// The kind of key that types `c`, after `prev` (None: no key types it). A
/// capital after a capital is typed with the shift key still held.
pub fn key_of(c: char, prev: Option<char>) -> Option<Key> {
    if c == ' ' {
        Some(Key::Space)
    } else if c.is_whitespace() || c.is_control() {
        None
    } else if c.is_uppercase() {
        if prev.is_some_and(char::is_uppercase) {
            Some(Key::Letter)
        } else {
            Some(Key::Capital)
        }
    } else if c.is_alphanumeric() {
        Some(Key::Letter)
    } else {
        Some(Key::Mark)
    }
}

/// A seed for the typing of a page: the page itself and where it stands.
pub fn seed(page: &str, index: usize) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325 ^ index as u64;
    for b in page.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

/// Whether a key is heard on its own, `since` seconds after the last key
/// that was: the space bar and the shift key always are; in a quick run of
/// letters every key is not.
pub fn heard(k: Key, since: f32) -> bool {
    match k {
        Key::Letter | Key::Mark => since >= 0.045,
        Key::Capital | Key::Space => since >= 0.015,
    }
}

/// How hard a key is struck after a pause of `before` seconds: as in any
/// run of keys, and up to a fifth harder after a breath.
pub fn accent(before: f32) -> f32 {
    1.0 + 0.2 * ((before - 0.03) / 0.22).clamp(0.0, 1.0)
}

/// The whole page typed out: when each character appears (seconds from the
/// start of the page), the character, and the pause before it.
pub fn typed(page: &str, index: usize, hand: Hand) -> Vec<(f32, char, f32)> {
    let mut ty = Typist::new(page, index);
    let mut t = START;
    let mut before = START;
    let mut out = Vec::with_capacity(page.len());
    for (i, c) in page.char_indices() {
        out.push((t, c, before));
        before = ty.after(c, &page[i + c.len_utf8()..], hand);
        t += before;
    }
    out
}
