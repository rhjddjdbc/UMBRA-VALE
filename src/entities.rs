//! Entities: the player, creatures (enemies, bosses, animals), NPCs, items on
//! the ground, shrines, chests, dig spots, campfires, arrows, particles and
//! the drifting living shadows of Duskwood.

use crate::engine::{smoothstep, Rgb};
use crate::quest::{Item, NpcId};
use crate::world::{MapId, Tile};

pub const MOVE_TIME: f32 = 0.12;
pub const LUNGE_TIME: f32 = 0.14;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    pub fn from_delta(dx: i32, dy: i32) -> Dir {
        if dx > 0 {
            Dir::Right
        } else if dx < 0 {
            Dir::Left
        } else if dy < 0 {
            Dir::Up
        } else {
            Dir::Down
        }
    }

    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }
}

pub const DIRS4: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

fn interp(from: (f32, f32), x: i32, y: i32, t: f32) -> (f32, f32) {
    let k = smoothstep(0.0, 1.0, t.min(1.0));
    (
        from.0 + (x as f32 - from.0) * k,
        from.1 + (y as f32 - from.1) * k,
    )
}

fn lunge_offset(lunge: f32, dir: (f32, f32)) -> (f32, f32) {
    if lunge <= 0.0 {
        return (0.0, 0.0);
    }
    let p = 1.0 - lunge / LUNGE_TIME;
    let k = (p * std::f32::consts::PI).sin() * 0.32;
    (dir.0 * k, dir.1 * k)
}

// ---------------------------------------------------------------------------
// Player
// ---------------------------------------------------------------------------

pub struct Player {
    pub x: i32,
    pub y: i32,
    pub from: (f32, f32),
    pub move_t: f32,
    pub facing: Dir,
    pub hp: i32,
    pub max_hp: i32,
    pub fuel: f32,
    pub max_fuel: f32,
    pub atk_cd: f32,
    pub bow_cd: f32,
    pub invuln: f32,
    pub lunge: f32,
    pub lunge_dir: (f32, f32),
    pub walk_phase: f32,
    pub queued: Option<(i32, i32)>,
    /// 0 .. 100, only matters in the open world.
    pub food: f32,
    /// 0 .. 100, only matters in the open world and the Wellspring.
    pub water: f32,
}

impl Player {
    pub fn new(x: i32, y: i32, hp: i32) -> Player {
        Player {
            x,
            y,
            from: (x as f32, y as f32),
            move_t: 1.0,
            facing: Dir::Down,
            hp,
            max_hp: hp,
            fuel: 100.0,
            max_fuel: 100.0,
            atk_cd: 0.0,
            bow_cd: 0.0,
            invuln: 0.0,
            lunge: 0.0,
            lunge_dir: (0.0, 0.0),
            walk_phase: 0.0,
            queued: None,
            food: 100.0,
            water: 100.0,
        }
    }

    pub fn base_pos(&self) -> (f32, f32) {
        interp(self.from, self.x, self.y, self.move_t)
    }

    pub fn render_pos(&self) -> (f32, f32) {
        let (bx, by) = self.base_pos();
        let (lx, ly) = lunge_offset(self.lunge, self.lunge_dir);
        (bx + lx, by + ly)
    }

    pub fn teleport(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
        self.from = (x as f32, y as f32);
        self.move_t = 1.0;
        self.queued = None;
        self.lunge = 0.0;
    }
}

// ---------------------------------------------------------------------------
// Creatures
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    // the dark
    Shade,
    Hollowed,
    Spawn,
    Wight,
    Drowned,
    Crawler,
    Antlered,
    Mimic,
    // guardians of the three shards
    BarrowKing,
    MereMother,
    Burrower,
    // the open world
    Deer,
    Rabbit,
    Fox,
    Boar,
    Wolf,
    Bear,
    Bird,
    // the Wellspring
    Husk,
    Leech,
    // drawn to light, and torn from Ysh
    Moth,
    Echo,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Temper {
    /// hunts you
    Hostile,
    /// runs away
    Skittish,
    /// leaves you alone until you get too close or hurt it
    Neutral,
}

