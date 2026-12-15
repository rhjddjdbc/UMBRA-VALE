//! Dungeon generator: rooms joined by corridors, dressed by theme.
//!
//! 1. An entry room at the bottom, a guardian's room at the top, and random
//!    rooms that do not overlap.
//! 2. Rooms are joined along a minimum spanning tree (the guardian's room
//!    is kept a dead end) plus a few loops.
//! 3. Walls grow around every floor tile; the rest stays black.
//! 4. Theme dressing: coffins and corpse-candles in the Barrow, flooded
//!    rooms and pews in the Nave, rails, beams, crystals and star iron in the
//!    Mine, runes and the chamber of Ysh in the Spire, cracked dry floors
//!    and the four urns around Nhal's pool in the Wellspring.
//! 5. A repair pass removes any decoration that would cut off a floor tile.
//!
//! Everything comes from a seed: the four story dungeons use a fixed one, so
//! they are the same every run; the Wellspring is seeded by the open world.

use std::collections::VecDeque;

use crate::engine::{hashf, Rng};
use crate::world::{circle, Map, MapId, Tile};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Barrow,
    Nave,
    Mine,
    Spire,
    Deep,
}

impl Theme {
    pub fn map_id(self) -> MapId {
        match self {
            Theme::Barrow => MapId::Barrow,
            Theme::Nave => MapId::Nave,
            Theme::Mine => MapId::Mine,
            Theme::Spire => MapId::Spire,
            Theme::Deep => MapId::Deep,
        }
    }

    pub fn floor(self) -> Tile {
        match self {
            Theme::Barrow => Tile::CryptFloor,
            Theme::Nave => Tile::NaveFloor,
            Theme::Mine => Tile::MineFloor,
            Theme::Spire => Tile::SpireFloor,
            Theme::Deep => Tile::DeepFloor,
        }
    }

    pub fn wall(self) -> Tile {
        match self {
            Theme::Barrow => Tile::CryptWall,
            Theme::Nave => Tile::NaveWall,
            Theme::Mine => Tile::MineWall,
            Theme::Spire => Tile::SpireWall,
            Theme::Deep => Tile::DeepWall,
        }
    }

