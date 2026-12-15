//! Movement and everything you can walk into: people, creatures, shrines,
//! braziers, doors, cracked walls, ore, loose earth, chests, stones that
//! talk, the temple, campfires, water to drink and to fish in, the urns of
//! the Wellspring. Also the pack: herbs, food, oil, the flask, the
//! waterskin, the bow and building fires.

use crate::audio::{Matter, Sfx, Stuff};
use crate::engine::rgb;
use crate::entities::*;
use crate::game::{Fishing, Game, Mode, BRAZIER_COST};
use crate::hear;
use crate::quest::{
    self, stage, Effect, Egg, Flag, Item, NpcId, Portrait, Script, EPITAPHS, PAGE_TEXTS,
    SAVE_GRAVE, TEMPLE_LINES,
};
use crate::sites::SiteKind;
use crate::world::{MapId, Region, Tile};

impl Game {
    pub fn lunge(&mut self, dx: i32, dy: i32) {
        self.player.lunge = LUNGE_TIME;
        self.player.lunge_dir = (dx as f32, dy as f32);
    }

    pub fn try_move(&mut self, dx: i32, dy: i32) {
        self.player.facing = Dir::from_delta(dx, dy);
        let tx = self.player.x + dx;
        let ty = self.player.y + dy;
        if self.interact_at(tx, ty, dx, dy) {
            return;
        }
        let tile = self.map().get(tx, ty);
        if tile.walkable() {
            // a faint puff of dust where the foot leaves the ground: the eye
            // follows movement even where the figure itself is hard to see
            let (fx, fy) = self.player_px();
            let dust = if tile.is_water() || tile == Tile::Ford {
                rgb(0.50, 0.58, 0.66)
            } else {
                rgb(0.40, 0.37, 0.32)
            };
            self.burst(fx, fy - 0.5, 2, dust, false, 5.0, 0.3);
            self.player.from = self.player.base_pos();
            self.player.x = tx;
            self.player.y = ty;
            self.player.move_t = 0.0;
            self.dist_dirty = true;
            self.sound(Sfx::Step(hear::surface(tile)));
            self.on_enter_tile();
        } else {
            self.bump_flavor(tile, tx, ty);
        }
    }

    /// Space: a quick step back, away from what you face (Shift+arrow: in
    /// that direction). Up to two tiles, and for a moment nothing can touch
    /// you. Then you need a breath before the next.
    pub fn dodge(&mut self, dx: i32, dy: i32) {
        if self.dodge_cd > 0.0 {
            return;
        }
        let (dx, dy) = if (dx, dy) == (0, 0) {
            let (fx, fy) = self.player.facing.delta();
            (-fx, -fy)
        } else {
            (dx, dy)
        };
        let cur = self.cur;
        let free = |g: &Game, x: i32, y: i32| {
            g.map().get(x, y).walkable()
                && !g.npcs.iter().any(|n| n.map == cur && n.x == x && n.y == y)
                && !g
                    .creatures
                    .iter()
                    .any(|c| c.alive && !c.hidden && c.map == cur && c.x == x && c.y == y)
        };
        let (x0, y0) = (self.player.x, self.player.y);
        if !free(self, x0 + dx, y0 + dy) {
            self.dodge_cd = 0.2;
            return;
        }
        let start = self.player.base_pos();
        let (px, py) = self.player_px();
        self.dodge_cd = 0.75;
        self.sound(Sfx::Dodge);
        self.player.invuln = self.player.invuln.max(0.32);
        self.fishing = None;
        for _ in 0..2 {
            let (nx, ny) = (self.player.x + dx, self.player.y + dy);
            if !free(self, nx, ny) {
                break;
            }
            self.player.x = nx;
            self.player.y = ny;
            self.player.from = start;
            self.player.move_t = 0.0;
            self.dist_dirty = true;
            self.on_enter_tile();
            if self.cur != cur || self.mode != Mode::Playing {
                return;
            }
            let t = self.map().get(nx, ny);
            if matches!(t, Tile::StairsDown | Tile::StairsUp | Tile::SpireOpen) {
                break;
            }
        }
        self.player.queued = None;
        self.burst(px, py, 6, rgb(0.42, 0.40, 0.36), false, 10.0, 0.35);
    }

    pub fn interact_facing(&mut self) {
        let (dx, dy) = self.player.facing.delta();
        let (tx, ty) = (self.player.x + dx, self.player.y + dy);
        let t = self.map().get(tx, ty);
        if t.is_water() && self.inv.has(Item::FishingRod) {
            self.start_fishing(tx, ty);
            return;
        }
        if !self.interact_at(tx, ty, dx, dy) {
            self.bump_cd = 0.0;
            self.bump_flavor(t, tx, ty);
        }
    }

