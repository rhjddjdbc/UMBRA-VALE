//! The vale after: a new open world every time you step into the morning.
//!
//! An island shaped by layered noise: elevation decides sea, beach, land,
//! hills and mountains; moisture decides meadow, woodland, forest and marsh.
//! Rivers run downhill to the sea with fords to cross them, and a
//! connectivity pass makes sure every piece of land can be reached. On top:
//! ruins with lore and chests, five sunstones, the Dawn Temple, shrines,
//! camps, animals and a few odd visitors.
//!
//! The drought plan: every tile that can dry out gets a threshold between 0
//! and 1. When the drought level passes it, the tile turns into its dry
//! form; when the level falls again (the water coming home) it turns back.
//! Shallow water and rivers go first, lakes shrink from the shore inward,
//! flowers wilt, bushes and leafy trees die, and at the very end the sea
//! draws back. A few deep pools never dry, so there is always water
//! somewhere. Things lie hidden on the lake beds. The largest lake that can
//! be reached on foot holds the wellspring, where part two begins.
//!
//! `env_at` gives the light for any time of day: dawn, day, dusk, night.

use crate::engine::{fbm, hashf, normalize, rgb, value_noise, Rgb, Rng};
use crate::entities::Kind;
use crate::quest::{self, Item, Loot, NpcId, SUNKEN_LORE, WILD_LORE};
use crate::sites::{self, Built, Site, SiteKind};
use crate::world::{bfs_reach, circle, path4, Map, MapId, Tile};

pub const WILD_W: i32 = 240;
pub const WILD_H: i32 = 150;
/// Seconds for one full day and night.
pub const DAY_LENGTH: f32 = 420.0;

pub struct Wild {
    pub map: Map,
    pub start: (i32, i32),
    pub creatures: Vec<(Kind, i32, i32)>,
    pub items: Vec<(Item, u32, i32, i32)>,
    pub shrines: Vec<(i32, i32)>,
    pub chests: Vec<(i32, i32, Loot)>,
    pub lore: Vec<(i32, i32, String)>,
    pub npcs: Vec<(NpcId, i32, i32)>,
    pub campfires: Vec<(i32, i32)>,
    pub altar: (i32, i32),
    pub temple_door: (i32, i32),
    /// where the last lake drains into the Wellspring
    pub spring: (i32, i32),
    /// dry land next to the spring lake
    pub spring_land: (i32, i32),
    /// pools that never dry
    pub pools: Vec<(i32, i32)>,
    pub dry: DryPlan,
    /// the handmade places (see `sites.rs`)
    pub sites: Vec<Site>,
    /// the center of Lowfold's lake, and its cells
    pub lowfold: (i32, i32),
    pub lowfold_cells: Vec<usize>,
    /// the pool that keeps the land green around it to the very end
    pub refuge: (i32, i32),
    /// where the pale fawn goes as the water leaves: the meadow, Lowfold,
    /// the last green, the wellspring steps
    pub fawn_path: Vec<(i32, i32)>,
}

/// How the world dries out (see the module comment).
pub struct DryPlan {
    /// the tiles as they were made
    pub orig: Vec<Tile>,
    /// what each tile becomes when it dries
    pub dry: Vec<Tile>,
    /// (threshold, tile index), sorted by threshold
    pub order: Vec<(f32, u32)>,
}

/// Never dries.
pub const NEVER: f32 = 9.0;

fn elevation(x: i32, y: i32, seed: u32) -> f32 {
    let nx = x as f32 / WILD_W as f32 * 2.0 - 1.0;
    let ny = y as f32 / WILD_H as f32 * 2.0 - 1.0;
    let d2 = nx * nx * 0.9 + ny * ny;
    fbm(x as f32 * 0.016, y as f32 * 0.02, seed, 5) * 1.15 - d2 * 0.55 + 0.12
}

fn moisture(x: i32, y: i32, seed: u32) -> f32 {
    fbm(x as f32 * 0.02 + 100.0, y as f32 * 0.02, seed ^ 0x55, 4)
}

fn land(t: Tile) -> bool {
    t.walkable() && t != Tile::Ford
}

