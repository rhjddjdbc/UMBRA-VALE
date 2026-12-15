//! Rendering.
//!
//! Each frame:
//!  1. Ground tiles are painted into the G-buffer (albedo + normal + height),
//!     see `tiles.rs`.
//!  2. Everything that sticks up (trees, graves, people, the Spire, Ysh,
//!     Nhal) is depth sorted by its foot position and drawn on top.
//!  3. Deferred lighting: every pixel is lit by the lantern and any other
//!     light sources, with per pixel ray marched shadows through the tile
//!     grid (walls block, foliage dims). Underground and in the dark vale,
//!     pixels you cannot see stay black. In the open world the sun, the sky
//!     and the moon light everything, with drifting cloud shadows.
//!  4. Memory fog: explored tiles that are not lit right now are shown as a
//!     dim, desaturated, cold memory. Unexplored tiles are pure black.
//!  5. Post: mist, water glints, particles and rain, lantern bloom, the
//!     living shadows of Duskwood, hurt flash, vignette, brightness.
//!  6. UI panels are drawn as half-block pixel frames, text is ASCII
//!     (`ui.rs`).

use crate::engine::*;
use crate::entities::Kind;
use crate::game::{self, Game, Mode};
use crate::num::fract;
use crate::quest::{Item, NpcId, Weapon};
use crate::sprites;
use crate::term::Screen;
use crate::tiles;
use crate::wild;
use crate::world::{Map, MapId, Region, ShadeGrid, Tile};

pub const HUD_ROWS: i32 = 3;

pub const UI_BG: Rgb = rgb(0.022, 0.024, 0.034);
pub const UI_FRAME: Rgb = rgb(0.30, 0.33, 0.40);
pub const UI_FRAME_DARK: Rgb = rgb(0.10, 0.11, 0.14);
pub const UI_TEXT: Rgb = rgb(0.68, 0.70, 0.74);
pub const UI_DIM: Rgb = rgb(0.38, 0.40, 0.45);
pub const UI_FAINT: Rgb = rgb(0.24, 0.25, 0.29);
pub const UI_NAME: Rgb = rgb(0.80, 0.84, 0.90);
pub const UI_AMBER: Rgb = rgb(0.95, 0.72, 0.40);
pub const UI_TEAL: Rgb = rgb(0.38, 0.72, 0.64);
pub const UI_WATER: Rgb = rgb(0.45, 0.65, 0.85);
pub const HUD_BG: Rgb = rgb(0.014, 0.015, 0.021);

pub struct Layout {
    pub cols: i32,
    pub rows: i32,
    pub x0: i32,
    pub y0: i32,
    pub ok: bool,
}

/// Scene area: 80..100 columns by 20..25 rows (40..50 pixel rows) when the
/// terminal allows it, centered, with the HUD below.
pub fn layout(tc: i32, tr: i32) -> Layout {
    let cols = tc.min(100);
    let rows = (tr - HUD_ROWS).min(25);
    Layout {
        cols,
        rows,
        x0: ((tc - cols) / 2).max(0),
        y0: ((tr - rows - HUD_ROWS) / 2).max(0),
        ok: cols >= 60 && rows >= 14,
    }
}

/// No shadow ray marched yet (no f32 has these bits).
const NO_RAY: u64 = u64::MAX;

struct LightSrc {
    x: f32,
    gy: f32,
    z: f32,
    col: Rgb,
    r: f32,
    k: f32,
    lantern: bool,
}

#[derive(Clone, Copy)]
enum Obj {
    Tile(i32, i32, Tile),
    Player,
    Npc(usize),
    Creature(usize),
    Item(usize),
    Arrow(usize),
    Boss,
    Nhal,
    Tower,
    Strikes,
}

pub struct Renderer {
    pub(crate) gb: GBuffer,
    pub(crate) light: Vec<Rgb>,
    pub(crate) img: Vec<Rgb>,
    pub(crate) vis: Vec<f32>,
    /// Tiles lit and seen this frame (they become explored).
    pub seen: Vec<(i32, i32)>,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) ox: i32,
    pub(crate) oy: i32,
    pub(crate) portrait: Layer,
    tile_lights: Vec<(f32, f32, Rgb, f32, f32)>,
    /// the shadow rays of the light pass already marched, column by column:
    /// for each column and each light (and the eye, last) the ground the
    /// ray went to (its bits; NONE: no ray yet) and what came through
    ray_at: Vec<u64>,
    ray_t: Vec<f32>,
    /// what the tiles about the view let through (see ShadeGrid)
    shade: ShadeGrid,
}

impl Default for Renderer {
    fn default() -> Self {
        Renderer::new()
    }
}

impl Renderer {
    pub fn new() -> Renderer {
        Renderer {
            gb: GBuffer::new(1, 1),
            light: Vec::new(),
            img: Vec::new(),
            vis: Vec::new(),
            seen: Vec::new(),
            w: 0,
            h: 0,
            ox: 0,
            oy: 0,
            portrait: Layer::new(12, 10),
            tile_lights: Vec::new(),
            ray_at: Vec::new(),
            ray_t: Vec::new(),
            shade: ShadeGrid::default(),
        }
    }

    fn ensure(&mut self, w: i32, h: i32) {
        if w != self.w || h != self.h {
            let n = (w * h) as usize;
            self.w = w;
            self.h = h;
            self.gb = GBuffer::new(w, h);
            self.light = vec![Rgb::BLACK; n];
            self.img = vec![Rgb::BLACK; n];
            self.vis = vec![0.0; n];
        }
    }

