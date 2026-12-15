//! Tests: the whole game can be played from the title to either ending, every
//! side quest can be finished, everything that matters can be reached on
//! foot in every map and in many random open worlds, the drought can be
//! undone tile for tile, death is final, and every scene renders.

use crate::ai::PEARL_ISLE;
use crate::entities::*;
use crate::game::*;
use crate::input::Action;
use crate::lang::{self, Lang};
use crate::quest::{self, stage, Egg, Flag, Item, NpcId, Side, SideState, Weapon};
use crate::term::ColorMode;
use crate::wild;
use crate::world::{self, Map, MapId, Tile};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

thread_local! {
    /// The language the games of this test are played in.
    static TEST_LANG: std::cell::Cell<Lang> = const { std::cell::Cell::new(Lang::En) };
}

fn finish_dialogue(g: &mut Game) {
    let mut guard = 0;
    while g.mode == Mode::Dialogue && guard < 300 {
        g.input_lock = 0.0;
        g.handle(Action::Confirm);
        guard += 1;
    }
    assert_ne!(g.mode, Mode::Dialogue, "dialogue did not end");
}

fn choose(g: &mut Game, k: usize) {
    let mut guard = 0;
    while g.mode == Mode::Dialogue && guard < 300 {
        if let Some(d) = g.dialogue.as_mut() {
            if !d.script.choices.is_empty() && d.page + 1 >= d.script.pages.len() {
                d.choice = k;
            }
        }
        g.input_lock = 0.0;
        g.handle(Action::Confirm);
        guard += 1;
    }
}

fn ready(g: &mut Game) {
    g.talk_cd = 0.0;
    g.bump_cd = 0.0;
    g.player.atk_cd = 0.0;
    g.player.invuln = 10.0;
    g.player.move_t = 1.0;
}

/// Stand next to (tx, ty) and walk into it.
fn bump_toward(g: &mut Game, tx: i32, ty: i32) {
    for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
        let (x, y) = (tx + dx, ty + dy);
        let me = g.player.x == x && g.player.y == y;
        let t = g.map().get(x, y);
        if t.walkable()
            && !matches!(t, Tile::StairsDown | Tile::StairsUp | Tile::SpireOpen)
            && (me || !g.occupied(x, y, None))
        {
            g.player.teleport(x, y);
            ready(g);
            g.handle(Action::Move(-dx, -dy));
            return;
        }
    }
    panic!("no free tile next to {:?} on {:?}", (tx, ty), g.cur);
}

/// Step onto (x, y) from a free neighbor.
fn walk_onto(g: &mut Game, x: i32, y: i32) {
    for c in g.creatures.iter_mut() {
        if c.alive && c.map == g.cur && c.x == x && c.y == y {
            c.alive = false;
        }
    }
    for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
        let (fx, fy) = (x + dx, y + dy);
        let t = g.map().get(fx, fy);
        let me = (g.player.x, g.player.y) == (fx, fy);
        if t.walkable()
            && !matches!(t, Tile::StairsDown | Tile::StairsUp | Tile::SpireOpen)
            && (me || !g.occupied(fx, fy, None))
        {
            g.player.teleport(fx, fy);
            ready(g);
            g.handle(Action::Move(-dx, -dy));
            return;
        }
    }
    panic!("cannot step onto {:?} on {:?}", (x, y), g.cur);
}

/// Light every brazier that is out and wait for the eye to open.
fn open_the_eye(g: &mut Game) {
    let spots: Vec<(i32, i32)> = g
        .braziers
        .iter()
        .filter(|b| !b.lit)
        .map(|b| (b.x, b.y))
        .collect();
    for (x, y) in spots {
        g.player.fuel = 100.0;
        bump_toward(g, x, y);
    }
    for _ in 0..40 {
        if g.boss.eye > 0.8 {
            break;
        }
        g.player.invuln = 10.0;
        g.update(0.05);
    }
}

/// The fight with Ysh: strike the open eye; at half strength its shadow
/// tears loose, the eye shuts, blades pass through the shadows and only the
/// opened lantern unmakes them; then the eye opens again.
fn beat_ysh(g: &mut Game) {
    let (bx, by) = g.boss.center;
    let hp0 = g.boss.hp;
    for _ in 0..80 {
        if g.boss.phase2 {
            break;
        }
        if g.boss.eye <= 0.8 {
            open_the_eye(g);
        }
        bump_toward(g, bx, by + 1);
    }
    assert!(g.boss.phase2, "at half strength Ysh tears its shadow loose");
    assert!(g.boss.hp < hp0 && g.boss.hp > 0);
    assert_eq!(g.echoes_alive(), 3, "three shadows");
    for _ in 0..30 {
        g.player.invuln = 10.0;
        g.update(0.05);
    }
    assert!(g.boss.eye <= 0.8, "the eye shuts while its shadows walk");
    let hp1 = g.boss.hp;
    bump_toward(g, bx, by + 1);
    assert_eq!(g.boss.hp, hp1, "no harm while the eye is shut");
    // a blade passes through a shadow
    let (px, py) = (g.player.x, g.player.y);
    for (k, c) in g
        .creatures
        .iter_mut()
        .filter(|c| c.alive && c.kind == Kind::Echo)
        .enumerate()
    {
        let (x, y) = [(px + 2, py), (px - 2, py), (px, py - 2)][k % 3];
        c.x = x;
        c.y = y;
        c.from = (x as f32, y as f32);
        c.move_t = 1.0;
    }
    let e = g
        .creatures
        .iter()
        .position(|c| c.alive && c.kind == Kind::Echo)
        .unwrap();
    g.attack_creature(e, 1, 0, false);
    assert!(
        g.creatures[e].alive,
        "a blade cannot touch the shadow of Ysh"
    );
    // with an empty lantern it cannot be opened...
    g.player.fuel = 3.0;
    g.flare_cd = 0.0;
    g.handle(Action::Flare);
    assert_eq!(g.echoes_alive(), 3, "too weak a flame");
    // ...but beside a burning brazier the pale fire lends its light
    let b = g
        .braziers
        .iter()
        .find(|b| b.lit)
        .map(|b| (b.x, b.y))
        .unwrap();
    let spot = [(0, 1), (1, 0), (-1, 0), (0, -1), (1, 1), (-1, 1)]
        .iter()
        .map(|&(dx, dy)| (b.0 + dx, b.1 + dy))
        .find(|&(x, y)| g.map().get(x, y).walkable() && !g.occupied(x, y, None))
        .unwrap();
    g.player.teleport(spot.0, spot.1);
    for (k, c) in g
        .creatures
        .iter_mut()
        .filter(|c| c.alive && c.kind == Kind::Echo)
        .enumerate()
    {
        let (x, y) = (spot.0 + [2, -2, 0][k % 3], spot.1 + [0, 0, 2][k % 3]);
        c.x = x;
        c.y = y;
        c.from = (x as f32, y as f32);
        c.move_t = 1.0;
    }
    g.handle(Action::Flare);
    assert_eq!(g.echoes_alive(), 0, "the light unmakes the shadows of Ysh");
    assert_eq!(g.player.fuel, 3.0, "borrowed light costs no oil");
    // and in the open, opening the lantern costs oil
    g.player.fuel = 100.0;
    g.flare_cd = 0.0;
    g.player.teleport(px, py);
    g.handle(Action::Flare);
    assert!(g.player.fuel < 100.0, "opening the lantern costs oil");
    for _ in 0..80 {
        if g.mode == Mode::Ending {
            break;
        }
        if g.boss.eye <= 0.8 {
            open_the_eye(g);
        }
        bump_toward(g, bx, by + 1);
    }
    assert_eq!(g.mode, Mode::Ending);
}

fn npc_pos(g: &Game, id: NpcId) -> (i32, i32) {
    let n = g.npcs.iter().find(|n| n.id == id).expect("npc exists");
    (n.x, n.y)
}

fn talk(g: &mut Game, id: NpcId) {
    let (x, y) = npc_pos(g, id);
    let map = g.npcs.iter().find(|n| n.id == id).unwrap().map;
    assert_eq!(map, g.cur, "{:?} is not on this map", id);
    bump_toward(g, x, y);
    assert_eq!(g.mode, Mode::Dialogue, "talking to {:?}", id);
    finish_dialogue(g);
}

fn enter(g: &mut Game, to: MapId) {
    let p = g
        .portals
        .iter()
        .find(|p| p.from == g.cur && p.to == to)
        .map(|p| (p.fx, p.fy))
        .expect("a way there");
    walk_onto(g, p.0, p.1);
    finish_dialogue(g);
    assert_eq!(g.cur, to);
}

/// Kill the first living creature of a kind on the current map.
fn kill(g: &mut Game, kind: Kind) -> (i32, i32) {
    let i = g
        .creatures
        .iter()
        .position(|c| c.alive && c.map == g.cur && c.kind == kind)
        .expect("creature exists");
    // things that live in water come to the shore
    let (cx, cy) = (g.creatures[i].x, g.creatures[i].y);
    if !g.map().get(cx, cy).walkable() {
        let m = g.map();
        let mut spot = None;
        'f: for r in 0..20 {
            for y in cy - r..=cy + r {
                for x in cx - r..=cx + r {
                    if m.get(x, y).is_water()
                        && DIRS4
                            .iter()
                            .any(|(dx, dy)| m.get(x + dx, y + dy).walkable())
                    {
                        spot = Some((x, y));
                        break 'f;
                    }
                }
            }
        }
        let (x, y) = spot.expect("a shore");
        g.creatures[i].teleport(x, y);
    }
    let (cx, cy) = (g.creatures[i].x, g.creatures[i].y);
    let mut guard = 0;
    while g.creatures[i].alive && guard < 200 {
        guard += 1;
        g.creatures[i].hidden = false;
        let mut stood = false;
        for (dx, dy) in DIRS4 {
            let (x, y) = (cx - dx, cy - dy);
            if g.map().get(x, y).walkable() && !g.occupied(x, y, Some(i))
                || (g.player.x, g.player.y) == (x, y)
            {
                g.player.teleport(x, y);
                ready(g);
                g.attack_creature(i, dx, dy, false);
                stood = true;
                break;
            }
        }
        assert!(stood, "no room to fight the {:?}", kind);
        // knocked back: follow it
        let (nx, ny) = (g.creatures[i].x, g.creatures[i].y);
        if (nx, ny) != (cx, cy) && g.creatures[i].alive {
            return kill_at(g, i);
        }
    }
    assert!(!g.creatures[i].alive, "the {:?} would not die", kind);
    (cx, cy)
}

fn kill_at(g: &mut Game, i: usize) -> (i32, i32) {
    let mut guard = 0;
    let mut pos = (g.creatures[i].x, g.creatures[i].y);
    while g.creatures[i].alive && guard < 200 {
        guard += 1;
        pos = (g.creatures[i].x, g.creatures[i].y);
        for (dx, dy) in DIRS4 {
            let (x, y) = (pos.0 - dx, pos.1 - dy);
            if g.map().get(x, y).walkable() && !g.occupied(x, y, Some(i))
                || (g.player.x, g.player.y) == (x, y)
            {
                g.player.teleport(x, y);
                ready(g);
                g.attack_creature(i, dx, dy, false);
                break;
            }
        }
    }
    pos
}

/// Pick up everything lying within `r` tiles of a spot.
fn gather(g: &mut Game, at: (i32, i32), r: i32) {
    let cur = g.cur;
    let spots: Vec<(i32, i32)> = g
        .items
        .iter()
        .filter(|i| !i.taken && i.map == cur && (i.x - at.0).abs() <= r && (i.y - at.1).abs() <= r)
        .map(|i| (i.x, i.y))
        .collect();
    for (x, y) in spots {
        if g.items
            .iter()
            .any(|i| !i.taken && i.map == cur && i.x == x && i.y == y)
        {
            walk_onto(g, x, y);
            finish_dialogue(g);
        }
    }
}

fn take_item(g: &mut Game, item: Item, map: MapId) {
    let it = g
        .items
        .iter()
        .find(|i| !i.taken && i.item == item && i.map == map)
        .map(|i| (i.x, i.y))
        .unwrap_or_else(|| panic!("{:?} lies somewhere on {:?}", item, map));
    walk_onto(g, it.0, it.1);
    finish_dialogue(g);
    assert!(g.inv.has(item), "picked up {:?}", item);
}

fn new_game(d: Difficulty) -> Game {
    let mut g = Game::new(d, ColorMode::TrueColor, 1.0);
    g.lang = TEST_LANG.with(|l| l.get());
    g.handle(Action::Confirm);
    assert_eq!(g.mode, Mode::Dialogue);
    finish_dialogue(&mut g);
    assert_eq!(g.mode, Mode::Playing);
    assert_eq!(g.diff, d);
    g
}

fn reach(m: &Map, from: (i32, i32)) -> Vec<bool> {
    world::bfs_reach(m, from)
}

fn ok(m: &Map, r: &[bool], x: i32, y: i32) -> bool {
    m.inb(x, y) && r[(y * m.w + x) as usize]
}

fn near(m: &Map, r: &[bool], x: i32, y: i32) -> bool {
    ok(m, r, x, y) || DIRS4.iter().any(|(dx, dy)| ok(m, r, x + dx, y + dy))
}

// ---------------------------------------------------------------------------
// Playing it through
// ---------------------------------------------------------------------------

/// The first part, from the title to the step into the morning. Returns the
/// game in the open world.
fn play_part_one(d: Difficulty, pearl: bool) -> Game {
    let mut g = new_game(d);
    talk(&mut g, NpcId::Maren);
    assert_eq!(g.quest.stage, stage::SEE_ILSE);
    talk(&mut g, NpcId::Ilse);
    assert_eq!(g.quest.stage, stage::SEEK_HART);
    assert!(g.inv.count(Item::LanternOil) >= 1);
    talk(&mut g, NpcId::Tobin);
    assert!(g.inv.has(Item::GraveIron));
    talk(&mut g, NpcId::Hart);
    assert_eq!(g.quest.stage, stage::SHARDS);
    talk(&mut g, NpcId::Tobin);
    assert!(g.inv.has(Item::BarrowKey));

    // The Barrow.
    bump_toward(&mut g, 8, 66);
    assert!(g.quest.has(Flag::BarrowOpen));
    enter(&mut g, MapId::Barrow);
    let at = kill(&mut g, Kind::BarrowKing);
    assert!(g.quest.has(Flag::KingDead));
    gather(&mut g, at, 6);
    assert_eq!(g.quest.shards_found, 1);
    enter(&mut g, MapId::Over);

    // The Drowned Nave, under the Black Mere.
    enter(&mut g, MapId::Nave);
    let at = kill(&mut g, Kind::MereMother);
    assert!(g.quest.has(Flag::MotherDead));
    gather(&mut g, at, 8);
    assert_eq!(g.quest.shards_found, 2);
    enter(&mut g, MapId::Over);
    assert!(
        g.items
            .iter()
            .any(|i| i.item == Item::MerePearl && !i.taken && (i.x, i.y) == PEARL_ISLE),
        "the pearl washed up on the isle"
    );

    // The Starfall Mine, behind rotten boards.
    for _ in 0..3 {
        bump_toward(&mut g, 130, 5);
    }
    assert!(g.quest.has(Flag::MineOpen));
    enter(&mut g, MapId::Mine);
    let at = kill(&mut g, Kind::Burrower);
    assert!(g.quest.has(Flag::BurrowerDead));
    gather(&mut g, at, 6);
    assert_eq!(g.quest.shards_found, 3);
    assert_eq!(g.quest.stage, stage::TO_SPIRE);
    enter(&mut g, MapId::Over);

    if pearl {
        // The Mere's pearl: Charon, the ferry, the isle.
        talk(&mut g, NpcId::Charon);
        assert_eq!(g.quest.side(Side::Pearl), SideState::Active);
        g.inv.add(Item::GraveCoin, 6);
        talk(&mut g, NpcId::Charon);
        assert_eq!(g.quest.side(Side::Ferry), SideState::Done);
        assert_eq!((g.player.x, g.player.y), g.ferry_isle);
        walk_onto(&mut g, PEARL_ISLE.0, PEARL_ISLE.1);
        finish_dialogue(&mut g);
        assert!(g.inv.has(Item::MerePearl));
        assert_eq!(g.quest.side(Side::Pearl), SideState::Done);
        talk(&mut g, NpcId::Boat);
        assert_eq!((g.player.x, g.player.y), g.ferry_main);
    }

    // The gate, the Spire, Ysh.
    let (gx, gy) = g.gate;
    g.player.teleport(gx, gy + 1);
    ready(&mut g);
    g.handle(Action::Move(0, -1));
    assert!(g.gate_open);
    assert_eq!(g.quest.stage, stage::IN_SPIRE);
    enter(&mut g, MapId::Spire);
    let (bx, by) = g.boss.center;
    let spot = (0..8)
        .map(|r| (bx, by + 7 - r))
        .find(|&(x, y)| g.map().get(x, y).walkable())
        .unwrap();
    g.player.teleport(spot.0, spot.1);
    g.on_enter_tile();
    assert!(g.boss.awake);
    finish_dialogue(&mut g);
    assert_eq!(g.quest.stage, stage::BOSS);
    g.player.fuel = 100.0;
    let spots: Vec<(i32, i32)> = g.braziers.iter().map(|b| (b.x, b.y)).collect();
    for (x, y) in spots {
        g.player.fuel = 100.0;
        bump_toward(&mut g, x, y);
    }
    assert!(g.braziers.iter().all(|b| b.lit));
    for _ in 0..30 {
        g.player.invuln = 10.0;
        g.update(0.05);
    }
    assert!(g.boss.eye > 0.8, "the eye opens");
    beat_ysh(&mut g);
    for _ in 0..400 {
        g.update(0.1);
    }
    assert!(g.ending_t >= ENDING_DONE);
    assert_eq!(g.player.fuel, 0.0, "the lantern goes out");
    g.handle(Action::Confirm);
    // the morning
    assert_eq!(g.cur, MapId::Wild);
    assert_eq!(g.mode, Mode::Dialogue);
    finish_dialogue(&mut g);
    assert_eq!(g.quest.stage, stage::WILD);
    assert_eq!(
        g.inv.has(Item::MerePearl),
        pearl,
        "the pearl survives the dawn"
    );
    g
}

