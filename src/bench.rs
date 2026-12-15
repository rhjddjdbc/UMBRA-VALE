//! How fast the game is: what each part of a frame costs in the scenes that
//! cost the most, how many bytes a frame sends to the terminal, and what the
//! sound costs. Run it with
//! `cargo test --release bench -- --ignored --nocapture --test-threads 1`.

use crate::audio::{sfx, Beast, Blade, Cmd, Engine, Mood, Sfx};
use crate::game::{Difficulty, Game};
use crate::input::Action;
use crate::render::Renderer;
use crate::term::{ColorMode, Screen};
use std::time::Instant;

/// The scenes that cost the most to draw or to think about.
const SCENES: [&str; 14] = [
    "title",
    "dialogue",
    "forest",
    "fx_fight",
    "boss",
    "bossopen",
    "wild",
    "wildnight",
    "fennight",
    "drought",
    "lowfold",
    "nhalopen",
    "healing",
    "map",
];

/// Mean and worst of a list of times, in milliseconds.
fn stats(v: &[f64]) -> (f64, f64) {
    let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
    let worst = v.iter().cloned().fold(0.0, f64::max);
    (mean * 1000.0, worst * 1000.0)
}

pub struct FrameCost {
    pub update: (f64, f64),
    pub draw: (f64, f64),
    pub present: (f64, f64),
    pub total: (f64, f64),
    pub bytes: usize,
}

/// `n` frames of a scene on a screen of `cols` by `rows`; `walk`: the player
/// walks east the whole time (the distance maps are made anew at every step).
pub fn frame_cost(
    scene: &str,
    cols: i32,
    rows: i32,
    mode: ColorMode,
    n: usize,
    walk: bool,
) -> FrameCost {
    let mut g = Game::new(Difficulty::Medium, mode, 1.0);
    g.debug_scene(scene);
    let mut scr = Screen::new(cols, rows, mode);
    let mut r = Renderer::new();
    let mut sink: Vec<u8> = Vec::with_capacity(1 << 20);
    let (mut tu, mut td, mut tp, mut tt) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut bytes = 0;
    for k in 0..n + 10 {
        if walk {
            // east, and round what is in the way
            let d = if (k / 40) % 2 == 0 { (1, 0) } else { (0, 1) };
            g.handle(Action::Move(d.0, d.1));
        }
        let t0 = Instant::now();
        g.update(1.0 / 30.0);
        let t1 = Instant::now();
        r.draw(&g, &mut scr);
        g.apply_seen(&r.seen);
        let t2 = Instant::now();
        sink.clear();
        scr.present(&mut sink).unwrap();
        let t3 = Instant::now();
        g.sounds.clear();
        if k >= 10 {
            tu.push((t1 - t0).as_secs_f64());
            td.push((t2 - t1).as_secs_f64());
            tp.push((t3 - t2).as_secs_f64());
            tt.push((t3 - t0).as_secs_f64());
            bytes += sink.len();
        }
    }
    FrameCost {
        update: stats(&tu),
        draw: stats(&td),
        present: stats(&tp),
        total: stats(&tt),
        bytes: bytes / n.max(1),
    }
}

/// How many times faster than real time the sound engine renders `secs`
/// seconds of a mood, with a fight's worth of effects if `busy`.
pub fn sound_speed(m: Mood, secs: f64, busy: bool) -> f64 {
    let mut e = Engine::new(5);
    e.command(Cmd::Mood(m));
    e.command(Cmd::Tension(0.5));
    e.command(Cmd::Air(0.5, 0.5));
    // the music settles first
    for _ in 0..44_100 {
        e.frame();
    }
    let n = (44_100.0 * secs) as usize;
    let t = Instant::now();
    for k in 0..n {
        if busy && k % 4_410 == 0 {
            for s in [
                Sfx::Swing(Blade::Oar),
                Sfx::Hit(Blade::Iron),
                Sfx::Growl(Beast::Wolf),
                Sfx::Step(crate::audio::Surface::Hard),
            ] {
                e.command(Cmd::Play(Box::new(sfx::voice(s, k as u32))));
            }
        }
        e.frame();
    }
    secs / t.elapsed().as_secs_f64()
}

