//! Painting the world into the G-buffer: flat ground (the base pass) and
//! everything that sticks up (the object pass, depth sorted by the caller).
//! Also the big set pieces: the Hollow Spire, Ysh in its pit, Nhal in its
//! pool, tentacle strikes and telegraphed floor attacks.
//!
//! In the open world the drought is painted too: grass goes from green to
//! straw to brown in patches, leaves yellow, lakes turn murky, fish crowd
//! the shrinking water, then float, then lie on the cracked mud.

use crate::num::fract;
use std::f32::consts::TAU;

use crate::engine::*;
use crate::game::Game;
use crate::world::{Map, MapId, Region, Tile};

const SHRINE_FLAME: Rgb = rgb(0.55, 0.74, 0.86);

fn side(dx: f32) -> [f32; 3] {
    normalize([dx, 0.25, 0.9])
}

/// How far the drought has reached this spot (0 = green, 1 = dead).
pub fn dry_k(g: &Game, wx: i32, wy: i32) -> f32 {
    if g.cur != MapId::Wild || g.drought <= 0.0 {
        return 0.0;
    }
    let mut local = 0.12 + 0.62 * value_noise(wx as f32 * 0.018, wy as f32 * 0.018, 77);
    let (tx, ty) = (wx.div_euclid(4), wy.div_euclid(4));
    // the valley around Lowfold withers first
    let (lx, ly) = g.lowfold;
    let dl = ((tx - lx).abs() + (ty - ly).abs()) as f32;
    if dl < 24.0 {
        local *= 1.0 - 0.6 * (1.0 - smoothstep(12.0, 24.0, dl));
    }
    // the last green, around the pool that never dries, holds out to the end
    let (rx, ry) = g.refuge;
    let dr2 = ((tx - rx).pow(2) + (ty - ry).pow(2)) as f32;
    if dr2 < 110.0 {
        let k = 1.0 - smoothstep(40.0, 110.0, dr2);
        local += (1.35 - local) * k;
    }
    smoothstep(local - 0.16, local + 0.16, g.drought)
}

/// Green to straw to dead brown.
fn wither(c: Rgb, k: f32) -> Rgb {
    if k <= 0.0 {
        return c;
    }
    let straw = rgb(
        0.56 * (0.6 + c.luma()),
        0.48 * (0.6 + c.luma()),
        0.27 * (0.6 + c.luma()),
    );
    let dead = rgb(0.38, 0.30, 0.21) * (0.7 + c.luma());
    if k < 0.6 {
        c.lerp(straw, k / 0.6)
    } else {
        straw.lerp(dead, (k - 0.6) / 0.4)
    }
}

// ---------------------------------------------------------------------------
// Ground colors
// ---------------------------------------------------------------------------

fn story_ground(tile: Tile, reg: Region, wx: i32, wy: i32) -> Rgb {
    let n = hashf(wx, wy, 7);
    let p = value_noise(wx as f32 * 0.09, wy as f32 * 0.09, 13);
    let p2 = value_noise(wx as f32 * 0.31, wy as f32 * 0.31, 17);
    let base = if tile == Tile::Ash || reg == Region::Blight {
        rgb(0.23, 0.23, 0.24).lerp(rgb(0.30, 0.29, 0.29), p)
    } else {
        match reg {
            Region::Village => {
                if tile == Tile::Dirt {
                    rgb(0.25, 0.22, 0.18).lerp(rgb(0.20, 0.18, 0.15), p)
                } else {
                    rgb(0.26, 0.27, 0.19).lerp(rgb(0.20, 0.22, 0.16), p)
                }
            }
            Region::Duskwood | Region::Mere => {
                if tile == Tile::Grass {
                    rgb(0.18, 0.25, 0.17).lerp(rgb(0.14, 0.20, 0.14), p)
                } else {
                    rgb(0.12, 0.15, 0.11).lerp(rgb(0.16, 0.14, 0.11), p)
                }
            }
            Region::Hills => rgb(0.20, 0.19, 0.18).lerp(rgb(0.25, 0.22, 0.20), p),
            _ => rgb(0.16, 0.17, 0.18),
        }
    };
    let mut c = base * (0.9 + 0.2 * p2);
    if n < 0.12 {
        c = c * 1.25;
    } else if n > 0.92 {
        c = c * 0.7;
    }
    c
}

fn wild_ground(g: &Game, tile: Tile, wx: i32, wy: i32) -> Rgb {
    let n = hashf(wx, wy, 7);
    let p = value_noise(wx as f32 * 0.07, wy as f32 * 0.07, 113);
    let p2 = value_noise(wx as f32 * 0.29, wy as f32 * 0.29, 117);
    let k = dry_k(g, wx, wy);
    let mut c = match tile {
        Tile::Meadow | Tile::Flowers | Tile::Grass => {
            wither(rgb(0.31, 0.47, 0.21).lerp(rgb(0.25, 0.40, 0.18), p), k)
        }
        Tile::ForestFloor | Tile::BrownCap | Tile::GhostCap => wither(
            rgb(0.19, 0.29, 0.15).lerp(rgb(0.24, 0.27, 0.15), p),
            k * 0.85,
        ),
        Tile::Sand => rgb(0.70, 0.64, 0.47).lerp(rgb(0.62, 0.56, 0.42), p),
        Tile::Stone | Tile::Pedestal => rgb(0.46, 0.46, 0.45).lerp(rgb(0.38, 0.38, 0.39), p),
        Tile::Marsh | Tile::Reeds => {
            wither(rgb(0.24, 0.33, 0.21).lerp(rgb(0.20, 0.28, 0.20), p), k)
        }
        Tile::Ash => rgb(0.24, 0.23, 0.22).lerp(rgb(0.30, 0.29, 0.28), p),
        Tile::DryBed => rgb(0.47, 0.38, 0.27).lerp(rgb(0.42, 0.33, 0.24), p),
        // tawny wind-flattened grass, rust bracken, a little heather
        Tile::Heath => {
            let bracken = value_noise(wx as f32 * 0.16, wy as f32 * 0.16, 131);
            let heather = value_noise(wx as f32 * 0.21 + 9.0, wy as f32 * 0.21, 132);
            let mut c = rgb(0.44, 0.42, 0.25).lerp(rgb(0.37, 0.36, 0.22), p);
            if bracken > 0.64 {
                c = c.lerp(rgb(0.50, 0.31, 0.16), (bracken - 0.64) * 2.4);
            }
            if heather > 0.7 {
                c = c.lerp(rgb(0.37, 0.27, 0.30), (heather - 0.7) * 2.5);
            }
            // gusts running over the grass
            let gust = ((wx as f32 * 0.45 - wy as f32 * 0.12 - g.time * 5.0).sin()
                * (wy as f32 * 0.31 + g.time * 0.7).sin())
            .max(0.0);
            c = c * (1.0 + 0.12 * gust);
            wither(c, k * 0.7)
        }
        // black peat, moss, standing wet
        Tile::Bog => {
            let moss = value_noise(wx as f32 * 0.19, wy as f32 * 0.19, 133);
            let c = rgb(0.17, 0.19, 0.12)
                .lerp(rgb(0.22, 0.25, 0.13), p)
                .lerp(rgb(0.30, 0.38, 0.16), (moss - 0.55).max(0.0) * 1.6);
            c.lerp(rgb(0.24, 0.19, 0.13), k * 0.8)
        }
        Tile::CrackedPeat => rgb(0.27, 0.21, 0.15).lerp(rgb(0.22, 0.17, 0.12), p),
        Tile::TempleFloor => rgb(0.62, 0.60, 0.54),
        _ => rgb(0.30, 0.42, 0.20),
    };
    c = c * (0.9 + 0.2 * p2);
    if n < 0.10 {
        c = c * 1.15;
    } else if n > 0.93 {
        c = c * 0.78;
    }
    c
}

/// The Black Mere and the flooded nave: dark, slow water.
fn dark_water(wx: i32, wy: i32, t: f32) -> Rgb {
    let w1 = value_noise(wx as f32 * 0.25 + t * 0.35, wy as f32 * 0.5, 61);
    let w2 = value_noise(wx as f32 * 0.6 - t * 0.2, wy as f32 * 0.9 + t * 0.1, 62);
    rgb(0.028, 0.042, 0.056).lerp(rgb(0.07, 0.10, 0.12), w1 * 0.7 + w2 * 0.3)
}

/// Lakes and the sea of the open world; lakes get murky in the drought.
fn bright_water(g: &Game, wx: i32, wy: i32, t: f32, ocean: bool) -> Rgb {
    let w1 = value_noise(wx as f32 * 0.22 + t * 0.30, wy as f32 * 0.45, 161);
    let w2 = value_noise(wx as f32 * 0.55 - t * 0.18, wy as f32 * 0.8 + t * 0.12, 162);
    let m = w1 * 0.7 + w2 * 0.3;
    if ocean {
        rgb(0.05, 0.13, 0.25).lerp(rgb(0.10, 0.22, 0.34), m)
    } else {
        let mut murk = smoothstep(0.3, 0.9, g.drought);
        // the pool of the last green stays clear
        let (rx, ry) = g.refuge;
        let (tx, ty) = (wx.div_euclid(4), wy.div_euclid(4));
        if (tx - rx).abs() <= 3 && (ty - ry).abs() <= 3 {
            murk = 0.0;
        }
        let clear = rgb(0.10, 0.24, 0.30).lerp(rgb(0.16, 0.32, 0.36), m);
        let foul = rgb(0.17, 0.20, 0.12).lerp(rgb(0.22, 0.24, 0.14), m);
        clear.lerp(foul, murk)
    }
}

fn road_color(reg: Region, wx: i32, wy: i32) -> Rgb {
    let row = wy.div_euclid(2);
    let shift = row.rem_euclid(2);
    let col = (wx + shift).div_euclid(2);
    let hc = hashf(col, row, 31);
    let lx = (wx + shift).rem_euclid(2);
    let ly = wy.rem_euclid(2);
    let stone = rgb(0.31, 0.31, 0.33) * (0.78 + 0.4 * hc);
    let mut c = if lx == 0 && ly == 0 && hc < 0.75 {
        rgb(0.12, 0.12, 0.13)
    } else {
        stone
    };
    match reg {
        Region::Duskwood | Region::Mere | Region::Hills => {
            let moss = value_noise(wx as f32 * 0.2, wy as f32 * 0.2, 33);
            if moss > 0.55 {
                c = c.lerp(rgb(0.16, 0.22, 0.14), ((moss - 0.55) * 3.0).min(0.85));
            }
            if hc > 0.9 {
                c = rgb(0.15, 0.17, 0.13);
            }
        }
        Region::Blight => c = c.lerp(rgb(0.27, 0.27, 0.28), 0.45),
        _ => {}
    }
    c
}

fn plaza_color(wx: i32, wy: i32) -> Rgb {
    let row = wy.div_euclid(3);
    let off = (hashf(0, row, 50) * 4.0) as i32;
    let col = (wx + off).div_euclid(4);
    let lx = (wx + off).rem_euclid(4);
    let ly = wy.rem_euclid(3);
    let hs = hashf(col, row, 51);
    if lx == 0 || ly == 0 {
        return rgb(0.17, 0.17, 0.18) * (0.85 + 0.3 * hashf(wx, wy, 54));
    }
    let mut c = rgb(0.30, 0.30, 0.32) * (0.82 + 0.32 * hs);
    if hashf(wx, wy, 52) < 0.07 {
        c = c * 0.7;
    }
    if hs > 0.8 && hashf(wx, wy, 53) < 0.35 {
        c = c.lerp(rgb(0.22, 0.28, 0.20), 0.5);
    }
    c
}

/// Flagstones for crypts, naves and the Wellspring.
fn flag_floor(wx: i32, wy: i32, base: Rgb, seed: u32) -> Rgb {
    let row = wy.div_euclid(3);
    let off = (hashf(1, row, seed) * 3.0) as i32;
    let col = (wx + off).div_euclid(3 + (row & 1));
    let hs = hashf(col, row, seed ^ 5);
    let lx = (wx + off).rem_euclid(3 + (row & 1));
    let ly = wy.rem_euclid(3);
    if lx == 0 || ly == 0 {
        return base * 0.55;
    }
    let mut c = base * (0.82 + 0.34 * hs);
    if hashf(wx, wy, seed ^ 9) < 0.06 {
        c = c * 0.72;
    }
    c
}

/// Dry mud, cracked into plates.
fn cracked(wx: i32, wy: i32, base: Rgb) -> Rgb {
    let a = value_noise(wx as f32 * 0.33, wy as f32 * 0.33, 501);
    let b = value_noise(wx as f32 * 0.33 + 7.1, wy as f32 * 0.33 - 3.3, 502);
    let ridge = ((a - b).abs() * 9.0).min(1.0);
    let mut c = base * (0.88 + 0.22 * hashf(wx, wy, 503));
    if ridge < 0.16 {
        c = c * 0.45;
    }
    c
}

/// The ground drawn under an object or a special tile.
fn under(map: &Map, tx: i32, ty: i32) -> Tile {
    match map.id {
        MapId::Barrow => Tile::CryptFloor,
        MapId::Nave => Tile::NaveFloor,
        MapId::Mine => Tile::MineFloor,
        MapId::Spire => Tile::SpireFloor,
        MapId::Deep => Tile::DeepFloor,
        MapId::Wild => {
            let mut best = Tile::Meadow;
            for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                let t = map.get(tx + dx, ty + dy);
                match t {
                    Tile::ForestFloor | Tile::BrownCap | Tile::GhostCap => {
                        return Tile::ForestFloor
                    }
                    Tile::Sand
                    | Tile::Stone
                    | Tile::DryBed
                    | Tile::TempleFloor
                    | Tile::Marsh
                    | Tile::Heath
                    | Tile::Bog
                    | Tile::CrackedPeat => best = t,
                    _ => {}
                }
            }
            best
        }
        MapId::Over => match map.region(tx, ty) {
            Region::Village => Tile::Grass,
            Region::Blight => Tile::Ash,
            _ => Tile::Dirt,
        },
    }
}

// ---------------------------------------------------------------------------
// The base pass
// ---------------------------------------------------------------------------

