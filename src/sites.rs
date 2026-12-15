//! The handmade places of the open world.
//!
//! The land itself is random, but these places are written by hand and only
//! put down by the seed where they fit:
//!
//! * Lowfold, a drowned village under its own lake. The lake dies first in
//!   the drought and the village stands up out of the mud, street by street.
//! * Edrik's camp, a woodcutter's clearing with a diary on a chopping stump.
//! * The chapel of small lights: empty by day, full at night.
//! * The ring of the first morning, standing stones that wake at dawn.
//! * The fallen watchtower, with the whole land below it.
//! * A table set for two, deep in the rock, not meant for you.
//! * The deer meadow, where the herd and the pale fawn graze while there is
//!   water.
//! * The wellspring steps and the last green (placed by the drought plan).

use crate::engine::{ceil_i32, hashf, value_noise, Rng};
use crate::world::{bfs_reach, Map, Tile};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SiteKind {
    Lowfold,
    Camp,
    Chapel,
    Circle,
    Tower,
    Table,
    Steps,
    Meadow,
    Refuge,
}

impl SiteKind {
    pub fn name(self) -> &'static str {
        match self {
            SiteKind::Lowfold => "Lowfold, the drowned village",
            SiteKind::Camp => "Edrik's camp",
            SiteKind::Chapel => "The chapel of small lights",
            SiteKind::Circle => "The ring of the first morning",
            SiteKind::Tower => "The fallen watchtower",
            SiteKind::Table => "A room in the rock",
            SiteKind::Steps => "The old steps",
            SiteKind::Meadow => "The deer meadow",
            SiteKind::Refuge => "The last green",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Site {
    pub kind: SiteKind,
    pub x: i32,
    pub y: i32,
}

// ---------------------------------------------------------------------------
// Lowfold
// ---------------------------------------------------------------------------

pub const LOWFOLD_RX: f32 = 10.0;
pub const LOWFOLD_RY: f32 = 6.5;

/// The village as it lies on the lake bed, centered on the middle cell.
/// `.` lake bed, `W` house walls, `r` rubble, `=` the old road, `o` the well,
/// `S` chapel walls, `p` pews, `B` the fallen bell, `g` graves, `L` the
/// village stone, `l` the parish ledger, `c` a chest, `b` bones, `f` fence,
/// `~` a puddle that lasts.
pub const LOWFOLD_LAYOUT: [&str; 13] = [
    "........g.g.g........",
    "......SSSSSSSSS......",
    "......S...l...Sr.....",
    "......Spp...ppS.B....",
    "......Spp...ppS.r....",
    ".L....SSS...SSS......",
    "=====================",
    ".....................",
    "...W.WW..b....WW.W...",
    "...Wr.W...o~..WcrW...",
    "...WWWW....b..WWWW...",
    ".......ff...ff.......",
    ".....................",
];

/// (dx, dy) from the center of Lowfold to its puddle, its sign, its ledger,
/// its chest and its bell.
pub fn lowfold_spot(ch: char) -> Option<(i32, i32)> {
    for (r, line) in LOWFOLD_LAYOUT.iter().enumerate() {
        if let Some(c) = line.find(ch) {
            return Some((c as i32 - 10, r as i32 - 6));
        }
    }
    None
}

/// What a layout character becomes when the water has gone.
pub fn lowfold_tile(ch: char) -> Tile {
    match ch {
        'W' => Tile::RuinWall,
        'r' => Tile::Rubble,
        '=' => Tile::Stone,
        'o' => Tile::Well,
        'S' => Tile::StoneWall,
        'p' => Tile::Pew,
        'B' => Tile::Bell,
        'g' => Tile::Grave,
        'L' => Tile::LoreStone,
        'l' => Tile::Lectern,
        'c' => Tile::Chest,
        'b' => Tile::Bones,
        'f' => Tile::Fence,
        _ => Tile::DryBed,
    }
}

/// The layout character at an offset from the center, if any.
pub fn lowfold_char(dx: i32, dy: i32) -> char {
    let r = dy + 6;
    let c = dx + 10;
    if !(0..13).contains(&r) || !(0..21).contains(&c) {
        return '.';
    }
    LOWFOLD_LAYOUT[r as usize].as_bytes()[c as usize] as char
}

/// Is this cell part of Lowfold's lake? An ellipse with a ragged edge that
/// only ever grows outward, so the whole village is always under water.
pub fn in_lowfold_lake(cx: i32, cy: i32, x: i32, y: i32, s: u32) -> bool {
    let dx = (x - cx) as f32 / LOWFOLD_RX;
    let dy = (y - cy) as f32 / LOWFOLD_RY;
    let e = dx * dx + dy * dy;
    if e <= 1.0 {
        return true;
    }
    let n = value_noise(x as f32 * 0.35, y as f32 * 0.35, s ^ 0x10F0);
    e <= 1.0 + 0.28 * n
}

/// Find a low, open valley far from where you wake and sink Lowfold under a
/// lake there. Returns the center and the cells of the lake.
pub fn carve_lowfold(
    m: &mut Map,
    start: (i32, i32),
    s: u32,
    rng: &mut Rng,
    elevation: &dyn Fn(i32, i32) -> f32,
) -> (i32, i32, Vec<usize>) {
    let (rx, ry) = (LOWFOLD_RX as i32 + 3, LOWFOLD_RY as i32 + 3);
    let mut best: Option<((i32, i32), i32)> = None;
    for _ in 0..900 {
        let cx = rng.range(rx + 4, m.w - rx - 4);
        let cy = rng.range(ry + 4, m.h - ry - 4);
        if (cx - start.0).abs() + (cy - start.1).abs() < 34 {
            continue;
        }
        let e = elevation(cx, cy);
        let mut score = if (0.36..0.62).contains(&e) { 40 } else { 0 };
        for y in cy - ry..=cy + ry {
            for x in cx - rx..=cx + rx {
                score += match m.get(x, y) {
                    Tile::Meadow | Tile::Flowers | Tile::Marsh | Tile::Reeds | Tile::Sand => 2,
                    Tile::ForestFloor | Tile::BrownCap | Tile::GhostCap | Tile::BerryBush => 2,
                    Tile::Oak | Tile::Birch | Tile::Pine | Tile::Rock | Tile::Stone => 1,
                    Tile::Lake | Tile::Ford => -2,
                    Tile::Ocean | Tile::Mountain | Tile::Snow | Tile::Void => -6,
                    _ => 0,
                };
            }
        }
        if best.map(|b| score > b.1).unwrap_or(true) {
            best = Some(((cx, cy), score));
        }
    }
    let (cx, cy) = best.map(|b| b.0).unwrap_or((m.w / 4, m.h / 2));
    let mut cells = Vec::new();
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            if !m.inb(x, y) {
                continue;
            }
            if in_lowfold_lake(cx, cy, x, y, s) {
                m.set(x, y, Tile::Lake);
                cells.push((y * m.w + x) as usize);
            }
        }
    }
    // a walkable shore all the way round
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            if !m.inb(x, y) || in_lowfold_lake(cx, cy, x, y, s) {
                continue;
            }
            let wet = [(0, -1), (1, 0), (0, 1), (-1, 0)]
                .iter()
                .any(|&(dx, dy)| in_lowfold_lake(cx, cy, x + dx, y + dy, s));
            if wet && !matches!(m.get(x, y), Tile::Ocean | Tile::Lake | Tile::Ford) {
                let h = hashf(x, y, s ^ 0x10F1);
                m.set(
                    x,
                    y,
                    if h < 0.35 {
                        Tile::Reeds
                    } else if h < 0.6 {
                        Tile::Sand
                    } else {
                        Tile::Meadow
                    },
                );
            }
        }
    }
    (cx, cy, cells)
}