/// The second part, from the end of the drought to the title screen.
fn play_part_two(g: &mut Game, give_pearl: bool) {
    // let the water leave (the real drought is tested elsewhere)
    g.wild_time =
        (crate::survival::LUSH_DAYS + crate::survival::DROUGHT_DAYS) * wild::DAY_LENGTH + 1.0;
    g.player.invuln = 10.0;
    g.update(0.05);
    assert!(g.drought >= 1.0);
    assert_eq!(
        g.mode,
        Mode::Dialogue,
        "part two begins with a word from Nhal"
    );
    finish_dialogue(g);
    assert_eq!(g.quest.stage, stage::THIRST);
    let (sx, sy) = g.spring;
    assert_eq!(g.map().get(sx, sy), Tile::StairsDown);
    walk_onto(g, sx, sy);
    assert_eq!(g.cur, MapId::Deep);
    let (cx, cy) = g.nhal.center;
    let spot = (0..9)
        .map(|r| (cx, cy + 6 - r))
        .find(|&(x, y)| g.map().get(x, y).walkable())
        .unwrap();
    g.player.teleport(spot.0, spot.1);
    g.on_enter_tile();
    assert!(g.nhal.awake);
    finish_dialogue(g);
    assert_eq!(g.quest.stage, stage::DEEP);
    let urns = g.nhal.urns.clone();
    assert_eq!(urns.len(), 4);
    for (x, y) in urns {
        for _ in 0..3 {
            bump_toward(g, x, y);
        }
    }
    assert_eq!(g.nhal.urns_left(), 0);
    let mut guard = 0;
    let mut rebroken = 0;
    let mut dives = 0;
    let mut was_up = false;
    while !g.nhal.dead && guard < 6000 {
        guard += 1;
        g.player.invuln = 10.0;
        g.player.water = 100.0;
        g.player.hp = g.player.max_hp;
        let up = g.nhal.surfaced > 0.0;
        if was_up && !up {
            dives += 1;
        }
        was_up = up;
        if let Some(k) = (0..g.nhal.urns.len()).find(|&k| !g.nhal.broken[k]) {
            // it pulled a river back: break that urn again
            let (x, y) = g.nhal.urns[k];
            bump_toward(g, x, y);
            rebroken += 1;
        } else if g.nhal.rise > 0.8 {
            bump_toward(g, cx, cy + 1);
        } else {
            g.update(0.05);
        }
    }
    assert!(g.nhal.dead, "Nhal falls");
    assert!(g.nhal.phase2, "at half strength Nhal pulls rivers back");
    assert!(rebroken >= 2, "and those urns must be broken again");
    assert!(dives >= 1, "Nhal dives when it is hurt badly");
    assert_eq!(g.mode, Mode::Dialogue);
    let has_choice = g
        .dialogue
        .as_ref()
        .map(|d| !d.script.choices.is_empty())
        .unwrap();
    assert_eq!(
        has_choice,
        g.inv.has(Item::MerePearl),
        "a choice only with the pearl"
    );
    choose(g, if give_pearl { 1 } else { 0 });
    assert_eq!(g.mode, Mode::Healing);
    assert_eq!(g.cur, MapId::Wild);
    for _ in 0..((HEAL_TIME + 4.0) / 0.1) as i32 {
        g.update(0.1);
    }
    assert_eq!(g.mode, Mode::Ending);
    assert!(g.drought <= 0.0, "the water has come home");
    // the land is as green as it was
    let plan = g.dry_plan.as_ref().unwrap();
    let wi = MapId::Wild.idx();
    let differ = (0..plan.orig.len())
        .filter(|&i| plan.orig[i] != g.maps[wi].tiles[i] && plan.orig[i].is_water())
        .count();
    assert!(
        differ < 4,
        "water returned everywhere ({} tiles missing)",
        differ
    );
    for _ in 0..400 {
        g.update(0.1);
    }
    assert!(g.ending_t >= ENDING_DONE);
    let kind = g.ending_kind;
    assert_eq!(kind, if give_pearl { 2 } else { 1 });
    g.handle(Action::Confirm);
    assert_eq!(g.mode, Mode::Title, "the end: no open world afterwards");
}

#[test]
fn the_whole_game_with_the_pearl() {
    let mut g = play_part_one(Difficulty::Medium, true);
    play_part_two(&mut g, true);
}

#[test]
fn the_whole_game_without_the_side_quest_has_no_choice() {
    let mut g = play_part_one(Difficulty::Hard, false);
    play_part_two(&mut g, false);
}

#[test]
fn the_pearl_can_be_kept_and_nhal_struck() {
    let mut g = play_part_one(Difficulty::Easy, true);
    play_part_two(&mut g, false);
}

#[test]
fn the_choice_needs_the_pearl() {
    let s = quest::nhal_final_script(false);
    assert!(s.choices.is_empty());
    assert!(matches!(
        s.effects.last(),
        Some(quest::Effect::NhalEnding(1))
    ));
    let s = quest::nhal_final_script(true);
    assert_eq!(s.choices.len(), 2);
}

// ---------------------------------------------------------------------------
// Side quests
// ---------------------------------------------------------------------------

#[test]
fn every_side_quest_can_be_finished() {
    play_every_side_quest();
}

fn play_every_side_quest() -> Game {
    let mut g = new_game(Difficulty::Medium);
    talk(&mut g, NpcId::Maren);
    talk(&mut g, NpcId::Ilse);
    talk(&mut g, NpcId::Tobin);
    talk(&mut g, NpcId::Hart);

    // The silver locket, then the hairpin.
    talk(&mut g, NpcId::Wren);
    assert_eq!(g.quest.side(Side::Locket), SideState::Active);
    take_item(&mut g, Item::Locket, MapId::Over);
    talk(&mut g, NpcId::Wren);
    assert_eq!(g.quest.side(Side::Locket), SideState::Done);
    assert!(g.inv.has(Item::MothCharm));
    talk(&mut g, NpcId::Wren);
    assert_eq!(g.quest.side(Side::Hairpin), SideState::Active);

    // Maren's starglass, from the watchtower.
    talk(&mut g, NpcId::Maren);
    assert_eq!(g.quest.side(Side::Starglass), SideState::Active);
    take_item(&mut g, Item::Starglass, MapId::Over);
    talk(&mut g, NpcId::Maren);
    assert_eq!(g.quest.side(Side::Starglass), SideState::Done);
    assert!(g.quest.has(Flag::MarkersRevealed));

    // Six nightcaps for Hester (they grow in the wood; pick six).
    talk(&mut g, NpcId::Hester);
    let caps: Vec<(i32, i32)> = {
        let m = g.map();
        let r = reach(m, (g.player.x, g.player.y));
        let mut v = Vec::new();
        for y in 0..m.h {
            for x in 0..m.w {
                if m.get(x, y) == Tile::Mushroom && ok(m, &r, x, y) {
                    v.push((x, y));
                }
            }
        }
        v
    };
    assert!(
        caps.len() >= 6,
        "enough nightcaps grow in Duskwood ({})",
        caps.len()
    );
    for &(x, y) in caps.iter().take(6) {
        walk_onto(&mut g, x, y);
    }
    let hp = g.player.max_hp;
    talk(&mut g, NpcId::Hester);
    assert_eq!(g.quest.side(Side::Nightcaps), SideState::Done);
    assert_eq!(g.player.max_hp, hp + 2);

    // Bram's axe, from the Antlered Man.
    talk(&mut g, NpcId::Bram);
    assert_eq!(g.quest.side(Side::Axe), SideState::Active);
    let at = kill(&mut g, Kind::Antlered);
    gather(&mut g, at, 3);
    assert!(g.inv.has(Item::BramsAxe));
    talk(&mut g, NpcId::Bram);
    assert_eq!(g.quest.side(Side::Axe), SideState::Done);
    assert!(g.inv.has(Item::HuntingBow) && g.inv.has(Item::WoodsmanFlask));

    // The pilgrim's pages: one in the Blight, one in the Mine, one in the Spire.
    talk(&mut g, NpcId::Pilgrim);
    assert_eq!(g.quest.side(Side::Pages), SideState::Active);
    take_item(&mut g, Item::JournalPage, MapId::Over);

    // Tobin's ledger lies in the Barrow; the shovel digs up grave coins.
    talk(&mut g, NpcId::Tobin);
    bump_toward(&mut g, 8, 66);
    enter(&mut g, MapId::Barrow);
    take_item(&mut g, Item::TobinsLedger, MapId::Barrow);
    enter(&mut g, MapId::Over);
    talk(&mut g, NpcId::Tobin);
    assert_eq!(g.quest.side(Side::Ledger), SideState::Done);
    assert!(g.inv.has(Item::Shovel));
    let digs: Vec<(i32, i32)> = g
        .digs
        .iter()
        .filter(|d| d.map == MapId::Over)
        .map(|d| (d.x, d.y))
        .collect();
    for (x, y) in digs {
        bump_toward(&mut g, x, y);
    }
    assert!(g.digs.iter().all(|d| d.dug));

    // The bell's clapper, down in the Drowned Nave.
    talk(&mut g, NpcId::Ilse);
    assert_eq!(g.quest.side(Side::Bell), SideState::Active);
    enter(&mut g, MapId::Nave);
    take_item(&mut g, Item::BellClapper, MapId::Nave);
    enter(&mut g, MapId::Over);
    talk(&mut g, NpcId::Ilse);
    assert_eq!(g.quest.side(Side::Bell), SideState::Done);
    assert!(g
        .shrines
        .iter()
        .filter(|s| s.map == MapId::Over && !s.mimic)
        .all(|s| s.lit));

    // Star iron for Garrick, and the hairpin, in the mine.
    talk(&mut g, NpcId::Garrick);
    assert!(g.inv.has(Item::RustyPick));
    for _ in 0..3 {
        bump_toward(&mut g, 130, 5);
    }
    enter(&mut g, MapId::Mine);
    let veins: Vec<(i32, i32)> = {
        let m = g.map();
        let mut v = Vec::new();
        for y in 0..m.h {
            for x in 0..m.w {
                if m.get(x, y) == Tile::OreVein {
                    v.push((x, y));
                }
            }
        }
        v
    };
    assert!(veins.len() >= 3, "at least three veins ({})", veins.len());
    for &(x, y) in veins.iter().take(3) {
        for _ in 0..2 {
            bump_toward(&mut g, x, y);
        }
    }
    assert!(g.inv.count(Item::StarIron) >= 3);
    take_item(&mut g, Item::SilverHairpin, MapId::Mine);
    take_item(&mut g, Item::JournalPage, MapId::Mine);
    enter(&mut g, MapId::Over);
    talk(&mut g, NpcId::Garrick);
    assert_eq!(g.quest.side(Side::StarIron), SideState::Done);
    assert!(g.inv.has(Item::StarforgedBlade));
    assert_eq!(g.wielded, Weapon::Starforged, "the best blade is taken up");
    talk(&mut g, NpcId::Wren);
    assert_eq!(g.quest.side(Side::Hairpin), SideState::Done);
    assert!(
        g.inv.has(Item::SilverKnife),
        "Wren gives her mother's knife"
    );
    assert_eq!(g.wielded, Weapon::Starforged, "a lesser blade is stowed");
    g.cycle_weapon();
    assert_ne!(g.weapon(), Weapon::Starforged, "X switches weapons");

    // The third page lies in the Spire.
    g.gate_open = true;
    let (gx, gy) = g.gate;
    g.maps[0].set(gx, gy, Tile::SpireOpen);
    enter(&mut g, MapId::Spire);
    take_item(&mut g, Item::JournalPage, MapId::Spire);
    enter(&mut g, MapId::Over);
    talk(&mut g, NpcId::Pilgrim);
    assert_eq!(g.quest.side(Side::Pages), SideState::Done);
    assert!(g.inv.has(Item::PilgrimCompass));
    assert!(g.compass().is_some());

    // The ferry: coins from the dead and from the earth.
    talk(&mut g, NpcId::Charon);
    let have = g.inv.count(Item::GraveCoin);
    if have < 6 {
        // the rest lie in the Barrow and the Nave
        for map in [MapId::Barrow, MapId::Nave] {
            if g.inv.count(Item::GraveCoin) >= 6 {
                break;
            }
            let entry = if map == MapId::Barrow {
                MapId::Barrow
            } else {
                MapId::Nave
            };
            enter(&mut g, entry);
            while g.inv.count(Item::GraveCoin) < 6
                && g.items
                    .iter()
                    .any(|i| !i.taken && i.map == map && i.item == Item::GraveCoin)
            {
                take_item(&mut g, Item::GraveCoin, map);
            }
            enter(&mut g, MapId::Over);
        }
    }
    assert!(
        g.inv.count(Item::GraveCoin) >= 6,
        "six coins can be found ({})",
        g.inv.count(Item::GraveCoin)
    );
    talk(&mut g, NpcId::Charon);
    assert_eq!(g.quest.side(Side::Ferry), SideState::Done);
    assert!(g.inv.has(Item::CharonsOar), "Charon gives his old oar");
    take_item(&mut g, Item::MoonGlass, MapId::Over);
    take_item(&mut g, Item::WoodenDuck, MapId::Over);
    assert!(g.quest.eggs.contains(&Egg::WoodenDuck));
    talk(&mut g, NpcId::Boat);

    // The Mere's pearl needs the Mother of the Mere dead.
    enter(&mut g, MapId::Nave);
    let at = kill(&mut g, Kind::MereMother);
    gather(&mut g, at, 8);
    enter(&mut g, MapId::Over);
    talk(&mut g, NpcId::Charon);
    assert_eq!(g.quest.side(Side::Pearl), SideState::Active);
    assert_eq!(
        (g.player.x, g.player.y),
        g.ferry_isle,
        "paid once, the ferry is free"
    );
    walk_onto(&mut g, PEARL_ISLE.0, PEARL_ISLE.1);
    assert_eq!(g.quest.side(Side::Pearl), SideState::Done);
    assert_eq!(
        g.quest.sides_done(),
        Side::ALL.len(),
        "all eleven side quests"
    );
    g
}

#[test]
fn the_secrets_can_be_found() {
    find_the_secrets();
}

fn find_the_secrets() -> Game {
    let mut g = new_game(Difficulty::Medium);
    // the save grave, the well, soot, the end of the world, the clock stone
    let (sx, sy) = g.save_grave;
    bump_toward(&mut g, sx, sy);
    assert!(g.quest.eggs.contains(&Egg::SaveGrave));
    for _ in 0..10 {
        bump_toward(&mut g, 26, 48);
    }
    assert!(g.quest.eggs.contains(&Egg::WellVoice));
    for _ in 0..3 {
        talk(&mut g, NpcId::Soot);
    }
    assert!(g.quest.eggs.contains(&Egg::SootGift));
    let (wx, wy) = g.worlds_end;
    walk_onto(&mut g, wx, wy);
    assert!(g.quest.eggs.contains(&Egg::WorldsEnd));
    let (cx, cy) = g.clock_stone;
    bump_toward(&mut g, cx, cy);
    finish_dialogue(&mut g);
    assert!(g.quest.eggs.contains(&Egg::ClockStone));
    // the scarecrow sees you when the lantern is out
    g.player.fuel = 0.0;
    talk(&mut g, NpcId::Scarecrow);
    assert!(g.quest.eggs.contains(&Egg::Scarecrow));
    // the moon lantern code on the title screen
    let mut t = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    for a in [
        Action::Move(0, -1),
        Action::Move(0, -1),
        Action::Move(0, 1),
        Action::Move(0, 1),
        Action::Move(-1, 0),
        Action::Move(1, 0),
        Action::Move(-1, 0),
        Action::Move(1, 0),
    ] {
        t.handle(a);
    }
    assert!(t.moon_lantern);
    t.handle(Action::Confirm);
    assert!(t.quest.eggs.contains(&Egg::MoonCode));
    assert_eq!(
        t.diff,
        Difficulty::Medium,
        "the code leaves the difficulty where it was"
    );
    g
}

// ---------------------------------------------------------------------------
// The world
// ---------------------------------------------------------------------------

#[test]
fn everything_in_the_story_world_is_reachable() {
    let g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    let over = &g.maps[MapId::Over.idx()];
    let r = reach(over, (g.player.x, g.player.y));
    let isle = |x: i32, y: i32| (99..110).contains(&x) && (76..87).contains(&y);
    for n in g
        .npcs
        .iter()
        .filter(|n| n.map == MapId::Over && !isle(n.x, n.y))
    {
        assert!(ok(over, &r, n.x, n.y), "{:?} unreachable", n.id);
    }
    for it in g
        .items
        .iter()
        .filter(|i| i.map == MapId::Over && !isle(i.x, i.y))
    {
        assert!(ok(over, &r, it.x, it.y), "{:?} unreachable", it.item);
    }
    for s in g.shrines.iter().filter(|s| s.map == MapId::Over) {
        assert!(near(over, &r, s.x, s.y), "{} unreachable", s.name);
    }
    for d in g.digs.iter() {
        assert!(near(over, &r, d.x, d.y), "dig spot unreachable");
    }
    for p in g.portals.iter().filter(|p| p.from == MapId::Over) {
        assert!(
            near(over, &r, p.fx, p.fy),
            "way into {:?} unreachable",
            p.to
        );
    }
    assert!(ok(over, &r, g.gate.0, g.gate.1 + 1));
    assert!(near(over, &r, g.clock_stone.0, g.clock_stone.1));
    assert!(near(over, &r, g.save_grave.0, g.save_grave.1));
    assert!(ok(over, &r, g.worlds_end.0, g.worlds_end.1));
    assert!(ok(over, &r, g.ferry_main.0, g.ferry_main.1));
    // the isle, from the ferry
    let ri = reach(over, g.ferry_isle);
    assert!(
        ok(over, &ri, PEARL_ISLE.0, PEARL_ISLE.1),
        "the pearl's beach"
    );
    for it in g
        .items
        .iter()
        .filter(|i| i.map == MapId::Over && isle(i.x, i.y))
    {
        assert!(
            ok(over, &ri, it.x, it.y),
            "{:?} on the isle unreachable",
            it.item
        );
    }
    assert!(
        !ok(over, &r, PEARL_ISLE.0, PEARL_ISLE.1),
        "the isle needs the ferry"
    );

    for map in [MapId::Barrow, MapId::Nave, MapId::Mine, MapId::Spire] {
        // with every cracked wall broken
        let mut open = g.maps[map.idx()].clone();
        for t in open.tiles.iter_mut() {
            if *t == Tile::CrackedWall {
                *t = Tile::CryptFloor;
            }
        }
        let m = &open;
        let entry = g
            .portals
            .iter()
            .find(|p| p.to == map)
            .map(|p| (p.tx, p.ty))
            .unwrap();
        let r = reach(m, entry);
        let exit = g
            .portals
            .iter()
            .find(|p| p.from == map)
            .map(|p| (p.fx, p.fy))
            .unwrap();
        assert!(near(m, &r, exit.0, exit.1), "{:?} exit", map);
        for it in g.items.iter().filter(|i| i.map == map) {
            assert!(
                ok(m, &r, it.x, it.y),
                "{:?} in {:?} unreachable",
                it.item,
                map
            );
        }
        for c in g
            .creatures
            .iter()
            .filter(|c| c.map == map && !c.kind.swims())
        {
            assert!(ok(m, &r, c.x, c.y), "{:?} in {:?} unreachable", c.kind, map);
        }
        for s in g.shrines.iter().filter(|s| s.map == map) {
            assert!(near(m, &r, s.x, s.y), "{} unreachable", s.name);
        }
        for l in g.lore.iter().filter(|l| l.map == map) {
            assert!(near(m, &r, l.x, l.y), "lore in {:?} unreachable", map);
        }
        for y in 0..m.h {
            for x in 0..m.w {
                if matches!(m.get(x, y), Tile::OreVein | Tile::CrackedWall) {
                    assert!(
                        near(m, &r, x, y),
                        "{:?} at {:?} unreachable",
                        m.get(x, y),
                        (x, y)
                    );
                }
            }
        }
    }
    let spire = &g.maps[MapId::Spire.idx()];
    let entry = g
        .portals
        .iter()
        .find(|p| p.to == MapId::Spire)
        .map(|p| (p.tx, p.ty))
        .unwrap();
    let r = reach(spire, entry);
    for b in g.braziers.iter() {
        assert!(near(spire, &r, b.x, b.y), "brazier unreachable");
    }
    let (bx, by) = g.boss.center;
    assert!(ok(spire, &r, bx, by + 2), "the pit can be reached");
}

