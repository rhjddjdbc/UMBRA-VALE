//! Creatures and bosses: the hunting dark, the three guardians of the Flame
//! Shards, the animals of the open world, Ysh in its pit and Nhal in its
//! pool. Also every blow that lands on them, arrows, telegraphed floor
//! attacks and what the fallen leave behind.
//!
//! Pathfinding is a breadth first distance map from the player (one through
//! walkable ground, one that also crosses water for things that swim),
//! rebuilt in a window around the player when the player moves.

use std::collections::VecDeque;

use crate::audio::{Beast, Matter, Sfx};
use crate::engine::{floor_i32, rgb};
use crate::entities::*;
use crate::game::{Game, Mark, Mode, Strike, INHALE_DRAIN};
use crate::hear;
use crate::quest::{self, Flag, Item, Weapon};
use crate::world::{self, MapId, Tile};

/// How far (in steps) the distance map reaches.
const DIST_RANGE: i32 = 40;
/// Creatures further away than this (manhattan) do nothing.
const ACTIVE_RANGE: i32 = 40;
/// How near (in steps) something that hunts you must be for a fight to be on,
/// and how many seconds the music of a fight lingers after the last of them.
const FIGHT_RANGE: i32 = 7;
const FIGHT_LINGER: f32 = 6.0;
/// Where the Mother of the Mere's pearl washes up.
pub const PEARL_ISLE: (i32, i32) = (103, 82);

impl Game {
    // -----------------------------------------------------------------------
    // Distance maps
    // -----------------------------------------------------------------------

    pub fn compute_dist(&mut self) {
        let (w, h) = (self.map().w, self.map().h);
        let n = (w * h) as usize;
        if self.dist.len() < n {
            self.dist.resize(n, i32::MAX);
            self.dist_swim.resize(n, i32::MAX);
        }
        let (px, py) = (self.player.x, self.player.y);
        let r = DIST_RANGE + 2;
        for y in (py - r).max(0)..=(py + r).min(h - 1) {
            for x in (px - r).max(0)..=(px + r).min(w - 1) {
                let i = (y * w + x) as usize;
                self.dist[i] = i32::MAX;
                self.dist_swim[i] = i32::MAX;
            }
        }
        for swim in [false, true] {
            let map = &self.maps[self.cur.idx()];
            let dist = if swim {
                &mut self.dist_swim
            } else {
                &mut self.dist
            };
            let mut q = VecDeque::new();
            if map.inb(px, py) {
                dist[(py * w + px) as usize] = 0;
                q.push_back((px, py));
            }
            while let Some((x, y)) = q.pop_front() {
                let d = dist[(y * w + x) as usize];
                if d >= DIST_RANGE {
                    continue;
                }
                for (dx, dy) in DIRS4 {
                    let (nx, ny) = (x + dx, y + dy);
                    if !map.inb(nx, ny) {
                        continue;
                    }
                    let t = map.get(nx, ny);
                    let ok = t.walkable() || (swim && t.is_water() && t != Tile::Ocean);
                    if !ok {
                        continue;
                    }
                    let i = (ny * w + nx) as usize;
                    if dist[i] != i32::MAX {
                        continue;
                    }
                    dist[i] = d + 1;
                    q.push_back((nx, ny));
                }
            }
        }
        self.dist_dirty = false;
        self.dist_timer = 0.4;
    }

    pub fn dist_at(&self, x: i32, y: i32, swim: bool) -> i32 {
        let m = self.map();
        if !m.inb(x, y) {
            return i32::MAX;
        }
        let i = (y * m.w + x) as usize;
        let v = if swim { &self.dist_swim } else { &self.dist };
        v.get(i).copied().unwrap_or(i32::MAX)
    }

    /// Is a tile taken by the player, a person or a living creature?
    pub fn occupied(&self, x: i32, y: i32, except: Option<usize>) -> bool {
        if self.player.x == x && self.player.y == y {
            return true;
        }
        let cur = self.cur;
        if self
            .npcs
            .iter()
            .any(|n| n.map == cur && n.x == x && n.y == y)
        {
            return true;
        }
        self.creatures
            .iter()
            .enumerate()
            .any(|(j, c)| Some(j) != except && c.alive && c.map == cur && c.x == x && c.y == y)
    }

    fn item_at(&self, x: i32, y: i32) -> bool {
        self.items
            .iter()
            .any(|it| !it.taken && it.map == self.cur && it.x == x && it.y == y)
    }

    /// Can creature `i` stand on this tile?
    fn can_enter(&self, i: usize, x: i32, y: i32) -> bool {
        let k = self.creatures[i].kind;
        let t = self.map().get(x, y);
        let ground =
            t.walkable() && !matches!(t, Tile::StairsDown | Tile::StairsUp | Tile::SpireOpen);
        let ok = if k.flies() {
            t.opacity() < 0.5 || t.walkable() || t.is_water()
        } else if k.swims() {
            ground || (t.is_water() && t != Tile::Ocean)
        } else {
            ground
        };
        ok && !self.occupied(x, y, Some(i))
    }

    fn near_fire(&self, x: i32, y: i32, r: i32) -> bool {
        self.campfires
            .iter()
            .any(|c| c.map == self.cur && (c.x - x).abs() <= r && (c.y - y).abs() <= r)
    }

    /// The nearest fresh water within ten tiles, for thirsty animals.
    fn water_near(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let m = self.map();
        let mut best: Option<((i32, i32), i32)> = None;
        for dy in -10..=10 {
            for dx in -10..=10 {
                let t = m.get(x + dx, y + dy);
                if t.is_fresh() && !t.walkable() {
                    let d = dx.abs() + dy.abs();
                    if best.map(|b| d < b.1).unwrap_or(true) {
                        best = Some(((x + dx, y + dy), d));
                    }
                }
            }
        }
        best.map(|b| b.0)
    }

    // -----------------------------------------------------------------------
    // Creatures
    // -----------------------------------------------------------------------

    /// Is a fight on? Something that hunts you is within a few steps: then
    /// the music is the fight's, and stays so a few seconds after, so that a
    /// pause between two blows does not end it. A moth at the lantern is no
    /// fight, and the great ones have music of their own.
    pub fn update_fight(&mut self, dt: f32) {
        let (px, py) = (self.player.x, self.player.y);
        let cur = self.cur;
        let on = self.creatures.iter().any(|c| {
            c.alive
                && c.map == cur
                && !c.hidden
                && !c.kind.is_boss()
                && c.kind != Kind::Moth
                && c.alert
                && (c.kind.temper() == Temper::Hostile || c.angry)
                && (c.x - px).abs() + (c.y - py).abs() <= FIGHT_RANGE
        });
        if on {
            self.fight_t = FIGHT_LINGER;
        } else {
            self.fight_t = (self.fight_t - dt).max(0.0);
        }
    }