    /// Talk, strike, pray, light, open, dig, read... Returns true if
    /// something was there.
    pub fn interact_at(&mut self, tx: i32, ty: i32, dx: i32, dy: i32) -> bool {
        let cur = self.cur;
        if let Some(i) = self
            .npcs
            .iter()
            .position(|n| n.map == cur && n.x == tx && n.y == ty)
        {
            if self.talk_cd > 0.0 {
                return true;
            }
            self.lunge(dx, dy);
            let id = self.npcs[i].id;
            let s = self.ctx_script(id);
            if id == NpcId::Soot {
                self.soot_pets += 1;
            }
            self.start_dialogue(s);
            return true;
        }
        if let Some(i) = self
            .creatures
            .iter()
            .position(|c| c.alive && !c.hidden && c.map == cur && c.x == tx && c.y == ty)
        {
            self.attack_creature(i, dx, dy, false);
            return true;
        }
        let tile = self.map().get(tx, ty);
        match tile {
            Tile::Pit if cur == MapId::Spire => {
                self.attack_boss(dx, dy);
                true
            }
            Tile::Pool if self.nhal.awake && !self.nhal.dead => {
                self.attack_nhal(dx, dy);
                true
            }
            Tile::BindingUrn => {
                self.hit_urn(tx, ty, dx, dy);
                true
            }
            t if t.is_fresh() && !t.walkable() && matches!(cur, MapId::Wild | MapId::Deep) => {
                self.drink_at(t);
                true
            }
            Tile::Ocean if cur == MapId::Wild => {
                if self.bump_cd <= 0.0 {
                    self.msg("Salt water. It would only make you thirstier.");
                    self.bump_cd = 1.2;
                }
                true
            }
            Tile::Shrine => {
                self.lunge(dx, dy);
                self.pray(tx, ty);
                true
            }
            Tile::Brazier => {
                self.lunge(dx, dy);
                self.light_brazier(tx, ty);
                true
            }
            Tile::SpireGate => {
                self.lunge(dx, dy);
                self.try_gate();
                true
            }
            Tile::CryptDoor => {
                self.lunge(dx, dy);
                if self.inv.has(Item::BarrowKey) {
                    self.set_tile(tx, ty, Tile::StairsDown);
                    self.quest.set(Flag::BarrowOpen);
                    self.sound(Sfx::Lock);
                    self.msg("The key turns. Cold air breathes out of the Barrow.");
                } else {
                    self.sound(Sfx::Bump(Matter::Metal));
                    self.msg(
                        "An iron door, locked. Tobin the gravedigger keeps the key to the Barrow.",
                    );
                }
                true
            }
            Tile::Boards | Tile::CrackedWall | Tile::OreVein => {
                self.hit_breakable(tx, ty, tile, dx, dy);
                true
            }
            Tile::DigSpot => {
                self.lunge(dx, dy);
                self.dig(tx, ty);
                true
            }
            Tile::Chest => {
                self.lunge(dx, dy);
                self.open_chest(tx, ty);
                true
            }
            Tile::LoreStone | Tile::Lectern | Tile::Stump => {
                self.read_lore(tx, ty);
                true
            }
            Tile::Monolith
                if cur == MapId::Wild
                    && self
                        .lore
                        .iter()
                        .any(|l| l.map == cur && l.x == tx && l.y == ty) =>
            {
                self.read_lore(tx, ty);
                true
            }
            Tile::Bell if cur == MapId::Wild => {
                self.lunge(dx, dy);
                self.ring_lowfold_bell();
                true
            }
            Tile::Well if cur == MapId::Wild => {
                if self.bump_cd <= 0.0 {
                    self.msg(quest::LOWFOLD_WELL);
                    self.bump_cd = 1.5;
                }
                true
            }
            Tile::Table => {
                if self.talk_cd <= 0.0 {
                    if self.quest.eggs.contains(&Egg::TableForTwo) {
                        if self.bump_cd <= 0.0 {
                            self.msg(quest::TABLE_AGAIN);
                            self.bump_cd = 1.5;
                        }
                    } else {
                        let s = Script::new(
                            "A table set for two",
                            Portrait::Stone,
                            &quest::TABLE_LINES,
                            vec![Effect::Egg(Egg::TableForTwo)],
                        );
                        self.start_dialogue(s);
                    }
                }
                true
            }
            Tile::Monolith if cur == MapId::Over && (tx, ty) == self.clock_stone => {
                let secs = self.play_time as u32;
                let s = Script::text(
                    "A standing stone",
                    Portrait::Stone,
                    vec![format!(
                        "Carved letters shift on the stone as you watch. They read {:02}:{:02}:{:02}. That is exactly how long you have been in the vale. The stone should not know that.",
                        secs / 3600,
                        (secs / 60) % 60,
                        secs % 60
                    )],
                    vec![Effect::Egg(Egg::ClockStone)],
                );
                self.start_dialogue(s);
                true
            }
            Tile::TempleDoor => {
                self.lunge(dx, dy);
                let n = self.inv.count(Item::Sunstone);
                if n >= 5 {
                    self.sound(Sfx::Door);
                    self.set_tile(tx, ty, Tile::TempleFloor);
                    self.quest.set(Flag::TempleOpen);
                    self.msg("The five sunstones grow warm. The temple door sighs open.");
                } else {
                    self.msg(format!(
                        "The temple door is sealed. Five hollows in the stone wait for something warm. ({}/5)",
                        n
                    ));
                }
                true
            }
            Tile::Altar => {
                self.lunge(dx, dy);
                if self.inv.count(Item::Sunstone) >= 5 && !self.quest.has(Flag::DawnSeen) {
                    self.inv.take(Item::Sunstone, 5);
                    let s = Script::new(
                        "THE DAWN TEMPLE",
                        Portrait::Sun,
                        &TEMPLE_LINES,
                        vec![
                            Effect::Set(Flag::DawnSeen),
                            Effect::MaxHp(2),
                            Effect::MaxFuel(20.0),
                            Effect::Msg("The morning is yours. Walk wherever you like.".into()),
                        ],
                    );
                    self.start_dialogue(s);
                } else if self.quest.has(Flag::DawnSeen) {
                    self.msg("The altar is warm, and empty, and content.");
                } else {
                    self.msg("A cold altar with five round hollows.");
                }
                true
            }
            Tile::Campfire => {
                self.lunge(dx, dy);
                self.use_campfire();
                true
            }
            Tile::MothStatue => {
                if self.inv.has(Item::MothCharm) {
                    self.msg("The stone moths on the statue unfold their wings, and bow to the charm you carry.");
                    self.find_egg(Egg::MothStatue);
                } else {
                    self.msg("A statue of a moth. Its wings are folded, as if waiting for someone it knows.");
                }
                true
            }
            Tile::Well => {
                self.well_knocks += 1;
                self.sound(Sfx::Bump(Matter::Stone));
                if self.well_knocks >= 5 && !self.quest.eggs.contains(&Egg::WellVoice) {
                    self.msg(
                        "From far below, a voice: STOP KNOCKING. SOME OF US ARE TRYING TO SLEEP.",
                    );
                    self.find_egg(Egg::WellVoice);
                } else if self.well_knocks == 10 {
                    self.msg("The voice again, wet and far away: ...when the light comes back... I will be so thirsty...");
                } else {
                    self.msg("The well is dry. Something far down glints, then blinks.");
                }
                true
            }
            Tile::BerryBush => {
                self.lunge(dx, dy);
                self.inv.add(Item::Berries, 2);
                self.sound(Sfx::Bump(Matter::Leaves));
                self.sound(Sfx::Pickup(Stuff::Soft));
                self.set_tile(tx, ty, Tile::BerryBushPicked);
                self.regrow.push(Regrow {
                    map: cur,
                    x: tx,
                    y: ty,
                    t: 150.0,
                    tile: Tile::BerryBush,
                });
                self.msg("You pick a handful of berries.");
                true
            }
            _ => false,
        }
    }