#[test]
fn the_story_world_is_the_same_every_time() {
    let a = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    let b = Game::new(Difficulty::Insane, ColorMode::Ansi256, 1.0);
    for id in MapId::ALL {
        assert!(
            a.maps[id.idx()].tiles == b.maps[id.idx()].tiles,
            "{:?} differs",
            id
        );
    }
}

#[test]
fn open_worlds_are_sound_for_many_seeds() {
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    let mut stats = Vec::new();
    for k in 0..16u64 {
        let seed = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(k + 1) ^ (k << 40);
        g.enter_wild_seeded(seed);
        let m = g.maps[MapId::Wild.idx()].clone();
        let start = (g.player.x, g.player.y);
        let r = reach(&m, start);
        let mut sun = 0;
        for it in g.items.iter().filter(|i| i.map == MapId::Wild) {
            if it.item == Item::Sunstone {
                sun += 1;
            }
            assert!(
                ok(&m, &r, it.x, it.y),
                "seed {:x}: {:?} unreachable",
                seed,
                it.item
            );
        }
        assert_eq!(sun, 5, "seed {:x}: five sunstones", seed);
        let (dx, dy) = g.temple_door;
        assert!(ok(&m, &r, dx, dy + 1), "seed {:x}: temple door", seed);
        assert!(
            ok(&m, &r, g.spring_land.0, g.spring_land.1),
            "seed {:x}: spring shore",
            seed
        );
        for s in g.shrines.iter().filter(|s| s.map == MapId::Wild) {
            assert!(near(&m, &r, s.x, s.y), "seed {:x}: shrine", seed);
        }
        // the temple, opened
        let mut t = m.clone();
        t.set(dx, dy, Tile::TempleFloor);
        let rt = reach(&t, start);
        assert!(
            near(&t, &rt, g.altar.0, g.altar.1),
            "seed {:x}: altar",
            seed
        );
        // at the height of the drought
        g.set_drought(1.0);
        let d = g.maps[MapId::Wild.idx()].clone();
        let rd = reach(&d, start);
        assert!(
            ok(&d, &rd, g.spring.0, g.spring.1),
            "seed {:x}: the spring can be walked to when dry",
            seed
        );
        assert!(!g.pools.is_empty(), "seed {:x}: some water stays", seed);
        for &(px, py) in g.pools.iter() {
            assert_eq!(d.get(px, py), Tile::Lake, "seed {:x}: pool dried", seed);
            let shore = (-2..=2i32).any(|dy| {
                (-2..=2i32).any(|dx| dx.abs() + dy.abs() <= 2 && ok(&d, &rd, px + dx, py + dy))
            });
            assert!(shore, "seed {:x}: pool at {:?} unreachable", seed, (px, py));
        }
        for c in g.chests.iter().filter(|c| c.map == MapId::Wild) {
            assert!(near(&d, &rd, c.x, c.y), "seed {:x}: chest", seed);
        }
        for l in g.lore.iter().filter(|l| l.map == MapId::Wild) {
            assert!(near(&d, &rd, l.x, l.y), "seed {:x}: lore stone", seed);
        }
        let water = |m: &Map| {
            m.tiles
                .iter()
                .filter(|t| matches!(t, Tile::Lake | Tile::Ford))
                .count()
        };
        stats.push((water(&m), water(&d), g.pools.len()));
        // and the water comes back
        g.set_drought(0.0);
        assert!(
            g.maps[MapId::Wild.idx()].tiles == m.tiles,
            "seed {:x}: the drought undoes itself",
            seed
        );
        // part two can begin and its dungeon is sound
        g.set_drought(1.0);
        g.quest.stage = stage::WILD;
        g.begin_part_two();
        let deep = &g.maps[MapId::Deep.idx()];
        let entry = g
            .portals
            .iter()
            .find(|p| p.to == MapId::Deep)
            .map(|p| (p.tx, p.ty))
            .unwrap();
        let rr = reach(deep, entry);
        for &(ux, uy) in g.nhal.urns.iter() {
            assert!(near(deep, &rr, ux, uy), "seed {:x}: urn", seed);
        }
        let (cx, cy) = g.nhal.center;
        assert!(ok(deep, &rr, cx, cy + 2), "seed {:x}: Nhal's pool", seed);
        for c in g.creatures.iter().filter(|c| c.map == MapId::Deep) {
            assert!(ok(deep, &rr, c.x, c.y), "seed {:x}: husk", seed);
        }
        g.dialogue = None;
        g.mode = Mode::Playing;
    }
    println!("lake tiles before / after the drought / pools: {:?}", stats);
}

#[test]
fn the_drought_runs_its_course_in_real_time() {
    let mut g = new_game(Difficulty::Medium);
    g.enter_wild_seeded(0xBEEF_F00D);
    finish_dialogue(&mut g);
    let total = (crate::survival::LUSH_DAYS + crate::survival::DROUGHT_DAYS) * wild::DAY_LENGTH;
    let mut t = 0.0;
    let mut said = 0;
    let mut fished = false;
    while g.quest.stage == stage::WILD && t < total + 30.0 {
        g.player.invuln = 10.0;
        g.player.hp = g.player.max_hp;
        g.player.food = 100.0;
        g.player.water = 100.0;
        g.player.fuel = 100.0;
        if g.mode == Mode::Dialogue {
            finish_dialogue(&mut g);
        }
        g.mode = Mode::Playing;
        g.update(0.1);
        t += 0.1;
        said = said.max(g.drought_said);
        if !fished && g.drought > 0.3 {
            fished = true;
            assert!(
                g.creatures
                    .iter()
                    .filter(|c| c.map == MapId::Wild && c.alive)
                    .count()
                    > 0
            );
        }
        if g.mode == Mode::GameOver {
            panic!("died while invulnerable: {}", g.cause);
        }
    }
    assert!(
        g.quest.stage == stage::WILD || g.mode == Mode::Dialogue || g.quest.stage == stage::THIRST
    );
    assert!(g.drought >= 1.0, "the drought completed ({:.2})", g.drought);
    assert_eq!(
        said,
        quest::DROUGHT_LINES.len(),
        "the vale reported every stage of it"
    );
    assert!(g.stats.days >= 5, "days passed: {}", g.stats.days);
    println!("part two began after {:.0} s ({} days)", t, g.stats.days);
}

#[test]
fn death_is_final() {
    let mut g = new_game(Difficulty::Insane);
    assert_eq!(g.player.max_hp, 6);
    g.quest.stage = stage::SHARDS;
    g.play_time = 999.0;
    g.player.fuel = 0.0;
    let hp = g.player.hp;
    for _ in 0..200 {
        g.update(0.05);
    }
    assert!(g.player.hp < hp, "the dark bites");
    g.player.hp = 0;
    g.update(0.05);
    assert_eq!(g.mode, Mode::GameOver);
    g.dead_t = 2.0;
    g.handle(Action::Confirm);
    assert_eq!(g.mode, Mode::Title, "no respawn: back to the title");
    assert_eq!(g.quest.stage, stage::START);
    assert_eq!(g.play_time, 0.0);
    assert_eq!(g.diff, Difficulty::Insane, "the difficulty is remembered");
}

#[test]
fn difficulty_matters() {
    let e = Game::new(Difficulty::Easy, ColorMode::TrueColor, 1.0);
    let i = Game::new(Difficulty::Insane, ColorMode::TrueColor, 1.0);
    assert!(e.player.max_hp > i.player.max_hp);
    assert!(e.dp.fuel_drain < i.dp.fuel_drain);
    let count = |g: &Game| g.creatures.iter().filter(|c| !c.kind.is_boss()).count();
    assert!(count(&e) < count(&i), "{} vs {}", count(&e), count(&i));
    let king = |g: &Game| {
        g.creatures
            .iter()
            .find(|c| c.kind == Kind::BarrowKing)
            .unwrap()
            .hp
    };
    assert!(king(&e) < king(&i));
    assert!(e.boss.max_hp < i.boss.max_hp);
    // the title screen picks it
    let mut t = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    t.handle(Action::Move(1, 0));
    t.handle(Action::Move(1, 0));
    t.handle(Action::Confirm);
    assert_eq!(t.diff, Difficulty::Insane);
}

#[test]
fn survival_basics_work() {
    let mut g = new_game(Difficulty::Medium);
    g.enter_wild_seeded(0x5EED);
    finish_dialogue(&mut g);
    assert!(g.inv.has(Item::HuntingBow));
    // the camp: rod, tinderbox, food, a waterskin
    take_item(&mut g, Item::Waterskin, MapId::Wild);
    take_item(&mut g, Item::Tinderbox, MapId::Wild);
    take_item(&mut g, Item::FishingRod, MapId::Wild);
    take_item(&mut g, Item::CookedMeat, MapId::Wild);
    g.player.water = 20.0;
    g.handle(Action::Drink);
    assert!(g.player.water > 50.0);
    assert_eq!(g.skin_sips, 2);
    g.player.food = 10.0;
    g.handle(Action::Eat);
    assert!(g.player.food > 40.0);
    // a fire in front of you
    let (px, py) = (g.player.x, g.player.y);
    let spot = DIRS4
        .iter()
        .find(|(dx, dy)| {
            matches!(
                g.map().get(px + dx, py + dy),
                Tile::Meadow | Tile::Flowers | Tile::ForestFloor
            )
        })
        .copied();
    if let Some((dx, dy)) = spot {
        g.player.facing = Dir::from_delta(dx, dy);
        g.handle(Action::Build);
        assert_eq!(g.map().get(px + dx, py + dy), Tile::Campfire);
        g.inv.add(Item::RawMeat, 2);
        g.handle(Action::Confirm);
        assert_eq!(g.inv.count(Item::RawMeat), 0);
        assert!(g.inv.count(Item::CookedMeat) >= 2);
    }
    // drinking at a lake refills you and the skin
    g.player.water = 5.0;
    g.skin_sips = 0;
    let lake = {
        let m = g.map();
        let mut best = None;
        'f: for y in 1..m.h - 1 {
            for x in 1..m.w - 1 {
                if m.get(x, y) == Tile::Lake
                    && DIRS4
                        .iter()
                        .any(|(dx, dy)| m.get(x + dx, y + dy).walkable())
                {
                    best = Some((x, y));
                    break 'f;
                }
            }
        }
        best.expect("a lake")
    };
    bump_toward(&mut g, lake.0, lake.1);
    assert_eq!(g.player.water, 100.0);
    assert_eq!(g.skin_sips, 3);
    // an arrow flies and lands
    g.handle(Action::Fire);
    assert_eq!(g.arrows.len(), 1);
    for _ in 0..40 {
        g.update(0.05);
    }
    assert!(g.arrows.is_empty());
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

pub const SCENES: [&str; 64] = [
    "title",
    "help",
    "dialogue",
    "forest",
    "lowfuel",
    "glade",
    "mere",
    "isle",
    "hills",
    "tower",
    "blight",
    "gate",
    "barrow",
    "nave",
    "mine",
    "spire",
    "king",
    "mother",
    "burrower",
    "boss",
    "bossopen",
    "inventory",
    "journal",
    "map",
    "dead",
    "ending",
    "ending2",
    "wild",
    "wildnight",
    "wilddusk",
    "temple",
    "drought",
    "drought2",
    "thirst",
    "deep",
    "nhal",
    "nhalopen",
    "choice",
    "healing",
    "ending3",
    "ysh2",
    "fx_fight",
    "fx_flare",
    "fx_dodge",
    "fx_wild",
    "moths",
    "lowfold",
    "lakebell",
    "camp",
    "chapel",
    "circle",
    "wtower",
    "table",
    "meadow",
    "refuge",
    "heath",
    "heathnight",
    "fen",
    "fennight",
    "fendry",
    "journal2",
    "journal3",
    "paused",
    "quitting",
];

#[test]
fn rendering_every_scene_does_not_panic() {
    use crate::render::Renderer;
    use crate::term::Screen;
    let scenes = SCENES;
    for (cols, rows) in [(100, 28), (80, 24), (61, 17), (40, 10), (200, 60)] {
        for s in scenes {
            let mut g = Game::new(Difficulty::Medium, ColorMode::Ansi256, 1.0);
            g.debug_scene(s);
            let mut scr = Screen::new(cols, rows, ColorMode::Ansi256);
            let mut r = Renderer::new();
            for _ in 0..3 {
                g.update(1.0 / 30.0);
                r.draw(&g, &mut scr);
                g.apply_seen(&r.seen);
                let mut sink: Vec<u8> = Vec::new();
                scr.present(&mut sink).unwrap();
                // nothing but the letters of the four languages and the half
                // block ever reaches the terminal
                let text = String::from_utf8(sink).unwrap();
                assert!(
                    text.chars()
                        .all(|c| c.is_ascii() || crate::term::printable(c)),
                    "scene {} wrote a character the vale cannot write",
                    s
                );
            }
        }
    }
}

#[test]
fn the_english_texts_are_ascii_and_in_the_catalog() {
    let g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    let ctx = quest::Ctx {
        q: &g.quest,
        inv: &g.inv,
        lantern_out: false,
        oil_gift: 2,
        soot_pets: 0,
        skin: 2,
        fawn_at: 0,
    };
    let mut texts: Vec<String> = Vec::new();
    for id in [
        NpcId::Maren,
        NpcId::Ilse,
        NpcId::Tobin,
        NpcId::Wren,
        NpcId::Hart,
        NpcId::Pilgrim,
        NpcId::Hester,
        NpcId::Garrick,
        NpcId::Bram,
        NpcId::Charon,
        NpcId::Boat,
        NpcId::Soot,
        NpcId::Scarecrow,
        NpcId::Fawn,
        NpcId::LastShade,
    ] {
        let s = quest::npc_script(id, &ctx);
        texts.extend(s.pages);
        texts.push(id.name().to_string());
    }
    for s in [
        quest::intro_script("MEDIUM"),
        quest::ysh_intro_script(),
        quest::dawn_script(7),
        quest::thirst_script(),
        quest::nhal_wake_script(),
        quest::nhal_final_script(true),
    ] {
        texts.extend(s.pages);
        texts.extend(s.choices.into_iter().map(|c| c.label));
    }
    texts.extend(quest::WILD_LORE.iter().map(|s| s.to_string()));
    texts.extend(quest::SUNKEN_LORE.iter().map(|s| s.to_string()));
    texts.extend(quest::NHAL_SLAIN_LINES.iter().map(|s| s.to_string()));
    texts.extend(quest::NHAL_PEARL_LINES.iter().map(|s| s.to_string()));
    texts.extend(quest::PAGE_TEXTS.iter().map(|s| s.to_string()));
    // the pale fawn at every place it goes, with and without water to give
    for fawn_at in 0..4 {
        for skin in [0, 2] {
            let c = quest::Ctx {
                q: &g.quest,
                inv: &g.inv,
                lantern_out: false,
                oil_gift: 2,
                soot_pets: 0,
                skin,
                fawn_at,
            };
            let s = quest::npc_script(NpcId::Fawn, &c);
            texts.extend(s.pages);
            texts.extend(s.choices.into_iter().map(|c| c.label));
        }
    }
    // the handmade places of the open world
    for t in [
        quest::LOWFOLD_SIGN,
        quest::LOWFOLD_LEDGER,
        quest::LOWFOLD_WELL,
        quest::LOWFOLD_ENTER,
        quest::LOWFOLD_BELL,
        quest::LOWFOLD_BELL_ANSWER,
        quest::BELL_UNDER_LAKE,
        quest::EDRIK_DIARY,
        quest::CHAPEL_DAY,
        quest::CHAPEL_AGAIN,
        quest::CIRCLE_STONE,
        quest::CIRCLE_IDLE,
        quest::TOWER_STEP,
        quest::TOWER_GREEN,
        quest::TOWER_DRY,
        quest::TABLE_AGAIN,
        quest::STEPS_LORE,
        quest::REFUGE_LINE,
        quest::FAWN_LOST,
        quest::ENDING_LOWFOLD,
        quest::ENDING_FAWN,
        quest::ENDING_FAWN_LOST,
    ] {
        texts.push(t.to_string());
    }
    texts.extend(quest::LOWFOLD_EPITAPHS.iter().map(|s| s.to_string()));
    texts.extend(quest::CHAPEL_NIGHT.iter().map(|s| s.to_string()));
    texts.extend(quest::CIRCLE_DAWN.iter().map(|s| s.to_string()));
    texts.extend(quest::TABLE_LINES.iter().map(|s| s.to_string()));
    texts.extend(quest::DROUGHT_LINES.iter().map(|s| s.1.to_string()));
    for k in [
        crate::sites::SiteKind::Lowfold,
        crate::sites::SiteKind::Camp,
        crate::sites::SiteKind::Chapel,
        crate::sites::SiteKind::Circle,
        crate::sites::SiteKind::Tower,
        crate::sites::SiteKind::Table,
        crate::sites::SiteKind::Steps,
        crate::sites::SiteKind::Meadow,
        crate::sites::SiteKind::Refuge,
    ] {
        texts.push(k.name().to_string());
    }
    for e in Egg::ALL {
        texts.push(e.name().to_string());
    }
    for t in texts {
        assert!(t.is_ascii(), "not ASCII: {}", t);
        for page in t.split('|') {
            assert!(lang::known(page), "not in lang/en.txt: {}", page);
        }
    }
}

