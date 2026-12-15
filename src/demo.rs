//! The gameplay video: a fixed tour through the vale, played by a small
//! pilot and written out frame by frame (`--record <dir> [cols rows]`).
//! On its walks the pilot never goes into anything: it finds its way round
//! trees, stones and water, and keeps away from beasts that are not afraid
//! of it.
//!
//! Every frame is a text dump of the screen, the same format the snapshot
//! tool writes; `tools/video.py` turns the frames into an MP4 and a GIF.
//! `shots.txt` in the same folder names the shots and their first frames.
//! The sounds the game makes on the way, and the music of each place, are
//! rendered by the same synthesizer into `audio.wav`, the video's sound.

use crate::audio::{self, Mood, TimedCmd, Timeline};
use crate::entities::{Creature, Kind, Temper};
use crate::game::{self, Difficulty, Game, Mode};
use crate::input::Action;
use crate::lang::Lang;
use crate::render::Renderer;
use crate::term::{ColorMode, Screen};
use crate::world::{MapId, Region, Tile};
use std::collections::VecDeque;
use std::io;

/// One shot of the tour: a scene, how long it runs, and how fast the vale's
/// clock goes while it runs.
struct Shot {
    scene: &'static str,
    secs: f32,
    speed: f32,
    /// the night shots a little brighter, so they read on a small screen
    bright: f32,
}

const SHOTS: [Shot; 13] = [
    Shot {
        scene: "title",
        secs: 8.4,
        speed: 1.0,
        bright: 1.0,
    },
    Shot {
        scene: "intro",
        secs: 7.0,
        speed: 1.0,
        bright: 1.18,
    },
    Shot {
        scene: "forest",
        secs: 4.0,
        speed: 1.0,
        bright: 1.18,
    },
    Shot {
        scene: "battle",
        secs: 7.0,
        speed: 1.0,
        bright: 1.18,
    },
    Shot {
        scene: "burst",
        secs: 4.0,
        speed: 1.0,
        bright: 1.18,
    },
    Shot {
        scene: "bossopen",
        secs: 4.0,
        speed: 1.0,
        bright: 1.18,
    },
    Shot {
        scene: "wild",
        secs: 5.0,
        speed: 1.0,
        bright: 1.0,
    },
    Shot {
        scene: "meadow",
        secs: 4.0,
        speed: 1.0,
        bright: 1.0,
    },
    Shot {
        scene: "heath",
        secs: 4.0,
        speed: 1.0,
        bright: 1.0,
    },
    Shot {
        scene: "fennight",
        secs: 4.0,
        speed: 1.0,
        bright: 1.18,
    },
    Shot {
        scene: "lowfold",
        secs: 5.0,
        speed: 1.0,
        bright: 1.0,
    },
    Shot {
        scene: "nhalopen",
        secs: 5.0,
        speed: 1.0,
        bright: 1.0,
    },
    Shot {
        scene: "ending",
        secs: 7.0,
        speed: 2.6,
        bright: 1.0,
    },
];

const DT: f32 = 1.0 / 30.0;

pub fn record(dir: &str, cols: i32, rows: i32, lang: Lang) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut frame = 0u32;
    let mut index = String::new();
    let mut tl = Timeline::new();
    let fps = 1.0 / DT as f64;
    // the piece the video is playing as a shot ends
    let mut playing: Option<Mood> = None;
    for shot in SHOTS.iter() {
        let mut take = Take::open(shot, lang, cols, rows);
        index.push_str(&format!("{} {}\n", shot.scene, frame));
        let mut mood = take.g.music_mood();
        let t0 = frame as f64 / fps;
        // the video is cut like a film: every place has its own piece, and
        // the piece comes in where its players are all there; when the next
        // shot is of the same place or the same fight, the piece plays on
        if playing != Some(mood) {
            tl.at(t0, TimedCmd::Cut(mood, video_bar(mood)));
        }
        for s in take.g.sounds.drain(..) {
            tl.at(t0, TimedCmd::Play(s));
        }
        let n = (shot.secs / DT).round() as u32;
        let mut t = 0.0;
        for _ in 0..n {
            let prev = t;
            t += DT;
            take.frame(shot, prev, t);
            std::fs::write(format!("{}/f{:05}.txt", dir, frame), take.screen.dump())?;
            // what the game wanted to be heard in this frame
            let at = frame as f64 / fps;
            for s in take.g.sounds.drain(..) {
                tl.at(at, TimedCmd::Play(s));
            }
            if take.g.music_mood() != mood {
                mood = take.g.music_mood();
                tl.at(at, TimedCmd::Mood(mood));
            }
            tl.at(at, TimedCmd::Tension(take.g.tension()));
            let (water, fire) = take.g.air();
            tl.at(at, TimedCmd::Air(water, fire));
            frame += 1;
        }
        playing = Some(mood);
    }
    index.push_str(&format!("end {}\n", frame));
    std::fs::write(format!("{}/shots.txt", dir), index)?;
    let secs = frame as f64 / fps;
    let samples = tl.render(secs, 1.5);
    audio::write_wav(&format!("{}/audio.wav", dir), &samples)
}

