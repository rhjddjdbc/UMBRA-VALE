//! UMBRA VALE - The Dying Lantern
//!
//! A small, dark adventure rendered entirely with the upper half block
//! character: every terminal cell is two vertical pixels (foreground = top,
//! background = bottom). Truecolor with a 256 color fallback.
//!
//! Controls: WASD / arrows move (walk into things to talk, pray, strike,
//! drink), E / Enter interact, Space dodge (Shift+arrow: dodge that way),
//! L open the lantern, X switch weapons, I pack, J journal, M map, H herb,
//! G eat, T drink, F bow, B campfire, C color mode, + / - brightness,
//! ? help, Q quit.
//!
//! Four difficulties, permanent death, no saving. After Ysh comes a new
//! open world, random every time; it dries out, and part two begins.
//!
//! Options: see `USAGE` below (`--help` prints it).
//!
//! Module map:
//!   engine    pixel engine: colors, layers, G-buffer, primitives, noise, rng
//!   term      half block output, diff presentation, color modes
//!   world     tiles, maps, transmittance, the seeded story world
//!   dungeon   the generator for the Barrow, the Nave, the Mine, the Spire
//!             and the Wellspring
//!   wild      the random open world, its drought plan, the day and night
//!   sites     the handmade places put into it: Lowfold, the chapel, ...
//!   entities  player, people, creatures, items, particles
//!   quest     items, stages, flags, side quests, secrets, all dialogue
//!   sprites   pixel art and the bitmap font
//!   game      state, difficulty, dialogue, death, endings, camera
//!   interact  movement and everything you can walk into
//!   ai        creatures, guardians, Ysh, Nhal, arrows, blows
//!   survival  hunger, thirst, the drought, wildlife, part two, ambience
//!   render    lighting, memory fog, sprites, post effects
//!   tiles     painting ground, walls, objects and the set pieces
//!   ui        panels, HUD, title, journal, map, endings, portraits
//!   input     key mapping

mod ai;
mod audio;
mod demo;
mod dungeon;
mod engine;
mod entities;
mod game;
mod hear;
mod input;
mod interact;
mod lang;
mod num;
mod quest;
mod render;
mod sites;
mod sprites;
mod survival;
mod term;
mod tiles;
mod typist;
mod ui;
mod wild;
mod world;

#[cfg(test)]
mod bench;
#[cfg(test)]
mod fuzz;
#[cfg(test)]
mod tests;

use std::io::{self, IsTerminal, Write};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::{cursor, execute, terminal};

use game::{Difficulty, Game};
use render::Renderer;
use term::{ColorMode, Screen};

const FRAME: Duration = Duration::from_millis(33);