/// The shortest walk through the main story, in steps (for the playtime
/// estimate in the README). Real play adds fights, reading, getting lost,
/// shrines, side quests and the dark.
#[test]
fn main_route_length() {
    fn bfs(m: &Map, a: (i32, i32), b: (i32, i32)) -> i32 {
        let mut d = vec![-1; (m.w * m.h) as usize];
        let mut q = std::collections::VecDeque::new();
        d[(a.1 * m.w + a.0) as usize] = 0;
        q.push_back(a);
        while let Some((x, y)) = q.pop_front() {
            let cd = d[(y * m.w + x) as usize];
            for (dx, dy) in DIRS4 {
                let (nx, ny) = (x + dx, y + dy);
                if (nx - b.0).abs() + (ny - b.1).abs() == 0 {
                    return cd + 1;
                }
                if !m.inb(nx, ny) || !m.get(nx, ny).walkable() || d[(ny * m.w + nx) as usize] >= 0 {
                    continue;
                }
                d[(ny * m.w + nx) as usize] = cd + 1;
                q.push_back((nx, ny));
            }
        }
        -1
    }
    let g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    let over = &g.maps[0];
    let npc = |id| npc_pos(&g, id);
    let door = |m: MapId| {
        g.portals
            .iter()
            .find(|p| p.from == MapId::Over && p.to == m)
            .map(|p| (p.fx, p.fy))
            .unwrap()
    };
    let route = [
        (g.player.x, g.player.y),
        npc(NpcId::Maren),
        npc(NpcId::Ilse),
        npc(NpcId::Tobin),
        npc(NpcId::Hart),
        npc(NpcId::Tobin),
        door(MapId::Barrow),
        door(MapId::Nave),
        door(MapId::Mine),
        g.gate,
    ];
    let mut total = 0;
    for w in route.windows(2) {
        let d = bfs(over, w[0], w[1]);
        assert!(d > 0, "{:?} -> {:?}", w[0], w[1]);
        total += d;
    }
    let mut dungeons = 0;
    for m in [MapId::Barrow, MapId::Nave, MapId::Mine, MapId::Spire] {
        let map = &g.maps[m.idx()];
        let entry = g
            .portals
            .iter()
            .find(|p| p.to == m)
            .map(|p| (p.tx, p.ty))
            .unwrap();
        let goal = if m == MapId::Spire {
            g.boss.center
        } else {
            g.creatures
                .iter()
                .find(|c| c.map == m && c.kind.is_boss())
                .map(|c| (c.x, c.y))
                .unwrap()
        };
        let d = bfs(map, entry, goal).max(0);
        dungeons += if m == MapId::Spire { d } else { 2 * d };
    }
    let steps = total + dungeons;
    println!(
        "overworld route {} steps, dungeons {} steps, total {} steps = {:.1} min of pure walking",
        total,
        dungeons,
        steps,
        steps as f32 * MOVE_TIME / 60.0
    );
    assert!(steps > 600);
}

// ---------------------------------------------------------------------------
// Fighting
// ---------------------------------------------------------------------------

/// A quiet spot in the village with nothing else alive on the map.
fn arena(d: Difficulty) -> Game {
    let mut g = new_game(d);
    g.creatures.clear();
    g.marks.clear();
    let (x, y) = (g.player.x, g.player.y);
    // the start is on open ground with room on every side
    for (dx, dy) in [
        (0, 0),
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (2, 0),
        (-2, 0),
        (0, 2),
        (0, -2),
    ] {
        assert!(
            g.map().get(x + dx, y + dy).walkable(),
            "room to fight at the start"
        );
    }
    g.npcs.retain(|n| (n.x - x).abs() + (n.y - y).abs() > 6);
    g
}

fn put(g: &mut Game, kind: Kind, x: i32, y: i32) -> usize {
    let seed = 1000 + g.creatures.len() as u32 * 77;
    let mut c = Creature::new(kind, g.cur, x, y, seed, 1.0);
    c.alert = true;
    c.angry = true;
    g.creatures.push(c);
    g.creatures.len() - 1
}

#[test]
fn side_quest_weapons_beat_the_grave_iron() {
    let iron = Weapon::GraveIron;
    let dps = |w: Weapon, k: Kind| Game::weapon_vs(w, k) as f32 / w.cooldown();
    for w in [Weapon::SilverKnife, Weapon::Oar, Weapon::Starforged] {
        assert!(w.rank() > iron.rank());
        // against flesh and the restless dead, each beats the plain blade
        for k in [Kind::Wolf, Kind::Hollowed, Kind::Wight, Kind::Bear] {
            assert!(
                dps(w, k) >= dps(iron, k) - 1e-3,
                "{:?} against a {:?}",
                w,
                k
            );
        }
    }
    // each has its own nature
    assert!(Game::weapon_vs(Weapon::SilverKnife, Kind::Wight) > Game::weapon_vs(iron, Kind::Wight));
    assert!(Weapon::SilverKnife.cooldown() < iron.cooldown());
    assert!(Game::weapon_vs(Weapon::SilverKnife, Kind::Shade) < Game::weapon_vs(iron, Kind::Shade));
    assert!(Weapon::Oar.knockback() > iron.knockback());
    assert!(Game::weapon_vs(Weapon::Starforged, Kind::Shade) > Game::weapon_vs(iron, Kind::Shade));
    // and nothing made of iron touches the shadow of Ysh
    for w in Weapon::ALL {
        assert_eq!(Game::weapon_vs(w, Kind::Echo), 0);
    }
}

#[test]
fn the_oar_sweeps_three_tiles() {
    let mut g = arena(Difficulty::Medium);
    g.inv.add(Item::CharonsOar, 1);
    g.offer_weapon(Item::CharonsOar);
    assert_eq!(g.weapon(), Weapon::Oar);
    let (x, y) = (g.player.x, g.player.y);
    let a = put(&mut g, Kind::Wolf, x + 1, y - 1);
    let b = put(&mut g, Kind::Wolf, x + 1, y);
    let c = put(&mut g, Kind::Wolf, x + 1, y + 1);
    let hp: Vec<i32> = [a, b, c].iter().map(|&i| g.creatures[i].hp).collect();
    ready(&mut g);
    g.handle(Action::Move(1, 0));
    for (k, &i) in [a, b, c].iter().enumerate() {
        assert!(
            g.creatures[i].hp < hp[k] || !g.creatures[i].alive,
            "wolf {} was hit",
            k
        );
    }
    assert!(g.swing > 0.0, "the blow is drawn");
}

#[test]
fn heavy_blows_are_telegraphed_and_can_be_dodged() {
    for dodge in [false, true] {
        let mut g = arena(Difficulty::Medium);
        let (x, y) = (g.player.x, g.player.y);
        let b = put(&mut g, Kind::Bear, x + 1, y);
        let seed = g.creatures[b].seed;
        g.player.facing = Dir::Right;
        g.player.invuln = 0.0;
        let hp0 = g.player.hp;
        let mut guard = 0;
        while !g.marks.iter().any(|m| m.owner == seed) && guard < 200 {
            g.update(0.02);
            guard += 1;
        }
        assert!(
            g.marks
                .iter()
                .any(|m| m.owner == seed && (m.x, m.y) == (x, y)),
            "the floor under you shows the blow"
        );
        assert_eq!(g.player.hp, hp0, "nothing has landed yet");
        let left = g
            .marks
            .iter()
            .filter(|m| m.owner == seed)
            .map(|m| m.t)
            .fold(0.0f32, f32::max);
        if dodge {
            g.handle(Action::Dodge(0, 0));
            assert_eq!(
                (g.player.x, g.player.y),
                (x - 2, y),
                "a step back, two tiles"
            );
            assert!(g.player.invuln > 0.0);
        }
        let mut t = 0.0;
        while t < left + 0.03 {
            g.update(0.01);
            t += 0.01;
        }
        if dodge {
            assert_eq!(g.player.hp, hp0, "the blow falls on empty ground");
        } else {
            assert!(g.player.hp < hp0, "the blow lands");
        }
    }
}

#[test]
fn dodging_needs_a_breath() {
    let mut g = arena(Difficulty::Medium);
    let (x, y) = (g.player.x, g.player.y);
    g.player.facing = Dir::Up;
    g.handle(Action::Dodge(0, 0));
    assert_eq!((g.player.x, g.player.y), (x, y + 2));
    g.update(0.05);
    g.handle(Action::Dodge(1, 0));
    assert_eq!((g.player.x, g.player.y), (x, y + 2), "too soon");
    for _ in 0..20 {
        g.update(0.05);
    }
    g.handle(Action::Dodge(1, 0));
    assert_eq!(
        (g.player.x, g.player.y),
        (x + 2, y + 2),
        "Shift+arrow picks the way"
    );
    // blocked: no dodge into a foe
    for _ in 0..20 {
        g.update(0.05);
    }
    let (px, py) = (g.player.x, g.player.y);
    put(&mut g, Kind::Wolf, px - 1, py);
    g.handle(Action::Dodge(-1, 0));
    assert_eq!((g.player.x, g.player.y), (px, py));
}

#[test]
fn the_opened_lantern() {
    let mut g = arena(Difficulty::Medium);
    let (x, y) = (g.player.x, g.player.y);
    let shade = put(&mut g, Kind::Shade, x + 2, y);
    let moth = put(&mut g, Kind::Moth, x - 2, y);
    let wolf = put(&mut g, Kind::Wolf, x, y + 1);
    g.player.fuel = 60.0;
    let shp = g.creatures[shade].hp;
    g.handle(Action::Flare);
    assert!((g.player.fuel - 52.0).abs() < 0.01, "it costs oil");
    assert!(g.flare_t > 0.0);
    let s = &g.creatures[shade];
    assert!(
        !s.alive || (s.hp < shp && s.stun > 0.0 && s.x > x + 2),
        "the shade burns and recoils"
    );
    assert!(!g.creatures[moth].alive, "the moth burns up");
    assert!(g.creatures[wolf].stun > 0.0, "the wolf is blinded");
    // and it needs time to gather again
    g.handle(Action::Flare);
    assert!(
        (g.player.fuel - 52.0).abs() < 0.01,
        "no second flare at once"
    );
    // a weak flame cannot be opened
    let mut g = arena(Difficulty::Medium);
    g.player.fuel = 5.0;
    g.handle(Action::Flare);
    assert_eq!(g.player.fuel, 5.0);
    // the moth charm keeps moths from your flame
    let mut g = arena(Difficulty::Medium);
    g.inv.add(Item::MothCharm, 1);
    let (x, y) = (g.player.x, g.player.y);
    let moth = put(&mut g, Kind::Moth, x - 2, y);
    g.handle(Action::Flare);
    assert!(
        g.creatures[moth].alive,
        "with the charm, moths leave you be"
    );
}

#[test]
fn moths_eat_the_light() {
    let mut g = arena(Difficulty::Medium);
    let (x, y) = (g.player.x, g.player.y);
    put(&mut g, Kind::Moth, x + 1, y);
    g.player.fuel = 50.0;
    for _ in 0..100 {
        g.player.invuln = 10.0;
        g.update(0.05);
    }
    assert!(
        g.player.fuel < 50.0 - 4.0,
        "an ash moth at the glass eats the flame"
    );
    assert_eq!(g.player.hp, g.player.max_hp, "but it does not bite");
}

#[test]
fn star_iron_stuns_and_stops_a_heavy_blow() {
    let mut g = arena(Difficulty::Easy);
    g.inv.add(Item::StarforgedBlade, 1);
    g.offer_weapon(Item::StarforgedBlade);
    let (x, y) = (g.player.x, g.player.y);
    let b = put(&mut g, Kind::Bear, x + 1, y);
    let seed = g.creatures[b].seed;
    g.player.invuln = 0.0;
    let mut guard = 0;
    while !g.marks.iter().any(|m| m.owner == seed) && guard < 200 {
        g.update(0.02);
        guard += 1;
    }
    assert!(g.marks.iter().any(|m| m.owner == seed));
    let fuel = g.player.fuel;
    g.player.atk_cd = 0.0;
    g.handle(Action::Move(1, 0));
    assert!(g.creatures[b].stun > 0.0, "star iron stuns");
    assert!(
        !g.marks.iter().any(|m| m.owner == seed),
        "and breaks the blow it was winding up"
    );
    assert!(g.player.fuel < fuel, "each strike burns a little oil");
    // an ordinary blade does not stop a bear
    let mut g = arena(Difficulty::Easy);
    g.inv.add(Item::GraveIron, 1);
    g.offer_weapon(Item::GraveIron);
    let b = put(&mut g, Kind::Bear, x + 1, y);
    let seed = g.creatures[b].seed;
    let mut guard = 0;
    while !g.marks.iter().any(|m| m.owner == seed) && guard < 200 {
        g.player.invuln = 10.0;
        g.update(0.02);
        guard += 1;
    }
    g.player.atk_cd = 0.0;
    g.handle(Action::Move(1, 0));
    assert!(
        g.marks.iter().any(|m| m.owner == seed),
        "the bear's blow still comes"
    );
}

#[test]
fn feathers_make_arrows() {
    let mut g = arena(Difficulty::Medium);
    g.inv.add(Item::Feather, 5);
    let before = g.inv.count(Item::Arrow);
    g.inv_sel = g
        .inv
        .items
        .iter()
        .position(|(i, _)| *i == Item::Feather)
        .unwrap();
    g.use_selected();
    assert_eq!(g.inv.count(Item::Arrow), before + 3);
    assert_eq!(g.inv.count(Item::Feather), 3);
}

// ---------------------------------------------------------------------------
// The handmade places of the open world
// ---------------------------------------------------------------------------

fn site(g: &Game, k: crate::sites::SiteKind) -> Option<(i32, i32)> {
    g.sites.iter().find(|s| s.kind == k).map(|s| (s.x, s.y))
}

#[test]
fn the_handmade_places_are_sound_for_many_seeds() {
    use crate::sites::{self, SiteKind};
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    let mut steps = 0;
    for k in 0..16u64 {
        let seed = 0x2545_F491_4F6C_DD1Du64.wrapping_mul(k + 3) ^ (k << 33);
        g.enter_wild_seeded(seed);
        let start = (g.player.x, g.player.y);
        for kind in [
            SiteKind::Lowfold,
            SiteKind::Meadow,
            SiteKind::Camp,
            SiteKind::Chapel,
            SiteKind::Circle,
            SiteKind::Tower,
            SiteKind::Table,
            SiteKind::Refuge,
        ] {
            assert!(site(&g, kind).is_some(), "seed {:x}: no {:?}", seed, kind);
        }
        if site(&g, SiteKind::Steps).is_some() {
            steps += 1;
        }
        let m = g.maps[MapId::Wild.idx()].clone();
        let r = reach(&m, start);
        // in the green world
        for kind in [SiteKind::Meadow, SiteKind::Circle, SiteKind::Tower] {
            let (x, y) = site(&g, kind).unwrap();
            assert!(ok(&m, &r, x, y), "seed {:x}: {:?} unreachable", seed, kind);
        }
        for kind in [SiteKind::Camp, SiteKind::Chapel, SiteKind::Table] {
            let (x, y) = site(&g, kind).unwrap();
            let obj = match kind {
                SiteKind::Camp => (x - 2, y - 1),
                SiteKind::Chapel => (x, y - 2),
                _ => (x, y),
            };
            assert!(
                near(&m, &r, obj.0, obj.1),
                "seed {:x}: {:?} unreachable",
                seed,
                kind
            );
        }
        // Lowfold lies under its lake: nothing of it shows
        let (lx, ly) = g.lowfold;
        assert!(
            m.get(lx, ly).is_water(),
            "seed {:x}: Lowfold is under water",
            seed
        );
        let (bx, by) = sites::lowfold_spot('B').unwrap();
        assert!(
            m.get(lx + bx, ly + by).is_water(),
            "seed {:x}: the bell is hidden",
            seed
        );
        // the lake dies first: early in the drought the village stands
        g.set_drought(0.36);
        let d = g.maps[MapId::Wild.idx()].clone();
        let rd = reach(&d, start);
        for ch in ['B', 'l', 'L', 'c', 'o'] {
            let (dx, dy) = sites::lowfold_spot(ch).unwrap();
            let (x, y) = (lx + dx, ly + dy);
            assert_eq!(
                d.get(x, y),
                sites::lowfold_tile(ch),
                "seed {:x}: Lowfold's {} has not come up",
                seed,
                ch
            );
            assert!(
                near(&d, &rd, x, y),
                "seed {:x}: Lowfold's {} unreachable",
                seed,
                ch
            );
        }
        let (px, py) = sites::lowfold_spot('~').unwrap();
        assert!(
            d.get(lx + px, ly + py).is_water(),
            "seed {:x}: the puddle lasts",
            seed
        );
        let by_well = g.fawn_path[1];
        assert!(
            ok(&d, &rd, by_well.0, by_well.1),
            "seed {:x}: the fawn's puddle",
            seed
        );
        // the deep lakes are still there
        assert!(
            d.get(g.spring.0, g.spring.1).is_water(),
            "seed {:x}: the spring",
            seed
        );
        // at the very end, the last green is still green
        g.set_drought(1.0);
        let e = g.maps[MapId::Wild.idx()].clone();
        let re = reach(&e, start);
        let (rx, ry) = g.refuge;
        for y in ry - 6..=ry + 6 {
            for x in rx - 6..=rx + 6 {
                if (x - rx).pow(2) + (y - ry).pow(2) > 36 {
                    continue;
                }
                let (a, b) = (m.get(x, y), e.get(x, y));
                if !a.is_water() && a != Tile::Ford {
                    assert_eq!(
                        a,
                        b,
                        "seed {:x}: the last green withered at {:?}",
                        seed,
                        (x, y)
                    );
                }
            }
        }
        assert!(
            e.get(rx, ry).is_water(),
            "seed {:x}: the last green has water",
            seed
        );
        let fl = g.fawn_path[2];
        assert!(
            ok(&e, &re, fl.0, fl.1),
            "seed {:x}: the last green unreachable",
            seed
        );
        assert_eq!(g.fawn_path.len(), 4);
        g.set_drought(0.0);
        assert!(
            g.maps[MapId::Wild.idx()].tiles == m.tiles,
            "seed {:x}: Lowfold goes under again",
            seed
        );
    }
    assert!(
        steps >= 12,
        "the old steps are found in most worlds ({}/16)",
        steps
    );
}

/// Put the open world in front of you, at the hour and the drought asked.
fn wild_at(day_t: f32, drought: f32) -> Game {
    let mut g = new_game(Difficulty::Easy);
    g.enter_wild_seeded(0xC0FFEE);
    finish_dialogue(&mut g);
    g.quest.stage = stage::WILD;
    g.day_t = day_t;
    g.set_drought(drought);
    g
}