fn fill(gb: &mut GBuffer, tx: i32, ty: i32, f: impl Fn(i32, i32) -> Rgb) {
    for j in 0..4 {
        for i in 0..4 {
            let (wx, wy) = (tx * 4 + i, ty * 4 + j);
            gb.ground(wx, wy, f(wx, wy));
        }
    }
}

fn floor_px(g: &Game, map: &Map, tile: Tile, wx: i32, wy: i32) -> Rgb {
    match tile {
        Tile::CryptFloor => flag_floor(wx, wy, rgb(0.20, 0.19, 0.18), 201),
        Tile::NaveFloor => {
            let mut c = flag_floor(wx, wy, rgb(0.16, 0.20, 0.20), 211);
            if value_noise(wx as f32 * 0.2, wy as f32 * 0.2, 212) > 0.7 {
                c = c.lerp(rgb(0.10, 0.16, 0.13), 0.5);
            }
            c
        }
        Tile::MineFloor | Tile::Rail => {
            let p = value_noise(wx as f32 * 0.15, wy as f32 * 0.15, 221);
            rgb(0.20, 0.17, 0.14).lerp(rgb(0.24, 0.20, 0.17), p) * (0.85 + 0.3 * hashf(wx, wy, 222))
        }
        Tile::DeepFloor | Tile::BrokenUrn => flag_floor(wx, wy, rgb(0.30, 0.33, 0.35), 231),
        Tile::SpireFloor => {
            let (bcx, bcy) = g.boss.center;
            let (tx, ty) = (wx.div_euclid(4), wy.div_euclid(4));
            let d = (((tx - bcx).pow(2) + (ty - bcy).pow(2)) as f32).sqrt();
            let breath = 0.9 + 0.1 * (g.time * 1.3 - d * 0.5).sin();
            let hs = hashf(tx, ty, 95);
            let slab =
                rgb(0.13, 0.16, 0.155) * (0.85 + 0.3 * hs) * (0.92 + 0.16 * hashf(wx, wy, 96));
            let c = if wx.rem_euclid(4) == 0 || wy.rem_euclid(4) == 0 {
                slab * 0.62
            } else {
                slab
            };
            c * breath
        }
        Tile::DryBed if map.id == MapId::Deep => cracked(wx, wy, rgb(0.52, 0.50, 0.46)),
        Tile::DryBed => cracked(wx, wy, wild_ground(g, Tile::DryBed, wx, wy)),
        Tile::CrackedPeat => {
            // the fen, dried: wide black cracks in the peat
            let c = wild_ground(g, Tile::CrackedPeat, wx, wy);
            let a = value_noise(wx as f32 * 0.22, wy as f32 * 0.22, 511);
            let b = value_noise(wx as f32 * 0.22 + 5.3, wy as f32 * 0.22 - 2.1, 512);
            if ((a - b).abs() * 7.0) < 0.22 {
                c * 0.25
            } else {
                c * (0.85 + 0.25 * hashf(wx, wy, 513))
            }
        }
        Tile::TempleFloor => flag_floor(wx, wy, rgb(0.60, 0.58, 0.52), 241),
        Tile::Grass | Tile::Dirt | Tile::Ash if map.id != MapId::Wild => {
            story_ground(tile, map.region(wx.div_euclid(4), wy.div_euclid(4)), wx, wy)
        }
        _ => wild_ground(g, tile, wx, wy),
    }
}

pub fn draw_base(gb: &mut GBuffer, g: &Game, map: &Map, tx: i32, ty: i32, t: f32) {
    let tile = map.get(tx, ty);
    if tile == Tile::Void {
        return;
    }
    let bx = tx * 4;
    let by = ty * 4;
    let reg = map.region(tx, ty);
    let wild = map.id == MapId::Wild;
    match tile {
        Tile::Chasm => {
            let lip = !matches!(map.get(tx, ty - 1), Tile::Chasm | Tile::Void);
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    let n = value_noise(wx as f32 * 0.12 + t * 0.15, wy as f32 * 0.25, 41);
                    let mut c = rgb(0.008, 0.011, 0.016) * (0.5 + n);
                    if lip && j < 3 {
                        let k = 1.0 - j as f32 / 3.0;
                        c = c.lerp(
                            rgb(0.14, 0.14, 0.15) * (0.7 + 0.5 * hashf(wx, wy, 42)),
                            k * 0.9,
                        );
                    }
                    gb.ground(wx, wy, c);
                }
            }
        }
        Tile::Cliff => draw_cliff(gb, map, tx, ty),
        Tile::Water => {
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    gb.water_px(wx, wy, dark_water(wx, wy, t));
                }
            }
        }
        Tile::Lake | Tile::Ocean => {
            let ocean = tile == Tile::Ocean;
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    let mut c = bright_water(g, wx, wy, t, ocean);
                    // foam where the water meets the land
                    let edge = (j == 0 && !map.get(tx, ty - 1).is_water())
                        || (j == 3 && !map.get(tx, ty + 1).is_water())
                        || (i == 0 && !map.get(tx - 1, ty).is_water())
                        || (i == 3 && !map.get(tx + 1, ty).is_water());
                    if edge && map.get(tx, ty - 1) != Tile::Void {
                        let f = value_noise(wx as f32 * 0.6 + t * 0.9, wy as f32 * 0.6, 171);
                        if f > 0.5 {
                            c = c.lerp(rgb(0.62, 0.68, 0.72), (f - 0.5) * 1.4);
                        }
                    }
                    gb.water_px(wx, wy, c);
                }
            }
            if !ocean && wild {
                draw_fish(gb, g, tx, ty, t);
            }
        }
        Tile::BogPool => {
            let murk = smoothstep(0.1, 0.5, g.drought);
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    let w1 = value_noise(wx as f32 * 0.3 + t * 0.12, wy as f32 * 0.5, 521);
                    let mut c = rgb(0.045, 0.06, 0.065)
                        .lerp(rgb(0.10, 0.12, 0.12), w1)
                        .lerp(rgb(0.16, 0.14, 0.08), murk);
                    // the sky in it, and slow ripples
                    if hashf(wx, wy, 522) < 0.07 {
                        c = c.lerp(rgb(0.38, 0.44, 0.46), 0.55);
                    }
                    let ripple = ((wx as f32 * 0.9 + wy as f32 * 2.1 - t * 1.3).sin()
                        * (wy as f32 * 1.7 + t * 0.4).sin())
                    .max(0.0);
                    c = c + rgb(0.05, 0.06, 0.05) * (ripple * (1.0 - murk));
                    let edge = (j == 0 && !map.get(tx, ty - 1).is_water())
                        || (i == 0 && !map.get(tx - 1, ty).is_water());
                    if edge {
                        c = c.lerp(rgb(0.20, 0.24, 0.12), 0.5);
                    }
                    gb.water_px(wx, wy, c);
                }
            }
        }
        Tile::Pool => {
            let (cx, cy) = g.nhal.center;
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    let dx = wx as f32 + 0.5 - (cx * 4 + 2) as f32;
                    let dy = (wy as f32 + 0.5 - (cy * 4 + 2) as f32) * 1.3;
                    let r = (dx * dx + dy * dy).sqrt();
                    let ring = ((r * 0.7 - t * 1.6).sin() * 0.5 + 0.5).powi(4);
                    let c = rgb(0.06, 0.12, 0.16).lerp(rgb(0.14, 0.24, 0.30), ring);
                    gb.water_px(wx, wy, c);
                    gb.emit(wx, wy, rgb(0.02, 0.05, 0.07) * (0.6 + 0.4 * ring));
                }
            }
        }
        Tile::Ford => {
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    let hs = hashf(wx.div_euclid(2), wy.div_euclid(2), 181);
                    if hs < 0.45 {
                        gb.ground(wx, wy, rgb(0.42, 0.42, 0.40) * (0.8 + 0.4 * hs));
                    } else {
                        let c = bright_water(g, wx, wy, t, false).lerp(rgb(0.35, 0.40, 0.38), 0.35);
                        gb.water_px(wx, wy, c);
                    }
                }
            }
        }
        Tile::Bridge | Tile::Pier => {
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    let wood = rgb(0.30, 0.23, 0.16);
                    if tile == Tile::Bridge && (i == 0 || i == 3) {
                        gb.ground(
                            wx,
                            wy,
                            rgb(0.20, 0.15, 0.11) * (0.8 + 0.3 * hashf(wx, wy, 3)),
                        );
                    } else if wy.rem_euclid(3) == 2 {
                        gb.water_px(wx, wy, dark_water(wx, wy, t) * 0.7);
                    } else {
                        let k = hashf(bx, wy.div_euclid(3), 77);
                        gb.ground(wx, wy, wood * (0.8 + 0.35 * k));
                    }
                }
            }
        }
        Tile::Road => fill(gb, tx, ty, |x, y| road_color(reg, x, y)),
        Tile::Plaza => fill(gb, tx, ty, plaza_color),
        Tile::Roof | Tile::RoofSlate => draw_roof(gb, map, tx, ty, tile == Tile::RoofSlate),
        Tile::HouseWall | Tile::Door | Tile::Window | Tile::LitWindow | Tile::TempleDoor => {
            draw_front(gb, g, map, tx, ty, tile, t)
        }
        Tile::StoneWall => draw_block(gb, map, tx, ty, Wall::Village, t),
        Tile::SpireWall if map.id == MapId::Spire => draw_block(gb, map, tx, ty, Wall::Spire, t),
        Tile::SpireWall | Tile::SpireGate | Tile::SpireOpen => fill(gb, tx, ty, |x, y| {
            story_ground(Tile::Ash, Region::Blight, x, y)
        }),
        Tile::CryptWall => draw_block(gb, map, tx, ty, Wall::Crypt, t),
        Tile::NaveWall => draw_block(gb, map, tx, ty, Wall::Nave, t),
        Tile::MineWall => draw_block(gb, map, tx, ty, Wall::Mine, t),
        Tile::DeepWall => draw_block(gb, map, tx, ty, Wall::Deep, t),
        Tile::RuinWall => draw_block(gb, map, tx, ty, Wall::Ruin, t),
        Tile::Mountain => draw_block(gb, map, tx, ty, Wall::Mountain, t),
        Tile::Snow => draw_block(gb, map, tx, ty, Wall::Snow, t),
        Tile::OreVein => {
            draw_block(gb, map, tx, ty, Wall::Mine, t);
            let h = hash2(tx, ty, 251);
            for k in 0..5 {
                let x = bx + ((h >> (k * 3)) & 3) as i32;
                let y = by + ((h >> (k * 3 + 2)) & 3) as i32;
                let p = 0.5 + 0.5 * (t * 2.3 + k as f32 * 1.7).sin();
                gb.put(
                    x,
                    y,
                    rgb(0.55, 0.60, 0.80),
                    N_UP,
                    (by + 4) as f32 - 0.5,
                    1.0,
                );
                gb.emit(x, y, rgb(0.20, 0.24, 0.40) * p);
            }
        }
        Tile::CrackedWall => {
            let style = match map.id {
                MapId::Barrow => Wall::Crypt,
                MapId::Nave => Wall::Nave,
                MapId::Mine => Wall::Mine,
                MapId::Deep => Wall::Deep,
                _ => Wall::Spire,
            };
            draw_block(gb, map, tx, ty, style, t);
            for (x, y) in [(1, 0), (2, 1), (1, 2), (2, 3), (3, 2)] {
                gb.put(
                    bx + x,
                    by + y,
                    rgb(0.03, 0.03, 0.03),
                    N_UP,
                    (by + 4) as f32 - 0.5,
                    1.0,
                );
            }
        }
        Tile::Rune if wild => {
            // the carved sun at the heart of the ring of the first morning
            fill(gb, tx, ty, |x, y| wild_ground(g, Tile::Stone, x, y) * 1.12);
            let glow = if g.first_light() {
                0.65 + 0.35 * (t * 1.8).sin().abs()
            } else {
                0.0
            };
            let gold = rgb(0.95, 0.72, 0.36);
            for (i, j) in [
                (1, 0),
                (2, 0),
                (0, 1),
                (3, 1),
                (0, 2),
                (3, 2),
                (1, 3),
                (2, 3),
            ] {
                gb.put(
                    bx + i,
                    by + j,
                    rgb(0.30, 0.29, 0.27),
                    N_UP,
                    (by + 4) as f32 - 0.5,
                    1.0,
                );
                gb.emit(bx + i, by + j, gold * (0.35 * glow));
            }
            for (i, j) in [(1, 1), (2, 1), (1, 2), (2, 2)] {
                gb.put(
                    bx + i,
                    by + j,
                    rgb(0.62, 0.58, 0.50),
                    N_UP,
                    (by + 4) as f32 - 0.5,
                    1.0,
                );
                gb.emit(bx + i, by + j, gold * (0.8 * glow));
            }
        }
        Tile::Rune => {
            fill(gb, tx, ty, |x, y| floor_px(g, map, Tile::SpireFloor, x, y));
            let bits = hash2(tx, ty, 97);
            let hs = hashf(tx, ty, 98);
            let pulse = 0.55 + 0.45 * (t * 1.7 + hs * 6.0).sin();
            let mut k = 0;
            for j in 1..4 {
                for i in 1..4 {
                    if (bits >> k) & 1 == 1 || (i == 2 && j == 2) {
                        gb.emit(bx + i, by + j, rgb(0.04, 0.20, 0.12) * pulse);
                    }
                    k += 1;
                }
            }
        }
        Tile::Pit => {
            let pcx = (g.boss.center.0 * 4 + 2) as f32;
            let pcy = (g.boss.center.1 * 4 + 2) as f32;
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    let dx = wx as f32 + 0.5 - pcx;
                    let dy = (wy as f32 + 0.5 - pcy) * 1.4;
                    let r = (dx * dx + dy * dy).sqrt();
                    let a = dy.atan2(dx);
                    let swirl = ((a * 3.0 + r * 0.6 - t * 0.9).sin() * 0.5 + 0.5).powi(3);
                    gb.ground(wx, wy, rgb(0.012, 0.008, 0.02));
                    gb.emit(wx, wy, rgb(0.035, 0.012, 0.06) * swirl);
                }
            }
        }
        Tile::StairsDown | Tile::StairsUp => {
            let down = tile == Tile::StairsDown;
            let swirl = wild && down;
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    let k = if down {
                        1.0 - j as f32 * 0.24
                    } else {
                        0.4 + j as f32 * 0.2
                    };
                    let mut c = if wy.rem_euclid(2) == 0 {
                        rgb(0.30, 0.30, 0.31) * k
                    } else {
                        rgb(0.10, 0.10, 0.11) * k
                    };
                    if i == 0 || i == 3 {
                        c = rgb(0.16, 0.16, 0.17);
                    }
                    if swirl {
                        // the wellspring: a cold black throat in the mud
                        let dx = wx as f32 + 0.5 - (bx + 2) as f32;
                        let dy = wy as f32 + 0.5 - (by + 2) as f32;
                        let r = (dx * dx + dy * dy).sqrt();
                        let a = dy.atan2(dx);
                        let s = ((a * 2.0 + r * 1.3 - t * 2.0).sin() * 0.5 + 0.5).powi(2);
                        c = rgb(0.02, 0.03, 0.04)
                            .lerp(rgb(0.25, 0.32, 0.36), s * (1.0 - r / 3.0).max(0.0));
                        gb.ground(wx, wy, c);
                        gb.emit(wx, wy, rgb(0.03, 0.06, 0.08) * s);
                        continue;
                    }
                    gb.ground(wx, wy, c);
                }
            }
        }
        Tile::DugHole => {
            let u = under(map, tx, ty);
            fill(gb, tx, ty, |x, y| floor_px(g, map, u, x, y));
            for (x, y) in [(1, 1), (2, 1), (1, 2), (2, 2)] {
                gb.ground(bx + x, by + y, rgb(0.05, 0.04, 0.03));
            }
            for (x, y) in [(0, 1), (3, 2), (1, 3), (2, 0)] {
                gb.ground(bx + x, by + y, rgb(0.24, 0.19, 0.14));
            }
        }
        Tile::Pedestal => {
            fill(gb, tx, ty, |x, y| wild_ground(g, Tile::Meadow, x, y));
            for (i, j) in [
                (1, 0),
                (2, 0),
                (0, 1),
                (1, 1),
                (2, 1),
                (3, 1),
                (0, 2),
                (1, 2),
                (2, 2),
                (3, 2),
                (1, 3),
                (2, 3),
            ] {
                let c = rgb(0.58, 0.56, 0.52) * (0.85 + 0.25 * hashf(bx + i, by + j, 261));
                gb.ground(bx + i, by + j, c);
            }
        }
        Tile::TempleFloor => {
            fill(gb, tx, ty, |x, y| floor_px(g, map, tile, x, y));
            if g.quest.has(crate::quest::Flag::DawnSeen) && hashf(tx, ty, 271) < 0.2 {
                gb.emit(bx + 2, by + 2, rgb(0.20, 0.15, 0.06));
            }
        }
        Tile::BrokenUrn => {
            fill(gb, tx, ty, |x, y| floor_px(g, map, Tile::DeepFloor, x, y));
            for (x, y) in [(0, 2), (1, 2), (2, 3), (3, 3), (1, 3)] {
                let c = bright_water(g, bx + x, by + y, t, false);
                gb.water_px(bx + x, by + y, c);
            }
            for (x, y, s) in [(0, 0, 0.9), (3, 1, 0.8), (2, 0, 0.7)] {
                gb.put(
                    bx + x,
                    by + y,
                    rgb(0.30, 0.33, 0.36) * s,
                    side(0.0),
                    (by + 3) as f32,
                    1.0,
                );
            }
        }
        _ => {
            let kind = if tile.walkable()
                && !matches!(
                    tile,
                    Tile::Reeds | Tile::Mushroom | Tile::Bones | Tile::Rubble
                ) {
                tile
            } else {
                under(map, tx, ty)
            };
            for j in 0..4 {
                for i in 0..4 {
                    let (wx, wy) = (bx + i, by + j);
                    let mut c = floor_px(g, map, kind, wx, wy);
                    if tile == Tile::Reeds {
                        c = c * 0.8;
                    }
                    if tile == Tile::Marsh
                        && value_noise(wx as f32 * 0.4, wy as f32 * 0.4, 191)
                            > 0.66 - 0.4 * g.drought
                    {
                        // puddles that dry up
                        if g.drought < 0.45 {
                            gb.water_px(wx, wy, bright_water(g, wx, wy, t, false) * 0.8);
                            continue;
                        }
                    }
                    if tile == Tile::Rail && (i == 0 || i == 3) {
                        c = rgb(0.38, 0.36, 0.34);
                    } else if tile == Tile::Rail && j == 1 {
                        c = rgb(0.22, 0.16, 0.10);
                    }
                    gb.ground(wx, wy, c);
                }
            }
            let h = hash2(tx, ty, 61);
            match tile {
                Tile::Mushroom => {
                    let mx = bx + 1 + (h & 1) as i32;
                    let my = by + 1 + ((h >> 1) & 1) as i32;
                    let gy = (my + 2) as f32;
                    gb.put(mx, my + 1, rgb(0.42, 0.42, 0.38), N_UP, gy, 1.0);
                    gb.put(mx, my, rgb(0.20, 0.32, 0.30), N_UP, gy, 1.0);
                    let pulse = 0.6 + 0.4 * (t * 1.2 + (h % 100) as f32).sin();
                    gb.emit(mx, my, rgb(0.03, 0.13, 0.11) * pulse);
                    if h & 8 != 0 {
                        gb.put(
                            bx + 3,
                            by + 3,
                            rgb(0.20, 0.30, 0.28),
                            N_UP,
                            (by + 4) as f32,
                            1.0,
                        );
                        gb.emit(bx + 3, by + 3, rgb(0.02, 0.09, 0.08) * pulse);
                    }
                }
                Tile::BrownCap | Tile::GhostCap => {
                    let mx = bx + 1 + (h & 1) as i32;
                    let my = by + 1 + ((h >> 1) & 1) as i32;
                    let gy = (my + 2) as f32;
                    let cap = if tile == Tile::BrownCap {
                        rgb(0.45, 0.32, 0.20)
                    } else {
                        rgb(0.80, 0.80, 0.76)
                    };
                    gb.put(mx, my + 1, rgb(0.70, 0.66, 0.58), N_UP, gy, 1.0);
                    gb.put(mx, my, cap, N_UP, gy, 1.0);
                    gb.put(mx + 1, my, cap * 0.85, N_UP, gy, 1.0);
                }
                Tile::Flowers => {
                    let k = dry_k(g, bx, by);
                    if k < 0.75 {
                        let cols = [
                            rgb(0.90, 0.88, 0.80),
                            rgb(0.92, 0.78, 0.30),
                            rgb(0.62, 0.45, 0.80),
                            rgb(0.85, 0.40, 0.42),
                        ];
                        for n in 0..3 {
                            let hh = hash2(tx * 3 + n, ty, 63);
                            let x = bx + (hh & 3) as i32;
                            let y = by + ((hh >> 2) & 3) as i32;
                            let c = cols[((hh >> 4) % 4) as usize]
                                .lerp(rgb(0.45, 0.38, 0.26), k / 0.75);
                            gb.put(x, y, c, N_UP, (y + 1) as f32, 1.0);
                        }
                    }
                }
                Tile::Heath => {
                    // gorse in flower, until the drought takes it
                    let k = dry_k(g, bx, by);
                    if h % 5 == 0 && k < 0.6 {
                        let x = bx + (h >> 3 & 3) as i32;
                        let y = by + (h >> 5 & 3) as i32;
                        let c = rgb(0.90, 0.76, 0.26).lerp(rgb(0.45, 0.38, 0.24), k / 0.6);
                        gb.put(x, y, c, N_UP, (y + 1) as f32, 1.0);
                        gb.put(x + 1, y, c * 0.85, N_UP, (y + 1) as f32, 1.0);
                    }
                }
                Tile::Bog => {
                    // bog cotton, and the shine of standing water
                    if h & 3 == 0 {
                        let x = bx + (h >> 3 & 3) as i32;
                        let y = by + (h >> 5 & 3) as i32;
                        gb.put(x, y, rgb(0.86, 0.86, 0.80), N_UP, (y + 1) as f32, 1.0);
                    } else if h % 4 == 1 && g.drought < 0.4 {
                        let x = bx + (h >> 3 & 3) as i32;
                        let y = by + (h >> 5 & 3) as i32;
                        let c = bright_water(g, x, y, t, false) * 0.7;
                        gb.water_px(x, y, c);
                    }
                }
                Tile::Bones => {
                    let bone = rgb(0.50, 0.48, 0.43);
                    let x = bx + (h & 1) as i32;
                    gb.put(x, by + 1, bone, N_UP, (by + 3) as f32, 1.0);
                    gb.put(x + 1, by + 1, bone, N_UP, (by + 3) as f32, 1.0);
                    gb.put(x, by + 2, bone * 0.9, N_UP, (by + 3) as f32, 1.0);
                    gb.put(
                        x + 1,
                        by + 2,
                        rgb(0.08, 0.07, 0.07),
                        N_UP,
                        (by + 3) as f32,
                        1.0,
                    );
                    for k in 0..3 {
                        if (h >> (k + 2)) & 1 == 1 {
                            gb.put(bx + 1 + k, by + 3, bone * 0.8, N_UP, (by + 4) as f32, 1.0);
                        }
                    }
                }
                Tile::Rubble => {
                    for k in 0..4 {
                        let hh = hash2(tx * 4 + k, ty, 62);
                        let x = bx + (hh & 3) as i32;
                        let y = by + ((hh >> 2) & 3) as i32;
                        let c = rgb(0.30, 0.30, 0.32) * (0.7 + 0.5 * ((hh >> 4) & 7) as f32 / 7.0);
                        gb.put(x, y, c, normalize([0.0, 0.3, 0.9]), (y + 1) as f32, 1.0);
                    }
                }
                Tile::DryBed if map.id == MapId::Wild && hashf(tx, ty, 64) < 0.06 => {
                    // a fish that did not make it
                    let bone = rgb(0.72, 0.70, 0.64);
                    let y = by + 1 + (h & 1) as i32;
                    for (x, c) in [
                        (bx, bone * 0.8),
                        (bx + 1, bone),
                        (bx + 2, bone),
                        (bx + 3, bone * 0.7),
                    ] {
                        gb.put(x, y, c, N_UP, (y + 1) as f32, 1.0);
                    }
                    gb.put(bx + 1, y - 1, bone * 0.7, N_UP, (y + 1) as f32, 1.0);
                    gb.put(bx + 1, y + 1, bone * 0.7, N_UP, (y + 1) as f32, 1.0);
                }
                _ => {}
            }
        }
    }
}