    pub fn bump_flavor(&mut self, tile: Tile, tx: i32, ty: i32) {
        if self.bump_cd > 0.0 {
            return;
        }
        if let Some(m) = hear::matter(tile) {
            self.sound(Sfx::Bump(m));
        }
        if tile == Tile::Grave && self.cur == MapId::Over && (tx, ty) == self.save_grave {
            self.msg(SAVE_GRAVE);
            self.find_egg(Egg::SaveGrave);
            self.bump_cd = 1.2;
            return;
        }
        let text: Option<&str> = match tile {
            Tile::Grave if self.cur == MapId::Wild => {
                let k =
                    ((tx * 7 + ty * 13).unsigned_abs() as usize) % quest::LOWFOLD_EPITAPHS.len();
                Some(quest::LOWFOLD_EPITAPHS[k])
            }
            Tile::Grave => {
                let k = ((tx * 7 + ty * 13).unsigned_abs() as usize) % EPITAPHS.len();
                Some(EPITAPHS[k])
            }
            Tile::Woodpile => {
                Some("Split wood, stacked to dry. Somebody meant to come back for it.")
            }
            Tile::Boulder => Some("A boulder, rounded by a thousand years of wind. It is warm on the side the sun found."),
            Tile::Cairn => Some("A cairn, a stone for every traveller the wind took. You add one. It seems only fair."),
            Tile::Thorn => Some("A hawthorn, bent flat by the wind. It has grown that way so long it has forgotten how to stand up."),
            Tile::Snag => Some("A drowned tree, black and soft as cake. It has been dead longer than you have been alive."),
            Tile::Pew if self.cur == MapId::Wild => {
                Some("A worn pew. The wood is polished where hands have rested.")
            }
            Tile::Banner => Some("A faded banner. Its sigil is a closed eye."),
            Tile::Door => Some("The door is barred from the inside."),
            Tile::Window => Some("Dark inside. Someone is sitting very still."),
            Tile::LitWindow => Some("A cold candle burns behind the glass."),
            Tile::Water => Some("The black water does not reflect your light."),
            Tile::Ocean => Some("The sea goes on, grey and patient, past the edge of anything."),
            Tile::Lake => {
                Some("Clear water. Walk into it to drink. With a rod you could fish here (E).")
            }
            Tile::DryBed => None,
            Tile::Pool => Some("The last pool in the world. It is very still."),
            Tile::Monolith => Some("A standing stone. The carvings hurt to look at."),
            Tile::Chasm => Some("The ground ends. Below there is only more night."),
            Tile::SpireWall if self.cur == MapId::Over => {
                Some("The stone is warm, and very faintly, it pulses.")
            }
            Tile::Pillar => Some("The pillar is slick, as if it sweats."),
            Tile::Anvil => Some("Garrick's anvil. Cold, but not dead."),
            Tile::Coffin => {
                Some("A stone coffin. The lid is slightly open. You decide not to check.")
            }
            Tile::Bell => {
                Some("A drowned bell, green with age. Without its clapper it can only hum.")
            }
            Tile::Crystal => Some("A crystal of fallen starlight, humming to itself."),
            Tile::Mountain | Tile::Snow => Some("Too steep to climb."),
            Tile::DugHole => None,
            _ => None,
        };
        if let Some(t) = text {
            self.msg(t);
            self.bump_cd = 1.2;
        }
    }

    pub fn on_enter_tile(&mut self) {
        let (x, y, cur) = (self.player.x, self.player.y, self.cur);
        let mut found = Vec::new();
        for (i, it) in self.items.iter().enumerate() {
            if !it.taken && it.map == cur && it.x == x && it.y == y {
                found.push(i);
            }
        }
        for i in found {
            self.pickup(i);
        }
        let tile = self.map().get(x, y);
        match tile {
            Tile::Mushroom => {
                self.inv.add(Item::Nightcap, 1);
                self.set_tile(x, y, Tile::Dirt);
                let n = self.inv.count(Item::Nightcap);
                self.msg(format!("You pick a glowing nightcap. ({})", n));
            }
            Tile::BrownCap | Tile::GhostCap => {
                let item = if tile == Tile::BrownCap {
                    Item::BrownCap
                } else {
                    Item::GhostCap
                };
                self.inv.add(item, 1);
                self.set_tile(x, y, Tile::ForestFloor);
                self.regrow.push(Regrow {
                    map: cur,
                    x,
                    y,
                    t: 220.0,
                    tile,
                });
                self.msg(format!("You pick a {}.", item.name().to_lowercase()));
            }
            Tile::StairsDown | Tile::StairsUp | Tile::SpireOpen => {
                if self.take_portal(x, y) {
                    return;
                }
            }
            Tile::Ford if cur == MapId::Wild && self.player.water < 95.0 => {
                self.drink_at(Tile::Ford);
            }
            _ => {}
        }
        if cur == MapId::Deep && !self.nhal.awake && !self.nhal.dead {
            let (bx, by) = self.nhal.center;
            if (x - bx).pow(2) + (y - by).pow(2) <= 42 {
                self.nhal.awake = true;
                self.nhal.tide_t = 3.5;
                self.shake = 0.5;
                self.start_dialogue(quest::nhal_wake_script());
            }
        }
        if cur == MapId::Wild {
            self.enter_site_tile(x, y);
        }
        if cur == MapId::Over && (x, y) == self.worlds_end {
            self.msg("There is nothing here. You checked anyway. Respect.");
            self.find_egg(Egg::WorldsEnd);
        }
        if cur == MapId::Spire && self.quest.stage == stage::IN_SPIRE && !self.boss.awake {
            let (bx, by) = self.boss.center;
            if (x - bx).pow(2) + (y - by).pow(2) <= 49 {
                self.wake_boss();
            }
        }
        let r = self.map().region(x, y);
        if r != self.last_region {
            self.last_region = r;
            let dry = self.drought > 0.45 && self.quest.stage < stage::HEALED;
            let s = match r {
                Region::Fen if dry => "The Fen, or what is left of it. The peat has cracked into a thousand black plates. Nothing croaks.",
                Region::Heath if dry => "The Windward Heath. The wind is hot now, and it carries dust instead of rain.",
                _ => r.arrival(),
            };
            self.msg(s);
        }
    }

    fn take_portal(&mut self, x: i32, y: i32) -> bool {
        let cur = self.cur;
        let p = match self
            .portals
            .iter()
            .find(|p| p.from == cur && p.fx == x && p.fy == y)
        {
            Some(p) => (p.to, p.tx, p.ty),
            None => return false,
        };
        self.cur = p.0;
        self.player.teleport(p.1, p.2);
        self.player.facing = if matches!(p.0, MapId::Over | MapId::Wild) {
            Dir::Down
        } else {
            Dir::Up
        };
        self.snap_camera();
        self.wisps.clear();
        self.marks.clear();
        self.arrows.clear();
        self.dist_dirty = true;
        let r = self.map().region(p.1, p.2);
        self.last_region = r;
        self.msg(r.arrival());
        self.sound(Sfx::Portal);
        true
    }