#[test]
fn lowfold_rises_out_of_its_lake() {
    use crate::sites::{self, SiteKind};
    let mut g = wild_at(0.3, 0.45);
    let (lx, ly) = g.lowfold;
    // the parish ledger, page by page
    let (dx, dy) = sites::lowfold_spot('l').unwrap();
    bump_toward(&mut g, lx + dx, ly + dy);
    assert_eq!(g.mode, Mode::Dialogue);
    assert!(
        g.dialogue.as_ref().unwrap().script.pages.len() >= 4,
        "the ledger has pages"
    );
    finish_dialogue(&mut g);
    // walking its street says its name
    let (rx, ry) = (lx - 3, ly);
    g.player.teleport(rx, ry);
    for _ in 0..3 {
        g.update(0.05);
    }
    assert!(g.quest.has(Flag::LowfoldSeen));
    let k = g
        .sites
        .iter()
        .position(|s| s.kind == SiteKind::Lowfold)
        .unwrap();
    assert!(g.site_seen[k]);
    // the bell, rung once more
    let (bx, by) = sites::lowfold_spot('B').unwrap();
    bump_toward(&mut g, lx + bx, ly + by);
    finish_dialogue(&mut g);
    assert!(g.quest.eggs.contains(&Egg::DrownedBell));
    // the graves remember who was right
    let (gx, gy) = sites::lowfold_spot('g').unwrap();
    g.bump_cd = 0.0;
    g.bump_flavor(Tile::Grave, lx + gx, ly + gy);
    assert!(quest::LOWFOLD_EPITAPHS
        .iter()
        .any(|e| g.latest_message().unwrap().text == *e));
}

#[test]
fn the_bell_rings_under_the_lake_at_night() {
    let mut g = wild_at(0.75, 0.0);
    let (lx, ly) = g.lowfold;
    g.player.teleport(lx, ly + 9);
    g.place(MapId::Wild, lx, ly + 9);
    g.stats.days = 1;
    for _ in 0..3 {
        g.update(0.05);
    }
    assert!(
        g.messages.iter().any(|m| m.text == quest::BELL_UNDER_LAKE),
        "a bell under the water"
    );
}

#[test]
fn the_chapel_and_the_ring_wake_at_their_hours() {
    use crate::sites::SiteKind;
    // by day the chapel lectern is only a hymnal
    let mut g = wild_at(0.3, 0.0);
    let (cx, cy) = site(&g, SiteKind::Chapel).unwrap();
    bump_toward(&mut g, cx, cy - 2);
    assert_eq!(g.mode, Mode::Dialogue);
    finish_dialogue(&mut g);
    assert!(!g.quest.eggs.contains(&Egg::NightMass));
    // at night the small lights wait for a hymn
    g.day_t = 0.75;
    assert!(
        crate::tiles::chapel_lights(&g, cx - 1, cy) > 0.5,
        "lights in the pews"
    );
    g.talk_cd = 0.0;
    bump_toward(&mut g, cx, cy - 2);
    finish_dialogue(&mut g);
    assert!(g.quest.eggs.contains(&Egg::NightMass));

    // the ring of stones: only at first light
    let mut g = wild_at(0.3, 0.0);
    let (rx, ry) = site(&g, SiteKind::Circle).unwrap();
    g.player.fuel = 20.0;
    walk_onto(&mut g, rx, ry);
    assert_ne!(g.mode, Mode::Dialogue);
    assert!(!g.quest.eggs.contains(&Egg::DawnCircle));
    g.day_t = 0.97;
    assert!(g.first_light());
    g.player.teleport(rx, ry + 1);
    walk_onto(&mut g, rx, ry);
    assert_eq!(g.mode, Mode::Dialogue);
    finish_dialogue(&mut g);
    assert!(g.quest.eggs.contains(&Egg::DawnCircle));
    assert_eq!(
        g.player.fuel, g.player.max_fuel,
        "the lantern full of first light"
    );
    let (sx, sy) = g.spring;
    assert!(
        g.maps[MapId::Wild.idx()].is_explored(sx, sy),
        "the shadows point at the lake"
    );
}

#[test]
fn the_tower_the_table_and_the_camp() {
    use crate::sites::SiteKind;
    let mut g = wild_at(0.3, 0.0);
    // the watchtower: climb it and the land is on your map
    let (tx, ty) = site(&g, SiteKind::Tower).unwrap();
    walk_onto(&mut g, tx, ty);
    assert_eq!(g.mode, Mode::Dialogue);
    finish_dialogue(&mut g);
    assert!(g.quest.has(Flag::TowerClimbed));
    let wi = MapId::Wild.idx();
    assert!(g.maps[wi].is_explored(tx + 30, ty) || g.maps[wi].is_explored(tx - 30, ty));
    // the table set for two
    let (ax, ay) = site(&g, SiteKind::Table).unwrap();
    bump_toward(&mut g, ax, ay);
    finish_dialogue(&mut g);
    assert!(g.quest.eggs.contains(&Egg::TableForTwo));
    // Edrik's diary on the stump
    let (cx, cy) = site(&g, SiteKind::Camp).unwrap();
    g.talk_cd = 0.0;
    bump_toward(&mut g, cx - 2, cy - 1);
    assert_eq!(g.mode, Mode::Dialogue);
    assert!(
        g.dialogue.as_ref().unwrap().script.pages.len() >= 4,
        "Edrik's diary"
    );
    finish_dialogue(&mut g);
}

#[test]
fn the_pale_fawn_can_be_saved_or_lost() {
    for give in [true, false] {
        let mut g = wild_at(0.3, 0.0);
        let fawn = |g: &Game| {
            g.npcs
                .iter()
                .find(|n| n.id == NpcId::Fawn)
                .map(|n| (n.x, n.y))
        };
        assert_eq!(
            fawn(&g),
            Some(g.fawn_path[0]),
            "the fawn starts on the meadow"
        );
        // it follows the water, when you are not looking
        let far = g.spring_land;
        g.player.teleport(far.0, far.1);
        for (level, station) in [(0.4, 1), (0.7, 2)] {
            g.set_drought(level);
            g.update(0.05);
            assert_eq!(g.fawn_at, station);
            assert_eq!(fawn(&g), Some(g.fawn_path[station]));
        }
        // by the last pool it lies in the grass
        let (fx, fy) = g.fawn_path[2];
        g.skin_sips = 2;
        bump_toward(&mut g, fx, fy);
        assert_eq!(g.mode, Mode::Dialogue);
        let choices = g.dialogue.as_ref().unwrap().script.choices.len();
        assert_eq!(choices, 2, "water to give, or not");
        choose(&mut g, if give { 0 } else { 1 });
        assert_eq!(g.quest.has(Flag::FawnWatered), give);
        if give {
            assert_eq!(g.skin_sips, 1);
        }
        // part two: the fawn waits at the steps, or it is gone
        g.player.teleport(fx + 30, fy);
        g.set_drought(1.0);
        g.begin_part_two();
        finish_dialogue(&mut g);
        g.player.teleport(far.0, far.1);
        g.place(MapId::Wild, fx + 40, fy);
        g.update(0.05);
        if give {
            assert_eq!(g.fawn_at, 3);
            assert!(fawn(&g).is_some());
        } else {
            assert!(g.quest.has(Flag::FawnLost));
            assert!(fawn(&g).is_none());
        }
        // and the rain remembers
        g.ending_kind = 1;
        let lines = g.ending_lines();
        if give {
            assert!(lines.contains(&quest::ENDING_FAWN));
        } else {
            assert!(lines.contains(&quest::ENDING_FAWN_LOST));
        }
        assert!(g.ending_done() > ENDING_DONE, "time for the extra line");
    }
}

#[test]
fn the_land_empties_as_the_water_leaves() {
    use crate::sites::SiteKind;
    let count = |g: &Game| {
        g.creatures
            .iter()
            .filter(|c| c.alive && c.map == MapId::Wild && c.kind.is_animal())
            .count()
    };
    let mut lush = wild_at(0.3, 0.0);
    let mut dry = wild_at(0.3, 0.95);
    let (mx, my) = site(&lush, SiteKind::Meadow).unwrap();
    for g in [&mut lush, &mut dry] {
        g.player.teleport(mx, my + 2);
        g.player.invuln = 999.0;
        for _ in 0..600 {
            g.player.food = 100.0;
            g.player.water = 100.0;
            g.update(0.1);
        }
    }
    let (a, b) = (count(&lush), count(&dry));
    assert!(
        b * 3 < a,
        "the drought empties the land ({} animals before, {} after)",
        a,
        b
    );
    // the deer meadow, once you have gone, is a meadow of bones
    let far = dry.spring_land;
    dry.player.teleport(far.0, far.1);
    dry.place(MapId::Wild, far.0, far.1);
    dry.update(0.1);
    let m = &dry.maps[MapId::Wild.idx()];
    let bones = (my - 3..=my + 3)
        .flat_map(|y| (mx - 5..=mx + 5).map(move |x| (x, y)))
        .filter(|&(x, y)| m.get(x, y) == Tile::Bones)
        .count();
    if (far.0 - mx).abs() + (far.1 - my).abs() > 24 {
        assert!(bones >= 2, "the deer meadow empties ({} bones)", bones);
    }
}

// ---------------------------------------------------------------------------
// The windward heath and the fen
// ---------------------------------------------------------------------------

#[test]
fn every_world_has_a_heath_and_a_fen() {
    use crate::world::Region;
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    let mut planks = 0;
    for k in 0..16u64 {
        let seed = 0x5851_F42D_4C95_7F2Du64.wrapping_mul(k + 5) ^ (k << 29);
        g.enter_wild_seeded(seed);
        let m = g.maps[MapId::Wild.idx()].clone();
        let heath = m.biome.iter().filter(|&&b| b == 1).count();
        let fen = m.biome.iter().filter(|&&b| b == 2).count();
        assert!(heath >= 300, "seed {:x}: a heath ({} tiles)", seed, heath);
        assert!(fen >= 300, "seed {:x}: a fen ({} tiles)", seed, fen);
        // the regions have names of their own
        let hi = m.biome.iter().position(|&b| b == 1).unwrap();
        let fi = m.biome.iter().position(|&b| b == 2).unwrap();
        let w = m.w as usize;
        assert_eq!(m.region((hi % w) as i32, (hi / w) as i32), Region::Heath);
        assert_eq!(m.region((fi % w) as i32, (fi / w) as i32), Region::Fen);
        if m.tiles.contains(&Tile::Bridge) {
            planks += 1;
        }
        let count = |m: &Map, t: Tile| m.tiles.iter().filter(|&&x| x == t).count();
        assert!(count(&m, Tile::Heath) > 200, "seed {:x}: heather", seed);
        assert!(count(&m, Tile::Bog) > 100, "seed {:x}: bog", seed);
        // in the drought the fen cracks: no bog and no bog pool is left
        // (except at the last green, which holds out to the very end)
        g.set_drought(1.0);
        let d = g.maps[MapId::Wild.idx()].clone();
        let (rx, ry) = g.refuge;
        let left = |t: Tile| {
            (0..d.h)
                .flat_map(|y| (0..d.w).map(move |x| (x, y)))
                .filter(|&(x, y)| d.get(x, y) == t && (x - rx).pow(2) + (y - ry).pow(2) > 64)
                .count()
        };
        assert_eq!(left(Tile::Bog), 0, "seed {:x}: the bog dries", seed);
        assert_eq!(left(Tile::BogPool), 0, "seed {:x}: the pools dry", seed);
        assert!(
            count(&d, Tile::CrackedPeat) > 100,
            "seed {:x}: cracked peat",
            seed
        );
        g.set_drought(0.0);
    }
    assert!(
        planks >= 12,
        "most fens have an old plank way ({}/16)",
        planks
    );
}

#[test]
fn the_bog_holds_your_boots() {
    let mut g = wild_at(0.3, 0.0);
    let m = g.maps[MapId::Wild.idx()].clone();
    // two neighbouring tiles of bog, and two of heath
    let pair = |want: Tile| {
        (2..m.h - 2)
            .flat_map(|y| (2..m.w - 2).map(move |x| (x, y)))
            .find(|&(x, y)| {
                m.get(x, y) == want && m.get(x + 1, y) == want && m.get(x + 2, y) == want
            })
            .unwrap()
    };
    let time_to_cross = |g: &mut Game, (x, y): (i32, i32)| {
        g.player.teleport(x, y);
        g.creatures.retain(|c| c.map != MapId::Wild);
        g.npcs.retain(|n| n.map != MapId::Wild);
        ready(g);
        g.handle(Action::Move(1, 0));
        let mut t = 0.0;
        while g.player.move_t < 1.0 && t < 2.0 {
            g.player.invuln = 10.0;
            g.update(0.01);
            t += 0.01;
        }
        t
    };
    let bog = time_to_cross(&mut g, pair(Tile::Bog));
    let heath = time_to_cross(&mut g, pair(Tile::Heath));
    assert!(
        bog > heath * 1.4,
        "the bog is slow ({:.2}s against {:.2}s)",
        bog,
        heath
    );
}

#[test]
fn the_cloak_is_chosen_on_the_title() {
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    assert_eq!(g.mode, Mode::Title);
    assert_eq!(g.cloak, 0, "the default is dusk violet");
    assert_eq!(crate::sprites::CLOAKS[0].0, "DUSK VIOLET");
    g.handle(Action::Move(0, 1));
    g.handle(Action::Move(0, 1));
    assert_eq!(g.cloak, 2);
    g.handle(Action::Move(0, -1));
    assert_eq!(g.cloak, 1);
    g.handle(Action::Confirm);
    assert_ne!(g.mode, Mode::Title);
    assert_eq!(g.cloak, 1, "the cloak is kept into the game");
    for (name, pal) in crate::sprites::CLOAKS.iter() {
        assert!(name.is_ascii());
        for ch in ['H', 'h', 'F', 'C', 'c', 'L', 'l', 'G'] {
            assert!(pal.iter().any(|e| e.0 == ch), "{} has {}", name, ch);
        }
    }
}

// ---------------------------------------------------------------------------
// Languages
// ---------------------------------------------------------------------------

/// The `{}` and `{N}` / `{N:form}` places of a text.
fn places(t: &str) -> (usize, Vec<usize>) {
    let mut plain = 0;
    let mut numbered = Vec::new();
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        let after = &rest[i + 1..];
        let j = match after.find('}') {
            Some(j) => j,
            None => break,
        };
        let spec = &after[..j];
        if spec.is_empty() {
            plain += 1;
        } else {
            let n = spec.split(':').next().unwrap_or("");
            numbered.push(n.parse::<usize>().unwrap_or(0));
        }
        rest = &after[j + 1..];
    }
    (plain, numbered)
}

#[test]
fn every_language_translates_every_text() {
    let en = lang::english();
    assert!(en.len() > 900, "lang/en.txt is complete");
    for (code, file) in [
        ("de", include_str!("../lang/de.txt")),
        ("ru", include_str!("../lang/ru.txt")),
        ("es", include_str!("../lang/es.txt")),
    ] {
        let mut ids = std::collections::HashSet::new();
        for l in file.lines() {
            let l = l.trim_end_matches('\r');
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            if let Some(rest) = l.strip_prefix('@') {
                let (k, v) = rest.split_once(" = ").expect("@name|form = text");
                let (name, form) = k.split_once('|').expect("@name|form");
                assert!(!form.is_empty() && !v.is_empty(), "{}: {}", code, l);
                assert!(
                    en.values().any(|e| *e == name),
                    "{}: a form of a text that is not in lang/en.txt: {}",
                    code,
                    name
                );
                continue;
            }
            let (id, text) = l.split_once(' ').expect("ID text");
            let src = en
                .get(id)
                .unwrap_or_else(|| panic!("{}: unknown id {}", code, id));
            assert!(ids.insert(id), "{}: id {} twice", code, id);
            assert!(!text.trim().is_empty(), "{}: id {} is empty", code, id);
            assert!(
                text.chars().all(crate::term::printable),
                "{}: id {} has a letter the vale cannot write: {}",
                code,
                id,
                text
            );
            let want = src.matches("{}").count();
            let (plain, numbered) = places(text);
            if numbered.is_empty() {
                assert_eq!(
                    plain, want,
                    "{}: id {} has the wrong places: {}",
                    code, id, text
                );
            } else {
                assert_eq!(
                    plain, 0,
                    "{}: id {} mixes {{}} and {{N}}: {}",
                    code, id, text
                );
                for k in 1..=want {
                    assert!(
                        numbered.contains(&k),
                        "{}: id {} does not use piece {}: {}",
                        code,
                        id,
                        k,
                        text
                    );
                }
                assert!(
                    numbered.iter().all(|&k| k >= 1 && k <= want),
                    "{}: id {} uses a piece that is not there: {}",
                    code,
                    id,
                    text
                );
            }
        }
        let missing: Vec<_> = en.keys().filter(|k| !ids.contains(*k)).collect();
        assert!(
            missing.is_empty(),
            "{}: {} texts not translated, e.g. {:?}",
            code,
            missing.len(),
            &missing[..missing.len().min(10)]
        );
    }
}

fn missed() -> Vec<(Lang, String)> {
    lang::MISSED.with(|m| {
        let mut v = m.borrow().clone();
        v.sort_by(|a, b| a.1.cmp(&b.1));
        v.dedup();
        v
    })
}

/// Every screen of a game, drawn once (the texts on them are translated as
/// they are drawn). Returns the text on the screens.
fn draw_every_screen(g: &mut Game) -> Vec<String> {
    use crate::render::Renderer;
    use crate::term::Screen;
    let mut seen = Vec::new();
    let mode = g.mode;
    let mut r = Renderer::new();
    for (cols, rows) in [(100, 28), (61, 17)] {
        let mut scr = Screen::new(cols, rows, ColorMode::TrueColor);
        for m in [mode, Mode::Inventory, Mode::Journal, Mode::Map, Mode::Help] {
            g.mode = m;
            r.draw(g, &mut scr);
            seen.extend(scr.text_rows());
        }
    }
    g.mode = mode;
    seen
}

/// English that should have been translated, on a screen that is not English.
fn english_on_screen(l: Lang, rows: &[String]) -> Vec<String> {
    if l == Lang::En {
        return Vec::new();
    }
    let mut found = Vec::new();
    for e in lang::english().values() {
        // long enough that it cannot be the same in two languages by chance
        if e.len() < 14 || e.contains("{}") || lang::tr(l, e) == *e {
            continue;
        }
        if rows.iter().any(|r| r.contains(e)) {
            found.push(e.to_string());
        }
    }
    found
}

#[test]
fn the_whole_game_speaks_every_language() {
    for l in Lang::ALL {
        TEST_LANG.with(|c| c.set(l));
        lang::MISSED.with(|m| m.borrow_mut().clear());
        let mut shown = Vec::new();
        let mut g = play_part_one(Difficulty::Medium, true);
        shown.extend(draw_every_screen(&mut g));
        play_part_two(&mut g, true);
        shown.extend(draw_every_screen(&mut g));
        let mut g = play_part_one(Difficulty::Hard, false);
        play_part_two(&mut g, false);
        let mut g = play_every_side_quest();
        shown.extend(draw_every_screen(&mut g));
        let mut g = find_the_secrets();
        shown.extend(draw_every_screen(&mut g));
        let m = missed();
        assert!(
            m.is_empty(),
            "{:?}: {} texts without a translation, e.g. {:#?}",
            l,
            m.len(),
            &m[..m.len().min(30)]
        );
        let e = english_on_screen(l, &shown);
        assert!(e.is_empty(), "{:?}: English on the screen: {:#?}", l, e);
    }
}

