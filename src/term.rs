//! Terminal output.
//!
//! The screen is a grid of cells. A pixel cell is the upper half block
//! character: its foreground color is the top pixel and its background color
//! is the bottom pixel, so every cell shows two vertical pixels. Text cells
//! (HUD, dialogue) hold a plain ASCII character instead.
//!
//! `present` only re-sends cells that changed since the last frame and
//! merges color escapes, which keeps the byte stream small enough for
//! smooth animation. Colors go out either as 24 bit truecolor
//! (38;2 / 48;2) or as the xterm 256 color palette (38;5 / 48;5) with a
//! light ordered dither.

use crate::engine::Rgb;
use std::fmt::Write as FmtWrite;
use std::io::{self, Write};

/// U+2580 UPPER HALF BLOCK. Written as an escape so the source stays ASCII.
pub const HALF: char = '\u{2580}';

/// U+2584 LOWER HALF BLOCK: the same two pixels as HALF with the colors the
/// other way round. `present` writes whichever of the two needs fewer color
/// changes; a cell of one color is a space on that color.
pub const LOWER: char = '\u{2584}';

/// A frame is sent as one synchronized update (DEC mode 2026): a terminal
/// that knows the mode shows it whole, never half drawn, however it reads
/// it in; any other passes the two marks over.
pub const SYNC_BEGIN: &str = "\x1b[?2026h";
pub const SYNC_END: &str = "\x1b[?2026l";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorMode {
    TrueColor,
    Ansi256,
}

impl ColorMode {
    /// Guess the best mode from the environment.
    pub fn detect() -> ColorMode {
        let get = |k: &str| std::env::var(k).unwrap_or_default().to_lowercase();
        let ct = get("COLORTERM");
        if ct.contains("truecolor") || ct.contains("24bit") {
            return ColorMode::TrueColor;
        }
        let term = get("TERM");
        let truecolor_terms = [
            "truecolor",
            "24bit",
            "direct",
            "kitty",
            "alacritty",
            "wezterm",
            "foot",
            "ghostty",
        ];
        if truecolor_terms.iter().any(|t| term.contains(t)) {
            return ColorMode::TrueColor;
        }
        if std::env::var("WT_SESSION").is_ok() {
            return ColorMode::TrueColor; // Windows Terminal
        }
        let prog = get("TERM_PROGRAM");
        let truecolor_progs = [
            "iterm", "vscode", "wezterm", "hyper", "ghostty", "tabby", "rio",
        ];
        if truecolor_progs.iter().any(|t| prog.contains(t)) {
            return ColorMode::TrueColor;
        }
        ColorMode::Ansi256
    }

    pub fn label(self) -> &'static str {
        match self {
            ColorMode::TrueColor => "truecolor",
            ColorMode::Ansi256 => "256 colors",
        }
    }

    pub fn toggled(self) -> ColorMode {
        match self {
            ColorMode::TrueColor => ColorMode::Ansi256,
            ColorMode::Ansi256 => ColorMode::TrueColor,
        }
    }
}

/// One terminal cell. `fg` / `bg` are already encoded for the color mode
/// (packed 0xRRGGBB for truecolor, palette index for 256 colors).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub ch: char,
    pub fg: u32,
    pub bg: u32,
}

pub struct Screen {
    pub cols: i32,
    pub rows: i32,
    pub mode: ColorMode,
    cells: Vec<Cell>,
    prev: Vec<Option<Cell>>,
    out: String,
    full: bool,
    /// the colors the terminal writes with now, and where its cursor is,
    /// after the last frame (None: not known)
    pen: (Option<u32>, Option<u32>, Option<(i32, i32)>),
}

impl Screen {
    pub fn new(cols: i32, rows: i32, mode: ColorMode) -> Screen {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let n = (cols * rows) as usize;
        let blank = Cell {
            ch: ' ',
            fg: 0,
            bg: 0,
        };
        Screen {
            cols,
            rows,
            mode,
            cells: vec![blank; n],
            prev: vec![None; n],
            out: String::with_capacity(1 << 18),
            full: true,
            pen: (None, None, None),
        }
    }

    pub fn resize(&mut self, cols: i32, rows: i32) {
        let mode = self.mode;
        *self = Screen::new(cols, rows, mode);
    }

    pub fn set_mode(&mut self, mode: ColorMode) {
        if mode != self.mode {
            self.mode = mode;
            self.full = true;
        }
    }

