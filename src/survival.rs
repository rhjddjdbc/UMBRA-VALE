//! The open world: the day, hunger and thirst, the drought, wildlife that
//! comes and goes, the night shades, fishing, berries that grow back, and
//! the beginning of part two. Also the ambient life of every place: motes,
//! fireflies, dust, embers, the drifting shadows of Duskwood and the rain.

use crate::audio::Sfx;
use std::f32::consts::TAU;

use crate::dungeon::{self, Theme};
use crate::engine::{rgb, smoothstep, value_noise, Rgb, Rng};
use crate::entities::*;
use crate::game::{Game, Mode, Nhal};
use crate::quest::{self, stage, Egg, Flag, Item, NpcId, DEEP_LORE, DROUGHT_LINES};
use crate::sites::{self, SiteKind};
use crate::wild::DAY_LENGTH;
use crate::world::{MapId, Region, Tile};

/// Days of green before the water starts to leave.
pub const LUSH_DAYS: f32 = 1.6;
/// Days the drought takes, from the first dry river to the last lake.
pub const DROUGHT_DAYS: f32 = 3.4;

impl Game {
    // -----------------------------------------------------------------------
    // Hunger and thirst
    // -----------------------------------------------------------------------

    pub fn update_thirst(&mut self, dt: f32) {
        let k = self.dp.hunger / 0.16;
        let day = self.daylight();
        let dry = if self.cur == MapId::Deep {
            1.0
        } else {
            self.drought
        };
        let rate = 100.0 / 480.0 * (0.6 + 0.6 * dry + 0.3 * day) * k;
        let before = self.player.water;
        self.player.water = (self.player.water - rate * dt).max(0.0);
        let w = self.player.water;
        if before >= 30.0 && w < 30.0 {
            self.msg("You are thirsty. Walk into fresh water to drink.");
            self.sound(Sfx::Thirst);
        } else if before >= 10.0 && w < 10.0 {
            self.msg("Your tongue sticks to your teeth. You need water, soon.");
            self.sound(Sfx::Thirst);
        }
        if w <= 0.0 {
            self.thirst_t += dt;
            if self.thirst_t >= self.dp.bite * 1.5 {
                self.thirst_t = 0.0;
                self.player.invuln = 0.0;
                self.damage_player(
                    1,
                    "Your throat is dust.",
                    "Died of thirst, in a land that used to have rivers.",
                );
            }
        } else {
            self.thirst_t = 0.0;
        }
        // hunger
        let before = self.player.food;
        self.player.food = (self.player.food - self.dp.hunger * dt).max(0.0);
        let f = self.player.food;
        if before >= 30.0 && f < 30.0 {
            self.msg("You are hungry. Eat with G.");
            self.sound(Sfx::Hunger);
        } else if before >= 10.0 && f < 10.0 {
            self.msg("Hunger gnaws at you. Find something to eat.");
            self.sound(Sfx::Hunger);
        }
        if f <= 0.0 {
            self.hunger_t += dt;
            if self.hunger_t >= 10.0 {
                self.hunger_t = 0.0;
                self.player.invuln = 0.0;
                self.damage_player(
                    1,
                    "Your stomach is an empty hole.",
                    "Starved in the morning of the world.",
                );
            }
        } else {
            self.hunger_t = 0.0;
        }
    }

    // -----------------------------------------------------------------------
    // The day, the drought, the wildlife
    // -----------------------------------------------------------------------

    pub fn update_wild(&mut self, dt: f32) {
        self.wild_time += dt;
        let before = self.day_t;
        self.day_t += dt / DAY_LENGTH;
        if self.day_t >= 1.0 {
            self.day_t -= 1.0;
            self.stats.days += 1;
            let s = format!("Day {}.", self.stats.days);
            self.msg(s);
        }
        // the sun blinks, once, if you are lucky enough to see it
        if before < 0.31
            && self.day_t >= 0.31
            && !self.quest.eggs.contains(&Egg::SunBlink)
            && self.rng.chance(0.35)
        {
            self.blink_t = 0.35;
            self.msg("The sun blinked. You are almost sure of it.");
            self.find_egg(Egg::SunBlink);
        }

        // The water leaves.
        if self.quest.stage == stage::WILD {
            let days = self.wild_time / DAY_LENGTH;
            let level = ((days - LUSH_DAYS) / DROUGHT_DAYS).clamp(0.0, 1.0);
            if level > self.drought + 0.0005 || level >= 1.0 {
                self.set_drought(level);
            }
            while self.drought_said < DROUGHT_LINES.len()
                && self.drought >= DROUGHT_LINES[self.drought_said].0
            {
                let s = DROUGHT_LINES[self.drought_said].1;
                self.drought_said += 1;
                self.msg(s);
            }
            if self.drought >= 1.0 && self.mode == Mode::Playing {
                self.begin_part_two();
                return;
            }
        }

        self.update_places();
        self.update_fishing(dt);
        self.update_regrow(dt);
        self.update_campfires(dt);
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 {
            self.spawn_t = 2.5;
            self.populate_wild();
        }
        if self.drought > 0.4 && self.quest.stage < stage::HEALED {
            self.carcass_t -= dt;
            if self.carcass_t <= 0.0 {
                self.carcass_t = 45.0 + self.rng.f32() * 40.0;
                self.leave_carcass();
            }
        }
    }