#[test]
fn every_scene_speaks_every_language() {
    use crate::render::Renderer;
    use crate::term::Screen;
    for l in Lang::ALL {
        lang::MISSED.with(|m| m.borrow_mut().clear());
        let mut shown = Vec::new();
        for s in SCENES {
            for (cols, rows) in [(100, 28), (61, 17)] {
                let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
                g.lang = l;
                g.debug_scene(s);
                let mut scr = Screen::new(cols, rows, ColorMode::TrueColor);
                let mut r = Renderer::new();
                for _ in 0..3 {
                    g.update(1.0 / 30.0);
                    r.draw(&g, &mut scr);
                    g.apply_seen(&r.seen);
                }
                shown.extend(scr.text_rows());
            }
        }
        // the endings, line by line
        for s in ["ending", "ending2", "ending3"] {
            let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
            g.lang = l;
            g.debug_scene(s);
            let mut scr = Screen::new(100, 28, ColorMode::TrueColor);
            let mut r = Renderer::new();
            for _ in 0..200 {
                g.update(0.25);
                r.draw(&g, &mut scr);
            }
            shown.extend(scr.text_rows());
        }
        let m = missed();
        assert!(
            m.is_empty(),
            "{:?}: {} texts without a translation, e.g. {:#?}",
            l,
            m.len(),
            &m[..m.len().min(30)]
        );
        let e = english_on_screen(l, &shown);
        assert!(e.is_empty(), "{:?}: English on the screen: {:#?}", l, e);
    }
}

/// Every name in every sentence it can be set into, in every language: the
/// articles and cases of German, Russian and Spanish are all there.
#[test]
fn every_name_fits_every_sentence() {
    let creatures = [
        Kind::Shade,
        Kind::Hollowed,
        Kind::Spawn,
        Kind::Wight,
        Kind::Drowned,
        Kind::Crawler,
        Kind::Antlered,
        Kind::Mimic,
        Kind::BarrowKing,
        Kind::MereMother,
        Kind::Burrower,
        Kind::Deer,
        Kind::Rabbit,
        Kind::Fox,
        Kind::Boar,
        Kind::Wolf,
        Kind::Bear,
        Kind::Bird,
        Kind::Husk,
        Kind::Leech,
        Kind::Moth,
        Kind::Echo,
    ];
    let shrines = [
        "Morning Shrine",
        "Dry Shrine",
        "Barrow Shrine",
        "Nave Shrine",
        "Miner's Shrine",
        "Last Shrine",
        "Roadside Shrine",
        "Hart's Shrine",
        "Mere Shrine",
        "Hill Shrine",
        "Lonely Shrine",
        "Blight Shrine",
        "Chapel Shrine",
    ];
    let mut texts: Vec<String> = Vec::new();
    for k in creatures {
        let n = k.name();
        texts.push(format!("The {} turns on you.", n));
        texts.push(format!("Your arrow strikes the {}.", n));
        texts.push(format!("You strike the {}.", n));
        texts.push(format!("The {} falls.", n));
        texts.push(format!(
            "The {} falls. It was thin, all ribs and thirst.",
            n
        ));
        texts.push(n.to_string());
    }
    for w in Weapon::ALL.iter().filter(|w| **w != Weapon::Hands) {
        let n = w.name();
        texts.push(format!("You take up the {}. (X switches weapons)", n));
        texts.push(format!("You stow the {}. (X switches weapons)", n));
        texts.push(format!("The {} is the only weapon you carry.", n));
        texts.push(format!("You take up the {}.", n));
        texts.push(format!(
            "You already hold the {}. {}",
            n,
            w.item().unwrap().desc()
        ));
        for k in [Kind::Shade, Kind::Spawn, Kind::Echo] {
            texts.push(format!(
                "Your {} barely touches the {}. Shadows need grave iron or starlight.",
                n,
                k.name()
            ));
        }
    }
    for it in [
        Item::CookedMeat,
        Item::CookedFish,
        Item::Berries,
        Item::BrownCap,
    ] {
        texts.push(format!("You eat the {}.", it.name().to_lowercase()));
    }
    for it in [Item::BrownCap, Item::GhostCap] {
        texts.push(format!("You pick a {}.", it.name().to_lowercase()));
    }
    for s in shrines {
        texts.push(format!(
            "You kneel at the {}. Its basin holds a little rain. You drink, and the lantern drinks too.",
            s
        ));
        texts.push(format!(
            "You kneel at the {}. The lantern drinks. You rest.",
            s
        ));
        texts.push(format!(
            "You pour oil over the {}. A pale flame remembers itself.",
            s
        ));
        texts.push(format!(
            "The {} is cold. It needs shrine oil to remember the flame.",
            s
        ));
    }
    for l in [Lang::De, Lang::Ru, Lang::Es] {
        lang::MISSED.with(|m| m.borrow_mut().clear());
        for t in &texts {
            let out = lang::tr(l, t);
            assert!(out != *t || t.len() < 8, "{:?}: not translated: {}", l, t);
        }
        let m = missed();
        assert!(m.is_empty(), "{:?}: {:#?}", l, m);
    }
}

// ---------------------------------------------------------------------------
// Sound
// ---------------------------------------------------------------------------

fn peak_of(s: crate::audio::Sfx) -> (f32, f32, usize) {
    let mut v = crate::audio::sfx::voice(s, 7);
    let (mut peak, mut sum, mut n) = (0.0f32, 0.0f32, 0usize);
    while !v.done() {
        let (l, r) = v.frame();
        assert!(l.is_finite() && r.is_finite(), "{:?} is not a number", s);
        peak = peak.max(l.abs()).max(r.abs());
        sum += l * l + r * r;
        n += 1;
        assert!(n < 44_100 * 12, "{:?} never ends", s);
    }
    (peak, (sum / (2 * n.max(1)) as f32).sqrt(), n)
}

#[test]
fn every_sound_is_heard_and_ends() {
    let mut bad: Vec<String> = Vec::new();
    for (name, s) in crate::audio::Sfx::all() {
        let (peak, rms, n) = peak_of(s);
        println!(
            "{:<34} peak {:.3}  rms {:.4}  {:.2}s",
            name,
            peak,
            rms,
            n as f32 / 44_100.0
        );
        if peak <= 0.02 {
            bad.push(format!("{} is too quiet ({})", name, peak));
        }
        if peak >= 0.9 {
            bad.push(format!("{} is too loud ({})", name, peak));
        }
    }
    assert!(bad.is_empty(), "{:#?}", bad);
}

#[test]
fn every_mood_of_the_music_plays() {
    use crate::audio::{Cmd, Engine, Mood};
    for m in Mood::ALL {
        let mut e = Engine::new(3);
        e.command(Cmd::Mood(m));
        let n = 44_100 * 6;
        let (mut peak, mut sum) = (0.0f32, 0.0f32);
        for _ in 0..n {
            let (l, r) = e.frame();
            assert!(l.is_finite() && r.is_finite(), "{:?}: not a number", m);
            peak = peak.max(l.abs()).max(r.abs());
            sum += l * l;
        }
        let rms = (sum / n as f32).sqrt();
        println!("{:<12} peak {:.3} rms {:.4}", format!("{:?}", m), peak, rms);
        if m == Mood::Silent {
            assert!(peak < 1e-3, "silence is silent");
        } else {
            assert!(rms > 0.004, "{:?} is too quiet ({})", m, rms);
            assert!(peak < 0.95, "{:?} is too loud ({})", m, peak);
        }
    }
}

#[test]
fn the_music_of_a_fight_comes_and_goes_with_the_fight() {
    use crate::audio::Mood;
    let dt = 1.0 / 30.0;
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    g.debug_scene("fx_fight");
    g.update(dt);
    assert_eq!(g.music_mood(), Mood::Fight, "shades at your side");
    // the foes fall; the fight music lingers, then the place has its own
    for c in g.creatures.iter_mut() {
        if c.map == MapId::Over {
            c.alive = false;
        }
    }
    for _ in 0..90 {
        g.update(dt);
    }
    assert_eq!(g.music_mood(), Mood::Fight, "it lingers a moment");
    for _ in 0..240 {
        g.update(dt);
    }
    assert_ne!(g.music_mood(), Mood::Fight, "and then it is over");
    assert_eq!(g.music_mood(), Mood::Forest);

    // a moth at the lantern is no fight, an animal that leaves you alone is
    // none either; one that you have angered is
    let place = |g: &mut Game, k: Kind| {
        let (x, y) = (g.player.x, g.player.y);
        g.creatures.retain(|c| c.map != MapId::Over);
        let mut c = Creature::new(k, MapId::Over, x + 2, y, 77, 1.0);
        c.alert = true;
        g.creatures.push(c);
        g.fight_t = 0.0;
    };
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    g.debug_scene("forest");
    place(&mut g, Kind::Moth);
    g.update_fight(dt);
    assert_eq!(g.fight_t, 0.0, "moths are no fight");
    place(&mut g, Kind::Boar);
    g.update_fight(dt);
    assert_eq!(g.fight_t, 0.0, "a boar that is left alone is none");
    g.creatures.last_mut().unwrap().angry = true;
    g.update_fight(dt);
    assert!(g.fight_t > 0.0, "an angry boar is one");
    // far away is not a fight
    place(&mut g, Kind::Shade);
    g.creatures.last_mut().unwrap().x += 20;
    g.update_fight(dt);
    assert_eq!(g.fight_t, 0.0, "a shade far off is none");
}

#[test]
fn the_great_fights_keep_their_own_music() {
    use crate::audio::Mood;
    // Ysh is fought with shades about, and still has his own piece
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    g.debug_scene("bossopen");
    g.fight_t = 5.0;
    g.update(1.0 / 30.0);
    assert_eq!(g.music_mood(), Mood::Boss);
    // a guardian is fought with wights about, and has his piece too
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    g.debug_scene("king");
    g.fight_t = 5.0;
    g.update(1.0 / 30.0);
    assert_eq!(g.music_mood(), Mood::King);
    // once he is down, the place has its music again
    for c in g.creatures.iter_mut() {
        if c.kind == Kind::BarrowKing {
            c.alive = false;
        }
    }
    g.fight_t = 0.0;
    assert_eq!(g.music_mood(), Mood::Dungeon);
}

#[test]
fn the_sound_keeps_up_with_real_time() {
    use crate::audio::{sfx, Beast, Blade, Cmd, Engine, Mood, Sfx};
    // twenty seconds of the busiest music, with a fight in it
    let mut e = Engine::new(5);
    e.command(Cmd::Mood(Mood::Boss));
    e.command(Cmd::Tension(1.0));
    e.command(Cmd::Air(1.0, 1.0));
    let t = std::time::Instant::now();
    for k in 0..(44_100 * 20) {
        if k % 4_410 == 0 {
            for s in [
                Sfx::Swing(Blade::Oar),
                Sfx::Hit(Blade::Iron),
                Sfx::Growl(Beast::Bear),
                Sfx::Flare,
                Sfx::Step(crate::audio::Surface::Hard),
            ] {
                e.command(Cmd::Play(Box::new(sfx::voice(s, k as u32))));
            }
        }
        e.frame();
    }
    let secs = t.elapsed().as_secs_f32();
    println!("20 s of sound in {:.2} s", secs);
    // at least twice as fast as it plays, even on a slow machine
    assert!(
        secs < 10.0,
        "20 s of sound took {:.2} s: too slow for real time",
        secs
    );
}

#[test]
fn the_engine_takes_commands_without_waiting() {
    use crate::audio::{sfx, Blade, Cmd, Engine, Sfx, Sound};
    let (tx, rx) = std::sync::mpsc::channel();
    let mut e = Engine::listening(1, rx);
    let t = std::time::Instant::now();
    tx.send(Cmd::Play(Box::new(sfx::voice(Sfx::Bell, 1))))
        .unwrap();
    assert!(t.elapsed().as_millis() < 50, "sending never waits");
    let mut peak = 0.0f32;
    for _ in 0..4_410 {
        let (l, _) = e.frame();
        peak = peak.max(l.abs());
    }
    assert!(peak > 0.02, "the bell was heard");
    // without a device the player is silent, and every call returns at once
    let mut p = crate::audio::Player::new(false);
    assert!(!p.is_on());
    for _ in 0..1000 {
        p.play(Sound::here(Sfx::Hit(Blade::Iron)));
    }
}

#[test]
fn the_game_makes_its_sounds() {
    use crate::audio::{Beast, Blade, Body, Mood, Sfx};
    let mut g = new_game(Difficulty::Medium);
    g.sounds.clear();
    // walking
    let (px, py) = (g.player.x, g.player.y);
    let (fx, fy) = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .map(|(dx, dy)| (px + dx, py + dy))
        .find(|&(x, y)| g.map().get(x, y).walkable() && !g.occupied(x, y, None))
        .expect("somewhere to step");
    walk_onto(&mut g, fx, fy);
    assert!(
        g.sounds.iter().any(|s| matches!(s.sfx, Sfx::Step(_))),
        "footsteps"
    );
    // the lantern
    g.mode = Mode::Playing;
    g.flare_cd = 0.0;
    g.player.fuel = 80.0;
    g.handle(Action::Flare);
    assert!(g.heard(Sfx::Flare), "the lantern opens with a sound");
    // a fight
    let mut a = arena(Difficulty::Medium);
    a.sounds.clear();
    let (x, y) = (a.player.x, a.player.y);
    let i = put(&mut a, Kind::Wolf, x + 1, y);
    a.creatures[i].hp = 9;
    a.player.facing = Dir::Right;
    a.attack_creature(i, 1, 0, false);
    assert!(a.heard(Sfx::Swing(Blade::Hands)), "a swing");
    assert!(a.heard(Sfx::Hit(Blade::Hands)), "a hit");
    assert!(a.heard(Sfx::Yelp(Beast::Wolf)), "the wolf yelps");
    let i = a
        .creatures
        .iter()
        .position(|c| c.alive && c.kind == Kind::Wolf)
        .expect("the wolf");
    a.creatures[i].hp = 1;
    a.player.atk_cd = 0.0;
    a.time += 1.0;
    let (wx, wy) = (a.creatures[i].x, a.creatures[i].y);
    a.attack_creature(i, (wx - x).signum(), (wy - y).signum(), false);
    assert!(a.heard(Sfx::Kill(Body::Flesh)), "a death");
    // a crowd of the same sound stays one sound, and the queue never grows
    // without bound when nobody plays it
    let n = a.sounds.len();
    for _ in 0..10 {
        a.sound(Sfx::Hit(Blade::Iron));
    }
    assert!(a.sounds.len() <= n + 1);
    for k in 0..500 {
        a.time += 1.0;
        a.sound(if k % 2 == 0 {
            Sfx::Hit(Blade::Iron)
        } else {
            Sfx::Dig
        });
    }
    assert!(a.sounds.len() <= 64);
    // the music knows where you are
    let mood = |scene: &str| {
        let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
        g.debug_scene(scene);
        g.update(1.0 / 30.0);
        g.music_mood()
    };
    assert_eq!(mood("title"), Mood::Title);
    assert_eq!(mood("forest"), Mood::Forest);
    assert_eq!(mood("barrow"), Mood::Dungeon);
    assert_eq!(mood("bossopen"), Mood::Boss);
    assert_eq!(mood("fen"), Mood::Fen);
    assert_eq!(mood("heath"), Mood::Heath);
    assert_eq!(mood("drought"), Mood::Drought);
    assert_eq!(mood("deep"), Mood::Deep);
    assert_eq!(mood("dead"), Mood::Death);
    assert_eq!(mood("ending"), Mood::Ending);
    // a fight has music of its own, and so has each of the guardians
    assert_eq!(mood("fx_fight"), Mood::Fight);
    assert_eq!(mood("king"), Mood::King);
    assert_eq!(mood("mother"), Mood::Mere);
    assert_eq!(mood("burrower"), Mood::Burrower);
    for s in SCENES {
        let _ = mood(s);
    }
}

/// For tuning, not for testing: writes every layer of the sounds whose name
/// contains $SFX as its own file into $OUT, so each can be measured.
///   SFX=Step OUT=/tmp/layers cargo test --release layers_for_tuning -- --ignored
#[test]
#[ignore = "a tool for tuning the sound, not a check: it writes WAV files"]
fn layers_for_tuning() {
    use crate::audio::synth::Voice;
    use crate::audio::{sfx, write_wav, Sfx};
    let want = std::env::var("SFX").unwrap_or_default();
    let out = std::env::var("OUT").unwrap_or_else(|_| "/tmp/layers".into());
    std::fs::create_dir_all(&out).unwrap();
    for s in Sfx::every() {
        let name = format!("{:?}", s);
        if !name.contains(&want) {
            continue;
        }
        let name: String = name
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        let (layers, gain) = sfx::layers(s, 0x1234);
        for (k, l) in layers.iter().enumerate() {
            let mut v = Voice::new(vec![*l], 0.0, gain, 0x1234);
            let mut buf = Vec::new();
            while !v.done() {
                let (a, b) = v.frame();
                buf.push(a);
                buf.push(b);
            }
            let file = format!(
                "{}/{}_{:02}_{:?}.wav",
                out,
                name.trim_matches('-'),
                k,
                l.wave
            );
            write_wav(&file, &buf).unwrap();
        }
    }
}

#[test]
fn the_volume_keys() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let key = |c: char| crate::input::map_key(&KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    assert_eq!(key(','), Action::Volume(-1));
    assert_eq!(key('<'), Action::Volume(-1));
    assert_eq!(key('.'), Action::Volume(1));
    assert_eq!(key('>'), Action::Volume(1));
    // the brightness keys are still the brightness keys
    assert_eq!(key('+'), Action::Brighter);
    assert_eq!(key('-'), Action::Darker);
}