    pub fn draw(&mut self, g: &Game, scr: &mut Screen) {
        scr.clear();
        self.seen.clear();
        let lay = layout(scr.cols, scr.rows);
        if !lay.ok {
            // what to do, said so that it can be read on the small screen
            // itself: every line wrapped to its width
            let lg = g.lang;
            let width = (scr.cols - 2).max(8) as usize;
            let mut lines: Vec<(String, Rgb)> = vec![
                (
                    crate::lang::tr(lg, "UMBRA VALE needs a larger terminal."),
                    UI_TEXT,
                ),
                (
                    crate::lang::tr(
                        lg,
                        &format!(
                            "At least 60 x 17 cells, 100 x 28 recommended (now {} x {}).",
                            scr.cols, scr.rows
                        ),
                    ),
                    UI_DIM,
                ),
                (
                    crate::lang::tr(lg, "Resize the window, or press Q to quit."),
                    UI_DIM,
                ),
            ];
            if g.quit_t > 0.0 {
                lines.push((String::new(), UI_DIM));
                lines.push((crate::lang::tr(lg, game::QUIT_QUESTION), UI_AMBER));
            }
            let mut row = 1.min(scr.rows - 1);
            for (text, col) in lines {
                for part in crate::ui::wrap_indent(&text, width, 0) {
                    scr.put_str(1, row, &part, col, Rgb::BLACK);
                    row += 1;
                }
            }
            return;
        }
        self.ensure(lay.cols, lay.rows * 2);
        match g.mode {
            Mode::Title => {
                self.draw_title(g);
                self.blit(scr, &lay);
                self.title_text(g, scr, &lay);
            }
            Mode::Help if g.help_return == Mode::Title => {
                self.draw_title(g);
                for c in self.img.iter_mut() {
                    *c = *c * 0.35;
                }
                self.help_px(&lay);
                self.blit(scr, &lay);
                self.help_text(g, scr, &lay);
            }
            Mode::Ending if g.ending_t >= game::ENDING_BLACK => {
                if g.ending_kind == 0 {
                    self.draw_ending(g, &lay);
                } else {
                    self.draw_ending_rain(g);
                }
                self.blit(scr, &lay);
                self.ending_text(g, scr, &lay);
            }
            _ => {
                self.draw_world(g);
                if g.mode == Mode::Ending {
                    let k = if g.ending_kind == 0 {
                        1.0 - smoothstep(3.0, game::ENDING_BLACK - 0.5, g.ending_t)
                    } else {
                        1.0 - smoothstep(game::ENDING_BLACK - 1.0, game::ENDING_BLACK, g.ending_t)
                    };
                    for c in self.img.iter_mut() {
                        *c = *c * k;
                    }
                }
                if g.mode == Mode::GameOver {
                    let k = (g.dead_t / 1.2).clamp(0.0, 1.0);
                    for c in self.img.iter_mut() {
                        *c = c.desat(0.8 * k) * (1.0 - 0.7 * k);
                    }
                }
                match g.mode {
                    Mode::Dialogue => self.dialogue_px(g, &lay),
                    Mode::Inventory => self.inventory_px(&lay),
                    Mode::Help => self.help_px(&lay),
                    Mode::GameOver => self.dead_px(&lay),
                    Mode::Journal => self.journal_px(&lay),
                    Mode::Map => self.map_px(g, &lay),
                    _ => {}
                }
                self.blit(scr, &lay);
                match g.mode {
                    Mode::Dialogue => self.dialogue_text(g, scr, &lay),
                    Mode::Inventory => self.inventory_text(g, scr, &lay),
                    Mode::Help => self.help_text(g, scr, &lay),
                    Mode::GameOver => self.dead_text(g, scr, &lay),
                    Mode::Journal => self.journal_text(g, scr, &lay),
                    Mode::Map => self.map_text(g, scr, &lay),
                    _ => {}
                }
                self.hud(g, scr, &lay);
            }
        }
        self.banner(g, scr, &lay);
    }

    pub(crate) fn blit(&self, scr: &mut Screen, lay: &Layout) {
        for row in 0..lay.rows {
            for col in 0..lay.cols {
                let top = self.img[((row * 2) * self.w + col) as usize];
                let bot = self.img[((row * 2 + 1) * self.w + col) as usize];
                scr.pixel_pair(lay.x0 + col, lay.y0 + row, top, bot);
            }
        }
    }

    /// Text over the scene, with the background taken from the pixels below.
    pub(crate) fn text_img(
        &self,
        scr: &mut Screen,
        lay: &Layout,
        col: i32,
        row: i32,
        s: &str,
        fg: Rgb,
    ) {
        for (k, ch) in s.chars().enumerate() {
            let c = col + k as i32;
            if c < 0 || c >= lay.cols || row < 0 || row >= lay.rows {
                continue;
            }
            let top = self.img[((row * 2) * self.w + c) as usize];
            let bot = self.img[((row * 2 + 1) * self.w + c) as usize];
            scr.put_char(lay.x0 + c, lay.y0 + row, ch, fg, top.lerp(bot, 0.5));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn text_bg(
        &self,
        scr: &mut Screen,
        lay: &Layout,
        col: i32,
        row: i32,
        s: &str,
        fg: Rgb,
        bg: Rgb,
    ) {
        for (k, ch) in s.chars().enumerate() {
            let c = col + k as i32;
            if c < 0 || c >= lay.cols || row < 0 || row >= lay.rows {
                continue;
            }
            scr.put_char(lay.x0 + c, lay.y0 + row, ch, fg, bg);
        }
    }

    pub(crate) fn set_px(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.img[(y * self.w + x) as usize] = c;
        }
    }

    // -----------------------------------------------------------------------
    // The world
    // -----------------------------------------------------------------------

    fn draw_world(&mut self, g: &Game) {
        let (w, h) = (self.w, self.h);
        let map = g.map();
        let t = g.time;
        let mut cx = g.cam.0;
        let mut cy = g.cam.1;
        if g.shake > 0.0 {
            let k = (t * 60.0) as i32;
            cx += (hashf(k, 1, 5) - 0.5) * g.shake * 6.0;
            cy += (hashf(k, 2, 5) - 0.5) * g.shake * 6.0;
        }
        let mw = map.w * 4;
        let mh = map.h * 4;
        let mut ox = (cx - w as f32 / 2.0).round() as i32;
        let mut oy = (cy - h as f32 / 2.0).round() as i32;
        ox = if mw > w {
            ox.clamp(0, mw - w)
        } else {
            (mw - w) / 2
        };
        oy = if mh > h {
            oy.clamp(0, mh - h)
        } else {
            (mh - h) / 2
        };
        self.ox = ox;
        self.oy = oy;
        self.gb.begin(ox, oy);

        let tx0 = ox.div_euclid(4) - 1;
        let tx1 = (ox + w).div_euclid(4) + 1;
        let ty0 = oy.div_euclid(4) - 1;
        let ty1 = (oy + h).div_euclid(4) + 1;
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                tiles::draw_base(&mut self.gb, g, map, tx, ty, t);
            }
        }
        tiles::draw_marks(&mut self.gb, g);