    fn size(self) -> (i32, i32, usize) {
        match self {
            Theme::Barrow => (64, 46, 11),
            Theme::Nave => (64, 46, 10),
            Theme::Mine => (72, 50, 12),
            Theme::Spire => (56, 62, 11),
            Theme::Deep => (60, 58, 11),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn cx(&self) -> i32 {
        self.x + self.w / 2
    }

    pub fn cy(&self) -> i32 {
        self.y + self.h / 2
    }

    fn overlaps(&self, o: &Rect, m: i32) -> bool {
        self.x - m < o.x + o.w
            && o.x - m < self.x + self.w
            && self.y - m < o.y + o.h
            && o.y - m < self.y + self.h
    }
}

pub struct Dungeon {
    pub theme: Theme,
    pub map: Map,
    pub rooms: Vec<Rect>,
    /// where you arrive (one step above the stairs up)
    pub entry: (i32, i32),
    /// the stairs back up
    pub exit: (i32, i32),
    pub boss_pos: (i32, i32),
    pub shrine: (i32, i32),
    pub braziers: Vec<(i32, i32)>,
    /// rooms other than entry and guardian, nearest first
    pub order: Vec<usize>,
}

pub fn generate(theme: Theme, seed: u64) -> Dungeon {
    let (w, h, n) = theme.size();
    let mut rng = Rng::new(seed);
    let s32 = seed as u32 ^ (seed >> 32) as u32;
    let mut m = Map::new(theme.map_id(), w, h, Tile::Void);
    let floor = theme.floor();

    let mut rooms: Vec<Rect> = vec![Rect {
        x: w / 2 - 4,
        y: h - 9,
        w: 9,
        h: 6,
    }];
    let round = matches!(theme, Theme::Spire | Theme::Deep);
    let boss = if round {
        Rect {
            x: w / 2 - 8,
            y: 2,
            w: 17,
            h: 15,
        }
    } else {
        Rect {
            x: w / 2 - 7 + rng.range(-10, 11),
            y: 2,
            w: 15,
            h: 11,
        }
    };
    rooms.push(boss);
    let mut tries = 0;
    while rooms.len() < n && tries < 4000 {
        tries += 1;
        let rw = rng.range(6, 13);
        let rh = rng.range(5, 9);
        let r = Rect {
            x: rng.range(2, w - rw - 2),
            y: rng.range(3, h - rh - 2),
            w: rw,
            h: rh,
        };
        if rooms.iter().any(|o| o.overlaps(&r, 3)) {
            continue;
        }
        rooms.push(r);
    }

    // Rooms.
    for (i, r) in rooms.iter().enumerate() {
        if round && i == 1 {
            circle(&mut m, r.cx(), r.cy(), 7.3, floor);
            continue;
        }
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + r.w {
                let edge = x == r.x || y == r.y || x == r.x + r.w - 1 || y == r.y + r.h - 1;
                if theme == Theme::Mine && edge && i > 1 && hashf(x, y, s32) < 0.45 {
                    continue;
                }
                m.set(x, y, floor);
            }
        }
        // Flooded rooms in the nave (corridors will lay causeways across).
        if theme == Theme::Nave && i >= 1 && r.w >= 8 && r.h >= 6 && (i == 1 || rng.chance(0.55)) {
            for y in r.y + 2..r.y + r.h - 2 {
                for x in r.x + 2..r.x + r.w - 2 {
                    m.set(x, y, Tile::Water);
                }
            }
        }
    }

    // A minimum spanning tree over the rooms; the guardian's room stays a leaf.
    let k = rooms.len();
    let mut in_tree = vec![false; k];
    in_tree[0] = true;
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for _ in 1..k {
        let mut best = (i32::MAX, 0, 0);
        for a in 0..k {
            if !in_tree[a] || a == 1 {
                continue;
            }
            for b in 0..k {
                if in_tree[b] {
                    continue;
                }
                let mut d =
                    (rooms[a].cx() - rooms[b].cx()).abs() + (rooms[a].cy() - rooms[b].cy()).abs();
                if b == 1 {
                    d += 30;
                }
                if d < best.0 {
                    best = (d, a, b);
                }
            }
        }
        if best.0 == i32::MAX {
            break;
        }
        in_tree[best.2] = true;
        edges.push((best.1, best.2));
    }
    for _ in 0..3 {
        let a = rng.range(2, k as i32) as usize;
        let b = rng.range(0, k as i32) as usize;
        if a != b && b != 1 && !edges.contains(&(a, b)) && !edges.contains(&(b, a)) {
            edges.push((a, b));
        }
    }
    let cw = if theme == Theme::Mine { 2 } else { 1 };
    let mut corr = vec![false; (w * h) as usize];
    for &(a, b) in &edges {
        let pa = (rooms[a].cx(), rooms[a].cy());
        let pb = (rooms[b].cx(), rooms[b].cy());
        let corner = if rng.chance(0.5) {
            (pb.0, pa.1)
        } else {
            (pa.0, pb.1)
        };
        carve_line(&mut m, &mut corr, pa, corner, cw, floor);
        carve_line(&mut m, &mut corr, corner, pb, cw, floor);
    }

    // Stairs back up, in the bottom row of the entry room.
    let er = rooms[0];
    let exit = (er.cx(), er.y + er.h - 1);
    m.set(exit.0, exit.1, Tile::StairsUp);
    let entry = (er.cx(), er.y + er.h - 2);

    // Walls around all floor.
    grow_walls(&mut m, theme.wall());

    // Theme dressing.
    let mut braziers = Vec::new();
    let br = rooms[1];
    let boss_pos = (br.cx(), br.cy());
    match theme {
        Theme::Barrow => {
            for (i, r) in rooms.iter().enumerate().skip(2) {
                for x in (r.x + 1..r.x + r.w - 1).step_by(2) {
                    if hashf(x, r.y, s32 ^ 1) < 0.55 {
                        place(&mut m, &corr, x, r.y, Tile::Coffin);
                    }
                }
                place(&mut m, &corr, r.x, r.y + r.h - 1, Tile::Urn);
                place(&mut m, &corr, r.x + r.w - 1, r.y + r.h - 1, Tile::Urn);
                for c in 0..2 {
                    let x = r.x + 1 + rng.range(0, (r.w - 2).max(1));
                    let y = r.y + 1 + rng.range(0, (r.h - 2).max(1));
                    if (i + c) % 2 == 0 {
                        place(&mut m, &corr, x, y, Tile::CorpseCandle);
                    }
                }
                scatter(&mut m, r, Tile::Bones, 0.05, s32 ^ 2);
            }
            for x in [br.x + 1, br.x + br.w - 2] {
                for y in [br.y + 1, br.y + br.h - 2] {
                    place(&mut m, &corr, x, y, Tile::CorpseCandle);
                }
            }
        }
        Theme::Nave => {
            for r in rooms.iter().skip(2) {
                let flooded =
                    (r.y..r.y + r.h).any(|y| (r.x..r.x + r.w).any(|x| m.get(x, y) == Tile::Water));
                if !flooded {
                    for y in (r.y + 1..r.y + r.h - 1).step_by(2) {
                        for x in r.x + 1..r.x + r.w - 1 {
                            if x != r.cx() {
                                place(&mut m, &corr, x, y, Tile::Pew);
                            }
                        }
                    }
                } else {
                    for (x, y) in [
                        (r.x, r.y),
                        (r.x + r.w - 1, r.y),
                        (r.x, r.y + r.h - 1),
                        (r.x + r.w - 1, r.y + r.h - 1),
                    ] {
                        place(&mut m, &corr, x, y, Tile::Pillar);
                    }
                }
            }
            place(&mut m, &corr, br.cx(), br.y, Tile::Bell);
        }
        Theme::Mine => {
            for (i, &c) in corr.iter().enumerate() {
                if c && m.tiles[i] == floor && hashf(i as i32, 0, s32 ^ 3) < 0.5 {
                    m.tiles[i] = Tile::Rail;
                }
            }
            for r in rooms.iter().skip(2) {
                place(&mut m, &corr, r.x + 1, r.y + 1, Tile::Beam);
                place(&mut m, &corr, r.x + r.w - 2, r.y + 1, Tile::Beam);
                let x = r.x + 1 + rng.range(0, (r.w - 2).max(1));
                let y = r.y + 1 + rng.range(0, (r.h - 2).max(1));
                place(&mut m, &corr, x, y, Tile::Crystal);
                if rng.chance(0.35) {
                    place(&mut m, &corr, r.x + r.w - 2, r.y + r.h - 2, Tile::Cart);
                }
                scatter(&mut m, r, Tile::Rubble, 0.05, s32 ^ 4);
            }
            for (x, y) in [
                (br.x + 2, br.y + 2),
                (br.x + br.w - 3, br.y + 2),
                (br.x + 2, br.y + br.h - 3),
            ] {
                place(&mut m, &corr, x, y, Tile::Crystal);
            }
            // Veins of star iron in the walls of every other room.
            let wall = theme.wall();
            let mut veins = 0;
            for pass in 0..2 {
                for (i, r) in rooms.iter().enumerate().skip(2) {
                    if veins >= 6 || (pass == 0 && i % 2 == 0) {
                        continue;
                    }
                    'room: for y in r.y - 1..=r.y + r.h {
                        for x in r.x - 1..=r.x + r.w {
                            if m.get(x, y) != wall || hashf(x, y, s32 ^ 9) < 0.5 {
                                continue;
                            }
                            let open = [(0, -1), (1, 0), (0, 1), (-1, 0)]
                                .iter()
                                .any(|(dx, dy)| m.get(x + dx, y + dy).walkable());
                            if open {
                                m.set(x, y, Tile::OreVein);
                                veins += 1;
                                break 'room;
                            }
                        }
                    }
                }
            }
        }
        Theme::Spire => {
            for i in 0..m.tiles.len() {
                if m.tiles[i] == floor && hashf(i as i32, 7, s32 ^ 5) < 0.07 {
                    m.tiles[i] = Tile::Rune;
                }
            }
            for r in rooms.iter().skip(2) {
                if r.w >= 8 && r.h >= 6 {
                    for (x, y) in [
                        (r.x + 1, r.y + 1),
                        (r.x + r.w - 2, r.y + 1),
                        (r.x + 1, r.y + r.h - 2),
                        (r.x + r.w - 2, r.y + r.h - 2),
                    ] {
                        place(&mut m, &corr, x, y, Tile::Pillar);
                    }
                }
            }
            let (cx, cy) = boss_pos;
            for y in cy - 1..=cy + 1 {
                for x in cx - 1..=cx + 1 {
                    m.set(x, y, Tile::Pit);
                }
            }
            for (x, y) in [
                (cx - 5, cy - 4),
                (cx + 5, cy - 4),
                (cx - 5, cy + 4),
                (cx + 5, cy + 4),
            ] {
                m.set(x, y, Tile::Brazier);
                braziers.push((x, y));
            }
        }
        Theme::Deep => {
            // cracked, long dry floors and the bones of the thirsty
            for i in 0..m.tiles.len() {
                if m.tiles[i] == floor {
                    let x = i as i32 % w;
                    let y = i as i32 / w;
                    let n = crate::engine::value_noise(x as f32 * 0.18, y as f32 * 0.18, s32 ^ 11);
                    if n > 0.62 {
                        m.tiles[i] = Tile::DryBed;
                    }
                }
            }
            for r in rooms.iter().skip(2) {
                if r.w >= 8 && r.h >= 6 {
                    for (x, y) in [(r.x + 1, r.y + 1), (r.x + r.w - 2, r.y + 1)] {
                        place(&mut m, &corr, x, y, Tile::Pillar);
                    }
                }
                scatter(&mut m, r, Tile::Bones, 0.035, s32 ^ 12);
            }
            // the last pool in the world, and the four urns that hold the rivers
            let (cx, cy) = boss_pos;
            for y in cy - 2..=cy + 2 {
                for x in cx - 2..=cx + 2 {
                    let d = ((x - cx).pow(2) + (y - cy).pow(2)) as f32;
                    if d <= 2.9 {
                        m.set(x, y, Tile::Pool);
                    } else if m.get(x, y) == Tile::DryBed {
                        m.set(x, y, floor);
                    }
                }
            }
            for (x, y) in [
                (cx - 5, cy - 4),
                (cx + 5, cy - 4),
                (cx - 5, cy + 4),
                (cx + 5, cy + 4),
            ] {
                m.set(x, y, Tile::BindingUrn);
                braziers.push((x, y));
            }
        }
    }