impl Kind {
    pub fn base_hp(self) -> i32 {
        match self {
            Kind::Shade => 3,
            Kind::Hollowed => 5,
            Kind::Spawn => 2,
            Kind::Wight => 3,
            Kind::Drowned => 4,
            Kind::Crawler => 2,
            Kind::Antlered => 10,
            Kind::Mimic => 6,
            Kind::BarrowKing => 18,
            Kind::MereMother => 20,
            Kind::Burrower => 22,
            Kind::Deer => 3,
            Kind::Rabbit => 1,
            Kind::Fox => 2,
            Kind::Boar => 5,
            Kind::Wolf => 4,
            Kind::Bear => 10,
            Kind::Bird => 1,
            Kind::Husk => 4,
            Kind::Leech => 2,
            Kind::Moth => 1,
            Kind::Echo => 1,
        }
    }

    pub fn damage(self) -> i32 {
        match self {
            Kind::Shade | Kind::Spawn | Kind::Wight | Kind::Drowned | Kind::Crawler => 1,
            Kind::Hollowed | Kind::Antlered | Kind::Mimic => 2,
            Kind::BarrowKing | Kind::MereMother | Kind::Burrower => 2,
            Kind::Deer | Kind::Rabbit | Kind::Bird => 0,
            Kind::Fox | Kind::Wolf => 1,
            Kind::Boar => 2,
            Kind::Bear => 3,
            Kind::Husk => 2,
            Kind::Leech => 1,
            // moths eat oil, not flesh
            Kind::Moth => 0,
            Kind::Echo => 1,
        }
    }

    /// Seconds between steps when hunting or fleeing.
    pub fn move_interval(self) -> f32 {
        match self {
            Kind::Shade => 0.55,
            Kind::Hollowed => 0.85,
            Kind::Spawn => 0.40,
            Kind::Wight => 0.62,
            Kind::Drowned => 0.66,
            Kind::Crawler => 0.38,
            Kind::Antlered => 0.60,
            Kind::Mimic => 0.50,
            Kind::BarrowKing => 0.95,
            Kind::MereMother => 0.70,
            Kind::Burrower => 0.32,
            Kind::Deer => 0.16,
            Kind::Rabbit => 0.13,
            Kind::Fox => 0.22,
            Kind::Boar => 0.30,
            Kind::Wolf => 0.24,
            Kind::Bear => 0.42,
            Kind::Bird => 0.10,
            Kind::Husk => 0.75,
            Kind::Leech => 0.30,
            Kind::Moth => 0.26,
            Kind::Echo => 0.50,
        }
    }

    pub fn attack_interval(self) -> f32 {
        match self {
            Kind::Shade => 1.1,
            Kind::Hollowed => 1.6,
            Kind::Spawn => 0.95,
            Kind::Wight => 1.2,
            Kind::Drowned => 1.3,
            Kind::Crawler => 0.9,
            Kind::Antlered => 1.3,
            Kind::Mimic => 1.0,
            Kind::BarrowKing => 1.7,
            Kind::MereMother => 1.5,
            Kind::Burrower => 1.4,
            Kind::Fox => 1.0,
            Kind::Boar => 1.4,
            Kind::Wolf => 1.0,
            Kind::Bear => 1.8,
            Kind::Husk => 1.4,
            Kind::Leech => 0.9,
            Kind::Moth => 1.2,
            Kind::Echo => 1.1,
            _ => 1.0,
        }
    }

    pub fn windup(self) -> f32 {
        match self {
            Kind::Hollowed | Kind::Antlered | Kind::Bear | Kind::BarrowKing => 0.55,
            Kind::Spawn | Kind::Crawler | Kind::Wolf | Kind::Fox => 0.28,
            _ => 0.38,
        }
    }