/// What `--help` prints.
const USAGE: &str = "\
UMBRA VALE - The Dying Lantern

  umbra_vale [options]

  --lang <en|de|ru|es>  the language (otherwise the system's; L on the title)
  --truecolor           force 24 bit color output
  --256                 force 256 color output (C in the game switches)
  --volume <0..10>      how loud the game starts (, and . in the game)
  --no-music            sound effects, no music (V in the game)
  --mute                no sound at all
  --help, --version

Developer tools:
  --snapshot <scene> <file> [cols rows]  render a scene to a text dump
      --seed <n>   the seed of the open world scenes
      --cloak <n>  the color of the bearer's cloak
  --record <dir> [cols rows]    play the gameplay tour into frames and
                                its soundtrack (audio.wav)
  --sound-gallery <file.wav>    every sound and all the music in one file
  --sound-files <dir>           every sound as a file of its own
  --soundtrack <dir> [seconds]  every piece of music as a file of its own
";

/// The options and how many values each may be followed by.
const OPTIONS: [(&str, usize); 17] = [
    ("--256", 0),
    ("--truecolor", 0),
    ("--mute", 0),
    ("--no-music", 0),
    ("--help", 0),
    ("-h", 0),
    ("--version", 0),
    ("-V", 0),
    ("--lang", 1),
    ("--volume", 1),
    ("--seed", 1),
    ("--cloak", 1),
    ("--snapshot", 4),
    ("--record", 3),
    ("--sound-gallery", 1),
    ("--sound-files", 1),
    ("--soundtrack", 2),
];

/// Are the arguments ones the game knows? A mistyped option is said, not
/// passed over: `--mut` must not start a game with the sound on.
fn check_args(args: &[String]) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let Some(&(_, values)) = OPTIONS.iter().find(|o| o.0 == a) else {
            return Err(if a.starts_with('-') {
                format!("unknown option '{}'", a)
            } else {
                format!("unexpected argument '{}'", a)
            });
        };
        // its values: whatever follows that is not an option itself
        let mut n = 0;
        while n < values && args.get(i + 1 + n).is_some_and(|v| !v.starts_with("--")) {
            n += 1;
        }
        let value = args.get(i + 1).filter(|_| n > 0);
        match a {
            "--lang" if value.and_then(|v| lang::Lang::parse(v)).is_none() => {
                return Err("--lang wants en, de, ru or es".into());
            }
            "--volume"
                if !value
                    .and_then(|v| v.parse::<u8>().ok())
                    .is_some_and(|v| v <= game::VOLUME_MAX) =>
            {
                return Err("--volume wants a number from 0 to 10".into());
            }
            "--seed" if value.and_then(|v| v.parse::<u64>().ok()).is_none() => {
                return Err("--seed wants a number".into());
            }
            "--cloak" if value.and_then(|v| v.parse::<usize>().ok()).is_none() => {
                return Err("--cloak wants a number".into());
            }
            _ => {}
        }
        i += 1 + n;
    }
    Ok(())
}

fn restore_terminal() {
    let mut out = io::stdout();
    // (a frame cut off half way would leave the terminal waiting for the
    // end of its synchronized update)
    let _ = out.write_all(term::SYNC_END.as_bytes());
    let _ = out.write_all(b"\x1b[0m\x1b[?7h");
    let _ = execute!(
        out,
        event::DisableFocusChange,
        cursor::Show,
        terminal::LeaveAlternateScreen
    );
    let _ = terminal::disable_raw_mode();
    let _ = out.flush();
}

/// Restores the terminal when dropped, even on early return.
struct TermGuard;

impl TermGuard {
    fn new() -> io::Result<TermGuard> {
        terminal::enable_raw_mode()?;
        // from here on, whatever fails puts the terminal back as it was
        let set_up = || -> io::Result<()> {
            let mut out = io::stdout();
            // the terminal says when its window loses the focus (where it
            // can): the world waits then
            execute!(
                out,
                terminal::EnterAlternateScreen,
                cursor::Hide,
                terminal::Clear(terminal::ClearType::All),
                event::EnableFocusChange
            )?;
            // no line wrap: writing the last column must never scroll
            out.write_all(b"\x1b[?7l")?;
            out.flush()
        };
        match set_up() {
            Ok(()) => Ok(TermGuard),
            Err(e) => {
                restore_terminal();
                Err(e)
            }
        }
    }
}