#[test]
fn the_volume_can_be_turned_down_and_up() {
    use crate::audio::Sfx;
    use crate::game::{volume_gain, VOLUME_MAX};
    let mut g = new_game(Difficulty::Medium);
    assert_eq!(g.volume, VOLUME_MAX, "full volume to begin with");
    assert_eq!(g.volumes(), (1.0, 1.0));
    // 0 is silence, nothing is louder than the full level, a step is 3 dB
    assert_eq!(volume_gain(0), 0.0);
    assert_eq!(volume_gain(VOLUME_MAX), 1.0);
    for k in 1..=VOLUME_MAX {
        assert!(volume_gain(k) > volume_gain(k - 1), "louder at {}", k);
    }
    for k in 2..=VOLUME_MAX {
        let db = 20.0 * (volume_gain(k) / volume_gain(k - 1)).log10();
        assert!((db - 3.0).abs() < 0.05, "{} to {}: {} dB", k - 1, k, db);
    }
    // a key press: one step, a tick to hear it by, and a message that says
    // where the volume is, in every language
    for l in Lang::ALL {
        lang::MISSED.with(|m| m.borrow_mut().clear());
        g.lang = l;
        g.volume = VOLUME_MAX;
        g.sounds.clear();
        g.time += 1.0; // (the same tick twice within 30 ms plays once)
        g.handle(Action::Volume(-1));
        assert_eq!(g.volume, VOLUME_MAX - 1);
        assert!(g.heard(Sfx::UiMove), "{:?}: a tick", l);
        let said = g
            .messages
            .last()
            .map(|m| m.text.clone())
            .unwrap_or_default();
        assert!(said.contains("9/10"), "{:?}: {}", l, said);
        assert!(missed().is_empty(), "{:?}: {:#?}", l, missed());
        if l != Lang::En {
            assert!(said != "Volume: 9/10.", "{:?}: not translated: {}", l, said);
        }
    }
    g.lang = Lang::En;
    // down to silence and no further, up to full and no further
    for _ in 0..15 {
        g.handle(Action::Volume(-1));
    }
    assert_eq!(g.volume, 0);
    assert_eq!(g.volumes(), (0.0, 0.0));
    for _ in 0..15 {
        g.handle(Action::Volume(1));
    }
    assert_eq!(g.volume, VOLUME_MAX);
    // it works together with the sound setting (V): effects only, quieter
    g.handle(Action::Volume(-3));
    g.handle(Action::Sound);
    let (m, e) = g.volumes();
    assert_eq!(m, 0.0, "no music");
    assert!(e > 0.0 && e < 1.0, "quieter effects ({})", e);
    // and it stays when the next life begins
    let v = g.volume;
    g.mode = Mode::GameOver;
    g.dead_t = 2.0;
    g.handle(Action::Confirm);
    assert_eq!(g.mode, Mode::Title);
    assert_eq!(g.volume, v);
}

#[test]
fn the_engine_obeys_the_volume() {
    use crate::audio::{sfx, Cmd, Engine, Mood, Sfx, Surface};
    use crate::game::volume_gain;
    // the same step at two volumes: the quiet one is as much quieter as the
    // volume says
    let level = |gain: f32| -> f32 {
        let mut e = Engine::new(3);
        e.command(Cmd::Mood(Mood::Silent));
        e.command(Cmd::Volume(gain, gain));
        for _ in 0..22_050 {
            e.frame(); // let the volume settle
        }
        e.command(Cmd::Play(Box::new(sfx::voice(Sfx::Step(Surface::Soft), 4))));
        let mut sum = 0.0f32;
        for _ in 0..22_050 {
            let (l, r) = e.frame();
            sum += l * l + r * r;
        }
        sum.sqrt()
    };
    let full = level(volume_gain(10));
    let part = level(volume_gain(7));
    let want = volume_gain(7);
    assert!(full > 0.0);
    assert!(
        (part / full - want).abs() < want * 0.1,
        "volume 7 should be {:.3} of full, was {:.3}",
        want,
        part / full
    );
    assert!(level(0.0) < 1e-4, "volume 0 is silent");
}

#[test]
fn steps_stay_soft_and_calm_however_fast_you_run() {
    use crate::audio::{Sfx, Surface};
    // every step is a soft sound: you hear it more than any other
    for s in [
        Surface::Soft,
        Surface::Hard,
        Surface::Wet,
        Surface::Wood,
        Surface::Mud,
        Surface::Sand,
    ] {
        let (peak, _, _) = peak_of(Sfx::Step(s));
        assert!(
            peak > 0.02 && peak < 0.1,
            "{:?} steps should be soft ({})",
            s,
            peak
        );
    }
    // running takes a tile every 0.12 s; the steps you hear are at most five
    // a second, even where the ground changes at every tile
    let mut g = new_game(Difficulty::Medium);
    g.sounds.clear();
    for k in 0..40 {
        g.time += 0.12;
        g.sound(Sfx::Step(if k % 2 == 0 {
            Surface::Soft
        } else {
            Surface::Wet
        }));
    }
    let n = g
        .sounds
        .iter()
        .filter(|s| matches!(s.sfx, Sfx::Step(_)))
        .count();
    assert!((15..=25).contains(&n), "{} steps in 4.8 s of running", n);
}

#[test]
fn the_soundtrack_has_a_file_for_every_piece_of_music() {
    use crate::audio::Mood;
    let dir = std::env::temp_dir().join(format!("umbra_vale_soundtrack_{}", std::process::id()));
    let n = crate::audio::soundtrack(dir.to_str().expect("a path"), 8.0).expect("the soundtrack");
    let list = std::fs::read_to_string(dir.join("tracks.txt")).expect("tracks.txt");
    // every mood of the music but silence has its piece, once
    let mut named: Vec<&str> = list.lines().filter_map(|l| l.split('|').nth(1)).collect();
    let mut moods: Vec<&str> = Mood::ALL
        .iter()
        .filter(|m| **m != Mood::Silent)
        .map(|m| m.name())
        .collect();
    named.sort();
    moods.sort();
    assert_eq!(named, moods);
    assert_eq!(n, moods.len());
    // and every file is as long as asked and not silent
    for l in list.lines() {
        let (file, name) = l.split_once('|').expect("file|name");
        let bytes = std::fs::read(dir.join(file)).expect(file);
        assert_eq!(bytes.len(), 44 + 8 * 44_100 * 4, "{}: wrong length", name);
        let heard = bytes[44..]
            .chunks(2)
            .any(|c| i16::from_le_bytes([c[0], c[1]]).abs() > 200);
        assert!(heard, "{} is silent", name);
    }
    std::fs::remove_dir_all(&dir).ok();
}

// ---------------------------------------------------------------------------
// Typing: a conversation comes onto the page the way a person types
// ---------------------------------------------------------------------------

/// The pause after each character of a page, sorted by what the character
/// is: a letter before a letter, a space, a comma, the end of a sentence.
fn pauses(page: &str, hand: crate::typist::Hand) -> [Vec<f32>; 4] {
    let ty = crate::typist::typed(page, 0, hand);
    let mut out: [Vec<f32>; 4] = Default::default();
    for w in ty.windows(2) {
        let ((t, c, _), (u, n, _)) = (w[0], w[1]);
        let k = match c {
            _ if c.is_alphabetic() && n.is_alphabetic() => 0,
            ' ' => 1,
            ',' => 2,
            '.' if n == ' ' => 3,
            _ => continue,
        };
        out[k].push(u - t);
    }
    out
}