    pub fn detect(self) -> i32 {
        match self {
            Kind::Shade => 5,
            Kind::Hollowed => 4,
            Kind::Spawn => 6,
            Kind::Wight => 5,
            Kind::Drowned => 5,
            Kind::Crawler => 6,
            Kind::Antlered => 6,
            Kind::Mimic => 8,
            Kind::BarrowKing | Kind::MereMother | Kind::Burrower => 8,
            Kind::Deer => 6,
            Kind::Rabbit => 4,
            Kind::Fox => 5,
            Kind::Boar => 3,
            Kind::Wolf => 7,
            Kind::Bear => 3,
            Kind::Bird => 4,
            Kind::Husk => 5,
            Kind::Leech => 7,
            Kind::Moth => 6,
            Kind::Echo => 9,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Shade => "shade",
            Kind::Hollowed => "hollowed one",
            Kind::Spawn => "spawn of Ysh",
            Kind::Wight => "barrow wight",
            Kind::Drowned => "drowned one",
            Kind::Crawler => "mine crawler",
            Kind::Antlered => "Antlered Man",
            Kind::Mimic => "shrine mimic",
            Kind::BarrowKing => "Barrow King",
            Kind::MereMother => "Mother of the Mere",
            Kind::Burrower => "Burrower",
            Kind::Deer => "deer",
            Kind::Rabbit => "rabbit",
            Kind::Fox => "fox",
            Kind::Boar => "boar",
            Kind::Wolf => "wolf",
            Kind::Bear => "bear",
            Kind::Bird => "bird",
            Kind::Husk => "thirsting husk",
            Kind::Leech => "brine leech",
            Kind::Moth => "ash moth",
            Kind::Echo => "shadow of Ysh",
        }
    }

    pub fn temper(self) -> Temper {
        match self {
            Kind::Deer | Kind::Rabbit | Kind::Bird | Kind::Fox => Temper::Skittish,
            Kind::Boar | Kind::Bear => Temper::Neutral,
            _ => Temper::Hostile,
        }
    }

    pub fn is_boss(self) -> bool {
        matches!(self, Kind::BarrowKing | Kind::MereMother | Kind::Burrower)
    }

    pub fn is_animal(self) -> bool {
        matches!(
            self,
            Kind::Deer
                | Kind::Rabbit
                | Kind::Fox
                | Kind::Boar
                | Kind::Wolf
                | Kind::Bear
                | Kind::Bird
        )
    }

    pub fn swims(self) -> bool {
        matches!(self, Kind::Drowned | Kind::MereMother | Kind::Leech)
    }

    pub fn flies(self) -> bool {
        matches!(self, Kind::Bird | Kind::Moth | Kind::Echo)
    }

    pub fn fears_light(self) -> bool {
        matches!(self, Kind::Shade)
    }

    /// Made of darkness: only grave iron and starlight bite fully.
    pub fn shadow(self) -> bool {
        matches!(self, Kind::Shade | Kind::Spawn | Kind::Echo)
    }

    /// The restless dead: silver remembers what they forget.
    pub fn undead(self) -> bool {
        matches!(
            self,
            Kind::Wight
                | Kind::Hollowed
                | Kind::Drowned
                | Kind::Husk
                | Kind::BarrowKing
                | Kind::MereMother
        )
    }

    /// Big things whose heavy blow is shown on the floor before it lands.
    pub fn heavy(self) -> bool {
        matches!(
            self,
            Kind::Antlered
                | Kind::Bear
                | Kind::Boar
                | Kind::BarrowKing
                | Kind::Hollowed
                | Kind::Husk
        )
    }
}

pub struct Creature {
    pub kind: Kind,
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    pub home: (i32, i32),
    pub from: (f32, f32),
    pub move_t: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub alive: bool,
    pub dead_t: f32,
    pub move_cd: f32,
    pub atk_cd: f32,
    pub winding: bool,
    pub windup: f32,
    pub hurt: f32,
    pub seed: u32,
    pub alert: bool,
    pub lunge: f32,
    pub lunge_dir: (f32, f32),
    /// burrowed or under water (bosses)
    pub hidden: bool,
    /// generic timer for special abilities
    pub ability_t: f32,
    /// a neutral animal that has been provoked
    pub angry: bool,
    /// seconds left of panicked running
    pub scared: f32,
    /// spawned by the world around you, may be removed when far away
    pub transient: bool,
    /// seconds left stunned (blinded by light, struck by starlight)
    pub stun: f32,
}

