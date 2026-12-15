//! Everything drawn on top of the world: framed panels, dialogue (with the
//! choice at the very end), the pack, the journal, the map, help, the HUD,
//! the title screen with its difficulty selector, death, both endings, and
//! the little painted portraits. Panels are half block pixel art; all text
//! is plain ASCII.

use crate::engine::*;
use crate::game::{self, Difficulty, Game};
use crate::lang::{self, tr, width as cw, Lang};
use crate::quest::{Flag, Item, Portrait, Side, SideState, Weapon, ENDING_LINES};
use crate::render::*;
use crate::sites::SiteKind;
use crate::sprites;
use crate::term::Screen;
use crate::wild;
use crate::world::{MapId, Tile};

impl Renderer {
    // -----------------------------------------------------------------------
    // Panels
    // -----------------------------------------------------------------------

    /// A framed panel covering cell rows top .. top+rows-1 and cell columns
    /// left .. left+cols-1. The frame is a one pixel line inside the outer
    /// half cells, so text rows top+1 .. top+rows-2 sit on a flat color.
    pub(crate) fn panel_px(&mut self, left: i32, top: i32, cols: i32, rows: i32) {
        let x0 = left;
        let x1 = left + cols - 1;
        let y0 = top * 2 + 1;
        let y1 = (top + rows) * 2 - 2;
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set_px(x, y, UI_BG);
            }
        }
        for x in x0..=x1 {
            self.set_px(x, y0, UI_FRAME);
            self.set_px(x, y1, UI_FRAME);
        }
        for y in y0..=y1 {
            self.set_px(x0, y, UI_FRAME);
            self.set_px(x1, y, UI_FRAME);
            self.set_px(x0 + 1, y, UI_FRAME_DARK);
            self.set_px(x1 - 1, y, UI_FRAME_DARK);
        }
        self.set_px(x0, y0, UI_BG);
        self.set_px(x1, y0, UI_BG);
        self.set_px(x0, y1, UI_BG);
        self.set_px(x1, y1, UI_BG);
    }

    // -----------------------------------------------------------------------
    // Dialogue
    // -----------------------------------------------------------------------

    fn dialogue_geom(lay: &Layout) -> (i32, i32, i32) {
        let rows = 7;
        (lay.rows - rows, rows, 1)
    }

    pub(crate) fn dialogue_px(&mut self, g: &Game, lay: &Layout) {
        let (top, rows, left) = Renderer::dialogue_geom(lay);
        self.panel_px(left, top, lay.cols - 2, rows);
        if let Some(d) = g.dialogue.as_ref() {
            draw_portrait(&mut self.portrait, d.script.portrait, g.time);
            let px = left + 3;
            let py = (top + 1) * 2;
            let (w, h) = (self.w, self.h);
            self.portrait.composite_at(&mut self.img, w, h, px, py);
            for x in px - 1..=px + 12 {
                self.set_px(x, py - 1, UI_FRAME_DARK);
                self.set_px(x, py + 10, UI_FRAME_DARK);
            }
        }
    }

    pub(crate) fn dialogue_text(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let d = match g.dialogue.as_ref() {
            Some(d) => d,
            None => return,
        };
        let (top, _rows, left) = Renderer::dialogue_geom(lay);
        let col = left + 18;
        let width = (lay.cols - col - 3).max(10) as usize;
        let name_col = match d.script.portrait {
            Portrait::Ysh => UI_TEAL,
            Portrait::Nhal => UI_WATER,
            Portrait::Sun => UI_AMBER,
            _ => UI_NAME,
        };
        self.text_bg(scr, lay, col, top + 1, &d.script.speaker, name_col, UI_BG);
        let page = &d.script.pages[d.page.min(d.script.pages.len() - 1)];
        let last = d.page + 1 >= d.script.pages.len();
        let choosing = last && !d.script.choices.is_empty();
        let max_lines = if choosing { 3 } else { 4 };
        let lines = wrap(page, width);
        let mut remaining = d.shown as usize;
        for (k, line) in lines.iter().take(max_lines).enumerate() {
            let len = line.chars().count();
            let n = len.min(remaining);
            remaining = remaining.saturating_sub(len + 1);
            self.text_bg(
                scr,
                lay,
                col,
                top + 2 + k as i32,
                &lang::take(line, n),
                UI_TEXT,
                UI_BG,
            );
        }
        let done = d.shown as usize >= page.chars().count();
        if choosing && done {
            let mut x = col;
            for (k, c) in d.script.choices.iter().enumerate() {
                let sel = k == d.choice;
                let s = if sel {
                    format!("> {} <", c.label)
                } else {
                    format!("  {}  ", c.label)
                };
                let fg = if sel {
                    UI_NAME * (0.8 + 0.2 * (g.time * 4.0).sin())
                } else {
                    UI_DIM
                };
                self.text_bg(scr, lay, x, top + 5, &s, fg, UI_BG);
                x += cw(&s) + 3;
            }
            let hint = tr(g.lang, "[A/D] choose  [E] decide");
            let hint = hint.as_str();
            self.text_bg(
                scr,
                lay,
                lay.cols - 3 - cw(hint),
                top + 1,
                hint,
                UI_DIM,
                UI_BG,
            );
        } else if done && ((g.time * 2.0) as i32) % 2 == 0 {
            let hint = tr(g.lang, if last { "[E] close" } else { "[E] next" });
            let hint = hint.as_str();
            self.text_bg(
                scr,
                lay,
                lay.cols - 3 - cw(hint),
                top + 1,
                hint,
                UI_DIM,
                UI_BG,
            );
        }
        if d.script.pages.len() > 1 {
            let pages = format!("{}/{}", d.page + 1, d.script.pages.len());
            self.text_bg(
                scr,
                lay,
                col + cw(&d.script.speaker) + 2,
                top + 1,
                &pages,
                UI_FAINT,
                UI_BG,
            );
        }
    }

    // -----------------------------------------------------------------------
    // The pack
    // -----------------------------------------------------------------------

    fn inventory_geom(lay: &Layout) -> (i32, i32, i32, i32) {
        let cols = (lay.cols - 10).min(70);
        let rows = (lay.rows - 2).min(19);
        ((lay.cols - cols) / 2, (lay.rows - rows) / 2, cols, rows)
    }

    pub(crate) fn inventory_px(&mut self, lay: &Layout) {
        let (left, top, cols, rows) = Renderer::inventory_geom(lay);
        self.panel_px(left, top, cols, rows);
    }

    pub(crate) fn inventory_text(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let (left, top, cols, rows) = Renderer::inventory_geom(lay);
        let x = left + 3;
        let l = g.lang;
        self.text_bg(scr, lay, x, top + 1, &tr(l, "YOUR PACK"), UI_NAME, UI_BG);
        let mut stats = tr(
            l,
            &format!(
                "Vigor {}/{}   Lantern {}%",
                g.player.hp,
                g.player.max_hp,
                (g.fuel_frac() * 100.0).round() as i32
            ),
        );
        if matches!(g.cur, MapId::Wild | MapId::Deep) {
            stats.push_str("   ");
            stats.push_str(&tr(
                l,
                &format!(
                    "Food {}%   Water {}%",
                    g.player.food.round() as i32,
                    g.player.water.round() as i32
                ),
            ));
        }
        self.text_bg(
            scr,
            lay,
            left + cols - 3 - cw(&stats),
            top + 1,
            &stats,
            UI_DIM,
            UI_BG,
        );
        let list_rows = (rows - 8).max(1) as usize;
        if g.inv.items.is_empty() {
            self.text_bg(
                scr,
                lay,
                x,
                top + 3,
                &tr(l, "Nothing but the lantern."),
                UI_DIM,
                UI_BG,
            );
        }
        let sel = g.inv_sel.min(g.inv.items.len().saturating_sub(1));
        // every row of the pack as it is said
        let names: Vec<String> = g
            .inv
            .items
            .iter()
            .map(|(item, n)| {
                let mut s = tr(l, item.name());
                if *n > 1 {
                    s.push_str(&format!(" x{}", n));
                }
                if *item == Item::Waterskin {
                    s.push_str(&format!(" ({}/3)", g.skin_sips));
                }
                if *item == Item::WoodsmanFlask {
                    s.push(' ');
                    s.push_str(&tr(l, if g.flask_full { "(full)" } else { "(empty)" }));
                }
                if Weapon::of(*item).is_some() && Weapon::of(*item) == Some(g.weapon()) {
                    s.push(' ');
                    s.push_str(&tr(l, "(in hand)"));
                }
                s
            })
            .collect();
        // two columns if the list is long and the names fit in them; on a
        // narrow screen one column that scrolls, so that no name is cut
        let per_col = list_rows;
        let col_w = (cols - 6) / 2;
        let widest = names.iter().map(|s| cw(s)).max().unwrap_or(0) + 2;
        let columns = if names.len() > per_col && widest < col_w {
            2
        } else {
            1
        };
        let shown = per_col * columns;
        let first = if names.len() <= shown {
            0
        } else if columns == 2 {
            ((sel / per_col).saturating_sub(1) * per_col).min(names.len() - shown)
        } else {
            (sel + 1).saturating_sub(per_col)
        };
        let row_w = if columns == 2 { col_w - 1 } else { cols - 6 };
        for (k, name) in names.iter().enumerate().skip(first).take(shown) {
            let slot = k - first;
            let cx = x + if slot >= per_col { col_w } else { 0 };
            let cy = top + 3 + (slot % per_col) as i32;
            let mark = if k == sel { "> " } else { "  " };
            let s = format!("{}{}", mark, name);
            let fg = if k == sel { UI_NAME } else { UI_TEXT };
            self.text_bg(scr, lay, cx, cy, &clip(&s, row_w as usize), fg, UI_BG);
        }
        // more above or below the rows that are shown
        let edge = left + cols - 4;
        if first > 0 {
            self.text_bg(scr, lay, edge, top + 3, "^", UI_DIM, UI_BG);
        }
        if first + shown < names.len() {
            let last = top + 2 + per_col.min(names.len()) as i32;
            self.text_bg(scr, lay, edge, last, "v", UI_DIM, UI_BG);
        }
        if let Some((item, _)) = g.inv.items.get(sel) {
            let lines = wrap(&tr(l, item.desc()), (cols - 8) as usize);
            for (k, l) in lines.iter().take(2).enumerate() {
                self.text_bg(scr, lay, x, top + rows - 4 + k as i32, l, UI_DIM, UI_BG);
            }
        }
        self.text_bg(
            scr,
            lay,
            x,
            top + rows - 2,
            &tr(l, "[W/S] choose   [E] use   [I] close"),
            UI_FAINT,
            UI_BG,
        );
    }

    // -----------------------------------------------------------------------
    // What stands over everything
    // -----------------------------------------------------------------------

    /// A line across the middle of the picture, over whatever is shown: the
    /// question before the game ends, or the world held still.
    pub(crate) fn banner(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let text = if g.quit_t > 0.0 {
            tr(g.lang, crate::game::QUIT_QUESTION)
        } else if g.paused {
            tr(g.lang, "PAUSED   [P] go on")
        } else if g.hold {
            tr(g.lang, "PAUSED")
        } else {
            return;
        };
        let text = clip(&text, (lay.cols - 8).max(4) as usize);
        let w = cw(&text) + 6;
        let left = lay.x0 + (lay.cols - w) / 2;
        let row = lay.y0 + lay.rows / 2;
        for c in left..left + w {
            // a thin frame: half a cell above and below the line
            scr.pixel_pair(c, row - 1, UI_FRAME, UI_BG);
            scr.put_char(c, row, ' ', UI_TEXT, UI_BG);
            scr.pixel_pair(c, row + 1, UI_BG, UI_FRAME);
        }
        scr.put_str(left + 3, row, &text, UI_AMBER, UI_BG);
    }

    // -----------------------------------------------------------------------
    // Help
    // -----------------------------------------------------------------------

    fn help_geom(lay: &Layout) -> (i32, i32, i32, i32) {
        let cols = (lay.cols - 4).min(80);
        let rows = (lay.rows - 1).min(22);
        ((lay.cols - cols) / 2, (lay.rows - rows) / 2, cols, rows)
    }

    pub(crate) fn help_px(&mut self, lay: &Layout) {
        let (left, top, cols, rows) = Renderer::help_geom(lay);
        self.panel_px(left, top, cols, rows);
    }

    pub(crate) fn help_text(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let geom = Renderer::help_geom(lay);
        let pages = help_pages(g.lang, lay);
        let close = if pages.len() > 1 {
            "[Esc] back"
        } else {
            "[E] or [Esc] to return"
        };
        self.panel_page(scr, lay, geom, HELP_MARGIN, &pages, g, close);
    }

    /// One page of a panel of pages (the help, the journal), and at its
    /// foot how to turn the page and how to close it.
    #[allow(clippy::too_many_arguments)]
    fn panel_page(
        &self,
        scr: &mut Screen,
        lay: &Layout,
        geom: (i32, i32, i32, i32),
        margin: i32,
        pages: &[Page],
        g: &Game,
        close: &str,
    ) {
        let (left, top, cols, rows) = geom;
        let (width, height) = panel_room(cols, rows, margin);
        let n = pages.len().max(1);
        let k = g.panel_page.min(n - 1);
        if let Some(page) = pages.get(k) {
            for (i, (s, c)) in page.iter().take(height).enumerate() {
                let t = clip(s, width);
                self.text_bg(scr, lay, left + 3, top + 1 + i as i32, &t, *c, UI_BG);
            }
        }
        let close = tr(g.lang, close);
        let foot = if n == 1 {
            close
        } else if k + 1 < n {
            format!("{} ({}/{})   {}", tr(g.lang, "[E] more"), k + 1, n, close)
        } else {
            format!("({}/{})   {}", k + 1, n, close)
        };
        let foot = clip(&foot, width);
        self.text_bg(scr, lay, left + 3, top + rows - 2, &foot, UI_FAINT, UI_BG);
    }

    // -----------------------------------------------------------------------
    // The journal
    // -----------------------------------------------------------------------

    fn journal_geom(lay: &Layout) -> (i32, i32, i32, i32) {
        let cols = (lay.cols - 4).min(84);
        let rows = (lay.rows - 1).min(24);
        ((lay.cols - cols) / 2, (lay.rows - rows) / 2, cols, rows)
    }

    pub(crate) fn journal_px(&mut self, lay: &Layout) {
        let (left, top, cols, rows) = Renderer::journal_geom(lay);
        self.panel_px(left, top, cols, rows);
    }

    pub(crate) fn journal_text(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let geom = Renderer::journal_geom(lay);
        let pages = journal_pages(g, lay);
        self.panel_page(scr, lay, geom, JOURNAL_MARGIN, &pages, g, "[J] close");
    }

    // -----------------------------------------------------------------------
    // The map
    // -----------------------------------------------------------------------

    fn map_geom(lay: &Layout) -> (i32, i32, i32, i32) {
        let cols = (lay.cols - 2).min(98);
        let rows = (lay.rows - 1).min(25);
        ((lay.cols - cols) / 2, (lay.rows - rows) / 2, cols, rows)
    }

    pub(crate) fn map_px(&mut self, g: &Game, lay: &Layout) {
        let (left, top, cols, rows) = Renderer::map_geom(lay);
        self.panel_px(left, top, cols, rows);
        let map = g.map();
        // pixel area inside the frame, between the title row and the legend
        let ax = left + 3;
        let ay = (top + 2) * 2;
        let aw = cols - 6;
        let ah = (rows - 4) * 2;
        if aw < 4 || ah < 4 {
            return;
        }
        let s = (map.w as f32 / aw as f32)
            .max(map.h as f32 / ah as f32)
            .max(0.01);
        let mw = (map.w as f32 / s) as i32;
        let mh = (map.h as f32 / s) as i32;
        let mx0 = ax + (aw - mw) / 2;
        let my0 = ay + (ah - mh) / 2;
        for py in 0..mh {
            for px in 0..mw {
                let tx = ((px as f32 + 0.5) * s) as i32;
                let ty = ((py as f32 + 0.5) * s) as i32;
                let c = if map.is_explored(tx, ty) {
                    map_color(g, map.get(tx, ty))
                } else {
                    rgb(0.03, 0.03, 0.04)
                };
                self.set_px(mx0 + px, my0 + py, c);
            }
        }
        let blink = ((g.time * 3.0) as i32) % 2 == 0;
        let to = |x: i32, y: i32| (mx0 + (x as f32 / s) as i32, my0 + (y as f32 / s) as i32);
        let dot = |r: &mut Renderer, x: i32, y: i32, c: Rgb| {
            let (sx, sy) = to(x, y);
            r.set_px(sx, sy, c);
            r.set_px(sx + 1, sy, c);
        };
        if g.cur == MapId::Over && g.quest.has(Flag::MarkersRevealed) {
            for sh in g
                .shrines
                .iter()
                .filter(|s| s.map == MapId::Over && !s.mimic)
            {
                dot(self, sh.x, sh.y, rgb(0.40, 0.60, 0.80));
            }
            for p in g.portals.iter().filter(|p| p.from == MapId::Over) {
                dot(self, p.fx, p.fy, rgb(0.85, 0.85, 0.85));
            }
            for d in g.digs.iter().filter(|d| d.map == MapId::Over && !d.dug) {
                dot(self, d.x, d.y, rgb(0.55, 0.40, 0.25));
            }
        }
        if g.cur == MapId::Wild {
            let (ax2, ay2) = g.altar;
            if map.is_explored(ax2, ay2) {
                dot(self, ax2, ay2, rgb(0.95, 0.90, 0.80));
            }
            for it in g
                .items
                .iter()
                .filter(|i| !i.taken && i.map == MapId::Wild && i.item == Item::Sunstone)
            {
                if map.is_explored(it.x, it.y) {
                    dot(self, it.x, it.y, rgb(1.0, 0.80, 0.40));
                }
            }
            for &(px, py) in g.pools.iter() {
                if map.is_explored(px, py) {
                    dot(self, px, py, rgb(0.40, 0.70, 0.95));
                }
            }
            // the places you have found; Lowfold's roofs can be seen from
            // anywhere once its lake is going
            for (k, st) in g.sites.iter().enumerate() {
                let seen = g.site_seen.get(k).copied().unwrap_or(false);
                let roofs = st.kind == SiteKind::Lowfold && g.drought >= 0.17;
                if seen || roofs {
                    dot(self, st.x, st.y, rgb(0.86, 0.80, 0.96));
                }
            }
        }
        if g.compass().is_some() && blink {
            if let Some((ox, oy)) = g.objective_point() {
                dot(self, ox, oy, UI_TEAL);
            }
        }
        if blink {
            dot(self, g.player.x, g.player.y, UI_AMBER);
        }
    }

    pub(crate) fn map_text(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let (left, top, cols, rows) = Renderer::map_geom(lay);
        let lg = g.lang;
        let title = tr(lg, g.map().id.name());
        self.text_bg(scr, lay, left + 3, top + 1, &title, UI_NAME, UI_BG);
        let mut parts: Vec<&str> = vec!["amber: you"];
        if g.compass().is_some() {
            parts.push("teal: what you seek");
        }
        if g.cur == MapId::Over && g.quest.has(Flag::MarkersRevealed) {
            parts.extend(["blue: shrines", "white: ways down", "brown: loose earth"]);
        }
        if g.cur == MapId::Wild {
            parts.extend(["gold: sunstones", "blue: deep pools", "pale: places"]);
        }
        // the legend stands at the foot, beside the key that closes the
        // map; what does not fit there stands at the top, beside the name
        let close = tr(lg, "[M] close");
        let close_x = left + cols - 3 - cw(&close);
        self.text_bg(scr, lay, close_x, top + rows - 2, &close, UI_FAINT, UI_BG);
        let parts: Vec<String> = parts.iter().map(|p| tr(lg, p)).collect();
        let foot_room = close_x - (left + 3) - 2;
        let mut foot = String::new();
        let mut k = 0;
        while k < parts.len() {
            let sep = if foot.is_empty() { 0 } else { 3 };
            if cw(&foot) + sep + cw(&parts[k]) > foot_room {
                break;
            }
            if sep > 0 {
                foot.push_str("   ");
            }
            foot.push_str(&parts[k]);
            k += 1;
        }
        self.text_bg(scr, lay, left + 3, top + rows - 2, &foot, UI_DIM, UI_BG);
        if k < parts.len() {
            let rest = parts[k..].join("   ");
            let room = (cols - 6 - cw(&title) - 3).max(0) as usize;
            let rest = clip(&rest, room);
            let x = left + cols - 3 - cw(&rest);
            self.text_bg(scr, lay, x, top + 1, &rest, UI_DIM, UI_BG);
        }
    }

    // -----------------------------------------------------------------------
    // Death
    // -----------------------------------------------------------------------

    fn dead_geom(lay: &Layout) -> (i32, i32, i32, i32) {
        let cols = 64.min(lay.cols - 4);
        let rows = 9;
        ((lay.cols - cols) / 2, (lay.rows - rows) / 2, cols, rows)
    }

    pub(crate) fn dead_px(&mut self, lay: &Layout) {
        let (left, top, cols, rows) = Renderer::dead_geom(lay);
        self.panel_px(left, top, cols, rows);
    }

    pub(crate) fn dead_text(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let (left, top, cols, _rows) = Renderer::dead_geom(lay);
        let lg = g.lang;
        let center = |s: &str| left + (cols - cw(s)) / 2;
        let a = tr(
            lg,
            if matches!(g.cur, MapId::Wild) {
                "THE VALE TAKES YOU"
            } else {
                "THE DARK TAKES YOU"
            },
        );
        self.text_bg(scr, lay, center(&a), top + 1, &a, UI_NAME, UI_BG);
        let b = clip(&tr(lg, &g.cause), (cols - 4) as usize);
        self.text_bg(scr, lay, center(&b), top + 3, &b, UI_TEXT, UI_BG);
        let c = tr(lg, "There is no saving. The vale forgets you.");
        self.text_bg(scr, lay, center(&c), top + 4, &c, UI_DIM, UI_BG);
        if let Some(s) = g.summary().first() {
            let s = clip(&tr(lg, s), (cols - 4) as usize);
            self.text_bg(scr, lay, center(&s), top + 5, &s, UI_FAINT, UI_BG);
        }
        if g.dead_t > 1.5 {
            let d = tr(lg, "[ENTER] begin again");
            self.text_bg(scr, lay, center(&d), top + 7, &d, UI_TEXT, UI_BG);
        }
    }

    // -----------------------------------------------------------------------
    // HUD
    // -----------------------------------------------------------------------

    fn bar(scr: &mut Screen, x: i32, y: i32, w: i32, frac: f32, on: Rgb, pulse: f32) {
        let filled = frac.clamp(0.0, 1.0) * w as f32;
        for k in 0..w {
            let fill = (filled - k as f32).clamp(0.0, 1.0);
            let (top, bot) = if fill > 0.0 {
                let a = on * ((0.45 + 0.55 * fill) * pulse);
                (a, a * 0.6)
            } else {
                (rgb(0.09, 0.09, 0.11), rgb(0.06, 0.06, 0.08))
            };
            scr.pixel_pair(x + k, y, top, bot);
        }
    }

    /// The row of a great foe: its name, how much of it is left, and what
    /// it is doing. What it is doing must be readable: on a narrow screen
    /// the bar shrinks first, and then the name goes.
    #[allow(clippy::too_many_arguments)]
    fn foe_row(
        scr: &mut Screen,
        x0: i32,
        y: i32,
        w: i32,
        name: (&str, Rgb),
        bar: (f32, Rgb, i32),
        state: &str,
    ) {
        let (frac, col, bar_max) = bar;
        let state_w = cw(state);
        let gap = if state_w > 0 { 2 } else { 0 };
        let room = w - 2;
        // the name in full, or the part before its comma ("YSH"), or none
        let short = name.0.split(',').next().unwrap_or("");
        let label = [name.0, short]
            .iter()
            .map(|n| format!("{} ", n))
            .find(|l| cw(l) + 8 + gap + state_w <= room)
            .unwrap_or_default();
        let bw = (room - cw(&label) - gap - state_w).clamp(8, bar_max);
        let mut c = x0 + 1;
        c += scr.put_str(c, y, &label, name.1, HUD_BG);
        Renderer::bar(scr, c, y, bw, frac, col, 1.0);
        c += bw + gap;
        let left = (x0 + w - 1 - c).max(0) as usize;
        scr.put_str(c, y, &clip(state, left), UI_DIM, HUD_BG);
    }

    pub(crate) fn hud(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let y = lay.y0 + lay.rows;
        let x0 = lay.x0;
        let w = lay.cols;
        for r in 0..HUD_ROWS {
            for c in 0..w {
                scr.put_char(x0 + c, y + r, ' ', UI_TEXT, HUD_BG);
            }
        }
        let survival = matches!(g.cur, MapId::Wild | MapId::Deep);
        let lg = g.lang;
        let label = |s: &str| format!("{} ", tr(lg, s));

        // Row 0: lantern, vigor, what you hold, (food, water), place or time.
        let step = if survival || g.player.max_hp > 12 {
            1
        } else {
            2
        };
        let held = g.weapon();
        let weapon = tr(lg, held.short());
        // The right end of the row, said in full and in two shorter ways:
        // in the open world the day, the hour and how much of the rivers is
        // left; anywhere else the name of the place.
        let rights: [String; 3] = if g.cur == MapId::Wild {
            let hr = wild::hour(g.day_t);
            let mins = (((hr - hr.floor()) * 6.0).floor() * 10.0) as u32;
            let clock = format!("{:02}:{:02}", hr.floor() as u32, mins);
            let day = tr(lg, &format!("DAY {} {}", g.stats.days.max(1), clock));
            if g.drought > 0.0 && g.quest.stage < crate::quest::stage::HEALED {
                let rivers = tr(
                    lg,
                    &format!("RIVERS {}%", ((1.0 - g.drought) * 100.0).round() as i32),
                );
                [
                    format!("{}  {}", day, rivers),
                    format!("{}  {}", clock, rivers),
                    rivers,
                ]
            } else {
                [day, clock.clone(), clock]
            }
        } else {
            let place = tr(lg, g.map().region(g.player.x, g.player.y).name());
            [place.clone(), place.clone(), place]
        };
        let (l_lantern, l_vigor) = (label("LANTERN"), label("VIGOR"));
        let (l_food, l_water) = (label("FOOD"), label("WATER"));
        // What the row holds, from the widest way of showing it to the
        // narrowest. Food and water are never left out: on a narrow screen
        // the bars shrink, then the lantern's number goes, then the name of
        // the weapon, then the right end is said shorter; then vigor is told
        // as a number instead of a row of marks, and only last of all is the
        // right end left out.
        #[derive(Clone, Copy)]
        struct Shape {
            /// the lantern's bar, and its number
            lantern: i32,
            pct: bool,
            weapon: bool,
            /// which way the right end is said, if at all
            right: Option<usize>,
            /// food and water bars
            bars: i32,
            /// vigor as a row of marks (or as "7/12")
            marks: bool,
        }
        let full = if survival { 10 } else { 20 };
        let shape = |lantern, pct, weapon, right, bars, marks| Shape {
            lantern,
            pct,
            weapon,
            right,
            bars,
            marks,
        };
        let shapes = [
            shape(full, true, true, Some(0), 6, true),
            shape(10, true, true, Some(0), 6, true),
            shape(10, true, true, Some(0), 5, true),
            shape(10, false, true, Some(0), 5, true),
            shape(8, false, true, Some(0), 5, true),
            shape(8, false, false, Some(0), 5, true),
            shape(8, false, false, Some(1), 5, true),
            shape(6, false, false, Some(1), 4, true),
            shape(6, false, false, Some(2), 4, true),
            shape(6, false, false, Some(2), 4, false),
            shape(6, false, false, None, 4, true),
            shape(6, false, false, None, 4, false),
        ];
        let vigor_n = format!("{}/{}", g.player.hp.max(0), g.player.max_hp);
        let need = |s: &Shape| {
            let mut n = 1 + cw(&l_lantern) + s.lantern + 1;
            n += if s.pct { 4 + 2 } else { 1 };
            n += cw(&l_vigor);
            n += if s.marks {
                g.player.max_hp * step
            } else {
                cw(&vigor_n)
            };
            if s.weapon {
                n += 2 + cw(&weapon);
            }
            if survival {
                n += 2 + cw(&l_food) + s.bars + 1 + cw(&l_water) + s.bars;
            }
            if let Some(k) = s.right {
                n += 2 + cw(&rights[k]);
            }
            n + 1
        };
        let chosen = shapes
            .iter()
            .copied()
            .find(|s| need(s) <= w)
            .unwrap_or(shapes[shapes.len() - 1]);
        let (bw, pct, wpn, place, fw) = (
            chosen.lantern,
            chosen.pct,
            chosen.weapon,
            chosen.right,
            chosen.bars,
        );
        let mut c = x0 + 1;
        c += scr.put_str(c, y, &l_lantern, UI_DIM, HUD_BG);
        let f = g.fuel_frac();
        let pulse = if f < 0.25 {
            0.6 + 0.4 * (g.time * 6.0).sin().abs()
        } else {
            1.0
        };
        let lantern_col = if g.moon_lantern {
            rgb(0.62, 0.72, 1.0)
        } else {
            rgb(1.0, 0.76, 0.40)
        };
        Renderer::bar(scr, c, y, bw, f, lantern_col, pulse);
        c += bw + 1;
        if pct {
            c += scr.put_str(
                c,
                y,
                &format!("{:>3}%", (f * 100.0).round() as i32),
                UI_AMBER,
                HUD_BG,
            );
            c += 2;
        } else {
            c += 1;
        }
        c += scr.put_str(c, y, &l_vigor, UI_DIM, HUD_BG);
        if chosen.marks {
            for k in 0..g.player.max_hp {
                let (top, bot) = if k < g.player.hp {
                    (rgb(0.66, 0.70, 0.76), rgb(0.44, 0.47, 0.54))
                } else {
                    (rgb(0.10, 0.10, 0.12), rgb(0.07, 0.07, 0.09))
                };
                scr.pixel_pair(c, y, top, bot);
                c += step;
            }
        } else {
            c += scr.put_str(c, y, &vigor_n, rgb(0.66, 0.70, 0.76), HUD_BG);
        }
        // what you hold
        if wpn {
            c += 2;
            let wc = match held {
                Weapon::Hands => UI_DIM,
                Weapon::GraveIron => rgb(0.66, 0.68, 0.72),
                Weapon::SilverKnife => rgb(0.90, 0.92, 0.96),
                Weapon::Oar => rgb(0.72, 0.56, 0.36),
                Weapon::Starforged => rgb(0.62, 0.80, 1.00),
            };
            c += scr.put_str(c, y, &weapon, wc, HUD_BG);
        }
        if survival {
            c += 2;
            c += scr.put_str(c, y, &l_food, UI_DIM, HUD_BG);
            let fp = if g.player.food < 20.0 {
                0.6 + 0.4 * (g.time * 5.0).sin().abs()
            } else {
                1.0
            };
            Renderer::bar(
                scr,
                c,
                y,
                fw,
                g.player.food / 100.0,
                rgb(0.85, 0.55, 0.30),
                fp,
            );
            c += fw + 1;
            c += scr.put_str(c, y, &l_water, UI_DIM, HUD_BG);
            let wp = if g.player.water < 20.0 {
                0.6 + 0.4 * (g.time * 5.0).sin().abs()
            } else {
                1.0
            };
            Renderer::bar(
                scr,
                c,
                y,
                fw,
                g.player.water / 100.0,
                rgb(0.45, 0.65, 0.95),
                wp,
            );
            c += fw;
        }
        if let Some(k) = place {
            let rx = x0 + w - 1 - cw(&rights[k]);
            if rx > c {
                scr.put_str(rx, y, &rights[k], UI_FAINT, HUD_BG);
            }
        }

        // Row 1: a god, a guardian, or the task (and the compass).
        let guardian = g.creatures.iter().find(|c| {
            c.alive
                && c.map == g.cur
                && c.kind.is_boss()
                && c.alert
                && (c.x - g.player.x).abs() + (c.y - g.player.y).abs() <= 14
        });
        if let Some(c) = guardian {
            let name = tr(lg, c.kind.name()).to_uppercase();
            let frac = c.hp.max(0) as f32 / c.max_hp.max(1) as f32;
            let state = if c.hidden {
                tr(lg, "hidden - watch the floor")
            } else {
                String::new()
            };
            Renderer::foe_row(
                scr,
                x0,
                y + 1,
                w,
                (&name, UI_NAME),
                (frac, rgb(0.62, 0.64, 0.70), 30),
                &state,
            );
        } else if g.boss_fight_active() {
            let frac = g.boss.hp.max(0) as f32 / g.boss.max_hp.max(1) as f32;
            let state = if g.boss.eye > 0.8 {
                "its eye is open".to_string()
            } else if g.echoes_alive() > 0 {
                format!("eye shut - {} shadows walk [L]", g.echoes_alive())
            } else {
                format!(
                    "eye shut - braziers {}/4",
                    g.braziers.iter().filter(|b| b.lit).count()
                )
            };
            Renderer::foe_row(
                scr,
                x0,
                y + 1,
                w,
                (&tr(lg, "YSH, THE WAKING GOD"), UI_TEAL),
                (frac, rgb(0.30, 0.62, 0.55), 30),
                &tr(lg, &state),
            );
        } else if g.nhal_fight_active() {
            let frac = g.nhal.hp.max(0) as f32 / g.nhal.max_hp.max(1) as f32;
            let left = g.nhal.urns_left();
            let state = if left > 0 {
                format!("urns {}/4 unbroken", left)
            } else if g.nhal.rise > 0.8 {
                "it has risen - strike".to_string()
            } else {
                "under the water".to_string()
            };
            Renderer::foe_row(
                scr,
                x0,
                y + 1,
                w,
                (&tr(lg, "NHAL, WHO KEEPS THE WATER"), UI_WATER),
                (frac, rgb(0.45, 0.62, 0.80), 26),
                &tr(lg, &state),
            );
        } else {
            let compass = g.compass().map(|(d, n)| {
                let tool = tr(
                    lg,
                    if g.inv.has(Item::PilgrimCompass) {
                        "COMPASS"
                    } else {
                        "PEARL"
                    },
                );
                if n == 0 {
                    tr(lg, &format!("{} here", tool))
                } else {
                    format!("{} {} {}", tool, tr(lg, &d), n)
                }
            });
            let room = (w - 2 - compass.as_ref().map(|s| cw(s) + 2).unwrap_or(0)).max(10);
            let s = format!("> {}", tr(lg, &g.quest.objective()));
            scr.put_str(x0 + 1, y + 1, &clip(&s, room as usize), UI_TEXT, HUD_BG);
            if let Some(cs) = compass {
                scr.put_str(x0 + w - 1 - cw(&cs), y + 1, &cs, UI_TEAL, HUD_BG);
            }
        }

        // Row 2: the latest message, or key hints. A message too long for
        // one row takes the row above it as well for as long as it is read:
        // what it says at its end is often what matters.
        let hints = tr(
            lg,
            if survival {
                "[G] eat [T] drink [F] bow [B] fire [L] light [X] weapon [?] help"
            } else {
                "[Space] dodge [L] light [X] weapon [I] pack [J] journal [M] map [?] help"
            },
        );
        let hints = hints.as_str();
        match g.latest_message() {
            Some(m) if m.age < 8.0 => {
                let k = 1.0 - smoothstep(5.0, 8.0, m.age);
                let fg = UI_FAINT.lerp(rgb(0.78, 0.80, 0.84), k);
                let room = (w - 2).max(1) as usize;
                let mut lines = if m.age < 5.0 {
                    wrap(&m.text, room)
                } else {
                    vec![m.text.clone()]
                };
                if lines.len() > 2 {
                    // too long for the two rows (a narrow screen and a long
                    // sentence): it stands over the foot of the picture,
                    // like a caption, and the rows below stay as they are
                    lines.truncate(4);
                    let n = lines.len() as i32;
                    for (k, line) in lines.iter().enumerate() {
                        let row = lay.y0 + lay.rows - n + k as i32;
                        for c in 0..w {
                            scr.put_char(x0 + c, row, ' ', UI_TEXT, HUD_BG);
                        }
                        scr.put_str(x0 + 1, row, &clip(line, room), fg, HUD_BG);
                    }
                    lines.clear();
                    let hx = (x0 + w - 1 - cw(hints)).max(x0 + 1);
                    scr.put_str(hx, y + 2, &clip(hints, (w - 2) as usize), UI_FAINT, HUD_BG);
                }
                if lines.len() == 2 {
                    for c in 0..w {
                        scr.put_char(x0 + c, y + 1, ' ', UI_TEXT, HUD_BG);
                    }
                    scr.put_str(x0 + 1, y + 1, &clip(&lines[0], room), fg, HUD_BG);
                }
                if let Some(last) = lines.last() {
                    scr.put_str(x0 + 1, y + 2, &clip(last, room), fg, HUD_BG);
                }
                // (after five seconds the message stands on its own row
                // again, its beginning: it has been read)
            }
            _ => {
                let hx = (x0 + w - 1 - cw(hints)).max(x0 + 1);
                scr.put_str(hx, y + 2, &clip(hints, (w - 2) as usize), UI_FAINT, HUD_BG);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Title screen
    // -----------------------------------------------------------------------

    pub(crate) fn draw_title(&mut self, g: &Game) {
        let (w, h) = (self.w, self.h);
        let t = g.time;
        let wf = w as f32;
        let hf = h as f32;
        for y in 0..h {
            let k = (y as f32 / hf).powf(1.6);
            let c = rgb(0.006, 0.008, 0.014).lerp(rgb(0.028, 0.036, 0.042), k);
            for x in 0..w {
                self.img[(y * w + x) as usize] = c;
            }
        }
        let horizon = (hf * 0.80) as i32;
        // The Spire, far away and leaning wrong.
        let sx = wf * 0.14;
        let top = hf * 0.10;
        for y in (top as i32)..horizon {
            let k = (y as f32 - top) / (horizon as f32 - top);
            let half = 1.0 + k * 4.0;
            let cx = sx + (k * 3.0).sin() * 2.0 + (1.0 - k) * 2.5;
            for x in floor_i32(cx - half)..=ceil_i32(cx + half) {
                if x < 0 || x >= w {
                    continue;
                }
                let i = (y * w + x) as usize;
                self.img[i] = rgb(0.012, 0.016, 0.016);
                let u = (x as f32 + 0.5 - cx) / half;
                if u.abs() > 0.75 {
                    self.img[i] = self.img[i] + rgb(0.008, 0.02, 0.014);
                }
            }
            if y % 5 == 2 && k > 0.15 {
                let wx = (cx + (y as f32 * 0.7).sin() * half * 0.5).round() as i32;
                if wx >= 0 && wx < w {
                    let i = (y * w + wx) as usize;
                    let p = 0.6 + 0.4 * (t * 1.3 + y as f32).sin();
                    self.img[i] = self.img[i] + rgb(0.06, 0.20, 0.12) * p;
                }
            }
        }
        for x in 0..w {
            let ridge = horizon as f32 - 2.0 - fbm(x as f32 * 0.05, 1.0, 5, 3) * 7.0;
            for y in ridge.max(0.0) as i32..h {
                self.img[(y * w + x) as usize] = rgb(0.010, 0.012, 0.015);
            }
            let near = hf - 3.0 - fbm(x as f32 * 0.09, 7.0, 6, 3) * 5.0;
            for y in near.max(0.0) as i32..h {
                self.img[(y * w + x) as usize] = rgb(0.005, 0.006, 0.008);
            }
        }
        for (k, &tx) in [0.05f32, 0.29, 0.72, 0.93].iter().enumerate() {
            let x0 = (wf * tx) as i32;
            let base = hf - 6.0;
            let hgt = 8 + (k as i32 % 3) * 3;
            for j in 0..hgt {
                let y = base as i32 - j;
                if y >= 0 && x0 >= 0 && x0 < w {
                    self.img[(y * w + x0) as usize] = rgb(0.003, 0.004, 0.005);
                }
            }
            for j in 0..4 {
                let y = base as i32 - hgt + 2 + j;
                for (dx, s) in [(-1, 1), (1, 2)] {
                    let x = x0 + dx * (j / s + 1);
                    if y >= 0 && x >= 0 && x < w && y < h {
                        self.img[(y * w + x) as usize] = rgb(0.003, 0.004, 0.005);
                    }
                }
            }
        }
        let mut clouds = Layer::new(w, h);
        for k in 0..7 {
            let kf = k as f32;
            let x = ((kf * 37.0 + t * (1.5 + kf * 0.3)) % (wf + 40.0)) - 20.0;
            let y = hf * (0.55 + 0.05 * (kf * 1.7).sin());
            clouds.blob(
                x,
                y,
                7.0 + kf % 3.0 * 2.0,
                2.0,
                k as u32 * 31 + 7,
                t * 0.2,
                rgb(0.035, 0.04, 0.05),
                0.55,
            );
        }
        clouds.composite_over(&mut self.img);
        for y in 0..h {
            for x in 0..w {
                let m = fbm(x as f32 * 0.035 + t * 0.06, y as f32 * 0.12, 99, 3);
                let k = smoothstep(0.45, 0.85, m) * (y as f32 / hf).powf(0.8) * 0.5;
                let i = (y * w + x) as usize;
                self.img[i] = self.img[i].lerp(rgb(0.05, 0.058, 0.066), k);
            }
        }
        // The lantern, hanging on a chain, slowly swinging.
        let swing = (t * 1.1).sin() * 0.18;
        let pivot = (wf * 0.86, 0.0);
        let len = hf * 0.40;
        let lx = pivot.0 + swing.sin() * len;
        let ly = pivot.1 + swing.cos() * len;
        let steps = len as i32;
        for s in 0..steps {
            let k = s as f32 / steps as f32;
            let x = (pivot.0 + (lx - pivot.0) * k).round() as i32;
            let y = (pivot.1 + (ly - pivot.1) * k).round() as i32;
            if x >= 0 && y >= 0 && x < w && y < h && s % 2 == 0 {
                self.img[(y * w + x) as usize] = rgb(0.10, 0.09, 0.08);
            }
        }
        let flick = 1.0 + 0.06 * (t * 11.0).sin() + 0.04 * (t * 23.7).sin();
        let (warm, flame, glowc) = if g.moon_lantern {
            (
                rgb(0.04, 0.06, 0.10),
                rgb(0.66, 0.76, 1.0),
                rgb(0.50, 0.62, 1.0),
            )
        } else {
            (
                rgb(0.10, 0.06, 0.025),
                rgb(1.0, 0.82, 0.50),
                rgb(1.0, 0.66, 0.30),
            )
        };
        for y in 0..h {
            for x in 0..w {
                let dx = x as f32 + 0.5 - lx;
                let dy = y as f32 + 0.5 - ly;
                let d2 = dx * dx + dy * dy;
                let k = (1.0 - d2 / (36.0 * 36.0)).max(0.0);
                if k > 0.0 {
                    let i = (y * w + x) as usize;
                    self.img[i] = self.img[i] + warm * (k * k * flick);
                }
            }
        }
        // the bearer, standing under the lantern, in the cloak you chose
        {
            let rows = sprites::PLAYER_UP[0];
            let pal = sprites::cloak_pal(g.cloak);
            let fh = rows.len() as i32;
            let fx = (pivot.0 - 3.0).round() as i32;
            let fy = horizon + 2 - fh * 2;
            for (r, line) in rows.iter().enumerate() {
                for (c, ch) in line.chars().enumerate() {
                    if ch == '.' || ch == 'G' || ch == 'l' {
                        continue;
                    }
                    let col = match pal.iter().find(|e| e.0 == ch) {
                        Some(e) => e.1,
                        None => continue,
                    };
                    for sy in 0..2 {
                        for sx in 0..2 {
                            let x = fx + c as i32 * 2 + sx;
                            let y = fy + r as i32 * 2 + sy;
                            if x < 0 || y < 0 || x >= w || y >= h {
                                continue;
                            }
                            // lit from above by the lantern, dark below
                            let dx = x as f32 + 0.5 - lx;
                            let dy = y as f32 + 0.5 - ly;
                            let k = (1.0 - (dx * dx + dy * dy) / (44.0 * 44.0)).max(0.0);
                            let lit = 0.16 + 0.62 * k * k * flick;
                            self.img[(y * w + x) as usize] = col * lit;
                        }
                    }
                }
            }
        }
        let frame = rgb(0.30, 0.25, 0.18);
        let (cxl, cyl) = (lx.round() as i32, ly.round() as i32);
        for dx in -1..=1 {
            self.set_px(cxl + dx, cyl - 2, frame);
            self.set_px(cxl + dx, cyl + 2, frame);
        }
        self.set_px(cxl, cyl - 3, frame);
        for dy in -1..=1 {
            self.set_px(cxl - 1, cyl + dy, frame * 0.8);
            self.set_px(cxl + 1, cyl + dy, frame * 0.8);
            self.set_px(cxl, cyl + dy, flame * flick);
        }
        let mut glow = Layer::new(w, h);
        glow.glow(lx, ly, 9.0 * flick, glowc, 0.55);
        glow.composite_add(&mut self.img);
        let scale = if h >= 36 { 2 } else { 1 };
        let gap = if scale == 2 { 4 } else { 3 };
        let line_h = 7 * scale;
        let total_h = line_h * 2 + gap;
        let y0 = ((hf * 0.42) as i32 - total_h / 2).max(1);
        self.title_word("UMBRA", (wf * 0.5) as i32, y0, scale, lx, ly, flick);
        self.title_word(
            "VALE",
            (wf * 0.5) as i32,
            y0 + line_h + gap,
            scale,
            lx,
            ly,
            flick,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn title_word(
        &mut self,
        word: &str,
        center_x: i32,
        y0: i32,
        scale: i32,
        lx: f32,
        ly: f32,
        flick: f32,
    ) {
        let adv = 6 * scale;
        let width = word.len() as i32 * adv - scale;
        let x0 = center_x - width / 2;
        let mut on = vec![false; (self.w * self.h) as usize];
        for (k, ch) in word.chars().enumerate() {
            let gl = match sprites::glyph(ch) {
                Some(g) => g,
                None => continue,
            };
            for (r, bits) in gl.iter().enumerate() {
                for c in 0..5 {
                    if bits & (1 << (4 - c)) == 0 {
                        continue;
                    }
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let x = x0 + k as i32 * adv + c * scale + sx;
                            let y = y0 + r as i32 * scale + sy;
                            if x >= 0 && y >= 0 && x < self.w && y < self.h {
                                on[(y * self.w + x) as usize] = true;
                            }
                        }
                    }
                }
            }
        }
        let w = self.w;
        let h = self.h;
        let get = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && on[(y * w + x) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if !on[i] {
                    if get(x - 1, y - 1) {
                        self.img[i] = self.img[i] * 0.3;
                    }
                    continue;
                }
                let dx = x as f32 + 0.5 - lx;
                let dy = y as f32 + 0.5 - ly;
                let d = (dx * dx + dy * dy).sqrt();
                let warm = 1.6 / (1.0 + (d / 22.0).powi(2)) * flick;
                let n = hashf(x, y, 808);
                let stone = rgb(0.31, 0.32, 0.35) * (0.8 + 0.35 * n);
                let mut c = stone * rgb(0.05 + warm, 0.06 + warm * 0.66, 0.08 + warm * 0.34);
                if !get(x, y - 1) {
                    c = c * 1.35;
                }
                if !get(x, y + 1) {
                    c = c * 0.65;
                }
                if hashf(x, y, 809) < 0.07 {
                    c = c * 0.55;
                }
                self.img[i] = c;
            }
        }
    }

    pub(crate) fn title_text(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let y = lay.y0 + lay.rows;
        for r in 0..HUD_ROWS {
            for c in 0..lay.cols {
                scr.put_char(lay.x0 + c, y + r, ' ', UI_TEXT, HUD_BG);
            }
        }
        let lg = g.lang;
        let center = |s: &str| lay.x0 + (lay.cols - cw(s)) / 2;
        // the subtitle, its letters spaced out, in any language
        let sub: String = tr(lg, "THE DYING LANTERN")
            .split(' ')
            .map(|w| {
                w.chars()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("    ");
        scr.put_str(center(&sub), y, &sub, UI_AMBER * 0.85, HUD_BG);
        let d = Difficulty::ALL[g.title_sel.min(3)];
        let pulse = 0.75 + 0.25 * (g.time * 2.0).sin();
        let dname = tr(lg, d.name());
        let pad = 8usize.saturating_sub(dname.chars().count());
        let dshow = format!(
            "{}{}{}",
            " ".repeat(pad / 2),
            dname,
            " ".repeat(pad - pad / 2)
        );
        // on a narrow screen the row says less: the keys that are also in
        // the help go first
        let mut parts = vec![
            format!("<  {}  >", dshow),
            tr(lg, "[ENTER] begin"),
            tr(lg, "[?] help"),
            format!("[C] {}", tr(lg, g.color_mode.label())),
            tr(lg, "[Q] quit"),
        ];
        while parts.len() > 2 && cw(&parts.join("   ")) > lay.cols - 2 {
            parts.remove(parts.len() - if parts.len() > 4 { 2 } else { 1 });
        }
        let menu = parts.join("   ");
        scr.put_str(center(&menu), y + 1, &menu, UI_TEXT * pulse, HUD_BG);
        let dc = match d {
            Difficulty::Easy => UI_TEAL,
            Difficulty::Medium => UI_TEXT,
            Difficulty::Hard => UI_AMBER,
            Difficulty::Insane => rgb(0.85, 0.40, 0.35),
        };
        let mx = center(&menu);
        scr.put_str(mx + 3, y + 1, &dshow, dc, HUD_BG);
        let desc = clip(&tr(lg, d.desc()), (lay.cols - 2) as usize);
        scr.put_str(center(&desc), y + 2, &desc, UI_FAINT, HUD_BG);
        if g.moon_lantern {
            let s = tr(lg, "The lantern remembers the moon.");
            self.text_img(
                scr,
                lay,
                (lay.cols - cw(&s)) / 2,
                lay.rows - 2,
                &s,
                rgb(0.55, 0.62, 0.85),
            );
        } else {
            let s = tr(
                lg,
                "A/D: difficulty.  W/S: cloak.  L: language.  No saving.",
            );
            // two lines where one is too narrow
            for (k, l) in wrap_indent(&s, (lay.cols - 2).max(10) as usize, 0)
                .iter()
                .take(2)
                .enumerate()
            {
                self.text_img(
                    scr,
                    lay,
                    (lay.cols - cw(l)) / 2,
                    lay.rows - 2 + k as i32,
                    l,
                    UI_FAINT,
                );
            }
        }
        // the cloak you will wear, in its own color, and the language
        let name = sprites::CLOAKS[g.cloak % sprites::CLOAKS.len()].0;
        let c = tr(lg, &format!("CLOAK   <  {}  >", name));
        self.text_img(
            scr,
            lay,
            (lay.cols - cw(&c)) / 2,
            lay.rows - 3,
            &c,
            sprites::cloak_light(g.cloak),
        );
        let ln = format!("<  {}  >", lg.name());
        self.text_img(
            scr,
            lay,
            (lay.cols - cw(&ln)) / 2,
            lay.rows - 4,
            &ln,
            UI_DIM,
        );
    }

    // -----------------------------------------------------------------------
    // Endings
    // -----------------------------------------------------------------------

    pub(crate) fn draw_ending(&mut self, g: &Game, lay: &Layout) {
        let (w, h) = (self.w, self.h);
        for c in self.img.iter_mut() {
            *c = Rgb::BLACK;
        }
        let t = g.ending_t - game::ENDING_BLACK;
        let lines_done = ENDING_LINES.len() as f32 * game::ENDING_LINE_EVERY;
        let start = lines_done - 2.0 * game::ENDING_LINE_EVERY;
        if t > start {
            let grow = smoothstep(0.0, 6.0, t - start);
            let open = smoothstep(4.0, 9.0, t - start);
            let cx = w as f32 / 2.0;
            let cy = ((lay.rows - 3) * 2) as f32;
            let rx = (w as f32 * 0.44) * grow + 0.5;
            let ry = 0.35 + 2.6 * open;
            for y in 0..h {
                for x in 0..w {
                    let u = (x as f32 + 0.5 - cx) / rx;
                    let v = (y as f32 + 0.5 - cy) / ry;
                    let d = u * u + v * v;
                    let i = (y * w + x) as usize;
                    if d < 1.0 {
                        let k = (1.0 - u.abs()).powf(0.6) * (1.0 - d).sqrt();
                        let mut c = rgb(0.62, 0.66, 0.70) * (0.25 + 0.75 * k);
                        let pu = (x as f32 + 0.5 - cx).abs();
                        if pu < 1.2 && v.abs() < 0.8 && open > 0.5 {
                            c = c * (1.0 - 0.6 * (open - 0.5) * 2.0);
                        }
                        self.img[i] = c * grow;
                    } else {
                        let hd = ((x as f32 + 0.5 - cx) / (rx * 1.2)).powi(2)
                            + ((y as f32 + 0.5 - cy) / (ry * 6.0 + 3.0)).powi(2);
                        if hd < 1.0 {
                            self.img[i] = rgb(0.05, 0.055, 0.065) * ((1.0 - hd) * grow);
                        }
                    }
                }
            }
        }
    }

    /// After Nhal: rain over a lake that fills again.
    pub(crate) fn draw_ending_rain(&mut self, g: &Game) {
        let (w, h) = (self.w, self.h);
        let t = g.ending_t;
        let fade = smoothstep(game::ENDING_BLACK - 1.0, game::ENDING_BLACK + 3.0, t);
        let water_line =
            h as f32 * (0.92 - 0.22 * smoothstep(game::ENDING_BLACK, g.ending_done(), t));
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let yf = y as f32;
                let mut c = if yf < water_line {
                    let k = yf / water_line;
                    rgb(0.020, 0.026, 0.034).lerp(rgb(0.050, 0.062, 0.075), k)
                } else {
                    let ripple = value_noise(x as f32 * 0.3 + t * 0.5, yf * 0.9 - t * 0.3, 77);
                    let k = (yf - water_line) / (h as f32 - water_line).max(1.0);
                    rgb(0.05, 0.08, 0.10).lerp(rgb(0.03, 0.05, 0.07), k) * (0.8 + 0.4 * ripple)
                };
                // rain streaks
                let col = x.wrapping_mul(7919) as u32;
                let speed = 30.0 + (col % 13) as f32 * 3.0;
                let ph = ((t * speed + (col % 97) as f32 * 7.3) % (h as f32 + 12.0)) - 6.0;
                if (yf - ph).abs() < 1.6 && x % 3 == (col as i32 / 7) % 3 {
                    c = c + rgb(0.10, 0.12, 0.14);
                }
                self.img[i] = c * fade;
            }
        }
        // the light on the water: dawn, after all
        let cx = w as f32 * 0.5;
        for x in 0..w {
            let d = ((x as f32 - cx) / (w as f32 * 0.45)).abs();
            if d < 1.0 {
                let y = water_line as i32;
                if y >= 0 && y < h {
                    let i = (y * w + x) as usize;
                    self.img[i] = self.img[i] + rgb(0.30, 0.32, 0.30) * ((1.0 - d) * fade);
                }
            }
        }
    }

    pub(crate) fn ending_text(&self, g: &Game, scr: &mut Screen, lay: &Layout) {
        let t = g.ending_t - game::ENDING_BLACK;
        let lines = g.ending_lines();
        let done = g.ending_done();
        // The last lines of the story are never cut short: a long line takes
        // two rows or more. The rows are laid out once for all the lines, so
        // nothing moves as they come: an empty row between two lines where
        // there is room, none where there is not, and only on a screen too
        // small for even that is a line cut to one row.
        let rows_free = lay.rows.max(0) as usize;
        let width = (lay.cols - 4).max(10) as usize;
        let mut parts: Vec<Vec<String>> =
            lines.iter().map(|l| wrap(&tr(g.lang, l), width)).collect();
        let total: usize = parts.iter().map(|p| p.len()).sum();
        let gaps = lines.len().saturating_sub(1);
        let gap = usize::from(total + gaps < rows_free);
        if total > rows_free {
            for (p, l) in parts.iter_mut().zip(lines.iter()) {
                *p = vec![clip(&tr(g.lang, l), (lay.cols - 2).max(4) as usize)];
            }
        }
        let used: usize = parts.iter().map(|p| p.len()).sum::<usize>() + gap * gaps;
        let top = rows_free.saturating_sub(used).min(2);
        let mut row = top;
        for (k, part) in parts.iter().enumerate() {
            let at = k as f32 * game::ENDING_LINE_EVERY;
            if t < at {
                break;
            }
            let a = ((t - at) / 1.5).clamp(0.0, 1.0);
            let fg = if g.ending_kind == 0 && k == 2 {
                UI_AMBER * 0.7
            } else if g.ending_kind > 0 && k == 0 {
                UI_WATER
            } else {
                UI_TEXT
            };
            for piece in part {
                let col = (lay.cols - cw(piece)) / 2;
                self.text_img(scr, lay, col, row as i32, piece, fg * a);
                row += 1;
            }
            row += gap;
        }
        let y = lay.y0 + lay.rows;
        for r in 0..HUD_ROWS {
            for c in 0..lay.cols {
                scr.put_char(lay.x0 + c, y + r, ' ', UI_TEXT, Rgb::BLACK);
            }
        }
        if g.ending_t >= done - 1.5 {
            let a = ((g.ending_t - (done - 1.5)) / 1.5).clamp(0.0, 1.0);
            let s = g.summary();
            for (k, l) in s.iter().take(2).enumerate() {
                let l = clip(&tr(g.lang, l), (lay.cols - 2) as usize);
                let col = lay.x0 + (lay.cols - cw(&l)) / 2;
                scr.put_str(col, y + k as i32, &l, UI_DIM * a, Rgb::BLACK);
            }
            let prompt = tr(
                g.lang,
                if g.ending_kind == 0 {
                    "[ENTER] step into the morning        [Q] leave"
                } else {
                    "THE END        [ENTER] return to the title        [Q] leave"
                },
            );
            let prompt = clip(&prompt, (lay.cols - 2) as usize);
            let col = lay.x0 + (lay.cols - cw(&prompt)) / 2;
            scr.put_str(col, y + 2, &prompt, UI_FAINT * a, Rgb::BLACK);
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// One page of a panel: its lines and their colors.
pub type Page = Vec<(String, Rgb)>;

/// A part of a panel that belongs together: a heading and what stands under
/// it. Every entry is a text and its color; a text too long for a line is
/// wrapped, and its further lines are set in by `indent`.
struct Section {
    entries: Vec<(String, Rgb)>,
    indent: usize,
}

/// The room inside a panel of `cols` by `rows` cells: how many characters a
/// line holds (`margin` cells are the frame and the space beside it), and
/// how many lines a page (the frame and the foot are not counted).
fn panel_room(cols: i32, rows: i32, margin: i32) -> (usize, usize) {
    ((cols - margin).max(10) as usize, (rows - 3).max(1) as usize)
}

const HELP_MARGIN: i32 = 5;
const JOURNAL_MARGIN: i32 = 6;

/// Lay sections out in pages of `height` lines, `width` characters wide.
/// Nothing is cut off: what does not fit on a line is wrapped, and what does
/// not fit on a page goes on the next. A blank line stands between two
/// sections on a page. A short section stays whole; a long one goes on over
/// the page, but no entry is torn in two and no heading is left alone at
/// the foot of a page.
fn paginate(sections: &[Section], width: usize, height: usize) -> Vec<Page> {
    let height = height.max(1);
    let mut pages: Vec<Page> = Vec::new();
    let mut page: Page = Vec::new();
    // a page is done: it never ends in the blank line between two sections
    fn turn(pages: &mut Vec<Page>, page: &mut Page) {
        while page.last().is_some_and(|l| l.0.is_empty()) {
            page.pop();
        }
        if !page.is_empty() {
            pages.push(std::mem::take(page));
        }
    }
    for sec in sections {
        let wrapped: Vec<(Vec<String>, Rgb)> = sec
            .entries
            .iter()
            .map(|(t, c)| (wrap_indent(t, width, sec.indent), *c))
            .collect();
        let total: usize = wrapped.iter().map(|w| w.0.len()).sum();
        if !page.is_empty() {
            if page.len() + 1 + total > height && total * 2 <= height {
                turn(&mut pages, &mut page);
            } else {
                page.push((String::new(), UI_TEXT));
            }
        }
        for (k, (lines, c)) in wrapped.iter().enumerate() {
            // the heading and the first thing under it stay together
            let with = if k == 0 {
                wrapped.get(1).map_or(0, |w| w.0.len())
            } else {
                0
            };
            if !page.is_empty() && page.len() + lines.len() + with > height {
                turn(&mut pages, &mut page);
            }
            for l in lines {
                // (an entry longer than a whole page)
                if page.len() >= height {
                    turn(&mut pages, &mut page);
                }
                page.push((l.clone(), *c));
            }
        }
    }
    turn(&mut pages, &mut page);
    if pages.is_empty() {
        pages.push(Page::new());
    }
    pages
}

/// The help, in pages for the screen as it is.
pub fn help_pages(l: Lang, lay: &Layout) -> Vec<Page> {
    let (_, _, cols, rows) = Renderer::help_geom(lay);
    let (width, height) = panel_room(cols, rows, HELP_MARGIN);
    let section = |lines: &[(&str, Rgb)]| Section {
        entries: lines.iter().map(|(t, c)| (tr(l, t), *c)).collect(),
        indent: 2,
    };
    let sections = [
        section(&[
            ("CONTROLS", UI_NAME),
            (
                "WASD / arrows  Move. Walk into things to talk, pray, strike or drink.",
                UI_TEXT,
            ),
            (
                "E / Enter      Use what is in front of you, fish at water, next page.",
                UI_TEXT,
            ),
            (
                "I pack  J journal  M map  H bitterroot  G eat  T drink  B campfire",
                UI_TEXT,
            ),
            (
                "C colors   V sound   , / . volume   + / - brightness",
                UI_TEXT,
            ),
            (
                "P pause   Esc skip a conversation   Q quit (asks once)",
                UI_TEXT,
            ),
        ]),
        section(&[
            ("FIGHTING", UI_NAME),
            (
                "Walk into a foe to strike. X switches weapons; each has its own nature.",
                UI_TEXT,
            ),
            (
                "Space: dodge back (Shift+arrow: dodge that way), a moment untouchable.",
                UI_TEXT,
            ),
            (
                "L opens the lantern: shades burn and recoil, foes close by are blinded.",
                UI_TEXT,
            ),
            (
                "A glowing floor means a blow is coming there. Get off it. F: an arrow.",
                UI_TEXT,
            ),
        ]),
        section(&[
            ("THE LANTERN", UI_NAME),
            (
                "Its fuel burns away. Pray at a lit shrine to refill it and rest.",
                UI_TEXT,
            ),
            (
                "The lower the flame, the bolder the dark. Cold shrines need Lantern Oil.",
                UI_TEXT,
            ),
        ]),
        section(&[
            (
                "THERE IS NO SAVING. Death is final; the vale forgets you.",
                UI_NAME,
            ),
            (
                "After Ysh: hunt, gather, fish, cook, and drink while there is water.",
                UI_TEXT,
            ),
        ]),
    ];
    paginate(&sections, width, height)
}

/// The journal, in pages for the screen as it is: the task, the side
/// quests, the secrets and the numbers of the journey, all of it in full.
pub fn journal_pages(g: &Game, lay: &Layout) -> Vec<Page> {
    let (_, _, cols, rows) = Renderer::journal_geom(lay);
    let (width, height) = panel_room(cols, rows, JOURNAL_MARGIN);
    let lg = g.lang;
    let mut sections: Vec<Section> = Vec::new();
    sections.push(Section {
        entries: vec![
            (tr(lg, "JOURNAL"), UI_NAME),
            (
                format!("> {}", tr(lg, &g.quest.objective())),
                UI_AMBER * 0.9,
            ),
        ],
        indent: 2,
    });
    let mut quests = vec![(
        tr(
            lg,
            &format!("SIDE QUESTS {}/{}", g.quest.sides_done(), Side::ALL.len()),
        ),
        UI_NAME,
    )];
    for s in Side::ALL.iter() {
        match g.quest.side(*s) {
            SideState::Unknown => {}
            SideState::Done => {
                quests.push((format!("[x] {}", tr(lg, s.title())), UI_DIM));
            }
            SideState::Active => {
                quests.push((
                    format!(
                        "[ ] {}: {}",
                        tr(lg, s.title()),
                        tr(lg, &g.quest.side_text(*s, &g.inv))
                    ),
                    UI_TEXT,
                ));
            }
        }
    }
    if quests.len() == 1 {
        quests.push((
            tr(lg, "Nobody has asked you for anything yet. Talk to people."),
            UI_DIM,
        ));
    }
    sections.push(Section {
        entries: quests,
        indent: 4,
    });
    let found: Vec<String> = crate::quest::Egg::ALL
        .iter()
        .filter(|e| g.quest.eggs.contains(e))
        .map(|e| tr(lg, e.name()))
        .collect();
    sections.push(Section {
        entries: vec![
            (
                tr(
                    lg,
                    &format!("SECRETS {}/{}", found.len(), crate::quest::Egg::ALL.len()),
                ),
                UI_NAME,
            ),
            if found.is_empty() {
                (tr(lg, "None yet. The vale is full of them."), UI_DIM)
            } else {
                (found.join(", "), UI_DIM)
            },
        ],
        indent: 0,
    });
    let secs = g.play_time as u32;
    let clock = tr(lg, &format!("{}h {:02}m", secs / 3600, (secs / 60) % 60));
    let mut stat = tr(
        lg,
        &format!(
            "{}   {}   foes laid to rest {}",
            g.diff.name(),
            clock,
            g.stats.kills
        ),
    );
    if g.quest.stage >= crate::quest::stage::WILD {
        stat.push_str("   ");
        stat.push_str(&tr(
            lg,
            &format!(
                "day {} ({})   hunted {}   fish {}",
                g.stats.days,
                wild::env_at(g.day_t).name,
                g.stats.hunted,
                g.stats.fish
            ),
        ));
    }
    sections.push(Section {
        entries: vec![(stat, UI_FAINT)],
        indent: 0,
    });
    paginate(&sections, width, height)
}

/// Wrap a text to lines of `width` characters. The spaces inside a line
/// stay as they are (columns of keys stay columns); the lines after the
/// first are set in by `indent`. A word longer than a line is broken.
pub fn wrap_indent(s: &str, width: usize, indent: usize) -> Vec<String> {
    let width = width.max(1);
    let indent = indent.min(width.saturating_sub(8));
    let chars: Vec<char> = s.trim_end().chars().collect();
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let pad = if out.is_empty() { 0 } else { indent };
        let room = width - pad;
        let mut end = (start + room).min(chars.len());
        if end < chars.len() {
            // break at the last space that still fits
            if let Some(k) = (start + 1..=end).rev().find(|&k| chars[k] == ' ') {
                end = k;
            }
        }
        let line: String = chars[start..end].iter().collect();
        out.push(format!("{}{}", " ".repeat(pad), line.trim_end()));
        start = end;
        while start < chars.len() && chars[start] == ' ' {
            start += 1;
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

pub fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        if cur.is_empty() {
            cur.push_str(word);
        } else if cur.chars().count() + 1 + word.chars().count() <= width {
            cur.push(' ');
            cur.push_str(word);
        } else {
            lines.push(std::mem::take(&mut cur));
            cur.push_str(word);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

pub fn clip(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        s.to_string()
    } else if width > 3 {
        format!("{}...", lang::take(s, width - 3))
    } else {
        lang::take(s, width)
    }
}

/// How a tile looks on the map screen.
fn map_color(g: &Game, t: Tile) -> Rgb {
    use Tile::*;
    let k = if g.cur == MapId::Wild { g.drought } else { 0.0 };
    match t {
        Void | Chasm => rgb(0.0, 0.0, 0.0),
        Water | Ocean => rgb(0.08, 0.14, 0.26),
        Lake | Pool | Ford => rgb(0.18, 0.36, 0.52),
        Bridge | Pier => rgb(0.35, 0.27, 0.18),
        Road | Plaza | TempleFloor | Pedestal => rgb(0.42, 0.42, 0.42),
        Grass | Meadow | Flowers => rgb(0.24, 0.40, 0.18).lerp(rgb(0.50, 0.44, 0.26), k),
        ForestFloor | BrownCap | GhostCap | Mushroom => {
            rgb(0.16, 0.28, 0.14).lerp(rgb(0.36, 0.30, 0.20), k)
        }
        Tree | Pine | Oak | Birch | Bush | BerryBush | BerryBushPicked => rgb(0.10, 0.22, 0.12),
        Dirt | DryBed | DugHole => rgb(0.30, 0.25, 0.18),
        Ash | Bones | Rubble => rgb(0.30, 0.30, 0.30),
        Sand => rgb(0.60, 0.55, 0.40),
        Stone => rgb(0.45, 0.45, 0.45),
        Marsh | Reeds => rgb(0.20, 0.30, 0.22),
        Heath | Cairn => rgb(0.46, 0.42, 0.26).lerp(rgb(0.50, 0.44, 0.28), k),
        Boulder => rgb(0.52, 0.52, 0.50),
        Thorn => rgb(0.24, 0.30, 0.16),
        Bog | Snag => rgb(0.18, 0.22, 0.13).lerp(rgb(0.26, 0.20, 0.14), k),
        BogPool => rgb(0.10, 0.13, 0.10),
        CrackedPeat => rgb(0.24, 0.18, 0.13),
        Snow => rgb(0.85, 0.87, 0.90),
        Mountain | Cliff | Rock => rgb(0.36, 0.34, 0.33),
        Shrine => rgb(0.45, 0.65, 0.85),
        StairsDown | StairsUp | SpireOpen => rgb(0.85, 0.85, 0.85),
        CryptFloor | NaveFloor | MineFloor | SpireFloor | DeepFloor | Rune | Rail | BrokenUrn => {
            rgb(0.24, 0.23, 0.22)
        }
        _ if t.is_wall() || t.is_roof() || t.is_front() => rgb(0.50, 0.50, 0.52),
        _ => rgb(0.30, 0.30, 0.30),
    }
}

// ---------------------------------------------------------------------------
// Dialogue portraits (12 x 10 pixels, painted with the Layer helpers)
// ---------------------------------------------------------------------------

pub fn draw_portrait(l: &mut Layer, who: Portrait, t: f32) {
    l.clear();
    for y in 0..l.h {
        for x in 0..l.w {
            let k = y as f32 / l.h as f32;
            l.blend(
                x,
                y,
                rgb(0.03, 0.032, 0.045).lerp(rgb(0.06, 0.06, 0.075), k),
                1.0,
            );
        }
    }
    // faces are lit by your lantern, from below and to the left
    let warm = [-0.55, 0.45, 0.70];
    let dark = rgb(0.05, 0.04, 0.04);
    match who {
        Portrait::Maren => {
            l.ellipse(6.0, 6.5, 5.4, 5.8, rgb(0.27, 0.27, 0.29), 1.0);
            l.ball(6.0, 6.0, 3.0, rgb(0.64, 0.54, 0.46), warm, 1.0);
            l.ellipse(6.0, 3.4, 3.6, 1.4, rgb(0.20, 0.20, 0.22), 1.0);
            l.blend(5, 6, dark, 1.0);
            l.blend(7, 6, dark, 1.0);
            l.blend(6, 8, rgb(0.30, 0.22, 0.20), 1.0);
            for (x, y) in [(3, 6), (3, 7), (9, 6), (9, 7), (2, 8)] {
                l.blend(x, y, rgb(0.62, 0.62, 0.60), 0.9);
            }
            l.rect(0, 9, 12, 1, rgb(0.22, 0.22, 0.24), 1.0);
        }
        Portrait::Ilse => {
            l.ellipse(6.0, 6.0, 5.6, 6.0, rgb(0.50, 0.51, 0.54), 1.0);
            l.ball(6.0, 6.2, 2.7, rgb(0.64, 0.55, 0.47), warm, 1.0);
            l.rect(2, 3, 8, 1, rgb(0.14, 0.14, 0.18), 1.0);
            l.blend(5, 6, dark, 1.0);
            l.blend(7, 6, dark, 1.0);
            l.blend(6, 8, rgb(0.34, 0.26, 0.24), 1.0);
            l.rect(4, 9, 4, 1, rgb(0.14, 0.14, 0.18), 1.0);
        }
        Portrait::Tobin => {
            l.ball(6.0, 6.0, 3.6, rgb(0.58, 0.46, 0.38), warm, 1.0);
            l.ellipse(6.0, 2.6, 4.4, 1.6, rgb(0.20, 0.19, 0.18), 1.0);
            l.blend(4, 5, dark, 1.0);
            l.blend(8, 5, dark, 1.0);
            for x in 3..=9 {
                l.blend(x, 8, rgb(0.30, 0.26, 0.22), 0.7);
            }
            l.blend(6, 7, rgb(0.45, 0.33, 0.28), 1.0);
            l.rect(0, 9, 12, 1, rgb(0.28, 0.24, 0.20), 1.0);
        }
        Portrait::Wren => {
            l.ellipse(6.0, 5.2, 4.6, 4.4, rgb(0.60, 0.56, 0.46), 1.0);
            l.ball(6.0, 6.2, 2.8, rgb(0.66, 0.56, 0.48), warm, 1.0);
            l.blend(5, 6, dark, 1.0);
            l.blend(7, 6, dark, 1.0);
            l.blend(5, 5, rgb(0.85, 0.85, 0.85), 0.25);
            l.blend(6, 8, rgb(0.40, 0.30, 0.28), 0.8);
            l.rect(2, 9, 8, 1, rgb(0.32, 0.34, 0.44), 1.0);
        }
        Portrait::Hart => {
            let fur = rgb(0.56, 0.57, 0.60);
            l.ellipse(6.0, 6.5, 2.6, 3.4, fur, 1.0);
            l.ellipse(6.0, 8.6, 1.5, 1.2, fur * 0.8, 1.0);
            l.ellipse(3.0, 4.6, 1.2, 0.7, fur * 0.9, 1.0);
            l.ellipse(9.0, 4.6, 1.2, 0.7, fur * 0.9, 1.0);
            let ant = rgb(0.66, 0.66, 0.64);
            for (x0, y0, x1, y1) in [
                (4.5, 4.0, 2.0, 0.5),
                (7.5, 4.0, 10.0, 0.5),
                (3.2, 2.0, 1.0, 2.0),
                (8.8, 2.0, 11.0, 2.0),
            ] {
                l.line(x0, y0, x1, y1, ant, 1.0);
            }
            let p = 0.8 + 0.2 * (t * 2.0).sin();
            l.blend(5, 6, rgb(0.75, 0.88, 0.92) * p, 1.0);
            l.blend(7, 6, rgb(0.75, 0.88, 0.92) * p, 1.0);
            l.glow(6.0, 6.0, 6.0, rgb(0.5, 0.6, 0.65), 0.12);
        }
        Portrait::Pilgrim => {
            l.ellipse(6.0, 6.2, 5.4, 5.8, rgb(0.26, 0.24, 0.21), 1.0);
            l.ball(6.0, 6.4, 2.6, rgb(0.52, 0.47, 0.42), warm, 1.0);
            l.blend(5, 6, rgb(0.85, 0.86, 0.84), 1.0);
            l.blend(7, 6, rgb(0.85, 0.86, 0.84), 1.0);
            l.blend(6, 8, dark, 1.0);
            for (x, y) in [(2, 3), (9, 4), (1, 7), (10, 8)] {
                l.blend(x, y, rgb(0.04, 0.04, 0.04), 1.0);
            }
        }
        Portrait::Hester => {
            l.ellipse(6.0, 5.6, 5.2, 5.0, rgb(0.30, 0.36, 0.28), 1.0);
            l.ball(6.0, 6.4, 2.8, rgb(0.62, 0.53, 0.46), warm, 1.0);
            l.blend(5, 6, dark, 1.0);
            l.blend(7, 6, dark, 1.0);
            l.blend(8, 7, rgb(0.40, 0.30, 0.26), 0.8);
            l.blend(6, 8, rgb(0.42, 0.30, 0.27), 1.0);
            l.rect(1, 9, 10, 1, rgb(0.34, 0.28, 0.34), 1.0);
        }
        Portrait::Garrick => {
            l.ball(6.0, 5.8, 3.5, rgb(0.62, 0.48, 0.40), warm, 1.0);
            l.ellipse(6.0, 8.2, 3.2, 1.6, rgb(0.18, 0.15, 0.14), 1.0);
            l.blend(4, 5, dark, 1.0);
            l.blend(8, 5, dark, 1.0);
            l.rect(3, 4, 2, 1, rgb(0.15, 0.13, 0.12), 1.0);
            l.rect(7, 4, 2, 1, rgb(0.15, 0.13, 0.12), 1.0);
            l.rect(0, 9, 12, 1, rgb(0.33, 0.25, 0.18), 1.0);
        }
        Portrait::Bram => {
            l.ellipse(6.0, 5.2, 5.0, 4.6, rgb(0.30, 0.26, 0.22), 1.0);
            l.ball(6.0, 5.8, 2.9, rgb(0.62, 0.50, 0.42), warm, 1.0);
            l.ellipse(6.0, 8.0, 2.8, 1.6, rgb(0.40, 0.30, 0.22), 1.0);
            l.blend(5, 5, dark, 1.0);
            l.blend(7, 5, dark, 1.0);
            l.blend(5, 4, rgb(0.85, 0.85, 0.85), 0.15);
            l.rect(0, 9, 12, 1, rgb(0.40, 0.27, 0.22), 1.0);
        }
        Portrait::Charon => {
            l.ellipse(6.0, 5.6, 5.6, 6.0, rgb(0.20, 0.21, 0.24), 1.0);
            l.ellipse(6.0, 6.6, 2.6, 2.8, rgb(0.06, 0.06, 0.07), 1.0);
            l.ball(6.0, 8.0, 1.5, rgb(0.50, 0.46, 0.42), warm, 1.0);
            let p = 0.6 + 0.4 * (t * 0.7).sin();
            l.blend(5, 6, rgb(0.55, 0.60, 0.62) * p, 1.0);
            l.blend(7, 6, rgb(0.55, 0.60, 0.62) * p, 1.0);
            l.line(10.5, 0.0, 10.5, 9.5, rgb(0.42, 0.35, 0.25), 1.0);
        }
        Portrait::Soot => {
            l.ellipse(6.0, 6.2, 4.2, 3.6, rgb(0.05, 0.05, 0.06), 1.0);
            for (x, y) in [(2, 2), (3, 3), (9, 2), (8, 3), (2, 3), (9, 3)] {
                l.blend(x, y, rgb(0.05, 0.05, 0.06), 1.0);
            }
            let p = 0.85 + 0.15 * (t * 1.5).sin();
            l.blend(4, 6, rgb(0.55, 0.80, 0.45) * p, 1.0);
            l.blend(8, 6, rgb(0.55, 0.80, 0.45) * p, 1.0);
            l.blend(6, 7, rgb(0.30, 0.20, 0.22), 1.0);
        }
        Portrait::Scarecrow => {
            l.ellipse(6.0, 6.0, 4.0, 4.0, rgb(0.52, 0.46, 0.32), 1.0);
            l.rect(1, 2, 10, 1, rgb(0.20, 0.18, 0.16), 1.0);
            l.ellipse(6.0, 1.6, 3.0, 1.4, rgb(0.20, 0.18, 0.16), 1.0);
            for (x, y) in [
                (4, 5),
                (5, 6),
                (4, 6),
                (5, 5),
                (7, 5),
                (8, 6),
                (8, 5),
                (7, 6),
            ] {
                l.blend(x, y, rgb(0.15, 0.12, 0.10), 0.9);
            }
            for x in 4..=8 {
                l.blend(x, 8, rgb(0.20, 0.16, 0.12), 1.0);
            }
        }
        Portrait::Shade => {
            for y in 0..l.h {
                for x in 0..l.w {
                    l.blend(x, y, rgb(0.02, 0.02, 0.03), 1.0);
                }
            }
            l.ellipse(6.0, 6.0, 4.5, 5.0, rgb(0.06, 0.05, 0.09), 1.0);
            l.blend(4, 5, rgb(0.70, 0.76, 0.72), 1.0);
            l.blend(8, 5, rgb(0.70, 0.76, 0.72), 1.0);
        }
        Portrait::Stone => {
            for y in 0..l.h {
                for x in 0..l.w {
                    let n = hashf(x, y, 919);
                    l.blend(x, y, rgb(0.24, 0.24, 0.26) * (0.75 + 0.4 * n), 1.0);
                }
            }
            let p = 0.6 + 0.4 * (t * 1.2).sin();
            for (x, y) in [
                (2, 2),
                (3, 2),
                (5, 2),
                (7, 2),
                (8, 2),
                (2, 4),
                (4, 4),
                (5, 4),
                (8, 4),
                (9, 4),
                (3, 6),
                (4, 6),
                (6, 6),
                (8, 6),
                (2, 8),
                (5, 8),
                (6, 8),
                (9, 8),
            ] {
                l.blend(x, y, rgb(0.20, 0.32, 0.36) * p, 1.0);
            }
        }
        Portrait::Sun => {
            for y in 0..l.h {
                for x in 0..l.w {
                    let k = y as f32 / l.h as f32;
                    l.blend(
                        x,
                        y,
                        rgb(0.55, 0.45, 0.40).lerp(rgb(0.85, 0.70, 0.45), k),
                        1.0,
                    );
                }
            }
            l.glow(6.0, 6.5, 5.5, rgb(1.0, 0.85, 0.5), 0.6);
            l.ellipse(6.0, 6.5, 2.6, 2.6, rgb(1.0, 0.92, 0.70), 1.0);
            l.rect(0, 9, 12, 1, rgb(0.30, 0.40, 0.22), 1.0);
        }
        Portrait::Nhal => {
            for y in 0..l.h {
                for x in 0..l.w {
                    let k = y as f32 / l.h as f32;
                    l.blend(
                        x,
                        y,
                        rgb(0.03, 0.07, 0.10).lerp(rgb(0.05, 0.12, 0.16), k),
                        1.0,
                    );
                }
            }
            l.ellipse(6.0, 5.0, 4.8, 3.6, rgb(0.58, 0.62, 0.62), 1.0);
            l.ellipse(6.0, 8.0, 3.8, 2.2, rgb(0.48, 0.53, 0.53), 1.0);
            // gill slits along the jaw
            for (x, y) in [(1, 5), (1, 7), (10, 5), (10, 7)] {
                l.blend(x, y, rgb(0.12, 0.08, 0.09), 0.9);
            }
            // eyes like wells
            l.ellipse(3.8, 4.4, 1.5, 1.4, rgb(0.01, 0.02, 0.03), 1.0);
            l.ellipse(8.2, 4.4, 1.5, 1.4, rgb(0.01, 0.02, 0.03), 1.0);
            let p = 0.5 + 0.5 * (t * 1.3).sin();
            l.blend(4, 5, rgb(0.25, 0.48, 0.65) * p, 1.0);
            l.blend(8, 5, rgb(0.25, 0.48, 0.65) * p, 1.0);
            // a wide, lipless mouth
            l.rect(3, 8, 6, 1, rgb(0.05, 0.03, 0.04), 1.0);
            l.blend(2, 7, rgb(0.05, 0.03, 0.04), 0.8);
            l.blend(9, 7, rgb(0.05, 0.03, 0.04), 0.8);
        }
        Portrait::Lantern => {
            let fl = 1.0 + 0.06 * (t * 11.0).sin();
            let frame = rgb(0.36, 0.30, 0.21);
            l.rect(5, 1, 2, 1, frame, 1.0);
            l.rect(4, 2, 4, 1, frame, 1.0);
            l.rect(4, 7, 4, 1, frame, 1.0);
            l.rect(3, 3, 1, 4, frame, 1.0);
            l.rect(8, 3, 1, 4, frame, 1.0);
            l.rect(4, 3, 4, 4, rgb(1.0, 0.80, 0.46) * fl, 1.0);
            l.blend(5, 4, rgb(1.0, 0.95, 0.8), 1.0);
            l.glow(6.0, 5.0, 6.5, rgb(1.0, 0.62, 0.28), 0.35 * fl);
        }
        Portrait::Ysh => {
            for y in 0..l.h {
                for x in 0..l.w {
                    l.blend(x, y, rgb(0.05, 0.02, 0.07), 1.0);
                }
            }
            l.ellipse(6.0, 5.0, 5.6, 3.2, rgb(0.60, 0.62, 0.56), 1.0);
            for (x, y) in [(1, 5), (2, 4), (10, 5), (9, 6), (3, 7)] {
                l.blend(x, y, rgb(0.25, 0.15, 0.25), 0.8);
            }
            l.ellipse(6.0, 5.0, 2.4, 2.4, rgb(0.14, 0.48, 0.40), 1.0);
            l.rect(6, 3, 1, 5, rgb(0.0, 0.0, 0.0), 1.0);
            l.glow(
                6.0,
                5.0,
                5.0,
                rgb(0.1, 0.5, 0.42),
                0.25 + 0.1 * (t * 3.0).sin(),
            );
        }
    }
}