        let in_view = |x: i32, y: i32| x >= tx0 - 2 && x <= tx1 + 2 && y >= ty0 - 2 && y <= ty1 + 4;
        let mut objs: Vec<(f32, Obj)> = Vec::with_capacity(512);
        self.tile_lights.clear();
        for ty in ty0..=ty1 + 3 {
            for tx in tx0..=tx1 {
                let tile = map.get(tx, ty);
                if tile.has_object() {
                    objs.push(((ty * 4) as f32 + 3.9, Obj::Tile(tx, ty, tile)));
                }
                let (lx, ly) = ((tx * 4 + 2) as f32, (ty * 4 + 2) as f32);
                match tile {
                    Tile::Campfire => {
                        let fl = 0.85 + 0.15 * (t * 8.3 + tx as f32).sin() * (t * 3.1).cos();
                        self.tile_lights.push((
                            lx,
                            ly + 1.5,
                            rgb(1.0, 0.60, 0.28),
                            34.0,
                            1.05 * fl,
                        ));
                    }
                    Tile::CorpseCandle => {
                        self.tile_lights
                            .push((lx, ly + 1.5, rgb(0.35, 0.55, 0.65), 13.0, 0.55))
                    }
                    Tile::Crystal => {
                        self.tile_lights
                            .push((lx, ly + 1.5, rgb(0.42, 0.38, 0.85), 15.0, 0.5))
                    }
                    Tile::BindingUrn => {
                        self.tile_lights
                            .push((lx, ly + 1.5, rgb(0.30, 0.50, 0.72), 12.0, 0.45))
                    }
                    Tile::Pool => {
                        self.tile_lights
                            .push((lx, ly + 1.5, rgb(0.22, 0.42, 0.58), 9.0, 0.25))
                    }
                    Tile::Pew if map.id == MapId::Wild => {
                        let k = tiles::chapel_lights(g, tx, ty);
                        if k > 0.0 {
                            let fl = 0.85 + 0.15 * (t * 4.7 + tx as f32).sin();
                            self.tile_lights.push((
                                lx,
                                ly - 2.0,
                                rgb(0.95, 0.82, 0.55),
                                8.0,
                                0.22 * k * fl,
                            ));
                        }
                    }
                    Tile::Rune if map.id == MapId::Wild && g.first_light() => {
                        let fl = 0.8 + 0.2 * (t * 1.8).sin().abs();
                        self.tile_lights
                            .push((lx, ly, rgb(1.0, 0.78, 0.45), 26.0, 0.9 * fl));
                    }
                    _ => {}
                }
            }
        }
        if map.id == MapId::Over {
            let (gx, gy) = g.gate;
            let bx = gx * 4;
            let by = gy * 4 + 4;
            if bx > ox - 40 && bx < ox + w + 40 && by > oy && by < oy + h + 80 {
                objs.push((by as f32, Obj::Tower));
            }
        }
        for (i, n) in g.npcs.iter().enumerate() {
            if n.map == map.id && in_view(n.x, n.y) {
                let (_, ry) = n.render_pos();
                objs.push((ry * 4.0 + 4.0, Obj::Npc(i)));
            }
        }
        for (i, c) in g.creatures.iter().enumerate() {
            if c.map == map.id && (c.alive || c.dead_t < 0.7) && in_view(c.x, c.y) {
                let (_, ry) = c.render_pos();
                objs.push((ry * 4.0 + 4.0, Obj::Creature(i)));
            }
        }
        for (i, it) in g.items.iter().enumerate() {
            if !it.taken
                && it.map == map.id
                && in_view(it.x, it.y)
                && !map.get(it.x, it.y).is_water()
            {
                objs.push(((it.y * 4) as f32 + 3.5, Obj::Item(i)));
            }
        }
        for (i, a) in g.arrows.iter().enumerate() {
            if a.alive && a.map == map.id {
                objs.push((a.y + 3.0, Obj::Arrow(i)));
            }
        }
        if g.boss_visible() {
            objs.push(((g.boss.center.1 * 4 + 7) as f32, Obj::Boss));
        }
        if map.id == MapId::Deep && map.w > 1 {
            objs.push(((g.nhal.center.1 * 4 + 6) as f32, Obj::Nhal));
        }
        let pose = sprites::player_pose(&g.player);
        objs.push((pose.foot_y, Obj::Player));
        if map.id == MapId::Spire && !g.strikes.is_empty() {
            objs.push((1.0e9, Obj::Strikes));
        }
        objs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for &(_, o) in objs.iter() {
            match o {
                Obj::Tile(tx, ty, tile) => tiles::draw_tile_obj(&mut self.gb, g, map, tx, ty, tile),
                Obj::Player => self.draw_player(g, &pose),
                Obj::Npc(i) => self.draw_npc(g, i),
                Obj::Creature(i) => self.draw_creature(g, i),
                Obj::Item(i) => self.draw_item(g, i),
                Obj::Arrow(i) => self.draw_arrow(g, i),
                Obj::Boss => tiles::draw_boss(&mut self.gb, g),
                Obj::Nhal => {
                    if !g.nhal.dead || g.mode == Mode::Dialogue {
                        tiles::draw_nhal(&mut self.gb, g)
                    }
                }
                Obj::Tower => tiles::draw_tower(&mut self.gb, g),
                Obj::Strikes => tiles::draw_strikes(&mut self.gb, g),
            }
        }