pub fn generate(seed: u64) -> Wild {
    let mut rng = Rng::new(seed);
    let s = (seed as u32) ^ ((seed >> 32) as u32);
    let mut m = Map::new(MapId::Wild, WILD_W, WILD_H, Tile::Ocean);

    // Terrain.
    for y in 0..WILD_H {
        for x in 0..WILD_W {
            let e = elevation(x, y, s);
            let mo = moisture(x, y, s);
            let r = hashf(x, y, s ^ 0x11);
            let t = if e < 0.31 {
                Tile::Ocean
            } else if e < 0.345 {
                Tile::Sand
            } else if e > 0.84 {
                Tile::Snow
            } else if e > 0.77 {
                Tile::Mountain
            } else if e > 0.70 {
                if r < 0.10 {
                    Tile::Rock
                } else if r < 0.13 {
                    Tile::Pine
                } else {
                    Tile::Stone
                }
            } else if mo > 0.64 && e < 0.47 {
                if mo > 0.71 && hashf(x / 3, y / 3, s ^ 0x12) < 0.5 {
                    Tile::Lake
                } else if r < 0.25 {
                    Tile::Reeds
                } else {
                    Tile::Marsh
                }
            } else if mo > 0.57 {
                if r < 0.36 {
                    if e > 0.55 || hashf(x, y, s ^ 0x13) < 0.4 {
                        Tile::Pine
                    } else {
                        Tile::Oak
                    }
                } else if r < 0.40 {
                    if hashf(x, y, s ^ 0x14) < 0.75 {
                        Tile::BrownCap
                    } else {
                        Tile::GhostCap
                    }
                } else if r < 0.42 {
                    Tile::BerryBush
                } else {
                    Tile::ForestFloor
                }
            } else if mo > 0.49 {
                if r < 0.08 {
                    if hashf(x, y, s ^ 0x15) < 0.5 {
                        Tile::Birch
                    } else {
                        Tile::Oak
                    }
                } else if r < 0.11 {
                    Tile::BerryBush
                } else if r < 0.26 {
                    Tile::Flowers
                } else {
                    Tile::Meadow
                }
            } else if r < 0.02 {
                Tile::BerryBush
            } else if r < 0.03 {
                Tile::Rock
            } else if r < 0.28 {
                Tile::Flowers
            } else {
                Tile::Meadow
            };
            m.set(x, y, t);
        }
    }

    // Lakes in the lowlands.
    for y in 2..WILD_H - 2 {
        for x in 2..WILD_W - 2 {
            let e = elevation(x, y, s);
            let lk = fbm(x as f32 * 0.05, y as f32 * 0.05, s ^ 0x77, 3);
            if lk > 0.70 && (0.37..0.60).contains(&e) {
                m.set(x, y, Tile::Lake);
            }
        }
    }

    // Rivers, running downhill to the sea.
    let mut rivers = 0;
    let mut tries = 0;
    while rivers < 4 && tries < 400 {
        tries += 1;
        let (mut x, mut y) = (rng.range(20, WILD_W - 20), rng.range(15, WILD_H - 15));
        let e0 = elevation(x, y, s);
        if !(0.62..0.76).contains(&e0) {
            continue;
        }
        rivers += 1;
        let mut since_ford = 0;
        for _ in 0..500 {
            let t = m.get(x, y);
            if t == Tile::Ocean || (t == Tile::Lake && since_ford > 3) {
                break;
            }
            since_ford += 1;
            let ford = since_ford > 14 && rng.chance(0.25);
            if ford {
                since_ford = 0;
            }
            if !matches!(t, Tile::Mountain | Tile::Snow) {
                m.set(x, y, if ford { Tile::Ford } else { Tile::Lake });
            }
            let mut best = (f32::MAX, x, y);
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let (nx, ny) = (x + dx, y + dy);
                if !m.inb(nx, ny) {
                    continue;
                }
                let ne = elevation(nx, ny, s) + rng.f32() * 0.012;
                let wet = matches!(m.get(nx, ny), Tile::Lake | Tile::Ford);
                let ne = if wet && m.get(nx, ny) != Tile::Ocean {
                    ne + 0.05
                } else {
                    ne
                };
                if ne < best.0 {
                    best = (ne, nx, ny);
                }
            }
            x = best.1;
            y = best.2;
        }
    }

    // Reeds and sand around fresh water.
    let snap = m.tiles.clone();
    for y in 1..WILD_H - 1 {
        for x in 1..WILD_W - 1 {
            let t = snap[(y * WILD_W + x) as usize];
            if !matches!(
                t,
                Tile::Meadow | Tile::Flowers | Tile::Marsh | Tile::ForestFloor
            ) {
                continue;
            }
            let wet = [(0, -1), (1, 0), (0, 1), (-1, 0)]
                .iter()
                .any(|(dx, dy)| snap[((y + dy) * WILD_W + x + dx) as usize] == Tile::Lake);
            if wet {
                let r = hashf(x, y, s ^ 0x21);
                if r < 0.35 {
                    m.set(x, y, Tile::Reeds);
                } else if r < 0.55 {
                    m.set(x, y, Tile::Sand);
                }
            }
        }
    }

    // Two sides of the island with weather of their own: the windward heath
    // and the fen in the lee.
    let biome = regions(&mut m, s, &mut rng);

    // Where you wake: open meadow near the middle.
    let mut start = (WILD_W / 2, WILD_H / 2);
    'find: for r in 0..60 {
        for _ in 0..40 {
            let x = WILD_W / 2 + rng.range(-r, r + 1);
            let y = WILD_H / 2 + rng.range(-r / 2, r / 2 + 1);
            if matches!(m.get(x, y), Tile::Meadow | Tile::Flowers) {
                let mut ok = true;
                for dy in -3..=3 {
                    for dx in -3..=3 {
                        if !land(m.get(x + dx, y + dy)) && !m.get(x + dx, y + dy).has_object() {
                            ok = false;
                        }
                    }
                }
                if ok {
                    start = (x, y);
                    break 'find;
                }
            }
        }
    }
    circle(&mut m, start.0, start.1, 3.4, Tile::Meadow);

    // Lowfold, under its lake, in a quiet valley far from here.
    let (lfx, lfy, lf_cells) =
        sites::carve_lowfold(&mut m, start, s, &mut rng, &|x, y| elevation(x, y, s));

    // Every piece of land worth walking to is joined to the rest.
    connect_land(&mut m, start, &mut rng);
    // An old plank way across the fen, and the biome map for the regions.
    trackway(&mut m, &biome, start);
    m.biome = biome;

    let mut w = Wild {
        map: Map::new(MapId::Wild, 1, 1, Tile::Void),
        start,
        creatures: Vec::new(),
        items: Vec::new(),
        shrines: Vec::new(),
        chests: Vec::new(),
        lore: Vec::new(),
        npcs: Vec::new(),
        campfires: Vec::new(),
        altar: start,
        temple_door: start,
        spring: start,
        spring_land: start,
        pools: Vec::new(),
        dry: DryPlan {
            orig: Vec::new(),
            dry: Vec::new(),
            order: Vec::new(),
        },
        sites: vec![Site {
            kind: SiteKind::Lowfold,
            x: lfx,
            y: lfy,
        }],
        lowfold: (lfx, lfy),
        lowfold_cells: lf_cells,
        refuge: start,
        fawn_path: Vec::new(),
    };

    // The camp where you wake.
    m.set(start.0 + 2, start.1 - 1, Tile::Campfire);
    w.campfires.push((start.0 + 2, start.1 - 1));
    w.items
        .push((Item::FishingRod, 1, start.0 - 1, start.1 + 1));
    w.items.push((Item::Tinderbox, 1, start.0 + 1, start.1 + 1));
    w.items.push((Item::CookedMeat, 2, start.0, start.1 + 2));
    w.items.push((Item::Waterskin, 1, start.0 + 2, start.1 + 2));
    m.set(start.0 - 2, start.1 - 1, Tile::LoreStone);
    w.lore.push((
        start.0 - 2,
        start.1 - 1,
        "Scratched into the stone, in your own handwriting: YOU MADE IT. NOW LIVE.".to_string(),
    ));

    // The Dawn Temple, as far away as the land allows.
    let dist = bfs_dist(&m, start);
    let mut far = (start, 0);
    for y in 10..WILD_H - 10 {
        for x in 10..WILD_W - 10 {
            let d = dist[(y * WILD_W + x) as usize];
            if d > far.1 && matches!(m.get(x, y), Tile::Meadow | Tile::Flowers | Tile::Stone) {
                far = ((x, y), d);
            }
        }
    }
    let (tx, ty) = far.0;
    for y in ty - 6..=ty + 6 {
        for x in tx - 7..=tx + 7 {
            let border = (x - tx).abs() == 6 || (y - ty).abs() == 5;
            let inside = (x - tx).abs() <= 6 && (y - ty).abs() <= 5;
            if inside && border {
                m.set(x, y, Tile::RuinWall);
            } else if inside {
                m.set(x, y, Tile::TempleFloor);
            } else if (x - tx).abs() <= 7 && (y - ty).abs() <= 6 {
                m.set(x, y, Tile::Meadow);
            }
        }
    }
    for (px, py) in [
        (tx - 4, ty - 3),
        (tx + 4, ty - 3),
        (tx - 4, ty + 3),
        (tx + 4, ty + 3),
    ] {
        m.set(px, py, Tile::Pillar);
    }
    m.set(tx, ty, Tile::Altar);
    m.set(tx, ty + 5, Tile::TempleDoor);
    for y in ty + 6..=ty + 8 {
        if !land(m.get(tx, y)) {
            m.set(tx, y, Tile::Meadow);
        }
    }
    w.altar = (tx, ty);
    w.temple_door = (tx, ty + 5);
    // make sure the way to the door is open
    let front = (tx, ty + 6);
    for (x, y) in path_to_reach(&m, start, front) {
        if !land(m.get(x, y)) && m.get(x, y) != Tile::Ford {
            let t = m.get(x, y);
            m.set(
                x,
                y,
                if t.is_water() {
                    Tile::Ford
                } else {
                    Tile::Meadow
                },
            );
        }
    }

    // Helper: random reachable land far from things already placed.
    let reach = bfs_reach(&m, start);
    let mut taken: Vec<(i32, i32)> = vec![start, w.altar, (lfx, lfy)];
    let mut pick =
        |rng: &mut Rng, m: &Map, min_d: i32, filter: &dyn Fn(Tile) -> bool| -> Option<(i32, i32)> {
            for _ in 0..3000 {
                let x = rng.range(6, WILD_W - 6);
                let y = rng.range(6, WILD_H - 6);
                if !reach[(y * WILD_W + x) as usize] || !filter(m.get(x, y)) {
                    continue;
                }
                if taken
                    .iter()
                    .any(|&(tx, ty)| (tx - x).abs() + (ty - y).abs() < min_d)
                {
                    continue;
                }
                taken.push((x, y));
                return Some((x, y));
            }
            None
        };

    // Five sunstones, far apart, each in a ring of old pillars.
    let mut placed = 0;
    for min_d in [55, 45, 35, 25, 15] {
        while placed < 5 {
            let p = pick(&mut rng, &m, min_d, &|t| {
                matches!(
                    t,
                    Tile::Meadow
                        | Tile::Flowers
                        | Tile::Stone
                        | Tile::ForestFloor
                        | Tile::Sand
                        | Tile::Marsh
                        | Tile::Heath
                        | Tile::Bog
                )
            });
            let (x, y) = match p {
                Some(p) => p,
                None => break,
            };
            circle(&mut m, x, y, 2.2, Tile::Meadow);
            m.set(x, y, Tile::Pedestal);
            for (dx, dy) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
                m.set(x + dx, y + dy, Tile::Monolith);
            }
            w.items.push((Item::Sunstone, 1, x, y));
            placed += 1;
        }
    }

    // Ruins with lore, some with chests.
    let mut lore_order: Vec<usize> = (0..WILD_LORE.len()).collect();
    for i in (1..lore_order.len()).rev() {
        let j = rng.range(0, i as i32 + 1) as usize;
        lore_order.swap(i, j);
    }
    // (fewer than there were: the handmade places carry the story now)
    for k in 0..4 {
        let p = pick(&mut rng, &m, 30, &|t| {
            matches!(
                t,
                Tile::Meadow | Tile::Flowers | Tile::Stone | Tile::ForestFloor | Tile::Heath
            )
        });
        let (x, y) = match p {
            Some(p) => p,
            None => break,
        };
        for yy in y - 2..=y + 2 {
            for xx in x - 3..=x + 3 {
                let border = (xx - x).abs() == 3 || (yy - y).abs() == 2;
                if border && hashf(xx, yy, s ^ 0x31) < 0.6 && (xx, yy) != (x, y + 2) {
                    m.set(xx, yy, Tile::RuinWall);
                } else {
                    m.set(xx, yy, Tile::Stone);
                }
            }
        }
        m.set(x - 1, y, Tile::LoreStone);
        w.lore.push((
            x - 1,
            y,
            WILD_LORE[lore_order[k % lore_order.len()]].to_string(),
        ));
        if k % 2 == 0 {
            m.set(x + 1, y, Tile::Chest);
            w.chests.push((x + 1, y, chest_loot(&mut rng)));
        }
    }

    // Shrines and camps.
    for _ in 0..6 {
        if let Some((x, y)) = pick(&mut rng, &m, 30, &|t| {
            matches!(
                t,
                Tile::Meadow | Tile::Flowers | Tile::Stone | Tile::Sand | Tile::Heath
            )
        }) {
            circle(&mut m, x, y + 1, 1.3, Tile::Meadow);
            m.set(x, y, Tile::Shrine);
            w.shrines.push((x, y));
        }
    }
    for _ in 0..3 {
        if let Some((x, y)) = pick(&mut rng, &m, 30, &|t| {
            matches!(t, Tile::Meadow | Tile::Flowers | Tile::ForestFloor)
        }) {
            circle(&mut m, x, y, 2.0, Tile::Meadow);
            m.set(x, y, Tile::Campfire);
            w.campfires.push((x, y));
            m.set(x + 2, y, Tile::Chest);
            w.chests.push((x + 2, y, chest_loot(&mut rng)));
        }
    }

    // Visitors.
    if let Some((x, y)) = pick(&mut rng, &m, 30, &|t| {
        matches!(t, Tile::ForestFloor | Tile::Stone)
    }) {
        w.npcs.push((NpcId::LastShade, x, y));
    }
    // A bottle on a beach.
    for _ in 0..2000 {
        let x = rng.range(4, WILD_W - 4);
        let y = rng.range(4, WILD_H - 4);
        if m.get(x, y) == Tile::Sand
            && reach[(y * WILD_W + x) as usize]
            && [(0, -1), (1, 0), (0, 1), (-1, 0)]
                .iter()
                .any(|(dx, dy)| m.get(x + dx, y + dy) == Tile::Ocean)
        {
            w.items.push((Item::Bottle, 1, x, y));
            break;
        }
    }

    // The handmade places.
    let mut built = Built::default();
    let open = |t: Tile| {
        matches!(
            t,
            Tile::Meadow
                | Tile::Flowers
                | Tile::Stone
                | Tile::ForestFloor
                | Tile::Sand
                | Tile::Heath
        )
    };
    let grass = |t: Tile| matches!(t, Tile::Meadow | Tile::Flowers);
    let woods = |t: Tile| {
        matches!(
            t,
            Tile::ForestFloor
                | Tile::Pine
                | Tile::Oak
                | Tile::Birch
                | Tile::BrownCap
                | Tile::GhostCap
                | Tile::BerryBush
        )
    };
    let high = |t: Tile| {
        matches!(
            t,
            Tile::Stone | Tile::Rock | Tile::Meadow | Tile::Flowers | Tile::Heath
        )
    };
    let meadow = sites::find_area(&m, &reach, &mut taken, &mut rng, 26, 5, 3, 0.8, &grass)
        .or_else(|| sites::find_area(&m, &reach, &mut taken, &mut rng, 20, 5, 3, 0.6, &open))
        .unwrap_or((start.0 + 9, start.1 + 4));
    sites::build_meadow(&mut m, meadow.0, meadow.1, s, &mut built);
    w.npcs.push((NpcId::Fawn, meadow.0, meadow.1));
    w.sites.push(Site {
        kind: SiteKind::Meadow,
        x: meadow.0,
        y: meadow.1,
    });
    if let Some((x, y)) = sites::find_area(&m, &reach, &mut taken, &mut rng, 26, 4, 3, 0.85, &woods)
        .or_else(|| sites::find_area(&m, &reach, &mut taken, &mut rng, 22, 4, 3, 0.7, &open))
    {
        sites::build_camp(&mut m, x, y, &mut built);
        w.sites.push(Site {
            kind: SiteKind::Camp,
            x,
            y,
        });
    }
    if let Some((x, y)) = sites::find_area(&m, &reach, &mut taken, &mut rng, 26, 5, 5, 0.85, &open)
    {
        sites::build_chapel(&mut m, x, y, &mut built);
        w.sites.push(Site {
            kind: SiteKind::Chapel,
            x,
            y,
        });
    }
    if let Some((x, y)) = sites::find_area(&m, &reach, &mut taken, &mut rng, 26, 4, 4, 0.85, &open)
    {
        sites::build_circle(&mut m, x, y, s, &mut built);
        w.sites.push(Site {
            kind: SiteKind::Circle,
            x,
            y,
        });
    }
    // the watchtower wants high ground: try near the mountains first
    let mut tower = None;
    for _ in 0..60 {
        if let Some((x, y)) =
            sites::find_area(&m, &reach, &mut taken, &mut rng, 26, 7, 4, 0.8, &high)
        {
            let near_peaks = (-9..=9).any(|dy| {
                (-9..=9).any(|dx| matches!(m.get(x + dx, y + dy), Tile::Mountain | Tile::Snow))
            });
            if near_peaks || elevation(x, y, s) > 0.6 {
                tower = Some((x, y));
                break;
            }
            taken.pop();
        } else {
            break;
        }
    }
    let tower =
        tower.or_else(|| sites::find_area(&m, &reach, &mut taken, &mut rng, 24, 7, 4, 0.7, &open));
    if let Some((x, y)) = tower {
        sites::build_tower(&mut m, x, y, s);
        w.sites.push(Site {
            kind: SiteKind::Tower,
            x,
            y,
        });
    }
    let table = sites::carve_table(&mut m, &reach, &mut taken, &mut rng).or_else(|| {
        sites::find_area(&m, &reach, &mut taken, &mut rng, 26, 3, 3, 0.8, &woods)
            .or_else(|| sites::find_area(&m, &reach, &mut taken, &mut rng, 20, 3, 3, 0.6, &open))
            .map(|(x, y)| sites::build_hut(&mut m, x, y))
    });
    if let Some((x, y)) = table {
        w.sites.push(Site {
            kind: SiteKind::Table,
            x,
            y,
        });
    }
    for &(x, y, text) in built.lore.iter() {
        w.lore.push((x, y, text.to_string()));
    }
    for &(x, y) in built.chests.iter() {
        let loot = vec![(Item::Arrow, 10), (Item::Feather, 4), (Item::CookedMeat, 2)];
        w.chests.push((x, y, loot));
    }
    w.campfires.extend(built.campfires.iter().copied());
    for &(x, y) in built.deer.iter() {
        if land(m.get(x, y)) {
            w.creatures.push((Kind::Deer, x, y));
        }
    }

    // Nothing worth finding may be walled in: if a ruin's door opens onto
    // a thicket, cut a way.
    let mut points: Vec<(i32, i32)> = Vec::new();
    points.extend(w.chests.iter().map(|c| (c.0, c.1)));
    points.extend(w.lore.iter().map(|l| (l.0, l.1)));
    points.extend(w.items.iter().map(|i| (i.2, i.3)));
    points.extend(w.shrines.iter().copied());
    points.extend(
        w.sites
            .iter()
            .filter(|s| s.kind != SiteKind::Lowfold)
            .map(|s| (s.x, s.y)),
    );
    for (x, y) in points {
        open_way(&mut m, start, x, y);
    }

    // Animals.
    type SpawnRule<'a> = (Kind, usize, &'a dyn Fn(Tile) -> bool, i32);
    let table: [SpawnRule; 7] = [
        (
            Kind::Deer,
            30,
            &|t| {
                matches!(
                    t,
                    Tile::Meadow | Tile::Flowers | Tile::ForestFloor | Tile::Heath
                )
            },
            8,
        ),
        (
            Kind::Rabbit,
            26,
            &|t| matches!(t, Tile::Meadow | Tile::Flowers | Tile::Heath),
            6,
        ),
        (
            Kind::Fox,
            10,
            &|t| matches!(t, Tile::Meadow | Tile::ForestFloor | Tile::Heath),
            10,
        ),
        (
            Kind::Boar,
            12,
            &|t| matches!(t, Tile::ForestFloor | Tile::Marsh | Tile::Bog),
            14,
        ),
        (Kind::Bird, 22, &|t| land(t), 6),
        (
            Kind::Bear,
            5,
            &|t| matches!(t, Tile::ForestFloor | Tile::Stone),
            35,
        ),
        (
            Kind::Wolf,
            4,
            &|t| matches!(t, Tile::Stone | Tile::ForestFloor | Tile::Heath),
            30,
        ),
    ];
    for (kind, count, filter, min_from_start) in table.iter() {
        let mut n = 0;
        let mut guard = 0;
        while n < *count && guard < 4000 {
            guard += 1;
            let x = rng.range(4, WILD_W - 4);
            let y = rng.range(4, WILD_H - 4);
            if !reach[(y * WILD_W + x) as usize] || !filter(m.get(x, y)) {
                continue;
            }
            if (x - start.0).abs() + (y - start.1).abs() < *min_from_start {
                continue;
            }
            if *kind == Kind::Wolf {
                // wolves come in packs
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (-1, 0)] {
                    if land(m.get(x + dx, y + dy)) {
                        w.creatures.push((Kind::Wolf, x + dx, y + dy));
                    }
                }
            } else {
                w.creatures.push((*kind, x, y));
            }
            n += 1;
        }
    }

    plan_drought(&mut m, &mut w, s, &mut rng);
    w.map = m;
    w
}