    /// Move the world to a drought level (0 = green, 1 = the last lake gone).
    /// Works both ways: lowering it brings the water back.
    pub fn set_drought(&mut self, level: f32) {
        let level = level.clamp(0.0, 1.0);
        self.drought = level;
        let plan = match self.dry_plan.take() {
            Some(p) => p,
            None => return,
        };
        let wi = MapId::Wild.idx();
        let w = self.maps[wi].w;
        if self.maps[wi].tiles.len() != plan.orig.len() {
            self.dry_plan = Some(plan);
            return;
        }
        let spring_i = (self.spring.1 * w + self.spring.0) as usize;
        let mut changed = false;
        while self.dry_cursor < plan.order.len() && plan.order[self.dry_cursor].0 <= level {
            let idx = plan.order[self.dry_cursor].1 as usize;
            let cur = self.maps[wi].tiles[idx];
            let o = plan.orig[idx];
            if cur == o || (o == Tile::BerryBush && cur == Tile::BerryBushPicked) {
                self.maps[wi].tiles[idx] = plan.dry[idx];
                changed = true;
            }
            self.dry_cursor += 1;
        }
        while self.dry_cursor > 0 && plan.order[self.dry_cursor - 1].0 > level {
            let idx = plan.order[self.dry_cursor - 1].1 as usize;
            let cur = self.maps[wi].tiles[idx];
            let d = plan.dry[idx];
            let o = plan.orig[idx];
            let restore = cur == d
                || idx == spring_i
                || (d == Tile::Chest && cur == Tile::ChestOpen)
                || (matches!(cur, Tile::Bones | Tile::Ash) && d == Tile::DryBed);
            if restore {
                if !o.walkable() {
                    self.clear_for_water((idx as i32) % w, (idx as i32) / w);
                }
                self.maps[wi].tiles[idx] = o;
                changed = true;
            }
            self.dry_cursor -= 1;
        }
        self.dry_plan = Some(plan);
        if changed {
            self.dist_dirty = true;
        }
    }

    /// Nobody stands where the water is about to come back.
    fn clear_for_water(&mut self, x: i32, y: i32) {
        for c in self.creatures.iter_mut() {
            if c.alive && c.map == MapId::Wild && c.x == x && c.y == y {
                c.alive = false;
                c.dead_t = 9.0;
            }
        }
        for it in self.items.iter_mut() {
            if !it.taken
                && it.map == MapId::Wild
                && it.x == x
                && it.y == y
                && it.item == Item::Arrow
            {
                it.taken = true;
            }
        }
        if self.cur == MapId::Wild && self.player.x == x && self.player.y == y {
            let (sx, sy) = self.spring_land;
            self.player.teleport(sx, sy);
        }
    }