fn median(v: &[f32]) -> f32 {
    let mut v = v.to_vec();
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// How unlike the gaps are: their deviation against their mean.
fn unevenness(v: &[f32]) -> f32 {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let var = v.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / v.len() as f32;
    var.sqrt() / mean
}

const TYPED_PAGE: &str = "Elder Maren waits by the well, as she always has. The lantern is dying, as everything here is dying. Go to her, and listen. She remembers the morning.";

#[test]
fn a_page_is_typed_the_way_a_person_types() {
    use crate::typist;
    let (_, hand) = crate::hear::speech(quest::Portrait::Maren);
    let [run, space, comma, stop] = pauses(TYPED_PAGE, hand);
    let (r, s, c, e) = (median(&run), median(&space), median(&comma), median(&stop));
    // the letters of a word come in a quick run, the next word takes a
    // moment to begin, a comma is a pause, the end of a sentence a breath
    assert!(r < 0.03, "a run of letters is slow: {r}");
    assert!(s > 1.5 * r, "a space is no pause: {s} against {r}");
    assert!(c > 2.0 * s, "a comma is no pause: {c} against {s}");
    assert!(
        e > 1.4 * c,
        "the end of a sentence is no breath: {e} against {c}"
    );
    // and no run of letters is clockwork
    assert!(unevenness(&run) > 0.15, "the keys come like clockwork");
    // the same page is always typed alike; the next page differently
    let once = typist::typed(TYPED_PAGE, 0, hand);
    assert_eq!(once, typist::typed(TYPED_PAGE, 0, hand));
    assert_ne!(once, typist::typed(TYPED_PAGE, 1, hand));
    // a capital wants the shift key, unless the shift key is still held
    use crate::audio::Key;
    let keys: Vec<Option<Key>> = "Go, THE"
        .chars()
        .scan(None, |prev, c| {
            let k = typist::key_of(c, *prev);
            *prev = Some(c);
            Some(k)
        })
        .collect();
    assert_eq!(
        keys,
        [
            Key::Capital,
            Key::Letter,
            Key::Mark,
            Key::Space,
            Key::Capital,
            Key::Letter,
            Key::Letter
        ]
        .map(Some)
    );
}

#[test]
fn everyone_types_in_a_hand_of_their_own() {
    use crate::audio::sfx::TYPEWRITERS;
    use crate::hear::{speech, typist_of, Speech};
    use quest::Portrait;
    let time = |p: Portrait| {
        let (_, hand) = speech(p);
        crate::typist::typed(TYPED_PAGE, 0, hand).last().unwrap().0
    };
    // the gods are slow, the one who tells the story is quick
    assert!(time(Portrait::Ysh) > 1.25 * time(Portrait::Lantern));
    // a child types in fits and starts, the ferryman evenly
    let run = |p: Portrait| unevenness(&pauses(TYPED_PAGE, speech(p).1)[0]);
    assert!(run(Portrait::Wren) > 1.5 * run(Portrait::Charon));
    // the sound gallery hears each typewriter in the hand of its typist
    for m in TYPEWRITERS {
        assert_eq!(speech(typist_of(m)).0, Speech::Types(m));
    }
}

#[test]
fn every_key_is_heard_as_it_is_typed() {
    use crate::audio::Sfx;
    use crate::typist;
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    let s = g.ctx_script(NpcId::Maren);
    g.start_dialogue(s);
    g.sounds.clear();
    let page = g.dialogue.as_ref().unwrap().script.pages[0].clone();
    let len = page.chars().count();
    let (_, hand) = crate::hear::speech(quest::Portrait::Maren);
    let ty = typist::typed(&page, 0, hand);
    // the keys that are heard: when, which, how hard
    let mut want = Vec::new();
    let (mut last, mut prev) = (f32::MIN, None);
    for &(t, c, before) in &ty {
        if let Some(k) = typist::key_of(c, prev) {
            if typist::heard(k, t - last) {
                last = t;
                want.push((t, k, typist::accent(before)));
            }
        }
        prev = Some(c);
    }
    let dt = 1.0 / 60.0;
    let t0 = g.time;
    let mut got = Vec::new();
    while (g.dialogue.as_ref().unwrap().shown as usize) < len {
        g.update(dt);
        let now = g.time - t0;
        // what is on the page is what has been typed by now
        let due = |t: f32| ty.iter().filter(|x| x.0 <= t).count();
        let shown = g.dialogue.as_ref().unwrap().shown as usize;
        assert!((due(now - 1e-3)..=due(now + 1e-3)).contains(&shown));
        for s in g.sounds.drain(..) {
            if let Sfx::Type(m, k) = s.sfx {
                assert_eq!(m, 2, "Elder Maren types on a machine of her own");
                // it plays a frame after its key, as every key does
                got.push((now - dt + s.wait, k, s.gain));
            }
        }
        assert!(now < 30.0, "the page is never typed");
    }
    assert_eq!(got.len(), want.len());
    for (a, b) in got.iter().zip(&want) {
        assert!(
            (a.0 - b.0).abs() < 1e-3,
            "a key is heard at {} instead of {}",
            a.0,
            b.0
        );
        assert_eq!(a.1, b.1);
        assert!((a.2 - b.2).abs() < 1e-4);
    }
    // keys struck after a pause are struck harder
    assert!(want.iter().any(|w| w.2 > 1.1) && want.iter().any(|w| w.2 == 1.0));
    // a quick reader has the rest of the page at once, and the keys stop
    let s = g.ctx_script(NpcId::Hester);
    g.dialogue = None;
    g.start_dialogue(s);
    for _ in 0..40 {
        g.update(dt);
    }
    g.input_lock = 0.0;
    g.handle(Action::Confirm);
    let d = g.dialogue.as_ref().unwrap();
    assert_eq!(d.shown as usize, d.script.pages[0].chars().count());
    g.sounds.clear();
    for _ in 0..60 {
        g.update(dt);
    }
    assert!(!g.sounds.iter().any(|s| matches!(s.sfx, Sfx::Type(..))));
}

#[test]
fn the_story_is_typed_too_and_the_cat_meows_once_a_page() {
    use crate::audio::Sfx;
    let dt = 1.0 / 60.0;
    // the story, the stones and the books are typed on a machine of their
    // own, and it is heard
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    g.start_dialogue(quest::intro_script("MEDIUM"));
    let mut keys = 0;
    for _ in 0..120 {
        g.update(dt);
        for s in g.sounds.drain(..) {
            if let Sfx::Type(m, _) = s.sfx {
                assert_eq!(m, 6, "the story is typed on another's machine");
                keys += 1;
            }
        }
    }
    let shown = g.dialogue.as_ref().unwrap().shown;
    assert!(shown > 30.0, "the story is not written out: {shown}");
    assert!(keys > 15, "the story is typed in silence: {keys} keys");
    for p in [quest::Portrait::Stone, quest::Portrait::Sun] {
        assert_eq!(crate::hear::speech(p).0, crate::hear::Speech::Types(6));
    }
    // the cat only meows
    let s = g.ctx_script(NpcId::Soot);
    let pages = s.pages.len();
    g.dialogue = None;
    g.start_dialogue(s);
    g.sounds.clear();
    for _ in 0..pages {
        let mut meows = 0;
        for _ in 0..120 {
            g.update(dt);
            meows += g.sounds.iter().filter(|s| s.sfx == Sfx::Meow).count();
            assert!(!g.sounds.iter().any(|s| matches!(s.sfx, Sfx::Type(..))));
            g.sounds.clear();
        }
        assert_eq!(meows, 1);
        g.input_lock = 0.0;
        g.handle(Action::Confirm);
    }
}

#[test]
fn no_page_keeps_you_waiting() {
    let mut chars = 0;
    let mut secs = 0.0;
    for l in Lang::ALL {
        let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
        g.lang = l;
        let mut scripts: Vec<quest::Script> = [
            NpcId::Maren,
            NpcId::Ilse,
            NpcId::Tobin,
            NpcId::Wren,
            NpcId::Hart,
            NpcId::Pilgrim,
            NpcId::Hester,
            NpcId::Garrick,
            NpcId::Bram,
            NpcId::Charon,
            NpcId::Scarecrow,
            NpcId::LastShade,
        ]
        .into_iter()
        .map(|id| g.ctx_script(id))
        .collect();
        scripts.extend([
            quest::intro_script("MEDIUM"),
            quest::ysh_intro_script(),
            quest::dawn_script(7),
            quest::thirst_script(),
            quest::nhal_wake_script(),
            quest::nhal_final_script(true),
        ]);
        for s in scripts {
            g.dialogue = None;
            g.start_dialogue(s);
            let d = g.dialogue.as_ref().unwrap();
            let (_, hand) = crate::hear::speech(d.script.portrait);
            for (k, page) in d.script.pages.iter().enumerate() {
                let end = crate::typist::typed(page, k, hand)
                    .last()
                    .map_or(0.0, |x| x.0);
                assert!(end < 9.0, "{:?}: {:.1} s for {:?}", l, end, page);
                chars += page.chars().count();
                secs += end;
            }
        }
    }
    // about as fast as one reads
    let speed = chars as f32 / secs;
    assert!(
        (22.0..40.0).contains(&speed),
        "{speed:.1} characters a second"
    );
}

// ---------------------------------------------------------------------------
// The command line, the pause and the way out
// ---------------------------------------------------------------------------

#[test]
fn a_mistyped_option_is_said() {
    let check = |line: &str| {
        let args: Vec<String> = line.split_whitespace().map(|s| s.to_string()).collect();
        crate::check_args(&args)
    };
    // everything the README and the tools use
    for line in [
        "",
        "--256",
        "--truecolor --lang de",
        "--no-music --volume 6",
        "--mute",
        "--volume 0",
        "--volume 10",
        "--snapshot village out.txt 100 28 --truecolor --lang en",
        "--snapshot wild out.txt --seed 7 --cloak 2",
        "--record frames 100 28 --lang en",
        "--record",
        "--sound-gallery sounds.wav",
        "--sound-files sounds",
        "--soundtrack dir 60",
        "--lang ru_RU.UTF-8",
    ] {
        assert_eq!(check(line), Ok(()), "{}", line);
    }
    for line in [
        "--mut",
        "-x",
        "de",
        "--lang",
        "--lang fr",
        "--volume",
        "--volume 11",
        "--volume loud",
        "--seed x",
        "--mute now",
        "--soundtrack dir 60 extra",
    ] {
        assert!(check(line).is_err(), "{}", line);
    }
}

/// Whitespace as one space: a text wrapped over lines, read as one text.
fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The rows of the screen after a few frames of the game as it is.
fn screen_rows(g: &mut Game, cols: i32, rows: i32) -> Vec<String> {
    use crate::render::Renderer;
    use crate::term::Screen;
    let mut scr = Screen::new(cols, rows, ColorMode::TrueColor);
    let mut r = Renderer::new();
    for _ in 0..3 {
        g.update(1.0 / 30.0);
        r.draw(g, &mut scr);
        g.apply_seen(&r.seen);
    }
    scr.text_rows()
}

/// Q asks once in the middle of a journey (W and A are beside it, and
/// nothing is saved); on the title, after a death and with Ctrl+C the game
/// ends at once.
#[test]
fn q_asks_once_before_a_journey_ends() {
    let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
    g.handle(Action::Quit);
    assert!(g.quit, "the title has nothing to lose");

    let mut g = new_game(Difficulty::Medium);
    g.handle(Action::Quit);
    assert!(!g.quit, "the first Q only asks");
    assert!(g.quit_t > 0.0);
    // the question stands over the picture, in the player's language
    g.lang = Lang::De;
    let rows = screen_rows(&mut g, 100, 28);
    let shown = norm(&rows.join(" "));
    assert!(
        shown.contains(&norm(&lang::tr(Lang::De, QUIT_QUESTION))),
        "quit_t {} mode {:?}\n{}",
        g.quit_t,
        g.mode,
        rows.join("\n")
    );
    // and on a screen too small for the game
    let shown = norm(&screen_rows(&mut g, 40, 10).join(" "));
    assert!(shown.contains(&norm(&lang::tr(Lang::De, QUIT_QUESTION))));
    // any other key takes it back
    g.handle(Action::Move(0, 1));
    assert_eq!(g.quit_t, 0.0);
    g.handle(Action::Quit);
    assert!(!g.quit, "after it was taken back, Q asks again");
    // it runs out
    for _ in 0..((QUIT_ASK + 0.5) * 30.0) as usize {
        g.update(1.0 / 30.0);
    }
    assert_eq!(g.quit_t, 0.0);
    g.handle(Action::Quit);
    assert!(!g.quit);
    g.handle(Action::Quit);
    assert!(g.quit, "the second Q ends the game");

    let mut g = new_game(Difficulty::Medium);
    g.handle(Action::QuitNow);
    assert!(g.quit, "Ctrl+C ends at once");

    let mut g = new_game(Difficulty::Medium);
    g.player.hp = 0;
    g.update(1.0 / 30.0);
    assert_eq!(g.mode, Mode::GameOver);
    g.handle(Action::Quit);
    assert!(g.quit, "after a death there is nothing to lose");
}

/// P holds the world still: no time passes, no step is taken, the flame does
/// not burn and nothing moves, until P (or E, Space or Esc) lets it go on. A
/// window nobody looks at holds it too, and takes no keys.
#[test]
fn the_world_waits_while_paused() {
    let state = |g: &Game| {
        (
            g.play_time,
            g.time,
            g.player.fuel,
            (g.player.x, g.player.y),
            g.creatures
                .iter()
                .map(|c| (c.x, c.y, c.alive))
                .collect::<Vec<_>>(),
        )
    };
    let mut g = new_game(Difficulty::Medium);
    for _ in 0..30 {
        g.update(1.0 / 30.0);
    }
    g.handle(Action::Pause);
    assert!(g.paused);
    let before = state(&g);
    for _ in 0..300 {
        g.update(1.0 / 30.0);
    }
    for a in [
        Action::Move(1, 0),
        Action::Move(0, 1),
        Action::Flare,
        Action::Inventory,
    ] {
        g.handle(a);
        g.update(1.0 / 30.0);
    }
    assert_eq!(state(&g), before, "the world moved while it was paused");
    assert_eq!(g.mode, Mode::Playing);
    for l in Lang::ALL {
        g.lang = l;
        let shown = norm(&screen_rows(&mut g, 80, 24).join(" "));
        assert!(
            shown.contains(&norm(&lang::tr(l, "PAUSED   [P] go on"))),
            "{:?}: the pause is not shown",
            l
        );
    }
    g.handle(Action::Pause);
    assert!(!g.paused);
    for _ in 0..30 {
        g.update(1.0 / 30.0);
    }
    assert!(g.play_time > before.0, "the world goes on after the pause");
    for key in [Action::Confirm, Action::Cancel, Action::Dodge(0, 0)] {
        g.handle(Action::Pause);
        g.handle(key);
        assert!(!g.paused, "{:?} lets the world go on", key);
    }
    // a pause is for walking: a conversation waits for you anyway
    g.mode = Mode::Journal;
    g.handle(Action::Pause);
    assert!(!g.paused);
    g.mode = Mode::Playing;

    // nobody looking: no time passes, and a key moves nothing
    g.hold = true;
    let before = state(&g);
    g.handle(Action::Move(1, 0));
    for _ in 0..60 {
        g.update(1.0 / 30.0);
    }
    assert_eq!(state(&g), before);
    g.hold = false;
    g.update(1.0 / 30.0);
    assert!(g.play_time > before.0);
}

/// The journal and the help show everything, in full, on every screen and in
/// every language: what does not fit on a page is on the next one, and a line
/// too long for the panel is wrapped, never cut.
#[test]
fn the_journal_and_the_help_show_everything() {
    use crate::render::layout;
    use crate::ui::{help_pages, journal_pages};
    for l in Lang::ALL {
        for (cols, rows) in [(60, 17), (61, 18), (80, 24), (100, 28), (160, 50)] {
            let lay = layout(cols, rows);
            let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
            g.lang = l;
            g.debug_scene("journal2");
            let pages = journal_pages(&g, &lay);
            let width = ((lay.cols - 4).min(84) - 6) as usize;
            let height = ((lay.rows - 1).min(24) - 3) as usize;
            for p in &pages {
                assert!(
                    p.len() <= height,
                    "{:?} {}x{}: a page too long",
                    l,
                    cols,
                    rows
                );
                for (t, _) in p {
                    assert!(
                        lang::width(t) as usize <= width,
                        "{:?} {}x{}: too wide: {}",
                        l,
                        cols,
                        rows,
                        t
                    );
                }
            }
            let all = norm(
                &pages
                    .iter()
                    .flatten()
                    .map(|(t, _)| t.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            let mut want = vec![format!("> {}", lang::tr(l, &g.quest.objective()))];
            for q in Side::ALL {
                match g.quest.side(q) {
                    SideState::Done => want.push(format!("[x] {}", lang::tr(l, q.title()))),
                    SideState::Active => want.push(format!(
                        "[ ] {}: {}",
                        lang::tr(l, q.title()),
                        lang::tr(l, &g.quest.side_text(q, &g.inv))
                    )),
                    SideState::Unknown => {}
                }
            }
            for e in Egg::ALL {
                want.push(lang::tr(l, e.name()));
            }
            for w in want {
                assert!(
                    all.contains(&norm(&w)),
                    "{:?} {}x{}: the journal does not say: {}",
                    l,
                    cols,
                    rows,
                    w
                );
            }
            let help = help_pages(l, &lay);
            let width = ((lay.cols - 4).min(80) - 5) as usize;
            for p in &help {
                for (t, _) in p {
                    assert!(lang::width(t) as usize <= width, "{:?}: too wide: {}", l, t);
                }
            }
            let all = norm(
                &help
                    .iter()
                    .flatten()
                    .map(|(t, _)| t.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            for s in [
                "WASD / arrows  Move. Walk into things to talk, pray, strike or drink.",
                "P pause   Esc skip a conversation   Q quit (asks once)",
                "A glowing floor means a blow is coming there. Get off it. F: an arrow.",
                "THE LANTERN",
                "After Ysh: hunt, gather, fish, cook, and drink while there is water.",
            ] {
                assert!(
                    all.contains(&norm(&lang::tr(l, s))),
                    "{:?} {}x{}: the help does not say: {}",
                    l,
                    cols,
                    rows,
                    s
                );
            }
            if (cols, rows) == (100, 28) {
                assert_eq!(help.len(), 1, "{:?}: the help is one page at 100 x 28", l);
            }
        }
    }
}

/// The pages turn with E and the arrows; E on the last page closes, and J
/// closes from any page.
#[test]
fn the_pages_turn_and_the_last_one_closes() {
    let mut g = new_game(Difficulty::Medium);
    g.view = (60, 17);
    g.debug_scene("journal2");
    let n = g.panel_pages();
    assert!(n >= 3, "{} pages", n);
    for k in 1..n {
        g.handle(Action::Confirm);
        assert_eq!((g.mode, g.panel_page), (Mode::Journal, k));
    }
    g.handle(Action::Move(0, -1));
    assert_eq!(g.panel_page, n - 2);
    g.handle(Action::Move(1, 0));
    assert_eq!(g.panel_page, n - 1);
    g.handle(Action::Confirm);
    assert_eq!(g.mode, Mode::Playing, "E on the last page closes");
    g.handle(Action::Journal);
    assert_eq!((g.mode, g.panel_page), (Mode::Journal, 0));
    g.handle(Action::Confirm);
    g.handle(Action::Journal);
    assert_eq!(g.mode, Mode::Playing, "J closes from any page");
    // on a large screen the help is one page, and E closes it
    g.view = (100, 28);
    g.handle(Action::Help);
    assert_eq!((g.mode, g.panel_pages()), (Mode::Help, 1));
    g.handle(Action::Confirm);
    assert_eq!(g.mode, Mode::Playing);
}

/// What matters stays on the status rows of a narrow screen: food and water
/// in the open world, what is left of the rivers in the drought, and what a
/// great foe is doing right now.
#[test]
fn the_status_rows_keep_what_matters() {
    for l in Lang::ALL {
        let t = |s: &str| lang::tr(l, s);
        for (cols, rows) in [(60, 17), (70, 20), (80, 24), (100, 28)] {
            for scene in ["drought", "boss", "nhal"] {
                let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
                g.lang = l;
                g.debug_scene(scene);
                let text = screen_rows(&mut g, cols, rows);
                let hud = text[(rows - 3) as usize..].join("\n");
                let want: Vec<String> = match scene {
                    "drought" => {
                        let mut w = vec![t("FOOD"), t("WATER")];
                        if cols >= 70 {
                            let left = ((1.0 - g.drought) * 100.0).round() as i32;
                            w.push(t(&format!("RIVERS {}%", left)));
                        }
                        w
                    }
                    "boss" => {
                        let state = if g.boss.eye > 0.8 {
                            "its eye is open".to_string()
                        } else if g.echoes_alive() > 0 {
                            format!("eye shut - {} shadows walk [L]", g.echoes_alive())
                        } else {
                            format!(
                                "eye shut - braziers {}/4",
                                g.braziers.iter().filter(|b| b.lit).count()
                            )
                        };
                        vec![t(&state)]
                    }
                    _ => vec![t(&format!("urns {}/4 unbroken", g.nhal.urns_left()))],
                };
                for w in want {
                    assert!(
                        hud.contains(&w),
                        "{:?} {}x{} {}: the status rows do not show {}:\n{}",
                        l,
                        cols,
                        rows,
                        scene,
                        w,
                        hud
                    );
                }
            }
        }
    }
}

/// A message longer than its row is read to its end: while it is fresh it
/// takes the row above as well (on a narrow screen a very long one stands
/// over the foot of the picture), and after it gives that row back.
#[test]
fn a_long_message_is_read_to_its_end() {
    let long = "The last river tears free. Nhal thrashes in its shrinking pool. Soon it must rise to breathe.";
    for l in Lang::ALL {
        let mut g = new_game(Difficulty::Medium);
        g.lang = l;
        g.msg(long);
        let text = lang::tr(l, long);
        for (cols, rows) in [(60, 17), (80, 24), (100, 28)] {
            if let Some(m) = g.messages.last_mut() {
                m.age = 0.0;
            }
            // the status rows, and the foot of the picture above them
            let shown = screen_rows(&mut g, cols, rows);
            let hud = norm(&shown[(rows - 7) as usize..].join(" "));
            assert!(
                hud.contains(&norm(&text)),
                "{:?} {}x{}: the message is cut:\n{}",
                l,
                cols,
                rows,
                hud
            );
            if let Some(m) = g.messages.last_mut() {
                m.age = 5.5;
            }
            let shown = screen_rows(&mut g, cols, rows);
            assert!(
                shown[(rows - 2) as usize].trim_start().starts_with('>'),
                "{:?} {}x{}: the task does not come back",
                l,
                cols,
                rows
            );
        }
    }
}

/// The last lines of the story are never cut short, however small the
/// screen, in every ending and every language.
#[test]
fn the_ending_is_told_in_full_on_a_small_screen() {
    for l in Lang::ALL {
        for kind in [0u8, 1, 2] {
            for (cols, rows) in [(60, 17), (80, 24)] {
                let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
                g.lang = l;
                g.debug_scene("ending2");
                g.ending_kind = kind;
                g.ending_t = g.ending_done() + 1.0;
                let shown = norm(&screen_rows(&mut g, cols, rows).join(" "));
                for line in g.ending_lines() {
                    assert!(
                        shown.contains(&norm(&lang::tr(l, line))),
                        "{:?} ending {} {}x{}: cut: {}",
                        l,
                        kind,
                        cols,
                        rows,
                        line
                    );
                }
            }
        }
    }
}

/// No name in the pack is cut short: where two columns are too narrow for
/// the names, the pack is one column that scrolls.
#[test]
fn every_name_in_the_pack_is_whole() {
    for l in Lang::ALL {
        let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
        g.lang = l;
        g.debug_scene("inventory");
        for it in [
            Item::Locket,
            Item::MothCharm,
            Item::BarrowKey,
            Item::Nightcap,
            Item::StarIron,
            Item::RustyPick,
            Item::Shovel,
            Item::TobinsLedger,
            Item::BramsAxe,
            Item::HuntingBow,
            Item::WoodsmanFlask,
            Item::PilgrimCompass,
            Item::SilverHairpin,
            Item::Starglass,
            Item::Waterskin,
            Item::SilverKnife,
            Item::CharonsOar,
        ] {
            g.inv.add(it, 1);
        }
        for (cols, rows) in [(60, 17), (80, 24), (100, 28)] {
            for sel in 0..g.inv.items.len() {
                g.inv_sel = sel;
                let want = format!("> {}", lang::tr(l, g.inv.items[sel].0.name()));
                let shown = screen_rows(&mut g, cols, rows);
                assert!(
                    shown.iter().any(|r| r.contains(&want)),
                    "{:?} {}x{}: cut in the pack: {}",
                    l,
                    cols,
                    rows,
                    want
                );
            }
        }
    }
}

/// Wrapping keeps every word, in order, and no line is wider than asked; a
/// word longer than a line is broken.
#[test]
fn wrapping_keeps_every_word() {
    let text = "Die Flamme ist zu schwach, um die Laterne zu öffnen. Stell dich zu einer \
                brennenden Feuerschale: ihr bleiches Feuer leiht dir Licht. \
                Donaudampfschifffahrtsgesellschaftskapitän.";
    for width in 10..90 {
        for indent in [0, 2, 4] {
            let lines = crate::ui::wrap_indent(text, width, indent);
            for l in &lines {
                assert!(
                    lang::width(l) as usize <= width,
                    "{} > {}: {}",
                    l,
                    width,
                    text
                );
            }
            let joined: String = lines.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
            assert_eq!(joined.replace(' ', ""), text.replace(' ', ""));
        }
    }
}

/// The shadow ray as v1.1.0 marched it, step by step, every step looked at:
/// what the faster march has to come out as, to the last bit.
#[allow(clippy::too_many_arguments)]
fn shadow_as_it_was(
    map: &Map,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    end_tx: i32,
    end_ty: i32,
) -> f32 {
    use crate::engine::{ceil_i32, floor_i32};
    let cell = |q: f32| {
        let t = floor_i32(q);
        if t.unsigned_abs() < 1 << 23 {
            (t, t as f32, (t + 1) as f32)
        } else {
            (t, f32::NAN, f32::NAN)
        }
    };
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 1.0 {
        return 1.0;
    }
    let steps = ceil_i32(dist);
    let sx = dx / steps as f32;
    let sy = dy / steps as f32;
    let stx = floor_i32(x0 * 0.25);
    let sty = floor_i32(y0 * 0.25);
    let mut t = 1.0f32;
    let mut x = x0;
    let mut y = y0;
    let mut last: Option<(i32, i32)> = None;
    let mut last_op = 0.0f32;
    let (mut col, mut col_lo, mut col_hi) = (0, f32::NAN, f32::NAN);
    let (mut row, mut row_lo, mut row_hi) = (0, f32::NAN, f32::NAN);
    for _ in 0..steps {
        x += sx;
        y += sy;
        let (qx, qy) = (x * 0.25, y * 0.25);
        if !(qx >= col_lo && qx < col_hi) {
            (col, col_lo, col_hi) = cell(qx);
        }
        if !(qy >= row_lo && qy < row_hi) {
            (row, row_lo, row_hi) = cell(qy);
        }
        let (tx, ty) = (col, row);
        if tx == end_tx && ty == end_ty {
            break;
        }
        if tx == stx && ty == sty {
            continue;
        }
        if last != Some((tx, ty)) {
            last = Some((tx, ty));
            last_op = map.get(tx, ty).opacity();
        }
        let op = last_op;
        if op >= 1.0 {
            return 0.0;
        }
        if op > 0.0 {
            t *= 1.0 - op;
            if t < 0.03 {
                return 0.0;
            }
        }
    }
    t
}

/// A shadow ray looks at a tile once, when it comes into it, with the
/// tiles' opacity at hand in the shade grid: the light that comes through is
/// the very same as before, to the last bit, in every kind of place; and the
/// grid holds what the map says.
#[test]
fn the_shade_grid_changes_no_shadow() {
    use crate::engine::{floor_i32, Rng};
    let mut rng = Rng::new(0x5EED);
    let mut rays = 0;
    let mut lit = 0;
    for scene in [
        "dialogue",
        "forest",
        "glade",
        "mere",
        "isle",
        "hills",
        "tower",
        "blight",
        "gate",
        "barrow",
        "nave",
        "mine",
        "spire",
        "king",
        "mother",
        "burrower",
        "boss",
        "wild",
        "wildnight",
        "temple",
        "drought",
        "deep",
        "nhal",
        "lowfold",
        "lakebell",
        "camp",
        "chapel",
        "circle",
        "wtower",
        "meadow",
        "refuge",
        "heath",
        "fen",
    ] {
        let mut g = Game::new(Difficulty::Medium, ColorMode::TrueColor, 1.0);
        g.debug_scene(scene);
        let map = g.map();
        let (px, py) = (g.player.x, g.player.y);
        let (tx0, ty0, tx1, ty1) = (px - 18, py - 12, px + 18, py + 12);
        let mut f = world::ShadeGrid::default();
        map.shade_grid(&mut f, tx0, ty0, tx1, ty1);
        // the grid, against the map
        for ty in ty0 - 2..=ty1 + 2 {
            for tx in tx0 - 2..=tx1 + 2 {
                let inside = tx >= tx0 && tx <= tx1 && ty >= ty0 && ty <= ty1;
                let op = inside.then(|| map.get(tx, ty).opacity());
                assert_eq!(f.op_at(tx, ty).map(f32::to_bits), op.map(f32::to_bits));
            }
        }
        // rays as the renderer casts them, and odd ones: from far outside
        // the field, to tiles that are not their end, of every length
        let (cx, cy) = ((px * 4 + 2) as f32, (py * 4 + 2) as f32);
        for k in 0..6000 {
            let reach = [20.0, 70.0, 160.0][k % 3];
            let (x0, y0) = (cx + rng.spread(reach), cy + rng.spread(reach));
            let (x1, y1) = (cx + rng.spread(reach), cy + rng.spread(reach));
            // to a pixel's middle; straight down or across (no step one way)
            let (x1, y1) = match k % 10 {
                0 | 5 => (x1.floor() + 0.5, y1.floor() + 0.5),
                3 => (x0, y1),
                7 => (x1, y0),
                _ => (x1, y1),
            };
            let (etx, ety) = if k % 7 == 0 {
                (
                    floor_i32(x1 * 0.25) + rng.range(-2, 3),
                    floor_i32(y1 * 0.25) + rng.range(-2, 3),
                )
            } else {
                (floor_i32(x1 * 0.25), floor_i32(y1 * 0.25))
            };
            let was = shadow_as_it_was(map, x0, y0, x1, y1, etx, ety);
            let plain = map.transmittance(None, x0, y0, x1, y1, etx, ety);
            let quick = map.transmittance(Some(&f), x0, y0, x1, y1, etx, ety);
            assert_eq!(
                (was.to_bits(), was.to_bits()),
                (plain.to_bits(), quick.to_bits()),
                "{}: ({}, {}) to ({}, {}), end ({}, {})",
                scene,
                x0,
                y0,
                x1,
                y1,
                etx,
                ety
            );
            rays += 1;
            lit += usize::from(plain > 0.0 && plain < 1.0);
        }
    }
    // the rays went through all kinds of shade, not only open air
    assert!(
        rays > 100_000 && lit > rays / 20,
        "{} rays, {} in part shade",
        rays,
        lit
    );
}