/// Fish under the surface: they crowd as the water shrinks, then they die.
fn draw_fish(gb: &mut GBuffer, g: &Game, tx: i32, ty: i32, t: f32) {
    let d = g.drought;
    let h = hash2(tx, ty, 333);
    let crowd = 0.07 * (1.0 + 4.0 * smoothstep(0.1, 0.6, d));
    if (h % 1000) as f32 / 1000.0 >= crowd {
        return;
    }
    let dead = d > 0.6 && (h >> 10) % 100 < ((d - 0.6) * 250.0) as u32;
    if d > 0.92 && !dead {
        return;
    }
    let bx = (tx * 4) as f32;
    let by = (ty * 4) as f32;
    if dead {
        // belly up, pale, still
        let y = by as i32 + 1 + ((h >> 3) & 1) as i32;
        for x in 0..3 {
            gb.put(
                bx as i32 + x,
                y,
                rgb(0.78, 0.78, 0.72),
                N_UP,
                (y + 1) as f32,
                1.0,
            );
        }
        return;
    }
    let ph = (h % 97) as f32 * 0.1;
    let fx = bx + 2.0 + (t * 0.9 + ph).sin() * 1.5;
    let fy = by + 1.5 + (t * 0.6 + ph * 1.3).cos() * 1.0;
    let dir = if (t * 0.9 + ph).cos() > 0.0 { 1 } else { -1 };
    let c = rgb(0.05, 0.10, 0.12);
    for k in 0..3 {
        let x = fx as i32 - k * dir;
        if let Some(i) = gb.index_world(x, fy as i32) {
            gb.albedo[i] = gb.albedo[i].lerp(c, 0.7);
        }
    }
}

fn draw_cliff(gb: &mut GBuffer, map: &Map, tx: i32, ty: i32) {
    let below = map.get(tx, ty + 1);
    let front = !below.is_wall() && below != Tile::Void;
    let gy = (ty * 4 + 4) as f32 - 0.5;
    for j in 0..4 {
        for i in 0..4 {
            let (wx, wy) = (tx * 4 + i, ty * 4 + j);
            let n = hashf(wx, wy, 55);
            let v = value_noise(wx as f32 * 0.3, wy as f32 * 0.5, 56);
            let top = !front || j < 1;
            let mut c = if top {
                rgb(0.20, 0.20, 0.22) * (0.75 + 0.4 * v)
            } else {
                rgb(0.13, 0.13, 0.15) * (0.7 + 0.5 * v) * (1.0 - 0.12 * j as f32)
            };
            if n > 0.9 {
                c = c * 1.3;
            }
            let nn = if top {
                N_UP
            } else {
                normalize([0.0, 0.8, 0.6])
            };
            gb.put(wx, wy, c, nn, gy, 1.0);
        }
    }
}