/// One shot being played: the game, what draws it, and the pilot's walk.
struct Take {
    g: Game,
    r: Renderer,
    screen: Screen,
    walk: Walk,
}

impl Take {
    /// The shot set up and settled: a few quiet frames first, so lights and
    /// fades settle.
    fn open(shot: &Shot, lang: Lang, cols: i32, rows: i32) -> Take {
        let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, shot.bright);
        g.lang = lang;
        setup(&mut g, shot.scene);
        let mut take = Take {
            g,
            r: Renderer::new(),
            screen: Screen::new(cols, rows, ColorMode::TrueColor),
            walk: Walk::default(),
        };
        for _ in 0..4 {
            take.g.update(DT);
            take.r.draw(&take.g, &mut take.screen);
            take.g.apply_seen(&take.r.seen);
        }
        take
    }

    /// One frame: the pilot acts at second `t` (`prev` was the last frame),
    /// the vale moves on and the screen is drawn.
    fn frame(&mut self, shot: &Shot, prev: f32, t: f32) {
        pilot(&mut self.g, &mut self.walk, shot.scene, prev, t);
        self.g.update(DT * shot.speed);
        self.r.draw(&self.g, &mut self.screen);
        self.g.apply_seen(&self.r.seen);
    }
}

const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// How far a walk looks around it: this many tiles each way.
const SPAN: i32 = 60;

/// Ground a foot can be put on without a word, a pick-up or a door.
fn ground(t: Tile) -> bool {
    use Tile::*;
    matches!(
        t,
        Grass
            | Dirt
            | Road
            | Plaza
            | Ash
            | Bridge
            | Reeds
            | Rubble
            | Meadow
            | Flowers
            | ForestFloor
            | Sand
            | Stone
            | Marsh
            | Heath
            | Bog
            | CrackedPeat
            | DryBed
            | Pier
    )
}

/// Whether someone stands on (x, y): a step there would be a word or a blow.
fn occupied(g: &Game, x: i32, y: i32) -> bool {
    let cur = g.cur;
    g.npcs.iter().any(|n| n.map == cur && n.x == x && n.y == y)
        || g.creatures
            .iter()
            .any(|c| c.alive && !c.hidden && c.map == cur && c.x == x && c.y == y)
}

/// Whether a foot may be put on (x, y) without a bump, a word or a blow:
/// open ground with nobody on it.
fn open_ground(g: &Game, x: i32, y: i32) -> bool {
    ground(g.map().get(x, y)) && !occupied(g, x, y)
}

/// How near the pilot goes to a beast that is not afraid of it.
const AVOID: i32 = 4;

/// Where the beasts are that the pilot keeps away from: those that hunt
/// and those that turn on whoever comes too near. A moth is only a moth,
/// and a beast the pilot is already close to cannot be kept away from.
fn dangers(g: &Game) -> Vec<(i32, i32)> {
    let (px, py) = (g.player.x, g.player.y);
    g.creatures
        .iter()
        .filter(|c| {
            c.alive
                && !c.hidden
                && c.map == g.cur
                && c.kind != Kind::Moth
                && c.kind.temper() != Temper::Skittish
                && (c.x - px).abs() + (c.y - py).abs() > AVOID
        })
        .map(|c| (c.x, c.y))
        .collect()
}

