//! Random play: a player who presses keys at random, in every scene of the
//! game, on screens of every size. Nothing it does may break the game: no
//! panic, no number out of its range, nobody standing inside a wall.

use crate::engine::Rng;
use crate::game::{Difficulty, Game, Mode};
use crate::input::Action;
use crate::render::Renderer;
use crate::term::{ColorMode, Screen};
use crate::tests::SCENES;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// The screens the random player plays on: from far too small to very large.
const SIZES: [(i32, i32); 12] = [
    (1, 1),
    (2, 3),
    (10, 4),
    (30, 9),
    (59, 17),
    (60, 16),
    (60, 17),
    (61, 18),
    (80, 24),
    (100, 28),
    (133, 41),
    (240, 70),
];

fn random_action(r: &mut Rng) -> Action {
    const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let d = DIRS[r.range(0, 4) as usize];
    match r.range(0, 100) {
        0..=44 => Action::Move(d.0, d.1),
        45..=59 => Action::Confirm,
        60..=64 => Action::Dodge(0, 0),
        65..=68 => Action::Dodge(d.0, d.1),
        69..=73 => Action::Flare,
        74..=76 => Action::Weapon,
        77..=79 => Action::Cancel,
        80..=81 => Action::Inventory,
        82 => Action::Journal,
        83 => Action::Map,
        84..=85 => Action::Herb,
        86..=87 => Action::Eat,
        88..=89 => Action::Drink,
        90..=92 => Action::Fire,
        93..=94 => Action::Build,
        95 => Action::Help,
        96 => Action::ToggleColor,
        97 => Action::Sound,
        98 => match r.range(0, 4) {
            0 => Action::Volume(1),
            1 => Action::Volume(-1),
            2 => Action::Pause,
            _ => Action::Quit,
        },
        _ => {
            if r.chance(0.5) {
                Action::Brighter
            } else {
                Action::Darker
            }
        }
    }
}

/// What must hold after every key and every frame.
fn check(g: &Game) -> Result<(), String> {
    let p = &g.player;
    let fail = |s: String| -> Result<(), String> { Err(s) };
    if p.hp > p.max_hp {
        return fail(format!("hp {} over max {}", p.hp, p.max_hp));
    }
    if !(p.fuel.is_finite() && p.fuel >= 0.0 && p.fuel <= p.max_fuel + 0.001) {
        return fail(format!("fuel {} of {}", p.fuel, p.max_fuel));
    }
    if !(p.food.is_finite() && (0.0..=100.001).contains(&p.food)) {
        return fail(format!("food {}", p.food));
    }
    if !(p.water.is_finite() && (0.0..=100.001).contains(&p.water)) {
        return fail(format!("water {}", p.water));
    }
    if !(g.cam.0.is_finite() && g.cam.1.is_finite()) {
        return fail(format!("camera {:?}", g.cam));
    }
    if !(p.move_t.is_finite() && p.from.0.is_finite() && p.from.1.is_finite()) {
        return fail("the step is not a number".into());
    }
    let m = g.map();
    if !m.inb(p.x, p.y) {
        return fail(format!("player at {:?} outside {:?}", (p.x, p.y), g.cur));
    }
    if g.mode == Mode::Dialogue && g.dialogue.is_none() {
        return fail("a conversation with nothing said".into());
    }
    if g.mode == Mode::Inventory && !g.inv.items.is_empty() && g.inv_sel >= g.inv.items.len() {
        return fail(format!("pack row {} of {}", g.inv_sel, g.inv.items.len()));
    }
    if let Some(d) = &g.dialogue {
        if d.page >= d.script.pages.len().max(1) {
            return fail(format!("page {} of {}", d.page, d.script.pages.len()));
        }
        if !d.script.choices.is_empty() && d.choice >= d.script.choices.len() {
            return fail(format!("choice {} of {}", d.choice, d.script.choices.len()));
        }
    }
    let t = g.tension();
    if !(t.is_finite() && (0.0..=1.0).contains(&t)) {
        return fail(format!("tension {}", t));
    }
    let (water, fire) = g.air();
    if !(water.is_finite() && fire.is_finite()) {
        return fail(format!("air {} {}", water, fire));
    }
    let (mu, fx) = g.volumes();
    if !(mu.is_finite() && fx.is_finite() && mu >= 0.0 && fx >= 0.0) {
        return fail(format!("volumes {} {}", mu, fx));
    }
    if !(g.drought.is_finite() && (0.0..=1.0).contains(&g.drought)) {
        return fail(format!("drought {}", g.drought));
    }
    if !(g.day_t.is_finite() && (0.0..=1.0001).contains(&g.day_t)) {
        return fail(format!("time of day {}", g.day_t));
    }
    if g.panel_pages() == 0 || (g.quit_t.is_nan() || g.quit_t < 0.0) {
        return fail(format!("{} pages, quit {}", g.panel_pages(), g.quit_t));
    }
    if g.sounds.len() > 64 || g.particles.len() > 480 {
        return fail(format!(
            "{} sounds, {} particles",
            g.sounds.len(),
            g.particles.len()
        ));
    }
    if g.messages.len() > 40 || g.creatures.len() > 4000 || g.marks.len() > 400 {
        return fail(format!(
            "{} messages, {} creatures, {} marks",
            g.messages.len(),
            g.creatures.len(),
            g.marks.len()
        ));
    }
    for c in g.creatures.iter().filter(|c| c.alive) {
        let cm = &g.maps[c.map.idx()];
        if !cm.inb(c.x, c.y) {
            return fail(format!(
                "{:?} at {:?} outside {:?}",
                c.kind,
                (c.x, c.y),
                c.map
            ));
        }
        if !(c.from.0.is_finite() && c.from.1.is_finite() && c.move_t.is_finite()) {
            return fail(format!("{:?} moves by no number", c.kind));
        }
    }
    let _ = g.music_mood();
    Ok(())
}