impl Drop for TermGuard {
    fn drop(&mut self) {
        restore_terminal();
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{}", USAGE);
        return Ok(());
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("umbra_vale {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if let Err(e) = check_args(&args[1.min(args.len())..]) {
        eprintln!("umbra_vale: {} (--help lists the options)", e);
        std::process::exit(2);
    }
    let mut mode = ColorMode::detect();
    if args.iter().any(|a| a == "--256") {
        mode = ColorMode::Ansi256;
    }
    if args.iter().any(|a| a == "--truecolor") {
        mode = ColorMode::TrueColor;
    }
    if let Some(i) = args.iter().position(|a| a == "--sound-gallery") {
        let path = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| "sounds.wav".to_string());
        let (samples, list) = audio::gallery();
        for (t, name) in list {
            println!("{:>3}:{:05.2}  {}", (t / 60.0) as u32, t % 60.0, name);
        }
        return audio::write_wav(&path, &samples);
    }
    if let Some(i) = args.iter().position(|a| a == "--sound-files") {
        let dir = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| "sounds".to_string());
        let n = audio::sound_files(&dir)?;
        println!("{} files in {}", n, dir);
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--soundtrack") {
        let dir = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| "soundtrack".to_string());
        let secs = args.get(i + 2).and_then(|v| v.parse().ok()).unwrap_or(75.0);
        let n = audio::soundtrack(&dir, secs)?;
        println!("{} pieces of music in {}", n, dir);
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--record") {
        let dir = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| "frames".to_string());
        let cols = args.get(i + 2).and_then(|v| v.parse().ok()).unwrap_or(100);
        let rows = args.get(i + 3).and_then(|v| v.parse().ok()).unwrap_or(28);
        return demo::record(&dir, cols, rows, args_lang());
    }
    if let Some(i) = args.iter().position(|a| a == "--snapshot") {
        let scene = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| "village".to_string());
        let path = args
            .get(i + 2)
            .cloned()
            .unwrap_or_else(|| "snapshot.txt".to_string());
        let cols = args.get(i + 3).and_then(|v| v.parse().ok()).unwrap_or(100);
        let rows = args.get(i + 4).and_then(|v| v.parse().ok()).unwrap_or(28);
        let seed = args
            .iter()
            .position(|a| a == "--seed")
            .and_then(|k| args.get(k + 1))
            .and_then(|v| v.parse::<u64>().ok());
        return snapshot(&scene, &path, cols, rows, mode, seed);
    }

    // the game draws in a terminal: with its output going to a file or a
    // pipe there is nothing to draw in
    if !io::stdout().is_terminal() {
        eprintln!("umbra_vale: the game needs a terminal to draw in (--help lists the options)");
        std::process::exit(1);
    }

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        audio::quiet::end();
        default_hook(info);
    }));

    // The sound starts once, before the screen is taken: the audio thread
    // runs on its own from here on. Its library's warnings would draw over
    // the game, so stderr is quiet until the game ends.
    let sound_on = !args.iter().any(|a| a == "--mute");
    let no_music = args.iter().any(|a| a == "--no-music");
    audio::quiet::begin();
    let mut player = audio::Player::new(sound_on);
    let result = TermGuard::new().and_then(|guard| {
        let r = run(mode, &mut player, no_music);
        drop(guard);
        r
    });
    drop(player);
    // stderr speaks again before anything is said, a failure included
    audio::quiet::end();
    match result {
        Ok(lang) => {
            println!("{}", lang::tr(lang, "The lantern is set down. Goodbye."));
            Ok(())
        }
        Err(e) => {
            eprintln!("umbra_vale: {}", e);
            std::process::exit(1);
        }
    }
}

/// `--lang xx` or the system language.
fn args_lang() -> lang::Lang {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--lang")
        .and_then(|k| args.get(k + 1))
        .and_then(|v| lang::Lang::parse(v))
        .unwrap_or_else(lang::Lang::from_env)
}