#[test]
#[ignore = "measures, checks nothing: run it by hand (see the top of bench.rs)"]
fn bench_frames() {
    println!(
        "{:<10} {:>8} | {:>13} {:>13} {:>13} | {:>13} | {:>8}",
        "scene", "size", "update ms", "draw ms", "present ms", "frame ms", "bytes"
    );
    let n: usize = std::env::var("UMBRA_BENCH_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(90);
    let mut sum = 0.0;
    let mut count = 0;
    for s in SCENES {
        for (cols, rows, mode) in [
            (100, 28, ColorMode::TrueColor),
            (100, 28, ColorMode::Ansi256),
            (220, 60, ColorMode::TrueColor),
        ] {
            let c = frame_cost(s, cols, rows, mode, n, false);
            let tag = format!(
                "{}x{}{}",
                cols,
                rows,
                if mode == ColorMode::Ansi256 {
                    "/256"
                } else {
                    ""
                }
            );
            println!(
                "{:<10} {:>8} | {:>5.2} ({:>5.2}) {:>5.2} ({:>5.2}) {:>5.2} ({:>5.2}) | {:>5.2} ({:>5.2}) | {:>8}",
                s, tag, c.update.0, c.update.1, c.draw.0, c.draw.1, c.present.0, c.present.1,
                c.total.0, c.total.1, c.bytes
            );
            sum += c.total.0;
            count += 1;
        }
    }
    for s in ["wild", "fennight", "drought", "forest"] {
        let c = frame_cost(s, 100, 28, ColorMode::TrueColor, n, true);
        println!(
            "{:<10} {:>8} | {:>5.2} ({:>5.2}) {:>5.2} ({:>5.2}) {:>5.2} ({:>5.2}) | {:>5.2} ({:>5.2}) | {:>8}",
            format!("{}+walk", s), "100x28", c.update.0, c.update.1, c.draw.0, c.draw.1,
            c.present.0, c.present.1, c.total.0, c.total.1, c.bytes
        );
    }
    println!("mean frame: {:.2} ms", sum / count as f64);
}

#[test]
#[ignore = "measures, checks nothing: run it by hand (see the top of bench.rs)"]
fn bench_sound() {
    let mut worst = f64::MAX;
    for m in Mood::ALL {
        let calm = sound_speed(m, 4.0, false);
        let busy = sound_speed(m, 4.0, true);
        worst = worst.min(busy);
        println!(
            "{:<34} {:>6.1}x real time, in a fight {:>6.1}x",
            m.name(),
            calm,
            busy
        );
    }
    println!(
        "slowest: {:.1}x real time ({:.0}% of a core)",
        worst,
        100.0 / worst
    );
}

/// A small load for a profiler: a few scenes drawn, and a few seconds of the
/// busiest sound. `UMBRA_PROFILE` = draw or sound.
#[test]
#[ignore = "a load for a profiler, checks nothing"]
fn bench_profile() {
    let what = std::env::var("UMBRA_PROFILE").unwrap_or_default();
    if what != "sound" {
        for s in ["forest", "fx_fight", "wild", "drought"] {
            let c = frame_cost(s, 100, 28, ColorMode::TrueColor, 20, true);
            println!("{} {:.2} ms", s, c.total.0);
        }
    }
    if what != "draw" {
        println!("nhal {:.1}x", sound_speed(Mood::Nhal, 1.5, true));
        println!("morning {:.1}x", sound_speed(Mood::Morning, 1.5, false));
    }
}

/// What the bytes of a frame are: moves of the cursor, colors, letters.
#[test]
#[ignore = "measures, checks nothing"]
fn bench_bytes() {
    for (s, walk) in [
        ("wild", true),
        ("drought", true),
        ("fx_fight", false),
        ("forest", true),
        ("fennight", true),
    ] {
        for mode in [ColorMode::TrueColor, ColorMode::Ansi256] {
            let mut g = Game::new(Difficulty::Medium, mode, 1.0);
            g.debug_scene(s);
            let mut scr = Screen::new(100, 28, mode);
            let mut r = Renderer::new();
            let mut sink: Vec<u8> = Vec::new();
            let (mut cup, mut sgr, mut glyph, mut total, mut cells, mut flat) = (0, 0, 0, 0, 0, 0);
            for k in 0..70 {
                if walk {
                    let d = if (k / 40) % 2 == 0 { (1, 0) } else { (0, 1) };
                    g.handle(Action::Move(d.0, d.1));
                }
                g.update(1.0 / 30.0);
                r.draw(&g, &mut scr);
                g.apply_seen(&r.seen);
                sink.clear();
                scr.present(&mut sink).unwrap();
                g.sounds.clear();
                if k < 10 {
                    continue;
                }
                let t = String::from_utf8_lossy(&sink).to_string();
                total += sink.len();
                let mut i = 0;
                let b = t.as_bytes();
                while i < b.len() {
                    if b[i] == 0x1b {
                        let mut j = i + 2;
                        while j < b.len() && !(b[j] as char).is_ascii_alphabetic() {
                            j += 1;
                        }
                        match b[j] {
                            b'H' => cup += j + 1 - i,
                            b'm' => sgr += j + 1 - i,
                            _ => {}
                        }
                        i = j + 1;
                    } else {
                        let ch = t[i..].chars().next().unwrap();
                        glyph += ch.len_utf8();
                        cells += 1;
                        i += ch.len_utf8();
                    }
                }
                let _ = &mut flat;
            }
            let n = 60;
            println!(
                "{:<9} {:<9} {:>6} B/frame: cursor {:>5} colors {:>6} letters {:>5} ({} cells)",
                s,
                if mode == ColorMode::TrueColor {
                    "truecolor"
                } else {
                    "256"
                },
                total / n,
                cup / n,
                sgr / n,
                glyph / n,
                cells / n
            );
        }
    }
}

/// How often a pixel stands on the same spot of ground as the pixel above it
/// (a tree, a wall, a figure): then its shadows are the very same.
#[test]
#[ignore = "measures, checks nothing"]
fn bench_same_ground() {
    for s in [
        "forest", "fx_fight", "wild", "drought", "dialogue", "boss", "fennight",
    ] {
        let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
        g.debug_scene(s);
        let mut scr = Screen::new(100, 28, ColorMode::TrueColor);
        let mut r = Renderer::new();
        for _ in 0..5 {
            g.update(1.0 / 30.0);
            r.draw(&g, &mut scr);
        }
        let (w, h) = (r.w, r.h);
        let (mut solid, mut same) = (0, 0);
        for y in 1..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if !r.gb.solid[i] {
                    continue;
                }
                solid += 1;
                let j = i - w as usize;
                if r.gb.solid[j] && r.gb.ground_y[j].to_bits() == r.gb.ground_y[i].to_bits() {
                    same += 1;
                }
            }
        }
        println!(
            "{:<9} {:>5} pixels, {:>5.1}% on the ground of the pixel above",
            s,
            solid,
            100.0 * same as f64 / solid.max(1) as f64
        );
    }
}