    /// The last lake drains into the Wellspring. Part two.
    pub fn begin_part_two(&mut self) {
        if self.quest.stage >= stage::THIRST {
            return;
        }
        self.set_drought(1.0);
        if !self.quest.has(Flag::FawnWatered) {
            // nobody gave it water
            self.quest.set(Flag::FawnLost);
            self.npcs.retain(|n| n.id != NpcId::Fawn);
            if let Some(&(x, y)) = self.fawn_path.get(2) {
                let wi = MapId::Wild.idx();
                if self.maps[wi].get(x, y).walkable() {
                    self.maps[wi].set(x, y, Tile::Bones);
                }
            }
        }
        let seed = self.wild_seed ^ 0xD1EE_95E1;
        let mut d = dungeon::generate(Theme::Deep, seed);
        let mut rng = Rng::new(seed ^ 0x77);
        let wi = MapId::Wild.idx();
        let (sx, sy) = self.spring;
        self.maps[wi].set(sx, sy, Tile::StairsDown);
        let mut back = self.spring_land;
        for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
            if self.maps[wi].get(sx + dx, sy + dy).walkable() {
                back = (sx + dx, sy + dy);
                break;
            }
        }
        self.portals
            .retain(|p| p.from != MapId::Deep && p.to != MapId::Deep);
        self.portals.push(Portal {
            from: MapId::Wild,
            fx: sx,
            fy: sy,
            to: MapId::Deep,
            tx: d.entry.0,
            ty: d.entry.1,
        });
        self.portals.push(Portal {
            from: MapId::Deep,
            fx: d.exit.0,
            fy: d.exit.1,
            to: MapId::Wild,
            tx: back.0,
            ty: back.1,
        });
        self.shrines.retain(|s| s.map != MapId::Deep);
        self.shrines.push(Shrine {
            map: MapId::Deep,
            x: d.shrine.0,
            y: d.shrine.1,
            name: "Dry Shrine",
            lit: true,
            mimic: false,
        });
        // what lives and lies in the Wellspring
        let mut spots: Vec<(i32, i32)> = Vec::new();
        for &ri in d.order.iter() {
            let mut room = dungeon::room_spots(&d, ri);
            for i in (1..room.len()).rev() {
                let j = rng.range(0, i as i32 + 1) as usize;
                room.swap(i, j);
            }
            spots.extend(room.into_iter().take(6));
        }
        let mut take = |rng: &mut Rng| -> Option<(i32, i32)> {
            if spots.is_empty() {
                None
            } else {
                let i = rng.range(0, spots.len() as i32) as usize;
                Some(spots.remove(i))
            }
        };
        let n_husk = (8.0 * self.dp.count).round() as usize;
        for k in 0..n_husk + 4 {
            if let Some((x, y)) = take(&mut rng) {
                let kind = if k < n_husk { Kind::Husk } else { Kind::Leech };
                let s = (k as u32 + 3).wrapping_mul(2_654_435_761);
                self.creatures
                    .push(Creature::new(kind, MapId::Deep, x, y, s, self.dp.enemy_hp));
            }
        }
        for (item, n) in [
            (Item::Bitterroot, 1),
            (Item::Bitterroot, 1),
            (Item::Arrow, 6),
            (Item::LanternOil, 1),
            (Item::CookedFish, 1),
        ] {
            if let Some((x, y)) = take(&mut rng) {
                self.items.push(GroundItem {
                    item,
                    n,
                    map: MapId::Deep,
                    x,
                    y,
                    taken: false,
                });
            }
        }
        self.lore.retain(|l| l.map != MapId::Deep);
        for text in DEEP_LORE.iter() {
            if let Some((x, y)) = take(&mut rng) {
                d.map.set(x, y, Tile::LoreStone);
                self.lore.push(Lore {
                    map: MapId::Deep,
                    x,
                    y,
                    text: text.to_string(),
                });
            }
        }
        let mut nh = Nhal::new(self.dp.boss_hp + 4);
        nh.center = d.boss_pos;
        nh.broken = vec![false; d.braziers.len()];
        nh.urns = d.braziers.clone();
        self.nhal = nh;
        self.maps[MapId::Deep.idx()] = d.map;
        let n = self
            .maps
            .iter()
            .map(|m| (m.w * m.h) as usize)
            .max()
            .unwrap_or(1);
        if self.dist.len() < n {
            self.dist.resize(n, i32::MAX);
            self.dist_swim.resize(n, i32::MAX);
        }
        self.dist_dirty = true;
        self.shake = 0.8;
        self.start_dialogue(quest::thirst_script());
    }

    fn update_fishing(&mut self, dt: f32) {
        let mut lost = false;
        let mut bite = false;
        if let Some(f) = self.fishing.as_mut() {
            f.t += dt;
            if !f.biting && f.t >= f.bite_at {
                f.biting = true;
                bite = true;
            } else if f.biting && f.t > f.bite_at + 1.3 {
                lost = true;
            }
        }
        if bite {
            self.msg("Something tugs at the line! Press E!");
            self.sound(Sfx::Bite);
            if let Some(f) = self.fishing.as_ref() {
                let (wx, wy) = ((f.x * 4 + 2) as f32, (f.y * 4 + 2) as f32);
                self.burst(wx, wy, 6, rgb(0.6, 0.7, 0.8), false, 10.0, 0.4);
            }
        }
        if lost {
            self.fishing = None;
            self.msg("It got away.");
            self.sound(Sfx::Escape);
        }
    }

    fn update_regrow(&mut self, dt: f32) {
        let cur = self.cur;
        let dry = self.drought;
        let mut grown = Vec::new();
        for r in self.regrow.iter_mut() {
            if r.map != cur {
                continue;
            }
            r.t -= dt;
            if r.t <= 0.0 {
                if dry > 0.5 && self.quest.stage < stage::HEALED {
                    // nothing grows in the drought
                    r.t = 40.0;
                } else {
                    grown.push((r.x, r.y, r.tile));
                    r.t = -1.0;
                }
            }
        }
        self.regrow.retain(|r| r.t > -0.5);
        for (x, y, t) in grown {
            let now = self.map().get(x, y);
            let ok = match t {
                Tile::BerryBush => now == Tile::BerryBushPicked,
                _ => now == Tile::ForestFloor,
            };
            if ok && !(self.player.x == x && self.player.y == y) {
                self.set_tile(x, y, t);
            }
        }
    }

    fn update_campfires(&mut self, dt: f32) {
        let cur = self.cur;
        let mut out = Vec::new();
        for c in self.campfires.iter_mut() {
            if c.map != cur || c.life < 0.0 {
                continue;
            }
            c.life -= dt;
            if c.life <= 0.0 {
                out.push((c.x, c.y));
            }
        }
        if out.is_empty() {
            return;
        }
        self.campfires.retain(|c| {
            !(c.map == cur && c.life <= 0.0 && c.life > -0.5 && out.contains(&(c.x, c.y)))
        });
        for (x, y) in out {
            self.set_tile(x, y, Tile::Ash);
            let (wx, wy) = ((x * 4 + 2) as f32, (y * 4 + 1) as f32);
            self.burst(wx, wy, 8, rgb(0.3, 0.3, 0.3), false, 6.0, 1.2);
        }
    }

    fn leave_carcass(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        for _ in 0..80 {
            let x = px + self.rng.range(-16, 17);
            let y = py + self.rng.range(-10, 11);
            if (x - px).abs() + (y - py).abs() < 6 {
                continue;
            }
            if self.map().get(x, y) == Tile::DryBed && !self.occupied(x, y, None) {
                self.set_tile(x, y, Tile::Bones);
                let lines = [
                    "A deer lies dead on the dry riverbed. It did not make it to the water.",
                    "Bones in the mud, picked clean. Something was thirstier than it was.",
                    "A fox lies curled in a dry hollow, as if asleep. It is not asleep.",
                ];
                let k = self.rng.range(0, 3) as usize;
                self.msg(lines[k]);
                return;
            }
        }
    }

    /// Keep the land alive around you: animals by day, shades and wolves by
    /// night. Things far away are forgotten.
    fn populate_wild(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        let day = self.daylight();
        let healed = self.quest.stage >= stage::HEALED;
        let dry = if healed { 0.0 } else { self.drought };
        // forget what is far away
        for c in self.creatures.iter_mut() {
            if c.map == MapId::Wild && c.transient && (c.x - px).abs() + (c.y - py).abs() > 55 {
                c.alive = false;
                c.dead_t = 9.0;
            }
        }
        // dawn melts the shades
        if day > 0.4 {
            let mut melted = Vec::new();
            for c in self.creatures.iter_mut() {
                if c.map == MapId::Wild && c.alive && c.kind == Kind::Shade && c.transient {
                    c.alive = false;
                    c.dead_t = 0.0;
                    melted.push((c.x, c.y));
                }
            }
            for (x, y) in melted.iter() {
                self.burst(
                    (x * 4 + 2) as f32,
                    (y * 4 + 2) as f32,
                    8,
                    rgb(0.15, 0.13, 0.2),
                    false,
                    8.0,
                    0.8,
                );
            }
            if !melted.is_empty() {
                self.msg("The shades melt in the morning light.");
            }
        }
        self.creatures
            .retain(|c| c.alive || c.map != MapId::Wild || c.dead_t < 3.0 || !c.transient);
        let near = |c: &Creature| {
            c.map == MapId::Wild && c.alive && (c.x - px).abs() + (c.y - py).abs() < 45
        };
        let animals = self
            .creatures
            .iter()
            .filter(|c| near(c) && c.kind.is_animal())
            .count();
        let shades = self
            .creatures
            .iter()
            .filter(|c| near(c) && c.kind == Kind::Shade)
            .count();
        // first many animals, then few, then carcasses, then almost nothing;
        // what is left gathers at the last green
        let fade = smoothstep(0.2, 0.92, dry);
        let want_animals = (22.0 * (1.0 - 0.9 * fade)) as usize;
        if animals < want_animals {
            let (rx, ry) = self.refuge;
            let near_refuge = (px - rx).abs() + (py - ry).abs() < 40;
            if dry > 0.55 && near_refuge && self.rng.chance(0.7) {
                self.spawn_at_refuge();
            } else {
                self.spawn_animal(dry);
            }
        }
        // out of sight, the animals of the whole land die off as the water
        // goes; the last green keeps its own
        if dry > 0.25 && !healed {
            let (rx, ry) = self.refuge;
            let alive: Vec<usize> = (0..self.creatures.len())
                .filter(|&i| {
                    let c = &self.creatures[i];
                    c.map == MapId::Wild && c.alive && c.kind.is_animal()
                })
                .collect();
            let target = (self.wild_animals0 as f32 * (1.0 - 0.9 * fade)) as usize;
            if alive.len() > target {
                let mut n = ((alive.len() - target) / 8).max(2);
                let k0 = self.rng.range(0, alive.len() as i32) as usize;
                for k in 0..alive.len() {
                    if n == 0 {
                        break;
                    }
                    let i = alive[(k0 + k) % alive.len()];
                    let c = &mut self.creatures[i];
                    let d = (c.x - px).abs() + (c.y - py).abs();
                    if d > 24 && (c.x - rx).abs() + (c.y - ry).abs() > 9 {
                        c.alive = false;
                        c.dead_t = 9.0;
                        n -= 1;
                    }
                }
            }
        }
        if day < 0.15 {
            let want = (2.0 + 2.0 * self.dp.count) as usize;
            if shades < want && self.rng.chance(0.6) {
                self.spawn_near(Kind::Shade, 14, 24);
            }
            if self.rng.chance(0.04 * self.dp.count) {
                // a pack, out in the dark
                if let Some((x, y)) = self.free_spot(22, 30) {
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
                        if self.map().get(x + dx, y + dy).walkable()
                            && !self.occupied(x + dx, y + dy, None)
                        {
                            let s = self.rng.next_u64() as u32;
                            let mut c = Creature::new(
                                Kind::Wolf,
                                MapId::Wild,
                                x + dx,
                                y + dy,
                                s,
                                self.dp.enemy_hp.min(1.2),
                            );
                            c.transient = true;
                            self.creatures.push(c);
                        }
                    }
                }
            }
        }
    }

    fn free_spot(&mut self, dmin: i32, dmax: i32) -> Option<(i32, i32)> {
        let (px, py) = (self.player.x, self.player.y);
        for _ in 0..40 {
            let a = self.rng.f32() * TAU;
            let r = dmin as f32 + self.rng.f32() * (dmax - dmin) as f32;
            let x = px + (a.cos() * r).round() as i32;
            let y = py + (a.sin() * r * 0.7).round() as i32;
            let t = self.map().get(x, y);
            if t.walkable()
                && !matches!(t, Tile::TempleFloor | Tile::StairsDown)
                && !self.occupied(x, y, None)
            {
                return Some((x, y));
            }
        }
        None
    }

    fn spawn_near(&mut self, kind: Kind, dmin: i32, dmax: i32) {
        if let Some((x, y)) = self.free_spot(dmin, dmax) {
            let s = self.rng.next_u64() as u32;
            let mut c = Creature::new(kind, MapId::Wild, x, y, s, self.dp.enemy_hp.min(1.2));
            c.transient = true;
            self.creatures.push(c);
        }
    }

    /// Late in the drought the last animals come to the last green.
    fn spawn_at_refuge(&mut self) {
        let (rx, ry) = self.refuge;
        let (px, py) = (self.player.x, self.player.y);
        for _ in 0..30 {
            let x = rx + self.rng.range(-7, 8);
            let y = ry + self.rng.range(-6, 7);
            let t = self.map().get(x, y);
            if !t.walkable()
                || t == Tile::Ford
                || self.occupied(x, y, None)
                || (x - px).abs() + (y - py).abs() < 7
            {
                continue;
            }
            let r = self.rng.f32();
            let kind = if r < 0.45 {
                Kind::Deer
            } else if r < 0.8 {
                Kind::Rabbit
            } else {
                Kind::Fox
            };
            let s = self.rng.next_u64() as u32;
            let mut c = Creature::new(kind, MapId::Wild, x, y, s, self.dp.enemy_hp.min(1.2) * 0.7);
            c.transient = true;
            self.creatures.push(c);
            return;
        }
    }

    fn spawn_animal(&mut self, dry: f32) {
        let spot = match self.free_spot(26, 40) {
            Some(p) => p,
            None => return,
        };
        let t = self.map().get(spot.0, spot.1);
        let r = self.rng.f32();
        let kind = match t {
            Tile::ForestFloor => {
                if r < 0.4 {
                    Kind::Deer
                } else if r < 0.6 {
                    Kind::Boar
                } else if r < 0.75 {
                    Kind::Fox
                } else if r < 0.82 {
                    Kind::Bear
                } else {
                    Kind::Bird
                }
            }
            Tile::Stone => {
                if r < 0.4 {
                    Kind::Bird
                } else if r < 0.7 {
                    Kind::Deer
                } else {
                    Kind::Bear
                }
            }
            Tile::Marsh | Tile::Reeds | Tile::Bog => {
                if r < 0.5 {
                    Kind::Bird
                } else {
                    Kind::Boar
                }
            }
            Tile::Heath => {
                if r < 0.4 {
                    Kind::Rabbit
                } else if r < 0.6 {
                    Kind::Deer
                } else if r < 0.8 {
                    Kind::Bird
                } else {
                    Kind::Fox
                }
            }
            _ => {
                if r < 0.35 {
                    Kind::Rabbit
                } else if r < 0.65 {
                    Kind::Deer
                } else if r < 0.8 {
                    Kind::Bird
                } else {
                    Kind::Fox
                }
            }
        };
        // the birds go quiet first
        let kind = if kind == Kind::Bird && dry > 0.5 {
            Kind::Rabbit
        } else {
            kind
        };
        let s = self.rng.next_u64() as u32;
        let hp = self.dp.enemy_hp.min(1.2) * (1.0 - 0.35 * dry);
        let mut c = Creature::new(kind, MapId::Wild, spot.0, spot.1, s, hp);
        c.transient = true;
        self.creatures.push(c);
    }

    // -----------------------------------------------------------------------
    // The handmade places, as the water leaves
    // -----------------------------------------------------------------------

    fn update_places(&mut self) {
        if self.quest.stage >= stage::HEALED || self.cur != MapId::Wild {
            return;
        }
        let (px, py) = (self.player.x, self.player.y);
        let (lx, ly) = self.lowfold;
        // before the drought: a bell, under the lake, at night
        if self.drought < 0.12
            && self.daylight() < 0.2
            && self.bell_day != self.stats.days
            && (px - lx).abs() + (py - ly).abs() < 18
        {
            self.bell_day = self.stats.days;
            self.msg(quest::BELL_UNDER_LAKE);
            self.sound(Sfx::BellFar);
        }
        // the village, out of its lake: you are standing where the water was
        let in_bed = {
            let dx = (px - lx) as f32 / sites::LOWFOLD_RX;
            let dy = (py - ly) as f32 / sites::LOWFOLD_RY;
            dx * dx + dy * dy <= 1.0
        };
        if in_bed
            && self.drought >= 0.18
            && !self.quest.has(Flag::LowfoldSeen)
            && self.map().get(px, py).walkable()
        {
            self.quest.set(Flag::LowfoldSeen);
            self.msg(quest::LOWFOLD_ENTER);
            self.sound(Sfx::Discover);
        }
        // the names of places, said once when you come to them
        for k in 0..self.sites.len() {
            if self.site_seen.get(k).copied().unwrap_or(true) {
                continue;
            }
            let st = self.sites[k];
            let (r, ready) = match st.kind {
                SiteKind::Lowfold => (12, self.drought >= 0.18),
                SiteKind::Refuge => (7, self.drought >= 0.5),
                _ => (5, true),
            };
            if ready && (px - st.x).abs() + (py - st.y).abs() <= r {
                self.site_seen[k] = true;
                let name = crate::lang::tr(self.lang, st.kind.name()).to_uppercase();
                self.msg_raw(name);
                self.sound(Sfx::Discover);
            }
        }
        // the last green
        let (rx, ry) = self.refuge;
        if self.drought >= 0.5 && !self.refuge_said && (px - rx).abs() + (py - ry).abs() <= 7 {
            self.refuge_said = true;
            self.msg(quest::REFUGE_LINE);
            self.sound(Sfx::Discover);
        }
        if self.quest.has(Flag::FawnLost)
            && !self.fawn_lost_said
            && self.fawn_path.len() > 2
            && (px - self.fawn_path[2].0).abs() + (py - self.fawn_path[2].1).abs() <= 4
        {
            self.fawn_lost_said = true;
            self.msg(quest::FAWN_LOST);
        }
        // the deer meadow empties
        if self.drought >= 0.72 {
            if let Some(m) = self
                .sites
                .iter()
                .find(|s| s.kind == SiteKind::Meadow)
                .copied()
            {
                let far = (px - m.x).abs() + (py - m.y).abs() > 24;
                let done = self.maps[MapId::Wild.idx()].get(m.x - 2, m.y) == Tile::Bones
                    || self.maps[MapId::Wild.idx()].get(m.x + 1, m.y + 1) == Tile::Bones;
                if far && !done {
                    for (dx, dy) in [(-2, 0), (1, 1), (3, -1)] {
                        let t = self.map().get(m.x + dx, m.y + dy);
                        if matches!(t, Tile::Meadow | Tile::Flowers | Tile::DryBed) {
                            self.set_tile(m.x + dx, m.y + dy, Tile::Bones);
                        }
                    }
                }
            }
        }
        // the pale fawn goes where the water is
        let want = if self.quest.stage >= stage::THIRST {
            if self.quest.has(Flag::FawnWatered) {
                3
            } else {
                2
            }
        } else if self.drought >= 0.62 {
            2
        } else if self.drought >= 0.34 {
            1
        } else {
            0
        };
        if want != self.fawn_at && want < self.fawn_path.len() {
            self.move_fawn(want);
        }
    }

    /// Move the pale fawn to its next place, when you are not looking.
    fn move_fawn(&mut self, to: usize) {
        let i = match self
            .npcs
            .iter()
            .position(|n| n.id == NpcId::Fawn && n.map == MapId::Wild)
        {
            Some(i) => i,
            None => {
                self.fawn_at = to;
                return;
            }
        };
        let (px, py) = (self.player.x, self.player.y);
        let (fx, fy) = (self.npcs[i].x, self.npcs[i].y);
        let (mut tx, mut ty) = self.fawn_path[to];
        if to == 3 {
            // beside the steps, not on them
            let wi = MapId::Wild.idx();
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1)] {
                let t = self.maps[wi].get(tx + dx, ty + dy);
                if t.walkable() && t != Tile::StairsDown {
                    tx += dx;
                    ty += dy;
                    break;
                }
            }
        }
        let unseen = |x: i32, y: i32| (x - px).abs() + (y - py).abs() > 22;
        if !unseen(fx, fy) || !unseen(tx, ty) {
            return;
        }
        let np = &mut self.npcs[i];
        np.x = tx;
        np.y = ty;
        np.home = (tx, ty);
        np.from = (tx as f32, ty as f32);
        np.move_t = 1.0;
        self.fawn_at = to;
    }

    // -----------------------------------------------------------------------
    // Ambient life
    // -----------------------------------------------------------------------

    pub fn rain(&mut self, dt: f32, k: f32) {
        let (pcx, pcy) = self.player_px();
        let mut acc = 140.0 * k * dt;
        while acc > 0.0 {
            if self.rng.f32() < acc.min(1.0) {
                let l = 0.35 + 0.15 * self.rng.f32();
                let p = Particle {
                    map: self.cur,
                    x: pcx + self.rng.spread(60.0),
                    y: pcy - 30.0 + self.rng.spread(28.0),
                    vx: -18.0,
                    vy: 150.0,
                    life: l,
                    max_life: l,
                    color: rgb(0.55, 0.62, 0.70),
                    emissive: false,
                    gravity: 0.0,
                    drag: 0.0,
                };
                self.push_particle(p);
            }
            acc -= 1.0;
        }
    }

    pub fn update_ambient(&mut self, dt: f32) {
        self.update_wisps(dt);
        let region = self.map().region(self.player.x, self.player.y);
        let (pcx, pcy) = self.player_px();
        let cur = self.cur;
        let day = self.daylight();
        let dry = if self.quest.stage < stage::HEALED {
            self.drought
        } else {
            0.0
        };
        // the heath: the wind, always, from the sea
        let mut vx_wind = 0.0;
        let (rate, col, emissive, vy, life): (f32, Rgb, bool, f32, f32) = match region {
            Region::Heath => {
                vx_wind = 46.0;
                if day > 0.3 {
                    (
                        14.0,
                        rgb(0.80, 0.78, 0.68).lerp(rgb(0.62, 0.52, 0.36), dry),
                        false,
                        2.0,
                        0.5,
                    )
                } else {
                    (10.0, rgb(0.30, 0.32, 0.36), false, 2.0, 0.5)
                }
            }
            // the fen: mist by day, will-o'-wisps by night, dust when dry
            Region::Fen => {
                if dry > 0.5 {
                    (6.0 * dry, rgb(0.40, 0.32, 0.24), false, -1.5, 4.0)
                } else if day > 0.4 {
                    (5.0, rgb(0.62, 0.68, 0.64), false, -0.3, 6.0)
                } else {
                    (2.5, rgb(0.55, 0.95, 0.75), true, -0.8, 3.5)
                }
            }
            Region::Village => (2.0, rgb(0.42, 0.42, 0.40), false, -1.0, 5.0),
            Region::Duskwood => (5.0, rgb(0.40, 0.48, 0.38), false, -1.5, 6.0),
            Region::Hills => (4.0, rgb(0.45, 0.42, 0.40), false, -2.5, 5.0),
            Region::Mere => (3.0, rgb(0.35, 0.45, 0.45), false, -0.8, 6.0),
            Region::Blight => (9.0, rgb(0.42, 0.42, 0.44), false, -4.0, 5.0),
            Region::Barrow => (2.0, rgb(0.40, 0.40, 0.38), false, 0.5, 6.0),
            Region::Nave => (3.0, rgb(0.30, 0.45, 0.48), false, 6.0, 2.0),
            Region::Mine => (3.0, rgb(0.20, 0.16, 0.30), true, -0.5, 3.0),
            Region::Spire => (4.0, rgb(0.05, 0.16, 0.10), true, -2.5, 4.0),
            Region::Deep => (4.0, rgb(0.40, 0.55, 0.62), false, 9.0, 1.5),
            Region::Wild => {
                if day > 0.5 {
                    if self.drought > 0.35 && self.quest.stage < stage::HEALED {
                        (8.0 * self.drought, rgb(0.62, 0.52, 0.36), false, -2.0, 4.0)
                    } else {
                        (3.0, rgb(0.85, 0.82, 0.55), false, -1.2, 5.0)
                    }
                } else {
                    (4.0, rgb(0.55, 0.65, 0.25), true, -0.6, 4.0)
                }
            }
        };
        let mut acc = rate * dt;
        while acc > 0.0 {
            if self.rng.f32() < acc.min(1.0) {
                let l = life * (0.6 + 0.4 * self.rng.f32());
                let p = Particle {
                    map: cur,
                    x: pcx + self.rng.spread(55.0) - vx_wind * 0.4,
                    y: pcy + self.rng.spread(30.0),
                    vx: self.rng.spread(1.5) + vx_wind * (0.7 + 0.6 * self.rng.f32()),
                    vy: vy * (0.6 + 0.8 * self.rng.f32()),
                    life: l,
                    max_life: l,
                    color: col,
                    emissive,
                    gravity: 0.0,
                    drag: 0.0,
                };
                self.push_particle(p);
            }
            acc -= 1.0;
        }
        // Embers rising from the lantern (invisible in daylight).
        if self.player.fuel > 0.0
            && day < 0.6
            && self.rng.f32() < dt * (1.0 + 3.0 * self.fuel_frac())
        {
            let pose = crate::sprites::player_pose(&self.player);
            let (lx, ly) = crate::sprites::lantern_px(&pose);
            let l = 0.5 + 0.5 * self.rng.f32();
            let col = if self.moon_lantern {
                rgb(0.62, 0.72, 0.95)
            } else {
                rgb(0.95, 0.60, 0.28)
            };
            let p = Particle {
                map: cur,
                x: lx,
                y: ly - 1.0,
                vx: self.rng.spread(3.0),
                vy: -6.0 - self.rng.f32() * 5.0,
                life: l,
                max_life: l,
                color: col,
                emissive: true,
                gravity: 0.0,
                drag: 0.5,
            };
            self.push_particle(p);
        }
        // Pale sparks above lit shrines and braziers, embers over campfires.
        let mut sources: Vec<(f32, f32, Rgb)> = Vec::new();
        for s in self.shrines.iter() {
            if s.map == cur
                && s.lit
                && (s.x - self.player.x).abs() < 30
                && (s.y - self.player.y).abs() < 20
            {
                sources.push((
                    (s.x * 4 + 2) as f32,
                    (s.y * 4 - 2) as f32,
                    rgb(0.45, 0.65, 0.80),
                ));
            }
        }
        if cur == MapId::Spire {
            for b in self.braziers.iter().filter(|b| b.lit) {
                sources.push((
                    (b.x * 4 + 2) as f32,
                    (b.y * 4 - 2) as f32,
                    rgb(0.45, 0.65, 0.80),
                ));
            }
        }
        for c in self.campfires.iter() {
            if c.map == cur && (c.x - self.player.x).abs() < 30 && (c.y - self.player.y).abs() < 20
            {
                sources.push(((c.x * 4 + 2) as f32, (c.y * 4) as f32, rgb(1.0, 0.55, 0.22)));
            }
        }
        for (sx, sy, col) in sources {
            if self.rng.f32() < dt * 2.0 {
                let l = 0.8 + 0.6 * self.rng.f32();
                let p = Particle {
                    map: cur,
                    x: sx + self.rng.spread(1.0),
                    y: sy,
                    vx: self.rng.spread(2.0),
                    vy: -5.0 - self.rng.f32() * 4.0,
                    life: l,
                    max_life: l,
                    color: col,
                    emissive: true,
                    gravity: 0.0,
                    drag: 0.3,
                };
                self.push_particle(p);
            }
        }
        // Gasping fish in the shrinking lakes.
        if cur == MapId::Wild && (0.2..0.85).contains(&self.drought) && self.rng.f32() < dt * 1.5 {
            let (px, py) = (self.player.x, self.player.y);
            for _ in 0..12 {
                let x = px + self.rng.range(-12, 13);
                let y = py + self.rng.range(-7, 8);
                if self.map().get(x, y) == Tile::Lake {
                    let wx = (x * 4) as f32 + self.rng.f32() * 4.0;
                    let wy = (y * 4) as f32 + self.rng.f32() * 4.0;
                    self.burst(wx, wy, 3, rgb(0.70, 0.75, 0.80), false, 6.0, 0.35);
                    break;
                }
            }
        }
    }

    fn update_wisps(&mut self, dt: f32) {
        let region = self.map().region(self.player.x, self.player.y);
        let f = self.fuel_frac();
        let want = if region.haunted() && self.cur == MapId::Over {
            6 + (5.0 * (1.0 - f)) as usize
        } else {
            0
        };
        let (pcx, pcy) = self.player_px();
        while self.wisps.len() < want {
            let a = self.rng.f32() * TAU;
            let d = 50.0 + self.rng.f32() * 30.0;
            let seed = self.rng.next_u64() as u32;
            let r = 7.0 + self.rng.f32() * 7.0;
            self.wisps.push(Wisp {
                x: pcx + a.cos() * d,
                y: pcy + a.sin() * d * 0.6,
                vx: 0.0,
                vy: 0.0,
                r,
                seed,
            });
        }
        if self.wisps.len() > want {
            self.wisps.truncate(want);
        }
        let lr = self.lantern_radius();
        let t = self.time;
        let mut far = Vec::new();
        for (i, w) in self.wisps.iter_mut().enumerate() {
            let ang = value_noise((w.seed % 997) as f32 * 0.37, t * 0.15, 900) * TAU * 2.0;
            let mut ax = ang.cos() * 7.0;
            let mut ay = ang.sin() * 5.0;
            let dx = pcx - w.x;
            let dy = pcy - w.y;
            let d = (dx * dx + dy * dy).sqrt().max(0.1);
            if d < lr * 1.05 {
                let k = 32.0 * (0.25 + f);
                ax -= dx / d * k;
                ay -= dy / d * k;
            } else {
                let k = 2.0 + 12.0 * (1.0 - f);
                ax += dx / d * k;
                ay += dy / d * k;
            }
            let s = (dt * 1.5).min(1.0);
            w.vx += (ax - w.vx) * s;
            w.vy += (ay - w.vy) * s;
            w.x += w.vx * dt;
            w.y += w.vy * dt;
            if d > 130.0 {
                far.push(i);
            }
        }
        for i in far {
            let a = self.rng.f32() * TAU;
            let d = 55.0 + self.rng.f32() * 25.0;
            self.wisps[i].x = pcx + a.cos() * d;
            self.wisps[i].y = pcy + a.sin() * d * 0.6;
            self.wisps[i].vx = 0.0;
            self.wisps[i].vy = 0.0;
        }
    }
}