fn draw_roof(gb: &mut GBuffer, map: &Map, tx: i32, ty: i32, slate: bool) {
    let mut fy = ty;
    while map.get(tx, fy).is_roof() && fy < ty + 6 {
        fy += 1;
    }
    let ground_y = (fy * 4 + 4) as f32 - 0.5;
    let ridge = !map.get(tx, ty - 1).is_roof();
    let left_edge = !map.get(tx - 1, ty).is_roof();
    let right_edge = !map.get(tx + 1, ty).is_roof();
    for j in 0..4 {
        for i in 0..4 {
            let (wx, wy) = (tx * 4 + i, ty * 4 + j);
            let mut c = if slate {
                let row = wy.div_euclid(2);
                let sh = row.rem_euclid(2);
                let cell = (wx + sh).div_euclid(3);
                let base = rgb(0.21, 0.22, 0.27) * (0.85 + 0.3 * hashf(cell, row, 71));
                if wy.rem_euclid(2) == 1 {
                    base * 0.72
                } else {
                    base
                }
            } else {
                let streak = hashf(wx, wy.div_euclid(2), 72);
                let base = rgb(0.30, 0.26, 0.19) * (0.8 + 0.35 * streak);
                if wy.rem_euclid(3) == 2 {
                    base * 0.75
                } else {
                    base
                }
            };
            if ridge && j == 0 {
                c = c * 1.3;
            }
            if (left_edge && i == 0) || (right_edge && i == 3) {
                c = c * 0.7;
            }
            if hashf(wx, wy, 73) < 0.06 {
                c = c.lerp(rgb(0.18, 0.24, 0.16), 0.6);
            }
            let nx = if left_edge && i == 0 {
                -0.5
            } else if right_edge && i == 3 {
                0.5
            } else {
                0.0
            };
            gb.put(wx, wy, c, normalize([nx, 0.45, 0.9]), ground_y, 1.0);
        }
    }
}