    // Room order by walking distance from the entry.
    repair(&mut m, entry, floor);
    let dist = bfs_dist(&m, entry);
    let mut order: Vec<usize> = (2..rooms.len()).collect();
    order.sort_by_key(|&i| {
        let r = rooms[i];
        let d = dist[(r.cy() * w + r.cx()) as usize];
        if d < 0 {
            i32::MAX
        } else {
            d
        }
    });

    // A shrine in the middle of the way (the Spire's sits by the chamber).
    let shrine_room = if round {
        *order.last().unwrap_or(&0)
    } else {
        order.get(order.len() / 2).copied().unwrap_or(0)
    };
    let sr = rooms[shrine_room];
    let mut shrine = (sr.cx(), sr.y);
    for dx in [0, 1, -1, 2, -2] {
        let (x, y) = (sr.cx() + dx, sr.y);
        if m.get(x, y + 1).walkable() && !corr[(y * w + x) as usize] {
            shrine = (x, y);
            break;
        }
    }
    m.set(shrine.0, shrine.1, Tile::Shrine);
    repair(&mut m, entry, floor);

    Dungeon {
        theme,
        map: m,
        rooms,
        entry,
        exit,
        boss_pos,
        shrine,
        braziers,
        order,
    }
}

fn carve_line(
    m: &mut Map,
    corr: &mut [bool],
    a: (i32, i32),
    b: (i32, i32),
    width: i32,
    floor: Tile,
) {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    for y in y0..=y1 {
        for x in x0..=x1 {
            for k in 0..width {
                let (cx, cy) = if a.1 == b.1 { (x, y + k) } else { (x + k, y) };
                if !m.inb(cx, cy) || cx < 1 || cy < 1 || cx >= m.w - 1 || cy >= m.h - 1 {
                    continue;
                }
                let t = m.get(cx, cy);
                if t == Tile::Void || t == Tile::Water {
                    m.set(cx, cy, floor);
                }
                corr[(cy * m.w + cx) as usize] = true;
            }
        }
    }
}