/// Lake bodies (4-connected Lake tiles): (tiles, touches reachable land).
fn lakes(m: &Map, reach: &[bool]) -> Vec<(Vec<usize>, bool)> {
    let n = (m.w * m.h) as usize;
    let mut seen = vec![false; n];
    let mut out = Vec::new();
    for i in 0..n {
        if seen[i] || m.tiles[i] != Tile::Lake {
            continue;
        }
        let mut body = Vec::new();
        let mut touches = false;
        let mut q = std::collections::VecDeque::new();
        seen[i] = true;
        q.push_back(i);
        while let Some(j) = q.pop_front() {
            body.push(j);
            let (x, y) = (j as i32 % m.w, j as i32 / m.w);
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let (nx, ny) = (x + dx, y + dy);
                if !m.inb(nx, ny) {
                    continue;
                }
                let k = (ny * m.w + nx) as usize;
                if m.tiles[k] == Tile::Lake {
                    if !seen[k] {
                        seen[k] = true;
                        q.push_back(k);
                    }
                } else if reach[k] {
                    touches = true;
                }
            }
        }
        out.push((body, touches));
    }
    out
}

/// Distance of every water tile to the nearest dry land (land = 0).
fn water_depth(m: &Map) -> Vec<i32> {
    let n = (m.w * m.h) as usize;
    let mut d = vec![-1; n];
    let mut q = std::collections::VecDeque::new();
    for (i, di) in d.iter_mut().enumerate() {
        if !m.tiles[i].is_water() {
            *di = 0;
            q.push_back(i);
        }
    }
    while let Some(j) = q.pop_front() {
        let (x, y) = (j as i32 % m.w, j as i32 / m.w);
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let (nx, ny) = (x + dx, y + dy);
            if !m.inb(nx, ny) {
                continue;
            }
            let k = (ny * m.w + nx) as usize;
            if d[k] < 0 {
                d[k] = d[j] + 1;
                q.push_back(k);
            }
        }
    }
    d
}