fn draw_front(gb: &mut GBuffer, g: &Game, map: &Map, tx: i32, ty: i32, tile: Tile, t: f32) {
    let gy = (ty * 4 + 4) as f32 - 0.5;
    let n = normalize([0.0, 0.8, 0.6]);
    if tile == Tile::TempleDoor {
        let open = g.quest.has(crate::quest::Flag::TempleOpen);
        for j in 0..4 {
            for i in 0..4 {
                let (wx, wy) = (tx * 4 + i, ty * 4 + j);
                let mut c = rgb(0.52, 0.50, 0.45) * (0.85 + 0.25 * hashf(wx, wy, 281));
                if (1..=2).contains(&i) && j >= 1 {
                    c = if open {
                        rgb(0.05, 0.05, 0.05)
                    } else {
                        rgb(0.40, 0.34, 0.24)
                    };
                }
                gb.put(wx, wy, c, n, gy, 1.0);
                if (1..=2).contains(&i) && j == 2 && !open {
                    gb.emit(
                        wx,
                        wy,
                        rgb(0.20, 0.14, 0.05) * (0.6 + 0.4 * (t * 2.0).sin()),
                    );
                }
            }
        }
        return;
    }
    let left_end = !map.get(tx - 1, ty).is_front();
    let right_end = !map.get(tx + 1, ty).is_front();
    let flick = 0.8 + 0.2 * (t * 3.1).sin() * (t * 1.7).cos();
    for j in 0..4 {
        for i in 0..4 {
            let (wx, wy) = (tx * 4 + i, ty * 4 + j);
            let mut c = rgb(0.38, 0.36, 0.33) * (0.88 + 0.2 * hashf(wx, wy, 81));
            if j == 0 {
                c = rgb(0.15, 0.12, 0.10);
            }
            if j == 3 {
                c = rgb(0.27, 0.27, 0.29) * (0.85 + 0.3 * hashf(wx, wy, 82));
            }
            if (i == 0 && left_end) || (i == 3 && right_end) {
                c = rgb(0.20, 0.16, 0.12);
            }
            let mut emit = Rgb::BLACK;
            match tile {
                Tile::Door if (1..=2).contains(&i) && j >= 1 => {
                    c = rgb(0.19, 0.13, 0.09) * if i == 1 { 1.0 } else { 0.85 };
                    if i == 2 && j == 2 {
                        c = rgb(0.42, 0.40, 0.32);
                    }
                }
                Tile::Window | Tile::LitWindow if (1..=2).contains(&i) && (1..=2).contains(&j) => {
                    c = rgb(0.04, 0.05, 0.06);
                    if tile == Tile::LitWindow {
                        emit = rgb(0.10, 0.13, 0.17) * flick;
                    }
                }
                _ => {}
            }
            gb.put(wx, wy, c, n, gy, 1.0);
            if emit.r > 0.0 {
                gb.emit(wx, wy, emit);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Wall {
    Village,
    Spire,
    Crypt,
    Nave,
    Mine,
    Deep,
    Ruin,
    Mountain,
    Snow,
}

/// A block with a top face and, if nothing solid is in front, a front face.
fn draw_block(gb: &mut GBuffer, map: &Map, tx: i32, ty: i32, style: Wall, t: f32) {
    let below = map.get(tx, ty + 1);
    let front = !below.is_wall() && below != Tile::Void;
    let gy = (ty * 4 + 4) as f32 - 0.5;
    for j in 0..4 {
        for i in 0..4 {
            let (wx, wy) = (tx * 4 + i, ty * 4 + j);
            let top_face = !front || j < 2;
            let nn = if top_face {
                N_UP
            } else {
                normalize([0.0, 0.85, 0.5])
            };
            let c = match style {
                Wall::Spire => {
                    let warp = ((wx as f32 * 0.35 + wy as f32 * 0.1).sin() * 1.3) as i32;
                    let brick_row = (wy + warp).div_euclid(2);
                    let brick_col = (wx + brick_row.rem_euclid(2) * 2).div_euclid(3);
                    let hb = hashf(brick_col, brick_row, 91);
                    let base = if top_face {
                        rgb(0.15, 0.18, 0.17)
                    } else {
                        rgb(0.11, 0.14, 0.13)
                    };
                    let mut c = base * (0.8 + 0.4 * hb);
                    if (wy + warp).rem_euclid(2) == 0 && !top_face {
                        c = c * 0.6;
                    }
                    let v = value_noise(wx as f32 * 0.4, wy as f32 * 0.4 + t * 0.1, 92);
                    if v > 0.76 {
                        let pulse = 0.6 + 0.4 * (t * 1.1 + wx as f32 * 0.05).sin();
                        gb.emit(wx, wy, rgb(0.03, 0.12, 0.08) * ((v - 0.76) * 5.0 * pulse));
                    }
                    c
                }
                Wall::Mountain | Wall::Snow | Wall::Mine => {
                    let v = value_noise(wx as f32 * 0.3, wy as f32 * 0.45, 301);
                    let n = hashf(wx, wy, 302);
                    let (top, frontc) = match style {
                        Wall::Mountain => (rgb(0.44, 0.42, 0.40), rgb(0.32, 0.30, 0.29)),
                        Wall::Snow => (rgb(0.86, 0.88, 0.92), rgb(0.62, 0.66, 0.72)),
                        _ => (rgb(0.26, 0.22, 0.19), rgb(0.18, 0.15, 0.13)),
                    };
                    let mut c = if top_face {
                        top
                    } else {
                        frontc * (1.0 - 0.1 * (j - 2) as f32)
                    };
                    c = c * (0.78 + 0.4 * v);
                    if n > 0.92 {
                        c = c * 1.2;
                    } else if n < 0.06 {
                        c = c * 0.7;
                    }
                    c
                }
                _ => {
                    let (top, frontc, bw, moss, seed) = match style {
                        Wall::Village => (
                            rgb(0.38, 0.38, 0.40),
                            rgb(0.29, 0.29, 0.32),
                            4,
                            rgb(0.18, 0.24, 0.16),
                            93,
                        ),
                        Wall::Crypt => (
                            rgb(0.27, 0.25, 0.23),
                            rgb(0.20, 0.18, 0.17),
                            3,
                            rgb(0.16, 0.18, 0.14),
                            311,
                        ),
                        Wall::Nave => (
                            rgb(0.22, 0.27, 0.27),
                            rgb(0.15, 0.20, 0.20),
                            4,
                            rgb(0.10, 0.20, 0.16),
                            321,
                        ),
                        Wall::Deep => (
                            rgb(0.44, 0.47, 0.49),
                            rgb(0.31, 0.35, 0.38),
                            3,
                            rgb(0.62, 0.64, 0.64),
                            331,
                        ),
                        _ => (
                            rgb(0.56, 0.55, 0.50),
                            rgb(0.45, 0.44, 0.41),
                            4,
                            rgb(0.30, 0.42, 0.22),
                            341,
                        ),
                    };
                    let row = wy.div_euclid(2);
                    let col = (wx + row.rem_euclid(2) * 2).div_euclid(bw);
                    let hb = hashf(col, row, seed);
                    let mut c = if top_face {
                        top * (0.85 + 0.25 * hashf(wx, wy, seed + 1))
                    } else {
                        let mut c = frontc * (0.8 + 0.35 * hb);
                        if wy.rem_euclid(2) == 1 || (wx + row.rem_euclid(2) * 2).rem_euclid(bw) == 0
                        {
                            c = c * 0.62;
                        }
                        c
                    };
                    if hashf(wx, wy, seed + 2) < 0.06 {
                        c = c.lerp(moss, 0.6);
                    }
                    if style == Wall::Nave && !top_face && hashf(wx, 0, 322) < 0.15 {
                        c = c * 0.7; // wet streaks
                    }
                    c
                }
            };
            gb.put(wx, wy, c, nn, gy, 1.0);
        }
    }
}

/// Telegraphed blows: the floor glows, then it lands.
pub fn draw_marks(gb: &mut GBuffer, g: &Game) {
    let col = match g.cur {
        MapId::Deep => rgb(0.40, 0.60, 0.80),
        MapId::Barrow => rgb(0.45, 0.50, 0.60),
        MapId::Nave => rgb(0.25, 0.50, 0.48),
        MapId::Mine => rgb(0.55, 0.42, 0.30),
        _ => rgb(0.25, 0.48, 0.52),
    };
    for m in g.marks.iter().filter(|m| m.map == g.cur) {
        // a creature's heavy blow glows like embers
        let col = if m.owner != 0 {
            rgb(0.75, 0.40, 0.22)
        } else {
            col
        };
        let p = 1.0 - m.t / m.total;
        let pulse = 0.6 + 0.4 * (g.time * (10.0 + 20.0 * p)).sin();
        for j in 0..4 {
            for i in 0..4 {
                let (wx, wy) = (m.x * 4 + i, m.y * 4 + j);
                let edge = i == 0 || i == 3 || j == 0 || j == 3;
                if edge {
                    gb.emit(wx, wy, col * ((0.25 + 0.75 * p) * pulse));
                    if m.owner != 0 {
                        // a creature's blow: the ground itself glows, so it
                        // reads in broad daylight too
                        gb.tint(wx, wy, rgb(1.0, 0.30, 0.10), (0.45 + 0.5 * p) * pulse);
                    }
                } else if m.owner != 0 {
                    gb.tint(wx, wy, rgb(0.85, 0.25, 0.08), 0.12 + 0.3 * p);
                } else {
                    gb.shade(wx, wy, 0.5 * p);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The object pass
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn tree_canopy(gb: &mut GBuffer, fx: f32, ccy: f32, r: f32, h: u32, col: Rgb, gy: f32) {
    gb.blob(fx, ccy, r, 0.9, h, 0.0, col, gy, 1.0);
    gb.blob(
        fx - 0.7,
        ccy - 1.2,
        r * 0.55,
        0.4,
        h ^ 0x55,
        0.0,
        col * 1.3,
        gy,
        1.0,
    );
}

pub fn draw_tile_obj(gb: &mut GBuffer, g: &Game, map: &Map, tx: i32, ty: i32, tile: Tile) {
    let bx = tx * 4;
    let by = ty * 4;
    let gy = (by + 4) as f32 - 0.5;
    let h = hash2(tx, ty, 101);
    let t = g.time;
    let wild = map.id == MapId::Wild;
    let dk = dry_k(g, bx, by);
    match tile {
        Tile::Tree => {
            let fx = bx as f32 + 2.0 + ((h & 7) as f32 / 7.0 - 0.5) * 0.8;
            gb.shade_ellipse(fx, by as f32 + 3.0, 3.2, 1.4, 0.45);
            let trunk = rgb(0.19, 0.15, 0.12);
            for yy in (by + 1)..(by + 4) {
                gb.put(fx as i32 - 1, yy, trunk * 0.8, side(-0.6), gy, 1.0);
                gb.put(fx as i32, yy, trunk, side(0.6), gy, 1.0);
            }
            let col = match (h >> 8) % 7 {
                0 => rgb(0.16, 0.25, 0.16),
                1 => rgb(0.18, 0.28, 0.17),
                2 => rgb(0.14, 0.22, 0.20),
                3 => rgb(0.22, 0.24, 0.17),
                4 => rgb(0.17, 0.26, 0.15),
                5 => rgb(0.20, 0.18, 0.23),
                _ => rgb(0.15, 0.24, 0.18),
            };
            let r = 3.1 + ((h >> 12) & 3) as f32 * 0.3;
            let ccy = by as f32 - 0.2 - ((h >> 14) & 1) as f32 * 0.8;
            tree_canopy(gb, fx, ccy, r, h, col, gy);
        }
        Tile::Oak | Tile::Birch => {
            let birch = tile == Tile::Birch;
            let fx = bx as f32 + 2.0 + ((h & 7) as f32 / 7.0 - 0.5) * 0.8;
            gb.shade_ellipse(fx + 1.0, by as f32 + 3.2, 3.6, 1.5, 0.4);
            let trunk = if birch {
                rgb(0.80, 0.80, 0.76)
            } else {
                rgb(0.30, 0.22, 0.15)
            };
            for yy in (by - 1)..(by + 4) {
                let mark = birch && hashf(bx, yy, 102) < 0.3;
                let c = if mark { rgb(0.12, 0.12, 0.12) } else { trunk };
                gb.put(fx as i32 - 1, yy, c * 0.8, side(-0.6), gy, 1.0);
                gb.put(fx as i32, yy, c, side(0.6), gy, 1.0);
            }
            let green = if birch {
                rgb(0.42, 0.58, 0.26).lerp(rgb(0.50, 0.62, 0.30), ((h >> 8) & 7) as f32 / 7.0)
            } else {
                rgb(0.22, 0.40, 0.16).lerp(rgb(0.28, 0.46, 0.20), ((h >> 8) & 7) as f32 / 7.0)
            };
            // autumn in summer
            let leaf = if dk > 0.0 {
                green.lerp(rgb(0.62, 0.48, 0.18), dk)
            } else {
                green
            };
            let r = if birch { 2.8 } else { 3.6 } + ((h >> 12) & 3) as f32 * 0.3 - dk * 0.8;
            let ccy = by as f32 - 1.6 - ((h >> 14) & 1) as f32 * 0.8;
            tree_canopy(gb, fx, ccy, r, h, leaf, gy);
        }
        Tile::Pine => {
            let fx = bx as f32 + 2.0;
            gb.shade_ellipse(fx + 0.8, by as f32 + 3.3, 3.0, 1.3, 0.42);
            let trunk = rgb(0.25, 0.18, 0.12);
            for yy in (by + 1)..(by + 4) {
                gb.put(fx as i32, yy, trunk, side(0.4), gy, 1.0);
            }
            let base =
                rgb(0.10, 0.24, 0.16).lerp(rgb(0.14, 0.30, 0.20), ((h >> 6) & 7) as f32 / 7.0);
            let col = if dk > 0.6 {
                base.lerp(rgb(0.36, 0.30, 0.18), (dk - 0.6) * 1.5)
            } else {
                base
            };
            let height = 9 + ((h >> 9) & 3) as i32;
            for k in 0..height {
                let y = by + 1 - k;
                let half =
                    ((height - k) as f32 * 0.42).max(0.6) + if k % 3 == 0 { 0.6 } else { 0.0 };
                for x in (fx - half).round() as i32..=(fx + half).round() as i32 {
                    let u = (x as f32 + 0.5 - fx) / half.max(0.5);
                    let c =
                        col * (0.85 + 0.25 * hashf(x, y, 103)) * if k % 3 == 0 { 0.8 } else { 1.0 };
                    gb.put(x, y, c, normalize([u * 0.8, -0.2, 0.7]), gy, 1.0);
                }
            }
        }
        Tile::DeadTree => {
            let c = if map.region(tx, ty) == Region::Blight {
                rgb(0.30, 0.29, 0.28)
            } else if wild {
                rgb(0.42, 0.36, 0.28)
            } else {
                rgb(0.27, 0.24, 0.21)
            };
            let x0 = bx + 1 + (h & 1) as i32;
            gb.shade_ellipse(x0 as f32 + 0.5, by as f32 + 3.2, 2.0, 1.0, 0.35);
            for k in 0..7 {
                gb.put(x0, by + 3 - k, c, side(0.2), gy, 1.0);
            }
            let top = by - 3;
            gb.put(x0 - 1, top + 1, c * 0.9, side(-0.5), gy, 1.0);
            gb.put(x0 - 2, top, c * 0.85, side(-0.5), gy, 1.0);
            gb.put(x0 + 1, top + 2, c * 0.9, side(0.5), gy, 1.0);
            gb.put(x0 + 2, top + 1, c * 0.85, side(0.5), gy, 1.0);
            gb.put(x0 + 2, top, c * 0.8, side(0.5), gy, 1.0);
            if h & 4 != 0 {
                gb.put(x0 - 1, top + 3, c * 0.8, side(-0.5), gy, 1.0);
                gb.put(x0 - 2, top + 3, c * 0.75, side(-0.5), gy, 1.0);
            }
        }
        Tile::Bush => {
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.0, 2.4, 1.0, 0.35);
            gb.blob(
                bx as f32 + 2.0,
                by as f32 + 2.0,
                1.9,
                0.5,
                h,
                0.0,
                rgb(0.13, 0.17, 0.11),
                gy,
                1.0,
            );
        }
        Tile::BerryBush | Tile::BerryBushPicked => {
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.0, 2.6, 1.0, 0.35);
            let green = wither(rgb(0.20, 0.36, 0.16), dk * 0.8);
            gb.blob(
                bx as f32 + 2.0,
                by as f32 + 1.8,
                2.1,
                0.5,
                h,
                0.0,
                green,
                gy,
                1.0,
            );
            if tile == Tile::BerryBush {
                for k in 0..4 {
                    let hh = hash2(tx * 5 + k, ty, 104);
                    let x = bx + (hh & 3) as i32;
                    let y = by + ((hh >> 2) & 1) as i32 + 1;
                    gb.put(x, y, rgb(0.62, 0.14, 0.24), side(0.0), gy, 1.0);
                }
            }
        }
        Tile::DeadBush => {
            let c = rgb(0.40, 0.31, 0.22);
            for (x, y) in [
                (1, 3),
                (1, 2),
                (2, 1),
                (0, 1),
                (2, 2),
                (3, 1),
                (2, 0),
                (0, 0),
            ] {
                gb.put(
                    bx + x,
                    by + y,
                    c * (0.8 + 0.3 * hashf(bx + x, by + y, 105)),
                    side(0.0),
                    gy,
                    1.0,
                );
            }
        }
        Tile::Rock => {
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.2, 2.2, 0.9, 0.35);
            let c = if wild {
                rgb(0.48, 0.47, 0.46)
            } else {
                rgb(0.30, 0.31, 0.33)
            };
            gb.ball(bx as f32 + 2.0, by as f32 + 2.3, 1.7, c, gy, 1.0);
        }
        Tile::Monolith | Tile::LoreStone => {
            let x0 = bx + 1;
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.3, 2.4, 1.0, 0.4);
            let hgt = if tile == Tile::LoreStone { 6 } else { 9 };
            let stone = if wild {
                rgb(0.46, 0.46, 0.48)
            } else {
                rgb(0.24, 0.25, 0.28)
            };
            for k in 0..hgt {
                let wy = by + 3 - k;
                for dx in 0..2 {
                    let c = stone * (0.85 + 0.3 * hashf(x0 + dx, wy, 111));
                    gb.put(
                        x0 + dx,
                        wy,
                        c,
                        side(if dx == 0 { -0.5 } else { 0.5 }),
                        gy,
                        1.0,
                    );
                }
            }
            gb.put(x0, by + 3 - hgt, stone * 1.1, N_UP, gy, 1.0);
            let pulse = 0.5 + 0.5 * (t * 0.9 + (h % 50) as f32).sin();
            let glow = if tile == Tile::LoreStone {
                rgb(0.10, 0.12, 0.16)
            } else {
                rgb(0.03, 0.10, 0.06)
            };
            for (dx, dy) in [(0, -1), (1, -2), (0, -3)] {
                gb.emit(x0 + dx, by + dy, glow * pulse);
            }
            if wild && tile == Tile::Monolith && g.first_light() {
                let ring = g.sites.iter().any(|s| {
                    s.kind == crate::sites::SiteKind::Circle
                        && (s.x - tx).abs() <= 3
                        && (s.y - ty).abs() <= 3
                });
                if ring {
                    let k = 0.5 + 0.5 * (t * 1.4 + (h % 30) as f32 * 0.2).sin().abs();
                    for dy in 1..hgt {
                        gb.emit(x0 + 1, by + 3 - dy, rgb(0.55, 0.40, 0.18) * (0.5 * k));
                    }
                }
            }
        }
        Tile::Grave => {
            let x0 = bx + ((h >> 3) & 1) as i32;
            let c = rgb(0.44, 0.46, 0.50);
            let lean = ((h >> 5) % 3) as i32 - 1;
            gb.shade_ellipse(x0 as f32 + 1.5, by as f32 + 3.6, 2.4, 0.9, 0.45);
            for yy in by..=(by + 3) {
                for dx in 0..3 {
                    let k = 0.85 + 0.25 * hashf(x0 + dx, yy, 121);
                    let shift = if yy <= by + 1 { lean.max(0) } else { 0 };
                    gb.put(
                        x0 + dx + shift,
                        yy,
                        c * k,
                        side((dx - 1) as f32 * 0.5),
                        gy,
                        1.0,
                    );
                }
            }
            gb.put(x0 + 1 + lean.max(0), by - 1, c * 1.1, N_UP, gy, 1.0);
            gb.put(x0 + 1, by + 1, c * 0.45, side(0.0), gy, 1.0);
            gb.put(x0 + 1, by + 2, c * 0.55, side(0.0), gy, 1.0);
            if h & 64 != 0 {
                gb.put(x0, by + 3, rgb(0.22, 0.30, 0.20), side(0.0), gy, 1.0);
            }
        }
        Tile::Banner => {
            let px = bx + 1;
            let pole = rgb(0.22, 0.18, 0.14);
            for k in 0..9 {
                gb.put(px, by + 3 - k, pole, side(0.0), gy, 1.0);
            }
            gb.put(px, by - 6, rgb(0.38, 0.36, 0.32), N_UP, gy, 1.0);
            let sway = ((t * 1.3 + (h % 100) as f32 * 0.1).sin() * 0.9).round() as i32;
            let cloth = rgb(0.24, 0.28, 0.36);
            for row in 0..5 {
                let off = if row >= 3 { sway.max(0) } else { 0 };
                for col in 1..=2 {
                    if row == 4 && (h >> (col + 3)) & 1 == 0 {
                        continue;
                    }
                    let c = cloth * (0.8 + 0.06 * row as f32);
                    gb.put(px + col + off, by - 5 + row, c, side(0.3), gy, 1.0);
                }
            }
            gb.put(px + 1, by - 3, rgb(0.44, 0.44, 0.40), side(0.3), gy, 1.0);
        }
        Tile::Well => {
            let cx = bx as f32 + 2.0;
            let cy = by as f32 + 2.5;
            gb.shade_ellipse(cx, cy + 1.0, 3.2, 1.6, 0.4);
            for y in by..=by + 4 {
                for x in bx - 1..=bx + 4 {
                    let u = (x as f32 + 0.5 - cx) / 2.6;
                    let v = (y as f32 + 0.5 - cy) / 1.8;
                    if u * u + v * v > 1.0 {
                        continue;
                    }
                    let ui = (x as f32 + 0.5 - cx) / 1.4;
                    let vi = (y as f32 + 0.5 - cy) / 0.9;
                    if ui * ui + vi * vi < 1.0 {
                        gb.put(x, y, rgb(0.015, 0.02, 0.025), N_UP, gy, 1.0);
                    } else {
                        let c = rgb(0.34, 0.34, 0.36) * (0.8 + 0.35 * hashf(x, y, 131));
                        gb.put(x, y, c, normalize([u * 0.6, v * 0.6, 0.8]), gy, 1.0);
                    }
                }
            }
            let wood = rgb(0.24, 0.19, 0.14);
            for k in 0..6 {
                gb.put(bx - 1, by + 2 - k, wood, side(-0.4), gy, 1.0);
                gb.put(bx + 4, by + 2 - k, wood, side(0.4), gy, 1.0);
            }
            for x in bx - 1..=bx + 4 {
                gb.put(x, by - 4, wood * 1.15, N_UP, gy, 1.0);
            }
            gb.put(bx + 2, by - 3, rgb(0.40, 0.38, 0.32), side(0.0), gy, 1.0);
            gb.put(bx + 2, by - 2, rgb(0.40, 0.38, 0.32), side(0.0), gy, 1.0);
        }
        Tile::Fence => {
            let c = rgb(0.25, 0.20, 0.15);
            let horiz = map.get(tx - 1, ty) == Tile::Fence || map.get(tx + 1, ty) == Tile::Fence;
            if horiz {
                for (x, y) in [
                    (bx, by + 1),
                    (bx, by + 2),
                    (bx, by + 3),
                    (bx + 2, by + 1),
                    (bx + 2, by + 2),
                    (bx + 2, by + 3),
                ] {
                    gb.put(x, y, c, side(0.0), gy, 1.0);
                }
                for i in 0..4 {
                    if hashf(bx + i, by, 141) > 0.15 {
                        gb.put(bx + i, by + 1, c * 0.85, side(0.0), gy, 1.0);
                    }
                    if hashf(bx + i, by, 142) > 0.25 {
                        gb.put(bx + i, by + 2, c * 0.8, side(0.0), gy, 1.0);
                    }
                }
            } else {
                for j in 0..4 {
                    gb.put(bx + 1, by + j, c, side(0.0), gy, 1.0);
                }
                gb.put(bx + 1, by - 1, c * 1.1, N_UP, gy, 1.0);
            }
        }
        Tile::Shrine => {
            let lit = g.shrine_lit_at(map.id, tx, ty);
            let stone = if wild {
                rgb(0.55, 0.55, 0.58)
            } else {
                rgb(0.38, 0.39, 0.43)
            };
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 2.6, 1.0, 0.4);
            for x in bx..bx + 4 {
                gb.put(x, by + 3, stone * 0.8, side(0.0), gy, 1.0);
            }
            for yy in by + 1..=by + 2 {
                gb.put(bx + 1, yy, stone * 0.92, side(-0.5), gy, 1.0);
                gb.put(bx + 2, yy, stone * 1.05, side(0.5), gy, 1.0);
            }
            for x in bx..bx + 4 {
                gb.put(x, by, stone * 1.1, N_UP, gy, 1.0);
            }
            gb.put(bx + 1, by + 2, stone * 0.5, side(0.0), gy, 1.0);
            if lit {
                let f1 = 0.75 + 0.25 * (t * 9.0 + bx as f32).sin();
                let f2 = 0.75 + 0.25 * (t * 7.0 + 1.7 + by as f32).sin();
                gb.put(bx + 1, by - 1, SHRINE_FLAME * 0.4, N_UP, gy, 1.0);
                gb.put(bx + 2, by - 1, SHRINE_FLAME * 0.4, N_UP, gy, 1.0);
                gb.emit(bx + 1, by - 1, SHRINE_FLAME * f1);
                gb.emit(bx + 2, by - 1, SHRINE_FLAME * f2);
                let tipx = if (t * 5.0 + bx as f32) as i32 % 2 == 0 {
                    bx + 1
                } else {
                    bx + 2
                };
                gb.put(tipx, by - 2, SHRINE_FLAME * 0.4, N_UP, gy, 1.0);
                gb.emit(tipx, by - 2, SHRINE_FLAME * (0.6 * f1));
            } else {
                gb.put(bx + 1, by - 1, rgb(0.10, 0.10, 0.10), N_UP, gy, 1.0);
                gb.put(bx + 2, by - 1, rgb(0.13, 0.12, 0.12), N_UP, gy, 1.0);
            }
        }
        Tile::Brazier => {
            let lit = g.brazier_lit_at(tx, ty);
            let iron = rgb(0.22, 0.22, 0.24);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 2.6, 1.0, 0.4);
            for (x, y) in [
                (bx, by + 3),
                (bx + 3, by + 3),
                (bx + 1, by + 2),
                (bx + 2, by + 2),
            ] {
                gb.put(x, y, iron, side(0.0), gy, 1.0);
            }
            for x in bx..bx + 4 {
                gb.put(x, by + 1, iron * 1.2, side(0.0), gy, 1.0);
            }
            gb.put(bx, by, iron, side(-0.5), gy, 1.0);
            gb.put(bx + 3, by, iron, side(0.5), gy, 1.0);
            if lit {
                let fl = 0.75 + 0.25 * (t * 8.0 + bx as f32).sin();
                let flame = rgb(0.60, 0.78, 0.90);
                for (x, y, k) in [
                    (bx + 1, by, 1.0),
                    (bx + 2, by, 0.9),
                    (bx + 1, by - 1, 0.8),
                    (bx + 2, by - 2, 0.55),
                ] {
                    gb.put(x, y, flame * 0.4, N_UP, gy, 1.0);
                    gb.emit(x, y, flame * (k * fl));
                }
            } else {
                gb.put(bx + 1, by, rgb(0.06, 0.06, 0.07), N_UP, gy, 1.0);
                gb.put(bx + 2, by, rgb(0.08, 0.08, 0.09), N_UP, gy, 1.0);
            }
        }
        Tile::Pillar => {
            let col = match map.id {
                MapId::Wild => rgb(0.58, 0.57, 0.53),
                MapId::Deep => rgb(0.38, 0.41, 0.43),
                MapId::Nave => rgb(0.20, 0.25, 0.25),
                _ => rgb(0.21, 0.23, 0.23),
            };
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.5, 2.8, 1.0, 0.45);
            for k in 0..10 {
                let y = by + 3 - k;
                let w = if k == 0 || k == 9 { 4 } else { 3 };
                for dx in 0..w {
                    let u = (dx as f32 + 0.5) / w as f32 * 2.0 - 1.0;
                    let n = normalize([u * 0.8, 0.0, (1.0 - u * u * 0.6).sqrt()]);
                    let c = col * (0.85 + 0.25 * hashf(bx + dx, y, 151));
                    gb.put(bx + dx, y, c, n, gy, 1.0);
                    if map.id == MapId::Spire && hashf(bx + dx, y, 152) < 0.05 {
                        gb.emit(bx + dx, y, rgb(0.02, 0.08, 0.05));
                    }
                }
            }
        }
        Tile::Reeds => {
            let c = if wild {
                wither(rgb(0.30, 0.44, 0.22), dk)
            } else {
                rgb(0.30, 0.34, 0.24)
            };
            for k in 0..3 {
                let x = bx + [0, 2, 3][k] - ((h >> k) & 1) as i32;
                let hgt = 2 + ((h >> (k * 2 + 3)) & 1) as i32 + if k == 1 { 1 } else { 0 };
                let sway = ((t * 1.1 + x as f32 * 0.7).sin() * 0.6).round() as i32;
                for j in 0..hgt {
                    let xx = if j == hgt - 1 { x + sway } else { x };
                    let cc = if j == hgt - 1 { c * 1.25 } else { c };
                    gb.put(xx, by + 3 - j, cc, side(0.0), gy, 1.0);
                }
            }
        }
        Tile::Anvil => {
            let iron = rgb(0.20, 0.20, 0.22);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 2.6, 0.9, 0.4);
            for (x, y) in [
                (1, 3),
                (2, 3),
                (1, 2),
                (2, 2),
                (0, 1),
                (1, 1),
                (2, 1),
                (3, 1),
                (4, 1),
            ] {
                gb.put(
                    bx + x,
                    by + y,
                    iron * if y == 1 { 1.3 } else { 1.0 },
                    side(0.0),
                    gy,
                    1.0,
                );
            }
        }
        Tile::MothStatue => {
            let stone = rgb(0.40, 0.40, 0.43);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 3.0, 1.0, 0.4);
            for x in bx..bx + 4 {
                gb.put(x, by + 3, stone * 0.8, side(0.0), gy, 1.0);
            }
            for y in by - 1..=by + 2 {
                gb.put(bx + 1, y, stone, side(-0.3), gy, 1.0);
                gb.put(bx + 2, y, stone * 1.05, side(0.3), gy, 1.0);
            }
            let open = g.inv.has(crate::quest::Item::MothCharm);
            let wings: &[(i32, i32)] = if open {
                &[
                    (-2, -2),
                    (-1, -2),
                    (-2, -1),
                    (-1, -1),
                    (-2, 0),
                    (4, -2),
                    (5, -2),
                    (4, -1),
                    (5, -1),
                    (5, 0),
                    (3, -1),
                    (0, -1),
                ]
            } else {
                &[(0, -2), (3, -2), (0, -1), (3, -1), (0, 0), (3, 0)]
            };
            for &(x, y) in wings {
                gb.put(
                    bx + x,
                    by + y,
                    stone * 0.95,
                    side(if x < 2 { -0.6 } else { 0.6 }),
                    gy,
                    1.0,
                );
            }
            gb.put(bx + 1, by - 2, stone * 1.2, N_UP, gy, 1.0);
            gb.put(bx + 2, by - 2, stone * 1.2, N_UP, gy, 1.0);
        }
        Tile::Lectern => {
            let wood = rgb(0.26, 0.19, 0.13);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 2.0, 0.8, 0.4);
            for y in by..=by + 3 {
                gb.put(bx + 2, y, wood, side(0.2), gy, 1.0);
            }
            for x in bx..bx + 4 {
                gb.put(x, by - 1, wood * 1.2, N_UP, gy, 1.0);
            }
            gb.put(bx + 1, by - 2, rgb(0.66, 0.62, 0.52), N_UP, gy, 1.0);
            gb.put(bx + 2, by - 2, rgb(0.58, 0.55, 0.46), N_UP, gy, 1.0);
            gb.emit(
                bx + 1,
                by - 2,
                rgb(0.06, 0.10, 0.07) * (0.6 + 0.4 * (t * 1.5).sin()),
            );
        }
        Tile::Coffin => {
            let stone = rgb(0.30, 0.29, 0.27);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 3.0, 1.0, 0.4);
            for y in by + 1..=by + 3 {
                for x in bx..bx + 4 {
                    let c = stone
                        * (0.85 + 0.25 * hashf(x, y, 161))
                        * if y == by + 1 { 1.2 } else { 0.9 };
                    gb.put(x, y, c, if y == by + 1 { N_UP } else { side(0.0) }, gy, 1.0);
                }
            }
            gb.put(bx + 3, by, stone * 1.1, N_UP, gy, 1.0);
            gb.put(bx + 1, by + 1, rgb(0.03, 0.03, 0.03), N_UP, gy, 1.0);
        }
        Tile::Urn => {
            let clay = rgb(0.30, 0.22, 0.17);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 1.8, 0.8, 0.4);
            gb.ball(bx as f32 + 2.0, by as f32 + 2.0, 1.5, clay, gy, 1.0);
            gb.put(bx + 2, by, clay * 0.8, side(0.0), gy, 1.0);
        }
        Tile::CorpseCandle => {
            let wax = rgb(0.62, 0.60, 0.52);
            for y in by + 1..=by + 3 {
                gb.put(bx + 2, y, wax, side(0.3), gy, 1.0);
            }
            let fl = 0.7 + 0.3 * (t * 7.0 + bx as f32).sin();
            gb.put(bx + 2, by, rgb(0.5, 0.6, 0.7) * 0.4, N_UP, gy, 1.0);
            gb.emit(bx + 2, by, rgb(0.35, 0.55, 0.65) * fl);
            gb.emit(bx + 2, by - 1, rgb(0.15, 0.25, 0.30) * fl);
        }
        Tile::Pew => {
            let wood = rgb(0.22, 0.16, 0.11);
            for x in bx..bx + 4 {
                gb.put(x, by + 1, wood * 1.2, N_UP, gy, 1.0);
                gb.put(x, by + 2, wood, side(0.0), gy, 1.0);
                gb.put(x, by, wood * 0.9, side(0.0), gy, 1.0);
            }
            gb.put(bx, by + 3, wood * 0.7, side(0.0), gy, 1.0);
            gb.put(bx + 3, by + 3, wood * 0.7, side(0.0), gy, 1.0);
            if wild && chapel_lights(g, tx, ty) > 0.0 {
                // the congregation of small lights
                let k = chapel_lights(g, tx, ty);
                for (i, ph) in [(1, 0.0), (2, 2.1)] {
                    let fl = 0.75 + 0.25 * (t * 5.3 + ph + (tx * 3 + ty) as f32).sin();
                    gb.put(bx + i, by - 1, rgb(0.95, 0.88, 0.70), N_UP, gy, 0.8 * k);
                    gb.emit(bx + i, by - 1, rgb(0.60, 0.50, 0.32) * (fl * k));
                    gb.emit(bx + i, by - 2, rgb(0.16, 0.13, 0.08) * (fl * k));
                }
            }
        }
        Tile::Boulder => {
            // a big grey stone, round with weather, lichen on its sunny side
            let stone = rgb(0.47, 0.47, 0.46) * (0.9 + 0.2 * ((h & 15) as f32 / 15.0));
            gb.shade_ellipse(bx as f32 + 2.2, by as f32 + 3.4, 3.2, 1.2, 0.45);
            gb.ball(bx as f32 + 2.0, by as f32 + 1.2, 2.7, stone, gy, 1.0);
            for k in 0..4 {
                let hh = hash2(tx * 7 + k, ty, 551);
                let x = bx + (hh & 3) as i32;
                let y = by - 1 + ((hh >> 2) & 3) as i32;
                gb.put(x, y, rgb(0.55, 0.58, 0.34), N_UP, gy, 0.9);
            }
        }
        Tile::Cairn => {
            // stones on stones, one for every traveller the wind took
            let stone = rgb(0.56, 0.55, 0.52);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 2.6, 1.0, 0.4);
            for (k, (dy, r)) in [(2.4, 1.7), (0.4, 1.4), (-1.4, 1.1), (-3.0, 0.8)]
                .iter()
                .enumerate()
            {
                let dx = if k % 2 == 0 { 0.0 } else { 0.4 };
                let c = stone * (0.85 + 0.1 * k as f32);
                gb.ball(bx as f32 + 2.0 + dx, by as f32 + 1.0 + dy, *r, c, gy, 1.0);
            }
        }
        Tile::Thorn => {
            // a hawthorn bent flat by the wind, all of it leaning one way
            let dk2 = dk.min(0.5);
            gb.shade_ellipse(bx as f32 + 3.0, by as f32 + 3.4, 3.4, 1.2, 0.4);
            let trunk = rgb(0.24, 0.19, 0.14);
            for k in 0..6 {
                let x = bx + 1 + k / 2;
                let y = by + 3 - k;
                gb.put(x, y, trunk, side(0.4), gy, 1.0);
                gb.put(x + 1, y, trunk * 0.8, side(0.6), gy, 1.0);
            }
            let leaf = rgb(0.22, 0.32, 0.16)
                .lerp(rgb(0.28, 0.36, 0.18), ((h >> 6) & 7) as f32 / 7.0)
                .lerp(rgb(0.45, 0.38, 0.20), dk2);
            gb.blob(
                bx as f32 + 4.6,
                by as f32 - 2.4,
                2.6,
                0.6,
                h,
                0.0,
                leaf,
                gy,
                1.0,
            );
            gb.blob(
                bx as f32 + 6.2,
                by as f32 - 1.6,
                1.8,
                0.5,
                h ^ 0x33,
                0.0,
                leaf * 0.85,
                gy,
                1.0,
            );
            // haws, red against the green
            if dk < 0.5 {
                for k in 0..3 {
                    let hh = hash2(tx * 5 + k, ty, 553);
                    gb.put(
                        bx + 3 + (hh & 3) as i32,
                        by - 3 + ((hh >> 2) & 3) as i32,
                        rgb(0.62, 0.16, 0.12),
                        N_UP,
                        gy,
                        1.0,
                    );
                }
            }
        }
        Tile::Snag => {
            // a drowned tree, black and soft, standing dead in the bog
            let wood = rgb(0.16, 0.15, 0.13);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 2.0, 0.8, 0.4);
            let tall = 7 + (h & 3) as i32;
            for k in 0..tall {
                gb.put(bx + 1, by + 3 - k, wood * 0.85, side(-0.5), gy, 1.0);
                gb.put(bx + 2, by + 3 - k, wood, side(0.5), gy, 1.0);
            }
            // a broken branch or two
            gb.put(bx + 3, by - 2, wood, side(0.6), gy, 1.0);
            gb.put(bx + 4, by - 3, wood * 0.9, side(0.6), gy, 1.0);
            if h & 8 != 0 {
                gb.put(bx, by - 4, wood, side(-0.6), gy, 1.0);
                gb.put(bx - 1, by - 5, wood * 0.9, side(-0.6), gy, 1.0);
            }
        }
        Tile::Stump => {
            // a chopping stump, an axe in it, a little book on top
            let wood = rgb(0.34, 0.25, 0.16);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 2.4, 0.9, 0.4);
            for y in by + 1..=by + 3 {
                for x in bx..bx + 4 {
                    let u = (x - bx) as f32 / 3.0 - 0.5;
                    gb.put(
                        x,
                        y,
                        wood * (0.8 + 0.25 * hashf(x, y, 191)),
                        side(u),
                        gy,
                        1.0,
                    );
                }
            }
            for x in bx..bx + 4 {
                gb.put(
                    x,
                    by,
                    rgb(0.62, 0.50, 0.34) * (0.9 + 0.2 * hashf(x, by, 192)),
                    N_UP,
                    gy,
                    1.0,
                );
            }
            gb.put(bx + 1, by, rgb(0.52, 0.42, 0.28), N_UP, gy, 1.0);
            // the axe, handle up
            gb.put(bx + 3, by - 1, rgb(0.55, 0.57, 0.60), side(0.5), gy, 1.0);
            gb.put(bx + 3, by - 2, rgb(0.36, 0.26, 0.16), side(0.5), gy, 1.0);
            gb.put(bx + 3, by - 3, rgb(0.36, 0.26, 0.16), side(0.5), gy, 1.0);
            // the diary
            gb.put(bx, by - 1, rgb(0.42, 0.20, 0.16), N_UP, gy, 1.0);
            gb.put(bx + 1, by - 1, rgb(0.70, 0.66, 0.56), N_UP, gy, 1.0);
        }
        Tile::Woodpile => {
            let bark = rgb(0.30, 0.22, 0.14);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 3.0, 1.0, 0.45);
            for (row, y) in [(0, by + 3), (1, by + 2), (2, by + 1), (3, by)] {
                let (x0, x1) = if row < 2 {
                    (bx, bx + 4)
                } else {
                    (bx + 1, bx + 3)
                };
                for x in x0..x1 {
                    // log ends, pale rings with dark bark between
                    let end = (x + row) % 2 == 0;
                    let c = if end {
                        rgb(0.66, 0.54, 0.36) * (0.9 + 0.2 * hashf(x, y, 193))
                    } else {
                        bark
                    };
                    gb.put(x, y, c, side(0.0), gy, 1.0);
                }
            }
        }
        Tile::Table => {
            // a table set for two, deep in the rock
            let wood = rgb(0.30, 0.21, 0.14);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.5, 3.0, 1.0, 0.45);
            for x in bx..bx + 4 {
                gb.put(x, by + 1, wood * 1.15, N_UP, gy, 1.0);
                gb.put(x, by + 2, wood * 0.8, side(0.0), gy, 1.0);
            }
            gb.put(bx, by + 3, wood * 0.6, side(-0.5), gy, 1.0);
            gb.put(bx + 3, by + 3, wood * 0.6, side(0.5), gy, 1.0);
            // two plates, one clean
            gb.put(bx, by + 1, rgb(0.42, 0.40, 0.36), N_UP, gy, 1.0);
            gb.put(bx + 3, by + 1, rgb(0.82, 0.80, 0.74), N_UP, gy, 1.0);
            // a lantern like yours, cold
            gb.put(bx + 1, by, rgb(0.24, 0.24, 0.26), side(-0.3), gy, 1.0);
            gb.put(bx + 2, by, rgb(0.20, 0.20, 0.22), side(0.3), gy, 1.0);
            gb.put(bx + 1, by - 1, rgb(0.30, 0.30, 0.32), N_UP, gy, 1.0);
        }
        Tile::Bell => {
            let bronze = rgb(0.22, 0.34, 0.28);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.5, 3.0, 1.0, 0.45);
            for k in 0..6 {
                let y = by + 3 - k;
                let half = 1 + (5 - k) / 2;
                for x in bx + 2 - half..bx + 2 + half {
                    let u = (x as f32 + 0.5 - (bx + 2) as f32) / half as f32;
                    gb.put(
                        x,
                        y,
                        bronze * (0.8 + 0.3 * hashf(x, y, 171)),
                        normalize([u * 0.8, 0.0, 0.6]),
                        gy,
                        1.0,
                    );
                }
            }
        }
        Tile::Beam => {
            let wood = rgb(0.28, 0.20, 0.13);
            for k in 0..9 {
                gb.put(bx, by + 3 - k, wood, side(-0.4), gy, 1.0);
                gb.put(bx + 3, by + 3 - k, wood, side(0.4), gy, 1.0);
            }
            for x in bx..bx + 4 {
                gb.put(x, by - 5, wood * 1.2, N_UP, gy, 1.0);
            }
        }
        Tile::Crystal => {
            let c = rgb(0.45, 0.42, 0.75);
            let pulse = 0.6 + 0.4 * (t * 1.3 + (h % 40) as f32).sin();
            for (x, y, k) in [
                (1, 3, 1.0),
                (1, 2, 1.1),
                (1, 1, 1.2),
                (2, 3, 0.9),
                (2, 2, 1.0),
                (0, 3, 0.8),
                (3, 3, 0.8),
                (3, 2, 0.9),
                (1, 0, 1.3),
            ] {
                gb.put(
                    bx + x,
                    by + y,
                    c * k,
                    normalize([(x - 1) as f32 * 0.5, -0.2, 0.8]),
                    gy,
                    1.0,
                );
                gb.emit(bx + x, by + y, rgb(0.10, 0.08, 0.22) * pulse);
            }
        }
        Tile::Cart => {
            let iron = rgb(0.25, 0.24, 0.24);
            for x in bx..bx + 4 {
                for y in by..by + 3 {
                    gb.put(
                        x,
                        y,
                        iron * if y == by { 1.2 } else { 0.95 },
                        if y == by { N_UP } else { side(0.0) },
                        gy,
                        1.0,
                    );
                }
            }
            gb.put(bx, by + 3, rgb(0.1, 0.1, 0.1), side(0.0), gy, 1.0);
            gb.put(bx + 3, by + 3, rgb(0.1, 0.1, 0.1), side(0.0), gy, 1.0);
        }
        Tile::Campfire => {
            let stone = rgb(0.36, 0.35, 0.34);
            for (x, y) in [(0, 3), (1, 3), (2, 3), (3, 3), (0, 2), (3, 2)] {
                gb.put(
                    bx + x,
                    by + y,
                    stone * (0.8 + 0.3 * hashf(bx + x, by + y, 181)),
                    side(0.0),
                    gy,
                    1.0,
                );
            }
            let log = rgb(0.30, 0.20, 0.12);
            gb.put(bx + 1, by + 2, log, side(0.0), gy, 1.0);
            gb.put(bx + 2, by + 2, log * 0.8, side(0.0), gy, 1.0);
            let fl = 0.75 + 0.25 * (t * 9.0 + bx as f32).sin();
            let flame = rgb(1.0, 0.62, 0.25);
            for (x, y, k) in [(1, 1, 1.0), (2, 1, 0.9), (1, 0, 0.75), (2, -1, 0.5)] {
                let x = if (t * 6.0) as i32 % 2 == 0 && y < 1 {
                    x + 1
                } else {
                    x
                };
                gb.put(bx + x, by + y, flame * 0.5, N_UP, gy, 1.0);
                gb.emit(bx + x, by + y, flame * (k * fl));
            }
        }
        Tile::Chest | Tile::ChestOpen => {
            let wood = rgb(0.38, 0.26, 0.15);
            let band = rgb(0.30, 0.30, 0.32);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 2.6, 0.9, 0.4);
            for y in by + 1..=by + 3 {
                for x in bx..bx + 4 {
                    let c = if x == bx || x == bx + 3 { band } else { wood };
                    gb.put(
                        x,
                        y,
                        c * if y == by + 1 { 1.15 } else { 0.95 },
                        side(0.0),
                        gy,
                        1.0,
                    );
                }
            }
            if tile == Tile::Chest {
                for x in bx..bx + 4 {
                    gb.put(x, by, wood * 1.25, N_UP, gy, 1.0);
                }
                gb.put(bx + 2, by + 1, rgb(0.62, 0.55, 0.30), side(0.0), gy, 1.0);
            } else {
                for x in bx + 1..bx + 3 {
                    gb.put(x, by + 1, rgb(0.03, 0.02, 0.02), N_UP, gy, 1.0);
                }
                for x in bx..bx + 4 {
                    gb.put(x, by - 1, wood * 1.1, side(0.0), gy, 1.0);
                }
            }
        }
        Tile::Altar => {
            let stone = rgb(0.64, 0.62, 0.56);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 3.4, 1.0, 0.4);
            for y in by + 1..=by + 3 {
                for x in bx - 1..=bx + 4 {
                    gb.put(
                        x,
                        y,
                        stone * if y == by + 1 { 1.15 } else { 0.9 },
                        if y == by + 1 { N_UP } else { side(0.0) },
                        gy,
                        1.0,
                    );
                }
            }
            let lit = g.quest.has(crate::quest::Flag::DawnSeen);
            for k in 0..5 {
                let x = bx - 1 + k;
                let warm = rgb(1.0, 0.82, 0.45) * (0.7 + 0.3 * (t * 2.0 + k as f32).sin());
                gb.put(
                    x,
                    by + 1,
                    if lit {
                        warm * 0.6
                    } else {
                        rgb(0.20, 0.19, 0.17)
                    },
                    N_UP,
                    gy,
                    1.0,
                );
                if lit {
                    gb.emit(x, by + 1, warm * 0.8);
                }
            }
        }
        Tile::DigSpot => {
            let earth = rgb(0.30, 0.24, 0.17);
            for (x, y) in [(1, 2), (2, 2), (0, 3), (1, 3), (2, 3), (3, 3)] {
                gb.put(
                    bx + x,
                    by + y,
                    earth * (0.8 + 0.4 * hashf(bx + x, by + y, 191)),
                    N_UP,
                    gy,
                    1.0,
                );
            }
            gb.put(bx + 2, by + 1, earth * 0.7, N_UP, gy, 1.0);
        }
        Tile::CryptDoor => {
            let iron = rgb(0.16, 0.16, 0.18);
            for k in 0..6 {
                for x in bx..bx + 4 {
                    let c = if (x - bx) % 3 == 0 { iron * 1.3 } else { iron };
                    gb.put(x, by + 3 - k, c, normalize([0.0, 0.8, 0.6]), gy, 1.0);
                }
            }
            gb.put(bx + 2, by, rgb(0.45, 0.42, 0.35), side(0.0), gy, 1.0);
            gb.emit(bx + 1, by - 1, rgb(0.05, 0.07, 0.09));
        }
        Tile::Boards => {
            let wood = rgb(0.32, 0.24, 0.16);
            for y in by..by + 4 {
                for x in bx..bx + 4 {
                    if (x + y) % 3 != 0 {
                        gb.put(
                            x,
                            y,
                            wood * (0.75 + 0.4 * hashf(x, y / 2, 195)),
                            N_UP,
                            gy,
                            1.0,
                        );
                    }
                }
            }
        }
        Tile::BindingUrn => {
            let k = g.nhal.urns.iter().position(|&u| u == (tx, ty));
            let stone = rgb(0.30, 0.36, 0.40);
            gb.shade_ellipse(bx as f32 + 2.0, by as f32 + 3.4, 3.0, 1.1, 0.45);
            for k2 in 0..9 {
                let y = by + 3 - k2;
                let half = match k2 {
                    0 | 8 => 1.4,
                    1 | 7 => 2.0,
                    _ => 2.4,
                };
                for x in
                    (bx as f32 + 2.0 - half).round() as i32..(bx as f32 + 2.0 + half).round() as i32
                {
                    let u = (x as f32 + 0.5 - (bx + 2) as f32) / half;
                    gb.put(
                        x,
                        y,
                        stone * (0.8 + 0.3 * hashf(x, y, 197)),
                        normalize([u * 0.8, -0.1, 0.6]),
                        gy,
                        1.0,
                    );
                }
            }
            // a river roars inside; it shows through the cracks
            let p = 0.5 + 0.5 * (t * 3.0 + bx as f32).sin();
            if k.is_some() {
                for (x, y) in [(1, -3), (2, -1), (3, 0), (1, 1), (2, 2)] {
                    gb.emit(bx + x, by + y, rgb(0.15, 0.28, 0.38) * p);
                }
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Set pieces
// ---------------------------------------------------------------------------

/// The Hollow Spire: a leaning, tapering, subtly wrong tower of black-green
/// stone with sickly windows, drawn as one tall object over its footprint.
pub fn draw_tower(gb: &mut GBuffer, g: &Game) {
    let (gx, gy) = g.gate;
    let base_y = gy * 4 + 4;
    let cx0 = (gx * 4 + 2) as f32;
    let ground_y = base_y as f32 - 0.5;
    let t = g.time;
    let hmax = 58;
    let mut tip = (cx0, base_y as f32);
    for hgt in 0..hmax {
        let hf = hgt as f32 / hmax as f32;
        let wy = base_y - 1 - hgt;
        let width = 20.0 * (1.0 - hf * 0.66) + (hgt as f32 * 0.9).sin() * 0.6;
        let lean = (hf * 2.6).sin() * 3.5 + hf * hf * 4.0;
        let cx = cx0 + lean;
        let half = width / 2.0;
        tip = (cx, wy as f32);
        let xa = (cx - half).round() as i32;
        let xb = (cx + half).round() as i32;
        for wx in xa..=xb {
            let u = ((wx as f32 + 0.5 - cx) / half).clamp(-1.0, 1.0);
            let nz = (1.0 - u * u * 0.85).max(0.05).sqrt();
            let spiral = hgt as f32 + u * 5.0 + (wx as f32 * 0.7).sin();
            let band = floor_i32(spiral / 3.0);
            let col_id = floor_i32((u + 1.0) * 4.0 + band as f32 * 0.5);
            let hs = hashf(col_id, band, 131);
            let mut c = rgb(0.17, 0.19, 0.19) * (0.75 + 0.45 * hs);
            if spiral.rem_euclid(3.0) < 0.7 {
                c = c * 0.55;
            }
            let inv = if band.rem_euclid(7) == 3 { -1.0 } else { 1.0 };
            gb.put(
                wx,
                wy,
                c,
                normalize([u * 0.9 * inv, -0.1, nz]),
                ground_y,
                1.0,
            );
            if u.abs() > 0.82 {
                gb.emit(wx, wy, rgb(0.006, 0.016, 0.012));
            }
            let wv = (spiral * 0.33 + u * 2.0).sin();
            if band.rem_euclid(5) == 2 && u.abs() < 0.5 && wv > 0.8 && hgt > 9 {
                let p = 0.6 + 0.4 * (t * 1.7 + band as f32).sin();
                gb.emit(wx, wy, rgb(0.10, 0.30, 0.17) * p);
            }
        }
        if (38..50).contains(&hgt) {
            let k = 1.0 - ((hgt as f32 - 44.0) / 6.0).abs();
            let p = 0.5 + 0.5 * (t * 0.8).sin();
            gb.emit(cx.round() as i32, wy, rgb(0.06, 0.20, 0.13) * (k * p));
        }
    }
    for (k, ang) in [-0.9f32, -0.45, 0.0, 0.5, 0.95].iter().enumerate() {
        let len = 5.0 + (k % 3) as f32 * 2.0;
        for s in 0..len as i32 {
            let sf = s as f32;
            let x = tip.0 + ang * sf * 0.8 + (k as f32 - 2.0) * 1.2;
            let y = tip.1 - sf;
            gb.put(
                x.round() as i32,
                y.round() as i32,
                rgb(0.12, 0.14, 0.14),
                N_UP,
                ground_y,
                1.0,
            );
        }
    }
    let open = g.gate_open;
    for hgt in 0..7 {
        for dx in -2..=2i32 {
            if dx.abs() == 2 && hgt >= 5 {
                continue;
            }
            let wx = cx0 as i32 + dx;
            let wy = base_y - 1 - hgt;
            gb.put(
                wx,
                wy,
                rgb(0.01, 0.012, 0.012),
                normalize([0.0, 0.8, 0.6]),
                ground_y,
                1.0,
            );
            if open {
                let p = 0.7 + 0.3 * (t * 2.0 + hgt as f32).sin();
                gb.emit(wx, wy, rgb(0.02, 0.09, 0.05) * p);
            }
        }
    }
    let rune_k = if open { 0.18 } else { 0.07 };
    for hgt in 0..8 {
        if hgt % 2 == 0 {
            let p = 0.6 + 0.4 * (t * 1.5 + hgt as f32).sin();
            gb.emit(
                cx0 as i32 - 3,
                base_y - 1 - hgt,
                rgb(0.05, 0.25, 0.14) * (rune_k * p * 4.0),
            );
            gb.emit(
                cx0 as i32 + 3,
                base_y - 1 - hgt,
                rgb(0.05, 0.25, 0.14) * (rune_k * p * 4.0),
            );
        }
    }
}

/// Ysh, the Waking God: a coiled mass with writhing tentacles and one eye.
pub fn draw_boss(gb: &mut GBuffer, g: &Game) {
    let b = &g.boss;
    let t = g.time;
    let cx = (b.center.0 * 4 + 2) as f32;
    let cy = (b.center.1 * 4 + 2) as f32;
    let fade = if b.dead {
        (1.0 - g.ending_t / 4.5).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let wake = if b.awake { 1.0 } else { 0.55 };
    let body = rgb(0.085, 0.06, 0.11);
    let gy = cy + 7.0;
    for k in 0..7 {
        let kf = k as f32;
        let base = kf / 7.0 * TAU + (t * 0.3 + kf).sin() * 0.25;
        let len =
            (11.0 + 5.0 * ((t * 0.7 + kf * 1.7).sin() * 0.5 + 0.5)) * wake * (0.3 + 0.7 * fade);
        let mut ang = base;
        let mut x = cx + ang.cos() * 6.0;
        let mut y = cy + ang.sin() * 4.0;
        let steps = len as i32;
        for s in 0..steps {
            let sf = s as f32 / len.max(1.0);
            ang += (t * 1.6 + kf * 2.1 + s as f32 * 0.35).sin() * 0.11;
            x += ang.cos();
            y += ang.sin() * 0.75;
            let r = 1.7 * (1.0 - sf) + 0.45;
            let col = body.lerp(rgb(0.15, 0.10, 0.19), sf * 0.6);
            gb.ball(x, y, r, col, y + r + 0.5, 1.0);
            if s % 3 == 1 && sf > 0.2 {
                gb.emit(x.round() as i32, y.round() as i32, rgb(0.05, 0.03, 0.07));
            }
        }
    }
    let br = (9.0 + 0.6 * (t * 1.1).sin()) * (0.5 + 0.5 * fade);
    gb.blob(cx, cy - 1.5, br, 1.2, 777, t * 0.8, body, gy, 1.0);
    gb.blob(
        cx - 2.5,
        cy - 4.5,
        br * 0.45,
        0.6,
        778,
        t,
        body * 1.5,
        gy,
        1.0,
    );
    gb.blob(
        cx + 3.0,
        cy - 3.0,
        br * 0.35,
        0.6,
        779,
        t * 1.2,
        body * 1.3,
        gy,
        1.0,
    );
    for y in (cy - br - 3.0) as i32..=(cy + br + 1.0) as i32 {
        for x in (cx - br - 2.0) as i32..=(cx + br + 2.0) as i32 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - (cy - 1.5);
            let d = (dx * dx + dy * dy).sqrt();
            if d > br + 0.5 {
                continue;
            }
            let ang = dy.atan2(dx);
            let vein = (ang * 5.0 + d * 0.55 - t * 0.6).sin();
            if vein > 0.93 {
                let p = 0.5 + 0.5 * (t * 1.4 + d * 0.3).sin();
                gb.emit(x, y, rgb(0.09, 0.03, 0.12) * (p * fade));
            }
            if d > br - 1.2 && dy < 0.0 {
                gb.emit(x, y, rgb(0.03, 0.02, 0.05) * fade);
            }
        }
    }
    if b.hurt > 0.0 {
        let k = b.hurt * 3.0;
        for y in (cy - br - 2.0) as i32..=(cy + br) as i32 {
            for x in (cx - br) as i32..=(cx + br) as i32 {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - (cy - 1.5);
                if dx * dx + dy * dy < br * br {
                    gb.emit(x, y, rgb(0.10, 0.14, 0.14) * k);
                }
            }
        }
    }
    let open = b.eye * fade;
    let ex = cx;
    let ey = cy - 2.5;
    if open < 0.08 {
        for dx in -4..=4 {
            let x = (ex + dx as f32).round() as i32;
            let y = (ey + (dx as f32 / 4.0).powi(2) * 0.8).round() as i32;
            gb.put(x, y, rgb(0.03, 0.02, 0.04), N_UP, gy, 1.0);
            gb.emit(x, y, rgb(0.05, 0.025, 0.07) * (0.6 + 0.4 * (t * 1.3).sin()));
        }
    } else {
        let rx = 4.8;
        let ry = 0.5 + 2.6 * open;
        let (px, py) = g.player_px();
        let lookx = ((px - ex) / 20.0).clamp(-1.0, 1.0);
        let looky = ((py - ey) / 20.0).clamp(-1.0, 1.0);
        for y in (ey - ry - 1.0) as i32..=(ey + ry + 1.0) as i32 {
            for x in (ex - rx - 1.0) as i32..=(ex + rx + 1.0) as i32 {
                let u = (x as f32 + 0.5 - ex) / rx;
                let v = (y as f32 + 0.5 - ey) / ry;
                if u * u + v * v > 1.0 {
                    continue;
                }
                let mut c = rgb(0.60, 0.62, 0.56) * (0.8 + 0.2 * (1.0 - v.abs()));
                let mut e = rgb(0.05, 0.06, 0.05) * open;
                let iu = x as f32 + 0.5 - (ex + lookx * 1.8);
                let iv = y as f32 + 0.5 - (ey + looky * 0.8);
                let ir = 2.1;
                if iu * iu + iv * iv < ir * ir {
                    c = rgb(0.12, 0.42, 0.36);
                    e = rgb(0.10, 0.45, 0.38) * (open * (0.8 + 0.2 * (t * 4.0).sin()));
                    if iu.abs() < 0.6 && iv.abs() < 1.8 {
                        c = Rgb::BLACK;
                        e = Rgb::BLACK;
                    }
                } else if hashf(x, y, 4242) < 0.12 {
                    c = c * 0.7;
                }
                gb.put(x, y, c, normalize([u * 0.5, v * 0.5, 1.0]), gy, 1.0);
                gb.emit(x, y, e);
            }
        }
    }
}

pub fn draw_strikes(gb: &mut GBuffer, g: &Game) {
    let cx = (g.boss.center.0 * 4 + 2) as f32;
    let cy = (g.boss.center.1 * 4 + 1) as f32;
    for s in g.strikes.iter() {
        let a = (s.t / 0.3).clamp(0.0, 1.0);
        let tx = (s.x * 4 + 2) as f32;
        let ty = (s.y * 4 + 2) as f32;
        let steps = 24;
        for k in 0..=steps {
            let f = k as f32 / steps as f32;
            let bend = (f * std::f32::consts::PI).sin() * 6.0;
            let x = cx + (tx - cx) * f;
            let y = cy + (ty - cy) * f - bend;
            let r = 1.9 * (1.0 - f) + 0.6;
            gb.ball(x, y, r, rgb(0.10, 0.07, 0.13), ty + 2.0, a);
        }
    }
}

/// Nhal, who keeps the water: a vast pale eel coiled in the last pool. Under
/// the water it is a dark shape and a ring of bubbles; when it rises to
/// breathe, its head comes up with eyes like wells and gills that flutter.
pub fn draw_nhal(gb: &mut GBuffer, g: &Game) {
    let n = &g.nhal;
    let t = g.time;
    let cx = (n.center.0 * 4 + 2) as f32;
    let cy = (n.center.1 * 4 + 2) as f32;
    let gy = cy + 6.0;
    let rise = n.rise;
    let pale = rgb(0.62, 0.66, 0.66);
    let hurt = if n.hurt > 0.0 { 0.4 } else { 0.0 };
    // the coils, always half under water
    for k in 0..26 {
        let kf = k as f32 / 26.0;
        let a = kf * TAU * 1.4 + t * 0.35;
        let r = 4.0 + 1.6 * (kf * 7.0 + t).sin() * 0.3;
        let x = cx + a.cos() * r;
        let y = cy + 1.0 + a.sin() * r * 0.55;
        let above = a.sin() < 0.0 || rise > 0.3;
        let rad = 1.5 + 0.4 * (1.0 - kf);
        if above {
            let col = pale.lerp(rgb(0.30, 0.36, 0.40), 0.6 - 0.5 * rise) * (1.0 + hurt);
            gb.ball(
                x,
                y - rise * 1.5,
                rad * (0.6 + 0.4 * rise),
                col,
                gy,
                0.55 + 0.45 * rise,
            );
        } else if let Some(i) = gb.index_world(x as i32, y as i32) {
            gb.albedo[i] = gb.albedo[i] * 0.55;
        }
    }
    if rise < 0.15 {
        // bubbles where it breathes under the surface
        for k in 0..4 {
            let ph = fract(t * 1.3 + k as f32 * 1.7);
            let x = cx + (k as f32 * 2.1 - 3.0) + (t + k as f32).sin();
            let y = cy - ph * 2.0;
            gb.put(
                x.round() as i32,
                y.round() as i32,
                rgb(0.6, 0.7, 0.75),
                N_UP,
                gy,
                0.6 * (1.0 - ph),
            );
        }
        if n.drinking > 0.0 {
            for k in 0..8 {
                let a = k as f32 / 8.0 * TAU + t * 3.0;
                let x = cx + a.cos() * 5.0;
                let y = cy + a.sin() * 2.6;
                gb.emit(x.round() as i32, y.round() as i32, rgb(0.20, 0.32, 0.42));
            }
        }
        return;
    }
    // the neck, rising out of the pool
    let hx = cx + (t * 0.9).sin() * 1.2 * rise;
    let hy = cy - 3.0 - 6.0 * rise + (t * 2.2).sin() * 0.6;
    for k in 0..8 {
        let f = k as f32 / 7.0;
        let x = cx + (hx - cx) * f + (f * 3.0 + t).sin() * 0.8;
        let y = cy + 1.0 + (hy + 3.0 - cy - 1.0) * f;
        gb.ball(x, y, 2.6 - 0.6 * f, pale * (0.85 + 0.1 * f), gy, 1.0);
    }
    // the head: long, flat, pale as a drowned thing
    let hr = 4.4;
    gb.blob(hx, hy, hr, 0.4, 4747, t * 0.5, pale * (1.0 + hurt), gy, 1.0);
    gb.blob(
        hx,
        hy + 3.2,
        hr * 0.75,
        0.3,
        4748,
        t * 0.6,
        pale * 0.82,
        gy,
        1.0,
    );
    // gill slits, fluttering for air
    let flap = ((t * 9.0).sin() * 0.5 + 0.5) * rise;
    for s in [-1.0f32, 1.0] {
        for k in 0..3 {
            let x = hx + s * (hr - 0.6 + flap * 1.4);
            let y = hy + 1.0 + k as f32 * 1.2;
            gb.put(
                x.round() as i32,
                y.round() as i32,
                rgb(0.20, 0.10, 0.12),
                side(s * 0.7),
                gy,
                1.0,
            );
        }
    }
    // eyes like wells: deep and dark, with a cold glint far down
    for s in [-1.0f32, 1.0] {
        let ex = hx + s * 2.0;
        let ey = hy - 0.8;
        for (dx, dy) in [(-1, 0), (0, 0), (1, 0), (0, -1), (0, 1), (-1, 1), (1, 1)] {
            let x = (ex + dx as f32).round() as i32;
            let y = (ey + dy as f32).round() as i32;
            gb.put(x, y, rgb(0.01, 0.02, 0.03), N_UP, gy, 1.0);
        }
        gb.emit(
            ex.round() as i32,
            (ey + 0.5).round() as i32,
            rgb(0.30, 0.55, 0.75) * rise,
        );
    }
    // the mouth, gasping like a fish on a dry bank
    let open = ((t * 3.0).sin() * 0.5 + 0.5) * rise;
    for dx in -2i32..=2 {
        let y = (hy + 3.6 + open * (1.0 - dx.abs() as f32 * 0.3)).round() as i32;
        gb.put(
            (hx + dx as f32).round() as i32,
            y,
            rgb(0.06, 0.03, 0.04),
            N_UP,
            gy,
            1.0,
        );
    }
}

/// How strongly the small lights burn in the pews of the chapel of small
/// lights here (0 by day, and anywhere else).
pub fn chapel_lights(g: &Game, tx: i32, ty: i32) -> f32 {
    if g.cur != MapId::Wild {
        return 0.0;
    }
    let near = g.sites.iter().any(|s| {
        s.kind == crate::sites::SiteKind::Chapel && (s.x - tx).abs() <= 3 && (s.y - ty).abs() <= 3
    });
    if !near {
        return 0.0;
    }
    1.0 - smoothstep(0.08, 0.3, g.daylight())
}