    pub fn pickup(&mut self, i: usize) {
        self.items[i].taken = true;
        let item = self.items[i].item;
        let n = self.items[i].n.max(1);
        self.inv.add(item, n);
        self.sound(hear::item_sound(item));
        let (px, py) = self.player_px();
        match item {
            Item::FlameShard => {
                self.quest.shards_found += 1;
                self.msg(format!(
                    "You lift a Flame Shard. Cold as starlight. ({}/3)",
                    self.quest.shards_found
                ));
                self.burst(px, py - 4.0, 18, rgb(0.6, 0.8, 1.0), true, 20.0, 0.9);
                if self.quest.shards_found >= 3 {
                    self.apply(Effect::Stage(stage::TO_SPIRE));
                }
            }
            Item::Locket => {
                self.msg(
                    "Among the bones: a tarnished silver locket. A small eye is carved on its lid.",
                );
            }
            Item::SpareWick => {
                self.msg(quest::DEV_NOTE);
                self.find_egg(Egg::DevRoom);
                self.apply(Effect::MaxFuel(10.0));
            }
            Item::MoonGlass => {
                self.msg("Pale glass, cold as the moon. You fit it into your lantern.");
                self.apply(Effect::MaxFuel(30.0));
            }
            Item::WoodenDuck => {
                self.msg(
                    "A little wooden duck, bobbing at the edge of the black water. It squeaks.",
                );
                self.find_egg(Egg::WoodenDuck);
            }
            Item::Bottle => {
                self.msg(Item::Bottle.desc());
                self.find_egg(Egg::Bottle);
            }
            Item::Sunstone => {
                self.stats.sunstones += 1;
                self.msg(format!(
                    "A sunstone, warm as a held hand. ({}/5)",
                    self.inv.count(Item::Sunstone)
                ));
                self.burst(px, py - 4.0, 18, rgb(1.0, 0.85, 0.5), true, 16.0, 1.0);
            }
            Item::Arrow => {
                if n > 1 {
                    self.msg(format!("You pick up {} arrows.", n))
                } else {
                    self.msg("You pick up an arrow.")
                }
            }
            Item::JournalPage => {
                let k = self.inv.count(Item::JournalPage) as usize;
                let text = PAGE_TEXTS[(k.max(1) - 1).min(PAGE_TEXTS.len() - 1)];
                self.msg(format!("A journal page, in a shaking hand. ({}/3)", k));
                let s = Script::text(
                    "A journal page",
                    Portrait::Pilgrim,
                    vec![text.to_string()],
                    vec![],
                );
                self.start_dialogue(s);
            }
            Item::MerePearl => {
                self.msg("The Mother of the Mere's black pearl, washed up among the stones. It is wet, and it stays wet.");
                if self.quest.side(quest::Side::Pearl) != quest::SideState::Done {
                    self.apply(Effect::Finish(quest::Side::Pearl));
                }
            }
            Item::Waterskin => {
                self.skin_sips = 3;
                self.msg("A full waterskin. Drink from it with T. It refills when you drink at fresh water.");
            }
            Item::GraveCoin => self.msg(format!(
                "A grave coin with an eye on both sides. ({})",
                self.inv.count(Item::GraveCoin)
            )),
            Item::TobinsLedger => self.msg("A brown ledger full of names. Tobin's handwriting."),
            Item::BellClapper => self.msg("The bell's iron clapper. It hums against your palm."),
            Item::SilverHairpin => {
                self.msg("A silver hairpin with a tiny carved eye, lying in the dust.")
            }
            Item::Starglass => {
                self.msg("Maren's starglass, a little brass telescope, cold with dew.")
            }
            other => {
                let s = if n > 1 {
                    format!("You find {} x{}.", other.name(), n)
                } else {
                    format!("You find {}.", other.name())
                };
                self.msg(s);
            }
        }
    }

    pub fn pray(&mut self, tx: i32, ty: i32) {
        let cur = self.cur;
        let si = match self
            .shrines
            .iter()
            .position(|s| s.map == cur && s.x == tx && s.y == ty)
        {
            Some(i) => i,
            None => return,
        };
        let name = self.shrines[si].name;
        let wx = (tx * 4 + 2) as f32;
        let wy = (ty * 4) as f32;
        if self.shrines[si].mimic {
            // It was never a shrine.
            self.shrines[si].mimic = false;
            self.shrines[si].map = MapId::Wild; // gone from this world
            self.set_tile(tx, ty, Tile::Dirt);
            let seed = self.rng.next_u64() as u32;
            let mut c = Creature::new(Kind::Mimic, cur, tx, ty, seed, self.dp.enemy_hp);
            c.alert = true;
            self.creatures.push(c);
            self.shake = 0.5;
            self.sound(Sfx::Roar);
            self.msg("The shrine opens a mouth full of teeth.");
            self.find_egg(Egg::MimicShrine);
            return;
        }
        if self.shrines[si].lit {
            self.sound(Sfx::Pray);
            self.refill_at();
            if matches!(cur, MapId::Wild | MapId::Deep) {
                self.player.water = 100.0;
                if self.inv.has(Item::Waterskin) {
                    self.skin_sips = 3;
                }
                self.msg(format!(
                    "You kneel at the {}. Its basin holds a little rain. You drink, and the lantern drinks too.",
                    name
                ));
            } else {
                self.msg(format!(
                    "You kneel at the {}. The lantern drinks. You rest.",
                    name
                ));
            }
            self.burst(wx, wy, 14, rgb(0.5, 0.7, 0.85), true, 12.0, 1.2);
        } else if self.inv.take(Item::LanternOil, 1) {
            self.shrines[si].lit = true;
            self.sound(Sfx::ShrineLight);
            self.refill_at();
            self.msg(format!(
                "You pour oil over the {}. A pale flame remembers itself.",
                name
            ));
            self.burst(wx, wy, 24, rgb(0.5, 0.7, 0.85), true, 18.0, 1.4);
        } else {
            self.msg(format!(
                "The {} is cold. It needs shrine oil to remember the flame.",
                name
            ));
            self.sound(Sfx::Fizzle);
        }
    }

    fn refill_at(&mut self) {
        let target = self.player.max_fuel * self.dp.refill;
        self.player.fuel = self.player.fuel.max(target);
        if self.dp.shrine_heal <= 0 {
            self.player.hp = self.player.max_hp;
        } else {
            self.player.hp = (self.player.hp + self.dp.shrine_heal).min(self.player.max_hp);
        }
        self.fuel_warn = 0;
        if self.inv.has(Item::WoodsmanFlask) && !self.flask_full {
            self.flask_full = true;
            self.msg("You fill the woodsman's flask from the shrine.");
        }
    }