fn near(places: &[(i32, i32)], x: i32, y: i32) -> bool {
    places
        .iter()
        .any(|p| (p.0 - x).abs() + (p.1 - y).abs() <= AVOID)
}

/// The ground a walk may use: open, in the region the walk begins in (a
/// place has one piece of music, so a shot stays in its place), and away
/// from the beasts.
struct Terrain<'a> {
    g: &'a Game,
    region: Region,
    avoid: Vec<(i32, i32)>,
}

impl<'a> Terrain<'a> {
    fn new(g: &'a Game) -> Terrain<'a> {
        Terrain {
            g,
            region: g.map().region(g.player.x, g.player.y),
            avoid: dangers(g),
        }
    }

    fn open(&self, x: i32, y: i32) -> bool {
        ground(self.g.map().get(x, y))
            && self.g.map().region(x, y) == self.region
            && !near(&self.avoid, x, y)
    }
}

/// How many steps over open ground each place around a place is from it.
struct Reach {
    x0: i32,
    y0: i32,
    steps: Vec<i32>,
}

impl Reach {
    /// Breadth first from (x, y) over the terrain.
    fn from(terrain: &Terrain, x: i32, y: i32) -> Reach {
        let side = (2 * SPAN + 1) as usize;
        let mut r = Reach {
            x0: x - SPAN,
            y0: y - SPAN,
            steps: vec![-1; side * side],
        };
        let mut queue = VecDeque::new();
        if let Some(k) = r.index(x, y) {
            r.steps[k] = 0;
        }
        queue.push_back((x, y));
        while let Some((x, y)) = queue.pop_front() {
            let d = r.at(x, y);
            for (dx, dy) in DIRS {
                let (nx, ny) = (x + dx, y + dy);
                if let Some(k) = r.index(nx, ny) {
                    if r.steps[k] < 0 && terrain.open(nx, ny) {
                        r.steps[k] = d + 1;
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
        r
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (i, j) = (x - self.x0, y - self.y0);
        let side = 2 * SPAN + 1;
        if (0..side).contains(&i) && (0..side).contains(&j) {
            Some((j * side + i) as usize)
        } else {
            None
        }
    }

    /// The steps to the place, -1 where it cannot be reached.
    fn at(&self, x: i32, y: i32) -> i32 {
        self.index(x, y).map_or(-1, |k| self.steps[k])
    }
}

/// The pilot's walk: the way to a place far off, once it has been found.
#[derive(Default)]
struct Walk {
    /// the steps from every place to the goal
    way: Option<Reach>,
    /// where the last step went: the pilot goes on straight where it can
    last: (i32, i32),
    /// the tile the last step began on: not to go back to
    from: (i32, i32),
}

/// A walk is long enough to last a whole shot: this many steps.
const LONG_WALK: i32 = 45;

/// The place on open ground to walk to: far on in the direction of
/// `heading`, without straying to the side and without a long way round.
fn far_ground(g: &Game, reach: &Reach, heading: (i32, i32)) -> (i32, i32) {
    let (px, py) = (g.player.x, g.player.y);
    let mut best = (i32::MIN, px, py);
    for y in reach.y0..=reach.y0 + 2 * SPAN {
        for x in reach.x0..=reach.x0 + 2 * SPAN {
            let d = reach.at(x, y);
            if d < 0 {
                continue;
            }
            let ahead = (x - px) * heading.0 + (y - py) * heading.1;
            let aside = ((x - px) * heading.1 - (y - py) * heading.0).abs();
            let detour = d - ((x - px).abs() + (y - py).abs());
            let long = if d >= LONG_WALK { 1000 } else { 0 };
            let score = long + 2 * ahead - aside - 2 * detour;
            if score > best.0 {
                best = (score, x, y);
            }
        }
    }
    (best.1, best.2)
}

/// The next step towards the goal: one that gets on, straight on where
/// that is as good; when something stands in the way for the moment, a
/// step to the side, and a step back only if nothing else is open. None
/// when the goal is reached.
fn next_step(g: &Game, w: &Walk, reach: &Reach) -> Option<(i32, i32)> {
    let (x, y) = (g.player.x, g.player.y);
    let here = reach.at(x, y);
    if here == 0 {
        return None;
    }
    let mut best: Option<((i32, i32), (i32, i32))> = None;
    for (dx, dy) in std::iter::once(w.last).chain(DIRS) {
        let (nx, ny) = (x + dx, y + dy);
        let d = reach.at(nx, ny);
        if d < 0 || !open_ground(g, nx, ny) {
            continue;
        }
        let kind = if here < 0 || d < here {
            0
        } else if (nx, ny) != w.from {
            1
        } else {
            2
        };
        let rank = (kind, d);
        if best.is_some_and(|(_, r)| rank >= r) {
            continue;
        }
        best = Some(((dx, dy), rank));
    }
    best.map(|(step, _)| step)
}

/// A step of a walk. On the first call the pilot picks a place far off in
/// the direction of `heading`, and from then on it takes the shortest way
/// over open ground: no step goes into a tree, a stone, the water or anyone.
/// A step is begun when the last one is nearly done, as a held key would.
fn walk(g: &mut Game, w: &mut Walk, heading: (i32, i32)) {
    if g.player.move_t < 0.6 {
        return;
    }
    if w.way.is_none() {
        let terrain = Terrain::new(g);
        let here = Reach::from(&terrain, g.player.x, g.player.y);
        let (gx, gy) = far_ground(g, &here, heading);
        w.way = Some(Reach::from(&terrain, gx, gy));
        w.last = heading;
    }
    if let Some(reach) = &w.way {
        if let Some((dx, dy)) = next_step(g, w, reach) {
            w.from = (g.player.x, g.player.y);
            w.last = (dx, dy);
            g.handle(Action::Move(dx, dy));
        }
    }
}

/// The bar at which a piece is cut in for the video: a shot lasts a few
/// seconds, so the piece begins where its players have come in. The
/// lullabies begin at their beginning.
fn video_bar(m: Mood) -> u32 {
    match m {
        Mood::Village => 2,
        Mood::Boss => 3,
        Mood::Morning => 4,
        Mood::Heath => 1,
        Mood::Fen => 2,
        Mood::Nhal => 3,
        _ => 0,
    }
}

fn setup(g: &mut Game, scene: &str) {
    match scene {
        // the start of a new game: the story opens
        "intro" => {
            g.mode = Mode::Title;
            g.handle(Action::Confirm);
        }
        // Duskwood at night: hollowed ones and shades, a dim lantern
        "battle" => {
            g.debug_scene("fx_fight");
            g.player.fuel = 58.0;
            let (x, y) = (g.player.x, g.player.y);
            for (k, dx, dy) in [
                (Kind::Hollowed, 4, 0),
                (Kind::Shade, -3, -2),
                (Kind::Shade, 2, 3),
                (Kind::Hollowed, -4, 2),
            ] {
                spawn(g, k, x + dx, y + dy);
            }
        }
        // five shades close around a full lantern, and the lantern opens
        "burst" => {
            g.debug_scene("fx_fight");
            let (x, y) = (g.player.x, g.player.y);
            g.creatures
                .retain(|c| c.map != MapId::Over || (c.x - x).abs() + (c.y - y).abs() > 14);
            g.marks.clear();
            g.player.fuel = 90.0;
            for (dx, dy) in [(2, 0), (-2, 1), (1, -2), (-1, -2), (1, 2)] {
                spawn(g, Kind::Shade, x + dx, y + dy);
            }
        }
        // the last lines, from their beginning
        "ending" => {
            g.debug_scene("ending");
            g.ending_t = game::ENDING_BLACK - 0.5;
        }
        s => g.debug_scene(s),
    }
}

/// What the player does at time `t` of a shot (`prev` was the last frame).
fn pilot(g: &mut Game, w: &mut Walk, scene: &str, prev: f32, t: f32) {
    let at = |x: f32| prev < x && t >= x;
    match scene {
        "title" => {
            // the cloaks, then back to violet, then the four languages
            for k in [1.0, 1.6, 2.2] {
                if at(k) {
                    g.handle(Action::Move(0, -1));
                }
            }
            for k in [3.0, 3.3, 3.6] {
                if at(k) {
                    g.handle(Action::Move(0, 1));
                }
            }
            for k in [4.4, 5.4, 6.4, 7.4] {
                if at(k) {
                    g.handle(Action::Flare);
                }
            }
        }
        "intro" => {
            // the first page typed out and read, then the second typed out
            if at(2.9) {
                g.handle(Action::Confirm);
            }
        }
        "forest" => walk(g, w, (1, 0)),
        "battle" => fight(g),
        "burst" => {
            if at(0.7) {
                g.flare_cd = 0.0;
                g.handle(Action::Flare);
            }
        }
        "wild" => walk(g, w, (1, 0)),
        "meadow" => {
            if t > 0.6 {
                walk(g, w, (-1, 0));
            }
        }
        "heath" => walk(g, w, (0, -1)),
        "fennight" => {
            if t > 0.8 {
                walk(g, w, (1, 0));
            }
        }
        "nhalopen" if at(0.8) => g.handle(Action::Move(0, -1)),
        _ => {}
    }
}

fn spawn(g: &mut Game, k: Kind, x: i32, y: i32) {
    if g.map().get(x, y).walkable() {
        let seed = 0xD3A0 + g.creatures.len() as u32 * 37;
        let mut c = Creature::new(k, MapId::Over, x, y, seed, 1.0);
        c.alert = true;
        g.creatures.push(c);
    }
}

/// A plain fighter: out of a coming blow, light against shades, and
/// otherwise straight at the nearest foe.
fn fight(g: &mut Game) {
    let (px, py) = (g.player.x, g.player.y);
    let cur = g.cur;
    let danger = g
        .marks
        .iter()
        .any(|m| m.map == cur && m.x == px && m.y == py);
    if danger && g.dodge_cd <= 0.0 {
        g.handle(Action::Dodge(0, 0));
        return;
    }
    let foes: Vec<(i32, i32, Kind)> = g
        .creatures
        .iter()
        .filter(|c| c.alive && c.map == cur && c.kind.temper() == Temper::Hostile)
        .map(|c| (c.x, c.y, c.kind))
        .collect();
    let shades = foes
        .iter()
        .filter(|f| f.2 == Kind::Shade && (f.0 - px).abs() + (f.1 - py).abs() <= 3)
        .count();
    let close = foes
        .iter()
        .filter(|f| f.2 == Kind::Shade && (f.0 - px).abs() + (f.1 - py).abs() <= 2)
        .count();
    if (close >= 2 || shades >= 3) && g.flare_cd <= 0.0 && g.player.fuel > 25.0 {
        g.handle(Action::Flare);
        return;
    }
    if let Some(&(fx, fy, _)) = foes
        .iter()
        .min_by_key(|f| (f.0 - px).abs() + (f.1 - py).abs())
    {
        let (dx, dy) = (fx - px, fy - py);
        let (along_x, along_y) = ((dx.signum(), 0), (0, dy.signum()));
        let (first, second) = if dx.abs() >= dy.abs() {
            (along_x, along_y)
        } else {
            (along_y, along_x)
        };
        // onto the ground or into the foe, never into a tree
        let can = |s: (i32, i32)| {
            let (tx, ty) = (px + s.0, py + s.1);
            s != (0, 0)
                && ((g.map().get(tx, ty).walkable() && !occupied(g, tx, ty))
                    || foes.iter().any(|f| (f.0, f.1) == (tx, ty)))
        };
        if let Some(step) = [first, second].into_iter().find(|&s| can(s)) {
            g.handle(Action::Move(step.0, step.1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shot of the tour has the piece of its place, and the fights
    /// have the theme of fights.
    #[test]
    fn every_shot_of_the_tour_has_its_own_music() {
        let mut moods = Vec::new();
        for shot in SHOTS.iter() {
            let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, shot.bright);
            setup(&mut g, shot.scene);
            for _ in 0..4 {
                g.update(DT);
            }
            moods.push((shot.scene, g.music_mood()));
        }
        println!("{:?}", moods);
        let m = |s: &str| moods.iter().find(|x| x.0 == s).unwrap().1;
        assert_eq!(m("title"), Mood::Title);
        assert_eq!(m("intro"), Mood::Village);
        assert_eq!(m("battle"), Mood::Fight);
        assert_eq!(m("burst"), Mood::Fight);
        assert_eq!(m("bossopen"), Mood::Boss);
        assert_eq!(m("nhalopen"), Mood::Nhal);
        assert_eq!(m("ending"), Mood::Ending);
    }

    /// A cut is heard when its music has time to be heard: no shot of the
    /// tour lasts less than four seconds.
    #[test]
    fn no_shot_of_the_tour_is_too_short_to_hear() {
        for shot in SHOTS.iter() {
            assert!(
                shot.secs >= 4.0,
                "{} lasts only {} s",
                shot.scene,
                shot.secs
            );
        }
    }

    /// The music asked for during a whole shot, as the video plays it: the
    /// moods in order, with the second each began.
    fn moods_of(shot: &Shot) -> Vec<(f32, Mood)> {
        let mut take = Take::open(shot, Lang::En, 100, 28);
        let mut out = vec![(0.0, take.g.music_mood())];
        let mut t = 0.0;
        for _ in 0..(shot.secs / DT).round() as u32 {
            let prev = t;
            t += DT;
            take.frame(shot, prev, t);
            take.g.sounds.clear();
            if take.g.music_mood() != out[out.len() - 1].1 {
                out.push((t, take.g.music_mood()));
            }
        }
        out
    }

    /// A shot has one piece of music from its first frame to its last, so
    /// the cuts of the picture are the cuts of the music.
    #[test]
    fn the_music_of_a_shot_stays_with_the_shot() {
        for shot in SHOTS.iter() {
            let moods = moods_of(shot);
            assert_eq!(moods.len(), 1, "{}: {:?}", shot.scene, moods);
        }
    }

    /// What a shot does on its way: the frames in which something was
    /// bumped into, the steps taken, the steps of the last second, and
    /// whether the game stayed in play.
    struct Walked {
        bumps: usize,
        steps: usize,
        late_steps: usize,
        playing: bool,
        hurt: bool,
    }

    fn walked(shot: &Shot) -> Walked {
        use crate::audio::Sfx;
        let mut take = Take::open(shot, Lang::En, 100, 28);
        let n = (shot.secs / DT).round() as u32;
        let mut w = Walked {
            bumps: 0,
            steps: 0,
            late_steps: 0,
            playing: true,
            hurt: false,
        };
        let hp = take.g.player.hp;
        let mut pos = (take.g.player.x, take.g.player.y);
        take.g.sounds.clear();
        let mut t = 0.0;
        for i in 0..n {
            let prev = t;
            t += DT;
            take.frame(shot, prev, t);
            // a bump of the pilot's own sounds right here; the rustle of an
            // animal bolting somewhere is not one
            let bump = |s: &crate::audio::Sound| {
                matches!(s.sfx, Sfx::Bump(_)) && s.far == 0.0 && s.pan == 0.0
            };
            if take.g.sounds.iter().any(bump) {
                w.bumps += 1;
            }
            take.g.sounds.clear();
            w.playing &= take.g.mode == Mode::Playing;
            w.hurt |= take.g.player.hp < hp;
            if (take.g.player.x, take.g.player.y) != pos {
                pos = (take.g.player.x, take.g.player.y);
                w.steps += 1;
                if i + 30 >= n {
                    w.late_steps += 1;
                }
            }
        }
        w
    }

    /// The pilot goes round the trees, the stones and the water instead of
    /// into them: nothing is bumped into anywhere in the tour, and the walks
    /// go on to the last second of their shot.
    #[test]
    fn the_pilot_walks_round_what_is_in_the_way() {
        for shot in SHOTS.iter() {
            let w = walked(shot);
            println!(
                "{}: {} bumps, {} steps, {} in the last second",
                shot.scene, w.bumps, w.steps, w.late_steps
            );
            assert_eq!(w.bumps, 0, "{} bumps into something", shot.scene);
            if matches!(
                shot.scene,
                "forest" | "wild" | "meadow" | "heath" | "fennight"
            ) {
                assert!(w.playing, "{} leaves the game", shot.scene);
                assert!(!w.hurt, "{} is hurt on its walk", shot.scene);
                assert!(w.steps >= 14, "{} takes only {} steps", shot.scene, w.steps);
                assert!(
                    w.late_steps >= 4,
                    "{} has stopped before its last second",
                    shot.scene
                );
            }
        }
    }
}