// ---------------------------------------------------------------------------
// Finding room for a place
// ---------------------------------------------------------------------------

/// A spot where at least `frac` of the (2rx+1) x (2ry+1) area passes `ok`,
/// the center can be walked to, and nothing already placed is near.
#[allow(clippy::too_many_arguments)]
pub fn find_area(
    m: &Map,
    reach: &[bool],
    taken: &mut Vec<(i32, i32)>,
    rng: &mut Rng,
    min_d: i32,
    rx: i32,
    ry: i32,
    frac: f32,
    ok: &dyn Fn(Tile) -> bool,
) -> Option<(i32, i32)> {
    let total = ((2 * rx + 1) * (2 * ry + 1)) as f32;
    for relax in 0..4 {
        let need = frac - 0.1 * relax as f32;
        let dmin = min_d - 5 * relax;
        for _ in 0..1500 {
            let x = rng.range(rx + 3, m.w - rx - 3);
            let y = rng.range(ry + 3, m.h - ry - 3);
            if !reach[(y * m.w + x) as usize] {
                continue;
            }
            if taken
                .iter()
                .any(|&(tx, ty)| (tx - x).abs() + (ty - y).abs() < dmin)
            {
                continue;
            }
            let mut good = 0;
            let mut bad = false;
            for yy in y - ry..=y + ry {
                for xx in x - rx..=x + rx {
                    let t = m.get(xx, yy);
                    if matches!(
                        t,
                        Tile::Ocean
                            | Tile::Void
                            | Tile::Pedestal
                            | Tile::Monolith
                            | Tile::TempleFloor
                            | Tile::RuinWall
                            | Tile::Altar
                            | Tile::TempleDoor
                            | Tile::Shrine
                            | Tile::Campfire
                            | Tile::Chest
                            | Tile::LoreStone
                    ) {
                        bad = true;
                    }
                    if ok(t) {
                        good += 1;
                    }
                }
            }
            if !bad && good as f32 >= need * total {
                taken.push((x, y));
                return Some((x, y));
            }
        }
    }
    None
}