fn plan_drought(m: &mut Map, w: &mut Wild, s: u32, rng: &mut Rng) {
    let reach = bfs_reach(m, w.start);
    let mut bodies = lakes(m, &reach);
    let depth = water_depth(m);
    let deepest =
        |body: &[usize]| -> usize { *body.iter().max_by_key(|&&i| depth[i]).unwrap_or(&0) };
    bodies.sort_by_key(|b| std::cmp::Reverse(b.0.len()));

    // Lowfold's lake is its own story: it is never the spring, never a pool
    // and has nothing sunken in it but the village.
    let mut lowfold = vec![false; (m.w * m.h) as usize];
    for &i in w.lowfold_cells.iter() {
        lowfold[i] = true;
    }
    let in_lowfold = |body: &[usize]| body.iter().any(|&i| lowfold[i]);

    // The spring: the largest lake you can walk to. If there is none, the
    // land gets one.
    let spring_body = bodies
        .iter()
        .position(|(b, t)| *t && b.len() >= 12 && !in_lowfold(b));
    let spring_idx = match spring_body {
        Some(k) => deepest(&bodies[k].0),
        None => {
            let mut spot = None;
            for _ in 0..4000 {
                let x = rng.range(12, WILD_W - 12);
                let y = rng.range(12, WILD_H - 12);
                if (x - w.start.0).abs() + (y - w.start.1).abs() < 30
                    || (x - w.lowfold.0).abs() + (y - w.lowfold.1).abs() < 24
                    || !reach[(y * WILD_W + x) as usize]
                {
                    continue;
                }
                if matches!(
                    m.get(x, y),
                    Tile::Meadow | Tile::Flowers | Tile::ForestFloor
                ) {
                    spot = Some((x, y));
                    break;
                }
            }
            let (x, y) = spot.unwrap_or((w.start.0 + 12, w.start.1));
            circle(m, x, y, 3.2, Tile::Lake);
            (y * WILD_W + x) as usize
        }
    };
    let depth = water_depth(m);
    w.spring = (spring_idx as i32 % WILD_W, spring_idx as i32 / WILD_W);
    // the dry shore next to it
    {
        let reach = bfs_reach(m, w.start);
        let (sx, sy) = w.spring;
        let mut best = (i32::MAX, w.start);
        for y in sy - 30..=sy + 30 {
            for x in sx - 30..=sx + 30 {
                if !m.inb(x, y) || !reach[(y * WILD_W + x) as usize] || !m.get(x, y).walkable() {
                    continue;
                }
                let d = (x - sx).abs() + (y - sy).abs();
                if d < best.0 {
                    best = (d, (x, y));
                }
            }
        }
        w.spring_land = best.1;
    }

    let n = (m.w * m.h) as usize;
    let mut thr = vec![NEVER; n];
    let mut dry = m.tiles.clone();
    let bodies = lakes(m, &bfs_reach(m, w.start));

    // Pools that never dry: the deep heart of up to four other lakes.
    let mut pool_set: Vec<usize> = Vec::new();
    let mut sorted: Vec<&(Vec<usize>, bool)> = bodies
        .iter()
        .filter(|(b, t)| *t && b.len() >= 6 && !in_lowfold(b))
        .collect();
    sorted.sort_by_key(|b| std::cmp::Reverse(b.0.len()));
    for (body, _) in sorted.iter() {
        if w.pools.len() >= 4 {
            break;
        }
        if body.contains(&spring_idx) {
            continue;
        }
        let c = deepest(body);
        let (cx, cy) = (c as i32 % WILD_W, c as i32 / WILD_W);
        if w.pools
            .iter()
            .any(|&(px, py)| (px - cx).abs() + (py - cy).abs() < 30)
        {
            continue;
        }
        if cx < 2 || cy < 2 || cx >= WILD_W - 2 || cy >= WILD_H - 2 {
            continue;
        }
        w.pools.push((cx, cy));
        for (dx, dy) in [(0, 0), (0, -1), (1, 0), (0, 1), (-1, 0)] {
            let k = ((cy + dy) * WILD_W + cx + dx) as usize;
            if m.tiles[k] == Tile::Lake {
                pool_set.push(k);
            }
        }
    }
    // Too few lakes: dig small ponds, far apart.
    let mut guard = 0;
    while w.pools.len() < 3 && guard < 4000 {
        guard += 1;
        let x = rng.range(10, WILD_W - 10);
        let y = rng.range(10, WILD_H - 10);
        let i = (y * WILD_W + x) as usize;
        if !reach[i]
            || !matches!(
                m.get(x, y),
                Tile::Meadow | Tile::Flowers | Tile::ForestFloor | Tile::Stone
            )
        {
            continue;
        }
        if w.pools
            .iter()
            .any(|&(px, py)| (px - x).abs() + (py - y).abs() < 35)
            || (x - w.start.0).abs() + (y - w.start.1).abs() < 12
            || (x - w.spring.0).abs() + (y - w.spring.1).abs() < 25
            || (x - w.lowfold.0).abs() + (y - w.lowfold.1).abs() < 20
        {
            continue;
        }
        let ok = (-2..=2).all(|dy| {
            (-2..=2).all(|dx| land(m.get(x + dx, y + dy)) && !m.get(x + dx, y + dy).has_object())
        });
        if !ok {
            continue;
        }
        w.pools.push((x, y));
        for (dx, dy) in [(0, 0), (0, -1), (1, 0), (0, 1), (-1, 0)] {
            m.set(x + dx, y + dy, Tile::Lake);
            pool_set.push(((y + dy) * WILD_W + x + dx) as usize);
        }
    }
    let depth2 = water_depth(m);
    let _ = depth;

    // Thresholds.
    for i in 0..n {
        let (x, y) = (i as i32 % WILD_W, i as i32 / WILD_W);
        let h = hashf(x, y, s ^ 0x7A);
        let t = m.tiles[i];
        let (k, d) = match t {
            Tile::Lake | Tile::Ford => {
                let dd = depth2[i].max(1) as f32;
                let k = 0.08 + 0.78 * (1.0 - (-(dd - 1.0) / 3.2).exp()) + (h - 0.5) * 0.06;
                (k, Tile::DryBed)
            }
            Tile::Marsh => (0.22 + 0.25 * h, Tile::DryBed),
            // the fen cracks: pools first, then the bog itself
            Tile::BogPool => (
                0.14 + 0.28 * h,
                if h < 0.03 {
                    Tile::Bones
                } else {
                    Tile::CrackedPeat
                },
            ),
            Tile::Bog => (0.30 + 0.28 * h, Tile::CrackedPeat),
            Tile::Reeds if m.biome.get(i) == Some(&2) => (0.26 + 0.25 * h, Tile::CrackedPeat),
            Tile::Reeds => (0.28 + 0.25 * h, Tile::DryBed),
            Tile::Flowers => (0.14 + 0.45 * h, Tile::Meadow),
            Tile::BerryBush => (0.42 + 0.30 * h, Tile::DeadBush),
            Tile::BrownCap | Tile::GhostCap => (0.30 + 0.30 * h, Tile::ForestFloor),
            Tile::Oak | Tile::Birch if h < 0.45 => (0.58 + 0.38 * (h / 0.45), Tile::DeadTree),
            Tile::Pine if h < 0.18 => (0.84 + 0.14 * (h / 0.18), Tile::DeadTree),
            Tile::Ocean => {
                // the sea draws back from the shore at the very end
                let dd = depth2[i];
                if dd <= 4 {
                    (0.86 + 0.03 * dd as f32 + 0.01 * h, Tile::Sand)
                } else {
                    (NEVER, t)
                }
            }
            _ => (NEVER, t),
        };
        thr[i] = k.clamp(0.02, NEVER);
        dry[i] = d;
    }
    for &k in &pool_set {
        thr[k] = NEVER;
        dry[k] = Tile::Lake;
    }
    // The spring lake drains last, and its heart is the wellspring.
    thr[spring_idx] = 0.995;

    // Lowfold's lake dies first, from the shore inward, and the village
    // stands up out of the mud. The land around it withers early too.
    let (lfx, lfy) = w.lowfold;
    let puddle = sites::lowfold_spot('~').map(|(dx, dy)| (lfx + dx, lfy + dy));
    for i in 0..n {
        let (x, y) = (i as i32 % WILD_W, i as i32 / WILD_W);
        if lowfold[i] {
            let dd = depth2[i].max(1) as f32;
            let h = hashf(x, y, s ^ 0x10F2);
            thr[i] = 0.10 + 0.21 * (1.0 - (-(dd - 1.0) / 2.0).exp()) + h * 0.02;
            dry[i] = sites::lowfold_tile(sites::lowfold_char(x - lfx, y - lfy));
            if Some((x, y)) == puddle {
                // a puddle by the well outlasts its lake
                thr[i] = 0.62;
            }
        } else if thr[i] < NEVER && !m.tiles[i].is_water() && (x - lfx).abs() + (y - lfy).abs() < 18
        {
            thr[i] *= 0.55;
        }
    }
    for ch in ['L', 'l'] {
        if let Some((dx, dy)) = sites::lowfold_spot(ch) {
            let text = if ch == 'L' {
                quest::LOWFOLD_SIGN
            } else {
                quest::LOWFOLD_LEDGER
            };
            w.lore.push((lfx + dx, lfy + dy, text.to_string()));
        }
    }
    if let Some((dx, dy)) = sites::lowfold_spot('c') {
        w.chests.push((
            lfx + dx,
            lfy + dy,
            vec![
                (Item::LanternOil, 1),
                (Item::GraveCoin, 2),
                (Item::Bitterroot, 2),
            ],
        ));
    }

    // The last green: the pool furthest from the spring keeps the land
    // around it alive to the very end.
    let refuge = w
        .pools
        .iter()
        .copied()
        .max_by_key(|&(px, py)| (px - w.spring.0).abs() + (py - w.spring.1).abs())
        .unwrap_or(w.spring_land);
    w.refuge = refuge;
    for y in refuge.1 - 8..=refuge.1 + 8 {
        for x in refuge.0 - 8..=refuge.0 + 8 {
            if !m.inb(x, y) {
                continue;
            }
            let i = (y * WILD_W + x) as usize;
            let d2 = (x - refuge.0).pow(2) + (y - refuge.1).pow(2);
            if d2 > 64 {
                continue;
            }
            let t = m.tiles[i];
            if lowfold[i] {
                continue;
            }
            // the pool itself, and every living thing around it
            let pool = t.is_water() && d2 <= 2;
            let green = !t.is_water() && t != Tile::Ford;
            if pool || green {
                thr[i] = NEVER;
                dry[i] = t;
            }
        }
    }
    let refuge_land = {
        let reach = bfs_reach(m, w.start);
        let mut best = (i32::MAX, w.spring_land);
        for y in refuge.1 - 5..=refuge.1 + 5 {
            for x in refuge.0 - 5..=refuge.0 + 5 {
                if m.inb(x, y)
                    && reach[(y * WILD_W + x) as usize]
                    && land(m.get(x, y))
                    && !m.get(x, y).has_object()
                {
                    let d = (x - refuge.0).abs() + (y - refuge.1).abs();
                    if d < best.0 {
                        best = (d, (x, y));
                    }
                }
            }
        }
        best.1
    };
    w.sites.push(Site {
        kind: SiteKind::Refuge,
        x: refuge.0,
        y: refuge.1,
    });

    // Things that lie on the lake beds, waiting for the water to leave.
    let mut lore_k = (s as usize) % SUNKEN_LORE.len();
    let mut placed = 0;
    for (body, touches) in bodies.iter() {
        if placed >= 4 || !*touches || body.len() < 10 || in_lowfold(body) {
            continue;
        }
        let mut spots: Vec<usize> = body
            .iter()
            .copied()
            .filter(|&i| {
                depth2[i] >= 2 && thr[i] < 0.8 && i != spring_idx && !pool_set.contains(&i)
            })
            .collect();
        if spots.len() < 3 {
            continue;
        }
        spots.sort_by_key(|&i| hash2_u(i as u32, s));
        let (a, b, c) = (spots[0], spots[1], spots[2]);
        let xy = |i: usize| (i as i32 % WILD_W, i as i32 / WILD_W);
        if placed % 2 == 0 {
            dry[a] = Tile::Chest;
            let (x, y) = xy(a);
            let mut loot = chest_loot(rng);
            loot.push((Item::Arrow, 4));
            w.chests.push((x, y, loot));
        } else {
            dry[a] = Tile::LoreStone;
            let (x, y) = xy(a);
            w.lore
                .push((x, y, SUNKEN_LORE[lore_k % SUNKEN_LORE.len()].to_string()));
            lore_k += 1;
        }
        dry[b] = Tile::Bones;
        dry[c] = Tile::Bones;
        placed += 1;
    }

    // The wellspring steps, on the shore by the spring.
    for (x, y) in sites::build_steps(m, w.start, w.spring_land, w.spring) {
        let i = (y * WILD_W + x) as usize;
        thr[i] = NEVER;
        dry[i] = m.tiles[i];
        if m.get(x, y) == Tile::LoreStone {
            w.lore.push((x, y, quest::STEPS_LORE.to_string()));
            w.sites.push(Site {
                kind: SiteKind::Steps,
                x,
                y,
            });
        }
    }

    // The pale fawn's way: the meadow, the puddle in Lowfold, the last
    // green, the steps.
    let meadow = w
        .sites
        .iter()
        .find(|s| s.kind == SiteKind::Meadow)
        .map(|s| (s.x, s.y))
        .unwrap_or(w.start);
    let by_well = puddle.map(|(x, y)| (x + 1, y)).unwrap_or(w.lowfold);
    w.fawn_path = vec![meadow, by_well, refuge_land, w.spring_land];

    let mut order: Vec<(f32, u32)> = (0..n)
        .filter(|&i| thr[i] < NEVER)
        .map(|i| (thr[i], i as u32))
        .collect();
    order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    w.dry = DryPlan {
        orig: m.tiles.clone(),
        dry,
        order,
    };
}