    pub fn update_creatures(&mut self, dt: f32) {
        let f = self.fuel_frac();
        let day = self.daylight();
        let out = self.player.fuel <= 0.0;
        let aggr = if day > 0.5 {
            0.0
        } else if out {
            1.0
        } else {
            (1.0 - f).clamp(0.0, 1.0).powf(1.2)
        };
        let (px, py) = (self.player.x, self.player.y);
        let light_tiles = self.lantern_radius() / 4.0;
        let cur = self.cur;
        let drought = if cur == MapId::Wild {
            self.drought
        } else {
            0.0
        };
        let speed = self.dp.speed;
        let n = self.creatures.len();
        for i in 0..n {
            {
                let c = &mut self.creatures[i];
                if c.map != cur {
                    continue;
                }
                if !c.alive {
                    c.dead_t += dt;
                    continue;
                }
                c.hurt = (c.hurt - dt).max(0.0);
                c.move_cd -= dt;
                c.atk_cd -= dt;
                c.lunge = (c.lunge - dt).max(0.0);
                c.scared = (c.scared - dt).max(0.0);
                let step = (c.kind.move_interval() * 0.9).min(0.18);
                if c.move_t < 1.0 {
                    c.move_t = (c.move_t + dt / step).min(1.0);
                }
                if c.stun > 0.0 {
                    // blinded or dazed: it can do nothing
                    c.stun -= dt;
                    c.winding = false;
                    continue;
                }
            }
            let (cx, cy, kind) = {
                let c = &self.creatures[i];
                (c.x, c.y, c.kind)
            };
            let md = (cx - px).abs() + (cy - py).abs();
            if md > ACTIVE_RANGE {
                continue;
            }
            if kind.is_boss() {
                self.guardian(i, dt, aggr);
                if !self.creatures[i].alive || self.creatures[i].hidden {
                    continue;
                }
            }
            // Moths come to the light (unless you wear their charm); the
            // shadows of Ysh drift straight at you through anything.
            if kind == Kind::Moth && self.inv.has(Item::MothCharm) {
                self.creatures[i].home = (px, py);
                self.creatures[i].alert = false;
                self.wander(i, 0.0);
                continue;
            }
            if kind.flies() && kind.temper() == Temper::Hostile {
                let reach = if kind == Kind::Moth {
                    (4.0 + 7.0 * f * (1.0 - day)) as i32
                } else {
                    kind.detect() + 4
                };
                if md > reach && !self.creatures[i].alert {
                    self.wander(i, 0.0);
                    continue;
                }
                if !self.creatures[i].alert {
                    self.creatures[i].alert = true;
                    self.cry(i, Sfx::Growl);
                }
                if md == 1 {
                    // falls through to the attack below
                } else {
                    if self.creatures[i].move_cd <= 0.0 {
                        self.creatures[i].move_cd =
                            kind.move_interval() * (0.85 + 0.3 * self.rng.f32()) * speed;
                        let mut best: Option<((i32, i32), i32)> = None;
                        for (dx, dy) in DIRS4 {
                            let (nx, ny) = (cx + dx, cy + dy);
                            if !self.can_enter(i, nx, ny) {
                                continue;
                            }
                            let nd = (nx - px).abs() + (ny - py).abs() + self.rng.range(0, 2);
                            if best.map(|b| nd < b.1).unwrap_or(true) {
                                best = Some(((nx, ny), nd));
                            }
                        }
                        if let Some(((nx, ny), _)) = best {
                            self.creatures[i].step_to(nx, ny);
                        }
                    }
                    continue;
                }
            }
            // What does it want?
            let night = day < 0.3;
            let hostile = match kind.temper() {
                Temper::Hostile => {
                    if kind == Kind::Wolf {
                        night || drought > 0.6 || self.creatures[i].angry
                    } else {
                        true
                    }
                }
                Temper::Neutral => self.creatures[i].angry || (kind == Kind::Bear && drought > 0.6),
                Temper::Skittish => false,
            };
            if kind.temper() == Temper::Skittish {
                self.animal_flee_or_wander(i, md, drought, speed);
                continue;
            }
            if !hostile {
                // calm beasts: provoked if you come too close
                let reach = if kind == Kind::Bear { 2 } else { 1 };
                if md <= reach && kind.temper() != Temper::Hostile {
                    self.creatures[i].angry = true;
                    let s = format!("The {} turns on you.", kind.name());
                    self.msg(s);
                } else {
                    self.creatures[i].winding = false;
                    self.wander(i, drought);
                    continue;
                }
            }
            let swim = kind.swims();
            let d = self.dist_at(cx, cy, swim);
            let detect =
                kind.detect() + self.dp.detect + (7.0 * aggr) as i32 + if out { 3 } else { 0 };
            let noticed = {
                let c = &mut self.creatures[i];
                let was = c.alert;
                if d <= detect || c.angry {
                    c.alert = true;
                } else if d == i32::MAX || d > detect * 2 + 6 {
                    c.alert = false;
                }
                if c.angry && md > 14 {
                    c.angry = false;
                    c.alert = false;
                }
                c.alert && !was
            };
            if noticed {
                // it has seen you, and says so
                self.cry(i, Sfx::Growl);
            }
            let alert = self.creatures[i].alert;
            // wolves keep away from fire
            let afraid_of_fire = kind == Kind::Wolf && self.near_fire(cx, cy, 2);
            if md == 1 && alert && !afraid_of_fire {
                let mut hit = false;
                {
                    let c = &mut self.creatures[i];
                    if c.winding {
                        c.windup -= dt;
                        if c.windup <= 0.0 {
                            c.winding = false;
                            c.atk_cd = kind.attack_interval() * (1.0 - 0.35 * aggr) * speed;
                            c.lunge = LUNGE_TIME;
                            c.lunge_dir = ((px - cx) as f32, (py - cy) as f32);
                            hit = true;
                        }
                    } else if c.atk_cd <= 0.0 && c.move_t >= 1.0 {
                        c.winding = true;
                        c.windup = kind.windup() * speed.max(0.8);
                        if kind.heavy() {
                            c.windup = c.windup.max(0.62 * speed.max(0.85));
                        }
                    }
                }
                let started = self.creatures[i].winding && self.creatures[i].windup > 0.0 && !hit;
                if started
                    && kind.heavy()
                    && !self.marks.iter().any(|m| m.owner == self.creatures[i].seed)
                {
                    self.heavy_blow(i, px - cx, py - cy);
                }
                if hit && !kind.heavy() {
                    self.cry(i, Sfx::Snap);
                    self.creature_hits(kind);
                }
                continue;
            }
            self.creatures[i].winding = false;
            if self.creatures[i].move_cd > 0.0 {
                continue;
            }
            let jitter = 0.85 + 0.3 * self.rng.f32();
            if alert {
                let haste = if drought > 0.6 && kind.is_animal() {
                    0.85
                } else {
                    1.0
                };
                // shades crawl in a bright light and race in the dark
                let dazzled = if kind.fears_light() {
                    1.0 + 0.9 * f * (1.0 - day)
                } else {
                    1.0
                };
                self.creatures[i].move_cd =
                    kind.move_interval() * (1.0 - 0.45 * aggr) * jitter * speed * haste * dazzled;
                let de = (((cx - px).pow(2) + (cy - py).pow(2)) as f32).sqrt();
                let fear = (kind.fears_light()
                    && !out
                    && day < 0.5
                    && f > 0.45
                    && de < light_tiles * 0.4
                    && self.rng.chance(0.55))
                    || afraid_of_fire;
                let mut best: Option<(i32, i32)> = None;
                let mut best_d = d;
                for (dx, dy) in DIRS4 {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if !self.can_enter(i, nx, ny) {
                        continue;
                    }
                    if kind == Kind::Wolf && !afraid_of_fire && self.near_fire(nx, ny, 2) {
                        continue;
                    }
                    let mut nd = self.dist_at(nx, ny, swim);
                    if kind == Kind::Wolf && nd != i32::MAX && nd > 0 {
                        // a pack spreads out and comes at you from the sides
                        let crowd = self
                            .creatures
                            .iter()
                            .enumerate()
                            .filter(|(j, o)| {
                                *j != i
                                    && o.alive
                                    && o.map == cur
                                    && o.kind == Kind::Wolf
                                    && (o.x - nx).abs() + (o.y - ny).abs() <= 1
                            })
                            .count() as i32;
                        nd += crowd;
                    }
                    if nd == i32::MAX && !fear {
                        continue;
                    }
                    if fear {
                        if nd > best_d || best_d == i32::MAX || nd == i32::MAX {
                            best_d = nd;
                            best = Some((nx, ny));
                        }
                    } else if nd < best_d {
                        best_d = nd;
                        best = Some((nx, ny));
                    }
                }
                if let Some((nx, ny)) = best {
                    self.creatures[i].step_to(nx, ny);
                }
            } else {
                self.wander(i, drought);
            }
        }
    }

    /// A creature gives voice, from where it stands: a growl, a yelp, a
    /// snap, in whatever throat it has.
    fn cry(&mut self, i: usize, what: fn(Beast) -> Sfx) {
        let c = &self.creatures[i];
        let (kind, x, y) = (c.kind, c.x, c.y);
        if let Some(b) = hear::beast(kind) {
            self.sound_at(what(b), x, y);
        }
    }

    fn wander(&mut self, i: usize, drought: f32) {
        if self.creatures[i].move_cd > 0.0 {
            return;
        }
        let animal = self.creatures[i].kind.is_animal();
        self.creatures[i].move_cd = if animal {
            0.8 + self.rng.f32() * 2.2
        } else {
            1.0 + self.rng.f32() * 1.6
        };
        if !self.rng.chance(0.55) {
            return;
        }
        let (cx, cy) = (self.creatures[i].x, self.creatures[i].y);
        let home = self.creatures[i].home;
        let radius = if animal { 9 } else { 5 };
        // thirsty animals look for water
        let mut dir = DIRS4[self.rng.range(0, 4) as usize];
        if animal && drought > 0.3 && self.rng.chance(0.5) {
            if let Some((wx, wy)) = self.water_near(cx, cy) {
                let (dx, dy) = ((wx - cx).signum(), (wy - cy).signum());
                dir = if dx != 0 && (dy == 0 || self.rng.chance(0.5)) {
                    (dx, 0)
                } else {
                    (0, dy)
                };
                self.creatures[i].home = (wx, wy);
            }
        }
        let (nx, ny) = (cx + dir.0, cy + dir.1);
        if (nx - home.0).abs() + (ny - home.1).abs() <= radius + 4 && self.can_enter(i, nx, ny) {
            self.creatures[i].step_to(nx, ny);
        }
    }

    fn animal_flee_or_wander(&mut self, i: usize, md: i32, drought: f32, speed: f32) {
        let kind = self.creatures[i].kind;
        // at the last green, late in the drought, nothing runs from you
        let (rx, ry) = self.refuge;
        let (cx0, cy0) = (self.creatures[i].x, self.creatures[i].y);
        if drought > 0.5
            && self.creatures[i].scared <= 0.0
            && (cx0 - rx).abs() + (cy0 - ry).abs() <= 9
        {
            // (strike one, and it remembers what you are)
            self.wander(i, drought);
            return;
        }
        let near = md <= kind.detect() || self.creatures[i].scared > 0.0;
        if !near {
            self.wander(i, drought);
            return;
        }
        if self.creatures[i].scared <= 0.0 {
            self.creatures[i].scared = 3.0 + self.rng.f32() * 2.0;
            // it bolts: wings, or a rustle in the undergrowth
            let (x, y) = (self.creatures[i].x, self.creatures[i].y);
            if kind == Kind::Bird {
                self.sound_at(Sfx::Flutter, x, y);
            } else {
                self.sound_at(Sfx::Bump(Matter::Leaves), x, y);
            }
        }
        if self.creatures[i].move_cd > 0.0 {
            return;
        }
        let weak = if drought > 0.5 { 1.25 } else { 1.0 };
        self.creatures[i].move_cd =
            kind.move_interval() * (0.9 + 0.3 * self.rng.f32()) * weak * speed.max(0.9);
        let (cx, cy) = (self.creatures[i].x, self.creatures[i].y);
        let (px, py) = (self.player.x, self.player.y);
        let mut best: Option<((i32, i32), i32)> = None;
        for (dx, dy) in DIRS4 {
            let (nx, ny) = (cx + dx, cy + dy);
            if !self.can_enter(i, nx, ny) {
                continue;
            }
            let d = (nx - px).abs() + (ny - py).abs();
            let d = d * 4 + self.rng.range(0, 3);
            if best.map(|b| d > b.1).unwrap_or(true) {
                best = Some(((nx, ny), d));
            }
        }
        if let Some(((nx, ny), _)) = best {
            self.creatures[i].step_to(nx, ny);
            self.creatures[i].home = (nx, ny);
        }
    }