    fn light_brazier(&mut self, tx: i32, ty: i32) {
        let bi = match self.braziers.iter().position(|b| b.x == tx && b.y == ty) {
            Some(i) => i,
            None => return,
        };
        if self.braziers[bi].lit {
            self.msg("The brazier burns pale. The pit shrinks from it.");
            return;
        }
        if !self.boss.awake {
            self.msg("A cold brazier of black iron.");
            return;
        }
        if self.player.fuel < BRAZIER_COST {
            self.msg("Your lantern is too weak to share its flame.");
            self.sound(Sfx::Fizzle);
            return;
        }
        self.player.fuel -= BRAZIER_COST;
        self.braziers[bi].lit = true;
        self.sound(Sfx::Brazier);
        let wx = (tx * 4 + 2) as f32;
        let wy = (ty * 4) as f32;
        self.burst(wx, wy, 16, rgb(0.55, 0.72, 0.85), true, 16.0, 0.9);
        if self.braziers.iter().all(|b| b.lit) {
            self.msg("Four pale fires. Ysh shudders, and its eye begins to open.");
            self.sound(Sfx::EyeOpen);
            self.boss.inhale_t = 9.0;
        } else {
            let left = self.braziers.iter().filter(|b| !b.lit).count();
            self.msg(format!(
                "The brazier takes your flame. It burns pale. {} remain.",
                left
            ));
        }
    }

    fn try_gate(&mut self) {
        if self.gate_open {
            return;
        }
        if self.inv.count(Item::FlameShard) >= 3 {
            self.inv.take(Item::FlameShard, 3);
            self.gate_open = true;
            let (gx, gy) = self.gate;
            self.maps[MapId::Over.idx()].set(gx, gy, Tile::SpireOpen);
            self.apply(Effect::Stage(stage::IN_SPIRE));
            self.msg("The three shards melt into the seal like frost into a palm. The gate opens.");
            self.sound(Sfx::Door);
            self.shake = 0.5;
            let wx = (gx * 4 + 2) as f32;
            let wy = (gy * 4) as f32;
            self.burst(wx, wy, 26, rgb(0.3, 0.7, 0.5), true, 22.0, 1.2);
            self.dist_dirty = true;
        } else {
            self.msg(format!(
                "A sealed gate of black stone with three cold hollows. Something behind it breathes slowly. ({}/3 shards)",
                self.inv.count(Item::FlameShard)
            ));
        }
    }

    fn wake_boss(&mut self) {
        self.boss.awake = true;
        self.boss.slam_t = 3.5;
        self.boss.spawn_t = 9.0;
        self.boss.inhale_t = 9.0;
        self.shake = 0.6;
        self.sound(Sfx::Roar);
        self.start_dialogue(quest::ysh_intro_script());
    }