fn hash2_u(i: u32, s: u32) -> u32 {
    let mut h = i.wrapping_mul(0x9E37_79B1) ^ s.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}

fn chest_loot(rng: &mut Rng) -> Loot {
    let mut v = Vec::new();
    let pool = [
        (Item::Arrow, 6),
        (Item::Bitterroot, 2),
        (Item::AnimalFat, 2),
        (Item::CookedMeat, 2),
        (Item::LanternOil, 1),
        (Item::Berries, 4),
        (Item::Feather, 3),
    ];
    for _ in 0..2 {
        let (it, n) = pool[rng.range(0, pool.len() as i32) as usize];
        v.push((it, n));
    }
    v
}

fn bfs_dist(m: &Map, start: (i32, i32)) -> Vec<i32> {
    let mut d = vec![-1; (m.w * m.h) as usize];
    let mut q = std::collections::VecDeque::new();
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

/// Path from the nearest reachable tile to `target` (for cutting a way).
fn path_to_reach(m: &Map, start: (i32, i32), target: (i32, i32)) -> Vec<(i32, i32)> {
    let reach = bfs_reach(m, start);
    if m.inb(target.0, target.1) && reach[(target.1 * m.w + target.0) as usize] {
        return Vec::new();
    }
    let mut best = start;
    let mut bd = i32::MAX;
    for y in 0..m.h {
        for x in 0..m.w {
            if reach[(y * m.w + x) as usize] {
                let d = (x - target.0).abs() + (y - target.1).abs();
                if d < bd {
                    bd = d;
                    best = (x, y);
                }
            }
        }
    }
    path4(best, target)
}

/// The windward heath and the fen. A random axis across the island: at one
/// end the wind comes off the sea and only heather, stones and leaning
/// thorns are left; at the other the land sinks into bog, pools and reeds.
/// The middle stays as it was. Returns the biome of every tile (0 the vale,
/// 1 the heath, 2 the fen).
fn regions(m: &mut Map, s: u32, rng: &mut Rng) -> Vec<u8> {
    let n = (m.w * m.h) as usize;
    let mut biome = vec![0u8; n];
    let ang = rng.f32() * std::f32::consts::TAU;
    let (ax, ay) = (ang.cos(), ang.sin());
    for y in 1..m.h - 1 {
        for x in 1..m.w - 1 {
            let t = m.get(x, y);
            if matches!(
                t,
                Tile::Ocean | Tile::Lake | Tile::Ford | Tile::Mountain | Tile::Snow
            ) {
                continue;
            }
            let nx = (x - m.w / 2) as f32 / (m.w / 2) as f32;
            let ny = (y - m.h / 2) as f32 / (m.h / 2) as f32;
            let wobble = (fbm(x as f32 * 0.03, y as f32 * 0.03, s ^ 0x4EA7, 3) - 0.5) * 0.3;
            let p = nx * ax + ny * ay + wobble;
            let i = (y * m.w + x) as usize;
            let h = hashf(x, y, s ^ 0x4EA8);
            if p > 0.42 {
                biome[i] = 1;
                let new = match t {
                    Tile::Stone | Tile::Rock | Tile::Sand => t,
                    Tile::Pine | Tile::Oak | Tile::Birch => {
                        if h < 0.18 {
                            Tile::Thorn
                        } else {
                            Tile::Heath
                        }
                    }
                    _ => {
                        if h < 0.022 {
                            Tile::Boulder
                        } else if h < 0.028 {
                            Tile::Cairn
                        } else if h < 0.034 {
                            Tile::Thorn
                        } else {
                            Tile::Heath
                        }
                    }
                };
                m.set(x, y, new);
            } else if p < -0.42 {
                biome[i] = 2;
                if t == Tile::Sand || t == Tile::Stone {
                    continue;
                }
                let pool = value_noise(x as f32 * 0.21, y as f32 * 0.21, s ^ 0x4EA9);
                let new = if pool > 0.64 {
                    Tile::BogPool
                } else if (matches!(t, Tile::Pine | Tile::Oak | Tile::Birch) && h < 0.25)
                    || h < 0.012
                {
                    // drowned trees, where the forest went under
                    Tile::Snag
                } else if h < 0.2 || t == Tile::Reeds {
                    Tile::Reeds
                } else {
                    Tile::Bog
                };
                m.set(x, y, new);
            }
        }
    }
    biome
}

/// An old plank way through the middle of the fen, so it can be crossed
/// without wading.
fn trackway(m: &mut Map, biome: &[u8], start: (i32, i32)) {
    let mut sx = 0i64;
    let mut sy = 0i64;
    let mut count = 0i64;
    for (i, &b) in biome.iter().enumerate() {
        if b == 2 {
            sx += (i as i32 % m.w) as i64;
            sy += (i as i32 / m.w) as i64;
            count += 1;
        }
    }
    if count < 40 {
        return;
    }
    let (mx, my) = ((sx / count) as i32, (sy / count) as i32);
    // the fen tile nearest its middle (a fen can be shaped like a crescent)
    let mut best = (i32::MAX, (mx, my));
    for (i, &b) in biome.iter().enumerate() {
        if b == 2 {
            let (x, y) = (i as i32 % m.w, i as i32 / m.w);
            let d = (x - mx).abs() + (y - my).abs();
            if d < best.0 {
                best = (d, (x, y));
            }
        }
    }
    let (cx, cy) = best.1;
    // from the fen's heart toward where you woke, as far as the fen goes
    let (dx, dy) = ((start.0 - cx) as f32, (start.1 - cy) as f32);
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let (ux, uy) = (dx / len, dy / len);
    let mut a = (cx, cy);
    let mut b = (cx, cy);
    for k in 0..60 {
        let p = (cx + (ux * k as f32) as i32, cy + (uy * k as f32) as i32);
        if !m.inb(p.0, p.1) || biome[(p.1 * m.w + p.0) as usize] != 2 {
            break;
        }
        b = p;
    }
    for k in 0..60 {
        let p = (cx - (ux * k as f32) as i32, cy - (uy * k as f32) as i32);
        if !m.inb(p.0, p.1) || biome[(p.1 * m.w + p.0) as usize] != 2 {
            break;
        }
        a = p;
    }
    for (x, y) in path4(a, b) {
        if matches!(
            m.get(x, y),
            Tile::Bog | Tile::BogPool | Tile::Reeds | Tile::Snag | Tile::Marsh
        ) {
            m.set(x, y, Tile::Bridge);
        }
    }
}

/// Make sure something at (x, y) can be walked up to from the start; if
/// not, cut the shortest straight way to its nearest free side.
fn open_way(m: &mut Map, start: (i32, i32), x: i32, y: i32) {
    let reach = bfs_reach(m, start);
    let at = |x: i32, y: i32| m.inb(x, y) && reach[(y * m.w + x) as usize];
    if at(x, y)
        || [(0, 1), (1, 0), (-1, 0), (0, -1)]
            .iter()
            .any(|&(dx, dy)| at(x + dx, y + dy))
    {
        return;
    }
    // the free side (or the spot itself) nearest to where you can walk
    let mut sides: Vec<(i32, i32)> = vec![(x, y)];
    sides.extend([(x, y + 1), (x + 1, y), (x - 1, y), (x, y - 1)]);
    let target = sides
        .into_iter()
        .filter(|&(sx, sy)| m.get(sx, sy).walkable())
        .min_by_key(|&(sx, sy)| {
            let mut best = i32::MAX;
            for yy in (sy - 12).max(0)..(sy + 13).min(m.h) {
                for xx in (sx - 12).max(0)..(sx + 13).min(m.w) {
                    if reach[(yy * m.w + xx) as usize] {
                        best = best.min((xx - sx).abs() + (yy - sy).abs());
                    }
                }
            }
            best
        });
    let target = match target {
        Some(t) => t,
        None => {
            // no free side at all: make one below
            m.set(x, y + 1, Tile::Meadow);
            (x, y + 1)
        }
    };
    for (px, py) in path_to_reach(m, start, target) {
        let t = m.get(px, py);
        if t.walkable() || (px, py) == (x, y) {
            continue;
        }
        m.set(
            px,
            py,
            if t.is_water() {
                Tile::Ford
            } else {
                Tile::Meadow
            },
        );
    }
}

/// Join every sizeable piece of land to the land you start on, with fords
/// across water and passes through rock.
fn connect_land(m: &mut Map, start: (i32, i32), rng: &mut Rng) {
    for _ in 0..40 {
        let reach = bfs_reach(m, start);
        // find an unreached land tile that belongs to a big enough island
        let mut target = None;
        let mut seen = vec![false; (m.w * m.h) as usize];
        'scan: for y in 2..m.h - 2 {
            for x in 2..m.w - 2 {
                let i = (y * m.w + x) as usize;
                if reach[i] || seen[i] || !m.get(x, y).walkable() {
                    continue;
                }
                // measure this component
                let mut q = std::collections::VecDeque::new();
                q.push_back((x, y));
                seen[i] = true;
                let mut size = 0;
                while let Some((cx, cy)) = q.pop_front() {
                    size += 1;
                    for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                        let (nx, ny) = (cx + dx, cy + dy);
                        if !m.inb(nx, ny) {
                            continue;
                        }
                        let j = (ny * m.w + nx) as usize;
                        if seen[j] || !m.get(nx, ny).walkable() {
                            continue;
                        }
                        seen[j] = true;
                        q.push_back((nx, ny));
                    }
                }
                if size >= 25 {
                    target = Some((x, y));
                    break 'scan;
                }
            }
        }
        let t = match target {
            Some(t) => t,
            None => return,
        };
        for (x, y) in path_to_reach(m, start, t) {
            let cur = m.get(x, y);
            if cur.walkable() {
                continue;
            }
            let new = if cur.is_water() {
                Tile::Ford
            } else if matches!(cur, Tile::Mountain | Tile::Snow | Tile::Rock) {
                Tile::Stone
            } else if rng.chance(0.5) {
                Tile::ForestFloor
            } else {
                Tile::Meadow
            };
            m.set(x, y, new);
        }
    }
}