fn grow_walls(m: &mut Map, wall: Tile) {
    let snap = m.tiles.clone();
    for y in 0..m.h {
        for x in 0..m.w {
            if snap[(y * m.w + x) as usize] != Tile::Void {
                continue;
            }
            let mut near = false;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if m.inb(nx, ny) && snap[(ny * m.w + nx) as usize] != Tile::Void {
                        near = true;
                    }
                }
            }
            if near {
                m.set(x, y, wall);
            }
        }
    }
}

/// Put a decoration on floor, never on a corridor.
fn place(m: &mut Map, corr: &[bool], x: i32, y: i32, t: Tile) {
    if !m.inb(x, y) || corr[(y * m.w + x) as usize] {
        return;
    }
    if m.get(x, y).walkable() && !matches!(m.get(x, y), Tile::StairsUp) {
        m.set(x, y, t);
    }
}

fn scatter(m: &mut Map, r: &Rect, t: Tile, p: f32, seed: u32) {
    for y in r.y + 1..r.y + r.h - 1 {
        for x in r.x + 1..r.x + r.w - 1 {
            if hashf(x, y, seed) < p && m.get(x, y).walkable() && m.get(x, y) != Tile::StairsUp {
                m.set(x, y, t);
            }
        }
    }
}

fn bfs_dist(m: &Map, start: (i32, i32)) -> Vec<i32> {
    let mut d = vec![-1; (m.w * m.h) as usize];
    let mut q = VecDeque::new();
    d[(start.1 * m.w + start.0) as usize] = 0;
    q.push_back(start);
    while let Some((x, y)) = q.pop_front() {
        let cd = d[(y * m.w + x) as usize];
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let (nx, ny) = (x + dx, y + dy);
            if !m.inb(nx, ny) || !m.get(nx, ny).walkable() {
                continue;
            }
            let i = (ny * m.w + nx) as usize;
            if d[i] >= 0 {
                continue;
            }
            d[i] = cd + 1;
            q.push_back((nx, ny));
        }
    }
    d
}