impl Creature {
    pub fn new(kind: Kind, map: MapId, x: i32, y: i32, seed: u32, hp_mult: f32) -> Creature {
        let hp = ((kind.base_hp() as f32 * hp_mult).round() as i32).max(1);
        Creature {
            kind,
            map,
            x,
            y,
            home: (x, y),
            from: (x as f32, y as f32),
            move_t: 1.0,
            hp,
            max_hp: hp,
            alive: true,
            dead_t: 0.0,
            move_cd: (seed % 100) as f32 / 100.0,
            atk_cd: 0.5,
            winding: false,
            windup: 0.0,
            hurt: 0.0,
            seed,
            alert: false,
            lunge: 0.0,
            lunge_dir: (0.0, 0.0),
            hidden: false,
            ability_t: 3.0 + (seed % 7) as f32 * 0.3,
            angry: false,
            scared: 0.0,
            transient: false,
            stun: 0.0,
        }
    }

    pub fn base_pos(&self) -> (f32, f32) {
        interp(self.from, self.x, self.y, self.move_t)
    }

    pub fn render_pos(&self) -> (f32, f32) {
        let (bx, by) = self.base_pos();
        let (lx, ly) = lunge_offset(self.lunge, self.lunge_dir);
        (bx + lx, by + ly)
    }

    pub fn step_to(&mut self, x: i32, y: i32) {
        self.from = self.base_pos();
        self.x = x;
        self.y = y;
        self.move_t = 0.0;
    }

    pub fn teleport(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
        self.from = (x as f32, y as f32);
        self.move_t = 1.0;
    }
}

// ---------------------------------------------------------------------------
// Static things
// ---------------------------------------------------------------------------

pub struct Npc {
    pub id: NpcId,
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    pub seed: u32,
    pub home: (i32, i32),
    pub from: (f32, f32),
    pub move_t: f32,
    pub move_cd: f32,
}

impl Npc {
    pub fn new(id: NpcId, map: MapId, x: i32, y: i32, seed: u32) -> Npc {
        Npc {
            id,
            map,
            x,
            y,
            seed,
            home: (x, y),
            from: (x as f32, y as f32),
            move_t: 1.0,
            move_cd: 2.0,
        }
    }

    pub fn render_pos(&self) -> (f32, f32) {
        interp(self.from, self.x, self.y, self.move_t)
    }
}

pub struct GroundItem {
    pub item: Item,
    pub n: u32,
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    pub taken: bool,
}

pub struct Shrine {
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    pub name: &'static str,
    pub lit: bool,
    pub mimic: bool,
}

pub struct Brazier {
    pub x: i32,
    pub y: i32,
    pub lit: bool,
}

pub struct Chest {
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    pub loot: Vec<(Item, u32)>,
    pub opened: bool,
}

pub struct Dig {
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    pub loot: Vec<(Item, u32)>,
    pub dug: bool,
}

pub struct Campfire {
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    /// seconds left; negative means it never goes out
    pub life: f32,
}

/// Stairs and doors between maps.
pub struct Portal {
    pub from: MapId,
    pub fx: i32,
    pub fy: i32,
    pub to: MapId,
    pub tx: i32,
    pub ty: i32,
}

/// Readable stones, lecterns and other things that only talk.
pub struct Lore {
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    pub text: String,
}

/// Plants that grow back.
pub struct Regrow {
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    pub t: f32,
    pub tile: Tile,
}

pub struct Arrow {
    pub map: MapId,
    pub x: f32,
    pub y: f32,
    pub dx: i32,
    pub dy: i32,
    pub dist: f32,
    pub tile: (i32, i32),
    pub alive: bool,
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub map: MapId,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: Rgb,
    pub emissive: bool,
    pub gravity: f32,
    pub drag: f32,
}

/// A patch of living darkness drifting over the forest floor.
pub struct Wisp {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub seed: u32,
}