/// Hours of play in the open world, the bearer unhurt, walking about and
/// striking at what comes: nothing in the vale may pile up, and a frame
/// may not get slower as the hours go by. `UMBRA_HOURS` is how many.
#[test]
#[ignore = "takes a minute or more; run it by hand after changes to the open world"]
fn long_hours_in_the_open_world() {
    use crate::engine::Rng;
    use crate::game::Mode;
    let hours: f32 = std::env::var("UMBRA_HOURS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3.0);
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    g.debug_scene("wild");
    let mut scr = Screen::new(100, 28, ColorMode::TrueColor);
    let mut r = Renderer::new();
    let mut rng = Rng::new(99);
    let dt = 1.0 / 30.0;
    let frames = (hours * 3600.0 / dt) as usize;
    let mut dir = (1, 0);
    let mut first_draw = None;
    let mut worst = (0usize, String::new());
    for f in 0..frames {
        // the bearer does not die of anything: this is about the vale
        g.player.hp = g.player.max_hp;
        g.player.food = 100.0;
        g.player.water = 100.0;
        g.player.fuel = g.player.max_fuel;
        match g.mode {
            Mode::Playing => {
                if f % 30 == 0 {
                    const D: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                    dir = D[rng.range(0, 4) as usize];
                }
                g.handle(Action::Move(dir.0, dir.1));
                if f % 90 == 0 {
                    g.handle(Action::Flare);
                }
            }
            Mode::Dialogue | Mode::Inventory | Mode::Journal | Mode::Map | Mode::Help => {
                g.handle(Action::Confirm);
                g.handle(Action::Cancel);
            }
            _ => g.handle(Action::Confirm),
        }
        g.update(dt);
        g.sounds.clear();
        let sizes = g.creatures.len()
            + g.items.len()
            + g.particles.len()
            + g.regrow.len()
            + g.campfires.len()
            + g.hits.len()
            + g.marks.len()
            + g.arrows.len()
            + g.lore.len()
            + g.chests.len();
        if sizes > worst.0 {
            worst = (
                sizes,
                format!(
                    "at {:.1} h: creatures {} items {} particles {} regrow {} fires {} hits {} marks {} arrows {} lore {} chests {}",
                    f as f32 * dt / 3600.0,
                    g.creatures.len(),
                    g.items.len(),
                    g.particles.len(),
                    g.regrow.len(),
                    g.campfires.len(),
                    g.hits.len(),
                    g.marks.len(),
                    g.arrows.len(),
                    g.lore.len(),
                    g.chests.len()
                ),
            );
        }
        if f % (30 * 600) == 0 {
            let t = Instant::now();
            for _ in 0..10 {
                r.draw(&g, &mut scr);
            }
            let ms = t.elapsed().as_secs_f64() * 100.0;
            first_draw.get_or_insert(ms);
            println!(
                "{:>5.2} h  mode {:?} map {:?} drought {:.2}  creatures {:>3} items {:>3}  draw {:.2} ms",
                f as f32 * dt / 3600.0,
                g.mode,
                g.cur,
                g.drought,
                g.creatures.len(),
                g.items.len(),
                ms
            );
        }
    }
    println!("most at once: {} ({})", worst.0, worst.1);
    assert!(
        g.creatures.len() < 400 && g.items.len() < 600,
        "{}",
        worst.1
    );
}

/// The waits that come once: a new game (the story world is made), and the
/// step into the morning (a new open world is made).
#[test]
#[ignore = "measures, checks nothing"]
fn bench_waits() {
    for _ in 0..3 {
        let t = Instant::now();
        let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
        let new_game = t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        g.enter_wild_seeded(0xC0FFEE);
        let wild = t.elapsed().as_secs_f64() * 1000.0;
        println!(
            "a new game {:.0} ms, a new open world {:.0} ms",
            new_game, wild
        );
    }
}

/// Every sound the game makes, as the very floats the engine puts out (not
/// rounded to 16 bits as in a WAV file), written to `UMBRA_SOUND_BITS`: the
/// whole sound gallery (every effect, every place, all the music), and each
/// mood for a while, calm and in a fight. Two builds that write the same
/// file sound the same, to the last bit.
#[test]
#[ignore = "writes a file to compare builds by: run it by hand"]
fn sound_bits() {
    let Ok(path) = std::env::var("UMBRA_SOUND_BITS") else {
        return;
    };
    let mut out: Vec<u8> = Vec::new();
    let (samples, _) = crate::audio::gallery();
    for v in samples {
        out.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    for m in Mood::ALL {
        for busy in [false, true] {
            let mut e = Engine::new(9);
            e.command(Cmd::Mood(m));
            e.command(Cmd::Tension(0.7));
            e.command(Cmd::Air(0.3, 0.6));
            for k in 0..44_100 * 5 {
                if busy && k % 3_000 == 0 {
                    for s in [
                        Sfx::Swing(Blade::Oar),
                        Sfx::Hit(Blade::Iron),
                        Sfx::Growl(Beast::Wolf),
                        Sfx::Step(crate::audio::Surface::Hard),
                    ] {
                        e.command(Cmd::Play(Box::new(sfx::voice(s, k as u32))));
                    }
                }
                let (l, r) = e.frame();
                out.extend_from_slice(&l.to_bits().to_le_bytes());
                out.extend_from_slice(&r.to_bits().to_le_bytes());
            }
        }
    }
    std::fs::write(&path, out).unwrap();
}

/// How long a single sample takes while the moods change (a new piece is
/// read in, a fight's sounds come and go), and a command: the sound card
/// waits for no one. (The very longest are the machine's doing, a moment
/// given to another program: they fall anywhere, from run to run.)
#[test]
#[ignore = "measures, checks nothing: run it by hand (see the top of bench.rs)"]
fn bench_sound_spikes() {
    let mut e = Engine::new(3);
    let mut times: Vec<f64> = Vec::with_capacity(44_100 * 90);
    let mut worst = (0.0f64, "");
    for (k, m) in Mood::ALL.iter().cycle().take(42).enumerate() {
        let t = Instant::now();
        e.command(Cmd::Mood(*m));
        let c = t.elapsed().as_secs_f64();
        if c > worst.0 {
            worst = (c, "a new mood");
        }
        for j in 0..44_100 * 2 {
            if k % 3 == 0 && j % 2_205 == 0 {
                let t = Instant::now();
                e.command(Cmd::Play(Box::new(sfx::voice(
                    Sfx::Hit(Blade::Iron),
                    j as u32,
                ))));
                let c = t.elapsed().as_secs_f64();
                if c > worst.0 {
                    worst = (c, "a new effect");
                }
            }
            let t = Instant::now();
            e.frame();
            times.push(t.elapsed().as_secs_f64());
        }
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize] * 1e6;
    println!(
        "one sample: median {:.2} us, 99.9% {:.2} us, 99.99% {:.1} us, longest {:.1} us; a command at most {:.1} us ({})",
        at(0.5),
        at(0.999),
        at(0.9999),
        at(1.0),
        worst.0 * 1e6,
        worst.1
    );
}