/// One random game: `frames` frames from a scene, on screens that change.
/// The error says what broke and at which frame.
fn play(seed: u64, frames: u32) -> Result<(), String> {
    let mut r = Rng::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5EED);
    let diff = Difficulty::ALL[r.range(0, 4) as usize];
    let mode = if r.chance(0.5) {
        ColorMode::TrueColor
    } else {
        ColorMode::Ansi256
    };
    let scene = SCENES[r.range(0, SCENES.len() as i32) as usize];
    let mut g = Game::new(diff, mode, 1.0);
    g.lang = crate::lang::Lang::ALL[r.range(0, 4) as usize];
    // some games begin at the title, as a player's would
    if r.chance(0.85) {
        g.debug_scene(scene);
    }
    let (c, w) = SIZES[r.range(0, SIZES.len() as i32) as usize];
    let mut screen = Screen::new(c, w, mode);
    g.view = (c, w);
    let mut renderer = Renderer::new();
    let mut sink: Vec<u8> = Vec::new();
    let what = |g: &Game, f: u32, e: String| {
        format!(
            "seed {} scene {} {:?} frame {} mode {:?} map {:?}: {}",
            seed, scene, diff, f, g.mode, g.cur, e
        )
    };
    for f in 0..frames {
        // a burst of keys now and then, as a held key gives
        let keys = match r.range(0, 10) {
            0..=3 => 0,
            4..=8 => 1,
            _ => r.range(2, 6),
        };
        for _ in 0..keys {
            let a = random_action(&mut r);
            g.handle(a);
            check(&g).map_err(|e| what(&g, f, format!("after {:?}: {}", a, e)))?;
        }
        g.quit = false;
        // now and then the window is somewhere behind, as the main loop
        // would say; and a pause never lasts
        g.hold = r.chance(0.03);
        if g.paused && r.chance(0.2) {
            g.handle(Action::Pause);
        }
        // frames of every length the main loop can give
        let dt = match r.range(0, 10) {
            0 => 0.0001,
            1 => 0.1,
            _ => 1.0 / 30.0,
        };
        g.update(dt);
        check(&g).map_err(|e| what(&g, f, e))?;
        if r.chance(0.02) {
            let (c, w) = SIZES[r.range(0, SIZES.len() as i32) as usize];
            screen.resize(c, w);
            g.view = (c, w);
        }
        if f % 3 == 0 {
            screen.set_mode(g.color_mode);
            renderer.draw(&g, &mut screen);
            g.apply_seen(&renderer.seen);
            sink.clear();
            screen
                .present(&mut sink)
                .map_err(|e| what(&g, f, e.to_string()))?;
        }
        g.sounds.clear();
    }
    Ok(())
}

fn play_caught(seed: u64, frames: u32) -> Result<(), String> {
    match catch_unwind(AssertUnwindSafe(|| play(seed, frames))) {
        Ok(r) => r,
        Err(e) => {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "a panic".to_string());
            Err(format!("seed {} panicked: {}", seed, msg))
        }
    }
}

/// A hundred random games of twenty seconds each.
#[test]
fn random_play_never_breaks_the_game() {
    let mut broken = Vec::new();
    for seed in 0..100 {
        if let Err(e) = play_caught(seed, 600) {
            broken.push(e);
        }
    }
    assert!(broken.is_empty(), "{:#?}", broken);
}

/// The long hunt: thousands of games, some of them minutes long. Run it with
/// `cargo test long_random_play -- --ignored --nocapture`; `UMBRA_FUZZ` is the
/// number of games and `UMBRA_FUZZ_FROM` the first seed.
#[test]
#[ignore = "takes minutes; run it by hand after changes to the rules"]
fn long_random_play() {
    let n: u64 = std::env::var("UMBRA_FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000);
    let from: u64 = std::env::var("UMBRA_FUZZ_FROM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    let mut broken = Vec::new();
    for seed in from..from + n {
        let frames = if seed % 10 == 0 { 6000 } else { 900 };
        if let Err(e) = play_caught(seed, frames) {
            println!("{}", e);
            broken.push(e);
        }
    }
    assert!(broken.is_empty(), "{} games broke", broken.len());
}