/// The ground a place stands on: heath on the heath, grass elsewhere.
fn local_ground(m: &Map, x: i32, y: i32, default: Tile) -> Tile {
    let i = (y * m.w + x) as usize;
    match m.biome.get(i) {
        Some(1) => Tile::Heath,
        _ => default,
    }
}

/// What every other place gets built on.
fn clear(m: &mut Map, cx: i32, cy: i32, rx: f32, ry: f32, t: Tile) {
    let (ix, iy) = (ceil_i32(rx), ceil_i32(ry));
    for y in cy - iy..=cy + iy {
        for x in cx - ix..=cx + ix {
            let dx = (x - cx) as f32 / rx;
            let dy = (y - cy) as f32 / ry;
            if dx * dx + dy * dy <= 1.0 && m.inb(x, y) {
                m.set(x, y, t);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The other places
// ---------------------------------------------------------------------------

/// Everything a place leaves in the world besides its tiles.
#[derive(Default)]
pub struct Built {
    pub lore: Vec<(i32, i32, &'static str)>,
    pub chests: Vec<(i32, i32)>,
    pub campfires: Vec<(i32, i32)>,
    pub deer: Vec<(i32, i32)>,
}

/// The deer meadow: open grass and flowers, a herd, the pale fawn.
pub fn build_meadow(m: &mut Map, x: i32, y: i32, s: u32, out: &mut Built) {
    clear(m, x, y, 5.0, 3.6, Tile::Meadow);
    for yy in y - 3..=y + 3 {
        for xx in x - 5..=x + 5 {
            if m.get(xx, yy) == Tile::Meadow && hashf(xx, yy, s ^ 0x3EAD) < 0.35 {
                m.set(xx, yy, Tile::Flowers);
            }
        }
    }
    for (dx, dy) in [(-3, -1), (-1, -2), (2, -1), (3, 1), (-2, 2), (1, 2)] {
        out.deer.push((x + dx, y + dy));
    }
}

/// Edrik's camp: a clearing, his fire, his woodpile, his stump and diary,
/// and a chest of arrows for whoever needs them.
pub fn build_camp(m: &mut Map, x: i32, y: i32, out: &mut Built) {
    clear(m, x, y, 4.2, 3.2, Tile::ForestFloor);
    m.set(x, y, Tile::Campfire);
    out.campfires.push((x, y));
    m.set(x - 2, y - 1, Tile::Stump);
    out.lore.push((x - 2, y - 1, crate::quest::EDRIK_DIARY));
    m.set(x + 2, y - 2, Tile::Woodpile);
    m.set(x + 3, y - 2, Tile::Woodpile);
    m.set(x + 2, y + 1, Tile::Chest);
    out.chests.push((x + 2, y + 1));
    m.set(x - 3, y + 1, Tile::Fence);
    m.set(x - 2, y + 1, Tile::Fence);
}

/// The chapel of small lights: walls, two rows of pews, a lectern, a door
/// to the south.
pub fn build_chapel(m: &mut Map, x: i32, y: i32, out: &mut Built) {
    let ground = local_ground(m, x, y, Tile::Meadow);
    clear(m, x, y, 5.0, 4.6, ground);
    for yy in y - 3..=y + 3 {
        for xx in x - 3..=x + 3 {
            let wall = (xx - x).abs() == 3 || yy == y - 3 || yy == y + 3;
            let door = yy == y + 3 && xx == x;
            m.set(
                xx,
                yy,
                if wall && !door {
                    Tile::StoneWall
                } else {
                    Tile::TempleFloor
                },
            );
        }
    }
    for (dx, dy) in [
        (-2, 0),
        (-1, 0),
        (1, 0),
        (2, 0),
        (-2, 1),
        (-1, 1),
        (1, 1),
        (2, 1),
    ] {
        m.set(x + dx, y + dy, Tile::Pew);
    }
    m.set(x, y - 2, Tile::Lectern);
    out.lore.push((x, y - 2, crate::quest::CHAPEL_DAY));
    // a path out of the door
    for k in 4..=5 {
        if !m.get(x, y + k).walkable() {
            m.set(x, y + k, ground);
        }
    }
}

/// The ring of the first morning: eight stones around a carved sun.
pub const CIRCLE_RING: [(i32, i32); 8] = [
    (0, -3),
    (2, -2),
    (3, 0),
    (2, 2),
    (0, 3),
    (-2, 2),
    (-3, 0),
    (-2, -2),
];

pub fn build_circle(m: &mut Map, x: i32, y: i32, s: u32, out: &mut Built) {
    let ground = local_ground(m, x, y, Tile::Meadow);
    clear(m, x, y, 4.6, 4.6, ground);
    for yy in y - 4..=y + 4 {
        for xx in x - 4..=x + 4 {
            if m.get(xx, yy) == Tile::Meadow && hashf(xx, yy, s ^ 0xC1C1) < 0.2 {
                m.set(xx, yy, Tile::Flowers);
            }
        }
    }
    for (dx, dy) in CIRCLE_RING {
        m.set(x + dx, y + dy, Tile::Monolith);
        out.lore.push((x + dx, y + dy, crate::quest::CIRCLE_STONE));
    }
    m.set(x, y, Tile::Rune);
}

/// The fallen watchtower: the stump of a round tower with its stair, and the
/// rest of it lying in the grass where it fell.
pub fn build_tower(m: &mut Map, x: i32, y: i32, s: u32) {
    clear(m, x, y, 4.0, 3.0, Tile::Stone);
    for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (1, 1)] {
        m.set(x + dx, y + dy, Tile::RuinWall);
    }
    m.set(x, y, Tile::Rubble);
    m.set(x, y + 1, Tile::Stone);
    // the fallen shaft, toward the east or the west
    let dir = if hashf(x, y, s ^ 0x70E2) < 0.5 { 1 } else { -1 };
    for (k, dy) in [(2, -1), (3, -1), (4, -2), (5, -2), (6, -2)] {
        m.set(x + dir * k, y + dy, Tile::RuinWall);
    }
    for (k, dy) in [(2, 0), (4, -1), (5, -3), (7, -2)] {
        if !m.get(x + dir * k, y + dy).walkable() || m.get(x + dir * k, y + dy) == Tile::Stone {
            m.set(x + dir * k, y + dy, Tile::Rubble);
        }
    }
}

/// A room in the rock: a crack in a mountainside, a short passage, and a
/// table set for two. Returns the table if there was rock to hide it in.
pub fn carve_table(
    m: &mut Map,
    reach: &[bool],
    taken: &mut Vec<(i32, i32)>,
    rng: &mut Rng,
) -> Option<(i32, i32)> {
    let rock = |t: Tile| matches!(t, Tile::Mountain | Tile::Snow);
    for _ in 0..6000 {
        let x = rng.range(8, m.w - 8);
        let y = rng.range(8, m.h - 8);
        if !reach[(y * m.w + x) as usize] || !m.get(x, y).walkable() {
            continue;
        }
        if taken
            .iter()
            .any(|&(tx, ty)| (tx - x).abs() + (ty - y).abs() < 18)
        {
            continue;
        }
        for (dx, dy) in [(0, -1), (1, 0), (-1, 0), (0, 1)] {
            // passage of three, then a room of three by three
            let mut fits = true;
            for k in 1..=3 {
                if !rock(m.get(x + dx * k, y + dy * k)) {
                    fits = false;
                }
            }
            let (rcx, rcy) = (x + dx * 5, y + dy * 5);
            for yy in rcy - 2..=rcy + 2 {
                for xx in rcx - 2..=rcx + 2 {
                    if !rock(m.get(xx, yy)) {
                        fits = false;
                    }
                }
            }
            // the walls beside the passage are rock too, so it is a crack
            for k in 1..=3 {
                let (px, py) = (x + dx * k, y + dy * k);
                if !rock(m.get(px + dy, py + dx)) || !rock(m.get(px - dy, py - dx)) {
                    fits = false;
                }
            }
            if !fits {
                continue;
            }
            for k in 1..=3 {
                m.set(x + dx * k, y + dy * k, Tile::Stone);
            }
            for yy in rcy - 1..=rcy + 1 {
                for xx in rcx - 1..=rcx + 1 {
                    m.set(xx, yy, Tile::Stone);
                }
            }
            m.set(rcx, rcy, Tile::Table);
            taken.push((rcx, rcy));
            return Some((rcx, rcy));
        }
    }
    None
}

/// Without mountains: a stone hut deep in the forest, its door just wide
/// enough, and the table inside.
pub fn build_hut(m: &mut Map, x: i32, y: i32) -> (i32, i32) {
    clear(m, x, y, 3.6, 3.2, Tile::ForestFloor);
    for yy in y - 2..=y + 2 {
        for xx in x - 2..=x + 2 {
            let wall = (xx - x).abs() == 2 || (yy - y).abs() == 2;
            m.set(xx, yy, if wall { Tile::StoneWall } else { Tile::Stone });
        }
    }
    m.set(x, y + 2, Tile::Stone);
    m.set(x, y, Tile::Table);
    (x, y)
}

/// The old steps by the spring lake: a worn stone and a pillar on the
/// shore. Only put down where they cut no way to the water.
pub fn build_steps(
    m: &mut Map,
    start: (i32, i32),
    land: (i32, i32),
    spring: (i32, i32),
) -> Vec<(i32, i32)> {
    let (lx, ly) = land;
    let mut spots: Vec<(i32, i32)> = Vec::new();
    for dy in -2..=2i32 {
        for dx in -2..=2i32 {
            if (dx, dy) != (0, 0) && dx.abs() + dy.abs() <= 3 {
                spots.push((lx + dx, ly + dy));
            }
        }
    }
    // nearest to the shore spot first, and nearer the water before further
    spots.sort_by_key(|&(x, y)| {
        ((x - lx).abs() + (y - ly).abs()) * 100 + (x - spring.0).abs() + (y - spring.1).abs()
    });
    let mut placed = Vec::new();
    for (px, py) in spots {
        if placed.len() >= 2 {
            break;
        }
        let t = m.get(px, py);
        if !t.walkable() || t == Tile::Ford || t.is_water() || t.has_object() {
            continue;
        }
        if placed
            .iter()
            .any(|&(qx, qy): &(i32, i32)| (qx - px).abs() + (qy - py).abs() < 2)
        {
            continue;
        }
        let new = if placed.is_empty() {
            Tile::LoreStone
        } else {
            Tile::Pillar
        };
        m.set(px, py, new);
        let r = bfs_reach(m, start);
        let at = |x: i32, y: i32| m.inb(x, y) && r[(y * m.w + x) as usize];
        let side = [(0, 1), (1, 0), (-1, 0), (0, -1)]
            .iter()
            .any(|&(dx, dy)| at(px + dx, py + dy));
        if at(lx, ly) && side {
            placed.push((px, py));
        } else {
            m.set(px, py, t);
        }
    }
    placed
}
