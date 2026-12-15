//! Game state and the main rules: modes, difficulty, dialogue, the update
//! loop, the lantern, death (permanent), the endings and the step into the
//! open world. Movement and interaction live in `interact.rs`, creatures and
//! bosses in `ai.rs`, the open world's day, hunger, thirst, the drought and
//! part two in `survival.rs`.

use std::f32::consts::TAU;

use crate::audio::{Mood, Sfx, Sound};
use crate::engine::{hashf, rgb, Rgb, Rng};
use crate::entities::*;
use crate::hear;
use crate::input::Action;
use crate::lang::{self, Lang};
use crate::quest::{
    self, stage, Ctx, Effect, Egg, Flag, Inventory, Item, NpcId, Quest, Script, Side, SideState,
    Weapon,
};
use crate::sites::{Site, SiteKind};
use crate::sprites;
use crate::term::ColorMode;
use crate::typist;
use crate::wild;
use crate::wild::DryPlan;
use crate::world::{self, Map, MapId, Region, Tile};

pub const STORY_SEED: u64 = 0x0B5C_0DA1_A7E5_17A5;
/// The loudest volume setting (the game's full level).
pub const VOLUME_MAX: u8 = 10;

/// What a volume setting does to the sound: 0 is silence, every step up is
/// 3 dB louder (the ear hears loudness in ratios, so equal steps in dB feel
/// like equal steps), and the top is the level the game is mixed at.
pub fn volume_gain(level: u8) -> f32 {
    if level == 0 {
        return 0.0;
    }
    let down = (VOLUME_MAX - level.min(VOLUME_MAX)) as f32;
    10f32.powf(-down * 0.15)
}
pub const BRAZIER_COST: f32 = 10.0;
pub const INHALE_DRAIN: f32 = 8.0;
pub const ENDING_BLACK: f32 = 6.0;
pub const ENDING_LINE_EVERY: f32 = 2.6;
pub const ENDING_DONE: f32 = ENDING_BLACK + 7.0 * ENDING_LINE_EVERY + 4.0;
/// Seconds the water takes to come home after Nhal.
pub const HEAL_TIME: f32 = 16.0;
/// How long the game waits for the second Q after it has asked.
pub const QUIT_ASK: f32 = 4.0;
/// What it asks.
pub const QUIT_QUESTION: &str = "Leave the vale? Nothing is saved. [Q] again to leave";

// ---------------------------------------------------------------------------
// Difficulty
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
    Insane,
}

#[derive(Clone, Copy, Debug)]
pub struct DiffParams {
    pub hp: i32,
    pub fuel_drain: f32,
    pub enemy_hp: f32,
    pub speed: f32,
    pub count: f32,
    pub detect: i32,
    pub bite: f32,
    pub herb: i32,
    pub refill: f32,
    pub shrine_heal: i32,
    pub boss_hp: i32,
    pub oil_gift: u32,
    pub hunger: f32,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
        Difficulty::Insane,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "EASY",
            Difficulty::Medium => "MEDIUM",
            Difficulty::Hard => "HARD",
            Difficulty::Insane => "INSANE",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Difficulty::Easy => {
                "More vigor, a patient flame, a gentler dark. Death is still final."
            }
            Difficulty::Medium => "The vale as it was meant to be. Death is final.",
            Difficulty::Hard => "Less vigor, a hungry flame, bolder shades, sharper teeth.",
            Difficulty::Insane => "Six vigor. A greedy flame. Everything hunts you. Good luck.",
        }
    }

    pub fn params(self) -> DiffParams {
        match self {
            Difficulty::Easy => DiffParams {
                hp: 14,
                fuel_drain: 0.24,
                enemy_hp: 0.75,
                speed: 1.15,
                count: 0.7,
                detect: -1,
                bite: 7.0,
                herb: 4,
                refill: 1.0,
                shrine_heal: 0,
                boss_hp: 16,
                oil_gift: 3,
                hunger: 0.12,
            },
            Difficulty::Medium => DiffParams {
                hp: 10,
                fuel_drain: 0.32,
                enemy_hp: 1.0,
                speed: 1.0,
                count: 1.0,
                detect: 0,
                bite: 5.0,
                herb: 3,
                refill: 1.0,
                shrine_heal: 0,
                boss_hp: 22,
                oil_gift: 2,
                hunger: 0.16,
            },
            Difficulty::Hard => DiffParams {
                hp: 8,
                fuel_drain: 0.40,
                enemy_hp: 1.3,
                speed: 0.88,
                count: 1.3,
                detect: 1,
                bite: 4.0,
                herb: 3,
                refill: 0.85,
                shrine_heal: 4,
                boss_hp: 28,
                oil_gift: 2,
                hunger: 0.20,
            },
            Difficulty::Insane => DiffParams {
                hp: 6,
                fuel_drain: 0.50,
                enemy_hp: 1.6,
                speed: 0.75,
                count: 1.6,
                detect: 3,
                bite: 3.0,
                herb: 2,
                refill: 0.7,
                shrine_heal: 2,
                boss_hp: 34,
                oil_gift: 1,
                hunger: 0.25,
            },
        }
    }

    pub fn index(self) -> usize {
        Difficulty::ALL.iter().position(|d| *d == self).unwrap_or(1)
    }
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Title,
    Playing,
    Dialogue,
    Inventory,
    Journal,
    Map,
    Help,
    GameOver,
    Ending,
    /// the rain after Nhal: the world fills with water again
    Healing,
}

pub struct DialogueState {
    pub script: Script,
    pub page: usize,
    /// how many characters of the page are on it so far
    pub shown: f32,
    /// selected answer, if the script ends in a choice
    pub choice: usize,
    /// who types the page (see typist.rs), the seconds until the next
    /// character, and the pause before it
    typist: typist::Typist,
    wait: f32,
    before: f32,
}

impl DialogueState {
    /// A page begins: nothing on it yet, the typist's hands on the keys.
    fn begin_page(&mut self) {
        let page = self.script.pages.get(self.page).map_or("", |p| p.as_str());
        self.typist = typist::Typist::new(page, self.page);
        self.shown = 0.0;
        self.wait = typist::START;
        self.before = typist::START;
    }
}

/// A telegraphed blow: the floor glows, then it lands.
pub struct Mark {
    pub map: MapId,
    pub x: i32,
    pub y: i32,
    pub t: f32,
    pub total: f32,
    pub dmg: i32,
    pub cause: &'static str,
    /// seed of the creature winding up this blow (0 = none); stunning it
    /// cancels the blow
    pub owner: u32,
}

/// A tentacle that just came down (visual only).
pub struct Strike {
    pub x: i32,
    pub y: i32,
    pub t: f32,
}

pub struct Boss {
    pub center: (i32, i32),
    pub hp: i32,
    pub max_hp: i32,
    pub awake: bool,
    pub dead: bool,
    pub eye: f32,
    pub slam_t: f32,
    pub spawn_t: f32,
    pub inhale_t: f32,
    pub inhaling: f32,
    pub hurt: f32,
    /// at half strength Ysh tears its shadow loose
    pub phase2: bool,
    /// its shadows walk (for the message when the last is unmade)
    pub echo_said: bool,
}

/// Nhal, who keeps the water, coiled in the last pool in the world.
pub struct Nhal {
    pub center: (i32, i32),
    pub hp: i32,
    pub max_hp: i32,
    pub awake: bool,
    pub dead: bool,
    /// 0 = under the water, 1 = surfaced and open to your blade
    pub rise: f32,
    pub surfaced: f32,
    pub breath_t: f32,
    pub tide_t: f32,
    pub spawn_t: f32,
    pub drink_t: f32,
    pub drinking: f32,
    pub hurt: f32,
    pub urns: Vec<(i32, i32)>,
    pub broken: Vec<bool>,
    /// at half strength it pulls two rivers back into their urns
    pub phase2: bool,
    /// blows taken in this surfacing; four and it dives
    pub wounds: u32,
}

impl Nhal {
    pub fn new(hp: i32) -> Nhal {
        Nhal {
            center: (0, 0),
            hp,
            max_hp: hp,
            awake: false,
            dead: false,
            rise: 0.0,
            surfaced: 0.0,
            breath_t: 4.0,
            tide_t: 3.0,
            spawn_t: 10.0,
            drink_t: 7.0,
            drinking: 0.0,
            hurt: 0.0,
            urns: Vec::new(),
            broken: Vec::new(),
            phase2: false,
            wounds: 0,
        }
    }

    pub fn urns_left(&self) -> usize {
        self.broken.iter().filter(|b| !**b).count()
    }
}

pub struct Message {
    pub text: String,
    pub age: f32,
}

#[derive(Default)]
pub struct Stats {
    pub kills: u32,
    pub hunted: u32,
    pub fish: u32,
    pub days: u32,
    pub sunstones: u32,
}

pub struct Fishing {
    pub x: i32,
    pub y: i32,
    pub t: f32,
    pub bite_at: f32,
    pub biting: bool,
}

pub struct Game {
    pub mode: Mode,
    pub help_return: Mode,
    pub time: f32,
    pub play_time: f32,
    pub diff: Difficulty,
    pub dp: DiffParams,
    pub maps: Vec<Map>,
    pub cur: MapId,
    pub player: Player,
    pub npcs: Vec<Npc>,
    pub creatures: Vec<Creature>,
    pub items: Vec<GroundItem>,
    pub shrines: Vec<Shrine>,
    pub braziers: Vec<Brazier>,
    pub chests: Vec<Chest>,
    pub digs: Vec<Dig>,
    pub campfires: Vec<Campfire>,
    pub portals: Vec<Portal>,
    pub lore: Vec<Lore>,
    pub regrow: Vec<Regrow>,
    pub arrows: Vec<Arrow>,
    pub inv: Inventory,
    pub quest: Quest,
    pub dialogue: Option<DialogueState>,
    pub inv_sel: usize,
    pub messages: Vec<Message>,
    pub particles: Vec<Particle>,
    pub wisps: Vec<Wisp>,
    pub marks: Vec<Mark>,
    pub strikes: Vec<Strike>,
    pub cam: (f32, f32),
    pub shake: f32,
    pub hurt_flash: f32,
    pub boss: Boss,
    pub gate: (i32, i32),
    pub gate_open: bool,
    pub rng: Rng,
    pub dist: Vec<i32>,
    /// like `dist`, but through water too (for things that swim)
    pub dist_swim: Vec<i32>,
    pub dist_dirty: bool,
    pub dist_timer: f32,
    pub ending_t: f32,
    pub ending_fuel: f32,
    pub dead_t: f32,
    pub cause: String,
    pub dark_t: f32,
    pub brightness: f32,
    pub color_mode: ColorMode,
    pub quit: bool,
    pub bump_cd: f32,
    pub talk_cd: f32,
    pub input_lock: f32,
    pub fuel_warn: u8,
    pub last_region: Region,
    pub stats: Stats,
    pub well_knocks: u32,
    pub soot_pets: u32,
    pub moon_lantern: bool,
    pub title_sel: usize,
    pub code: Vec<Action>,
    pub save_grave: (i32, i32),
    pub worlds_end: (i32, i32),
    pub clock_stone: (i32, i32),
    pub ferry_main: (i32, i32),
    pub ferry_isle: (i32, i32),
    pub hits: Vec<((MapId, i32, i32), u32)>,
    pub flask_full: bool,
    pub rest_cd: f32,
    pub fire_cd: f32,
    // the open world
    pub wild_seed: u64,
    pub day_t: f32,
    pub fishing: Option<Fishing>,
    pub spawn_t: f32,
    pub blink_t: f32,
    pub hunger_t: f32,
    pub altar: (i32, i32),
    pub temple_door: (i32, i32),
    // the drought and part two
    pub drought: f32,
    pub dry_plan: Option<DryPlan>,
    pub dry_cursor: usize,
    pub wild_time: f32,
    pub spring: (i32, i32),
    pub spring_land: (i32, i32),
    pub pools: Vec<(i32, i32)>,
    pub nhal: Nhal,
    /// 0: Ysh, 1: Nhal slain, 2: the pearl given back
    pub ending_kind: u8,
    pub heal_t: f32,
    pub thirst_t: f32,
    pub skin_sips: u32,
    pub drought_said: usize,
    pub carcass_t: f32,
    // the fight
    pub wielded: Weapon,
    pub flare_cd: f32,
    pub flare_t: f32,
    pub dodge_cd: f32,
    pub hitstop: f32,
    pub swing: f32,
    // the handmade places of the open world
    pub sites: Vec<Site>,
    pub lowfold: (i32, i32),
    pub refuge: (i32, i32),
    pub fawn_path: Vec<(i32, i32)>,
    pub fawn_at: usize,
    /// the day the bell under the lake was last heard
    pub bell_day: u32,
    pub refuge_said: bool,
    pub fawn_lost_said: bool,
    /// which of the places you have come to (their names are said once)
    pub site_seen: Vec<bool>,
    /// how many animals the open world had on its first morning
    pub wild_animals0: usize,
    /// the color of your cloak (see `sprites::CLOAKS`), chosen on the title
    pub cloak: usize,
    /// the language everything is shown in (see `lang.rs`)
    pub lang: Lang,
    /// sounds waiting to be played (the main loop plays them)
    pub sounds: Vec<Sound>,
    /// when each sound last played, so a crowd of them stays a sound
    sound_last: Vec<(Sfx, f32)>,
    /// 0 music and effects, 1 effects only, 2 silence (V)
    pub sound_mode: u8,
    /// seconds the music of a fight lasts yet: it is set while something
    /// hunts you close by, and runs out after
    pub fight_t: f32,
    /// how loud everything is, 0 (silent) to 10 (full); every step is 3 dB
    pub volume: u8,
    /// when the last key of a typed page was heard (game time)
    key_t: f32,
    /// the cat has said its piece on this page
    meowed: bool,
    /// the world stands still until the player lets it go on (P)
    pub paused: bool,
    /// the world stands still because nobody can see it: the window has
    /// lost the focus or is too small (the main loop sets this)
    pub hold: bool,
    /// seconds the question "leave the vale?" still stands: a second Q
    /// within them ends the game
    pub quit_t: f32,
    /// the size of the terminal in cells (the main loop keeps it up to
    /// date): how many pages the help and the journal have depends on it
    pub view: (i32, i32),
    /// the page of the help or of the journal that is open
    pub panel_page: usize,
}