/// Remove decorations (and water) that cut off any floor tile.
fn repair(m: &mut Map, entry: (i32, i32), floor: Tile) {
    for _ in 0..40 {
        let d = bfs_dist(m, entry);
        let mut changed = false;
        for y in 1..m.h - 1 {
            for x in 1..m.w - 1 {
                let t = m.get(x, y);
                if !t.walkable() || d[(y * m.w + x) as usize] >= 0 {
                    continue;
                }
                // an unreachable floor tile: open the blocking neighbor
                for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                    let (nx, ny) = (x + dx, y + dy);
                    let nt = m.get(nx, ny);
                    if !nt.walkable()
                        && !nt.is_wall()
                        && !matches!(
                            nt,
                            Tile::Void
                                | Tile::Shrine
                                | Tile::Brazier
                                | Tile::Pit
                                | Tile::BindingUrn
                                | Tile::Pool
                        )
                    {
                        m.set(nx, ny, floor);
                        changed = true;
                        break;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// Free floor tiles in a room, for things and creatures.
pub fn room_spots(d: &Dungeon, ri: usize) -> Vec<(i32, i32)> {
    let r = d.rooms[ri];
    let mut v = Vec::new();
    for y in r.y + 1..r.y + r.h - 1 {
        for x in r.x + 1..r.x + r.w - 1 {
            let t = d.map.get(x, y);
            if t.walkable()
                && t != Tile::StairsUp
                && (x, y) != (d.shrine.0, d.shrine.1 + 1)
                && (x - d.entry.0).abs() + (y - d.entry.1).abs() > 3
            {
                v.push((x, y));
            }
        }
    }
    v
}

/// Dig a small hidden room behind a cracked wall. Returns its center.
pub fn add_secret_room(d: &mut Dungeon, rng: &mut Rng) -> Option<(i32, i32)> {
    let floor = d.theme.floor();
    let wall = d.theme.wall();
    let candidates: Vec<usize> = d.order.clone();
    for _ in 0..60 {
        if candidates.is_empty() {
            return None;
        }
        let ri = candidates[rng.range(0, candidates.len() as i32) as usize];
        let r = d.rooms[ri];
        let dir = rng.range(0, 4);
        // (wall tile, connector tile, room center)
        let (wall_t, conn, center) = match dir {
            0 => ((r.x - 1, r.cy()), (r.x - 2, r.cy()), (r.x - 4, r.cy())),
            1 => (
                (r.x + r.w, r.cy()),
                (r.x + r.w + 1, r.cy()),
                (r.x + r.w + 3, r.cy()),
            ),
            2 => ((r.cx(), r.y - 1), (r.cx(), r.y - 2), (r.cx(), r.y - 4)),
            _ => (
                (r.cx(), r.y + r.h),
                (r.cx(), r.y + r.h + 1),
                (r.cx(), r.y + r.h + 3),
            ),
        };
        if !d.map.get(wall_t.0, wall_t.1).is_wall() {
            continue;
        }
        // the space must be untouched rock
        let mut free = true;
        for y in center.1 - 2..=center.1 + 2 {
            for x in center.0 - 2..=center.0 + 2 {
                let edge =
                    !d.map.inb(x, y) || x < 1 || y < 1 || x >= d.map.w - 1 || y >= d.map.h - 1;
                if edge || (d.map.get(x, y) != Tile::Void && !d.map.get(x, y).is_wall()) {
                    free = false;
                }
            }
        }
        let cn = d.map.get(conn.0, conn.1);
        if !free || (cn != Tile::Void && !cn.is_wall()) {
            continue;
        }
        for y in center.1 - 1..=center.1 + 1 {
            for x in center.0 - 1..=center.0 + 1 {
                d.map.set(x, y, floor);
            }
        }
        d.map.set(conn.0, conn.1, floor);
        d.map.set(wall_t.0, wall_t.1, Tile::CrackedWall);
        grow_walls(&mut d.map, wall);
        return Some(center);
    }
    None
}