// ---------------------------------------------------------------------------
// Light through the day
// ---------------------------------------------------------------------------

pub struct Env {
    /// 0 = night, 1 = full day
    pub day: f32,
    pub sky: Rgb,
    pub sun: Rgb,
    pub sun_dir: [f32; 3],
    pub name: &'static str,
}

/// Hour of the day (0..24) for a day fraction (0 = dawn).
pub fn hour(t: f32) -> f32 {
    (6.0 + t * 24.0) % 24.0
}

pub fn env_at(t: f32) -> Env {
    let t = t.rem_euclid(1.0);
    // (time, sky, sun, daylight)
    let keys: [(f32, Rgb, Rgb, f32); 9] = [
        (0.00, rgb(0.30, 0.26, 0.36), rgb(0.55, 0.36, 0.30), 0.45),
        (0.06, rgb(0.62, 0.62, 0.66), rgb(0.85, 0.72, 0.55), 0.85),
        (0.15, rgb(0.72, 0.76, 0.80), rgb(0.95, 0.90, 0.80), 1.0),
        (0.50, rgb(0.72, 0.76, 0.80), rgb(0.95, 0.90, 0.80), 1.0),
        (0.56, rgb(0.50, 0.36, 0.38), rgb(0.85, 0.45, 0.25), 0.6),
        (0.62, rgb(0.12, 0.10, 0.18), rgb(0.10, 0.05, 0.06), 0.15),
        (0.66, rgb(0.02, 0.025, 0.05), rgb(0.03, 0.035, 0.06), 0.0),
        (0.94, rgb(0.02, 0.025, 0.05), rgb(0.03, 0.035, 0.06), 0.0),
        (1.00, rgb(0.30, 0.26, 0.36), rgb(0.55, 0.36, 0.30), 0.45),
    ];
    let mut i = 0;
    while i + 1 < keys.len() && keys[i + 1].0 < t {
        i += 1;
    }
    let (t0, s0, u0, d0) = keys[i];
    let (t1, s1, u1, d1) = keys[(i + 1).min(keys.len() - 1)];
    let k = if t1 > t0 {
        ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let day = d0 + (d1 - d0) * k;
    let p = (t / 0.62).clamp(0.0, 1.0);
    let a = p * std::f32::consts::PI;
    let sun_dir = if day > 0.05 {
        normalize([a.cos() * 0.8, -0.35, 0.5 + 0.7 * a.sin()])
    } else {
        normalize([-0.4, -0.5, 0.8])
    };
    let name = if !(0.06..=0.95).contains(&t) {
        "DAWN"
    } else if t < 0.15 {
        "MORNING"
    } else if t < 0.52 {
        "DAY"
    } else if t < 0.62 {
        "DUSK"
    } else {
        "NIGHT"
    };
    Env {
        day,
        sky: s0.lerp(s1, k),
        sun: u0.lerp(u1, k),
        sun_dir,
        name,
    }
}

/// Soft drifting cloud shadows (0 = clear, 1 = deep shade).
pub fn cloud(wx: f32, wy: f32, t: f32) -> f32 {
    let n = value_noise(wx * 0.012 + t * 0.02, wy * 0.016, 909) * 0.7
        + value_noise(wx * 0.03 - t * 0.01, wy * 0.03, 910) * 0.3;
    ((n - 0.55) * 4.0).clamp(0.0, 1.0)
}