        let lights = self.collect_lights(g, map, &pose);
        self.light_pass(g, map, &lights);
        self.post(g, map, &pose);
    }

    fn draw_player(&mut self, g: &Game, pose: &sprites::Pose) {
        let p = &g.player;
        self.gb
            .shade_ellipse(pose.foot_x, pose.foot_y - 0.6, 2.6, 1.1, 0.5);
        if let Some(f) = g.fishing.as_ref() {
            // the line and its bobber
            let (lx, ly) = (pose.foot_x, pose.foot_y - 5.0);
            let bx = (f.x * 4 + 2) as f32;
            let by = (f.y * 4 + 2) as f32
                + if f.biting && (g.time * 10.0) as i32 % 2 == 0 {
                    1.0
                } else {
                    0.0
                };
            let steps = 16;
            for k in 0..=steps {
                let s = k as f32 / steps as f32;
                let x = lx + (bx - lx) * s;
                let y = ly + (by - ly) * s - (s * std::f32::consts::PI).sin() * 3.0;
                self.gb.put(
                    x.round() as i32,
                    y.round() as i32,
                    rgb(0.55, 0.55, 0.55),
                    N_UP,
                    pose.foot_y,
                    0.7,
                );
            }
            self.gb.put(
                bx as i32,
                by as i32,
                rgb(0.85, 0.25, 0.20),
                N_UP,
                by + 1.0,
                1.0,
            );
        }
        if p.invuln > 0.0 && ((g.time * 14.0) as i32) % 2 == 0 {
            return;
        }
        let glow = if p.fuel > 0.0 {
            0.7 + 0.3 * g.fuel_frac()
        } else {
            0.18
        };
        let tint = if g.hurt_flash > 0.5 {
            Some((rgb(0.8, 0.82, 0.86), 0.5))
        } else {
            None
        };
        sprites::draw_sprite(
            &mut self.gb,
            pose.rows,
            sprites::cloak_pal(g.cloak),
            pose.left,
            pose.bottom,
            pose.flip,
            pose.foot_y - 0.5,
            1.0,
            glow,
            tint,
            true,
        );
        self.draw_player_rim(g, pose);
        if g.swing > 0.0 {
            self.draw_swing(g, pose);
        }
    }

    /// A thin rim of light along the hood and the side of the body away from
    /// the lantern, so the bearer reads against the dark without breaking the
    /// mood: cool like moonlight while the flame is healthy, a warm ember
    /// glow when it fails, a red flash when you are hurt, nothing at all in
    /// broad daylight (the dark outline does that job there).
    fn draw_player_rim(&mut self, g: &Game, pose: &sprites::Pose) {
        let dark = 1.0 - g.daylight();
        let hurt = (g.hurt_flash * 1.4).min(1.0);
        if dark < 0.05 && hurt <= 0.0 {
            return;
        }
        let rows = pose.rows;
        let h = rows.len() as i32;
        let at = |c: i32, r: i32| -> char {
            if r < 0 || r >= h || c < 0 {
                return '.';
            }
            let line = rows[r as usize].as_bytes();
            if c >= line.len() as i32 {
                '.'
            } else {
                line[c as usize] as char
            }
        };
        let body = |c: i32, r: i32| !matches!(at(c, r), '.' | ' ' | 'G' | 'l');
        let empty = |c: i32, r: i32| matches!(at(c, r), '.' | ' ');
        let failing = g.player.fuel <= 0.0 || g.fuel_frac() < 0.25;
        let base = if failing {
            rgb(0.15, 0.085, 0.04)
        } else {
            // a faint light the color of the cloak itself
            sprites::cloak_light(g.cloak) * 0.17
        };
        // a bright lantern lights the figure itself; the rim matters most
        // when the flame is low
        let need = 0.55 + 0.6 * (1.0 - g.fuel_frac());
        let col = base * (dark.clamp(0.0, 1.0) * need) + rgb(0.45, 0.10, 0.07) * hurt;
        let w = rows.iter().map(|l| l.len()).max().unwrap_or(0) as i32;
        for r in 0..h {
            for c in 0..w {
                // the back (away from the lantern, which is drawn on the
                // right of the sprite) and the top of the hood
                if !body(c, r) || !(empty(c - 1, r) || empty(c, r - 1)) {
                    continue;
                }
                let cx = if pose.flip { w - 1 - c } else { c };
                self.gb.emit(pose.left + cx, pose.bottom - h + r, col);
            }
        }
    }

    /// The arc of a blow, swept across the direction you face. Every weapon
    /// leaves its own trail: grey iron, bright silver, a broad wooden sweep,
    /// a blue-white streak of star iron.
    fn draw_swing(&mut self, g: &Game, pose: &sprites::Pose) {
        let w = g.weapon();
        let (fx, fy) = g.player.facing.delta();
        let k = (1.0 - g.swing / 0.16).clamp(0.0, 1.0);
        let (col, glow, reach, spread) = match w {
            Weapon::Hands => (rgb(0.85, 0.78, 0.70), 0.15, 3.0, 0.5),
            Weapon::GraveIron => (rgb(0.82, 0.84, 0.88), 0.35, 5.0, 1.0),
            Weapon::SilverKnife => (rgb(0.95, 0.97, 1.00), 0.55, 4.0, 0.7),
            Weapon::Oar => (rgb(0.86, 0.72, 0.50), 0.28, 6.5, 1.5),
            Weapon::Starforged => (rgb(0.70, 0.86, 1.00), 1.0, 5.5, 1.1),
        };
        let cx = pose.foot_x;
        let cy = pose.foot_y - 4.0;
        let base = (fy as f32).atan2(fx as f32);
        let a0 = base - spread;
        let a = a0 + 2.0 * spread * k;
        let steps = 12;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let ang = a0 + (a - a0) * t;
            let fade = 0.35 + 0.65 * t;
            let inner = if w == Weapon::Oar {
                reach - 2.0
            } else {
                reach - 1.0
            };
            let mut r = inner;
            while r <= reach + 0.01 {
                let x = (cx + ang.cos() * r).round() as i32;
                let y = (cy + ang.sin() * r * 0.75).round() as i32;
                self.gb
                    .put(x, y, col * fade, N_UP, pose.foot_y + 0.5, 0.85 * fade);
                if glow > 0.0 {
                    self.gb.emit(x, y, col * (glow * fade));
                }
                r += 1.0;
            }
        }
    }

    fn draw_npc(&mut self, g: &Game, i: usize) {
        let n = &g.npcs[i];
        let (rows, pal) = sprites::npc_sprite(n.id);
        let w = rows[0].len() as i32;
        let (rx, ry) = n.render_pos();
        let foot_x = rx * 4.0 + 2.0;
        let foot_y = ry * 4.0 + 4.0;
        let player_left = g.player.x < n.x;
        let flip = if sprites::npc_faces_left(n.id) {
            !player_left
        } else {
            player_left
        };
        let bob = match n.id {
            NpcId::Wren | NpcId::Hart | NpcId::Pilgrim | NpcId::Fawn => {
                if ((g.time * 0.9 + (n.seed % 100) as f32 * 0.01) % 2.0) < 1.0 {
                    0
                } else {
                    1
                }
            }
            NpcId::LastShade => ((g.time * 2.0).sin() * 0.9).round() as i32 + 1,
            _ => 0,
        };
        self.gb
            .shade_ellipse(foot_x, foot_y - 0.6, w as f32 * 0.45, 1.1, 0.45);
        let left = (foot_x - w as f32 / 2.0).round() as i32;
        sprites::draw_sprite(
            &mut self.gb,
            rows,
            pal,
            left,
            foot_y as i32 - bob,
            flip,
            foot_y - 0.5,
            if n.id == NpcId::LastShade { 0.9 } else { 1.0 },
            1.0,
            None,
            n.id != NpcId::LastShade,
        );
    }

    fn draw_creature(&mut self, g: &Game, i: usize) {
        let c = &g.creatures[i];
        let (rx, ry) = c.render_pos();
        let foot_x = rx * 4.0 + 2.0;
        let foot_y = ry * 4.0 + 4.0;
        if c.hidden && c.alive {
            if c.kind == Kind::MereMother {
                // two pale eyes under the black water
                let p = 0.5 + 0.5 * (g.time * 2.0).sin();
                for dx in [-1, 2] {
                    self.gb.emit(
                        foot_x as i32 + dx,
                        foot_y as i32 - 2,
                        rgb(0.30, 0.45, 0.38) * p,
                    );
                }
            }
            return;
        }
        let moving = c.move_t < 1.0;
        let frame = (((g.time * if moving { 8.0 } else { 3.0 }) + (c.seed % 7) as f32 * 0.3) as i32
            & 1) as usize;
        let (rows, pal) = sprites::creature_sprite(c.kind, frame);
        let w = rows[0].len() as i32;
        let hover = match c.kind {
            Kind::Shade => {
                ((g.time * 2.3 + (c.seed % 100) as f32 * 0.1).sin() * 0.9).round() as i32 + 1
            }
            Kind::Bird if moving => 3,
            _ => 0,
        };
        let alpha = if c.alive {
            if c.kind == Kind::Shade {
                0.93
            } else {
                1.0
            }
        } else {
            (1.0 - c.dead_t / 0.7).max(0.0)
        };
        let tint = if c.hurt > 0.0 {
            Some((rgb(0.85, 0.88, 0.92), 0.85))
        } else if c.winding {
            Some((rgb(0.55, 0.62, 0.66), 0.35 + 0.25 * (g.time * 20.0).sin()))
        } else if c.kind.is_animal() && g.cur == MapId::Wild && g.drought > 0.5 {
            Some((rgb(0.35, 0.32, 0.28), (g.drought - 0.5) * 0.6))
        } else {
            None
        };
        // face the way it last moved, or the player
        let dxm = c.x as f32 - c.from.0;
        let flip = if dxm.abs() > 0.01 {
            dxm > 0.0
        } else {
            g.player.x > c.x
        };
        let big = c.kind.is_boss() || matches!(c.kind, Kind::Bear | Kind::Antlered);
        if c.kind == Kind::Shade {
            self.gb
                .shade_ellipse(foot_x, foot_y - 1.0, 4.2, 1.9, 0.6 * alpha);
        } else {
            let r = if big { 4.0 } else { 2.6 };
            self.gb
                .shade_ellipse(foot_x, foot_y - 0.6, r, 1.0, 0.45 * alpha);
        }
        let left = (foot_x - w as f32 / 2.0).round() as i32;
        let bottom = foot_y.round() as i32 - hover;
        sprites::draw_sprite(
            &mut self.gb,
            rows,
            pal,
            left,
            bottom,
            flip,
            foot_y - 0.5,
            alpha,
            1.0,
            tint,
            c.kind != Kind::Shade,
        );
    }

    fn draw_item(&mut self, g: &Game, i: usize) {
        let it = &g.items[i];
        let (rows, pal) = sprites::item_sprite(it.item);
        let w = rows[0].len() as i32;
        let hgt = rows.len() as i32;
        let bob = if ((g.time * 1.4 + i as f32 * 0.7) % 2.0) < 1.0 {
            0
        } else {
            1
        };
        let foot_y = (it.y * 4 + 4) as f32;
        let left = it.x * 4 + 2 - w / 2;
        let bottom = it.y * 4 + 4 - bob;
        self.gb
            .shade_ellipse((it.x * 4 + 2) as f32, foot_y - 0.6, 1.8, 0.8, 0.4);
        let glow = match it.item {
            Item::FlameShard | Item::Sunstone => 0.75 + 0.25 * (g.time * 3.0).sin(),
            _ => 1.0,
        };
        sprites::draw_sprite(
            &mut self.gb,
            rows,
            pal,
            left,
            bottom,
            false,
            foot_y - 0.5,
            1.0,
            glow,
            None,
            true,
        );
        if fract(g.time * 0.6 + i as f32 * 0.37) < 0.05 {
            self.gb
                .emit(left + w - 1, bottom - hgt, rgb(0.45, 0.48, 0.5));
        }
    }

    fn draw_arrow(&mut self, g: &Game, i: usize) {
        let a = &g.arrows[i];
        let (dx, dy) = (a.dx as f32, a.dy as f32);
        for k in 0..4 {
            let x = (a.x - dx * k as f32).round() as i32;
            let y = (a.y - dy * k as f32).round() as i32;
            let c = if k == 0 {
                rgb(0.62, 0.62, 0.66)
            } else if k == 3 {
                rgb(0.70, 0.70, 0.68)
            } else {
                rgb(0.45, 0.34, 0.22)
            };
            self.gb.put(x, y, c, N_UP, a.y + 3.0, 1.0);
        }
    }

    // -----------------------------------------------------------------------
    // Lighting
    // -----------------------------------------------------------------------

    fn collect_lights(&self, g: &Game, map: &Map, pose: &sprites::Pose) -> Vec<LightSrc> {
        let mut v = Vec::new();
        let t = g.time;
        let f = g.fuel_frac();
        let fl = lantern_flicker(g);
        let (lx, ly) = sprites::lantern_px(pose);
        let lit = g.player.fuel > 0.0;
        let fb = (g.flare_t / 0.4).clamp(0.0, 1.0);
        let col = if g.moon_lantern {
            rgb(0.66, 0.76, 1.0).lerp(rgb(0.45, 0.55, 0.85), (1.0 - f) * (1.0 - f))
        } else {
            rgb(1.0, 0.78, 0.50).lerp(rgb(0.95, 0.52, 0.26), (1.0 - f) * (1.0 - f))
        };
        v.push(LightSrc {
            x: pose.foot_x + (lx - pose.foot_x).clamp(-1.5, 1.5),
            gy: pose.foot_y - 0.5,
            z: (pose.foot_y - ly).max(1.0),
            col,
            // opening the lantern (L) floods the world with light for a moment
            r: g.lantern_radius() * (0.97 + 0.03 * fl) * (1.0 + 0.9 * fb),
            // in broad daylight the little flame hardly matters
            k: (if lit {
                1.35 * (0.5 + 0.5 * f) * fl
            } else {
                0.28 * fl
            }) * (1.0 - 0.9 * g.daylight() * (1.0 - fb))
                * (1.0 + 1.8 * fb),
            lantern: true,
        });
        let x0 = self.ox as f32 - 40.0;
        let x1 = (self.ox + self.w) as f32 + 40.0;
        let y0 = self.oy as f32 - 40.0;
        let y1 = (self.oy + self.h) as f32 + 60.0;
        let near = |x: f32, y: f32| x > x0 && x < x1 && y > y0 && y < y1;
        for s in g.shrines.iter().filter(|s| s.map == map.id && s.lit) {
            let sx = (s.x * 4 + 2) as f32;
            let sy = (s.y * 4 + 4) as f32;
            if !near(sx, sy) {
                continue;
            }
            let fl = 0.88 + 0.12 * (t * 6.3 + s.x as f32).sin() * (t * 2.1).cos();
            v.push(LightSrc {
                x: sx,
                gy: sy - 0.2,
                z: 5.0,
                col: rgb(0.40, 0.58, 0.74),
                r: 24.0,
                k: 0.85 * fl,
                lantern: false,
            });
        }
        for &(x, y, c, r, k) in self.tile_lights.iter() {
            v.push(LightSrc {
                x,
                gy: y,
                z: 4.0,
                col: c,
                r,
                k,
                lantern: false,
            });
        }
        if map.id == MapId::Spire {
            for b in g.braziers.iter().filter(|b| b.lit) {
                let bx = (b.x * 4 + 2) as f32;
                let by = (b.y * 4 + 4) as f32;
                let fl = 0.85 + 0.15 * (t * 7.7 + b.x as f32 * 3.0).sin();
                v.push(LightSrc {
                    x: bx,
                    gy: by - 0.2,
                    z: 6.0,
                    col: rgb(0.48, 0.64, 0.80),
                    r: 22.0,
                    k: 0.8 * fl,
                    lantern: false,
                });
            }
            if g.boss_visible() {
                let ex = (g.boss.center.0 * 4 + 2) as f32;
                let ey = (g.boss.center.1 * 4 + 4) as f32;
                let open = g.boss.eye;
                let pulse = 0.85 + 0.15 * (t * 1.9).sin();
                v.push(LightSrc {
                    x: ex,
                    gy: ey,
                    z: 6.0,
                    col: rgb(0.22, 0.12, 0.32).lerp(rgb(0.20, 0.62, 0.52), open),
                    r: 16.0 + 22.0 * open,
                    k: (0.35 + 0.6 * open) * pulse,
                    lantern: false,
                });
            }
        }
        if map.id == MapId::Deep && map.w > 1 && !g.nhal.dead {
            let (cx, cy) = g.nhal.center;
            let rise = g.nhal.rise;
            v.push(LightSrc {
                x: (cx * 4 + 2) as f32,
                gy: (cy * 4 + 4) as f32,
                z: 5.0,
                col: rgb(0.30, 0.48, 0.62),
                r: 18.0 + 10.0 * rise,
                k: 0.35 + 0.35 * rise,
                lantern: false,
            });
        }
        for it in g.items.iter() {
            if it.taken || it.map != map.id {
                continue;
            }
            let (c, r, k) = match it.item {
                Item::FlameShard => (rgb(0.45, 0.65, 0.95), 15.0, 0.6 + 0.15 * (t * 3.0).sin()),
                Item::Sunstone => (rgb(1.0, 0.80, 0.45), 14.0, 0.55 + 0.1 * (t * 2.0).sin()),
                _ => continue,
            };
            let sx = (it.x * 4 + 2) as f32;
            let sy = (it.y * 4 + 4) as f32;
            if near(sx, sy) {
                v.push(LightSrc {
                    x: sx,
                    gy: sy - 0.2,
                    z: 3.0,
                    col: c,
                    r,
                    k,
                    lantern: false,
                });
            }
        }
        if map.id == MapId::Over && g.gate_open {
            let (gx, gy) = g.gate;
            v.push(LightSrc {
                x: (gx * 4 + 2) as f32,
                gy: (gy * 4 + 4) as f32,
                z: 4.0,
                col: rgb(0.15, 0.45, 0.30),
                r: 18.0,
                k: 0.5 + 0.1 * (t * 2.0).sin(),
                lantern: false,
            });
        }
        v
    }

    fn light_pass(&mut self, g: &Game, map: &Map, lights: &[LightSrc]) {
        let (w, h) = (self.w, self.h);
        let (ox, oy) = (self.ox, self.oy);
        let t = g.time;
        let f = g.fuel_frac();
        let eye = (lights[0].x, lights[0].gy);
        let outdoor = map.id == MapId::Wild;
        let env = g.env();
        let (day, sun, sky, sun_dir) = match env.as_ref() {
            Some(e) => (e.day, e.sun, e.sky, e.sun_dir),
            None => (0.0, Rgb::BLACK, Rgb::BLACK, N_UP),
        };
        let overcast = if g.mode == Mode::Healing { 0.55 } else { 1.0 };
        let moon = if outdoor {
            (1.0 - day).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let moon_col = rgb(0.032, 0.040, 0.066);
        let mem_k = if outdoor {
            0.12
        } else {
            0.19 * (0.3 + 0.7 * f)
        };
        let region = map.region(g.player.x, g.player.y);
        let mist_k = match region {
            Region::Village | Region::Spire => 0.35,
            Region::Duskwood | Region::Mere | Region::Nave => 0.65,
            Region::Blight | Region::Hills => 0.5,
            Region::Barrow | Region::Mine | Region::Deep => 0.3,
            Region::Wild => {
                if g.mode == Mode::Healing {
                    0.6
                } else {
                    0.06 + 0.25 * (1.0 - day)
                }
            }
            // the wind keeps the heath clear; the fen keeps its mist until
            // the drought burns it off
            Region::Heath => 0.02 + 0.12 * (1.0 - day),
            Region::Fen => {
                if g.mode == Mode::Healing {
                    0.7
                } else {
                    (0.45 + 0.3 * (1.0 - day)) * (1.0 - 0.8 * g.drought)
                }
            }
        };
        // A shadow ray depends on where it starts and on the ground the pixel
        // stands on: a pixel on the same ground as one above it in its column
        // (a tree, a wall, a figure) has the very same rays. So each column
        // keeps the last ray of each light, and the ray from the eye.
        let eye_k = lights.len();
        let per_col = lights.len() + 1;
        self.ray_at.clear();
        self.ray_at.resize(w as usize * per_col, NO_RAY);
        self.ray_t.clear();
        self.ray_t.resize(w as usize * per_col, 0.0);
        let mut ray_at = std::mem::take(&mut self.ray_at);
        let mut ray_t = std::mem::take(&mut self.ray_t);
        // The rays run between the lights and the ground in view: the shade
        // grid covers the tiles of both, and a little more.
        let (mut lo, mut hi) = ((ox, oy), (ox + w, oy + h));
        for s in lights {
            if s.x.is_finite() && s.gy.is_finite() && s.x.abs() < 1e6 && s.gy.abs() < 1e6 {
                lo = (lo.0.min(s.x as i32), lo.1.min(s.gy as i32));
                hi = (hi.0.max(s.x as i32), hi.1.max(s.gy as i32));
            }
        }
        let mut shade = std::mem::take(&mut self.shade);
        map.shade_grid(
            &mut shade,
            floor_i32(lo.0 as f32 * 0.25) - 3,
            floor_i32(lo.1 as f32 * 0.25) - 3,
            floor_i32(hi.0 as f32 * 0.25) + 3,
            floor_i32(hi.1 as f32 * 0.25) + 6,
        );
        // (the ray from (x0, y0) of light k to the ground at gy in column sx)
        let mut ray = |k: usize, sx: i32, x0: f32, y0: f32, wx: f32, gy: f32, tx: i32, ty: i32| {
            let slot = sx as usize * per_col + k;
            if ray_at[slot] != gy.to_bits() as u64 {
                ray_at[slot] = gy.to_bits() as u64;
                ray_t[slot] = map.transmittance(Some(&shade), x0, y0, wx, gy, tx, ty);
            }
            ray_t[slot]
        };
        for sy in 0..h {
            for sx in 0..w {
                let i = (sy * w + sx) as usize;
                if !self.gb.solid[i] {
                    self.img[i] = Rgb::BLACK;
                    self.light[i] = Rgb::BLACK;
                    self.vis[i] = 0.0;
                    continue;
                }
                let wx = (ox + sx) as f32 + 0.5;
                let wy = (oy + sy) as f32 + 0.5;
                let gy = self.gb.ground_y[i];
                let z = self.gb.z[i];
                let tx = floor_i32(wx * 0.25);
                let ty = floor_i32(gy * 0.25);
                let explored = map.is_explored(tx, ty);
                let vis = if outdoor {
                    1.0
                } else {
                    ray(eye_k, sx, eye.0, eye.1, wx, gy, tx, ty)
                };
                let n = self.gb.normal[i];
                let mut l = Rgb::BLACK;
                if vis > 0.0 {
                    for (k, s) in lights.iter().enumerate() {
                        let dx = s.x - wx;
                        let dy = s.gy - gy;
                        let dz = s.z - z;
                        let d2 = dx * dx + dy * dy + dz * dz * 0.6;
                        let r2 = s.r * s.r;
                        if d2 >= r2 {
                            continue;
                        }
                        let tr = if s.lantern {
                            if outdoor {
                                ray(eye_k, sx, eye.0, eye.1, wx, gy, tx, ty)
                            } else {
                                vis
                            }
                        } else {
                            vis * ray(k, sx, s.x, s.gy, wx, gy, tx, ty)
                        };
                        if tr <= 0.0 {
                            continue;
                        }
                        let a = 1.0 - d2 / r2;
                        let att = a * a * (3.0 - 2.0 * a);
                        let vx = s.x - wx;
                        let vy = (s.gy - s.z) - wy;
                        let vz = s.z + 9.0;
                        let len = (vx * vx + vy * vy + vz * vz).sqrt().max(0.001);
                        let lam =
                            ((n[0] * vx + n[1] * vy + n[2] * vz) / len).max(0.0) * 0.75 + 0.25;
                        l = l + s.col * (s.k * att * lam * tr);
                    }
                }
                if outdoor {
                    if day > 0.0 {
                        let lam = (n[0] * sun_dir[0] + n[1] * sun_dir[1] + n[2] * sun_dir[2])
                            .max(0.0)
                            * 0.8
                            + 0.2;
                        let shade = 1.0 - 0.38 * wild::cloud(wx, wy, t);
                        l = l
                            + sun * (day * lam * shade * overcast)
                            + sky * (day * (0.28 + 0.22 * n[2]) * overcast);
                    }
                    if moon > 0.0 {
                        l = l + moon_col * (moon * (0.6 + 0.4 * n[2]));
                    }
                }
                self.light[i] = l;
                self.vis[i] = vis;
                let alb = self.gb.albedo[i];
                let mut c = alb * l;
                let em = self.gb.emissive[i];
                if vis > 0.0 {
                    c = c + em * vis.max(0.35);
                } else if explored {
                    c = c + em * 0.25;
                }
                let ll = l.luma();
                if explored {
                    let fog_w = (1.0 - ll * 5.0).clamp(0.0, 1.0);
                    let mem = alb.desat(0.75) * mem_k;
                    c = c + rgb(mem.r * 0.78, mem.g * 0.92, mem.b * 1.2) * fog_w;
                }
                if ll > 0.01 {
                    let m = fbm(wx * 0.045 + t * 0.25, wy * 0.08 - t * 0.04, 4711, 3);
                    let m = smoothstep(0.38, 0.8, m);
                    c = c + l * (m * mist_k * 0.16);
                }
                if self.gb.water[i] && ll > 0.0 {
                    let wn = value_noise(wx * 0.55 + t * 0.7, wy * 1.3 - t * 0.35, 515);
                    let s = smoothstep(0.70, 0.93, wn);
                    c = c + l * (s * 0.4);
                }
                self.img[i] = c;
                if vis > 0.05 && ll > 0.05 {
                    self.seen.push((tx, ty));
                }
            }
        }
        self.ray_at = ray_at;
        self.ray_t = ray_t;
        self.shade = shade;
    }

    fn post(&mut self, g: &Game, map: &Map, pose: &sprites::Pose) {
        let (w, h) = (self.w, self.h);
        let (ox, oy) = (self.ox as f32, self.oy as f32);
        let t = g.time;
        let f = g.fuel_frac();
        let day = g.daylight();

        for p in g.particles.iter() {
            if p.map != map.id {
                continue;
            }
            let sx = floor_i32(p.x - ox);
            let sy = floor_i32(p.y - oy);
            let k = (p.life / p.max_life).clamp(0.0, 1.0);
            let streak = if p.vy > 80.0 { 3 } else { 1 };
            for s in 0..streak {
                let xo = if p.vx < 0.0 { s / 2 } else { 0 };
                let (x, y) = (sx + xo, sy - s);
                if x < 0 || y < 0 || x >= w || y >= h {
                    continue;
                }
                let i = (y * w + x) as usize;
                if p.emissive {
                    if self.vis[i] > 0.0 || !self.gb.solid[i] {
                        self.img[i] = self.img[i] + p.color * k;
                    }
                } else if streak > 1 {
                    // rain
                    self.img[i] = self.img[i].lerp(p.color * (0.25 + 0.5 * day), 0.45);
                } else {
                    let l = self.light[i];
                    if l.luma() > 0.02 {
                        self.img[i] = self.img[i].lerp(p.color * l, 0.75 * k);
                    }
                }
            }
        }

        // Bloom around the flame (the sun drowns it out).
        let (lx, ly) = sprites::lantern_px(pose);
        let fl = lantern_flicker(g);
        let lit = g.player.fuel > 0.0;
        let dim = 1.0 - 0.8 * day;
        let br = if lit { (4.0 + 6.0 * f) * fl } else { 2.5 };
        let bk = (if lit { (0.20 + 0.22 * f) * fl } else { 0.07 }) * dim;
        let bcol = if g.moon_lantern {
            rgb(0.55, 0.66, 1.0)
        } else {
            rgb(1.0, 0.66, 0.30)
        };
        let blink = g.player.invuln > 0.0 && ((g.time * 14.0) as i32) % 2 == 0;
        if !blink && bk > 0.005 {
            let cx = lx - ox;
            let cy = ly - oy;
            for y in floor_i32(cy - br)..=ceil_i32(cy + br) {
                for x in floor_i32(cx - br)..=ceil_i32(cx + br) {
                    if x < 0 || y < 0 || x >= w || y >= h {
                        continue;
                    }
                    let dx = x as f32 + 0.5 - cx;
                    let dy = y as f32 + 0.5 - cy;
                    let d = (dx * dx + dy * dy).sqrt() / br;
                    if d < 1.0 {
                        let i = (y * w + x) as usize;
                        self.img[i] = self.img[i] + bcol * ((1.0 - d) * (1.0 - d) * bk);
                    }
                }
            }
        }

        // The living shadows of Duskwood.
        for ws in g.wisps.iter() {
            let cx = ws.x - ox;
            let cy = ws.y - oy;
            let r = ws.r;
            for y in floor_i32(cy - r)..=ceil_i32(cy + r) {
                for x in floor_i32(cx - r)..=ceil_i32(cx + r) {
                    if x < 0 || y < 0 || x >= w || y >= h {
                        continue;
                    }
                    let dx = (x as f32 + 0.5 - cx) / r;
                    let dy = (y as f32 + 0.5 - cy) / (r * 0.6);
                    let d = dx * dx + dy * dy;
                    if d >= 1.0 {
                        continue;
                    }
                    let wob = value_noise(x as f32 * 0.35 + t * 0.8, y as f32 * 0.35, ws.seed);
                    let k = (1.0 - d).powf(1.3) * 0.85 * (0.7 + 0.3 * wob);
                    let i = (y * w + x) as usize;
                    self.img[i] = self.img[i] * (1.0 - k);
                }
            }
            if f < 0.4 && ((t * 0.5 + (ws.seed % 100) as f32 * 0.07) % 3.0) < 2.2 {
                let e = rgb(0.40, 0.45, 0.42) * ((0.4 - f) * 2.0);
                for ex in [-1.5f32, 1.5] {
                    let x = floor_i32(cx + ex);
                    let y = floor_i32(cy - 1.0);
                    if x >= 0 && y >= 0 && x < w && y < h {
                        let i = (y * w + x) as usize;
                        self.img[i] = self.img[i] + e;
                    }
                }
            }
        }

        // Rain darkens and cools everything.
        if g.mode == Mode::Healing {
            for c in self.img.iter_mut() {
                *c = c.lerp(rgb(c.luma() * 0.8, c.luma() * 0.9, c.luma() * 1.1), 0.35);
            }
        }
        // The sun blinked.
        if g.blink_t > 0.0 && map.id == MapId::Wild {
            let k = (g.blink_t / 0.35).clamp(0.0, 1.0);
            for c in self.img.iter_mut() {
                *c = *c * (1.0 - 0.8 * k);
            }
        }

        if g.hurt_flash > 0.0 {
            let hf = g.hurt_flash;
            for c in self.img.iter_mut() {
                *c = c.desat(0.7 * hf) * (1.0 - 0.25 * hf);
            }
        }

        let vs = (0.55 + 0.35 * (1.0 - f)) * (1.0 - 0.65 * day);
        let bright = g.brightness;
        for y in 0..h {
            let ny = (y as f32 + 0.5) / h as f32 * 2.0 - 1.0;
            for x in 0..w {
                let nx = (x as f32 + 0.5) / w as f32 * 2.0 - 1.0;
                let d = (nx * nx + ny * ny).sqrt() / std::f32::consts::SQRT_2;
                let v = 1.0 - vs * smoothstep(0.35, 1.0, d);
                let i = (y * w + x) as usize;
                self.img[i] = tone(self.img[i] * (v * bright));
            }
        }
    }
}

/// Gentle display curve: lifts the mid darks so shapes read, keeps black black.
pub fn tone(c: Rgb) -> Rgb {
    // (what is not above zero, NaN too, is 0 after the curve: much of a
    // night is black, and a power costs a call)
    let f = |v: f32| if v > 0.0 { v.powf(0.82) } else { 0.0 };
    rgb(f(c.r), f(c.g), f(c.b))
}

pub fn lantern_flicker(g: &Game) -> f32 {
    let t = g.time;
    let f = g.fuel_frac();
    let base = 1.0
        + 0.045 * (t * 11.0).sin()
        + 0.035 * (t * 23.7 + 1.3).sin()
        + 0.06 * (value_noise(t * 7.0, 0.5, 3) - 0.5);
    let sputter = if f < 0.25 {
        let k = (0.25 - f) / 0.25;
        let n = value_noise(t * 5.0, 1.5, 9);
        if n > 0.62 {
            1.0 - k * 0.55 * ((n - 0.62) / 0.38)
        } else {
            1.0
        }
    } else {
        1.0
    };
    base * sputter
}