    pub fn clear(&mut self) {
        let b = self.encode(Rgb::BLACK, -1, 0);
        for c in self.cells.iter_mut() {
            *c = Cell {
                ch: ' ',
                fg: b,
                bg: b,
            };
        }
    }

    /// Encode a color for the current mode. `dx`/`dy` are pixel coordinates
    /// used for dithering in 256 color mode (pass dx < 0 for no dither).
    pub fn encode(&self, c: Rgb, dx: i32, dy: i32) -> u32 {
        match self.mode {
            ColorMode::TrueColor => {
                let [r, g, b] = c.to_u8();
                ((r as u32) << 16) | ((g as u32) << 8) | b as u32
            }
            ColorMode::Ansi256 => to_xterm256(c, dx, dy),
        }
    }

    #[inline]
    fn set(&mut self, col: i32, row: i32, cell: Cell) {
        if col >= 0 && row >= 0 && col < self.cols && row < self.rows {
            self.cells[(row * self.cols + col) as usize] = cell;
        }
    }

    /// A pixel cell: two vertically stacked pixels.
    pub fn pixel_pair(&mut self, col: i32, row: i32, top: Rgb, bottom: Rgb) {
        let fg = self.encode(top, col, row * 2);
        let bg = self.encode(bottom, col, row * 2 + 1);
        self.set(col, row, Cell { ch: HALF, fg, bg });
    }

    /// A text cell. Anything that is not printable ASCII becomes '?'.
    pub fn put_char(&mut self, col: i32, row: i32, ch: char, fg: Rgb, bg: Rgb) {
        let ch = if printable(ch) { ch } else { '?' };
        let fg = self.encode(fg, -1, 0);
        let bg = self.encode(bg, -1, 0);
        self.set(col, row, Cell { ch, fg, bg });
    }

    pub fn put_str(&mut self, col: i32, row: i32, s: &str, fg: Rgb, bg: Rgb) -> i32 {
        let mut n = 0;
        for (k, ch) in s.chars().enumerate() {
            self.put_char(col + k as i32, row, ch, fg, bg);
            n += 1;
        }
        n
    }

    fn similar(&self, a: Cell, b: Cell) -> bool {
        if a.ch != b.ch {
            return false;
        }
        match self.mode {
            ColorMode::Ansi256 => a.fg == b.fg && a.bg == b.bg,
            ColorMode::TrueColor => {
                if a.ch != HALF {
                    return a == b;
                }
                close_rgb(a.fg, b.fg) && close_rgb(a.bg, b.bg)
            }
        }
    }

    fn push_color(&mut self, v: u32, fg: bool) {
        self.out.push_str(if fg { "38;" } else { "48;" });
        match self.mode {
            ColorMode::TrueColor => {
                self.out.push_str("2;");
                push_num(&mut self.out, (v >> 16) & 255);
                self.out.push(';');
                push_num(&mut self.out, (v >> 8) & 255);
                self.out.push(';');
                push_num(&mut self.out, v & 255);
            }
            ColorMode::Ansi256 => {
                self.out.push_str("5;");
                push_num(&mut self.out, v);
            }
        }
    }