    fn hit_breakable(&mut self, tx: i32, ty: i32, tile: Tile, dx: i32, dy: i32) {
        if self.player.atk_cd > 0.0 {
            return;
        }
        if tile == Tile::OreVein && !self.inv.has(Item::RustyPick) {
            if self.bump_cd <= 0.0 {
                self.msg("A vein of glittering star iron. You would need a pick.");
                self.bump_cd = 1.2;
            }
            return;
        }
        self.player.atk_cd = 0.35;
        self.lunge(dx, dy);
        let key = (self.cur, tx, ty);
        let n = match self.hits.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => {
                e.1 += 1;
                e.1
            }
            None => {
                self.hits.push((key, 1));
                1
            }
        };
        let need = if tile == Tile::OreVein { 2 } else { 3 };
        let wx = (tx * 4 + 2) as f32;
        let wy = (ty * 4 + 2) as f32;
        let col = if tile == Tile::OreVein {
            rgb(0.7, 0.75, 0.95)
        } else {
            rgb(0.4, 0.38, 0.35)
        };
        self.burst(wx, wy, 6, col, tile == Tile::OreVein, 12.0, 0.4);
        self.sound(match tile {
            Tile::OreVein => Sfx::Mine,
            Tile::Boards => Sfx::Strike(Matter::Wood),
            _ => Sfx::Strike(Matter::Stone),
        });
        if n < need {
            let s = match tile {
                Tile::Boards => "The rotten boards creak.",
                Tile::CrackedWall => "The cracked wall shifts. It sounds hollow behind.",
                _ => "Sparks fly from the vein.",
            };
            self.msg(s);
            return;
        }
        self.shake = 0.25;
        self.sound(Sfx::Crumble);
        match tile {
            Tile::Boards => {
                self.set_tile(tx, ty, Tile::StairsDown);
                self.quest.set(Flag::MineOpen);
                self.msg("The boards give way. A shaft leads down into the Starfall Mine.");
            }
            Tile::CrackedWall => {
                let floor = self.dungeon_floor();
                self.set_tile(tx, ty, floor);
                self.msg("The wall crumbles. There was a room behind it all along.");
            }
            _ => {
                let floor = self.dungeon_floor();
                self.set_tile(tx, ty, floor);
                self.inv.add(Item::StarIron, 1);
                self.msg(format!(
                    "A chunk of star iron breaks free. ({})",
                    self.inv.count(Item::StarIron)
                ));
            }
        }
        self.burst(wx, wy, 14, col, false, 16.0, 0.8);
    }

    fn dungeon_floor(&self) -> Tile {
        match self.cur {
            MapId::Barrow => Tile::CryptFloor,
            MapId::Nave => Tile::NaveFloor,
            MapId::Mine => Tile::MineFloor,
            MapId::Spire => Tile::SpireFloor,
            MapId::Wild => Tile::Stone,
            MapId::Deep => Tile::DeepFloor,
            MapId::Over => Tile::Dirt,
        }
    }

    fn dig(&mut self, tx: i32, ty: i32) {
        if !self.inv.has(Item::Shovel) {
            self.msg(
                "The earth here is loose, as if something was buried. You would need a shovel.",
            );
            return;
        }
        let cur = self.cur;
        let di = match self
            .digs
            .iter()
            .position(|d| d.map == cur && d.x == tx && d.y == ty && !d.dug)
        {
            Some(i) => i,
            None => return,
        };
        self.digs[di].dug = true;
        self.sound(Sfx::Dig);
        let loot = self.digs[di].loot.clone();
        if let Some((it, _)) = loot.first() {
            // the spade strikes it, then you lift it out
            self.sound_in(hear::item_sound(*it), 0.75);
        }
        self.set_tile(tx, ty, Tile::DugHole);
        let mut names = Vec::new();
        for (it, n) in loot {
            self.inv.add(it, n);
            let name = crate::lang::tr(self.lang, it.name());
            names.push(if n > 1 {
                format!("{} x{}", name, n)
            } else {
                name
            });
        }
        self.msg(format!("You dig. Buried here: {}.", names.join(", ")));
        let wx = (tx * 4 + 2) as f32;
        let wy = (ty * 4 + 2) as f32;
        self.burst(wx, wy, 10, rgb(0.3, 0.25, 0.2), false, 14.0, 0.6);
    }

    fn open_chest(&mut self, tx: i32, ty: i32) {
        let cur = self.cur;
        let ci = match self
            .chests
            .iter()
            .position(|c| c.map == cur && c.x == tx && c.y == ty && !c.opened)
        {
            Some(i) => i,
            None => return,
        };
        self.chests[ci].opened = true;
        self.sound(Sfx::Chest);
        let loot = self.chests[ci].loot.clone();
        if let Some((it, _)) = loot.first() {
            self.sound_in(hear::item_sound(*it), 1.0);
        }
        self.set_tile(tx, ty, Tile::ChestOpen);
        let mut names = Vec::new();
        for (it, n) in loot {
            self.inv.add(it, n);
            let name = crate::lang::tr(self.lang, it.name());
            names.push(if n > 1 {
                format!("{} x{}", name, n)
            } else {
                name
            });
        }
        self.msg(format!("The chest creaks open: {}.", names.join(", ")));
    }

    fn read_lore(&mut self, tx: i32, ty: i32) {
        if self.talk_cd > 0.0 {
            return;
        }
        let cur = self.cur;
        let text = match self
            .lore
            .iter()
            .find(|l| l.map == cur && l.x == tx && l.y == ty)
        {
            Some(l) => l.text.clone(),
            None => {
                self.msg("The words are too worn to read.");
                return;
            }
        };
        let tile = self.map().get(tx, ty);
        let lectern = tile == Tile::Lectern;
        // the chapel of small lights, after dark
        if cur == MapId::Wild && text == quest::CHAPEL_DAY && self.daylight() < 0.25 {
            if self.quest.eggs.contains(&Egg::NightMass) {
                self.msg(quest::CHAPEL_AGAIN);
            } else {
                let s = Script::new(
                    "The chapel of small lights",
                    Portrait::Stone,
                    &quest::CHAPEL_NIGHT,
                    vec![Effect::Egg(Egg::NightMass)],
                );
                self.start_dialogue(s);
            }
            return;
        }
        let speaker = match tile {
            Tile::Lectern => "A lectern",
            Tile::Stump => "A chopping stump",
            Tile::Monolith => "A standing stone",
            _ => "An old stone",
        };
        let mut effects = Vec::new();
        if lectern && cur == MapId::Spire {
            effects.push(Effect::Egg(Egg::YshDiary));
        }
        // long texts are split into pages at '|'
        let pages: Vec<String> = text.split('|').map(|p| p.to_string()).collect();
        let s = Script::text(speaker, Portrait::Stone, pages, effects);
        self.start_dialogue(s);
    }

    /// Lowfold's bell, rung once more after two hundred years.
    fn ring_lowfold_bell(&mut self) {
        if self.talk_cd > 0.0 {
            return;
        }
        self.shake = self.shake.max(0.45);
        self.sound(Sfx::Bell);
        let (px, py) = self.player_px();
        self.burst(px, py - 4.0, 10, rgb(0.40, 0.55, 0.45), false, 18.0, 0.8);
        if self.quest.eggs.contains(&Egg::DrownedBell) {
            if self.bump_cd <= 0.0 {
                self.msg("The bell's voice rolls away over the dry land, and nothing answers.");
                self.bump_cd = 1.5;
            }
            return;
        }
        let s = Script::text(
            "Lowfold's bell",
            Portrait::Stone,
            vec![
                quest::LOWFOLD_BELL.to_string(),
                quest::LOWFOLD_BELL_ANSWER.to_string(),
            ],
            vec![Effect::Egg(Egg::DrownedBell)],
        );
        self.start_dialogue(s);
    }

    fn use_campfire(&mut self) {
        let raw_meat = self.inv.count(Item::RawMeat);
        let raw_fish = self.inv.count(Item::RawFish);
        if raw_meat + raw_fish > 0 {
            self.inv.take(Item::RawMeat, raw_meat);
            self.inv.take(Item::RawFish, raw_fish);
            self.inv.add(Item::CookedMeat, raw_meat);
            self.inv.add(Item::CookedFish, raw_fish);
            self.sound(Sfx::Cook);
            self.msg(format!(
                "You cook over the fire: {} meat, {} fish. It smells like a home.",
                raw_meat, raw_fish
            ));
        } else if self.rest_cd <= 0.0 && self.player.hp < self.player.max_hp {
            self.rest_cd = 20.0;
            self.player.hp += 1;
            self.msg("The fire is warm. You rest a moment.");
            self.sound(Sfx::Pray);
        } else {
            self.msg("The fire crackles. Wolves do not like fire.");
        }
    }

    // -----------------------------------------------------------------------
    // The handmade places
    // -----------------------------------------------------------------------

    /// Is it the hour of first light (when the ring of stones wakes)?
    pub fn first_light(&self) -> bool {
        self.cur == MapId::Wild && (self.day_t > 0.93 || self.day_t < 0.06)
    }

    fn enter_site_tile(&mut self, x: i32, y: i32) {
        let here = self
            .sites
            .iter()
            .find(|s| s.x == x && s.y == y)
            .map(|s| s.kind);
        match here {
            Some(SiteKind::Circle) => {
                if self.first_light() && !self.quest.eggs.contains(&Egg::DawnCircle) {
                    // the stones remember the sun, and show where the water
                    // is going
                    let (sx, sy) = self.spring;
                    let wi = MapId::Wild.idx();
                    for yy in sy - 8..=sy + 8 {
                        for xx in sx - 12..=sx + 12 {
                            self.maps[wi].mark_explored(xx, yy);
                        }
                    }
                    self.player.fuel = self.player.max_fuel;
                    let s = Script::new(
                        "The ring of the first morning",
                        Portrait::Sun,
                        &quest::CIRCLE_DAWN,
                        vec![
                            Effect::Egg(Egg::DawnCircle),
                            Effect::Msg("Your lantern is full of first light. (M: the lake the shadows showed you)".into()),
                        ],
                    );
                    self.start_dialogue(s);
                } else if self.bump_cd <= 0.0 {
                    self.msg(quest::CIRCLE_IDLE);
                    self.bump_cd = 2.0;
                }
            }
            Some(SiteKind::Tower) => {
                let line = if self.drought > 0.3 {
                    quest::TOWER_DRY
                } else {
                    quest::TOWER_GREEN
                };
                let wi = MapId::Wild.idx();
                for yy in y - 26..=y + 26 {
                    for xx in x - 44..=x + 44 {
                        let (dx, dy) = ((xx - x) as f32 / 44.0, (yy - y) as f32 / 26.0);
                        if dx * dx + dy * dy <= 1.0 {
                            self.maps[wi].mark_explored(xx, yy);
                        }
                    }
                }
                if self.quest.has(Flag::TowerClimbed) {
                    self.msg(line);
                } else {
                    self.quest.set(Flag::TowerClimbed);
                    let s = Script::text(
                        "The fallen watchtower",
                        Portrait::Stone,
                        vec![
                            "You climb what is left of the stair, until there is no more stair."
                                .to_string(),
                            quest::TOWER_STEP.to_string(),
                            line.to_string(),
                        ],
                        vec![Effect::Msg("The land below is on your map now. (M)".into())],
                    );
                    self.start_dialogue(s);
                }
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // The pack
    // -----------------------------------------------------------------------

    pub fn use_herb(&mut self) {
        if !self.inv.has(Item::Bitterroot) {
            self.msg("You have no bitterroot.");
        } else if self.player.hp >= self.player.max_hp {
            self.msg("You are not hurt. Save it.");
        } else {
            self.inv.take(Item::Bitterroot, 1);
            let heal = self.dp.herb
                + if self.quest.has(Flag::HerbBonus) {
                    1
                } else {
                    0
                };
            self.player.hp = (self.player.hp + heal).min(self.player.max_hp);
            self.msg("You chew the bitterroot. It tastes of earth and old rain.");
            self.sound(Sfx::Herb);
        }
    }

    pub fn eat_best(&mut self) {
        let order = [
            Item::CookedMeat,
            Item::CookedFish,
            Item::Berries,
            Item::BrownCap,
            Item::RawFish,
            Item::RawMeat,
            Item::SickFish,
            Item::GhostCap,
        ];
        match order.iter().find(|i| self.inv.has(**i)) {
            Some(&it) => self.eat(it),
            None => self.msg("You have nothing to eat."),
        }
    }

    pub fn eat(&mut self, it: Item) {
        let food = match it.food() {
            Some(f) => f,
            None => return,
        };
        if !matches!(self.cur, MapId::Wild | MapId::Deep) {
            self.msg("You are not hungry. The dark is all you can taste.");
            return;
        }
        if self.player.food >= 99.0 {
            self.msg("You are full.");
            return;
        }
        self.inv.take(it, 1);
        self.player.food = (self.player.food + food).min(100.0);
        self.sound(Sfx::Eat);
        match it {
            Item::GhostCap => {
                self.player.hp -= 2;
                self.hurt_flash = 1.0;
                self.sound(Sfx::Hurt);
                self.cause = "Ate a ghost cap. The pale ones are not food.".into();
                self.msg("You eat the ghost cap. Everything goes very quiet and very wrong.");
            }
            Item::SickFish => {
                if self.rng.chance(0.55) {
                    self.player.hp -= 1;
                    self.hurt_flash = 0.6;
                    self.cause = "A sick fish from a dying lake.".into();
                    self.msg("You eat the sick fish. You should not have.");
                } else {
                    self.msg("You eat the sick fish. It tastes of mud and of nothing.");
                }
            }
            Item::RawMeat | Item::RawFish => {
                if self.rng.chance(0.3) {
                    self.player.hp -= 1;
                    self.hurt_flash = 0.6;
                    self.cause = "Raw meat, a weak stomach, and bad luck.".into();
                    self.msg("You eat it raw. Your stomach turns.");
                } else {
                    self.msg("You eat it raw. It could have been worse.");
                }
            }
            _ => self.msg(format!("You eat the {}.", it.name().to_lowercase())),
        }
    }

    pub fn use_selected(&mut self) {
        if self.inv.items.is_empty() {
            return;
        }
        let sel = self.inv_sel.min(self.inv.items.len() - 1);
        let item = self.inv.items[sel].0;
        match item {
            Item::Bitterroot => self.use_herb(),
            Item::LanternOil => {
                let (px, py, cur) = (self.player.x, self.player.y, self.cur);
                let found = self.shrines.iter().position(|s| {
                    s.map == cur && !s.lit && (s.x - px).abs() + (s.y - py).abs() == 1
                });
                if let Some(si) = found {
                    let (sx, sy) = (self.shrines[si].x, self.shrines[si].y);
                    self.mode = Mode::Playing;
                    self.pray(sx, sy);
                } else {
                    self.msg("Oil only burns true on a cold shrine. Stand beside one.");
                }
            }
            Item::WoodsmanFlask => {
                if self.flask_full {
                    self.flask_full = false;
                    self.sound(Sfx::ShrineLight);
                    self.player.fuel =
                        (self.player.fuel + self.player.max_fuel * 0.35).min(self.player.max_fuel);
                    self.msg(
                        "You tip the flask into your lantern. The flame stands up straighter.",
                    );
                } else {
                    self.msg("The flask is empty. Fill it at any lit shrine.");
                }
            }
            Item::Waterskin => {
                self.mode = Mode::Playing;
                self.drink_skin();
            }
            Item::Feather => {
                if self.inv.count(Item::Feather) >= 2 {
                    self.inv.take(Item::Feather, 2);
                    self.inv.add(Item::Arrow, 3);
                    self.sound(Sfx::Pickup(Stuff::Wood));
                    self.msg(format!(
                        "You fletch three arrows from two feathers. ({} arrows)",
                        self.inv.count(Item::Arrow)
                    ));
                } else {
                    self.msg("You need two feathers to fletch arrows.");
                }
            }
            it if quest::Weapon::of(it).is_some() => {
                let w = quest::Weapon::of(it).unwrap_or(quest::Weapon::Hands);
                if self.weapon() == w {
                    self.msg(format!("You already hold the {}. {}", w.name(), it.desc()));
                } else {
                    self.wielded = w;
                    self.msg(format!("You take up the {}.", w.name()));
                    self.sound(Sfx::Equip(hear::blade(w)));
                }
            }
            Item::AnimalFat => {
                self.inv.take(Item::AnimalFat, 1);
                self.sound(Sfx::Cook);
                self.player.fuel =
                    (self.player.fuel + self.player.max_fuel * 0.25).min(self.player.max_fuel);
                self.msg("You feed fat to the lantern. It smokes, then burns brighter.");
            }
            it if it.food().is_some() => self.eat(it),
            other => self.msg(other.desc()),
        }
        if !self.inv.items.is_empty() {
            self.inv_sel = self.inv_sel.min(self.inv.items.len() - 1);
        } else {
            self.inv_sel = 0;
        }
    }

    pub fn fire_bow(&mut self) {
        if !self.inv.has(Item::HuntingBow) {
            self.msg("You have no bow. Bram the woodcutter had one, once.");
            return;
        }
        if self.player.bow_cd > 0.0 {
            return;
        }
        if !self.inv.take(Item::Arrow, 1) {
            self.msg("No arrows left.");
            return;
        }
        self.player.bow_cd = 0.45;
        self.sound(Sfx::Bow);
        let (dx, dy) = self.player.facing.delta();
        let (px, py) = self.player_px();
        self.arrows.push(Arrow {
            map: self.cur,
            x: px,
            y: py - 3.0,
            dx,
            dy,
            dist: 0.0,
            tile: (self.player.x, self.player.y),
            alive: true,
        });
        self.lunge(-dx, -dy);
    }

    pub fn build_fire(&mut self) {
        if !self.inv.has(Item::Tinderbox) {
            self.msg("You have nothing to make fire with.");
            return;
        }
        if self.cur != MapId::Wild {
            self.msg("Nothing here would burn for you. Not in this dark.");
            return;
        }
        if self.fire_cd > 0.0 {
            self.msg("Your hands are still raw from the last fire. Give it a moment.");
            return;
        }
        let (dx, dy) = self.player.facing.delta();
        let (tx, ty) = (self.player.x + dx, self.player.y + dy);
        let t = self.map().get(tx, ty);
        let ok = matches!(
            t,
            Tile::Meadow
                | Tile::Flowers
                | Tile::ForestFloor
                | Tile::Sand
                | Tile::Stone
                | Tile::Marsh
                | Tile::DryBed
        );
        let blocked = self
            .items
            .iter()
            .any(|i| !i.taken && i.map == self.cur && i.x == tx && i.y == ty)
            || self
                .creatures
                .iter()
                .any(|c| c.alive && c.map == self.cur && c.x == tx && c.y == ty);
        if !ok || blocked {
            self.msg("You cannot build a fire there.");
            return;
        }
        self.set_tile(tx, ty, Tile::Campfire);
        self.campfires.push(Campfire {
            map: self.cur,
            x: tx,
            y: ty,
            life: 150.0,
        });
        self.fire_cd = 20.0;
        self.sound(Sfx::FireStart);
        self.msg("You strike the flint. A small fire catches. Cook at it with E.");
    }

    fn start_fishing(&mut self, tx: i32, ty: i32) {
        if self.cur != MapId::Wild {
            self.msg("Nothing lives in this water. Nothing you would want to catch.");
            return;
        }
        let d = self.drought;
        if d > 0.92 {
            self.msg("You cast the line. Nothing moves in the warm, still water.");
        }
        // crowded fish bite fast; then they get sick; then there are none
        let crowd = if (0.2..0.7).contains(&d) { 0.55 } else { 1.0 };
        let bite = (2.0 + self.rng.f32() * 4.5) * crowd + if d > 0.92 { 30.0 } else { 0.0 };
        self.fishing = Some(Fishing {
            x: tx,
            y: ty,
            t: 0.0,
            bite_at: bite,
            biting: false,
        });
        self.sound(Sfx::Cast);
        if d <= 0.92 {
            self.msg("You cast the line. Wait for a bite, then press E.");
        }
    }

    /// Walk into fresh water to drink.
    pub fn drink_at(&mut self, t: Tile) {
        if self.bump_cd > 0.0 {
            return;
        }
        self.bump_cd = 0.6;
        self.sound(Sfx::Drink);
        let before = self.player.water;
        self.player.water = 100.0;
        if self.inv.has(Item::Waterskin) {
            self.skin_sips = 3;
        }
        let (px, py) = self.player_px();
        self.burst(px, py - 1.0, 5, rgb(0.55, 0.65, 0.75), false, 8.0, 0.4);
        let s = if t == Tile::Pool {
            "You drink from the last pool. The water tastes of someone else's tears."
        } else if self.drought > 0.6 {
            "You drink. The water is warm and tastes of mud."
        } else if before > 90.0 {
            "The water is cold and clear. You are not thirsty."
        } else {
            "You drink deep. The water is cold and clear."
        };
        self.msg(s);
    }

    /// A draught from the waterskin (key T).
    pub fn drink_skin(&mut self) {
        if !self.inv.has(Item::Waterskin) {
            self.msg("You have nothing to drink from.");
            return;
        }
        if !matches!(self.cur, MapId::Wild | MapId::Deep) {
            self.msg("You are not thirsty. Not here, not yet.");
            return;
        }
        if self.skin_sips == 0 {
            self.msg("The waterskin is empty. Fill it by drinking at fresh water or a shrine.");
            return;
        }
        if self.player.water >= 98.0 {
            self.msg("You are not thirsty.");
            return;
        }
        self.skin_sips -= 1;
        self.sound(Sfx::Drink);
        self.player.water = (self.player.water + 40.0).min(100.0);
        self.msg(format!(
            "You drink from the waterskin. ({} left)",
            self.skin_sips
        ));
    }

    pub fn reel_in(&mut self) {
        let f = match self.fishing.take() {
            Some(f) => f,
            None => return,
        };
        if f.biting {
            self.sound(Sfx::Catch);
            let d = self.drought;
            if self.quest.stage >= stage::THIRST && self.quest.stage < stage::HEALED {
                self.msg("A fish. Maybe the last one. You hold it for a moment, and let it go.");
                self.find_egg(Egg::LastFish);
                return;
            }
            if d > 0.6 && self.rng.chance(0.6) {
                self.inv.add(Item::SickFish, 1);
                self.msg("You pull up a grey-eyed, sluggish fish. The water is making them sick.");
                return;
            }
            self.inv.add(Item::RawFish, 1);
            self.stats.fish += 1;
            self.msg("A fish! Silver and furious. Cook it at a fire.");
            let wx = (f.x * 4 + 2) as f32;
            let wy = (f.y * 4 + 2) as f32;
            self.burst(wx, wy, 10, rgb(0.6, 0.7, 0.8), false, 14.0, 0.6);
        } else {
            self.msg("You reel in an empty hook.");
            self.sound(Sfx::Escape);
        }
    }
}