    fn creature_hits(&mut self, kind: Kind) {
        let text = match kind {
            Kind::Shade => "A shade touches you. Cold seeps into the lantern.",
            Kind::Hollowed => "The hollowed one strikes you.",
            Kind::Spawn => "The spawn's teeth find you.",
            Kind::Wight => "A wight's cold hand closes on you.",
            Kind::Drowned => "The drowned one drags at you with wet fingers.",
            Kind::Crawler => "A crawler bites you.",
            Kind::Antlered => "The Antlered Man rakes you with its antlers.",
            Kind::Mimic => "The shrine mimic bites down.",
            Kind::BarrowKing => "The Barrow King's sword falls on you.",
            Kind::MereMother => "The Mother of the Mere crushes you in cold arms.",
            Kind::Burrower => "The Burrower's teeth grind into you.",
            Kind::Fox => "The fox bites you.",
            Kind::Boar => "The boar gores you.",
            Kind::Wolf => "A wolf's teeth find you.",
            Kind::Bear => "The bear mauls you.",
            Kind::Husk => "A thirsting husk claws at you with dry hands.",
            Kind::Leech => "A brine leech fastens on you. You feel thirstier.",
            Kind::Echo => "The shadow of Ysh passes through you. Your flame shrinks.",
            _ => "Something strikes you.",
        };
        if kind == Kind::Moth {
            // moths do not bite; they eat the light
            self.player.fuel = (self.player.fuel - 4.0).max(0.0);
            if self.bump_cd <= 0.0 {
                self.msg("An ash moth beats against your lantern glass. The flame shivers.");
                self.sound(Sfx::Moth);
                self.bump_cd = 1.0;
            }
            return;
        }
        let cause = match kind {
            Kind::Shade => "Torn apart by a shade.",
            Kind::Hollowed => "Struck down by a hollowed one.",
            Kind::Spawn => "Eaten by the spawn of Ysh.",
            Kind::Wight => "Taken by a barrow wight.",
            Kind::Drowned => "Dragged under by the drowned.",
            Kind::Crawler => "Bitten to death in the Starfall Mine.",
            Kind::Antlered => "Killed by the Antlered Man.",
            Kind::Mimic => "Eaten by a shrine that was not a shrine.",
            Kind::BarrowKing => "Slain by the Barrow King.",
            Kind::MereMother => "Drowned by the Mother of the Mere.",
            Kind::Burrower => "Devoured by the Burrower.",
            Kind::Fox => "Killed by a fox. Somehow.",
            Kind::Boar => "Gored by a boar.",
            Kind::Wolf => "Run down by wolves.",
            Kind::Bear => "Mauled by a bear.",
            Kind::Husk => "Dried out by a thirsting husk.",
            Kind::Leech => "Drained by brine leeches.",
            Kind::Echo => "Unmade by the shadow of Ysh.",
            _ => "Struck down.",
        };
        let dmg = self.enemy_dmg(kind.damage());
        if self.damage_player(dmg, text, cause) {
            if kind == Kind::Shade {
                self.player.fuel = (self.player.fuel - 3.0).max(0.0);
            }
            if kind == Kind::Leech {
                self.player.water = (self.player.water - 12.0).max(0.0);
            }
            if kind == Kind::Echo {
                self.player.fuel = (self.player.fuel - 4.0).max(0.0);
            }
        }
    }

    // -----------------------------------------------------------------------
    // The three guardians
    // -----------------------------------------------------------------------