    /// Send all changed cells to the terminal.
    ///
    /// The colors are most of what is sent (a color is up to 19 bytes), so
    /// each cell is written the way that needs the fewest color changes: an
    /// upper half block with the top pixel as the foreground, or a lower half
    /// block with the colors the other way round, or, for a cell of one
    /// color, a space on that color (a space needs no foreground at all).
    /// What the terminal shows is the same either way. The cursor skips
    /// along a row with a short move, and the colors and the cursor the
    /// terminal was left with at the end of the last frame are remembered.
    pub fn present<W: Write>(&mut self, w: &mut W) -> io::Result<()> {
        self.out.clear();
        self.out.push_str(SYNC_BEGIN);
        if self.full {
            self.out.push_str("\x1b[0m\x1b[2J");
            for p in self.prev.iter_mut() {
                *p = None;
            }
            self.full = false;
            self.pen = (None, None, None);
        }
        let (mut cur_fg, mut cur_bg, mut cursor) = self.pen;
        for row in 0..self.rows {
            for col in 0..self.cols {
                let i = (row * self.cols + col) as usize;
                let c = self.cells[i];
                if let Some(p) = self.prev[i] {
                    if self.similar(p, c) {
                        continue;
                    }
                }
                if cursor != Some((col, row)) {
                    match cursor {
                        // further along the same row: a short move
                        Some((cc, cr)) if cr == row && cc < col => {
                            self.out.push_str("\x1b[");
                            if col - cc > 1 {
                                push_num(&mut self.out, (col - cc) as u32);
                            }
                            self.out.push('C');
                        }
                        _ => {
                            self.out.push_str("\x1b[");
                            push_num(&mut self.out, (row + 1) as u32);
                            self.out.push(';');
                            push_num(&mut self.out, (col + 1) as u32);
                            self.out.push('H');
                        }
                    }
                }
                // the letter to write, its foreground (None: any will do)
                // and its background
                let (ch, want_fg, want_bg) = if c.ch == HALF {
                    if c.fg == c.bg {
                        (' ', None, c.bg)
                    } else {
                        let keep = u8::from(cur_fg != Some(c.fg)) + u8::from(cur_bg != Some(c.bg));
                        let swap = u8::from(cur_fg != Some(c.bg)) + u8::from(cur_bg != Some(c.fg));
                        if swap < keep {
                            (LOWER, Some(c.bg), c.fg)
                        } else {
                            (HALF, Some(c.fg), c.bg)
                        }
                    }
                } else if c.ch == ' ' {
                    (' ', None, c.bg)
                } else {
                    (c.ch, Some(c.fg), c.bg)
                };
                let need_fg = want_fg.is_some() && want_fg != cur_fg;
                let need_bg = cur_bg != Some(want_bg);
                if need_fg || need_bg {
                    self.out.push_str("\x1b[");
                    if let (true, Some(f)) = (need_fg, want_fg) {
                        self.push_color(f, true);
                        cur_fg = Some(f);
                    }
                    if need_bg {
                        if need_fg {
                            self.out.push(';');
                        }
                        self.push_color(want_bg, false);
                        cur_bg = Some(want_bg);
                    }
                    self.out.push('m');
                }
                self.out.push(ch);
                self.prev[i] = Some(c);
                cursor = Some((col + 1, row));
            }
        }
        self.pen = (cur_fg, cur_bg, cursor);
        // nothing changed: nothing is sent, not even the marks
        if self.out.len() > SYNC_BEGIN.len() {
            self.out.push_str(SYNC_END);
            w.write_all(self.out.as_bytes())?;
            w.flush()?;
        }
        Ok(())
    }

    /// The text on the screen, row by row (pixels are spaces).
    #[cfg(test)]
    pub fn text_rows(&self) -> Vec<String> {
        (0..self.rows)
            .map(|r| {
                (0..self.cols)
                    .map(|c| {
                        let ch = self.cells[(r * self.cols + c) as usize].ch;
                        if ch == HALF {
                            ' '
                        } else {
                            ch
                        }
                    })
                    .collect()
            })
            .collect()
    }

    /// Plain text dump of the cell grid (used by the --snapshot tool).
    /// Format: "cols rows" then one line per cell: "<char code> <fg> <bg>".
    pub fn dump(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "{} {}", self.cols, self.rows);
        for c in &self.cells {
            let _ = writeln!(s, "{} {:06x} {:06x}", c.ch as u32, c.fg, c.bg);
        }
        s
    }
}