fn run(mode: ColorMode, player: &mut audio::Player, no_music: bool) -> io::Result<lang::Lang> {
    let mut out = io::stdout();
    let (cols, rows) = terminal::size()?;
    let mut screen = Screen::new(cols as i32, rows as i32, mode);
    let mut game = Game::new(Difficulty::Medium, mode, 1.0);
    game.lang = args_lang();
    game.view = (screen.cols, screen.rows);
    if no_music {
        game.sound_mode = 1;
    }
    if let Some(v) = args_volume() {
        game.volume = v.min(game::VOLUME_MAX);
    }
    // without a sound device the game says so once, when play begins
    let mut warned = player.is_on() || std::env::args().any(|a| a == "--mute");
    let mut renderer = Renderer::new();
    let mut last = Instant::now();
    // the window has lost the focus: nobody is looking
    let mut unfocused = false;
    // what the last frame on the screen showed of a world standing still
    // (None: it was not standing still): while nothing changes, there is
    // nothing to draw
    let mut still: Option<(bool, bool, bool, game::Mode)> = None;
    loop {
        let deadline = last + FRAME;
        // a key or a new size: the frame is drawn, whatever it shows
        let mut woke = false;
        loop {
            let now = Instant::now();
            let timeout = deadline.saturating_duration_since(now);
            if !event::poll(timeout)? {
                break;
            }
            let ev = event::read()?;
            woke |= matches!(ev, Event::Key(_) | Event::Resize(..));
            match ev {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    let action = input::map_key(&k);
                    if unfocused && action != input::Action::QuitNow {
                        // somebody is back (not every terminal says when the
                        // focus returns): this key only wakes the world
                        unfocused = false;
                        game.hold = false;
                    } else {
                        game.handle(action);
                    }
                    // a key's sound plays at once, not a frame later
                    for s in game.sounds.drain(..) {
                        player.play(s);
                    }
                }
                Event::FocusLost => unfocused = true,
                Event::FocusGained => unfocused = false,
                Event::Resize(c, r) => {
                    screen.resize(c as i32, r as i32);
                    game.view = (screen.cols, screen.rows);
                }
                _ => {}
            }
            if game.quit {
                return Ok(game.lang);
            }
        }
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(0.1);
        last = now;
        // a world nobody can see stands still: the window is somewhere
        // behind, or too small to show it
        game.hold = unfocused || !render::layout(screen.cols, screen.rows).ok;
        game.update(dt);
        // the sounds of this frame go to the audio thread; nothing waits
        for s in game.sounds.drain(..) {
            player.play(s);
        }
        player.set_mood(game.music_mood());
        player.set_tension(game.tension());
        let (water, fire) = game.air();
        player.set_air(water, fire);
        let (music, effects) = game.volumes();
        player.set_volume(music, effects);
        if !warned && game.mode == game::Mode::Playing {
            game.msg("No sound: no audio device was found.");
            warned = true;
        }
        // a world that stands still (paused, or nobody looking) looks the
        // same frame after frame: it is drawn once, and again only when
        // something changes (a key, the size, the question to leave)
        let now_still = (game.paused || game.hold).then_some((
            game.paused,
            game.hold,
            game.quit_t > 0.0,
            game.mode,
        ));
        if now_still.is_some() && now_still == still && !woke {
            continue;
        }
        still = now_still;
        screen.set_mode(game.color_mode);
        renderer.draw(&game, &mut screen);
        game.apply_seen(&renderer.seen);
        screen.present(&mut out)?;
    }
}

/// `--volume <0..10>`: how loud the game starts (the keys , and . change it).
fn args_volume() -> Option<u8> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--volume")
        .and_then(|k| args.get(k + 1))
        .and_then(|v| v.parse::<u8>().ok())
}

/// `--cloak <n>` (with --snapshot): which cloak the bearer wears.
fn args_cloak() -> Option<usize> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--cloak")
        .and_then(|k| args.get(k + 1))
        .and_then(|v| v.parse::<usize>().ok())
}

/// Developer tool: simulate a named scene for a few seconds and write the
/// final cell grid as text (see Screen::dump). Used to check the pixel art.
fn snapshot(
    scene: &str,
    path: &str,
    cols: i32,
    rows: i32,
    mode: ColorMode,
    seed: Option<u64>,
) -> io::Result<()> {
    let mut game = Game::new(Difficulty::Medium, mode, 1.0);
    game.view = (cols, rows);
    if let Some(k) = args_cloak() {
        game.cloak = k;
    }
    game.lang = args_lang();
    game.debug_scene(scene);
    if let Some(s) = seed {
        if game.cur == world::MapId::Wild {
            game.enter_wild_seeded(s);
            game.dialogue = None;
            game.mode = game::Mode::Playing;
            game.day_t = 0.25;
        }
    }
    let mut screen = Screen::new(cols, rows, mode);
    let mut renderer = Renderer::new();
    let frames = if scene.starts_with("ending") {
        2
    } else if scene.starts_with("fx") {
        3
    } else {
        45
    };
    for _ in 0..frames {
        game.update(1.0 / 30.0);
        renderer.draw(&game, &mut screen);
        game.apply_seen(&renderer.seen);
    }
    std::fs::write(path, screen.dump())
}