    fn guardian(&mut self, i: usize, dt: f32, aggr: f32) {
        let kind = self.creatures[i].kind;
        let (px, py) = (self.player.x, self.player.y);
        let (cx, cy) = (self.creatures[i].x, self.creatures[i].y);
        let md = (cx - px).abs() + (cy - py).abs();
        if md > 14 && !self.creatures[i].alert {
            return;
        }
        if !self.creatures[i].alert {
            self.creatures[i].alert = true;
            self.cry(i, Sfx::Growl);
        }
        self.creatures[i].ability_t -= dt * (1.0 + 0.3 * aggr);
        let cur = self.cur;
        match kind {
            Kind::BarrowKing => {
                if self.creatures[i].ability_t > 0.0 {
                    return;
                }
                self.creatures[i].ability_t = 5.5 * self.dp.speed;
                let wights = self
                    .creatures
                    .iter()
                    .filter(|c| {
                        c.alive
                            && c.map == cur
                            && c.kind == Kind::Wight
                            && (c.x - cx).abs() + (c.y - cy).abs() < 10
                    })
                    .count();
                if wights < 3 && self.rng.chance(0.5) {
                    let mut made = 0;
                    for _ in 0..30 {
                        if made >= 2 {
                            break;
                        }
                        let x = cx + self.rng.range(-3, 4);
                        let y = cy + self.rng.range(-3, 4);
                        if !self.map().get(x, y).walkable()
                            || self.occupied(x, y, None)
                            || (x - px).abs() + (y - py).abs() < 2
                        {
                            continue;
                        }
                        let seed = self.rng.next_u64() as u32;
                        let mut c = Creature::new(Kind::Wight, cur, x, y, seed, self.dp.enemy_hp);
                        c.alert = true;
                        self.creatures.push(c);
                        self.burst(
                            (x * 4 + 2) as f32,
                            (y * 4 + 2) as f32,
                            10,
                            rgb(0.55, 0.55, 0.50),
                            false,
                            14.0,
                            0.6,
                        );
                        made += 1;
                    }
                    if made > 0 {
                        self.msg("The Barrow King raises his hand. The dead answer.");
                        self.sound_at(Sfx::Groan, cx, cy);
                    }
                } else {
                    // grave-cold hands from the floor, in a cross around you
                    for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let (x, y) = (px + dx, py + dy);
                        if self.map().get(x, y).walkable() {
                            self.marks.push(Mark {
                                map: cur,
                                x,
                                y,
                                t: 1.15,
                                total: 1.15,
                                dmg: 2,
                                cause: "Pulled into the earth by the Barrow King's dead.",
                                owner: 0,
                            });
                        }
                    }
                    self.msg("The floor of the Barrow grows cold under your feet.");
                    self.sound(Sfx::Telegraph);
                }
            }
            Kind::MereMother => {
                let on_water = self.map().get(cx, cy).is_water();
                let (hidden, move_cd, ability_t) = {
                    let c = &self.creatures[i];
                    (c.hidden, c.move_cd, c.ability_t)
                };
                if md <= 1 {
                    let c = &mut self.creatures[i];
                    c.ability_t = c.ability_t.max(2.5);
                    if hidden {
                        c.hidden = false;
                        c.atk_cd = c.atk_cd.max(0.5);
                        self.msg("The Mother of the Mere rises out of the black water.");
                        self.sound_at(Sfx::Splash, cx, cy);
                        self.sound_at(Sfx::Growl(Beast::Giant), cx, cy);
                    }
                } else if !hidden && on_water && ability_t <= 0.0 {
                    let c = &mut self.creatures[i];
                    c.hidden = true;
                    c.winding = false;
                } else if hidden {
                    // drift through the water toward you
                    if move_cd <= 0.0 {
                        self.creatures[i].move_cd = 0.45 * self.dp.speed;
                        let mut best: Option<((i32, i32), i32)> = None;
                        for (dx, dy) in DIRS4 {
                            let (nx, ny) = (cx + dx, cy + dy);
                            if !self.map().get(nx, ny).is_water() {
                                continue;
                            }
                            let nd = self.dist_at(nx, ny, true);
                            if best.map(|b| nd < b.1).unwrap_or(true) {
                                best = Some(((nx, ny), nd));
                            }
                        }
                        if let Some(((nx, ny), nd)) = best {
                            if nd < self.dist_at(cx, cy, true) && !self.occupied(nx, ny, Some(i)) {
                                self.creatures[i].step_to(nx, ny);
                            }
                        }
                    }
                    // and spit the mere at you from below
                    if self.creatures[i].ability_t <= 0.0 {
                        self.creatures[i].ability_t = 4.0 * self.dp.speed;
                        self.marks.push(Mark {
                            map: cur,
                            x: px,
                            y: py,
                            t: 1.0,
                            total: 1.0,
                            dmg: 2,
                            cause: "Drowned by the Mother of the Mere.",
                            owner: 0,
                        });
                        self.sound(Sfx::Telegraph);
                    }
                }
            }
            Kind::Burrower => {
                let c = &mut self.creatures[i];
                if c.hidden {
                    if c.winding {
                        c.windup -= dt;
                        if c.windup <= 0.0 {
                            c.winding = false;
                            let (tx, ty) = c.home;
                            let mut spot = None;
                            for (dx, dy) in [
                                (0, 0),
                                (1, 0),
                                (-1, 0),
                                (0, 1),
                                (0, -1),
                                (1, 1),
                                (-1, -1),
                                (1, -1),
                                (-1, 1),
                            ] {
                                let (x, y) = (tx + dx, ty + dy);
                                if self.maps[cur.idx()].get(x, y).walkable()
                                    && !self.occupied(x, y, Some(i))
                                {
                                    spot = Some((x, y));
                                    break;
                                }
                            }
                            if let Some((x, y)) = spot {
                                self.creatures[i].teleport(x, y);
                            }
                            let c = &mut self.creatures[i];
                            c.hidden = false;
                            c.ability_t = 4.0 / self.dp.speed;
                            c.atk_cd = 0.6;
                            let (wx, wy) = (c.x * 4 + 2, c.y * 4 + 2);
                            self.shake = self.shake.max(0.4);
                            self.burst(
                                wx as f32,
                                wy as f32,
                                18,
                                rgb(0.35, 0.30, 0.26),
                                false,
                                20.0,
                                0.8,
                            );
                        }
                    } else if c.ability_t <= 0.0 {
                        c.winding = true;
                        c.windup = 1.0;
                        c.home = (px, py);
                        self.marks.push(Mark {
                            map: cur,
                            x: px,
                            y: py,
                            t: 1.0,
                            total: 1.0,
                            dmg: 2,
                            cause: "Devoured by the Burrower.",
                            owner: 0,
                        });
                        self.msg("The ground bulges under your feet.");
                        self.sound(Sfx::Telegraph);
                    }
                } else if c.ability_t <= 0.0 {
                    c.hidden = true;
                    c.winding = false;
                    c.ability_t = 2.2 * self.dp.speed;
                    let (wx, wy) = (c.x * 4 + 2, c.y * 4 + 2);
                    self.burst(
                        wx as f32,
                        wy as f32,
                        14,
                        rgb(0.30, 0.26, 0.22),
                        false,
                        14.0,
                        0.7,
                    );
                    self.msg("The Burrower dives into the rock.");
                    self.sound_at(Sfx::Dig, cx, cy);
                }
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Telegraphed floor attacks and arrows
    // -----------------------------------------------------------------------

    pub fn update_marks(&mut self, dt: f32) {
        let cur = self.cur;
        let mut impacts = Vec::new();
        for m in self.marks.iter_mut() {
            if m.map != cur {
                continue;
            }
            m.t -= dt;
            if m.t <= 0.0 {
                impacts.push((m.x, m.y, m.dmg, m.cause, m.owner));
            }
        }
        self.marks.retain(|m| m.map == cur && m.t > 0.0);
        for s in self.strikes.iter_mut() {
            s.t -= dt;
        }
        self.strikes.retain(|s| s.t > 0.0);
        let mut hit_done = false;
        for (x, y, dmg, cause, owner) in impacts {
            let wx = (x * 4 + 2) as f32;
            let wy = (y * 4 + 2) as f32;
            // the heavy blow of a creature, not the floor itself
            let blow = if owner != 0 {
                self.creatures
                    .iter()
                    .find(|c| c.seed == owner && c.alive)
                    .map(|c| c.kind)
            } else {
                None
            };
            if owner != 0 && blow.is_none() {
                continue; // it died before the blow fell
            }
            let (col, text) = if let Some(k) = blow {
                let text = match k {
                    Kind::Antlered => "The Antlered Man's antlers run you through.",
                    Kind::Boar => "The boar's tusks rip into you.",
                    Kind::Bear => "The bear's paw knocks you flat.",
                    Kind::BarrowKing => "The Barrow King's sword bites deep.",
                    Kind::Husk => "The husk's dry hands close on you.",
                    _ => "The hollowed one's fists come down on you.",
                };
                (rgb(0.40, 0.36, 0.30), text)
            } else {
                match cur {
                    MapId::Spire => {
                        self.strikes.push(Strike { x, y, t: 0.3 });
                        (
                            rgb(0.20, 0.14, 0.26),
                            "A tentacle comes down on you like a falling tree.",
                        )
                    }
                    MapId::Deep => (rgb(0.45, 0.60, 0.70), "A wall of water slams into you."),
                    MapId::Barrow => (
                        rgb(0.45, 0.45, 0.42),
                        "Grave-cold hands burst out of the floor.",
                    ),
                    MapId::Nave => (
                        rgb(0.25, 0.40, 0.38),
                        "The black water bursts up under you.",
                    ),
                    MapId::Mine => (rgb(0.35, 0.30, 0.26), "The Burrower erupts beneath you."),
                    _ => (rgb(0.4, 0.4, 0.4), "Something strikes you from below."),
                }
            };
            self.burst(wx, wy, 8, col, false, 18.0, 0.5);
            self.shake = self.shake.max(0.15);
            let thump = match blow.and_then(hear::beast) {
                Some(b) => Sfx::Snap(b),
                None if matches!(cur, MapId::Deep | MapId::Nave) => Sfx::Splash,
                None => Sfx::Crumble,
            };
            self.sound_at(thump, x, y);
            if !hit_done && self.player.x == x && self.player.y == y {
                let n = self.enemy_dmg(dmg);
                if self.damage_player(n, text, cause) {
                    hit_done = true;
                }
            }
        }
    }

    pub fn update_arrows(&mut self, dt: f32) {
        let cur = self.cur;
        let n = self.arrows.len();
        for k in 0..n {
            if !self.arrows[k].alive || self.arrows[k].map != cur {
                continue;
            }
            let step = 70.0 * dt;
            let (dx, dy) = (self.arrows[k].dx, self.arrows[k].dy);
            self.arrows[k].x += dx as f32 * step;
            self.arrows[k].y += dy as f32 * step;
            self.arrows[k].dist += step;
            let tx = floor_i32(self.arrows[k].x / 4.0);
            let ty = floor_i32((self.arrows[k].y + 2.0) / 4.0);
            if (tx, ty) == self.arrows[k].tile {
                continue;
            }
            let prev = self.arrows[k].tile;
            self.arrows[k].tile = (tx, ty);
            // a creature?
            if let Some(i) = self
                .creatures
                .iter()
                .position(|c| c.alive && !c.hidden && c.map == cur && c.x == tx && c.y == ty)
            {
                self.arrows[k].alive = false;
                self.attack_creature(i, dx, dy, true);
                continue;
            }
            let t = self.map().get(tx, ty);
            // the gods
            if cur == MapId::Spire && t == Tile::Pit {
                self.arrows[k].alive = false;
                if self.boss.eye > 0.8 {
                    self.hurt_boss(1);
                } else {
                    self.msg("The arrow vanishes into the dark of the pit.");
                }
                continue;
            }
            if cur == MapId::Deep && t == Tile::Pool && self.nhal.awake && !self.nhal.dead {
                self.arrows[k].alive = false;
                if self.nhal.rise > 0.8 {
                    self.hurt_nhal(1);
                } else {
                    self.msg("The arrow slaps into the pool and sinks.");
                    self.sound_at(Sfx::Splash, tx, ty);
                }
                continue;
            }
            let blocked = t.opacity() >= 0.5
                || matches!(t, Tile::Void | Tile::Chasm | Tile::Cliff)
                || (t.has_object() && !matches!(t, Tile::Reeds | Tile::Bones | Tile::Mushroom));
            if blocked || self.arrows[k].dist > 44.0 {
                self.arrows[k].alive = false;
                let (lx, ly) = if blocked { prev } else { (tx, ty) };
                if self.map().get(lx, ly).walkable()
                    && !self.item_at(lx, ly)
                    && self.rng.chance(0.7)
                {
                    self.items.push(GroundItem {
                        item: Item::Arrow,
                        n: 1,
                        map: cur,
                        x: lx,
                        y: ly,
                        taken: false,
                    });
                }
            }
        }
        self.arrows.retain(|a| a.alive);
    }

    // -----------------------------------------------------------------------
    // Blows
    // -----------------------------------------------------------------------

    /// What a weapon does to a kind of foe.
    pub fn weapon_vs(w: Weapon, k: Kind) -> i32 {
        if k == Kind::Echo {
            return 0; // only light unmakes it
        }
        let base = w.damage();
        match w {
            Weapon::Hands => 1,
            Weapon::GraveIron => base,
            Weapon::Starforged => {
                if k.shadow() {
                    base + 1
                } else {
                    base
                }
            }
            Weapon::SilverKnife => {
                if k.undead() {
                    base + 2
                } else if k.shadow() {
                    1
                } else {
                    base
                }
            }
            Weapon::Oar => {
                if k.shadow() {
                    1
                } else {
                    base
                }
            }
        }
    }

    /// Damage of your weapon against the gods.
    pub fn god_damage(&self) -> i32 {
        let w = self.weapon();
        w.damage() + if w == Weapon::Starforged { 1 } else { 0 }
    }

    /// Walk into a creature: strike it (or shoot it, for arrows). The oar
    /// sweeps the two tiles beside the target too.
    pub fn attack_creature(&mut self, i: usize, dx: i32, dy: i32, ranged: bool) {
        let w = self.weapon();
        if !ranged {
            if self.player.atk_cd > 0.0 {
                return;
            }
            self.player.atk_cd = w.cooldown();
            self.lunge(dx, dy);
            self.swing = 0.16;
            self.sound(Sfx::Swing(hear::blade(w)));
        }
        let (tx, ty) = (self.creatures[i].x, self.creatures[i].y);
        self.hit_creature(i, dx, dy, w, ranged);
        if !ranged && w == Weapon::Oar {
            let cur = self.cur;
            for (sx, sy) in [(dy, dx), (-dy, -dx)] {
                let (x, y) = (tx + sx, ty + sy);
                if let Some(j) = self
                    .creatures
                    .iter()
                    .position(|c| c.alive && !c.hidden && c.map == cur && c.x == x && c.y == y)
                {
                    self.hit_creature(j, dx, dy, w, false);
                }
            }
        }
        if !ranged && w == Weapon::Starforged && self.player.fuel > 0.5 {
            self.player.fuel -= 0.5;
        }
    }

    fn hit_creature(&mut self, i: usize, dx: i32, dy: i32, w: Weapon, ranged: bool) {
        let kind = self.creatures[i].kind;
        let (cx, cy) = (self.creatures[i].x, self.creatures[i].y);
        let wx = (cx * 4 + 2) as f32;
        let wy = (cy * 4 + 1) as f32;
        if kind == Kind::Echo {
            let s = if ranged {
                "Your arrow passes through the shadow. Only light can unmake it. (L)"
            } else {
                "Your blow passes through the shadow. Only light can unmake it. (L)"
            };
            self.msg(s);
            self.sound_at(Sfx::HitShadow, cx, cy);
            self.burst(wx, wy, 5, rgb(0.2, 0.25, 0.3), false, 10.0, 0.3);
            return;
        }
        let dmg = if ranged {
            if kind.shadow() {
                1
            } else {
                2
            }
        } else {
            Game::weapon_vs(w, kind)
        };
        let seed = self.creatures[i].seed;
        // star iron stuns; ordinary blows do not stop a heavy blow
        let stuns = w == Weapon::Starforged && !ranged;
        let staggers = !kind.heavy() || stuns;
        {
            let c = &mut self.creatures[i];
            c.hp -= dmg;
            c.hurt = 0.18;
            if staggers {
                c.winding = false;
            }
            c.alert = true;
            if kind.temper() == Temper::Neutral || kind == Kind::Wolf {
                c.angry = true;
            }
            if kind.temper() == Temper::Skittish {
                c.scared = 5.0;
            }
            if stuns {
                c.stun = c.stun.max(if kind.is_boss() { 0.25 } else { 0.6 });
            }
        }
        if stuns || self.creatures[i].hp <= 0 {
            self.marks.retain(|m| m.owner != seed);
        }
        let spark = match w {
            Weapon::Starforged if !ranged => rgb(0.55, 0.75, 1.0),
            Weapon::SilverKnife if !ranged => rgb(0.90, 0.92, 0.95),
            _ => rgb(0.75, 0.8, 0.85),
        };
        self.burst(
            wx,
            wy,
            if w == Weapon::Starforged { 12 } else { 6 },
            spark,
            true,
            16.0,
            0.35,
        );
        let blow = if ranged {
            Sfx::ArrowHit
        } else if dmg == 1 && kind.shadow() && w != Weapon::Hands {
            Sfx::HitShadow
        } else {
            Sfx::Hit(hear::blade(w))
        };
        self.sound_at(blow, cx, cy);
        if self.creatures[i].hp > 0 {
            // it is hurt, and says so
            self.cry(i, Sfx::Yelp);
        }
        if self.creatures[i].hp <= 0 {
            self.hitstop = self.hitstop.max(0.08);
            self.kill_creature(i);
            return;
        }
        // the world holds its breath a moment; less for a quick knife
        let hold = match w {
            Weapon::SilverKnife => 0.025,
            Weapon::Oar | Weapon::Starforged => 0.06,
            _ => 0.04,
        };
        self.hitstop = self.hitstop.max(if ranged { 0.02 } else { hold });
        let s = if ranged {
            format!("Your arrow strikes the {}.", kind.name())
        } else if dmg == 1 && kind.shadow() && w != Weapon::Hands {
            format!(
                "Your {} barely touches the {}. Shadows need grave iron or starlight.",
                w.name(),
                kind.name()
            )
        } else {
            format!("You strike the {}.", kind.name())
        };
        self.msg(s);
        // knock it back if there is room; the oar throws even big things
        let heavy = kind.is_boss() || kind.heavy() || kind == Kind::Mimic;
        let push = if ranged {
            0
        } else if heavy {
            if w == Weapon::Oar && !kind.is_boss() {
                1
            } else {
                0
            }
        } else {
            w.knockback()
        };
        for _ in 0..push {
            let (x, y) = (self.creatures[i].x, self.creatures[i].y);
            let (kx, ky) = (x + dx, y + dy);
            if self.can_enter(i, kx, ky) {
                self.creatures[i].step_to(kx, ky);
                self.creatures[i].move_cd = 0.5;
            } else {
                break;
            }
        }
    }

    /// The telegraph of a heavy blow: the floor shows where it will land.
    fn heavy_blow(&mut self, i: usize, ddx: i32, ddy: i32) {
        let (kind, seed, windup) = {
            let c = &self.creatures[i];
            (c.kind, c.seed, c.windup)
        };
        let (px, py) = (self.player.x, self.player.y);
        let tiles: Vec<(i32, i32)> = match kind {
            // a charge: step aside
            Kind::Antlered => vec![(px, py), (px + ddx, py + ddy)],
            Kind::Boar => vec![(px, py), (px + ddx, py + ddy), (px + 2 * ddx, py + 2 * ddy)],
            // a wide sweep: step back
            Kind::Bear | Kind::BarrowKing => {
                vec![(px, py), (px + ddy, py + ddx), (px - ddy, py - ddx)]
            }
            _ => vec![(px, py)],
        };
        let cause = match kind {
            Kind::Antlered => "Run through by the Antlered Man.",
            Kind::Boar => "Gored by a charging boar.",
            Kind::Bear => "Mauled by a bear.",
            Kind::BarrowKing => "Cut down by the Barrow King.",
            Kind::Husk => "Dried out by a thirsting husk.",
            _ => "Struck down by a hollowed one.",
        };
        let dmg = kind.damage().max(1);
        let cur = self.cur;
        // it gathers itself, and you hear it
        self.cry(i, Sfx::Growl);
        for (x, y) in tiles {
            if self.map().get(x, y).walkable() {
                self.marks.push(Mark {
                    map: cur,
                    x,
                    y,
                    t: windup,
                    total: windup,
                    dmg,
                    cause,
                    owner: seed,
                });
            }
        }
        let line = match kind {
            Kind::Antlered => Some("The Antlered Man lowers its antlers. Step aside!"),
            Kind::Boar => Some("The boar paws the ground. Step aside!"),
            Kind::Bear => Some("The bear rears up. Step back!"),
            Kind::BarrowKing => Some("The Barrow King raises his sword. Step back!"),
            _ => None,
        };
        if let Some(l) = line {
            let said = crate::lang::tr(self.lang, l);
            if self
                .latest_message()
                .map(|m| m.text != said || m.age > 3.0)
                .unwrap_or(true)
            {
                self.msg_raw(said);
            }
        }
    }

    /// L: open the lantern. Light floods out: shades recoil and burn, moths
    /// burn, the shadows of Ysh are unmade, everything close is blinded.
    pub fn flare(&mut self) {
        if self.flare_cd > 0.0 {
            return;
        }
        const COST: f32 = 8.0;
        let (px0, py0) = (self.player.x, self.player.y);
        // beside a burning brazier the pale fire lends you its light
        let borrowed = self.cur == MapId::Spire
            && self
                .braziers
                .iter()
                .any(|b| b.lit && (b.x - px0).abs() <= 1 && (b.y - py0).abs() <= 1);
        if !borrowed && self.player.fuel < COST + 0.5 {
            if self.cur == MapId::Spire && self.boss.awake {
                self.msg("The flame is too weak to open the lantern. Stand by a burning brazier: its pale fire will lend you light.");
            } else {
                self.msg("The flame is too weak to open the lantern.");
            }
            self.sound(Sfx::Fizzle);
            return;
        }
        if !borrowed {
            self.player.fuel -= COST;
        }
        self.flare_cd = 4.0;
        self.flare_t = 0.4;
        self.sound(Sfx::Flare);
        self.shake = self.shake.max(0.2);
        let (px, py) = (self.player.x, self.player.y);
        let cur = self.cur;
        let charm = self.inv.has(Item::MothCharm);
        let mut unmade = 0;
        let mut recoiled = 0;
        let n = self.creatures.len();
        for i in 0..n {
            let (alive, map, kind, x, y, hidden) = {
                let c = &self.creatures[i];
                (c.alive, c.map, c.kind, c.x, c.y, c.hidden)
            };
            if !alive || map != cur || hidden {
                continue;
            }
            let d2 = ((x - px).pow(2) + (y - py).pow(2)) as f32;
            if kind == Kind::Echo && d2 <= 5.5 * 5.5 {
                self.creatures[i].hp = 0;
                self.kill_creature(i);
                unmade += 1;
            } else if kind == Kind::Moth && d2 <= 4.5 * 4.5 && !charm {
                self.creatures[i].hp = 0;
                self.kill_creature(i);
            } else if kind.shadow() && d2 <= 4.5 * 4.5 {
                recoiled += 1;
                let seed = self.creatures[i].seed;
                self.marks.retain(|m| m.owner != seed);
                self.creatures[i].hp -= 1;
                if self.creatures[i].hp <= 0 {
                    self.kill_creature(i);
                    continue;
                }
                self.creatures[i].stun = 1.6;
                self.creatures[i].hurt = 0.2;
                let (sx, sy) = if (x - px).abs() >= (y - py).abs() {
                    ((x - px).signum(), 0)
                } else {
                    (0, (y - py).signum())
                };
                for _ in 0..2 {
                    let (cx, cy) = (self.creatures[i].x, self.creatures[i].y);
                    if (sx, sy) != (0, 0) && self.can_enter(i, cx + sx, cy + sy) {
                        self.creatures[i].step_to(cx + sx, cy + sy);
                    }
                }
            } else if d2 <= 2.5 * 2.5 {
                // blinded for a moment
                let seed = self.creatures[i].seed;
                self.marks.retain(|m| m.owner != seed);
                let c = &mut self.creatures[i];
                c.winding = false;
                c.stun = c.stun.max(if kind.is_boss() { 0.4 } else { 0.9 });
            }
        }
        // a ring of light
        let (lx, ly) = self.player_px();
        let col = if self.moon_lantern {
            rgb(0.65, 0.75, 1.0)
        } else {
            rgb(1.0, 0.75, 0.40)
        };
        for k in 0..40 {
            let a = k as f32 / 40.0 * std::f32::consts::TAU;
            let p = Particle {
                map: cur,
                x: lx,
                y: ly - 3.0,
                vx: a.cos() * 42.0,
                vy: a.sin() * 30.0,
                life: 0.45,
                max_life: 0.45,
                color: col,
                emissive: true,
                gravity: 0.0,
                drag: 2.5,
            };
            self.push_particle(p);
        }
        if unmade > 0 {
            self.msg(if borrowed {
                "The pale fire pours through your lantern and unmakes the shadow of Ysh."
            } else {
                "The light unmakes the shadow of Ysh."
            });
        } else if borrowed {
            self.msg("The pale fire pours through your open lantern.");
        } else if recoiled > 0 {
            self.msg("You open the lantern. Light floods out, and the shades recoil.");
        } else {
            self.msg("You open the lantern. Light floods out.");
        }
    }

    fn drop_at(&mut self, x: i32, y: i32, item: Item, n: u32) {
        let cur = self.cur;
        let (mut dx, mut dy) = (x, y);
        if !self.map().get(x, y).walkable() || self.item_at(x, y) {
            let m = self.map();
            let mut found = world::near_walkable(m, x, y).unwrap_or((x, y));
            'f: for r in 1..5 {
                for oy in -r..=r {
                    for ox in -r..=r {
                        let (qx, qy) = (x + ox, y + oy);
                        if m.get(qx, qy).walkable() && !self.item_at(qx, qy) {
                            found = (qx, qy);
                            break 'f;
                        }
                    }
                }
            }
            dx = found.0;
            dy = found.1;
        }
        self.items.push(GroundItem {
            item,
            n,
            map: cur,
            x: dx,
            y: dy,
            taken: false,
        });
    }

    fn kill_creature(&mut self, i: usize) {
        let kind = self.creatures[i].kind;
        let (cx, cy) = (self.creatures[i].x, self.creatures[i].y);
        self.creatures[i].alive = false;
        self.creatures[i].dead_t = 0.0;
        self.creatures[i].hidden = false;
        let wx = (cx * 4 + 2) as f32;
        let wy = (cy * 4 + 1) as f32;
        let col = match kind {
            Kind::Shade => rgb(0.10, 0.08, 0.14),
            Kind::Spawn => rgb(0.12, 0.22, 0.20),
            Kind::Wight | Kind::BarrowKing => rgb(0.55, 0.53, 0.48),
            Kind::Drowned | Kind::MereMother | Kind::Leech => rgb(0.20, 0.30, 0.30),
            Kind::Husk => rgb(0.50, 0.45, 0.36),
            Kind::Moth => rgb(0.55, 0.52, 0.46),
            Kind::Echo => rgb(0.40, 0.80, 0.70),
            k if k.is_animal() => rgb(0.45, 0.20, 0.18),
            _ => rgb(0.30, 0.33, 0.29),
        };
        self.burst(wx, wy, 16, col, false, 14.0, 1.0);
        let end = if kind.is_boss() || kind == Kind::Antlered {
            Sfx::BossDeath
        } else {
            Sfx::Kill(hear::body(kind))
        };
        self.sound_at(end, cx, cy);
        if kind.is_animal() {
            self.stats.hunted += 1;
        } else {
            self.stats.kills += 1;
        }
        let thin = self.cur == MapId::Wild && self.drought > 0.5;
        let text: String = match kind {
            Kind::Shade => "The shade comes apart like smoke in rain.".into(),
            Kind::Hollowed => "The hollowed one sighs, and is still.".into(),
            Kind::Spawn => "The spawn bursts and is gone.".into(),
            Kind::Wight => "The wight rattles into a heap of bones.".into(),
            Kind::Drowned => "The drowned one sinks into the floor like water.".into(),
            Kind::Crawler => "The crawler curls up and stops.".into(),
            Kind::Husk => "The husk crumbles into salt and dust.".into(),
            Kind::Leech => "The leech bursts into brine.".into(),
            Kind::Moth => "The ash moth flares up and drifts down as dust.".into(),
            Kind::Echo => "The shadow of Ysh comes apart in the light like ink in water.".into(),
            Kind::Mimic => "The mimic shudders and dies. It leaves a tooth.".into(),
            Kind::Antlered => "The Antlered Man falls without a sound. Bram's axe clatters out of its grip.".into(),
            Kind::BarrowKing => "The Barrow King falls to dust, crown and all. Something cold and bright remains.".into(),
            Kind::MereMother => "The Mother of the Mere sinks, whispering a name you do not know: Nhal. Something black and wet slips from her hand and the water carries it away. Something cold and bright remains.".into(),
            Kind::Burrower => "The Burrower thrashes once and lies still. In its belly something burns cold.".into(),
            k => {
                if thin {
                    format!("The {} falls. It was thin, all ribs and thirst.", k.name())
                } else {
                    format!("The {} falls.", k.name())
                }
            }
        };
        self.msg(text);
        let r = self.rng.f32();
        match kind {
            Kind::BarrowKing => {
                self.quest.set(Flag::KingDead);
                self.drop_at(cx, cy, Item::FlameShard, 1);
                self.shake = 0.6;
            }
            Kind::MereMother => {
                self.quest.set(Flag::MotherDead);
                self.drop_at(cx, cy, Item::FlameShard, 1);
                // her pearl washes up on the Isle of Whispers
                let (x, y) = PEARL_ISLE;
                self.items.push(GroundItem {
                    item: Item::MerePearl,
                    n: 1,
                    map: MapId::Over,
                    x,
                    y,
                    taken: false,
                });
                self.shake = 0.6;
            }
            Kind::Burrower => {
                self.quest.set(Flag::BurrowerDead);
                self.drop_at(cx, cy, Item::FlameShard, 1);
                self.shake = 0.6;
            }
            Kind::Antlered => self.drop_at(cx, cy, Item::BramsAxe, 1),
            Kind::Mimic => self.drop_at(cx, cy, Item::ShrineTooth, 1),
            Kind::Hollowed if r < 0.5 => self.drop_at(cx, cy, Item::Bitterroot, 1),
            Kind::Wight if r < 0.25 => self.drop_at(cx, cy, Item::GraveCoin, 1),
            Kind::Husk if r < 0.3 => self.drop_at(cx, cy, Item::Bitterroot, 1),
            Kind::Deer => {
                self.drop_at(cx, cy, Item::RawMeat, if thin { 1 } else { 2 });
                if r < 0.5 && !thin {
                    self.drop_at(cx, cy, Item::AnimalFat, 1);
                }
            }
            Kind::Rabbit | Kind::Fox => self.drop_at(cx, cy, Item::RawMeat, 1),
            Kind::Boar => {
                self.drop_at(cx, cy, Item::RawMeat, if thin { 2 } else { 3 });
                self.drop_at(cx, cy, Item::AnimalFat, 1);
            }
            Kind::Wolf => {
                self.drop_at(cx, cy, Item::RawMeat, 1);
                if r < 0.5 {
                    self.drop_at(cx, cy, Item::WolfFang, 1);
                }
            }
            Kind::Bear => {
                self.drop_at(cx, cy, Item::RawMeat, if thin { 2 } else { 4 });
                self.drop_at(cx, cy, Item::AnimalFat, 2);
            }
            Kind::Bird => {
                self.drop_at(cx, cy, Item::Feather, 2);
                if r < 0.3 {
                    self.drop_at(cx, cy, Item::RawMeat, 1);
                }
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Ysh
    // -----------------------------------------------------------------------

    pub fn attack_boss(&mut self, dx: i32, dy: i32) {
        if !self.boss.awake || self.boss.dead || self.player.atk_cd > 0.0 {
            return;
        }
        self.player.atk_cd = self.weapon().cooldown().max(0.25);
        self.swing = 0.16;
        self.lunge(dx, dy);
        self.sound(Sfx::Swing(hear::blade(self.weapon())));
        if self.boss.eye > 0.8 {
            let d = self.god_damage();
            self.hitstop = self.hitstop.max(0.06);
            self.hurt_boss(d);
        } else {
            let (cx, cy) = self.boss.center;
            let s = if self.echoes_alive() > 0 {
                "Your blade slides off its dreaming hide. Its shadows keep the eye shut. Unmake them with light! (L)"
            } else {
                "Your blade slides off its dreaming hide. The eye is shut."
            };
            self.msg(s);
            self.sound(Sfx::HitShadow);
            self.burst(
                (cx * 4 + 2) as f32,
                (cy * 4 + 6) as f32,
                4,
                rgb(0.4, 0.4, 0.45),
                false,
                10.0,
                0.3,
            );
        }
    }

    fn hurt_boss(&mut self, d: i32) {
        let (cx, cy) = self.boss.center;
        let wx = (cx * 4 + 2) as f32;
        let wy = (cy * 4) as f32;
        self.boss.hp -= d;
        self.boss.hurt = 0.25;
        self.shake = self.shake.max(0.3);
        self.sound(Sfx::Hit(hear::blade(self.weapon())));
        self.sound(Sfx::Roar);
        self.burst(wx, wy, 14, rgb(0.35, 0.75, 0.65), true, 22.0, 0.6);
        if self.boss.hp <= 0 {
            self.begin_ending();
        } else if !self.boss.phase2 && self.boss.hp * 2 <= self.boss.max_hp {
            self.boss.phase2 = true;
            self.boss.eye = 0.5;
            self.spawn_echoes(3);
            self.shake = 0.7;
            self.msg("Ysh's shadow tears loose from it, three times over. The eye shuts behind them. Only light can unmake them. (L)");
            self.sound(Sfx::Shriek);
        } else {
            let lines = [
                "The eye weeps black light.",
                "Ysh shudders. The walls shudder with it.",
                "Something vast flinches.",
            ];
            self.msg(lines[(self.boss.hp as usize) % 3]);
        }
    }

    pub fn update_boss(&mut self, dt: f32) {
        if !self.boss.awake || self.boss.dead {
            return;
        }
        let all_lit = !self.braziers.is_empty() && self.braziers.iter().all(|b| b.lit);
        // while its shadows walk, the eye stays shut
        let echoes = self.echoes_alive();
        if self.boss.phase2 && echoes == 0 && self.boss.echo_said {
            self.boss.echo_said = false;
            self.msg("The last shadow is unmade. The eye can open again.");
            self.sound(Sfx::EyeOpen);
        }
        if echoes > 0 {
            self.boss.echo_said = true;
        }
        {
            let b = &mut self.boss;
            if all_lit && echoes == 0 {
                b.eye = (b.eye + dt * 1.1).min(1.0);
            } else {
                b.eye = (b.eye - dt * 2.2).max(0.0);
            }
            b.hurt = (b.hurt - dt).max(0.0);
        }
        let open = self.boss.eye > 0.8;
        let (px, py) = (self.player.x, self.player.y);
        let (cx, cy) = self.boss.center;
        let speed = self.dp.speed;

        // Tentacle slams, telegraphed on the floor.
        self.boss.slam_t -= dt;
        if self.boss.slam_t <= 0.0 {
            self.boss.slam_t =
                if open { 2.1 } else { 3.0 } * speed * if self.boss.phase2 { 0.85 } else { 1.0 };
            let total = if open { 0.95 } else { 1.15 } * speed.max(0.85);
            let mut tiles = vec![(px, py)];
            let extra = if open { 4 } else { 2 } + if self.dp.count > 1.2 { 1 } else { 0 };
            let mut tries = 0;
            while tiles.len() < 1 + extra && tries < 40 {
                tries += 1;
                let x = px + self.rng.range(-2, 3);
                let y = py + self.rng.range(-2, 3);
                if tiles.contains(&(x, y))
                    || !self.map().get(x, y).walkable()
                    || (x - cx).pow(2) + (y - cy).pow(2) > 64
                {
                    continue;
                }
                tiles.push((x, y));
            }
            for (x, y) in tiles {
                self.marks.push(Mark {
                    map: MapId::Spire,
                    x,
                    y,
                    t: total,
                    total,
                    dmg: 2,
                    cause: "Crushed by a tentacle of Ysh.",
                    owner: 0,
                });
            }
            self.sound(Sfx::Telegraph);
        }

        // Things crawl out of the walls.
        self.boss.spawn_t -= dt;
        if self.boss.spawn_t <= 0.0 {
            self.boss.spawn_t = 13.0 * speed;
            let alive = self
                .creatures
                .iter()
                .filter(|c| {
                    c.alive
                        && c.map == MapId::Spire
                        && (c.x - cx).abs() <= 9
                        && (c.y - cy).abs() <= 9
                })
                .count();
            if alive < 3 {
                for _ in 0..30 {
                    let x = cx + self.rng.range(-7, 8);
                    let y = cy + self.rng.range(-7, 8);
                    if !self.map().get(x, y).walkable()
                        || self.occupied(x, y, None)
                        || (x - px).abs() + (y - py).abs() < 5
                        || (x - cx).pow(2) + (y - cy).pow(2) > 50
                    {
                        continue;
                    }
                    let seed = self.rng.next_u64() as u32;
                    let mut c =
                        Creature::new(Kind::Spawn, MapId::Spire, x, y, seed, self.dp.enemy_hp);
                    c.alert = true;
                    self.creatures.push(c);
                    self.burst(
                        (x * 4 + 2) as f32,
                        (y * 4 + 2) as f32,
                        10,
                        rgb(0.15, 0.25, 0.22),
                        false,
                        16.0,
                        0.6,
                    );
                    self.msg("Something crawls out of the walls.");
                    self.sound_at(Sfx::Crumble, x, y);
                    break;
                }
            }
        }

        // While its eye is open, Ysh breathes in the light.
        if open {
            self.boss.inhale_t -= dt;
            if self.boss.inhale_t <= 0.0 && self.boss.inhaling <= 0.0 {
                self.boss.inhaling = 1.6;
                self.boss.inhale_t = if self.boss.phase2 { 7.5 } else { 9.0 } * speed;
                self.msg("Ysh inhales. The light bends toward it.");
                self.sound(Sfx::Drain);
            }
        }
        if self.boss.inhaling > 0.0 {
            self.boss.inhaling -= dt;
            self.inhale_particle();
            if self.boss.inhaling <= 0.0 {
                let sheltered = self
                    .braziers
                    .iter()
                    .any(|b| b.lit && (b.x - px).abs() <= 1 && (b.y - py).abs() <= 1);
                if sheltered {
                    self.msg("The pale fire shelters your flame.");
                } else {
                    self.player.fuel = (self.player.fuel - INHALE_DRAIN).max(0.0);
                    self.msg("Your flame is pulled thin. The lantern dims.");
                    self.sound(Sfx::LanternLow);
                }
                let lit: Vec<usize> = (0..self.braziers.len())
                    .filter(|&i| self.braziers[i].lit)
                    .collect();
                if !lit.is_empty() {
                    let k = lit[self.rng.range(0, lit.len() as i32) as usize];
                    self.braziers[k].lit = false;
                    let (bx, by) = (self.braziers[k].x, self.braziers[k].y);
                    self.burst(
                        (bx * 4 + 2) as f32,
                        (by * 4) as f32,
                        10,
                        rgb(0.2, 0.2, 0.25),
                        false,
                        10.0,
                        0.8,
                    );
                    self.msg("It swallows a brazier's fire. The eye begins to close.");
                    self.sound_at(Sfx::Swallow, bx, by);
                }
            }
        }
    }

    pub fn echoes_alive(&self) -> usize {
        self.creatures
            .iter()
            .filter(|c| c.alive && c.kind == Kind::Echo && c.map == MapId::Spire)
            .count()
    }

    /// Shadows of Ysh, around the arena, away from you.
    pub(crate) fn spawn_echoes(&mut self, n: usize) {
        let (cx, cy) = self.boss.center;
        let (px, py) = (self.player.x, self.player.y);
        let mut made = 0;
        for _ in 0..200 {
            if made >= n {
                break;
            }
            let x = cx + self.rng.range(-7, 8);
            let y = cy + self.rng.range(-7, 8);
            if !self.map().get(x, y).walkable()
                || self.occupied(x, y, None)
                || (x - px).abs() + (y - py).abs() < 4
                || (x - cx).pow(2) + (y - cy).pow(2) > 50
            {
                continue;
            }
            let seed = self.rng.next_u64() as u32;
            let mut c = Creature::new(Kind::Echo, MapId::Spire, x, y, seed, 1.0);
            c.alert = true;
            c.move_cd = 0.8 + 0.3 * made as f32;
            self.creatures.push(c);
            self.burst(
                (x * 4 + 2) as f32,
                (y * 4 + 2) as f32,
                14,
                rgb(0.05, 0.05, 0.08),
                false,
                18.0,
                0.8,
            );
            made += 1;
        }
    }

    // -----------------------------------------------------------------------
    // Nhal
    // -----------------------------------------------------------------------

    pub fn nhal_fight_active(&self) -> bool {
        self.cur == MapId::Deep && self.nhal.awake && !self.nhal.dead
    }

    pub fn hit_urn(&mut self, tx: i32, ty: i32, dx: i32, dy: i32) {
        if self.player.atk_cd > 0.0 {
            return;
        }
        let w = self.weapon();
        self.player.atk_cd = w.cooldown().max(0.3);
        self.swing = 0.16;
        self.hitstop = self.hitstop.max(0.04);
        self.lunge(dx, dy);
        self.sound(Sfx::Swing(hear::blade(w)));
        // heavy weapons break an urn in two blows
        let need = if w.damage() >= 3 { 2 } else { 3 };
        let k = match self.nhal.urns.iter().position(|&u| u == (tx, ty)) {
            Some(k) => k,
            None => return,
        };
        let key = (self.cur, tx, ty);
        let n = match self.hits.iter_mut().find(|(kk, _)| *kk == key) {
            Some(e) => {
                e.1 += 1;
                e.1
            }
            None => {
                self.hits.push((key, 1));
                1
            }
        };
        let wx = (tx * 4 + 2) as f32;
        let wy = (ty * 4) as f32;
        self.burst(wx, wy, 6, rgb(0.55, 0.65, 0.75), false, 12.0, 0.4);
        if n < need {
            self.msg("The urn cracks. Inside, a river roars to get out.");
            self.sound_at(Sfx::UrnCrack, tx, ty);
            return;
        }
        self.hits.retain(|(kk, _)| *kk != key);
        self.set_tile(tx, ty, Tile::BrokenUrn);
        self.nhal.broken[k] = true;
        self.shake = 0.5;
        self.burst(wx, wy, 30, rgb(0.55, 0.70, 0.85), false, 26.0, 1.1);
        self.sound_at(Sfx::UrnBreak, tx, ty);
        self.nhal.hurt = 0.4;
        let left = self.nhal.urns_left();
        if left == 0 {
            self.nhal.breath_t = 2.5;
            self.msg("The last river tears free. Nhal thrashes in its shrinking pool. Soon it must rise to breathe.");
            self.sound(Sfx::Shriek);
        } else {
            self.msg(format!(
                "The urn bursts. A river roars out and up the walls, toward the light. ({} left)",
                left
            ));
        }
    }

    pub fn attack_nhal(&mut self, dx: i32, dy: i32) {
        if self.player.atk_cd > 0.0 {
            return;
        }
        self.player.atk_cd = self.weapon().cooldown().max(0.25);
        self.swing = 0.16;
        self.lunge(dx, dy);
        self.sound(Sfx::Swing(hear::blade(self.weapon())));
        if self.nhal.rise > 0.8 {
            let d = self.god_damage();
            self.hitstop = self.hitstop.max(0.06);
            self.hurt_nhal(d);
        } else {
            let (cx, cy) = self.nhal.center;
            let s = if self.nhal.urns_left() > 0 {
                "Your blade cuts only water. Nhal lies deep, and its urns hold it up."
            } else {
                "Your blade cuts only water. Wait for it to rise."
            };
            self.msg(s);
            self.sound(Sfx::Splash);
            self.burst(
                (cx * 4 + 2) as f32,
                (cy * 4 + 4) as f32,
                5,
                rgb(0.5, 0.6, 0.7),
                false,
                10.0,
                0.3,
            );
        }
    }

    fn hurt_nhal(&mut self, d: i32) {
        let (cx, cy) = self.nhal.center;
        let wx = (cx * 4 + 2) as f32;
        let wy = (cy * 4) as f32;
        self.nhal.hp -= d;
        self.nhal.hurt = 0.25;
        self.shake = self.shake.max(0.3);
        self.burst(wx, wy, 14, rgb(0.70, 0.82, 0.90), true, 22.0, 0.6);
        self.sound(Sfx::Hit(hear::blade(self.weapon())));
        self.sound(Sfx::Shriek);
        if self.nhal.hp <= 0 {
            self.nhal.hp = 0;
            self.nhal.dead = true;
            self.nhal.rise = 1.0;
            self.marks.clear();
            let pearl = self.inv.has(Item::MerePearl);
            self.start_dialogue(quest::nhal_final_script(pearl));
        } else if !self.nhal.phase2 && self.nhal.hp * 2 <= self.nhal.max_hp {
            // at half strength it pulls two rivers back into their urns
            self.nhal.phase2 = true;
            self.nhal.surfaced = 0.0;
            self.nhal.wounds = 0;
            let mut back = 0;
            for k in 0..self.nhal.urns.len() {
                if back >= 2 {
                    break;
                }
                if self.nhal.broken[k] {
                    let (ux, uy) = self.nhal.urns[k];
                    self.nhal.broken[k] = false;
                    self.set_tile(ux, uy, Tile::BindingUrn);
                    self.burst(
                        (ux * 4 + 2) as f32,
                        (uy * 4) as f32,
                        20,
                        rgb(0.45, 0.62, 0.80),
                        true,
                        18.0,
                        0.8,
                    );
                    back += 1;
                }
            }
            self.shake = 0.7;
            self.msg("Nhal screams and dives. Two rivers run back down the walls into their urns. Break them again!");
            self.sound(Sfx::Shriek);
        } else {
            self.nhal.wounds += 1;
            if self.nhal.wounds >= 4 && self.nhal.surfaced > 0.0 {
                // hurt badly enough, it dives early
                self.nhal.surfaced = 0.0;
                self.nhal.wounds = 0;
                self.nhal.breath_t = (4.0 + self.rng.f32() * 2.0) * self.dp.speed;
                self.msg("Nhal dives, trailing pale blood.");
                self.sound(Sfx::Splash);
                return;
            }
            let lines = [
                "Nhal shrieks like wind over a well.",
                "Pale blood clouds the pool.",
                "Nhal coils tighter around the last of its water.",
            ];
            self.msg(lines[(self.nhal.hp as usize) % 3]);
        }
    }

    pub fn update_nhal(&mut self, dt: f32) {
        if !self.nhal.awake || self.nhal.dead || self.mode != Mode::Playing {
            return;
        }
        let speed = self.dp.speed;
        let (px, py) = (self.player.x, self.player.y);
        let (cx, cy) = self.nhal.center;
        self.nhal.hurt = (self.nhal.hurt - dt).max(0.0);
        let free = self.nhal.urns_left() == 0;

        // Without its rivers it must come up for air, like a landed fish.
        if free {
            if self.nhal.surfaced > 0.0 {
                self.nhal.surfaced -= dt;
                self.nhal.rise = (self.nhal.rise + dt * 2.0).min(1.0);
                if self.nhal.surfaced <= 0.0 {
                    self.nhal.breath_t = (4.0 + self.rng.f32() * 2.0) * speed;
                    self.nhal.wounds = 0;
                    self.msg("Nhal sinks back into the pool.");
                    self.sound(Sfx::Splash);
                }
            } else {
                self.nhal.rise = (self.nhal.rise - dt * 1.6).max(0.0);
                self.nhal.breath_t -= dt;
                if self.nhal.breath_t <= 0.0 {
                    self.nhal.surfaced = 5.0 / speed;
                    self.nhal.wounds = 0;
                    self.msg("Nhal surfaces, gasping like a fish on a dry bank. Strike now!");
                    self.sound(Sfx::Splash);
                }
            }
        } else {
            self.nhal.rise = (self.nhal.rise - dt * 1.6).max(0.0);
        }

        // Tides: walls of water, telegraphed on the floor.
        self.nhal.tide_t -= dt;
        if self.nhal.tide_t <= 0.0 && self.nhal.surfaced <= 0.0 {
            self.nhal.tide_t = if free { 2.5 } else { 3.1 } * speed;
            let total = if free { 1.0 } else { 1.15 } * speed.max(0.85);
            let pattern = self.rng.range(0, 3);
            let mut tiles: Vec<(i32, i32)> = Vec::new();
            let r0 = (((px - cx).pow(2) + (py - cy).pow(2)) as f32).sqrt();
            for y in cy - 9..=cy + 9 {
                for x in cx - 9..=cx + 9 {
                    let r = (((x - cx).pow(2) + (y - cy).pow(2)) as f32).sqrt();
                    if r > 8.6 || !self.map().get(x, y).walkable() {
                        continue;
                    }
                    let on = match pattern {
                        0 => y == py,
                        1 => x == px,
                        _ => (r - r0).abs() < 0.7,
                    };
                    if on {
                        tiles.push((x, y));
                    }
                }
            }
            for (x, y) in tiles {
                self.marks.push(Mark {
                    map: MapId::Deep,
                    x,
                    y,
                    t: total,
                    total,
                    dmg: 2,
                    cause: "Crushed by a wall of water in the Wellspring.",
                    owner: 0,
                });
            }
            self.sound(Sfx::Telegraph);
        }

        // It drinks: the air goes dry and so do you.
        self.nhal.drink_t -= dt;
        if self.nhal.drink_t <= 0.0 && self.nhal.drinking <= 0.0 {
            self.nhal.drinking = 1.8;
            self.nhal.drink_t = 9.5 * speed;
            self.msg("Nhal drinks. The air goes dry as paper.");
            self.sound(Sfx::Drain);
        }
        if self.nhal.drinking > 0.0 {
            self.nhal.drinking -= dt;
            if self.rng.chance(0.8) {
                self.drink_particle();
            }
            if self.nhal.drinking <= 0.0 {
                let wet = self
                    .nhal
                    .urns
                    .iter()
                    .zip(self.nhal.broken.iter())
                    .any(|(&(ux, uy), &b)| b && (ux - px).abs() <= 1 && (uy - py).abs() <= 1);
                if wet {
                    self.msg("The river spilling from the broken urn keeps you wet.");
                } else {
                    self.player.water = (self.player.water - 30.0).max(0.0);
                    if self.player.water <= 0.0 {
                        self.player.invuln = 0.0;
                        self.damage_player(
                            1,
                            "There is no water left in you to take.",
                            "Drunk dry by Nhal.",
                        );
                    } else {
                        self.msg("Your mouth turns to dust.");
                    }
                }
            }
        }

        // Leeches crawl out of the pool.
        self.nhal.spawn_t -= dt;
        if self.nhal.spawn_t <= 0.0 {
            self.nhal.spawn_t = 12.0 * speed;
            let alive = self
                .creatures
                .iter()
                .filter(|c| {
                    c.alive
                        && c.map == MapId::Deep
                        && (c.x - cx).abs() <= 9
                        && (c.y - cy).abs() <= 9
                })
                .count();
            if alive < 3 {
                for _ in 0..30 {
                    let x = cx + self.rng.range(-3, 4);
                    let y = cy + self.rng.range(-3, 4);
                    if !self.map().get(x, y).walkable()
                        || self.occupied(x, y, None)
                        || (x - px).abs() + (y - py).abs() < 3
                    {
                        continue;
                    }
                    let seed = self.rng.next_u64() as u32;
                    let mut c =
                        Creature::new(Kind::Leech, MapId::Deep, x, y, seed, self.dp.enemy_hp);
                    c.alert = true;
                    self.creatures.push(c);
                    self.burst(
                        (x * 4 + 2) as f32,
                        (y * 4 + 2) as f32,
                        10,
                        rgb(0.30, 0.45, 0.48),
                        false,
                        14.0,
                        0.6,
                    );
                    self.msg("A brine leech slithers out of the pool.");
                    self.sound_at(Sfx::Splash, x, y);
                    break;
                }
            }
        }
    }

    /// A drop of your water pulled through the air toward Nhal.
    fn drink_particle(&mut self) {
        let (lx, ly) = self.player_px();
        let (cx, cy) = self.nhal.center;
        let ex = (cx * 4 + 2) as f32;
        let ey = (cy * 4 + 1) as f32;
        let (dx, dy) = (ex - lx, ey - (ly - 3.0));
        let d = (dx * dx + dy * dy).sqrt().max(1.0);
        let speed = 28.0 + self.rng.f32() * 22.0;
        let life = (d / speed).min(1.6);
        let p = Particle {
            map: self.cur,
            x: lx + self.rng.spread(2.0),
            y: ly - 3.0 + self.rng.spread(2.0),
            vx: dx / d * speed + self.rng.spread(4.0),
            vy: dy / d * speed + self.rng.spread(4.0),
            life,
            max_life: life,
            color: rgb(0.55, 0.72, 0.90),
            emissive: true,
            gravity: 0.0,
            drag: 0.0,
        };
        self.push_particle(p);
    }

    // -----------------------------------------------------------------------
    // People who move
    // -----------------------------------------------------------------------

    pub fn update_npcs(&mut self, dt: f32) {
        let cur = self.cur;
        let n = self.npcs.len();
        for i in 0..n {
            if self.npcs[i].map != cur {
                continue;
            }
            {
                let np = &mut self.npcs[i];
                if np.move_t < 1.0 {
                    np.move_t = (np.move_t + dt / 0.3).min(1.0);
                }
                np.move_cd -= dt;
            }
            let id = self.npcs[i].id;
            let wanders = matches!(id, quest::NpcId::Soot | quest::NpcId::Fawn);
            // the fawn stays by its puddle, and lies still by the last pool
            // until someone gives it water
            let resting = id == quest::NpcId::Fawn
                && (self.fawn_at == 1
                    || (self.fawn_at == 2 && !self.quest.has(quest::Flag::FawnWatered)));
            if !wanders || resting || self.npcs[i].move_cd > 0.0 || self.mode != Mode::Playing {
                continue;
            }
            self.npcs[i].move_cd = 1.5 + self.rng.f32() * 3.0;
            if !self.rng.chance(0.6) {
                continue;
            }
            let (x, y) = (self.npcs[i].x, self.npcs[i].y);
            let home = self.npcs[i].home;
            let (dx, dy) = DIRS4[self.rng.range(0, 4) as usize];
            let (nx, ny) = (x + dx, y + dy);
            let t = self.map().get(nx, ny);
            if (nx - home.0).abs() + (ny - home.1).abs() <= 4
                && t.walkable()
                && !matches!(t, Tile::StairsDown | Tile::StairsUp)
                && !self.occupied(nx, ny, None)
            {
                let np = &mut self.npcs[i];
                np.from = np.render_pos();
                np.x = nx;
                np.y = ny;
                np.move_t = 0.0;
            }
        }
    }
}