/// A number in decimal, as `write!` would write it.
fn push_num(out: &mut String, mut v: u32) {
    let mut digits = [0u8; 10];
    let mut n = 0;
    loop {
        digits[n] = b'0' + (v % 10) as u8;
        n += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    for d in digits[..n].iter().rev() {
        out.push(*d as char);
    }
}

fn close_rgb(x: u32, y: u32) -> bool {
    let d = |s: u32| (((x >> s) & 255) as i32 - ((y >> s) & 255) as i32).abs();
    d(16) <= 2 && d(8) <= 2 && d(0) <= 2
}

/// Map a color to the xterm 256 palette (6x6x6 cube or 24 step gray ramp),
/// with a small 4x4 ordered dither so dark gradients do not band as badly.
fn to_xterm256(c: Rgb, dx: i32, dy: i32) -> u32 {
    const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    const LV: [f32; 6] = [0.0, 95.0, 135.0, 175.0, 215.0, 255.0];
    let t = if dx >= 0 {
        (BAYER[(dy & 3) as usize][(dx & 3) as usize] as f32 + 0.5) / 16.0 - 0.5
    } else {
        0.0
    };
    let amp = 0.035;
    let r = (c.r + t * amp).clamp(0.0, 1.0) * 255.0;
    let g = (c.g + t * amp).clamp(0.0, 1.0) * 255.0;
    let b = (c.b + t * amp).clamp(0.0, 1.0) * 255.0;
    let q = |v: f32| -> usize {
        if v < 48.0 {
            0
        } else if v < 115.0 {
            1
        } else {
            (((v - 35.0) / 40.0) as usize).min(5)
        }
    };
    let (ri, gi, bi) = (q(r), q(g), q(b));
    let dist = |x: f32, y: f32, z: f32| {
        let (dr, dg, db) = (r - x, g - y, b - z);
        2.0 * dr * dr + 4.0 * dg * dg + 3.0 * db * db
    };
    let cube_d = dist(LV[ri], LV[gi], LV[bi]);
    let avg = (r + g + b) / 3.0;
    let gidx = ((avg - 8.0) / 10.0).round().clamp(0.0, 23.0) as u32;
    let gv = 8.0 + 10.0 * gidx as f32;
    let gray_d = dist(gv, gv, gv);
    if gray_d < cube_d {
        232 + gidx
    } else {
        16 + 36 * ri as u32 + 6 * gi as u32 + bi as u32
    }
}

/// The letters the vale can write: plain ASCII, the Latin-1 letters of
/// German and Spanish, Cyrillic, and a few marks of punctuation. Anything
/// else (emoji, box art that would break the grid) becomes '?'.
pub fn printable(ch: char) -> bool {
    match ch {
        ' '..='~' => true,
        '\u{00C0}'..='\u{00FF}' => ch != '\u{00D7}' && ch != '\u{00F7}',
        '\u{0400}'..='\u{045F}' => true,
        '¡' | '¿' | '«' | '»' | '–' | '—' | '‘' | '’' | '‚' | '“' | '”' | '„' | '…' => {
            true
        }
        _ => ch == HALF || ch == LOWER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A terminal, as much of one as `present` uses: the cursor (H, C), the
    /// colors (m), clearing (2J), letters; the modes (?7l and the like) are
    /// passed over.
    struct Term {
        cols: i32,
        rows: i32,
        cells: Vec<(char, Option<u32>, Option<u32>)>,
        x: i32,
        y: i32,
        fg: Option<u32>,
        bg: Option<u32>,
    }

    impl Term {
        fn new(cols: i32, rows: i32) -> Term {
            Term {
                cols,
                rows,
                cells: vec![(' ', None, None); (cols * rows) as usize],
                x: 0,
                y: 0,
                fg: None,
                bg: None,
            }
        }

        fn feed(&mut self, s: &str) {
            let ch: Vec<char> = s.chars().collect();
            let mut i = 0;
            while i < ch.len() {
                if ch[i] != '\x1b' {
                    if self.x >= 0 && self.x < self.cols && self.y >= 0 && self.y < self.rows {
                        self.cells[(self.y * self.cols + self.x) as usize] =
                            (ch[i], self.fg, self.bg);
                    }
                    self.x = (self.x + 1).min(self.cols - 1);
                    i += 1;
                    continue;
                }
                assert_eq!(ch[i + 1], '[');
                let mut j = i + 2;
                while !ch[j].is_ascii_alphabetic() {
                    j += 1;
                }
                let params: String = ch[i + 2..j].iter().collect();
                let n: Vec<u32> = if params.starts_with('?') {
                    Vec::new()
                } else {
                    params
                        .split(';')
                        .filter(|p| !p.is_empty())
                        .map(|p| p.parse().unwrap())
                        .collect()
                };
                match ch[j] {
                    'H' => {
                        self.y = n[0] as i32 - 1;
                        self.x = n[1] as i32 - 1;
                    }
                    'C' => {
                        self.x =
                            (self.x + n.first().copied().unwrap_or(1) as i32).min(self.cols - 1)
                    }
                    'J' => {
                        for c in self.cells.iter_mut() {
                            *c = (' ', None, None);
                        }
                    }
                    'm' => {
                        let mut k = 0;
                        while k < n.len() {
                            match n[k] {
                                0 => {
                                    self.fg = None;
                                    self.bg = None;
                                    k += 1;
                                }
                                38 | 48 => {
                                    let (v, len) = if n[k + 1] == 2 {
                                        ((n[k + 2] << 16) | (n[k + 3] << 8) | n[k + 4], 5)
                                    } else {
                                        (n[k + 2], 3)
                                    };
                                    if n[k] == 38 {
                                        self.fg = Some(v);
                                    } else {
                                        self.bg = Some(v);
                                    }
                                    k += len;
                                }
                                x => panic!("a color the terminal does not know: {}", x),
                            }
                        }
                    }
                    'h' | 'l' => {}
                    x => panic!("an escape the terminal does not know: {}", x),
                }
                i = j + 1;
            }
        }
    }

    /// What `present` sends shows each cell as it was last sent: the two
    /// pixels of a pixel cell in their colors, whichever glyph it was written
    /// with, and a letter in its colors (a space only needs its background).
    fn check(scr: &Screen, term: &Term, what: &str) {
        assert_eq!((scr.cols, scr.rows), (term.cols, term.rows));
        for (i, p) in scr.prev.iter().enumerate() {
            let Some(p) = p else { continue };
            let (g, fg, bg) = term.cells[i];
            if p.ch == HALF {
                let (top, bottom) = match g {
                    HALF => (fg, bg),
                    LOWER => (bg, fg),
                    ' ' => (bg, bg),
                    x => panic!("{}: a pixel cell written as {:?}", what, x),
                };
                assert_eq!(
                    (top, bottom),
                    (Some(p.fg), Some(p.bg)),
                    "{}: cell {} shows other colors",
                    what,
                    i
                );
            } else if p.ch == ' ' {
                assert_eq!((g, bg), (' ', Some(p.bg)), "{}: cell {}", what, i);
            } else {
                assert_eq!(
                    (g, fg, bg),
                    (p.ch, Some(p.fg), Some(p.bg)),
                    "{}: cell {}",
                    what,
                    i
                );
            }
        }
    }

    /// Frames of the game, sent and played back on a terminal: after every
    /// frame the terminal shows exactly what was sent, in both color modes,
    /// through a change of the window's size and of the color mode; and
    /// every frame goes as one synchronized update.
    #[test]
    fn the_terminal_shows_what_was_sent() {
        use crate::game::{Difficulty, Game};
        use crate::input::Action;
        use crate::render::Renderer;
        for mode in [ColorMode::TrueColor, ColorMode::Ansi256] {
            for scene in [
                "wild", "fx_fight", "dialogue", "fennight", "journal", "title", "map", "drought",
            ] {
                let mut g = Game::new(Difficulty::Medium, mode, 1.0);
                g.debug_scene(scene);
                let (mut cols, mut rows) = (100, 28);
                let mut scr = Screen::new(cols, rows, mode);
                let mut term = Term::new(cols, rows);
                let mut r = Renderer::new();
                for k in 0..40 {
                    if k == 20 {
                        // the window changes its size
                        cols = 83;
                        rows = 26;
                        scr.resize(cols, rows);
                        term = Term::new(cols, rows);
                    }
                    if k == 30 {
                        scr.set_mode(mode.toggled());
                    }
                    g.handle(Action::Move(1, 0));
                    g.update(1.0 / 30.0);
                    r.draw(&g, &mut scr);
                    g.apply_seen(&r.seen);
                    let mut sink: Vec<u8> = Vec::new();
                    scr.present(&mut sink).unwrap();
                    let sent = String::from_utf8(sink).unwrap();
                    // one synchronized update, whole, or nothing at all
                    if !sent.is_empty() {
                        assert!(sent.starts_with(SYNC_BEGIN) && sent.ends_with(SYNC_END));
                        assert_eq!(sent.matches("\x1b[?2026").count(), 2);
                    }
                    term.feed(&sent);
                    check(&scr, &term, &format!("{} {:?} frame {}", scene, mode, k));
                    g.sounds.clear();
                }
            }
        }
    }

    #[test]
    fn numbers_are_written_as_write_writes_them() {
        for v in [
            0u32,
            1,
            9,
            10,
            99,
            100,
            255,
            256,
            999,
            1000,
            65535,
            4_294_967_295,
        ] {
            let mut s = String::new();
            push_num(&mut s, v);
            assert_eq!(s, v.to_string());
        }
    }
}