impl Game {
    /// A fresh story on the given difficulty.
    pub fn new(diff: Difficulty, color_mode: ColorMode, brightness: f32) -> Game {
        let dp = diff.params();
        let st = world::build_story(STORY_SEED);
        let mut rng = Rng::new(STORY_SEED ^ 0x5151);
        let mut maps = st.maps;
        // the order of maps must match MapId
        maps.sort_by_key(|m| m.id.idx());
        debug_assert_eq!(maps.len(), MapId::ALL.len());
        let npcs = st
            .npcs
            .iter()
            .enumerate()
            .map(|(i, &(id, map, x, y))| Npc::new(id, map, x, y, (i as u32 + 1) * 7919))
            .collect();
        // creatures, scaled by difficulty
        let mut creatures = Vec::new();
        for (i, &(k, map, x, y)) in st.creatures.iter().enumerate() {
            let seed = (i as u32 + 1).wrapping_mul(2_654_435_761);
            let unique = k.is_boss() || k == Kind::Antlered;
            let keep = unique || dp.count >= 1.0 || hashf(i as i32, 0, 77) < dp.count;
            if keep {
                creatures.push(Creature::new(k, map, x, y, seed, dp.enemy_hp));
            }
            if !unique && dp.count > 1.0 && hashf(i as i32, 1, 78) < dp.count - 1.0 {
                let m = &maps[map.idx()];
                for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if m.get(nx, ny).walkable()
                        && !creatures
                            .iter()
                            .any(|c: &Creature| c.map == map && c.x == nx && c.y == ny)
                    {
                        creatures.push(Creature::new(k, map, nx, ny, seed ^ 0xABCD, dp.enemy_hp));
                        break;
                    }
                }
            }
        }
        let items = st
            .items
            .iter()
            .map(|&(item, n, map, x, y)| GroundItem {
                item,
                n,
                map,
                x,
                y,
                taken: false,
            })
            .collect();
        let shrines = st
            .shrines
            .iter()
            .map(|&(map, x, y, name, lit, mimic)| Shrine {
                map,
                x,
                y,
                name,
                lit,
                mimic,
            })
            .collect();
        let braziers = st
            .braziers
            .iter()
            .map(|&(x, y)| Brazier { x, y, lit: false })
            .collect();
        let digs = st
            .digs
            .iter()
            .map(|(map, x, y, loot)| Dig {
                map: *map,
                x: *x,
                y: *y,
                loot: loot.clone(),
                dug: false,
            })
            .collect();
        let lore = st
            .lore
            .iter()
            .map(|(map, x, y, text)| Lore {
                map: *map,
                x: *x,
                y: *y,
                text: text.clone(),
            })
            .collect();
        let player = Player::new(st.player_start.0, st.player_start.1, dp.hp);
        let cam = ((player.x * 4 + 2) as f32, (player.y * 4 + 1) as f32);
        let n = maps.iter().map(|m| (m.w * m.h) as usize).max().unwrap_or(1);
        let _ = rng.next_u64();
        Game {
            mode: Mode::Title,
            help_return: Mode::Title,
            time: 0.0,
            play_time: 0.0,
            diff,
            dp,
            maps,
            cur: MapId::Over,
            player,
            npcs,
            creatures,
            items,
            shrines,
            braziers,
            chests: Vec::new(),
            digs,
            campfires: Vec::new(),
            portals: st.portals,
            lore,
            regrow: Vec::new(),
            arrows: Vec::new(),
            inv: Inventory::new(),
            quest: Quest::new(),
            dialogue: None,
            inv_sel: 0,
            messages: Vec::new(),
            particles: Vec::new(),
            wisps: Vec::new(),
            marks: Vec::new(),
            strikes: Vec::new(),
            cam,
            shake: 0.0,
            hurt_flash: 0.0,
            boss: Boss {
                center: st.boss_center,
                hp: dp.boss_hp,
                max_hp: dp.boss_hp,
                awake: false,
                dead: false,
                eye: 0.0,
                slam_t: 3.0,
                spawn_t: 8.0,
                inhale_t: 9.0,
                inhaling: 0.0,
                hurt: 0.0,
                phase2: false,
                echo_said: false,
            },
            gate: st.gate,
            gate_open: false,
            rng,
            dist: vec![i32::MAX; n],
            dist_swim: vec![i32::MAX; n],
            dist_dirty: true,
            dist_timer: 0.0,
            ending_t: 0.0,
            ending_fuel: 0.0,
            dead_t: 0.0,
            cause: String::new(),
            dark_t: 0.0,
            brightness,
            color_mode,
            quit: false,
            bump_cd: 0.0,
            talk_cd: 0.0,
            input_lock: 0.0,
            fuel_warn: 0,
            last_region: Region::Village,
            stats: Stats::default(),
            well_knocks: 0,
            soot_pets: 0,
            moon_lantern: false,
            title_sel: diff.index(),
            code: Vec::new(),
            save_grave: st.save_grave,
            worlds_end: st.worlds_end,
            clock_stone: st.clock_stone,
            ferry_main: st.ferry_main,
            ferry_isle: st.ferry_isle,
            hits: Vec::new(),
            flask_full: false,
            rest_cd: 0.0,
            fire_cd: 0.0,
            wild_seed: 0,
            day_t: 0.02,
            fishing: None,
            spawn_t: 0.0,
            blink_t: 0.0,
            hunger_t: 0.0,
            altar: (0, 0),
            temple_door: (0, 0),
            drought: 0.0,
            dry_plan: None,
            dry_cursor: 0,
            wild_time: 0.0,
            spring: (0, 0),
            spring_land: (0, 0),
            pools: Vec::new(),
            nhal: Nhal::new(dp.boss_hp + 4),
            ending_kind: 0,
            heal_t: 0.0,
            thirst_t: 0.0,
            skin_sips: 3,
            drought_said: 0,
            carcass_t: 30.0,
            wielded: Weapon::Hands,
            flare_cd: 0.0,
            flare_t: 0.0,
            dodge_cd: 0.0,
            hitstop: 0.0,
            swing: 0.0,
            sites: Vec::new(),
            lowfold: (-100, -100),
            refuge: (-100, -100),
            fawn_path: Vec::new(),
            fawn_at: 0,
            bell_day: 0,
            refuge_said: false,
            fawn_lost_said: false,
            site_seen: Vec::new(),
            wild_animals0: 0,
            cloak: 0,
            lang: Lang::En,
            sounds: Vec::new(),
            sound_last: Vec::new(),
            sound_mode: 0,
            fight_t: 0.0,
            volume: VOLUME_MAX,
            key_t: f32::MIN,
            meowed: false,
            paused: false,
            hold: false,
            quit_t: 0.0,
            view: (100, 28),
            panel_page: 0,
        }
    }

    // -----------------------------------------------------------------------
    // Queries
    // -----------------------------------------------------------------------

    pub fn map(&self) -> &Map {
        &self.maps[self.cur.idx()]
    }

    pub fn map_mut(&mut self) -> &mut Map {
        let i = self.cur.idx();
        &mut self.maps[i]
    }

    pub fn fuel_frac(&self) -> f32 {
        (self.player.fuel / self.player.max_fuel).clamp(0.0, 1.0)
    }

    /// Lantern light radius in pixels.
    pub fn lantern_radius(&self) -> f32 {
        if self.player.fuel <= 0.0 {
            6.0
        } else {
            9.0 + 27.0 * self.fuel_frac().powf(0.7)
        }
    }

    /// The open world's light right now (None in the story world).
    pub fn env(&self) -> Option<wild::Env> {
        if self.cur == MapId::Wild {
            Some(wild::env_at(self.day_t))
        } else {
            None
        }
    }

    pub fn daylight(&self) -> f32 {
        self.env().map(|e| e.day).unwrap_or(0.0)
    }

    pub fn shrine_lit_at(&self, map: MapId, x: i32, y: i32) -> bool {
        self.shrines
            .iter()
            .any(|s| s.map == map && s.x == x && s.y == y && s.lit)
    }

    pub fn brazier_lit_at(&self, x: i32, y: i32) -> bool {
        self.braziers.iter().any(|b| b.x == x && b.y == y && b.lit)
    }

    pub fn player_px(&self) -> (f32, f32) {
        let (rx, ry) = self.player.render_pos();
        (rx * 4.0 + 2.0, ry * 4.0 + 3.5)
    }

    pub fn boss_visible(&self) -> bool {
        self.cur == MapId::Spire && (!self.boss.dead || self.mode == Mode::Ending)
    }

    pub fn boss_fight_active(&self) -> bool {
        self.cur == MapId::Spire && self.boss.awake && !self.boss.dead
    }

    pub fn latest_message(&self) -> Option<&Message> {
        self.messages.last()
    }

    /// Queue a sound of your own (your steps, your pack, your lantern); the
    /// main loop hands it to the audio thread.
    pub fn sound(&mut self, s: Sfx) {
        self.emit(Sound::here(s));
    }

    /// Queue a sound from somewhere on the map: the further away, the
    /// quieter and duller, and it comes from its side.
    pub fn sound_at(&mut self, s: Sfx, x: i32, y: i32) {
        let dx = (x - self.player.x) as f32;
        let dy = (y - self.player.y) as f32;
        if dx * dx + dy * dy > 26.0 * 26.0 {
            return; // out of earshot
        }
        self.emit(Sound::at(s, dx, dy));
    }

    /// Queue a sound of your own that starts a little later: what you find
    /// after you have dug for it.
    pub fn sound_in(&mut self, s: Sfx, secs: f32) {
        self.emit(Sound::here(s).after(secs));
    }

    /// The same sound twice within its spacing plays once.
    fn emit(&mut self, s: Sound) {
        let now = self.time;
        // all steps are one kind of sound here: a shore, where the ground
        // changes at every tile, must not step twice as fast
        let same =
            |a: Sfx, b: Sfx| a == b || (matches!(a, Sfx::Step(_)) && matches!(b, Sfx::Step(_)));
        if let Some(e) = self.sound_last.iter_mut().find(|e| same(e.0, s.sfx)) {
            if now >= e.1 && now - e.1 < s.sfx.spacing() {
                return;
            }
            e.1 = now;
        } else {
            if self.sound_last.len() >= 32 {
                self.sound_last.remove(0);
            }
            self.sound_last.push((s.sfx, now));
        }
        if self.sounds.len() < 64 {
            self.sounds.push(s);
        }
    }

    /// Was this sound queued? (for the tests)
    #[cfg(test)]
    pub fn heard(&self, s: Sfx) -> bool {
        self.sounds.iter().any(|q| q.sfx == s)
    }

    /// The music for where you are and what is happening: the piece of the
    /// place, unless a fight is on. Ysh and Nhal have their own pieces, so
    /// have the guardians, and any other fight has the theme of fights.
    pub fn music_mood(&self) -> Mood {
        let place = self.place_mood();
        match place {
            Mood::Title | Mood::Death | Mood::Ending | Mood::Rain | Mood::Boss | Mood::Nhal => {
                place
            }
            _ => {
                if let Some(m) = self.guardian_mood() {
                    m
                } else if self.fight_t > 0.0 {
                    Mood::Fight
                } else {
                    place
                }
            }
        }
    }

    /// The piece of the guardian you are fighting, if you are.
    fn guardian_mood(&self) -> Option<Mood> {
        let (px, py) = (self.player.x, self.player.y);
        self.creatures
            .iter()
            .find(|c| {
                c.alive
                    && c.map == self.cur
                    && c.kind.is_boss()
                    && c.alert
                    && (c.x - px).abs() + (c.y - py).abs() <= 16
            })
            .map(|c| match c.kind {
                Kind::BarrowKing => Mood::King,
                Kind::MereMother => Mood::Mere,
                _ => Mood::Burrower,
            })
    }

    /// The music for the place alone.
    fn place_mood(&self) -> Mood {
        match self.mode {
            Mode::Title => return Mood::Title,
            Mode::Help if self.help_return == Mode::Title => return Mood::Title,
            Mode::GameOver => return Mood::Death,
            Mode::Ending if self.ending_kind == 0 => return Mood::Ending,
            Mode::Ending | Mode::Healing => return Mood::Rain,
            _ => {}
        }
        let (x, y) = (self.player.x, self.player.y);
        match self.cur {
            MapId::Over => match self.map().region(x, y) {
                Region::Village => Mood::Village,
                _ => Mood::Forest,
            },
            MapId::Barrow | MapId::Nave | MapId::Mine => Mood::Dungeon,
            MapId::Spire => {
                if self.boss_fight_active() {
                    Mood::Boss
                } else {
                    Mood::Spire
                }
            }
            MapId::Deep => {
                if self.nhal_fight_active() {
                    Mood::Nhal
                } else {
                    Mood::Deep
                }
            }
            MapId::Wild => {
                let night = wild::env_at(self.day_t).day < 0.3;
                let region = self.map().region(x, y);
                if self.drought > 0.3 && self.quest.stage < stage::HEALED {
                    Mood::Drought
                } else if region == Region::Fen {
                    Mood::Fen
                } else if night {
                    Mood::Night
                } else if region == Region::Heath {
                    Mood::Heath
                } else {
                    Mood::Morning
                }
            }
        }
    }

    /// How close the lantern is to going out (0..1): a heartbeat under the
    /// music. In daylight the lantern hardly matters.
    pub fn tension(&self) -> f32 {
        if self.mode != Mode::Playing {
            return 0.0;
        }
        if self.cur == MapId::Wild && wild::env_at(self.day_t).day > 0.5 {
            return 0.0;
        }
        let f = self.player.fuel / self.player.max_fuel.max(1.0);
        ((0.25 - f) / 0.25).clamp(0.0, 1.0)
    }

    /// (music, effects) volume: the sound setting (V) and the volume (, .).
    pub fn volumes(&self) -> (f32, f32) {
        let (music, effects) = match self.sound_mode {
            0 => (1.0, 1.0),
            1 => (0.0, 1.0),
            _ => (0.0, 0.0),
        };
        let g = volume_gain(self.volume);
        (music * g, effects * g)
    }

    pub fn msg(&mut self, s: impl Into<String>) {
        let s: String = s.into();
        let text = lang::tr(self.lang, &s);
        self.msg_raw(text);
    }

    /// A message that is already in the player's language.
    pub fn msg_raw(&mut self, text: String) {
        self.messages.push(Message { text, age: 0.0 });
        if self.messages.len() > 6 {
            self.messages.remove(0);
        }
    }

    pub fn apply_seen(&mut self, seen: &[(i32, i32)]) {
        let m = self.map_mut();
        for &(x, y) in seen {
            m.mark_explored(x, y);
        }
    }

    pub fn eggs_found(&self) -> usize {
        self.quest.eggs.len()
    }

    pub fn find_egg(&mut self, e: Egg) {
        if self.quest.eggs.insert(e) {
            let s = format!(
                "Secret found: {} ({}/{}).",
                e.name(),
                self.quest.eggs.len(),
                Egg::ALL.len()
            );
            self.msg(s);
            self.sound(Sfx::Secret);
            let (x, y) = self.player_px();
            self.burst(x, y - 6.0, 16, rgb(0.75, 0.80, 0.95), true, 14.0, 1.2);
        }
    }

    /// Enemy damage after difficulty.
    pub fn enemy_dmg(&self, base: i32) -> i32 {
        match self.diff {
            Difficulty::Easy => (base - 1).max(1),
            Difficulty::Medium => base,
            Difficulty::Hard => {
                if base >= 2 {
                    base + 1
                } else {
                    base
                }
            }
            Difficulty::Insane => base + 1,
        }
    }

    /// The pilgrim's compass: direction and distance to what you seek.
    pub fn compass(&self) -> Option<(String, i32)> {
        let pearl = self.inv.has(Item::MerePearl)
            && matches!(self.quest.stage, stage::THIRST | stage::DEEP);
        if !self.inv.has(Item::PilgrimCompass) && !pearl {
            return None;
        }
        let target = self.objective_point()?;
        let (dx, dy) = (target.0 - self.player.x, target.1 - self.player.y);
        let d = dx.abs().max(dy.abs());
        if d == 0 {
            return Some(("here".into(), 0));
        }
        let ang = (dy as f32).atan2(dx as f32);
        let names = ["E", "SE", "S", "SW", "W", "NW", "N", "NE"];
        let k = ((ang / (TAU / 8.0)).round() as i32).rem_euclid(8) as usize;
        Some((names[k].to_string(), d))
    }

    fn door_of(&self, map: MapId) -> Option<(i32, i32)> {
        self.portals
            .iter()
            .find(|p| p.from == MapId::Over && p.to == map)
            .map(|p| (p.fx, p.fy))
    }

    /// Where the main quest wants you, on the map you are on.
    pub fn objective_point(&self) -> Option<(i32, i32)> {
        let npc = |id: NpcId| {
            self.npcs
                .iter()
                .find(|n| n.id == id && n.map == self.cur)
                .map(|n| (n.x, n.y))
        };
        let exit = || {
            self.portals
                .iter()
                .find(|p| p.from == self.cur && matches!(p.to, MapId::Over | MapId::Wild))
                .map(|p| (p.fx, p.fy))
        };
        if self.cur == MapId::Deep {
            if self.nhal.dead {
                return exit();
            }
            return Some(self.nhal.center);
        }
        if self.cur == MapId::Wild && matches!(self.quest.stage, stage::THIRST | stage::DEEP) {
            return Some(self.spring);
        }
        if self.cur == MapId::Wild {
            if let Some(it) = self
                .items
                .iter()
                .filter(|i| !i.taken && i.map == MapId::Wild && i.item == Item::Sunstone)
                .min_by_key(|i| (i.x - self.player.x).abs() + (i.y - self.player.y).abs())
            {
                return Some((it.x, it.y));
            }
            return Some(self.altar);
        }
        // a shard lying on this map comes first
        if let Some(it) = self
            .items
            .iter()
            .find(|i| !i.taken && i.map == self.cur && i.item == Item::FlameShard)
        {
            return Some((it.x, it.y));
        }
        match self.quest.stage {
            stage::START => npc(NpcId::Maren),
            stage::SEE_ILSE => npc(NpcId::Ilse),
            stage::SEEK_HART => npc(NpcId::Hart),
            stage::SHARDS => {
                if self.cur != MapId::Over {
                    let guard = self
                        .creatures
                        .iter()
                        .find(|c| c.alive && c.map == self.cur && c.kind.is_boss());
                    return guard.map(|c| (c.x, c.y)).or_else(exit);
                }
                let order = [
                    (Flag::KingDead, MapId::Barrow),
                    (Flag::MotherDead, MapId::Nave),
                    (Flag::BurrowerDead, MapId::Mine),
                ];
                order
                    .iter()
                    .filter(|(f, _)| !self.quest.has(*f))
                    .filter_map(|(_, m)| self.door_of(*m))
                    .min_by_key(|p| (p.0 - self.player.x).abs() + (p.1 - self.player.y).abs())
            }
            stage::TO_SPIRE => {
                if self.cur == MapId::Over {
                    Some(self.gate)
                } else {
                    exit()
                }
            }
            _ => {
                if self.cur == MapId::Spire {
                    Some(self.boss.center)
                } else if self.cur == MapId::Over {
                    Some(self.gate)
                } else {
                    exit()
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Input
    // -----------------------------------------------------------------------

    /// How many pages the open help or journal has on the screen as it is.
    pub fn panel_pages(&self) -> usize {
        let lay = crate::render::layout(self.view.0, self.view.1);
        match self.mode {
            Mode::Help => crate::ui::help_pages(self.lang, &lay).len(),
            Mode::Journal => crate::ui::journal_pages(self, &lay).len(),
            _ => 1,
        }
    }

    /// Turn the page of the help or the journal: on with E, Space, S, D and
    /// the arrows down and right, back with W, A and the arrows up and left.
    /// False if there was no page to turn to.
    fn turn_page(&mut self, a: Action) -> bool {
        let n = self.panel_pages();
        let page = self.panel_page.min(n.saturating_sub(1));
        let to = match a {
            Action::Confirm | Action::Move(1, 0) | Action::Move(0, 1) => page + 1,
            Action::Move(-1, 0) | Action::Move(0, -1) if page > 0 => page - 1,
            _ => return false,
        };
        if to >= n {
            return false;
        }
        self.panel_page = to;
        self.sound(Sfx::Page);
        true
    }

    /// Is there a journey that leaving would end? Not on the title, not
    /// after a death, and not once the last ending has been told.
    pub fn journey(&self) -> bool {
        match self.mode {
            Mode::Title | Mode::GameOver => false,
            Mode::Help => self.help_return != Mode::Title,
            Mode::Ending => self.ending_kind == 0,
            _ => true,
        }
    }

    pub fn handle(&mut self, a: Action) {
        // Space dodges while you walk; everywhere else it is a key like Enter.
        let a = match a {
            Action::Dodge(0, 0) if self.mode != Mode::Playing => Action::Confirm,
            Action::Dodge(dx, dy) if self.mode != Mode::Playing => Action::Move(dx, dy),
            other => other,
        };
        // any other key takes the question back
        if !matches!(a, Action::Quit | Action::None) {
            self.quit_t = 0.0;
        }
        match a {
            Action::QuitNow => {
                self.quit = true;
                return;
            }
            Action::Quit => {
                // W and A sit beside Q, and nothing is saved: a journey is
                // not ended by one slip of a finger
                if self.journey() && self.quit_t <= 0.0 {
                    self.quit_t = QUIT_ASK;
                    self.sound(Sfx::UiMove);
                } else {
                    self.quit = true;
                }
                return;
            }
            Action::Pause => {
                if self.paused {
                    self.paused = false;
                    self.sound(Sfx::UiClose);
                } else if self.mode == Mode::Playing {
                    self.paused = true;
                    self.player.queued = None;
                    self.sound(Sfx::UiOpen);
                }
                return;
            }
            Action::Sound => {
                self.sound_mode = (self.sound_mode + 1) % 3;
                self.msg(match self.sound_mode {
                    0 => "Sound: music and effects.",
                    1 => "Sound: effects only.",
                    _ => "Sound: off.",
                });
                self.sound(Sfx::UiMove);
                return;
            }
            Action::Volume(d) => {
                let v = (self.volume as i32 + d).clamp(0, VOLUME_MAX as i32) as u8;
                self.volume = v;
                self.msg(format!("Volume: {}/10.", v));
                // a tick to hear it by (it plays at the new volume)
                self.sound(Sfx::UiMove);
                return;
            }
            Action::ToggleColor => {
                self.sound(Sfx::UiMove);
                self.color_mode = self.color_mode.toggled();
                let s = format!("Color mode: {}.", self.color_mode.label());
                self.msg(s);
                return;
            }
            Action::Brighter | Action::Darker => {
                self.sound(Sfx::UiMove);
                let d = if a == Action::Brighter { 0.1 } else { -0.1 };
                self.brightness = (self.brightness + d).clamp(0.5, 1.8);
                let s = format!("Brightness {:.0}%.", self.brightness * 100.0);
                self.msg(s);
                return;
            }
            _ => {}
        }
        if self.hold {
            // nobody can see the world: no key moves anything in it
            return;
        }
        if self.paused {
            // nothing moves until the player says so
            if matches!(a, Action::Confirm | Action::Cancel | Action::Dodge(0, 0)) {
                self.paused = false;
                self.sound(Sfx::UiClose);
            }
            return;
        }
        match self.mode {
            Mode::Title => self.handle_title(a),
            Mode::Playing => self.handle_play(a),
            Mode::Dialogue => {
                let choosing = self
                    .dialogue
                    .as_ref()
                    .map(|d| !d.script.choices.is_empty() && d.page + 1 >= d.script.pages.len());
                match a {
                    Action::Move(dx, dy) if choosing == Some(true) && (dx != 0 || dy != 0) => {
                        if let Some(d) = self.dialogue.as_mut() {
                            let n = d.script.choices.len();
                            let step = if dx + dy > 0 { 1 } else { n - 1 };
                            d.choice = (d.choice + step) % n;
                        }
                        self.sound(Sfx::UiMove);
                    }
                    Action::Confirm if self.input_lock <= 0.0 => self.advance_dialogue(false),
                    // a choice cannot be skipped past
                    Action::Cancel if choosing != Some(true) => self.advance_dialogue(true),
                    _ => {}
                }
            }
            Mode::Inventory => match a {
                Action::Move(0, -1) => {
                    if self.inv_sel > 0 {
                        self.inv_sel -= 1;
                        self.sound(Sfx::UiMove);
                    }
                }
                Action::Move(0, 1) => {
                    if self.inv_sel + 1 < self.inv.items.len() {
                        self.inv_sel += 1;
                        self.sound(Sfx::UiMove);
                    }
                }
                Action::Confirm => self.use_selected(),
                Action::Cancel | Action::Inventory => {
                    self.mode = Mode::Playing;
                    self.sound(Sfx::UiClose);
                }
                _ => {}
            },
            Mode::Journal => match a {
                Action::Cancel | Action::Journal => {
                    self.mode = Mode::Playing;
                    self.sound(Sfx::UiClose);
                }
                _ => {
                    if !self.turn_page(a) && a == Action::Confirm {
                        self.mode = Mode::Playing;
                        self.sound(Sfx::UiClose);
                    }
                }
            },
            Mode::Map => {
                if matches!(a, Action::Cancel | Action::Map | Action::Confirm) {
                    self.mode = Mode::Playing;
                    self.sound(Sfx::UiClose);
                }
            }
            Mode::Help => match a {
                Action::Cancel | Action::Help => {
                    self.mode = self.help_return;
                    self.sound(Sfx::UiClose);
                }
                _ => {
                    if !self.turn_page(a) && a == Action::Confirm {
                        self.mode = self.help_return;
                        self.sound(Sfx::UiClose);
                    }
                }
            },
            Mode::GameOver => {
                if a == Action::Confirm && self.dead_t > 1.5 {
                    let mut g = Game::new(self.diff, self.color_mode, self.brightness);
                    g.title_sel = self.diff.index();
                    g.cloak = self.cloak;
                    g.lang = self.lang;
                    g.sound_mode = self.sound_mode;
                    g.volume = self.volume;
                    *self = g;
                    self.sound(Sfx::UiConfirm);
                }
            }
            Mode::Ending => {
                if a == Action::Confirm {
                    let done = self.ending_done();
                    if self.ending_t >= done {
                        if self.ending_kind == 0 {
                            self.enter_wild();
                            self.sound(Sfx::Dawn);
                        } else {
                            // the end: no saving, no open world afterwards
                            let mut g = Game::new(self.diff, self.color_mode, self.brightness);
                            g.title_sel = self.diff.index();
                            g.cloak = self.cloak;
                            g.lang = self.lang;
                            g.sound_mode = self.sound_mode;
                            g.volume = self.volume;
                            *self = g;
                            self.sound(Sfx::UiConfirm);
                        }
                    } else if self.ending_t > ENDING_BLACK {
                        self.ending_t = done;
                    }
                }
            }
            Mode::Healing => {}
        }
    }

    fn handle_title(&mut self, a: Action) {
        if let Action::Move(_, _) = a {
            self.code.push(a);
            if self.code.len() > 8 {
                self.code.remove(0);
            }
            let want = [
                Action::Move(0, -1),
                Action::Move(0, -1),
                Action::Move(0, 1),
                Action::Move(0, 1),
                Action::Move(-1, 0),
                Action::Move(1, 0),
                Action::Move(-1, 0),
                Action::Move(1, 0),
            ];
            if self.code.len() == 8 && self.code[..] == want[..] && !self.moon_lantern {
                self.moon_lantern = true;
                self.msg("The lantern remembers the moon.");
            }
        }
        let n = sprites::CLOAKS.len();
        match a {
            Action::Move(-1, 0) => {
                self.title_sel = (self.title_sel + 3) % 4;
                self.sound(Sfx::UiMove);
            }
            Action::Move(1, 0) => {
                self.title_sel = (self.title_sel + 1) % 4;
                self.sound(Sfx::UiMove);
            }
            // W/S: the color of your cloak
            Action::Move(0, -1) => {
                self.cloak = (self.cloak + n - 1) % n;
                self.sound(Sfx::UiMove);
            }
            Action::Move(0, 1) => {
                self.cloak = (self.cloak + 1) % n;
                self.sound(Sfx::UiMove);
            }
            // L: the language
            Action::Flare => {
                self.lang = self.lang.next();
                self.sound(Sfx::UiMove);
            }
            Action::Confirm => {
                let diff = Difficulty::ALL[self.title_sel];
                let moon = self.moon_lantern;
                let cloak = self.cloak;
                let lang = self.lang;
                let sound_mode = self.sound_mode;
                let volume = self.volume;
                let mut g = Game::new(diff, self.color_mode, self.brightness);
                g.moon_lantern = moon;
                g.cloak = cloak;
                g.lang = lang;
                g.sound_mode = sound_mode;
                g.volume = volume;
                g.sound(Sfx::Begin);
                if moon {
                    g.quest.eggs.insert(Egg::MoonCode);
                }
                *self = g;
                let s = quest::intro_script(diff.name());
                self.start_dialogue(s);
            }
            Action::Help => {
                self.help_return = Mode::Title;
                self.mode = Mode::Help;
                self.panel_page = 0;
                self.sound(Sfx::UiOpen);
            }
            _ => {}
        }
    }

    fn handle_play(&mut self, a: Action) {
        if self.fishing.is_some() {
            match a {
                Action::Confirm | Action::Dodge(0, 0) => self.reel_in(),
                Action::Move(..) => {
                    self.fishing = None;
                    self.msg("You pull the line in.");
                }
                Action::Dodge(dx, dy) => {
                    self.fishing = None;
                    self.dodge(dx, dy);
                }
                _ => {}
            }
            return;
        }
        match a {
            Action::Move(dx, dy) => {
                if self.player.move_t < 0.6 {
                    self.player.queued = Some((dx, dy));
                } else {
                    self.try_move(dx, dy);
                }
            }
            Action::Confirm => self.interact_facing(),
            Action::Inventory => {
                self.mode = Mode::Inventory;
                self.inv_sel = 0;
                self.sound(Sfx::UiOpen);
            }
            Action::Journal => {
                self.mode = Mode::Journal;
                self.panel_page = 0;
                self.sound(Sfx::UiOpen);
            }
            Action::Map => {
                self.mode = Mode::Map;
                self.sound(Sfx::UiOpen);
            }
            Action::Herb => self.use_herb(),
            Action::Eat => self.eat_best(),
            Action::Fire => self.fire_bow(),
            Action::Build => self.build_fire(),
            Action::Drink => self.drink_skin(),
            Action::Dodge(dx, dy) => self.dodge(dx, dy),
            Action::Flare => self.flare(),
            Action::Weapon => self.cycle_weapon(),
            Action::Help => {
                self.help_return = Mode::Playing;
                self.mode = Mode::Help;
                self.panel_page = 0;
                self.sound(Sfx::UiOpen);
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Dialogue
    // -----------------------------------------------------------------------

    pub fn start_dialogue(&mut self, script: Script) {
        let script = self.translate_script(script);
        let mut d = DialogueState {
            script,
            page: 0,
            shown: 0.0,
            choice: 0,
            typist: typist::Typist::new("", 0),
            wait: 0.0,
            before: 0.0,
        };
        d.begin_page();
        self.dialogue = Some(d);
        self.mode = Mode::Dialogue;
        self.input_lock = 0.25;
        self.fishing = None;
        self.meowed = false;
        self.sound(Sfx::Talk);
    }

    /// A page is typed out, key by key, in the speaker's own hand (see
    /// typist.rs), and every key is heard on the speaker's typewriter at the
    /// moment it is typed, struck harder after a pause (the story itself,
    /// stones and books have a machine of their own). The cat says what cats
    /// say, once a page.
    fn type_on(&mut self, dt: f32) {
        // what was typed in this frame: the character, the one before it,
        // how long ago it was due, and the pause before it
        let mut keys = [(' ', None, 0.0f32, 0.0f32); 16];
        let mut n = 0;
        let mut speech = None;
        if let Some(d) = self.dialogue.as_mut() {
            let (sp, hand) = hear::speech(d.script.portrait);
            speech = Some(sp);
            let Some(page) = d.script.pages.get(d.page) else {
                return;
            };
            let mut i = page
                .char_indices()
                .nth(d.shown as usize)
                .map_or(page.len(), |(i, _)| i);
            d.wait -= dt;
            while d.wait <= 0.0 {
                let Some(c) = page[i..].chars().next() else {
                    break;
                };
                let prev = page[..i].chars().next_back();
                i += c.len_utf8();
                d.shown += 1.0;
                if n < keys.len() {
                    keys[n] = (c, prev, -d.wait, d.before);
                    n += 1;
                }
                d.before = d.typist.after(c, &page[i..], hand);
                d.wait += d.before;
            }
        }
        match speech {
            None => {}
            Some(hear::Speech::Meow) => {
                if n > 0 && !self.meowed {
                    self.meowed = true;
                    self.sound(Sfx::Meow);
                }
            }
            Some(hear::Speech::Types(m)) => {
                for &(c, prev, ago, before) in &keys[..n] {
                    let Some(k) = typist::key_of(c, prev) else {
                        continue;
                    };
                    let at = self.time - ago;
                    if typist::heard(k, at - self.key_t) {
                        self.key_t = at;
                        // the sounds of a frame keep the spacing of their
                        // keys: each one waits for the rest of the frame
                        let mut s = Sound::here(Sfx::Type(m, k)).after((dt - ago).clamp(0.0, dt));
                        s.gain = typist::accent(before);
                        self.emit(s);
                    }
                }
            }
        }
    }

    /// A conversation in the language you play in, its long pages split so
    /// every page fits the dialogue box even on a small terminal.
    fn translate_script(&self, mut s: Script) -> Script {
        let l = self.lang;
        s.speaker = lang::tr(l, &s.speaker);
        let n = s.pages.len();
        let mut pages = Vec::with_capacity(n + 2);
        for (k, p) in s.pages.iter().enumerate() {
            let t = lang::tr(l, p);
            let last_with_choice = k + 1 == n && !s.choices.is_empty();
            let max = if last_with_choice { 150 } else { 200 };
            pages.extend(split_page(&t, max));
        }
        s.pages = pages;
        for c in s.choices.iter_mut() {
            c.label = lang::tr(l, &c.label);
        }
        s
    }

    pub fn ctx_script(&self, id: NpcId) -> Script {
        let ctx = Ctx {
            q: &self.quest,
            inv: &self.inv,
            lantern_out: self.player.fuel <= 0.0,
            oil_gift: self.dp.oil_gift,
            soot_pets: self.soot_pets,
            skin: self.skin_sips,
            fawn_at: self.fawn_at,
        };
        quest::npc_script(id, &ctx)
    }

    pub fn advance_dialogue(&mut self, skip: bool) {
        let finished;
        {
            let d = match self.dialogue.as_mut() {
                Some(d) => d,
                None => {
                    self.mode = Mode::Playing;
                    return;
                }
            };
            let len = lang::width(&d.script.pages[d.page.min(d.script.pages.len() - 1)]) as f32;
            if skip {
                d.page = d.script.pages.len();
            } else if d.shown < len {
                d.shown = len;
                return;
            } else {
                d.page += 1;
                d.begin_page();
            }
            finished = d.page >= d.script.pages.len();
        }
        self.meowed = false;
        let chose = self
            .dialogue
            .as_ref()
            .map(|d| !d.script.choices.is_empty())
            .unwrap_or(false);
        self.sound(if !finished {
            Sfx::Page
        } else if chose {
            Sfx::UiConfirm
        } else {
            Sfx::UiClose
        });
        if finished {
            let effects = self
                .dialogue
                .take()
                .map(|d| {
                    let mut e = d.script.effects;
                    if let Some(c) = d.script.choices.get(d.choice) {
                        e.extend(c.effects.iter().cloned());
                    }
                    e
                })
                .unwrap_or_default();
            self.mode = Mode::Playing;
            self.talk_cd = 0.6;
            self.player.queued = None;
            for e in effects {
                self.apply(e);
            }
        }
    }

    pub fn apply(&mut self, e: Effect) {
        match e {
            Effect::Stage(s) => {
                if s > self.quest.stage {
                    self.quest.stage = s;
                    let o = format!("New task: {}", self.quest.objective());
                    self.msg(o);
                    self.sound(Sfx::Discover);
                }
            }
            Effect::Give(item, n) => {
                self.inv.add(item, n);
                let s = if n > 1 {
                    format!("Received {} x{}.", item.name(), n)
                } else {
                    format!("Received {}.", item.name())
                };
                self.msg(s);
                self.sound(hear::item_sound(item));
                if item == Item::WoodsmanFlask {
                    self.flask_full = true;
                }
                self.offer_weapon(item);
            }
            Effect::Take(item, n) => {
                self.inv.take(item, n);
            }
            Effect::Set(f) => self.quest.set(f),
            Effect::Msg(s) => self.msg(s),
            Effect::Start(s) => {
                if self.quest.side(s) == SideState::Unknown {
                    self.quest.set_side(s, SideState::Active);
                    self.msg(format!("Side quest: {}. (J for your journal)", s.title()));
                    self.sound(Sfx::UiConfirm);
                }
            }
            Effect::Finish(s) => {
                self.quest.set_side(s, SideState::Done);
                self.sound(Sfx::QuestDone);
                self.msg(format!(
                    "Side quest done: {} ({}/{}).",
                    s.title(),
                    self.quest.sides_done(),
                    Side::ALL.len()
                ));
            }
            Effect::Egg(e) => self.find_egg(e),
            Effect::MaxHp(n) => {
                self.player.max_hp += n;
                self.player.hp = (self.player.hp + n).min(self.player.max_hp);
                self.msg(format!("Your vigor grows. ({} max)", self.player.max_hp));
                self.sound(Sfx::Pray);
            }
            Effect::MaxFuel(n) => {
                self.player.max_fuel += n;
                self.player.fuel += n;
                self.msg("Your lantern can hold more oil now.");
                self.sound(Sfx::ShrineLight);
            }
            Effect::RelightShrines => {
                let mut n = 0;
                for s in self.shrines.iter_mut() {
                    if s.map == MapId::Over && !s.lit && !s.mimic {
                        s.lit = true;
                        n += 1;
                    }
                }
                self.quest.set(Flag::ShrinesBlessed);
                self.msg(format!("{} cold shrines remember the flame.", n));
                self.sound(Sfx::ShrineLight);
            }
            Effect::FerryToIsle => {
                let (x, y) = self.ferry_isle;
                self.player.teleport(x, y);
                self.snap_camera();
                self.msg("Charon rows you across the black water without a word.");
                self.sound(Sfx::Row);
            }
            Effect::FerryBack => {
                let (x, y) = self.ferry_main;
                self.player.teleport(x, y);
                self.snap_camera();
                self.msg("Charon rows you back to the shore.");
                self.sound(Sfx::Row);
            }
            Effect::NhalEnding(k) => self.begin_healing(k),
            Effect::WaterFawn => {
                if self.skin_sips > 0 {
                    self.skin_sips -= 1;
                    self.quest.set(Flag::FawnWatered);
                    self.msg("You hold the waterskin to its mouth. It drinks, and drinks, and after a long while it gets its legs under it.");
                    self.sound(Sfx::Drink);
                    self.sound(Sfx::Pray);
                } else {
                    self.msg("Your waterskin is empty.");
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Death, the ending, the morning
    // -----------------------------------------------------------------------

    pub fn damage_player(&mut self, n: i32, text: &str, cause: &str) -> bool {
        if self.player.invuln > 0.0 || self.mode != Mode::Playing {
            return false;
        }
        self.player.hp -= n;
        self.player.invuln = 0.8;
        self.hurt_flash = 1.0;
        self.sound(if n >= 2 { Sfx::HurtHeavy } else { Sfx::Hurt });
        self.shake = self.shake.max(0.35);
        self.msg(text);
        self.cause = cause.to_string();
        self.fishing = None;
        let (x, y) = self.player_px();
        self.burst(x, y - 3.0, 6, rgb(0.55, 0.58, 0.65), false, 14.0, 0.5);
        true
    }

    fn die(&mut self) {
        self.player.hp = 0;
        self.mode = Mode::GameOver;
        self.dead_t = 0.0;
        self.sound(Sfx::Death);
        if self.cause.is_empty() {
            self.cause = "The dark took you.".into();
        }
    }

    pub fn begin_ending(&mut self) {
        self.boss.dead = true;
        self.boss.hp = 0;
        self.marks.clear();
        self.boss.inhaling = 0.0;
        self.mode = Mode::Ending;
        self.ending_t = 0.0;
        self.ending_fuel = self.player.fuel.max(20.0);
        self.quest.stage = stage::END;
        for c in self.creatures.iter_mut() {
            if c.map == MapId::Spire && c.alive {
                c.alive = false;
                c.dead_t = 0.0;
            }
        }
        self.msg("Ysh screams without a sound.");
        self.sound(Sfx::BossDeath);
    }

    pub fn summary(&self) -> Vec<String> {
        let secs = self.play_time as u32;
        let mut v = vec![format!(
            "{}   Time in the vale: {}h {:02}m {:02}s",
            self.diff.name(),
            secs / 3600,
            (secs / 60) % 60,
            secs % 60
        )];
        v.push(format!(
            "Side quests {}/{}   Secrets {}/{}   Foes laid to rest {}",
            self.quest.sides_done(),
            Side::ALL.len(),
            self.eggs_found(),
            Egg::ALL.len(),
            self.stats.kills
        ));
        if self.ending_kind > 0 {
            let fate = if self.ending_kind == 1 {
                "Nhal was slain"
            } else {
                "Nhal has its daughter's pearl"
            };
            v.push(format!(
                "Days {}   Animals hunted {}   Fish {}   {}",
                self.stats.days, self.stats.hunted, self.stats.fish, fate
            ));
        } else if self.cur == MapId::Wild || self.quest.stage >= stage::WILD {
            v.push(format!(
                "Days {}   Animals hunted {}   Fish {}   Sunstones {}/5",
                self.stats.days, self.stats.hunted, self.stats.fish, self.stats.sunstones
            ));
        } else if self.quest.side(Side::Locket) == SideState::Done {
            v.push(
                "In Umbra Village, a candle burns in a window. Someone is still waiting.".into(),
            );
        } else {
            v.push("In Umbra Village, a child sits by a dark window, still waiting.".into());
        }
        v
    }

    /// Step into the morning: a new world, random every time.
    pub fn enter_wild(&mut self) {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5EED)
            ^ (self.play_time.to_bits() as u64) << 17;
        self.enter_wild_seeded(seed);
    }

    pub fn enter_wild_seeded(&mut self, seed: u64) {
        let w = wild::generate(seed);
        self.wild_seed = seed;
        let wi = MapId::Wild.idx();
        self.maps[wi] = w.map;
        let di = MapId::Deep.idx();
        self.maps[di] = Map::new(MapId::Deep, 1, 1, Tile::Void);
        let gone = |m: MapId| matches!(m, MapId::Wild | MapId::Deep);
        self.creatures.retain(|c| !gone(c.map));
        self.items.retain(|i| !gone(i.map));
        self.npcs.retain(|n| !gone(n.map));
        self.shrines.retain(|s| !gone(s.map));
        self.chests.retain(|c| !gone(c.map));
        self.lore.retain(|l| !gone(l.map));
        self.campfires.retain(|c| !gone(c.map));
        self.portals.retain(|p| !gone(p.from) && !gone(p.to));
        self.regrow.retain(|r| !gone(r.map));
        self.dry_plan = Some(w.dry);
        self.dry_cursor = 0;
        self.drought = 0.0;
        self.wild_time = 0.0;
        self.drought_said = 0;
        self.spring = w.spring;
        self.spring_land = w.spring_land;
        self.pools = w.pools.clone();
        self.nhal = Nhal::new(self.dp.boss_hp + 4);
        self.ending_kind = 0;
        self.skin_sips = 3;
        self.player.water = 100.0;
        for (i, &(k, x, y)) in w.creatures.iter().enumerate() {
            let seed = (i as u32 + 11).wrapping_mul(2_246_822_519);
            self.creatures.push(Creature::new(
                k,
                MapId::Wild,
                x,
                y,
                seed,
                self.dp.enemy_hp.min(1.2),
            ));
        }
        for &(item, n, x, y) in w.items.iter() {
            self.items.push(GroundItem {
                item,
                n,
                map: MapId::Wild,
                x,
                y,
                taken: false,
            });
        }
        for (i, &(id, x, y)) in w.npcs.iter().enumerate() {
            self.npcs
                .push(Npc::new(id, MapId::Wild, x, y, i as u32 * 31 + 5));
        }
        for &(x, y) in w.shrines.iter() {
            self.shrines.push(Shrine {
                map: MapId::Wild,
                x,
                y,
                name: "Morning Shrine",
                lit: true,
                mimic: false,
            });
        }
        for (x, y, loot) in w.chests.iter() {
            self.chests.push(Chest {
                map: MapId::Wild,
                x: *x,
                y: *y,
                loot: loot.clone(),
                opened: false,
            });
        }
        for (x, y, text) in w.lore.iter() {
            self.lore.push(Lore {
                map: MapId::Wild,
                x: *x,
                y: *y,
                text: text.clone(),
            });
        }
        for &(x, y) in w.campfires.iter() {
            self.campfires.push(Campfire {
                map: MapId::Wild,
                x,
                y,
                life: -1.0,
            });
        }
        self.altar = w.altar;
        self.temple_door = w.temple_door;
        self.sites = w.sites.clone();
        self.lowfold = w.lowfold;
        self.refuge = w.refuge;
        self.fawn_path = w.fawn_path.clone();
        self.fawn_at = 0;
        self.bell_day = 0;
        self.refuge_said = false;
        self.fawn_lost_said = false;
        self.site_seen = vec![false; self.sites.len()];
        self.wild_animals0 = w.creatures.iter().filter(|c| c.0.is_animal()).count();
        // What you carry into the morning.
        let keep: Vec<(Item, u32)> = self
            .inv
            .items
            .iter()
            .filter(|(i, _)| i.survives_dawn())
            .cloned()
            .collect();
        self.inv.items = keep;
        if !self.inv.has(Item::HuntingBow) {
            self.inv.add(Item::HuntingBow, 1);
            self.inv.add(Item::Arrow, 15);
        }
        self.cur = MapId::Wild;
        self.player.teleport(w.start.0, w.start.1);
        self.player.hp = self.player.max_hp;
        self.player.fuel = self.player.max_fuel;
        self.player.food = 80.0;
        self.player.facing = Dir::Down;
        self.day_t = 0.02;
        self.stats.days = 1;
        self.stats.sunstones = 0;
        self.marks.clear();
        self.strikes.clear();
        self.arrows.clear();
        self.wisps.clear();
        self.particles.clear();
        self.fishing = None;
        self.dist_dirty = true;
        self.last_region = Region::Wild;
        self.snap_camera();
        self.start_dialogue(quest::dawn_script(seed));
    }

    // -----------------------------------------------------------------------
    // Update
    // -----------------------------------------------------------------------

    pub fn update(&mut self, dt: f32) {
        self.quit_t = (self.quit_t - dt).max(0.0);
        if self.paused || self.hold {
            return;
        }
        self.time += dt;
        // a blow lands: the world holds its breath for a moment
        if self.hitstop > 0.0 {
            self.hitstop = (self.hitstop - dt).max(0.0);
            if self.mode == Mode::Playing {
                self.shake = (self.shake - dt * 1.5).max(0.0);
                self.update_particles(dt);
                self.update_camera(dt);
                return;
            }
        }
        self.flare_cd = (self.flare_cd - dt).max(0.0);
        self.flare_t = (self.flare_t - dt).max(0.0);
        self.dodge_cd = (self.dodge_cd - dt).max(0.0);
        self.swing = (self.swing - dt).max(0.0);
        self.input_lock = (self.input_lock - dt).max(0.0);
        self.bump_cd = (self.bump_cd - dt).max(0.0);
        self.talk_cd = (self.talk_cd - dt).max(0.0);
        self.rest_cd = (self.rest_cd - dt).max(0.0);
        self.fire_cd = (self.fire_cd - dt).max(0.0);
        self.blink_t = (self.blink_t - dt).max(0.0);
        for m in self.messages.iter_mut() {
            m.age += dt;
        }
        self.messages.retain(|m| m.age < 9.0);
        self.shake = (self.shake - dt * 1.5).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt * 2.5).max(0.0);
        match self.mode {
            Mode::Title | Mode::Help => {}
            Mode::Playing => self.update_play(dt),
            Mode::Dialogue => {
                self.type_on(dt);
                self.update_ambient(dt);
            }
            Mode::Inventory | Mode::Journal | Mode::Map => self.update_ambient(dt),
            Mode::GameOver => {
                self.dead_t += dt;
            }
            Mode::Ending => self.update_ending(dt),
            Mode::Healing => self.update_healing(dt),
        }
        self.update_particles(dt);
        self.update_camera(dt);
    }

    fn update_play(&mut self, dt: f32) {
        self.play_time += dt;
        {
            // the bog holds on to your boots
            let slow = if self.cur == MapId::Wild
                && self.maps[MapId::Wild.idx()].get(self.player.x, self.player.y) == Tile::Bog
            {
                1.7
            } else {
                1.0
            };
            let p = &mut self.player;
            if p.move_t < 1.0 {
                p.move_t = (p.move_t + dt / (MOVE_TIME * slow)).min(1.0);
                p.walk_phase += dt / (MOVE_TIME * 2.0 * slow);
            }
            p.atk_cd = (p.atk_cd - dt).max(0.0);
            p.bow_cd = (p.bow_cd - dt).max(0.0);
            p.invuln = (p.invuln - dt).max(0.0);
            p.lunge = (p.lunge - dt).max(0.0);
        }
        if self.player.move_t >= 1.0 {
            if let Some((dx, dy)) = self.player.queued.take() {
                self.try_move(dx, dy);
            }
        }
        if self.mode != Mode::Playing {
            return; // a step may have started a conversation
        }

        // The lantern burns down (not in broad daylight).
        let day = self.daylight();
        if day < 0.55 {
            let drain = self.dp.fuel_drain
                * if self.inv.has(Item::MothCharm) {
                    0.75
                } else {
                    1.0
                };
            self.player.fuel = (self.player.fuel - drain * dt).max(0.0);
        }
        if self.player.fuel <= 0.0 && day < 0.3 {
            self.dark_t += dt;
            if self.dark_t >= self.dp.bite {
                self.dark_t = 0.0;
                self.player.invuln = 0.0;
                self.damage_player(
                    1,
                    "The dark gnaws at you.",
                    "The dark gnawed at an empty lantern.",
                );
            }
        } else {
            self.dark_t = 0.0;
        }
        let fuel = self.player.fuel;
        let level = if fuel <= 0.0 {
            3
        } else if fuel < 10.0 {
            2
        } else if fuel < 30.0 {
            1
        } else {
            0
        };
        if level > self.fuel_warn && day < 0.55 {
            self.fuel_warn = level;
            match level {
                1 => {
                    self.msg("Your lantern gutters. Find a shrine.");
                    self.sound(Sfx::LanternLow);
                }
                2 => {
                    self.msg("The flame is almost gone. The shadows grow bold.");
                    self.sound(Sfx::LanternLow);
                }
                _ => {
                    self.msg("The lantern goes out. Something in the dark notices.");
                    self.sound(Sfx::LanternOut);
                }
            }
        } else if level < self.fuel_warn {
            self.fuel_warn = level;
        }

        self.dist_timer -= dt;
        if self.dist_dirty || self.dist_timer <= 0.0 {
            self.compute_dist();
        }
        self.update_creatures(dt);
        self.update_fight(dt);
        self.update_marks(dt);
        self.update_arrows(dt);
        self.update_npcs(dt);
        if self.cur == MapId::Spire {
            self.update_boss(dt);
        }
        if matches!(self.cur, MapId::Wild | MapId::Deep) {
            self.update_thirst(dt);
        }
        if self.cur == MapId::Wild {
            self.update_wild(dt);
        }
        if self.cur == MapId::Deep {
            self.update_nhal(dt);
        }
        self.update_ambient(dt);

        if self.player.hp <= 0 && self.mode == Mode::Playing {
            self.die();
        }
    }

    fn update_ending(&mut self, dt: f32) {
        self.ending_t += dt;
        if self.ending_kind > 0 {
            return;
        }
        let t = self.ending_t;
        if t < 4.5 {
            self.player.fuel = self.ending_fuel * (1.0 - t / 4.5);
            self.boss.eye = (1.0 - t / 2.5).max(0.0);
            self.shake = self.shake.max(0.25 * (1.0 - t / 4.5));
            if self.rng.chance(0.85) {
                self.inhale_particle();
            }
        } else {
            self.player.fuel = 0.0;
        }
        self.update_ambient(dt);
    }

    // -----------------------------------------------------------------------
    // Particles and camera
    // -----------------------------------------------------------------------

    pub fn push_particle(&mut self, p: Particle) {
        if self.particles.len() < 480 {
            self.particles.push(p);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn burst(
        &mut self,
        x: f32,
        y: f32,
        n: usize,
        col: Rgb,
        emissive: bool,
        speed: f32,
        life: f32,
    ) {
        let cur = self.cur;
        for _ in 0..n {
            let a = self.rng.f32() * TAU;
            let s = speed * (0.3 + 0.7 * self.rng.f32());
            let l = life * (0.6 + 0.4 * self.rng.f32());
            let p = Particle {
                map: cur,
                x,
                y,
                vx: a.cos() * s,
                vy: a.sin() * s * 0.7 - speed * 0.2,
                life: l,
                max_life: l,
                color: col,
                emissive,
                gravity: 12.0,
                drag: 3.0,
            };
            self.push_particle(p);
        }
    }

    fn update_particles(&mut self, dt: f32) {
        for p in self.particles.iter_mut() {
            let k = (1.0 - p.drag * dt).max(0.0);
            p.vx *= k;
            p.vy *= k;
            p.vy += p.gravity * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    /// One mote of lantern light pulled toward the eye of Ysh.
    pub fn inhale_particle(&mut self) {
        let pose = sprites::player_pose(&self.player);
        let (lx, ly) = sprites::lantern_px(&pose);
        let (cx, cy) = self.boss.center;
        let ex = (cx * 4 + 2) as f32;
        let ey = (cy * 4) as f32;
        let (dx, dy) = (ex - lx, ey - ly);
        let d = (dx * dx + dy * dy).sqrt().max(1.0);
        let speed = 30.0 + self.rng.f32() * 25.0;
        let life = (d / speed).min(1.6);
        let p = Particle {
            map: self.cur,
            x: lx + self.rng.spread(1.5),
            y: ly + self.rng.spread(1.5),
            vx: dx / d * speed + self.rng.spread(4.0),
            vy: dy / d * speed + self.rng.spread(4.0),
            life,
            max_life: life,
            color: rgb(0.95, 0.62, 0.30),
            emissive: true,
            gravity: 0.0,
            drag: 0.0,
        };
        self.push_particle(p);
    }

    fn camera_target(&self) -> (f32, f32) {
        let (rx, ry) = self.player.render_pos();
        let mut tx = rx * 4.0 + 2.0;
        let mut ty = ry * 4.0 + 1.0;
        if self.cur == MapId::Spire && self.boss.awake {
            let (bx, by) = self.boss.center;
            let (bx, by) = ((bx * 4 + 2) as f32, (by * 4) as f32);
            let d = ((bx - tx).powi(2) + (by - ty).powi(2)).sqrt();
            if d < 60.0 {
                let k = 0.35 * (1.0 - d / 60.0).max(0.0).sqrt();
                tx += (bx - tx) * k;
                ty += (by - ty) * k;
            }
        } else if self.cur == MapId::Deep && self.nhal.awake && !self.nhal.dead {
            // lean toward the pool, and higher when it rises
            let (bx, by) = self.nhal.center;
            let (bx, by) = ((bx * 4 + 2) as f32, (by * 4) as f32 - 10.0 * self.nhal.rise);
            let d = ((bx - tx).powi(2) + (by - ty).powi(2)).sqrt();
            if d < 60.0 {
                let k = 0.45 * (1.0 - d / 60.0).max(0.0).sqrt();
                tx += (bx - tx) * k;
                ty += (by - ty) * k;
            }
        } else if self.cur == MapId::Over {
            let (gx, gy) = self.gate;
            let dx = (self.player.x - gx).abs() as f32;
            let dy = (self.player.y - gy) as f32;
            if dx < 14.0 && dy > -2.0 && dy < 14.0 {
                let k = (1.0 - dx / 14.0).min(1.0 - dy.max(0.0) / 14.0).max(0.0);
                ty -= 20.0 * k;
            }
        }
        (tx, ty)
    }

    fn update_camera(&mut self, dt: f32) {
        let (tx, ty) = self.camera_target();
        let k = 1.0 - (-dt * 6.0).exp();
        self.cam.0 += (tx - self.cam.0) * k;
        self.cam.1 += (ty - self.cam.1) * k;
    }

    pub fn snap_camera(&mut self) {
        self.cam = self.camera_target();
    }

    // -----------------------------------------------------------------------
    // Developer scenes for the --snapshot tool and the tests
    // -----------------------------------------------------------------------

    pub fn place(&mut self, map: MapId, x: i32, y: i32) {
        self.cur = map;
        let (x, y) = {
            let m = self.map();
            let mut p = (x, y);
            'outer: for r in 0..8 {
                for dy in -r..=r {
                    for dx in -r..=r {
                        if m.get(x + dx, y + dy).walkable() {
                            p = (x + dx, y + dy);
                            break 'outer;
                        }
                    }
                }
            }
            p
        };
        self.player.teleport(x, y);
        self.last_region = self.map().region(x, y);
        self.dist_dirty = true;
    }

    /// Put the game into a named situation.
    pub fn debug_scene(&mut self, name: &str) {
        self.mode = Mode::Playing;
        let entry_of = |g: &Game, m: MapId| {
            g.portals
                .iter()
                .find(|p| p.to == m && p.from == MapId::Over)
                .map(|p| (p.tx, p.ty))
                .unwrap_or((10, 10))
        };
        match name {
            "title" => self.mode = Mode::Title,
            "help" => {
                self.help_return = Mode::Playing;
                self.mode = Mode::Help;
            }
            "dialogue" => {
                let s = self.ctx_script(NpcId::Maren);
                self.start_dialogue(s);
                self.dialogue.as_mut().unwrap().shown = 999.0;
            }
            "forest" => {
                self.quest.stage = stage::SEEK_HART;
                self.place(MapId::Over, 74, world::road_y(74));
                self.player.fuel = 80.0;
            }
            "lowfuel" => {
                self.quest.stage = stage::SEEK_HART;
                self.place(MapId::Over, 84, world::road_y(84) - 2);
                self.player.fuel = 7.0;
            }
            "glade" => self.place(MapId::Over, 96, 33),
            "mere" => self.place(MapId::Over, 116, 66),
            "isle" => self.place(MapId::Over, 104, 80),
            "hills" => self.place(MapId::Over, 130, 12),
            "tower" => self.place(MapId::Over, 142, 72),
            "blight" => self.place(MapId::Over, 166, 48),
            "gate" => {
                self.place(MapId::Over, 182, 43);
                self.player.facing = Dir::Up;
            }
            "barrow" | "nave" | "mine" | "spire" => {
                let m = match name {
                    "barrow" => MapId::Barrow,
                    "nave" => MapId::Nave,
                    "mine" => MapId::Mine,
                    _ => MapId::Spire,
                };
                let (x, y) = entry_of(self, m);
                self.place(m, x, y - 3);
            }
            "king" | "mother" | "burrower" => {
                let (m, k) = match name {
                    "king" => (MapId::Barrow, Kind::BarrowKing),
                    "mother" => (MapId::Nave, Kind::MereMother),
                    _ => (MapId::Mine, Kind::Burrower),
                };
                let pos = self
                    .creatures
                    .iter()
                    .find(|c| c.kind == k)
                    .map(|c| (c.x, c.y))
                    .unwrap_or((10, 10));
                self.place(m, pos.0, pos.1 + 4);
                self.player.facing = Dir::Up;
            }
            "boss" | "bossopen" => {
                self.quest.stage = stage::BOSS;
                self.gate_open = true;
                let (cx, cy) = self.boss.center;
                self.place(MapId::Spire, cx, cy + 5);
                self.boss.awake = true;
                self.player.facing = Dir::Up;
                self.braziers[0].lit = true;
                self.braziers[1].lit = true;
                if name == "bossopen" {
                    for b in self.braziers.iter_mut() {
                        b.lit = true;
                    }
                    self.boss.eye = 1.0;
                }
            }
            "ysh2" => {
                self.quest.stage = stage::BOSS;
                self.gate_open = true;
                let (cx, cy) = self.boss.center;
                self.place(MapId::Spire, cx, cy + 5);
                self.boss.awake = true;
                self.player.facing = Dir::Up;
                for b in self.braziers.iter_mut() {
                    b.lit = true;
                }
                self.boss.phase2 = true;
                self.boss.hp = self.boss.max_hp / 2;
                self.spawn_echoes(3);
            }
            "fx_fight" | "fx_flare" | "fx_dodge" | "moths" => {
                self.quest.stage = stage::SHARDS;
                let (x0, y0) = if name == "moths" {
                    (128, 14)
                } else {
                    (80, world::road_y(80))
                };
                self.place(MapId::Over, x0, y0);
                let (x, y) = (self.player.x, self.player.y);
                self.creatures
                    .retain(|c| c.map != MapId::Over || (c.x - x).abs() + (c.y - y).abs() > 14);
                self.player.fuel = 85.0;
                let spawn = |g: &mut Game, k: Kind, cx: i32, cy: i32| {
                    if g.map().get(cx, cy).walkable() {
                        let seed = 0x5EED + g.creatures.len() as u32 * 31;
                        let mut c = Creature::new(k, MapId::Over, cx, cy, seed, 1.0);
                        c.alert = true;
                        g.creatures.push(c);
                        Some(g.creatures.len() - 1)
                    } else {
                        None
                    }
                };
                match name {
                    "fx_fight" => {
                        self.inv.add(Item::CharonsOar, 1);
                        self.wielded = Weapon::Oar;
                        self.player.facing = Dir::Right;
                        spawn(self, Kind::Shade, x + 1, y - 1);
                        spawn(self, Kind::Shade, x + 1, y + 1);
                        if let Some(i) = spawn(self, Kind::Hollowed, x - 1, y) {
                            let seed = self.creatures[i].seed;
                            self.creatures[i].winding = true;
                            self.creatures[i].windup = 2.0;
                            for (mx, my) in [(x, y), (x + 1, y), (x - 1, y + 1)] {
                                self.marks.push(Mark {
                                    map: MapId::Over,
                                    x: mx,
                                    y: my,
                                    t: 0.35,
                                    total: 0.9,
                                    dmg: 1,
                                    cause: "",
                                    owner: seed,
                                });
                            }
                        }
                        self.swing = 0.12;
                    }
                    "fx_flare" => {
                        for (dx, dy) in [(3, 0), (-3, 1), (1, -3), (-2, -2), (2, 3)] {
                            spawn(self, Kind::Shade, x + dx, y + dy);
                        }
                        self.flare_cd = 0.0;
                        self.flare();
                    }
                    "fx_dodge" => {
                        self.inv.add(Item::StarforgedBlade, 1);
                        self.wielded = Weapon::Starforged;
                        self.player.facing = Dir::Left;
                        spawn(self, Kind::Antlered, x - 2, y);
                        self.dodge_cd = 0.0;
                        self.player.x = x + 1;
                        self.player.from = (x as f32 - 0.6, y as f32);
                        self.player.move_t = 0.0;
                        self.player.invuln = 0.0;
                    }
                    _ => {
                        for (dx, dy) in [(2, -1), (-2, 0), (1, 2), (-1, -2)] {
                            spawn(self, Kind::Moth, x + dx, y + dy);
                        }
                    }
                }
            }
            "fx_wild" => {
                // a bear winds up a sweep while you swing the oar at wolves
                self.enter_wild_seeded(0xC0FFEE);
                self.dialogue = None;
                self.mode = Mode::Playing;
                self.quest.stage = stage::WILD;
                self.day_t = 0.32;
                let (x, y) = (self.player.x, self.player.y);
                self.creatures
                    .retain(|c| c.map != MapId::Wild || (c.x - x).abs() + (c.y - y).abs() > 12);
                self.inv.add(Item::CharonsOar, 1);
                self.wielded = Weapon::Oar;
                self.player.facing = Dir::Right;
                let add = |g: &mut Game, k: Kind, cx: i32, cy: i32| -> Option<usize> {
                    if g.map().get(cx, cy).walkable() && !g.occupied(cx, cy, None) {
                        let seed = 0xBEA0 + g.creatures.len() as u32 * 13;
                        let mut c = Creature::new(k, MapId::Wild, cx, cy, seed, 1.0);
                        c.alert = true;
                        c.angry = true;
                        c.stun = 5.0;
                        g.creatures.push(c);
                        Some(g.creatures.len() - 1)
                    } else {
                        None
                    }
                };
                // you have just stepped out of the sweep
                if self.map().get(x + 1, y).walkable() {
                    self.player.teleport(x + 1, y);
                }
                for (dx, dy) in [(2, -1), (2, 0), (2, 1)] {
                    add(self, Kind::Wolf, x + dx, y + dy);
                }
                if let Some(i) = add(self, Kind::Bear, x - 1, y) {
                    let seed = self.creatures[i].seed;
                    for (mx, my) in [(x, y), (x, y - 1), (x, y + 1)] {
                        self.marks.push(Mark {
                            map: MapId::Wild,
                            x: mx,
                            y: my,
                            t: 0.3,
                            total: 0.9,
                            dmg: 1,
                            cause: "",
                            owner: seed,
                        });
                    }
                }
                self.swing = 0.12;
            }
            "lowfold" | "lakebell" | "camp" | "chapel" | "circle" | "wtower" | "table"
            | "meadow" | "refuge" => {
                self.enter_wild_seeded(0xC0FFEE);
                self.dialogue = None;
                self.mode = Mode::Playing;
                self.quest.stage = stage::WILD;
                self.day_t = 0.3;
                let kind = match name {
                    "lowfold" | "lakebell" => SiteKind::Lowfold,
                    "camp" => SiteKind::Camp,
                    "chapel" => SiteKind::Chapel,
                    "circle" => SiteKind::Circle,
                    "wtower" => SiteKind::Tower,
                    "table" => SiteKind::Table,
                    "meadow" => SiteKind::Meadow,
                    _ => SiteKind::Refuge,
                };
                if let Some(st) = self.sites.iter().find(|s| s.kind == kind).copied() {
                    let (x, y) = match name {
                        "lowfold" => {
                            self.set_drought(0.45);
                            (st.x, st.y)
                        }
                        "lakebell" => {
                            self.day_t = 0.75;
                            (st.x, st.y + 9)
                        }
                        "chapel" => {
                            self.day_t = 0.75;
                            self.player.facing = Dir::Up;
                            (st.x, st.y + 1)
                        }
                        "circle" => {
                            self.day_t = 0.975;
                            (st.x, st.y + 1)
                        }
                        "refuge" => {
                            self.set_drought(0.85);
                            if let Some(&(fx, fy)) = self.fawn_path.get(2) {
                                if let Some(n) = self.npcs.iter_mut().find(|n| n.id == NpcId::Fawn)
                                {
                                    n.x = fx;
                                    n.y = fy;
                                    n.home = (fx, fy);
                                    n.from = (fx as f32, fy as f32);
                                }
                                self.fawn_at = 2;
                                (fx + 2, fy + 1)
                            } else {
                                (st.x, st.y + 3)
                            }
                        }
                        _ => (st.x, st.y + 2),
                    };
                    self.place(MapId::Wild, x, y);
                }
            }
            "heath" | "heathnight" | "fen" | "fennight" | "fendry" => {
                self.enter_wild_seeded(0xC0FFEE);
                self.dialogue = None;
                self.mode = Mode::Playing;
                self.quest.stage = stage::WILD;
                self.day_t = if name.ends_with("night") { 0.75 } else { 0.28 };
                if name == "fendry" {
                    self.set_drought(0.7);
                }
                let want: u8 = if name.starts_with("heath") { 1 } else { 2 };
                let wi = MapId::Wild.idx();
                let m = &self.maps[wi];
                // the heart of the region, then the nearest good footing
                let (mut sx, mut sy, mut n) = (0i64, 0i64, 0i64);
                for (i, &b) in m.biome.iter().enumerate() {
                    if b == want {
                        sx += (i as i32 % m.w) as i64;
                        sy += (i as i32 / m.w) as i64;
                        n += 1;
                    }
                }
                if n > 0 {
                    let (cx, cy) = ((sx / n) as i32, (sy / n) as i32);
                    let mut best = (i32::MAX, (cx, cy));
                    for y in cy - 30..=cy + 30 {
                        for x in cx - 40..=cx + 40 {
                            let i = (y * m.w + x) as usize;
                            if !m.inb(x, y) || m.biome[i] != want {
                                continue;
                            }
                            let t = m.get(x, y);
                            let good = if want == 2 {
                                t == Tile::Bridge
                            } else {
                                t == Tile::Heath
                            };
                            let d = (x - cx).abs() + (y - cy).abs();
                            if good && d < best.0 {
                                best = (d, (x, y));
                            }
                        }
                    }
                    let (x, y) = best.1;
                    self.place(MapId::Wild, x, y);
                    self.last_region = self.map().region(x, y);
                }
            }
            "inventory" => {
                self.inv.add(Item::LanternOil, 2);
                self.inv.add(Item::Bitterroot, 3);
                self.inv.add(Item::GraveIron, 1);
                self.inv.add(Item::Locket, 1);
                self.inv.add(Item::GraveCoin, 4);
                self.mode = Mode::Inventory;
                self.inv_sel = 1;
            }
            "journal" => {
                self.quest.stage = stage::SHARDS;
                self.quest.shards_found = 1;
                self.quest.set_side(Side::Locket, SideState::Done);
                self.quest.set_side(Side::Nightcaps, SideState::Active);
                self.quest.set_side(Side::Ferry, SideState::Active);
                self.quest.set_side(Side::Axe, SideState::Active);
                self.quest.eggs.insert(Egg::WellVoice);
                self.mode = Mode::Journal;
            }
            // a journal with everything in it: every side quest asked for,
            // every secret found (more than one page on most screens)
            "journal2" | "journal3" => {
                self.quest.stage = stage::SHARDS;
                self.quest.shards_found = 1;
                for q in Side::ALL {
                    self.quest.set_side(q, SideState::Active);
                }
                self.quest.set_side(Side::Locket, SideState::Done);
                for e in Egg::ALL {
                    self.quest.eggs.insert(e);
                }
                self.mode = Mode::Journal;
                self.panel_page = if name == "journal3" { 1 } else { 0 };
            }
            // the world held still, and the question before the game ends
            "paused" => self.paused = true,
            "quitting" => self.quit_t = QUIT_ASK,
            "map" => {
                self.quest.set(Flag::MarkersRevealed);
                let w = self.maps[0].w;
                let h = self.maps[0].h;
                for y in 0..h {
                    for x in 0..w.min(120) {
                        self.maps[0].mark_explored(x, y);
                    }
                }
                self.mode = Mode::Map;
            }
            "dead" => {
                self.place(MapId::Over, 74, world::road_y(74));
                self.cause = "Torn apart by a shade.".into();
                self.mode = Mode::GameOver;
                self.dead_t = 2.0;
            }
            "ending" => {
                self.mode = Mode::Ending;
                self.ending_t = ENDING_BLACK + 9.0;
            }
            "ending2" => {
                self.mode = Mode::Ending;
                self.ending_t = ENDING_DONE + 1.0;
            }
            "wild" | "wildnight" | "wilddusk" => {
                self.enter_wild_seeded(0xC0FFEE);
                self.dialogue = None;
                self.mode = Mode::Playing;
                self.quest.stage = stage::WILD;
                if name == "wildnight" {
                    self.day_t = 0.75;
                } else if name == "wilddusk" {
                    self.day_t = 0.57;
                } else {
                    self.day_t = 0.25;
                }
            }
            "drought" | "drought2" | "thirst" | "deep" | "nhal" | "nhalopen" | "healing"
            | "ending3" | "choice" => {
                self.enter_wild_seeded(0xC0FFEE);
                self.dialogue = None;
                self.mode = Mode::Playing;
                self.day_t = 0.3;
                self.inv.add(Item::MerePearl, 1);
                self.quest.set_side(Side::Pearl, SideState::Done);
                self.quest.stage = stage::WILD;
                let level = match name {
                    "drought" => 0.45,
                    "drought2" => 0.8,
                    _ => 1.0,
                };
                self.set_drought(level);
                match name {
                    "drought" | "drought2" => {
                        let (sx, sy) = self.spring_land;
                        self.place(MapId::Wild, sx, sy);
                    }
                    "thirst" => {
                        self.begin_part_two();
                        let (sx, sy) = self.spring_land;
                        self.place(MapId::Wild, sx, sy);
                        if let Some(d) = self.dialogue.as_mut() {
                            d.page = 1;
                            d.shown = 999.0;
                        }
                    }
                    "healing" => {
                        self.begin_part_two();
                        self.dialogue = None;
                        self.begin_healing(2);
                        self.heal_t = HEAL_TIME * 0.45;
                    }
                    "ending3" => {
                        self.begin_part_two();
                        self.dialogue = None;
                        self.begin_healing(1);
                        self.mode = Mode::Ending;
                        self.ending_t = ENDING_BLACK + 9.0;
                    }
                    _ => {
                        self.begin_part_two();
                        self.dialogue = None;
                        self.mode = Mode::Playing;
                        let (cx, cy) = self.nhal.center;
                        self.quest.stage = stage::THIRST;
                        if name == "deep" {
                            let (x, y) = entry_of_deep(self);
                            self.place(MapId::Deep, x, y - 3);
                        } else {
                            self.place(MapId::Deep, cx, cy + 5);
                            self.player.facing = Dir::Up;
                            self.nhal.awake = true;
                            self.quest.stage = stage::DEEP;
                            if name != "nhal" {
                                for k in 0..self.nhal.broken.len() {
                                    self.nhal.broken[k] = true;
                                    let (ux, uy) = self.nhal.urns[k];
                                    self.maps[MapId::Deep.idx()].set(ux, uy, Tile::BrokenUrn);
                                }
                                self.nhal.rise = 1.0;
                                self.nhal.surfaced = 5.0;
                            }
                            if name == "choice" {
                                self.nhal.hp = 0;
                                self.nhal.dead = true;
                                let s = quest::nhal_final_script(true);
                                self.start_dialogue(s);
                                if let Some(d) = self.dialogue.as_mut() {
                                    d.page = d.script.pages.len() - 1;
                                    d.shown = 999.0;
                                }
                            }
                        }
                    }
                }
            }
            "temple" => {
                self.enter_wild_seeded(0xC0FFEE);
                self.dialogue = None;
                self.mode = Mode::Playing;
                self.day_t = 0.3;
                let (ax, ay) = self.altar;
                self.place(MapId::Wild, ax, ay + 8);
                self.player.facing = Dir::Up;
            }
            other => {
                // "at:x,y" or "<map>:x,y" places you anywhere
                let (map, rest) = if let Some(r) = other.strip_prefix("at:") {
                    (MapId::Over, r)
                } else if let Some(r) = other.strip_prefix("spire:") {
                    (MapId::Spire, r)
                } else {
                    (MapId::Over, "")
                };
                let mut it = rest.split(',').filter_map(|v| v.parse::<i32>().ok());
                if let (Some(x), Some(y)) = (it.next(), it.next()) {
                    self.place(map, x, y);
                }
            }
        }
        let (px, py) = (self.player.x, self.player.y);
        let m = self.map_mut();
        for y in py - 9..=py + 9 {
            for x in px - 16..=px + 16 {
                m.mark_explored(x, y);
            }
        }
        self.snap_camera();
    }

    /// The weapon in your hand (bare hands if you no longer carry it).
    /// When the ending has said everything it has to say.
    pub fn ending_done(&self) -> f32 {
        if self.ending_kind == 0 {
            ENDING_DONE
        } else {
            ENDING_BLACK + self.ending_lines().len().max(7) as f32 * ENDING_LINE_EVERY + 4.0
        }
    }

    /// The lines of the ending. The rain endings remember Lowfold and the
    /// pale fawn, if you met them.
    pub fn ending_lines(&self) -> Vec<&'static str> {
        let base: &[&'static str] = match self.ending_kind {
            0 => &quest::ENDING_LINES,
            1 => &quest::NHAL_SLAIN_LINES,
            _ => &quest::NHAL_PEARL_LINES,
        };
        let mut v: Vec<&'static str> = base.to_vec();
        if self.ending_kind > 0 {
            let at = v.len().saturating_sub(2);
            let mut extra = Vec::new();
            if self.quest.has(Flag::LowfoldSeen) {
                extra.push(quest::ENDING_LOWFOLD);
            }
            if self.quest.has(Flag::FawnWatered) {
                extra.push(quest::ENDING_FAWN);
            } else if self.quest.has(Flag::FawnLost) {
                extra.push(quest::ENDING_FAWN_LOST);
            }
            for (k, l) in extra.into_iter().enumerate() {
                v.insert(at + k, l);
            }
        }
        v
    }

    pub fn weapon(&self) -> Weapon {
        match self.wielded.item() {
            Some(it) if self.inv.has(it) => self.wielded,
            _ => Weapon::Hands,
        }
    }

    /// A new weapon: take it up if it is better than what you hold.
    pub fn offer_weapon(&mut self, item: Item) {
        if let Some(w) = Weapon::of(item) {
            self.sound(Sfx::Equip(hear::blade(w)));
            if w.rank() > self.weapon().rank() {
                self.wielded = w;
                self.msg(format!(
                    "You take up the {}. (X switches weapons)",
                    w.name()
                ));
            } else {
                self.msg(format!("You stow the {}. (X switches weapons)", w.name()));
            }
        }
    }

    /// X: the next weapon you carry.
    pub fn cycle_weapon(&mut self) {
        let owned: Vec<Weapon> = Weapon::ALL
            .iter()
            .copied()
            .filter(|w| w.item().map(|i| self.inv.has(i)).unwrap_or(false))
            .collect();
        if owned.is_empty() {
            self.msg("You carry no weapon. Only your hands.");
            return;
        }
        let cur = self.weapon();
        if owned.len() == 1 && owned[0] == cur {
            self.msg(format!("The {} is the only weapon you carry.", cur.name()));
            return;
        }
        let k = owned
            .iter()
            .position(|w| *w == cur)
            .map(|k| (k + 1) % owned.len())
            .unwrap_or(0);
        self.wielded = owned[k];
        let s = format!("You take up the {}.", owned[k].name());
        self.msg(s);
        self.sound(Sfx::Equip(hear::blade(owned[k])));
    }

    /// Lowest-level tile change on the current map, with a puff of dust.
    pub fn set_tile(&mut self, x: i32, y: i32, t: Tile) {
        self.map_mut().set(x, y, t);
        self.dist_dirty = true;
    }

    // -----------------------------------------------------------------------
    // After Nhal: the rain, and the rest of your life
    // -----------------------------------------------------------------------

    pub fn begin_healing(&mut self, kind: u8) {
        self.ending_kind = kind;
        self.sound(Sfx::BossDeath);
        if kind == 1 {
            self.quest.set(Flag::NhalSlain);
        }
        self.quest.stage = stage::HEALED;
        self.nhal.dead = true;
        self.nhal.hp = 0;
        self.nhal.drinking = 0.0;
        self.marks.clear();
        self.arrows.clear();
        for c in self.creatures.iter_mut() {
            if c.map == MapId::Deep && c.alive {
                c.alive = false;
                c.dead_t = 9.0;
            }
        }
        self.cur = MapId::Wild;
        let (x, y) = self.spring_land;
        self.player.teleport(x, y);
        let (sx, sy) = self.spring;
        self.player.facing = Dir::from_delta((sx - x).signum(), (sy - y).signum());
        self.player.hp = self.player.hp.max(1);
        self.day_t = 0.12;
        self.mode = Mode::Healing;
        self.heal_t = 0.0;
        self.wisps.clear();
        self.particles.clear();
        self.fishing = None;
        self.last_region = Region::Wild;
        self.dist_dirty = true;
        self.snap_camera();
        self.msg("Somewhere far above the Wellspring, it begins to rain.");
    }

    fn update_healing(&mut self, dt: f32) {
        self.heal_t += dt;
        let level = (1.0 - self.heal_t / HEAL_TIME).clamp(0.0, 1.0);
        self.set_drought(level);
        self.rain(dt, 1.0);
        self.update_ambient(dt);
        if self.heal_t > HEAL_TIME + 3.0 {
            self.mode = Mode::Ending;
            self.ending_t = ENDING_BLACK - 1.0;
        }
    }
}

fn entry_of_deep(g: &Game) -> (i32, i32) {
    g.portals
        .iter()
        .find(|p| p.to == MapId::Deep)
        .map(|p| (p.tx, p.ty))
        .unwrap_or((10, 10))
}

/// Split a page that is too long for the dialogue box at a sentence end
/// near its middle (or at a space, if it has no sentences).
pub fn split_page(t: &str, max: usize) -> Vec<String> {
    let n = t.chars().count();
    if n <= max {
        return vec![t.to_string()];
    }
    let chars: Vec<char> = t.chars().collect();
    let mid = n / 2;
    let mut best: Option<usize> = None;
    for (i, w) in chars.windows(2).enumerate() {
        let end = matches!(w[0], '.' | '!' | '?' | '…' | ':' | ';') && w[1] == ' ';
        if end {
            let cut = i + 1;
            if best
                .map(|b: usize| cut.abs_diff(mid) < b.abs_diff(mid))
                .unwrap_or(true)
            {
                best = Some(cut);
            }
        }
    }
    let cut = best.unwrap_or_else(|| {
        (0..n)
            .filter(|&i| chars[i] == ' ')
            .min_by_key(|&i| i.abs_diff(mid))
            .unwrap_or(mid)
    });
    let a: String = chars[..cut].iter().collect::<String>().trim().to_string();
    let b: String = chars[cut..].iter().collect::<String>().trim().to_string();
    let mut v = split_page(&a, max);
    v.extend(split_page(&b, max));
    v
}
