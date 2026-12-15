//! Every sound the vale makes, as a recipe built the way the real thing
//! makes its sound: struck things ring in their modes, rubbing things stick
//! and slip, water is bubbles, fire crackles, cloth and wind are shaped
//! noise, and anything with a throat has a throat and a mouth.
//!
//! The recipes were tuned against measurements of real recordings
//! (footsteps, knocks, creaks, fire, water, bells, animals): where the
//! energy sits in the spectrum and how fast each sound dies away.
//!
//! Each time a sound plays it is varied a little (pitch, loudness, timing),
//! so a hundred footsteps never sound like one footstep a hundred times.

use super::synth::{hz, Layer, Rng, Voice};

/// What you walk on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// grass, moss, forest floor, heather
    Soft,
    /// stone, roads, floors
    Hard,
    /// shallow water, a ford, reeds
    Wet,
    /// planks: bridges, piers, the way through the fen
    Wood,
    /// bog and marsh
    Mud,
    /// sand, snow, ash
    Sand,
}

/// What you strike with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blade {
    Hands,
    Iron,
    Silver,
    Oar,
    Star,
}

/// What dies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// shades, the spawn and the shadows of Ysh: unmade, not killed
    Shadow,
    /// animals, the hollowed, the drowned
    Flesh,
    /// wights and husks: they fall apart
    Bone,
    /// moths, leeches, crawlers
    Small,
}

/// What a thing is made of (what you walk into, knock on or break).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matter {
    Stone,
    Wood,
    Metal,
    Glass,
    Leaves,
    Cloth,
}

/// What you pick up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    /// plants, food, feathers
    Soft,
    Coin,
    Paper,
    Glass,
    Metal,
    Stone,
    Wood,
}

/// Whose throat it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beast {
    Wolf,
    Bear,
    Boar,
    Fox,
    Deer,
    Rabbit,
    Bird,
    /// the hollowed, wights, the drowned, husks
    Undead,
    /// shades and the shadows of Ysh: no throat, only cold breath
    Shade,
    /// the Antlered Man
    Stag,
    /// the Barrow King
    King,
    /// the Mother of the Mere, the Burrower, the mimic, Ysh
    Giant,
    /// crawlers, leeches, the spawn: mandibles, not voices
    Vermin,
}

/// The kinds of key of a typewriter, by the sound they make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// a small letter or a digit: the type bar strikes
    Letter,
    /// a capital: the shift key lifts the type first, then the bar strikes
    Capital,
    /// the space bar: no letter, the carriage moves on
    Space,
    /// a full stop, a comma, any mark: a small slug strikes
    Mark,
}

/// The typewriters: everyone who speaks has one, and so has the story
/// itself (see hear.rs).
pub const TYPEWRITERS: [u8; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
const KEYS: [Key; 4] = [Key::Letter, Key::Capital, Key::Space, Key::Mark];

/// A sound effect. The game queues these; the audio engine plays them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Step(Surface),
    /// walking into something
    Bump(Matter),
    /// a blow against something that may give way
    Strike(Matter),
    UiMove,
    UiOpen,
    UiClose,
    UiConfirm,
    Page,
    /// a key of a typewriter as someone's words are typed: whose machine,
    /// and which kind of key
    Type(u8, Key),
    Talk,
    Meow,
    Swing(Blade),
    Hit(Blade),
    HitShadow,
    Hurt,
    HurtHeavy,
    Kill(Body),
    BossDeath,
    /// a threat: it has seen you, or it is about to strike hard
    Growl(Beast),
    /// it is hurt
    Yelp(Beast),
    /// its attack
    Snap(Beast),
    /// birds take wing
    Flutter,
    /// the ground trembles before a blow from below or above
    Telegraph,
    Dodge,
    Flare,
    Fizzle,
    LanternLow,
    LanternOut,
    Pray,
    ShrineLight,
    Brazier,
    Swallow,
    Pickup(Stuff),
    Treasure,
    Secret,
    QuestDone,
    Discover,
    Chest,
    Dig,
    Mine,
    Crumble,
    Door,
    Lock,
    Portal,
    Bell,
    BellFar,
    Cast,
    Bite,
    Catch,
    Escape,
    Drink,
    Eat,
    Herb,
    Hunger,
    Thirst,
    FireStart,
    Cook,
    Bow,
    ArrowHit,
    Splash,
    Equip(Blade),
    EyeOpen,
    Roar,
    Groan,
    Shriek,
    UrnCrack,
    UrnBreak,
    Drain,
    Death,
    Begin,
    Dawn,
    Moth,
    Row,
}

impl Sfx {
    /// One of each, for the sound gallery and the tests.
    pub fn all() -> Vec<(&'static str, Sfx)> {
        use Sfx::*;
        vec![
            ("Steps on grass", Step(Surface::Soft)),
            ("Steps on stone", Step(Surface::Hard)),
            ("Steps in shallow water", Step(Surface::Wet)),
            ("Steps on planks", Step(Surface::Wood)),
            ("Steps in the bog", Step(Surface::Mud)),
            ("Steps on sand", Step(Surface::Sand)),
            ("Walking into a wall", Bump(Matter::Stone)),
            ("Knocking on a door", Bump(Matter::Wood)),
            ("An anvil", Bump(Matter::Metal)),
            ("A window pane", Bump(Matter::Glass)),
            ("A bush", Bump(Matter::Leaves)),
            ("A banner", Bump(Matter::Cloth)),
            ("A blow against rotten boards", Strike(Matter::Wood)),
            ("A blow against a cracked wall", Strike(Matter::Stone)),
            ("Menu: move", UiMove),
            ("Menu: open the pack", UiOpen),
            ("Menu: close", UiClose),
            ("Menu: confirm", UiConfirm),
            ("A page turns", Page),
            ("Someone turns to you", Talk),
            (
                "Typewriter: the story (and stones, books)",
                Type(6, Key::Letter),
            ),
            ("Typewriter: Tobin", Type(0, Key::Letter)),
            ("Typewriter: the Grey Hart", Type(1, Key::Letter)),
            ("Typewriter: Elder Maren", Type(2, Key::Letter)),
            ("Typewriter: Bram", Type(3, Key::Letter)),
            ("Typewriter: Sister Ilse", Type(4, Key::Letter)),
            ("Typewriter: Hester, the Herbwife", Type(5, Key::Letter)),
            ("Typewriter: Wren", Type(7, Key::Letter)),
            ("Typewriter: a shade (muffled)", Type(8, Key::Letter)),
            ("Typewriter: a god", Type(9, Key::Letter)),
            (
                "Typewriter: a capital (the shift key)",
                Type(2, Key::Capital),
            ),
            ("Typewriter: the space bar", Type(2, Key::Space)),
            ("Typewriter: a mark", Type(2, Key::Mark)),
            ("Soot", Meow),
            ("Swing: bare hands", Swing(Blade::Hands)),
            ("Swing: grave iron", Swing(Blade::Iron)),
            ("Swing: silver knife", Swing(Blade::Silver)),
            ("Swing: Charon's oar", Swing(Blade::Oar)),
            ("Swing: star iron", Swing(Blade::Star)),
            ("Hit: bare hands", Hit(Blade::Hands)),
            ("Hit: grave iron", Hit(Blade::Iron)),
            ("Hit: silver knife", Hit(Blade::Silver)),
            ("Hit: Charon's oar", Hit(Blade::Oar)),
            ("Hit: star iron", Hit(Blade::Star)),
            ("A blow passes through a shadow", HitShadow),
            ("You are hurt", Hurt),
            ("A heavy blow hits you", HurtHeavy),
            ("A shade is unmade", Kill(Body::Shadow)),
            ("A beast falls", Kill(Body::Flesh)),
            ("Bones fall apart", Kill(Body::Bone)),
            ("Something small bursts", Kill(Body::Small)),
            ("A guardian falls", BossDeath),
            ("Wolf: growl", Growl(Beast::Wolf)),
            ("Wolf: yelp", Yelp(Beast::Wolf)),
            ("Wolf: bite", Snap(Beast::Wolf)),
            ("Bear: roar", Growl(Beast::Bear)),
            ("Bear: hurt", Yelp(Beast::Bear)),
            ("Boar: grunt", Growl(Beast::Boar)),
            ("Boar: squeal", Yelp(Beast::Boar)),
            ("Fox: bark", Growl(Beast::Fox)),
            ("Deer: bleat", Yelp(Beast::Deer)),
            ("Rabbit: squeak", Yelp(Beast::Rabbit)),
            ("Bird: squawk", Yelp(Beast::Bird)),
            ("Birds take wing", Flutter),
            ("The dead: groan", Growl(Beast::Undead)),
            ("The dead: hurt", Yelp(Beast::Undead)),
            ("The dead: a blow", Snap(Beast::Undead)),
            ("A shade: it has seen you", Growl(Beast::Shade)),
            ("A shade: its touch", Snap(Beast::Shade)),
            ("The Antlered Man: bellow", Growl(Beast::Stag)),
            ("The Barrow King raises his sword", Growl(Beast::King)),
            ("Something huge", Growl(Beast::Giant)),
            ("Crawlers: chitter", Growl(Beast::Vermin)),
            ("Crawlers: bite", Snap(Beast::Vermin)),
            ("The ground trembles", Telegraph),
            ("Dodge", Dodge),
            ("The lantern opens", Flare),
            ("The flame is too weak", Fizzle),
            ("The lantern gutters", LanternLow),
            ("The lantern goes out", LanternOut),
            ("Prayer at a shrine", Pray),
            ("A cold shrine is lit", ShrineLight),
            ("A brazier takes the flame", Brazier),
            ("Ysh swallows a brazier", Swallow),
            ("Pick up: a plant", Pickup(Stuff::Soft)),
            ("Pick up: coins", Pickup(Stuff::Coin)),
            ("Pick up: paper", Pickup(Stuff::Paper)),
            ("Pick up: glass", Pickup(Stuff::Glass)),
            ("Pick up: iron", Pickup(Stuff::Metal)),
            ("Pick up: a stone", Pickup(Stuff::Stone)),
            ("Pick up: wood", Pickup(Stuff::Wood)),
            ("Something precious", Treasure),
            ("A secret", Secret),
            ("A side quest is done", QuestDone),
            ("A place is found", Discover),
            ("A chest creaks open", Chest),
            ("Digging", Dig),
            ("A pick on star iron", Mine),
            ("A wall crumbles", Crumble),
            ("The stone gate opens", Door),
            ("A key turns, an iron door", Lock),
            ("Stairs into the dark", Portal),
            ("A bell", Bell),
            ("A bell under the lake", BellFar),
            ("Cast the line", Cast),
            ("A bite", Bite),
            ("A fish!", Catch),
            ("It got away", Escape),
            ("Drink", Drink),
            ("Eat", Eat),
            ("Chew bitterroot", Herb),
            ("Hunger", Hunger),
            ("Thirst", Thirst),
            ("Flint, steel, a campfire", FireStart),
            ("Cooking", Cook),
            ("The bow", Bow),
            ("An arrow hits", ArrowHit),
            ("A splash", Splash),
            ("Draw a blade", Equip(Blade::Iron)),
            ("Take up the oar", Equip(Blade::Oar)),
            ("The eye of Ysh opens", EyeOpen),
            ("Ysh", Roar),
            ("The dead answer", Groan),
            ("Nhal shrieks", Shriek),
            ("An urn cracks", UrnCrack),
            ("An urn bursts", UrnBreak),
            ("Nhal drinks", Drain),
            ("Death", Death),
            ("A new game", Begin),
            ("Dawn", Dawn),
            ("A moth at the glass", Moth),
            ("The ferry", Row),
        ]
    }

    /// Every sound there is, in every form it takes (for the table of
    /// levels and the tests).
    pub fn every() -> Vec<Sfx> {
        use Sfx::*;
        const SURFACES: [Surface; 6] = [
            Surface::Soft,
            Surface::Hard,
            Surface::Wet,
            Surface::Wood,
            Surface::Mud,
            Surface::Sand,
        ];
        const MATTERS: [Matter; 6] = [
            Matter::Stone,
            Matter::Wood,
            Matter::Metal,
            Matter::Glass,
            Matter::Leaves,
            Matter::Cloth,
        ];
        const BLADES: [Blade; 5] = [
            Blade::Hands,
            Blade::Iron,
            Blade::Silver,
            Blade::Oar,
            Blade::Star,
        ];
        const BODIES: [Body; 4] = [Body::Shadow, Body::Flesh, Body::Bone, Body::Small];
        const STUFF: [Stuff; 7] = [
            Stuff::Soft,
            Stuff::Coin,
            Stuff::Paper,
            Stuff::Glass,
            Stuff::Metal,
            Stuff::Stone,
            Stuff::Wood,
        ];
        const BEASTS: [Beast; 13] = [
            Beast::Wolf,
            Beast::Bear,
            Beast::Boar,
            Beast::Fox,
            Beast::Deer,
            Beast::Rabbit,
            Beast::Bird,
            Beast::Undead,
            Beast::Shade,
            Beast::Stag,
            Beast::King,
            Beast::Giant,
            Beast::Vermin,
        ];
        let mut v = Vec::with_capacity(160);
        v.extend(SURFACES.map(Step));
        v.extend(MATTERS.map(Bump));
        v.extend([Strike(Matter::Wood), Strike(Matter::Stone)]);
        v.extend([UiMove, UiOpen, UiClose, UiConfirm, Page, Talk, Meow]);
        for m in TYPEWRITERS {
            v.extend(KEYS.map(|k| Type(m, k)));
        }
        v.extend(BLADES.map(Swing));
        v.extend(BLADES.map(Hit));
        v.extend([HitShadow, Hurt, HurtHeavy]);
        v.extend(BODIES.map(Kill));
        v.push(BossDeath);
        v.extend(BEASTS.map(Growl));
        v.extend(BEASTS.map(Yelp));
        v.extend(BEASTS.map(Snap));
        v.extend([
            Flutter,
            Telegraph,
            Dodge,
            Flare,
            Fizzle,
            LanternLow,
            LanternOut,
            Pray,
            ShrineLight,
            Brazier,
            Swallow,
        ]);
        v.extend(STUFF.map(Pickup));
        v.extend([
            Treasure, Secret, QuestDone, Discover, Chest, Dig, Mine, Crumble, Door, Lock, Portal,
            Bell, BellFar, Cast, Bite, Catch, Escape, Drink, Eat, Herb, Hunger, Thirst, FireStart,
            Cook, Bow, ArrowHit, Splash,
        ]);
        v.extend(BLADES.map(Equip));
        v.extend([
            EyeOpen, Roar, Groan, Shriek, UrnCrack, UrnBreak, Drain, Death, Begin, Dawn, Moth, Row,
        ]);
        v
    }

    /// How long two of the same sound must lie apart (seconds), so that a
    /// held key or a crowd of foes does not turn into a buzz.
    pub fn spacing(self) -> f32 {
        match self {
            Sfx::Step(_) => 0.2,
            // the typist sets the pace of the keys (see typist.rs)
            Sfx::Type(..) => 0.0,
            Sfx::Bump(_) => 0.3,
            Sfx::UiMove => 0.03,
            Sfx::Growl(_) => 1.4,
            Sfx::Yelp(_) => 0.2,
            Sfx::Flutter => 0.8,
            Sfx::Telegraph => 0.3,
            Sfx::Moth => 0.5,
            Sfx::Hit(_) | Sfx::HitShadow | Sfx::Kill(_) => 0.04,
            _ => 0.06,
        }
    }
}

/// The layers a sound is made of, and its level (for tuning: each layer can
/// be heard and measured on its own).
#[cfg(test)]
pub fn layers(s: Sfx, seed: u32) -> (Vec<Layer>, f32) {
    let mut r = Rng::new(seed);
    let v = 1.0 + r.range(-0.05, 0.05);
    let _ = r.range(0.82, 1.0);
    let mut o: Vec<Layer> = Vec::with_capacity(16);
    let (_, gain) = build(s, &mut r, v, &mut o);
    (o, gain)
}

/// A stack of layers, a little varied, ready to play.
pub fn voice(s: Sfx, seed: u32) -> Voice {
    let mut r = Rng::new(seed);
    // a little life in every sound: pitch and loudness never quite repeat
    let v = 1.0 + r.range(-0.05, 0.05);
    let g = r.range(0.82, 1.0);
    let mut o: Vec<Layer> = Vec::with_capacity(16);
    let (send, gain) = build(s, &mut r, v, &mut o);
    Voice::new(o, send, gain * g, seed)
}

use Layer as L;

/// A mode of a struck thing: (how far above the lowest mode, how many
/// seconds it rings, how loud).
type Mode = (f32, f32, f32);

const WOOD: [Mode; 4] = [
    (1.0, 0.09, 1.0),
    (2.45, 0.05, 0.55),
    (4.3, 0.03, 0.35),
    (6.9, 0.02, 0.2),
];
const STONE: [Mode; 4] = [
    (1.0, 0.03, 1.0),
    (1.9, 0.02, 0.7),
    (3.3, 0.012, 0.45),
    (5.1, 0.008, 0.25),
];
/// a free bar of metal: a blade, a pick, a latch
const BAR: [Mode; 5] = [
    (1.0, 1.0, 1.0),
    (2.756, 0.7, 0.6),
    (5.404, 0.45, 0.4),
    (8.933, 0.28, 0.25),
    (13.34, 0.18, 0.12),
];
/// the frame of a typewriter, struck through its type bar
const TYPEBAR: [Mode; 4] = [
    (1.0, 0.05, 1.0),
    (2.31, 0.035, 0.6),
    (3.87, 0.025, 0.4),
    (5.62, 0.018, 0.25),
];
/// How loud one key is: a page is many keys.
const TYPING: f32 = 0.6;

/// A typewriter: how high it sounds, how heavy it is, how long its frame
/// rings, how loud it is, how much room it is heard in.
struct Typewriter {
    size: f32,
    weight: f32,
    ring: f32,
    level: f32,
    send: f32,
}

fn typewriter(k: u8) -> Typewriter {
    let (size, weight, ring, level, send) = match k {
        0 => (0.88, 1.15, 1.0, 0.895, 0.06),
        1 => (0.8, 1.2, 0.9, 0.92, 0.06),
        2 => (1.0, 1.0, 1.0, 0.99, 0.06),
        3 => (0.93, 1.1, 1.0, 1.06, 0.06),
        4 => (1.1, 0.9, 1.0, 1.12, 0.06),
        5 => (1.06, 0.95, 1.0, 0.98, 0.06),
        6 => (0.97, 1.05, 1.0, 1.0, 0.15),
        7 => (1.22, 0.8, 1.1, 1.08, 0.06),
        8 => (0.95, 0.7, 0.0, 1.08, 0.3),
        _ => (0.62, 1.5, 2.5, 0.97, 0.5),
    };
    Typewriter {
        size,
        weight,
        ring,
        level,
        send,
    }
}

/// A type bar strikes the paper on the roller: a hard tack, a dull knock in
/// the roller, the frame rings for a moment; then the carriage moves on a
/// notch.
fn type_bar(o: &mut Vec<Layer>, r: &mut Rng, m: &Typewriter, v: f32, hard: f32, at: f32) {
    let s = m.size * v;
    o.push(tick(3200.0 * s, 0.006, 1.8 * hard, at));
    o.push(
        L::pink()
            .bp(1500.0 * s, 1100.0 * s, 1.2)
            .at(at)
            .perc(0.0006, 0.018)
            .gain(1.4 * hard),
    );
    o.push(
        L::pink()
            .bp(420.0 * s, 300.0 * s, 1.1)
            .at(at)
            .perc(0.001, 0.03)
            .gain(0.9 * m.weight),
    );
    if m.ring > 0.0 {
        modal(o, r, 1250.0 * s, &TYPEBAR, 0.02, m.ring, at);
    }
    let notch = r.range(0.012, 0.02);
    o.push(tick(5200.0 * m.size, 0.004, 0.7, at + notch));
}

const GLASS: [Mode; 4] = [
    (1.0, 0.25, 1.0),
    (2.32, 0.18, 0.6),
    (4.25, 0.1, 0.35),
    (6.63, 0.06, 0.2),
];
const CERAMIC: [Mode; 4] = [
    (1.0, 0.06, 1.0),
    (1.83, 0.045, 0.7),
    (2.9, 0.03, 0.45),
    (4.4, 0.02, 0.25),
];
const BONE: [Mode; 3] = [(1.0, 0.04, 1.0), (2.3, 0.028, 0.6), (3.9, 0.018, 0.3)];
const COIN: [Mode; 4] = [
    (1.0, 0.14, 1.0),
    (1.52, 0.1, 0.7),
    (2.34, 0.07, 0.5),
    (3.51, 0.045, 0.3),
];
/// a small tuned bar: a chime
const CHIME: [Mode; 4] = [
    (1.0, 1.0, 1.0),
    (2.756, 0.35, 0.45),
    (5.404, 0.15, 0.25),
    (8.933, 0.07, 0.12),
];
/// a church bell: hum, prime, tierce, quint, nominal and the partials
/// above it, which are loud when it is struck and gone soon after
const BELL: [Mode; 11] = [
    (0.5, 6.0, 0.5),
    (1.0, 4.5, 0.8),
    (1.183, 3.4, 0.7),
    (1.506, 2.6, 0.35),
    (2.0, 2.4, 1.0),
    (2.514, 1.7, 0.5),
    (2.662, 1.5, 0.45),
    (3.011, 1.4, 0.6),
    (4.166, 0.9, 0.55),
    (5.433, 0.6, 0.4),
    (6.796, 0.4, 0.3),
];
/// a singing bowl
const BOWL: [Mode; 4] = [
    (1.0, 3.2, 1.0),
    (2.71, 2.2, 0.5),
    (5.15, 1.3, 0.25),
    (8.1, 0.7, 0.1),
];
/// the skin of a drum
const DRUM: [Mode; 4] = [
    (1.0, 0.35, 1.0),
    (1.594, 0.2, 0.5),
    (2.136, 0.15, 0.35),
    (2.653, 0.1, 0.2),
];

/// Something is struck: its modes ring and die away.
fn modal(
    o: &mut Vec<Layer>,
    r: &mut Rng,
    base: f32,
    modes: &[Mode],
    gain: f32,
    ring: f32,
    at: f32,
) {
    for &(ratio, secs, g) in modes {
        let f = base * ratio * (1.0 + r.bi() * 0.004);
        if f < 17_000.0 {
            o.push(
                L::sine(f)
                    .at(at)
                    .perc(0.0006, secs * ring)
                    .gain(gain * g)
                    .pan(r.bi() * 0.2),
            );
        }
    }
}

/// A bell or a bowl: every mode is two modes a hair apart (no bell is
/// perfectly round), so the sound slowly beats. (It takes every knob of a
/// bell on purpose, hence the many arguments.)
#[allow(clippy::too_many_arguments)]
fn beating(
    o: &mut Vec<Layer>,
    r: &mut Rng,
    base: f32,
    modes: &[Mode],
    gain: f32,
    ring: f32,
    at: f32,
    attack: f32,
) {
    for &(ratio, secs, g) in modes {
        let f = base * ratio;
        let split = r.range(0.0005, 0.0022);
        for side in [-1.0f32, 1.0] {
            o.push(
                L::sine(f * (1.0 + side * split))
                    .at(at)
                    .perc(attack, secs * ring)
                    .gain(gain * g * 0.5)
                    .pan(side * 0.35),
            );
        }
    }
}

/// The moment two things meet: a very short burst of noise, bright for hard
/// things, dull for soft ones.
fn tick(bright: f32, secs: f32, gain: f32, at: f32) -> Layer {
    L::noise()
        .bp(bright, bright * 0.6, 0.9)
        .at(at)
        .perc(0.0004, secs)
        .gain(gain)
}

/// Something passes through the air: noise whose pitch rises and falls.
fn whoosh(c0: f32, peak: f32, c1: f32, q: f32, rise: f32, fall: f32, gain: f32) -> Layer {
    L::pink()
        .bp3(c0, peak, c1, rise / (rise + fall), q)
        .swell(rise, fall)
        .gain(gain)
}

/// A blow lands on a body: a dull slap with weight behind it. What the ear
/// takes for the blow sits between 200 and 1500 Hz; the weight under it is
/// felt more than heard.
fn thud(o: &mut Vec<Layer>, v: f32, g: f32, at: f32) {
    // the slap
    o.push(
        L::pink()
            .bp(900.0 * v, 380.0, 0.8)
            .at(at)
            .perc(0.0008, 0.05)
            .gain(3.4 * g),
    );
    // the body under it
    o.push(
        L::pink()
            .bp(300.0 * v, 190.0, 1.2)
            .at(at)
            .perc(0.001, 0.07)
            .gain(1.7 * g),
    );
    // the weight
    o.push(
        L::sine(125.0 * v)
            .to(64.0, 0.07)
            .at(at)
            .perc(0.001, 0.07)
            .gain(0.09 * g),
    );
    // skin and cloth
    o.push(
        L::noise()
            .bp(2600.0, 1500.0, 0.8)
            .at(at)
            .perc(0.0004, 0.014)
            .gain(0.5 * g),
    );
}

/// A flame catches: the air rushes in.
fn whoomp(o: &mut Vec<Layer>, at: f32, size: f32) {
    o.push(
        L::pink()
            .bp3(220.0, 800.0, 280.0, 0.2, 0.9)
            .at(at)
            .swell(0.05, 0.5 * size)
            .gain(1.6 * size),
    );
    o.push(
        L::pink()
            .bp3(600.0, 2400.0, 700.0, 0.15, 0.9)
            .at(at)
            .swell(0.04, 0.4 * size)
            .gain(1.3 * size),
    );
    o.push(
        L::sine(125.0)
            .to(62.0, 0.4)
            .at(at)
            .perc(0.004, 0.4 * size)
            .gain(0.07 * size),
    );
}

/// A throat and a mouth: glottal pulses through three formants.
struct Vox {
    f0: f32,
    /// the pitch on the way (0 = straight from `f0` to `f1`), and when
    top: f32,
    pos: f32,
    f1: f32,
    len: f32,
    rise: f32,
    jitter: f32,
    breath: f32,
    mouth: [(f32, f32, f32); 3],
    gain: f32,
    at: f32,
    seed: u32,
    trem: (f32, f32),
}

fn vox(o: &mut Vec<Layer>, v: &Vox) {
    for &(f, q, g) in v.mouth.iter() {
        if g <= 0.0 {
            continue;
        }
        let mut l = L::throat(v.f0, v.jitter, v.breath)
            .to(v.f1, v.len)
            .bp(f, f, q)
            .at(v.at)
            .swell(v.rise, (v.len - v.rise).max(0.02))
            .gain(v.gain * g)
            .seed(v.seed);
        if v.top > 0.0 {
            l = l.via(v.top, v.pos);
        }
        if v.trem.1 > 0.0 {
            l = l.trem(v.trem.0, v.trem.1);
        }
        o.push(l);
    }
}

/// Breath without a voice (a gasp, a whisper, a hiss): noise through a
/// mouth.
fn breath(o: &mut Vec<Layer>, mouth: &[(f32, f32, f32)], rise: f32, fall: f32, gain: f32, at: f32) {
    for &(f, q, g) in mouth {
        o.push(
            L::pink()
                .bp(f, f, q)
                .at(at)
                .swell(rise, fall)
                .gain(gain * g),
        );
    }
}

/// The throats of the vale: (pitch, jitter, breath, mouth, seconds, level,
/// how low it growls, how high it cries).
struct Throat {
    f0: f32,
    jitter: f32,
    breath: f32,
    mouth: [(f32, f32, f32); 3],
    len: f32,
    level: f32,
    fry: f32,
    pain: f32,
}

fn throat_of(b: Beast) -> Throat {
    let t = |f0, jitter, breath, mouth, len, level, fry, pain| Throat {
        f0,
        jitter,
        breath,
        mouth,
        len,
        level,
        fry,
        pain,
    };
    match b {
        Beast::Wolf => t(
            120.0,
            0.2,
            0.6,
            [(650.0, 4.0, 1.0), (1500.0, 5.0, 0.7), (2600.0, 6.0, 0.3)],
            0.75,
            1.0,
            0.42,
            5.0,
        ),
        Beast::Bear => t(
            82.0,
            0.3,
            0.9,
            [(380.0, 3.5, 1.0), (900.0, 4.0, 0.7), (2100.0, 5.0, 0.25)],
            1.0,
            1.4,
            1.0,
            2.2,
        ),
        Beast::Boar => t(
            150.0,
            0.25,
            0.8,
            [(450.0, 4.0, 1.0), (900.0, 4.5, 0.7), (2000.0, 5.0, 0.3)],
            0.3,
            1.1,
            0.5,
            6.5,
        ),
        Beast::Fox => t(
            430.0,
            0.16,
            0.5,
            [(1000.0, 4.0, 1.0), (2100.0, 5.0, 0.6), (3300.0, 6.0, 0.3)],
            0.2,
            0.75,
            1.5,
            2.4,
        ),
        Beast::Deer => t(
            300.0,
            0.1,
            0.6,
            [(800.0, 4.0, 1.0), (1700.0, 5.0, 0.5), (2900.0, 6.0, 0.2)],
            0.3,
            0.7,
            1.0,
            2.0,
        ),
        Beast::Rabbit => t(
            1400.0,
            0.07,
            0.4,
            [(2400.0, 4.0, 1.0), (3800.0, 5.0, 0.5), (5600.0, 6.0, 0.2)],
            0.3,
            0.5,
            1.0,
            1.5,
        ),
        Beast::Bird => t(
            1100.0,
            0.2,
            0.3,
            [(2100.0, 4.0, 1.0), (3400.0, 5.0, 0.6), (5200.0, 6.0, 0.2)],
            0.35,
            0.5,
            1.0,
            1.8,
        ),
        Beast::Undead => t(
            95.0,
            0.2,
            1.4,
            [(480.0, 4.0, 1.0), (880.0, 5.0, 0.6), (2400.0, 6.0, 0.15)],
            0.9,
            0.8,
            0.9,
            1.35,
        ),
        Beast::Stag => t(
            76.0,
            0.26,
            0.9,
            [(300.0, 3.5, 1.0), (760.0, 4.0, 0.7), (1800.0, 5.0, 0.25)],
            1.2,
            1.3,
            1.0,
            1.6,
        ),
        Beast::King => t(
            66.0,
            0.2,
            1.2,
            [(400.0, 4.0, 1.0), (800.0, 5.0, 0.5), (2200.0, 6.0, 0.15)],
            1.1,
            1.0,
            1.0,
            1.25,
        ),
        _ => t(
            44.0,
            0.33,
            1.0,
            [(190.0, 3.0, 1.0), (500.0, 4.0, 0.7), (1150.0, 5.0, 0.3)],
            1.3,
            1.5,
            1.0,
            1.5,
        ),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Cry {
    Threat,
    Pain,
    Attack,
}

/// A cold breath with no throat behind it.
const HISS: [(f32, f32, f32); 3] = [(1700.0, 3.0, 1.0), (3400.0, 3.0, 0.7), (5600.0, 3.0, 0.4)];

fn cry(o: &mut Vec<Layer>, r: &mut Rng, v: f32, b: Beast, c: Cry) -> (f32, f32) {
    match b {
        Beast::Shade => {
            match c {
                Cry::Threat => {
                    breath(o, &HISS, 0.25, 0.4, 0.45, 0.0);
                    o.push(
                        L::sine(150.0 * v)
                            .to(112.0, 0.6)
                            .vib(5.0, 0.4)
                            .swell(0.3, 0.35)
                            .gain(0.05),
                    );
                }
                Cry::Pain => breath(o, &HISS, 0.01, 0.16, 0.5, 0.0),
                Cry::Attack => {
                    breath(o, &HISS, 0.015, 0.25, 0.6, 0.0);
                    o.push(L::sine(95.0).to(48.0, 0.3).perc(0.004, 0.3).gain(0.16));
                }
            }
            return (0.6, 0.8);
        }
        Beast::Vermin => {
            // mandibles: hard little clicks through a small hollow body
            let (rate, len) = match c {
                Cry::Threat => (55.0, 0.32),
                Cry::Pain => (90.0, 0.12),
                Cry::Attack => (120.0, 0.1),
            };
            o.push(
                L::crackle(rate)
                    .to(rate * 0.4, len)
                    .grain(0.5)
                    .bp(3200.0 * v, 3800.0, 5.0)
                    .swell(0.01, len)
                    .gain(0.8),
            );
            o.push(
                L::crackle(rate * 0.6)
                    .grain(0.4)
                    .bp(1900.0 * v, 2200.0, 4.0)
                    .swell(0.01, len)
                    .gain(0.5),
            );
            if c == Cry::Attack {
                o.push(
                    L::bubbles(40.0, 500.0, 1300.0)
                        .swell(0.002, 0.08)
                        .gain(0.35),
                );
            }
            return (0.2, 0.8);
        }
        _ => {}
    }
    let t = throat_of(b);
    let seed = 11 + r.u() % 1000;
    let base = Vox {
        f0: t.f0,
        top: 0.0,
        pos: 0.4,
        f1: t.f0,
        len: t.len,
        rise: 0.05,
        jitter: t.jitter,
        breath: t.breath,
        mouth: t.mouth,
        gain: 0.3 * t.level,
        at: 0.0,
        seed,
        trem: (0.0, 0.0),
    };
    match c {
        Cry::Threat => {
            // low and rough: the throat barely holds a pitch
            let f = t.f0 * t.fry * v;
            vox(
                o,
                &Vox {
                    f0: f * 0.9,
                    top: f * 1.1,
                    f1: f * 0.86,
                    rise: t.len * 0.25,
                    jitter: (t.jitter * 1.6).min(0.5),
                    ..base
                },
            );
            match b {
                Beast::Bear | Beast::Stag | Beast::Giant => {
                    o.push(
                        L::brown()
                            .lp(150.0, 90.0)
                            .swell(t.len * 0.3, t.len * 0.7)
                            .gain(0.5 * t.level),
                    );
                }
                Beast::King => {
                    // the sword comes up: iron sings against iron
                    o.push(
                        L::pink()
                            .bp(2600.0, 5200.0, 7.0)
                            .at(0.1)
                            .swell(0.25, 0.3)
                            .gain(0.7),
                    );
                    modal(o, r, 1250.0, &BAR, 0.03, 0.9, 0.55);
                }
                Beast::Fox => {
                    // a second bark
                    vox(
                        o,
                        &Vox {
                            f0: f * 1.05,
                            top: f * 1.2,
                            f1: f * 0.8,
                            at: t.len + 0.09,
                            rise: 0.02,
                            ..base
                        },
                    );
                }
                _ => {}
            }
        }
        Cry::Pain => {
            let f = t.f0 * t.pain * v;
            let len = (t.len * 0.38).clamp(0.09, 0.42);
            let m = t.mouth;
            vox(
                o,
                &Vox {
                    f0: f * 0.8,
                    top: f * 1.25,
                    pos: 0.3,
                    f1: f * 0.7,
                    len,
                    rise: 0.015,
                    jitter: t.jitter * 0.6,
                    // the mouth is open
                    mouth: [
                        (m[0].0 * 1.2, m[0].1, m[0].2),
                        (m[1].0 * 1.15, m[1].1, m[1].2),
                        (m[2].0 * 1.1, m[2].1, m[2].2 * 1.5),
                    ],
                    ..base
                },
            );
        }
        Cry::Attack => {
            let f = t.f0 * 1.3 * v;
            let len = (t.len * 0.3).clamp(0.08, 0.3);
            vox(
                o,
                &Vox {
                    f0: f * 1.2,
                    f1: f * 0.75,
                    len,
                    rise: 0.012,
                    ..base
                },
            );
            match b {
                Beast::Wolf | Beast::Fox | Beast::Bear | Beast::Boar | Beast::Giant => {
                    // teeth
                    o.push(tick(2200.0, 0.006, 0.5, len * 0.6));
                    modal(o, r, 1500.0, &BONE, 0.18, 1.0, len * 0.6);
                }
                Beast::Stag => {
                    // antlers
                    modal(o, r, 800.0, &BONE, 0.3, 1.6, 0.05);
                    o.push(whoosh(400.0, 1400.0, 600.0, 1.4, 0.05, 0.12, 0.8));
                }
                Beast::King => {
                    o.push(whoosh(700.0, 2400.0, 900.0, 2.2, 0.06, 0.14, 1.2));
                    modal(o, r, 900.0, &BAR, 0.06, 0.4, 0.12);
                }
                _ => o.push(whoosh(300.0, 900.0, 400.0, 1.2, 0.04, 0.1, 0.8)),
            }
        }
    }
    (0.3, 0.85)
}

fn build(s: Sfx, r: &mut Rng, v: f32, o: &mut Vec<Layer>) -> (f32, f32) {
    match s {
        Sfx::Step(Surface::Soft) => {
            // the heel sinks in, the blades give way, the toe follows: a
            // soft brush of a sound with only a little weight under it
            o.push(
                L::sine(90.0 * v)
                    .to(60.0, 0.05)
                    .perc(0.004, 0.05)
                    .gain(0.035),
            );
            o.push(L::pink().bp(330.0, 220.0, 1.0).perc(0.004, 0.05).gain(0.7));
            o.push(
                L::crackle(2200.0)
                    .to(400.0, 0.11)
                    .bp(1900.0 * v, 1300.0, 1.0)
                    .swell(0.008, 0.11)
                    .gain(3.0),
            );
            o.push(
                L::pink()
                    .bp(1300.0, 900.0, 0.8)
                    .swell(0.012, 0.08)
                    .gain(0.9),
            );
            o.push(
                L::crackle(1400.0)
                    .to(250.0, 0.08)
                    .bp(2200.0 * v, 1500.0, 1.0)
                    .at(0.075)
                    .swell(0.006, 0.07)
                    .gain(1.7),
            );
            // steps are the sound you hear most: they stay soft
            (0.03, 0.22)
        }
        Sfx::Step(Surface::Hard) => {
            // the heel: a dull tap and the sole's thud; then the toe, softer;
            // a little grit under it (a soft attack, so it never knocks)
            o.push(
                L::pink()
                    .bp(1700.0 * v, 1100.0, 1.3)
                    .perc(0.003, 0.02)
                    .gain(2.0),
            );
            o.push(
                L::pink()
                    .bp(520.0 * v, 300.0, 1.2)
                    .perc(0.003, 0.035)
                    .gain(0.7),
            );
            o.push(
                L::sine(160.0 * v)
                    .to(105.0, 0.03)
                    .perc(0.002, 0.025)
                    .gain(0.03),
            );
            o.push(
                L::crackle(1800.0)
                    .to(400.0, 0.04)
                    .bp(1800.0, 1300.0, 1.1)
                    .at(0.01)
                    .perc(0.003, 0.035)
                    .gain(1.0),
            );
            o.push(
                L::pink()
                    .bp(1400.0 * v, 900.0, 1.3)
                    .at(0.08)
                    .perc(0.004, 0.015)
                    .gain(1.0),
            );
            (0.2, 0.14)
        }
        Sfx::Step(Surface::Wet) => {
            // The sole slaps the shallow water and goes in: spray at once, the
            // water pushed aside under it, a few bubbles; the foot comes out
            // with a smaller splash and the drops fall. Everything starts at
            // once and dies away, a splash and not a whoosh.
            let lift = r.range(0.09, 0.11);
            o.push(
                L::pink()
                    .bp(1300.0 * v, 900.0, 0.9)
                    .perc(0.001, 0.025)
                    .gain(1.4),
            );
            o.push(
                L::crackle(3500.0)
                    .grain(0.25)
                    .to(600.0, 0.08)
                    .bp(3200.0 * v, 2200.0, 0.9)
                    .perc(0.002, 0.07)
                    .gain(3.0),
            );
            o.push(
                L::pink()
                    .bp(330.0 * v, 260.0, 1.2)
                    .perc(0.002, 0.05)
                    .gain(0.8),
            );
            o.push(
                L::sine(150.0 * v)
                    .to(75.0, 0.05)
                    .perc(0.002, 0.06)
                    .gain(0.05),
            );
            o.push(
                L::bubbles(60.0, 600.0, 2400.0)
                    .to(10.0, 0.12)
                    .at(0.015)
                    .perc(0.005, 0.12)
                    .gain(0.25),
            );
            o.push(
                L::crackle(2200.0)
                    .grain(0.25)
                    .to(400.0, 0.05)
                    .bp(2700.0 * v, 2000.0, 1.0)
                    .at(lift)
                    .perc(0.002, 0.04)
                    .gain(1.8),
            );
            o.push(
                L::pink()
                    .bp(900.0 * v, 700.0, 1.0)
                    .at(lift)
                    .perc(0.002, 0.03)
                    .gain(0.6),
            );
            o.push(
                L::crackle(180.0)
                    .to(40.0, 0.15)
                    .bp(4200.0, 3000.0, 0.8)
                    .at(0.05)
                    .perc(0.005, 0.15)
                    .gain(0.2),
            );
            (0.08, 0.233)
        }
        Sfx::Step(Surface::Wood) => {
            // a plank over a hollow: it knocks, and the space under it
            // answers
            let base = r.range(190.0, 250.0);
            modal(o, r, base, &WOOD, 0.14, 1.0, 0.0);
            o.push(tick(1700.0, 0.007, 1.3, 0.0));
            o.push(L::pink().bp(420.0, 260.0, 1.2).perc(0.001, 0.05).gain(1.1));
            o.push(L::sine(base * 0.5).perc(0.001, 0.05).gain(0.035));
            modal(o, r, base * 1.3, &WOOD, 0.06, 0.8, 0.08);
            o.push(tick(1500.0, 0.006, 0.5, 0.08));
            if r.f() < 0.25 {
                // a board complains
                o.push(
                    L::creak(r.range(60.0, 110.0), 0.25)
                        .to(r.range(90.0, 160.0), 0.12)
                        .bp(1500.0, 2100.0, 4.0)
                        .at(0.03)
                        .swell(0.02, 0.12)
                        .gain(0.12),
                );
            }
            (0.1, 0.16)
        }
        Sfx::Step(Surface::Mud) => {
            // the boot goes in with a squelch and comes out with a suck
            o.push(
                L::pink()
                    .bp3(300.0, 900.0, 350.0, 0.35, 2.2)
                    .swell(0.03, 0.14)
                    .gain(0.9),
            );
            o.push(
                L::bubbles(45.0, 260.0, 1300.0)
                    .to(6.0, 0.3)
                    .swell(0.01, 0.3)
                    .gain(0.35),
            );
            o.push(L::sine(95.0).to(60.0, 0.08).perc(0.006, 0.08).gain(0.04));
            o.push(
                L::pink()
                    .bp3(400.0, 1400.0, 2200.0, 0.8, 3.0)
                    .at(0.16)
                    .swell(0.05, 0.03)
                    .gain(0.55),
            );
            (0.05, 0.18)
        }
        Sfx::Step(Surface::Sand) => {
            // the grains grind against each other under the sole
            o.push(
                L::crackle(3500.0)
                    .to(700.0, 0.12)
                    .bp(1700.0 * v, 1200.0, 1.3)
                    .swell(0.01, 0.12)
                    .gain(2.6),
            );
            o.push(L::pink().bp(700.0, 420.0, 0.9).swell(0.01, 0.08).gain(0.6));
            o.push(L::sine(95.0).to(65.0, 0.04).perc(0.004, 0.04).gain(0.025));
            o.push(
                L::crackle(2200.0)
                    .to(450.0, 0.08)
                    .bp(1900.0, 1300.0, 1.3)
                    .at(0.08)
                    .swell(0.008, 0.07)
                    .gain(1.5),
            );
            (0.03, 0.19)
        }
        Sfx::Bump(m) => {
            match m {
                Matter::Stone => {
                    // a shoulder and a sleeve against a wall: dull, dead
                    o.push(
                        L::sine(110.0 * v)
                            .to(70.0, 0.05)
                            .perc(0.002, 0.06)
                            .gain(0.05),
                    );
                    o.push(
                        L::pink()
                            .bp(360.0 * v, 220.0, 1.1)
                            .perc(0.002, 0.06)
                            .gain(1.5),
                    );
                    o.push(L::pink().bp(1000.0, 650.0, 0.9).perc(0.002, 0.04).gain(1.2));
                    o.push(
                        L::pink()
                            .bp(1900.0, 1300.0, 0.8)
                            .swell(0.01, 0.06)
                            .gain(0.35),
                    );
                }
                Matter::Wood => {
                    // knuckles on a door: the panel knocks, the room behind
                    // it answers
                    let base = r.range(170.0, 220.0);
                    modal(o, r, base, &WOOD, 0.22, 1.5, 0.0);
                    o.push(tick(1500.0, 0.007, 2.2, 0.0));
                    o.push(L::pink().bp(330.0, 210.0, 1.3).perc(0.001, 0.07).gain(1.2));
                    o.push(L::sine(base * 0.5).perc(0.001, 0.08).gain(0.06));
                }
                Matter::Metal => {
                    o.push(tick(3500.0, 0.004, 1.2, 0.0));
                    modal(o, r, 760.0 * v, &BAR, 0.1, 0.6, 0.0);
                    o.push(L::pink().bp(420.0, 260.0, 1.2).perc(0.001, 0.05).gain(0.7));
                }
                Matter::Glass => {
                    o.push(tick(4200.0, 0.003, 0.5, 0.0));
                    modal(o, r, 2300.0 * v, &GLASS, 0.07, 0.7, 0.0);
                    o.push(L::pink().bp(480.0, 300.0, 1.2).perc(0.001, 0.03).gain(0.35));
                }
                Matter::Leaves => {
                    o.push(
                        L::crackle(2600.0)
                            .to(400.0, 0.22)
                            .bp(3000.0 * v, 2200.0, 0.6)
                            .swell(0.02, 0.22)
                            .gain(0.55),
                    );
                    o.push(
                        L::pink()
                            .bp(2200.0, 1500.0, 0.7)
                            .swell(0.03, 0.18)
                            .gain(0.2),
                    );
                }
                Matter::Cloth => {
                    o.push(whoosh(450.0, 1100.0, 500.0, 0.9, 0.03, 0.12, 0.9));
                    o.push(L::pink().bp(300.0, 200.0, 1.0).perc(0.004, 0.05).gain(0.4));
                }
            }
            (0.12, 0.75)
        }
        Sfx::Strike(m) => {
            match m {
                Matter::Wood => {
                    // boards: a crack, a groan, splinters
                    modal(o, r, 210.0 * v, &WOOD, 0.3, 1.5, 0.0);
                    o.push(tick(2400.0, 0.008, 1.8, 0.0));
                    o.push(L::pink().bp(360.0, 220.0, 1.2).perc(0.001, 0.08).gain(2.0));
                    o.push(
                        L::sine(100.0 * v)
                            .to(70.0, 0.06)
                            .perc(0.001, 0.07)
                            .gain(0.07),
                    );
                    for &(f, q, g) in [(1200.0, 4.0, 1.0), (2300.0, 5.0, 0.6)].iter() {
                        o.push(
                            L::creak(45.0, 0.3)
                                .to(90.0, 0.2)
                                .bp(f, f * 1.2, q)
                                .at(0.03)
                                .swell(0.02, 0.2)
                                .gain(0.3 * g)
                                .seed(4),
                        );
                    }
                    o.push(
                        L::crackle(700.0)
                            .to(60.0, 0.25)
                            .bp(2600.0, 1800.0, 1.0)
                            .at(0.02)
                            .swell(0.01, 0.25)
                            .gain(1.6),
                    );
                }
                _ => {
                    // stone: a dead knock, grit running down
                    o.push(tick(1500.0, 0.008, 2.0, 0.0));
                    modal(o, r, 620.0 * v, &STONE, 0.4, 1.3, 0.0);
                    o.push(L::pink().bp(340.0, 200.0, 1.2).perc(0.001, 0.08).gain(2.0));
                    o.push(L::sine(100.0).to(65.0, 0.06).perc(0.002, 0.07).gain(0.07));
                    o.push(
                        L::crackle(1100.0)
                            .to(80.0, 0.35)
                            .bp(1800.0, 1100.0, 0.9)
                            .at(0.03)
                            .swell(0.01, 0.35)
                            .gain(1.8),
                    );
                }
            }
            (0.25, 0.85)
        }
        Sfx::UiMove => {
            // a wooden bead on a string
            modal(o, r, 900.0 * v, &WOOD, 0.1, 0.5, 0.0);
            o.push(tick(2200.0, 0.003, 0.14, 0.0));
            (0.05, 0.8)
        }
        Sfx::UiOpen => {
            // the flap of a leather pack
            o.push(whoosh(700.0, 1800.0, 1000.0, 0.8, 0.03, 0.12, 0.6));
            o.push(
                L::crackle(1600.0)
                    .to(300.0, 0.14)
                    .bp(2600.0, 1800.0, 0.7)
                    .swell(0.02, 0.12)
                    .gain(0.22),
            );
            o.push(
                L::brown()
                    .lp(240.0, 120.0)
                    .at(0.02)
                    .perc(0.003, 0.05)
                    .gain(0.25),
            );
            (0.06, 0.8)
        }
        Sfx::UiClose => {
            o.push(whoosh(1000.0, 1500.0, 600.0, 0.8, 0.02, 0.09, 0.5));
            o.push(
                L::brown()
                    .lp(260.0, 120.0)
                    .at(0.07)
                    .perc(0.003, 0.06)
                    .gain(0.35),
            );
            o.push(tick(1300.0, 0.005, 0.12, 0.07));
            (0.06, 0.8)
        }
        Sfx::UiConfirm => {
            // the latch of the lantern
            o.push(tick(2800.0, 0.004, 0.3, 0.0));
            modal(o, r, 1900.0 * v, &BAR, 0.035, 0.16, 0.0);
            o.push(tick(2200.0, 0.004, 0.2, 0.055));
            modal(o, r, 1500.0 * v, &BAR, 0.025, 0.12, 0.055);
            (0.12, 0.8)
        }
        Sfx::Page => {
            o.push(
                L::pink()
                    .bp3(1800.0, 3600.0, 2200.0, 0.4, 0.8)
                    .swell(0.012, 0.07)
                    .gain(0.6),
            );
            o.push(
                L::crackle(2400.0)
                    .to(400.0, 0.08)
                    .bp(3300.0, 2400.0, 0.7)
                    .swell(0.01, 0.07)
                    .gain(0.25),
            );
            (0.08, 0.8)
        }
        Sfx::Talk => {
            // cloth: someone turns to you
            o.push(whoosh(600.0, 1300.0, 800.0, 0.9, 0.05, 0.15, 0.35));
            o.push(
                L::crackle(900.0)
                    .to(200.0, 0.2)
                    .bp(2200.0, 1600.0, 0.7)
                    .swell(0.04, 0.16)
                    .gain(0.1),
            );
            (0.08, 0.8)
        }
        Sfx::Type(k, key) => {
            // Everyone types on a machine of their own: a shade's is
            // muffled, a god's is huge and rings, the story's has a little
            // room around it.
            let m = typewriter(k);
            // no two keys are struck quite alike
            let hard = r.range(0.8, 1.15);
            match key {
                Key::Letter => type_bar(o, r, &m, v, hard, 0.0),
                Key::Mark => type_bar(o, r, &m, v * 1.08, hard * 0.8, 0.0),
                Key::Capital => {
                    // the shift key lifts the whole basket of type: a heavy
                    // clunk, then the letter
                    o.push(
                        L::pink()
                            .bp(210.0 * m.size * v, 150.0, 1.0)
                            .perc(0.002, 0.04)
                            .gain(1.4 * m.weight),
                    );
                    o.push(tick(900.0 * m.size, 0.012, 0.6, 0.0));
                    type_bar(o, r, &m, v, hard * 1.1, 0.03);
                }
                Key::Space => {
                    // the wide bar knocks, no letter strikes, and the
                    // carriage moves on a notch
                    o.push(
                        L::pink()
                            .bp(480.0 * m.size * v, 340.0, 1.0)
                            .perc(0.002, 0.035)
                            .gain(1.4 * m.weight),
                    );
                    o.push(tick(2400.0 * m.size * v, 0.005, 0.85 * hard, 0.0));
                    let notch = r.range(0.012, 0.02);
                    o.push(tick(5200.0 * m.size, 0.004, 0.7, notch));
                }
            }
            if k == 9 {
                o.push(L::sine(55.0).to(40.0, 0.12).perc(0.002, 0.12).gain(0.12));
            }
            (m.send, 0.6 * m.level * TYPING)
        }
        Sfx::Meow => {
            // mrrp: a rolled r, the pitch going up like a question
            vox(
                o,
                &Vox {
                    f0: 430.0 * v,
                    top: 560.0 * v,
                    pos: 0.5,
                    f1: 760.0 * v,
                    len: 0.3,
                    rise: 0.04,
                    jitter: 0.05,
                    breath: 0.35,
                    mouth: [(1150.0, 4.0, 1.0), (1950.0, 5.0, 0.7), (3100.0, 6.0, 0.3)],
                    gain: 0.4,
                    at: 0.0,
                    seed: 6,
                    trem: (27.0, 0.75),
                },
            );
            (0.1, 0.7)
        }
        Sfx::Swing(b) => {
            match b {
                Blade::Hands => {
                    o.push(whoosh(350.0, 900.0 * v, 450.0, 1.2, 0.04, 0.09, 0.8));
                    o.push(L::pink().lp(700.0, 300.0).swell(0.02, 0.06).gain(0.25));
                }
                Blade::Iron => {
                    o.push(whoosh(800.0, 2500.0 * v, 1000.0, 2.4, 0.05, 0.12, 1.5));
                    o.push(whoosh(1600.0, 4600.0 * v, 2000.0, 3.0, 0.05, 0.1, 0.5));
                }
                Blade::Silver => {
                    o.push(whoosh(1600.0, 4600.0 * v, 2300.0, 2.8, 0.025, 0.07, 1.4));
                    o.push(whoosh(2600.0, 7000.0, 3500.0, 3.0, 0.02, 0.05, 0.4));
                }
                Blade::Oar => {
                    o.push(whoosh(200.0, 800.0 * v, 280.0, 1.6, 0.1, 0.2, 1.6));
                    o.push(L::brown().lp(260.0, 120.0).swell(0.1, 0.18).gain(0.5));
                    o.push(
                        L::creak(40.0, 0.3)
                            .to(70.0, 0.2)
                            .bp(1300.0, 1700.0, 4.0)
                            .swell(0.06, 0.14)
                            .gain(0.05),
                    );
                }
                Blade::Star => {
                    o.push(whoosh(800.0, 2800.0 * v, 1100.0, 2.4, 0.05, 0.12, 1.5));
                    o.push(whoosh(1800.0, 5200.0 * v, 2300.0, 3.0, 0.05, 0.1, 0.5));
                    // star iron hums in the air
                    modal(o, r, 2900.0, &GLASS, 0.018, 1.6, 0.04);
                }
            }
            (0.12, 0.75)
        }
        Sfx::Hit(b) => {
            match b {
                Blade::Hands => {
                    thud(o, v, 0.85, 0.0);
                    // knuckles
                    o.push(
                        L::noise()
                            .bp(1100.0, 700.0, 1.0)
                            .perc(0.0005, 0.02)
                            .gain(0.6),
                    );
                }
                Blade::Iron => {
                    thud(o, v, 0.9, 0.0);
                    // the edge bites: a wet chop, and the blade rings a little
                    o.push(
                        L::noise()
                            .bp(3200.0, 1700.0, 1.0)
                            .perc(0.0005, 0.035)
                            .gain(1.1),
                    );
                    modal(o, r, 1150.0 * v, &BAR, 0.13, 0.14, 0.0);
                }
                Blade::Silver => {
                    thud(o, v, 0.6, 0.0);
                    // a thin blade: a quick, bright cut that sings
                    o.push(
                        L::noise()
                            .bp(4600.0, 2600.0, 1.2)
                            .perc(0.0005, 0.03)
                            .gain(0.9),
                    );
                    modal(o, r, 2300.0 * v, &BAR, 0.07, 0.25, 0.0);
                }
                Blade::Oar => {
                    // wood on a body: a hollow crack
                    modal(o, r, 240.0 * v, &WOOD, 0.3, 1.3, 0.0);
                    thud(o, v, 1.1, 0.0);
                    o.push(tick(1700.0, 0.008, 1.2, 0.0));
                }
                Blade::Star => {
                    thud(o, v, 0.9, 0.0);
                    modal(o, r, 1150.0 * v, &BAR, 0.12, 0.15, 0.0);
                    modal(o, r, 2800.0, &GLASS, 0.06, 1.5, 0.0);
                    // it flares where it lands
                    o.push(
                        L::crackle(2800.0)
                            .to(250.0, 0.2)
                            .bp(4200.0, 3000.0, 0.9)
                            .swell(0.004, 0.2)
                            .gain(1.4),
                    );
                }
            }
            (0.12, 0.9)
        }
        Sfx::HitShadow => {
            // like striking smoke
            o.push(whoosh(600.0, 2200.0, 900.0, 1.0, 0.03, 0.2, 0.8));
            o.push(L::pink().hp(2500.0).swell(0.02, 0.25).gain(0.18));
            o.push(
                L::sine(180.0 * v)
                    .to(120.0, 0.3)
                    .swell(0.03, 0.25)
                    .gain(0.05),
            );
            (0.5, 0.75)
        }
        Sfx::Hurt => {
            thud(o, v, 0.9, 0.0);
            o.push(whoosh(500.0, 1300.0, 700.0, 1.0, 0.01, 0.08, 0.4));
            // the breath is knocked out of you
            breath(
                o,
                &[(850.0, 4.0, 1.0), (1500.0, 5.0, 0.7), (2700.0, 5.0, 0.35)],
                0.02,
                0.17,
                0.5,
                0.03,
            );
            (0.12, 0.9)
        }
        Sfx::HurtHeavy => {
            thud(o, v, 1.15, 0.0);
            o.push(L::sine(70.0).to(38.0, 0.4).perc(0.002, 0.4).gain(0.11));
            o.push(L::pink().bp(210.0, 120.0, 1.0).perc(0.002, 0.3).gain(1.0));
            o.push(
                L::noise()
                    .bp(1700.0, 900.0, 1.0)
                    .perc(0.0005, 0.025)
                    .gain(0.75),
            );
            breath(
                o,
                &[(750.0, 4.0, 1.0), (1300.0, 5.0, 0.7), (2500.0, 5.0, 0.35)],
                0.03,
                0.3,
                0.6,
                0.04,
            );
            (0.2, 0.95)
        }
        Sfx::Kill(Body::Shadow) => {
            // it comes apart like smoke in rain
            o.push(
                L::pink()
                    .bp3(400.0, 1800.0, 4200.0, 0.5, 1.6)
                    .swell(0.2, 0.3)
                    .gain(1.0),
            );
            o.push(
                L::crackle(2500.0)
                    .to(150.0, 0.5)
                    .bp(5200.0, 4000.0, 0.8)
                    .swell(0.05, 0.5)
                    .gain(0.3),
            );
            o.push(
                L::throat(210.0 * v, 0.1, 2.0)
                    .to(90.0, 0.6)
                    .bp(900.0, 500.0, 3.0)
                    .swell(0.05, 0.5)
                    .gain(0.07),
            );
            (0.6, 0.8)
        }
        Sfx::Kill(Body::Flesh) => {
            thud(o, v, 1.0, 0.0);
            // the body meets the ground
            o.push(
                L::pink()
                    .bp(320.0, 170.0, 1.0)
                    .at(0.12)
                    .perc(0.004, 0.16)
                    .gain(2.2),
            );
            o.push(
                L::sine(80.0)
                    .to(48.0, 0.15)
                    .at(0.12)
                    .perc(0.004, 0.14)
                    .gain(0.08),
            );
            o.push(
                L::crackle(1600.0)
                    .to(200.0, 0.2)
                    .bp(2000.0, 1300.0, 0.9)
                    .at(0.13)
                    .swell(0.01, 0.2)
                    .gain(1.6),
            );
            // a last breath
            breath(
                o,
                &[(550.0, 3.0, 1.0), (1200.0, 4.0, 0.6)],
                0.06,
                0.35,
                0.4,
                0.1,
            );
            (0.2, 0.9)
        }
        Sfx::Kill(Body::Bone) => {
            for k in 0..6 {
                let t = k as f32 * 0.05 * r.range(0.7, 1.3);
                let g = 0.2 * (1.0 - k as f32 * 0.1);
                let base = r.range(900.0, 2000.0);
                modal(o, r, base, &BONE, g, 1.0, t);
                o.push(tick(2600.0, 0.004, g * 0.8, t));
            }
            o.push(L::pink().bp(1100.0, 500.0, 0.8).swell(0.03, 0.45).gain(0.4));
            o.push(
                L::crackle(1100.0)
                    .to(80.0, 0.5)
                    .bp(2400.0, 1600.0, 0.9)
                    .swell(0.02, 0.5)
                    .gain(1.3),
            );
            o.push(
                L::pink()
                    .bp(300.0, 170.0, 1.0)
                    .at(0.1)
                    .perc(0.004, 0.13)
                    .gain(0.9),
            );
            (0.3, 0.9)
        }
        Sfx::Kill(Body::Small) => {
            o.push(
                L::bubbles(60.0, 500.0, 1500.0)
                    .to(5.0, 0.1)
                    .swell(0.002, 0.12)
                    .gain(0.5),
            );
            o.push(
                L::noise()
                    .bp(1700.0 * v, 700.0, 1.2)
                    .perc(0.001, 0.05)
                    .gain(0.4),
            );
            o.push(
                L::crackle(1500.0)
                    .to(100.0, 0.15)
                    .bp(4200.0, 3000.0, 0.8)
                    .swell(0.004, 0.15)
                    .gain(0.2),
            );
            (0.15, 0.75)
        }
        Sfx::BossDeath => {
            o.push(L::sine(52.0).to(28.0, 2.2).perc(0.01, 2.4).gain(0.45));
            o.push(L::brown().lp(150.0, 55.0).swell(0.06, 2.2).gain(1.0));
            vox(
                o,
                &Vox {
                    f0: 70.0,
                    top: 0.0,
                    pos: 0.5,
                    f1: 34.0,
                    len: 1.8,
                    rise: 0.08,
                    jitter: 0.35,
                    breath: 1.2,
                    mouth: [(220.0, 3.0, 1.0), (520.0, 4.0, 0.6), (1100.0, 5.0, 0.25)],
                    gain: 0.3,
                    at: 0.0,
                    seed: 8,
                    trem: (0.0, 0.0),
                },
            );
            o.push(
                L::crackle(700.0)
                    .to(20.0, 2.2)
                    .bp(900.0, 700.0, 0.8)
                    .swell(0.05, 2.2)
                    .gain(0.6),
            );
            o.push(
                L::crackle(400.0)
                    .to(10.0, 2.0)
                    .bp(2600.0, 1800.0, 0.8)
                    .swell(0.05, 2.0)
                    .gain(0.3),
            );
            for _ in 0..5 {
                let t = r.range(0.2, 1.6);
                let base = r.range(260.0, 700.0);
                modal(o, r, base, &STONE, 0.25, 1.6, t);
            }
            (0.7, 0.95)
        }
        Sfx::Growl(b) => cry(o, r, v, b, Cry::Threat),
        Sfx::Yelp(b) => cry(o, r, v, b, Cry::Pain),
        Sfx::Snap(b) => cry(o, r, v, b, Cry::Attack),
        Sfx::Flutter => {
            let rate = r.range(13.0, 17.0);
            o.push(
                L::pink()
                    .bp(1500.0, 2200.0, 0.8)
                    .hp(500.0)
                    .trem(rate, 1.0)
                    .swell(0.05, 0.6)
                    .gain(1.0),
            );
            o.push(
                L::pink()
                    .bp(420.0, 320.0, 1.0)
                    .trem(rate, 1.0)
                    .swell(0.05, 0.5)
                    .gain(0.5),
            );
            for k in 0..2 {
                o.push(
                    L::sine(3100.0 * v)
                        .to(3900.0, 0.04)
                        .at(0.02 + k as f32 * 0.09)
                        .swell(0.008, 0.04)
                        .gain(0.06),
                );
            }
            (0.25, 0.8)
        }
        Sfx::Telegraph => {
            // the ground groans; stones knock together; grit starts to dance
            o.push(L::brown().lp(140.0, 300.0).swell(0.5, 0.25).gain(0.45));
            o.push(L::sine(48.0).to(70.0, 0.7).swell(0.5, 0.2).gain(0.1));
            o.push(
                L::pink()
                    .bp(240.0, 420.0, 1.2)
                    .trem(17.0, 0.6)
                    .swell(0.5, 0.25)
                    .gain(1.6),
            );
            for &(f, q, g) in [(330.0, 3.0, 1.0), (700.0, 3.0, 0.6)].iter() {
                o.push(
                    L::creak(14.0, 0.5)
                        .to(34.0, 0.7)
                        .bp(f, f * 1.2, q)
                        .swell(0.5, 0.2)
                        .gain(0.5 * g)
                        .seed(9),
                );
            }
            o.push(
                L::crackle(120.0)
                    .to(900.0, 0.7)
                    .bp(1400.0, 2200.0, 0.9)
                    .swell(0.55, 0.15)
                    .gain(1.6),
            );
            (0.2, 0.85)
        }
        Sfx::Dodge => {
            o.push(whoosh(500.0, 1700.0, 700.0, 1.0, 0.04, 0.12, 0.8));
            // boots on grit, then the landing
            o.push(
                L::crackle(2200.0)
                    .to(500.0, 0.1)
                    .bp(1900.0, 1300.0, 1.0)
                    .swell(0.01, 0.1)
                    .gain(1.3),
            );
            o.push(
                L::sine(130.0)
                    .to(80.0, 0.04)
                    .at(0.15)
                    .perc(0.002, 0.04)
                    .gain(0.04),
            );
            o.push(
                L::pink()
                    .bp(1250.0, 900.0, 2.0)
                    .at(0.15)
                    .perc(0.0005, 0.014)
                    .gain(1.8),
            );
            o.push(
                L::pink()
                    .bp(450.0, 280.0, 1.3)
                    .at(0.15)
                    .perc(0.001, 0.03)
                    .gain(1.0),
            );
            (0.1, 0.8)
        }
        Sfx::Flare => {
            // the shutter clacks open
            o.push(tick(3600.0, 0.004, 0.45, 0.0));
            modal(o, r, 1900.0, &BAR, 0.04, 0.1, 0.0);
            // the flame leaps
            whoomp(o, 0.01, 1.1);
            // the light pours out, from high to low
            o.push(L::pink().bp(6500.0, 650.0, 5.0).swell(0.02, 0.65).gain(1.0));
            o.push(L::pink().bp(9800.0, 980.0, 5.0).swell(0.02, 0.5).gain(0.4));
            o.push(
                L::sine(2600.0)
                    .to(300.0, 0.7)
                    .fm(1.5, 1.5, 0.0)
                    .perc(0.004, 0.6)
                    .gain(0.04),
            );
            // sparks
            o.push(
                L::crackle(260.0)
                    .to(20.0, 0.6)
                    .bp(4400.0, 3200.0, 0.9)
                    .swell(0.01, 0.6)
                    .gain(1.5),
            );
            (0.5, 0.9)
        }
        Sfx::Fizzle => {
            o.push(tick(3000.0, 0.004, 0.3, 0.0));
            o.push(
                L::pink()
                    .hp(1800.0)
                    .trem(28.0, 0.85)
                    .perc(0.004, 0.16)
                    .gain(0.5),
            );
            o.push(L::brown().bp(450.0, 250.0, 1.0).perc(0.004, 0.08).gain(0.5));
            (0.15, 0.8)
        }
        Sfx::LanternLow => {
            // the flame sputters; the glass ticks
            for k in 0..3 {
                let t = k as f32 * r.range(0.09, 0.13);
                o.push(
                    L::pink()
                        .bp(620.0, 380.0, 1.0)
                        .at(t)
                        .perc(0.004, 0.06)
                        .gain(1.3),
                );
                o.push(L::pink().hp(2200.0).at(t).perc(0.003, 0.04).gain(0.5));
            }
            o.push(
                L::crackle(90.0)
                    .to(10.0, 0.5)
                    .bp(4000.0, 2800.0, 0.9)
                    .swell(0.01, 0.5)
                    .gain(1.6),
            );
            modal(o, r, 2400.0, &GLASS, 0.04, 0.5, 0.32);
            (0.2, 0.85)
        }
        Sfx::LanternOut => {
            // a last gulp of flame, the wick hisses, the glass ticks as it
            // cools
            o.push(L::pink().bp(560.0, 240.0, 1.0).perc(0.005, 0.12).gain(2.0));
            o.push(
                L::pink()
                    .bp(3600.0, 1800.0, 0.8)
                    .swell(0.01, 0.55)
                    .gain(1.0),
            );
            o.push(
                L::crackle(300.0)
                    .to(10.0, 0.5)
                    .bp(4200.0, 3000.0, 0.9)
                    .swell(0.01, 0.5)
                    .gain(1.3),
            );
            modal(o, r, 2700.0, &GLASS, 0.03, 0.5, 0.5);
            modal(o, r, 3100.0, &GLASS, 0.02, 0.5, 0.82);
            // the dark leans in
            o.push(L::sine(110.0).to(55.0, 1.2).swell(0.2, 1.1).gain(0.05));
            o.push(L::pink().bp(300.0, 150.0, 1.0).swell(0.3, 1.0).gain(0.5));
            (0.5, 0.9)
        }
        Sfx::Pray => {
            // a knee on the ground, cloth; the bowl of the shrine sings;
            // the flame drinks
            o.push(L::pink().bp(320.0, 180.0, 1.0).perc(0.003, 0.08).gain(0.9));
            o.push(whoosh(600.0, 1400.0, 800.0, 0.9, 0.04, 0.14, 0.5));
            beating(o, r, hz(69.0), &BOWL, 0.2, 1.0, 0.12, 0.006);
            o.push(
                L::pink()
                    .bp3(260.0, 700.0, 320.0, 0.3, 0.9)
                    .at(0.3)
                    .swell(0.25, 0.9)
                    .gain(0.6),
            );
            o.push(
                L::crackle(40.0)
                    .to(8.0, 1.2)
                    .bp(3800.0, 2600.0, 0.9)
                    .at(0.3)
                    .swell(0.1, 1.2)
                    .gain(1.5),
            );
            (0.55, 0.9)
        }
        Sfx::ShrineLight => {
            // oil from the flask; it catches; the bowl answers
            o.push(L::bubbles(11.0, 320.0, 900.0).swell(0.01, 0.4).gain(0.35));
            whoomp(o, 0.4, 1.2);
            o.push(
                L::crackle(120.0)
                    .to(12.0, 0.9)
                    .bp(4000.0, 2800.0, 0.9)
                    .at(0.42)
                    .swell(0.02, 0.9)
                    .gain(1.8),
            );
            beating(o, r, hz(74.0), &BOWL, 0.12, 0.8, 0.45, 0.006);
            (0.5, 0.9)
        }
        Sfx::Brazier => {
            whoomp(o, 0.0, 1.5);
            o.push(
                L::crackle(160.0)
                    .to(25.0, 1.2)
                    .grain(0.4)
                    .bp(3800.0, 2600.0, 0.9)
                    .at(0.03)
                    .swell(0.02, 1.2)
                    .gain(2.4),
            );
            // the iron bowl hums; the fire settles to a roar
            modal(o, r, 410.0, &BAR, 0.035, 0.7, 0.02);
            o.push(
                L::pink()
                    .bp(300.0, 230.0, 0.9)
                    .at(0.2)
                    .swell(0.3, 1.0)
                    .gain(0.9),
            );
            (0.55, 0.9)
        }
        Sfx::Swallow => {
            // the fire is pulled thin, and gone, and something swallows
            o.push(
                L::pink()
                    .bp3(1100.0, 420.0, 200.0, 0.6, 1.3)
                    .swell(0.35, 0.12)
                    .gain(1.5),
            );
            o.push(
                L::pink()
                    .bp3(3000.0, 900.0, 300.0, 0.6, 2.0)
                    .swell(0.35, 0.08)
                    .gain(1.0),
            );
            o.push(L::sine(200.0).to(70.0, 0.5).swell(0.3, 0.2).gain(0.06));
            o.push(
                L::bubbles(7.0, 160.0, 330.0)
                    .at(0.42)
                    .swell(0.01, 0.25)
                    .gain(0.45),
            );
            (0.5, 0.9)
        }
        Sfx::Pickup(st) => {
            match st {
                Stuff::Soft => {
                    // a stem snaps, leaves brush past
                    o.push(tick(1900.0, 0.005, 0.4, 0.0));
                    o.push(
                        L::crackle(1500.0)
                            .to(200.0, 0.12)
                            .bp(2800.0 * v, 2000.0, 0.6)
                            .swell(0.01, 0.11)
                            .gain(0.4),
                    );
                    o.push(
                        L::pink()
                            .bp(1800.0, 1300.0, 0.7)
                            .swell(0.02, 0.09)
                            .gain(0.15),
                    );
                }
                Stuff::Coin => {
                    o.push(tick(4500.0, 0.003, 0.3, 0.0));
                    modal(o, r, 3800.0 * v, &COIN, 0.07, 1.0, 0.0);
                    modal(o, r, 4300.0 * v, &COIN, 0.05, 1.0, 0.07);
                }
                Stuff::Paper => {
                    o.push(
                        L::pink()
                            .bp3(1600.0, 3300.0, 2000.0, 0.4, 0.8)
                            .swell(0.02, 0.14)
                            .gain(0.6),
                    );
                    o.push(
                        L::crackle(2600.0)
                            .to(400.0, 0.16)
                            .bp(3300.0, 2400.0, 0.7)
                            .swell(0.01, 0.15)
                            .gain(0.3),
                    );
                }
                Stuff::Glass => {
                    o.push(tick(4200.0, 0.003, 0.25, 0.0));
                    modal(o, r, 2300.0 * v, &GLASS, 0.07, 0.8, 0.0);
                    modal(o, r, 2600.0 * v, &GLASS, 0.035, 0.7, 0.09);
                }
                Stuff::Metal => {
                    o.push(
                        L::pink()
                            .bp(3000.0 * v, 4400.0, 5.0)
                            .swell(0.02, 0.1)
                            .gain(0.6),
                    );
                    o.push(tick(3200.0, 0.004, 0.3, 0.1));
                    modal(o, r, 900.0 * v, &BAR, 0.05, 0.3, 0.1);
                }
                Stuff::Stone => {
                    o.push(tick(1800.0, 0.006, 0.45, 0.0));
                    modal(o, r, 1050.0 * v, &STONE, 0.3, 1.2, 0.0);
                    o.push(
                        L::crackle(700.0)
                            .to(80.0, 0.12)
                            .bp(2200.0, 1500.0, 0.7)
                            .at(0.01)
                            .swell(0.01, 0.12)
                            .gain(0.2),
                    );
                }
                Stuff::Wood => {
                    modal(o, r, 300.0 * v, &WOOD, 0.3, 1.0, 0.0);
                    o.push(tick(1700.0, 0.005, 0.3, 0.0));
                }
            }
            // into the pack
            o.push(whoosh(600.0, 1300.0, 800.0, 0.9, 0.03, 0.08, 0.25).at(0.13));
            (0.1, 0.8)
        }
        Sfx::Treasure => {
            // a glint: three small chimes
            for (k, n) in [86.0, 91.0, 93.0].iter().enumerate() {
                modal(o, r, hz(*n), &CHIME, 0.05, 0.8, k as f32 * 0.07);
            }
            (0.5, 0.8)
        }
        Sfx::Secret => {
            // a diminished turn, as if something smiled in the dark
            for (k, n) in [74.0, 77.0, 80.0, 83.0, 86.0].iter().enumerate() {
                modal(o, r, hz(*n), &CHIME, 0.06, 1.1, k as f32 * 0.11);
            }
            (0.7, 0.85)
        }
        Sfx::QuestDone => {
            for (k, n) in [74.0, 78.0, 81.0, 86.0].iter().enumerate() {
                modal(o, r, hz(*n), &CHIME, 0.06, 1.2, 0.02 + k as f32 * 0.09);
            }
            // a frame drum, twice: the skin, and the hand on it
            modal(o, r, 165.0, &DRUM, 0.1, 0.8, 0.0);
            o.push(L::pink().bp(700.0, 350.0, 1.0).perc(0.002, 0.04).gain(0.9));
            modal(o, r, 165.0, &DRUM, 0.07, 0.8, 0.36);
            o.push(
                L::pink()
                    .bp(700.0, 350.0, 1.0)
                    .at(0.36)
                    .perc(0.002, 0.04)
                    .gain(0.6),
            );
            (0.6, 0.85)
        }
        Sfx::Discover => {
            modal(o, r, hz(81.0), &CHIME, 0.06, 1.2, 0.0);
            modal(o, r, hz(86.0), &CHIME, 0.06, 1.3, 0.18);
            modal(o, r, 150.0, &DRUM, 0.08, 0.9, 0.0);
            o.push(L::pink().bp(650.0, 330.0, 1.0).perc(0.002, 0.04).gain(0.7));
            (0.65, 0.85)
        }
        Sfx::Chest => {
            // the latch; the lid complains; the hinge squeals; wood on wood
            o.push(tick(2800.0, 0.004, 0.9, 0.0));
            modal(o, r, 2300.0, &BAR, 0.05, 0.06, 0.0);
            for &(f, q, g) in [(1100.0, 4.0, 1.0), (2100.0, 5.0, 0.7), (3300.0, 6.0, 0.35)].iter() {
                o.push(
                    L::creak(28.0 * v, 0.28)
                        .to(66.0, 0.35)
                        .bp(f, f * 1.1, q)
                        .at(0.04)
                        .swell(0.05, 0.32)
                        .gain(0.55 * g)
                        .seed(3),
                );
            }
            o.push(
                L::creak(300.0, 0.12)
                    .to(520.0, 0.3)
                    .bp(2400.0, 3000.0, 8.0)
                    .at(0.08)
                    .swell(0.05, 0.25)
                    .gain(0.1),
            );
            modal(o, r, 200.0, &WOOD, 0.16, 1.5, 0.4);
            o.push(tick(1500.0, 0.006, 1.2, 0.4));
            o.push(
                L::pink()
                    .bp(350.0, 220.0, 1.2)
                    .at(0.4)
                    .perc(0.001, 0.07)
                    .gain(1.0),
            );
            (0.3, 0.9)
        }
        Sfx::Dig => {
            // the blade bites, iron on grit, the earth lands beside you
            o.push(
                L::crackle(4000.0)
                    .to(800.0, 0.14)
                    .bp(1500.0, 800.0, 0.9)
                    .swell(0.01, 0.14)
                    .gain(2.6),
            );
            o.push(
                L::pink()
                    .bp(2800.0, 2000.0, 3.0)
                    .swell(0.005, 0.07)
                    .gain(0.7),
            );
            o.push(L::pink().bp(330.0, 190.0, 1.1).perc(0.003, 0.09).gain(1.3));
            o.push(L::sine(95.0).to(62.0, 0.08).perc(0.003, 0.08).gain(0.05));
            o.push(
                L::crackle(1900.0)
                    .to(150.0, 0.3)
                    .bp(1200.0, 700.0, 0.9)
                    .at(0.24)
                    .swell(0.02, 0.3)
                    .gain(2.0),
            );
            (0.1, 0.85)
        }
        Sfx::Mine => {
            // the pick rings, the rock answers, sparks and chips
            o.push(tick(3800.0, 0.004, 0.7, 0.0));
            modal(o, r, 1250.0 * v, &BAR, 0.09, 0.35, 0.0);
            modal(o, r, 640.0, &STONE, 0.35, 1.2, 0.0);
            o.push(L::pink().bp(400.0, 240.0, 1.2).perc(0.001, 0.05).gain(1.1));
            o.push(
                L::crackle(400.0)
                    .to(20.0, 0.25)
                    .bp(5000.0, 3600.0, 1.0)
                    .swell(0.002, 0.25)
                    .gain(1.0),
            );
            o.push(
                L::crackle(600.0)
                    .to(60.0, 0.25)
                    .bp(2200.0, 1500.0, 0.9)
                    .at(0.05)
                    .swell(0.01, 0.25)
                    .gain(1.2),
            );
            // star iron remembers the sky
            modal(o, r, 3300.0, &GLASS, 0.02, 1.6, 0.01);
            (0.35, 0.9)
        }
        Sfx::Crumble => {
            // the big pieces go first, the small ones run after them
            o.push(L::brown().lp(240.0, 90.0).swell(0.02, 0.9).gain(0.3));
            o.push(L::pink().bp(330.0, 170.0, 1.0).swell(0.02, 0.8).gain(1.3));
            for _ in 0..7 {
                let t = r.range(0.0, 0.6);
                let base = r.range(330.0, 1100.0);
                modal(o, r, base, &STONE, 0.35 * (1.0 - t), 1.6, t);
                o.push(tick(1300.0, 0.006, 1.0 * (1.0 - t), t));
            }
            o.push(
                L::crackle(1800.0)
                    .to(40.0, 0.9)
                    .bp(1400.0, 900.0, 0.9)
                    .swell(0.02, 0.9)
                    .gain(2.4),
            );
            o.push(
                L::crackle(800.0)
                    .to(20.0, 0.9)
                    .bp(3000.0, 2100.0, 0.9)
                    .swell(0.02, 0.8)
                    .gain(1.0),
            );
            o.push(L::pink().bp(900.0, 400.0, 0.7).swell(0.1, 0.8).gain(0.5));
            (0.35, 0.9)
        }
        Sfx::Door => {
            // stone grinds on stone, slowly; then it stops
            for &(f, q, g) in [
                (210.0, 3.0, 0.6),
                (480.0, 3.0, 1.0),
                (1100.0, 3.0, 0.7),
                (2100.0, 3.0, 0.3),
            ]
            .iter()
            {
                o.push(
                    L::creak(11.0, 0.45)
                        .to(17.0, 1.2)
                        .bp(f, f, q)
                        .swell(0.2, 1.1)
                        .gain(0.9 * g)
                        .seed(5),
                );
            }
            o.push(L::brown().lp(170.0, 110.0).swell(0.2, 1.2).gain(0.3));
            o.push(L::pink().bp(520.0, 380.0, 0.8).swell(0.2, 1.2).gain(0.8));
            o.push(
                L::crackle(700.0)
                    .to(110.0, 1.3)
                    .bp(1300.0, 900.0, 0.9)
                    .swell(0.15, 1.2)
                    .gain(2.2),
            );
            // it stops against the frame
            o.push(
                L::sine(70.0)
                    .to(45.0, 0.4)
                    .at(1.3)
                    .perc(0.003, 0.4)
                    .gain(0.12),
            );
            o.push(
                L::pink()
                    .bp(300.0, 150.0, 1.0)
                    .at(1.3)
                    .perc(0.003, 0.35)
                    .gain(2.2),
            );
            modal(o, r, 420.0, &STONE, 0.5, 2.5, 1.3);
            o.push(tick(1200.0, 0.01, 1.6, 1.3));
            o.push(
                L::crackle(400.0)
                    .to(10.0, 0.6)
                    .bp(2000.0, 1300.0, 0.9)
                    .at(1.32)
                    .swell(0.01, 0.6)
                    .gain(1.4),
            );
            (0.5, 0.95)
        }
        Sfx::Lock => {
            // the key goes in, turns, the bolt drops; iron hinges; cold air
            o.push(tick(3000.0, 0.004, 0.4, 0.0));
            modal(o, r, 2100.0, &BAR, 0.03, 0.06, 0.0);
            o.push(
                L::creak(38.0, 0.2)
                    .bp(2200.0, 2200.0, 4.0)
                    .at(0.12)
                    .swell(0.02, 0.1)
                    .gain(0.12),
            );
            o.push(tick(2000.0, 0.006, 0.6, 0.27));
            modal(o, r, 900.0, &BAR, 0.06, 0.15, 0.27);
            o.push(
                L::brown()
                    .lp(300.0, 130.0)
                    .at(0.27)
                    .perc(0.001, 0.05)
                    .gain(0.5),
            );
            for &(f, q, g) in [(1500.0, 6.0, 1.0), (2700.0, 6.0, 0.6)].iter() {
                o.push(
                    L::creak(130.0, 0.15)
                        .to(250.0, 0.6)
                        .bp(f, f * 1.15, q)
                        .at(0.42)
                        .swell(0.1, 0.5)
                        .gain(0.07 * g)
                        .seed(2),
                );
            }
            o.push(whoosh(250.0, 600.0, 300.0, 0.9, 0.3, 0.6, 0.5).at(0.5));
            (0.45, 0.9)
        }
        Sfx::Portal => {
            // steps going down, the air of the place below coming up
            for k in 0..4 {
                let t = k as f32 * 0.17;
                let g = 1.0 - k as f32 * 0.2;
                o.push(
                    L::noise()
                        .bp(1300.0, 900.0, 1.2)
                        .at(t)
                        .perc(0.0005, 0.014)
                        .gain(0.6 * g),
                );
                o.push(
                    L::brown()
                        .lp(600.0, 250.0)
                        .at(t)
                        .perc(0.001, 0.03)
                        .gain(0.45 * g),
                );
            }
            o.push(whoosh(220.0, 550.0, 200.0, 0.9, 0.3, 0.6, 0.5));
            (0.7, 0.85)
        }
        Sfx::Bell => {
            // the clapper, then the bell
            o.push(tick(2400.0, 0.012, 1.0, 0.0));
            o.push(L::pink().bp(700.0, 350.0, 1.0).perc(0.001, 0.05).gain(0.8));
            beating(o, r, hz(71.0), &BELL, 0.2, 1.0, 0.0, 0.002);
            (0.5, 0.95)
        }
        Sfx::BellFar => {
            // the same bell under a lake: the water keeps the high partials
            beating(o, r, hz(66.0), &BELL[..6], 0.14, 0.9, 0.0, 0.01);
            o.push(
                L::bubbles(5.0, 260.0, 800.0)
                    .at(0.2)
                    .swell(0.3, 1.6)
                    .gain(0.14),
            );
            (0.9, 0.9)
        }
        Sfx::Cast => {
            // the rod, the line running out, the float
            o.push(whoosh(1300.0, 3800.0, 2100.0, 2.5, 0.05, 0.1, 0.7));
            o.push(
                L::creak(90.0, 0.1)
                    .to(240.0, 0.3)
                    .bp(2800.0, 2800.0, 3.0)
                    .at(0.05)
                    .swell(0.05, 0.3)
                    .gain(0.04),
            );
            o.push(
                L::bubbles(30.0, 700.0, 1900.0)
                    .to(3.0, 0.15)
                    .at(0.45)
                    .swell(0.002, 0.2)
                    .gain(0.45),
            );
            o.push(
                L::pink()
                    .bp(1100.0, 700.0, 1.0)
                    .at(0.45)
                    .perc(0.003, 0.09)
                    .gain(0.5),
            );
            (0.2, 0.8)
        }
        Sfx::Bite => {
            for t in [0.0f32, 0.14] {
                o.push(
                    L::bubbles(40.0, 500.0, 1300.0)
                        .to(4.0, 0.08)
                        .at(t)
                        .swell(0.002, 0.1)
                        .gain(0.5),
                );
                o.push(
                    L::pink()
                        .bp(900.0, 600.0, 1.0)
                        .at(t)
                        .perc(0.003, 0.05)
                        .gain(0.35),
                );
            }
            // the line pulls tight
            o.push(
                L::creak(160.0, 0.1)
                    .to(260.0, 0.15)
                    .bp(2600.0, 2600.0, 4.0)
                    .at(0.05)
                    .swell(0.03, 0.15)
                    .gain(0.05),
            );
            (0.2, 0.85)
        }
        Sfx::Catch => {
            o.push(
                L::pink()
                    .bp3(500.0, 1800.0, 700.0, 0.2, 1.0)
                    .swell(0.02, 0.3)
                    .gain(1.0),
            );
            o.push(
                L::bubbles(120.0, 400.0, 2800.0)
                    .to(10.0, 0.5)
                    .swell(0.01, 0.5)
                    .gain(0.45),
            );
            // it flaps
            for k in 0..5 {
                o.push(
                    L::pink()
                        .bp(900.0, 600.0, 1.2)
                        .at(0.3 + k as f32 * 0.075)
                        .perc(0.002, 0.03)
                        .gain(0.7 * (1.0 - k as f32 * 0.15)),
                );
            }
            o.push(
                L::crackle(200.0)
                    .to(20.0, 0.5)
                    .bp(4200.0, 3000.0, 0.9)
                    .at(0.15)
                    .swell(0.01, 0.5)
                    .gain(0.2),
            );
            (0.3, 0.85)
        }
        Sfx::Escape => {
            o.push(
                L::bubbles(30.0, 600.0, 1500.0)
                    .to(3.0, 0.1)
                    .swell(0.002, 0.14)
                    .gain(0.45),
            );
            o.push(
                L::pink()
                    .bp(1000.0, 600.0, 1.0)
                    .perc(0.003, 0.07)
                    .gain(0.35),
            );
            // the line goes slack
            o.push(
                L::pluck(190.0 * v)
                    .lp(1500.0, 500.0)
                    .at(0.03)
                    .perc(0.002, 0.12)
                    .gain(0.15),
            );
            (0.2, 0.8)
        }
        Sfx::Drink => {
            // water in cupped hands, three swallows, a breath
            o.push(whoosh(600.0, 1600.0, 800.0, 1.0, 0.03, 0.12, 0.4));
            o.push(
                L::bubbles(50.0, 600.0, 2200.0)
                    .to(6.0, 0.15)
                    .swell(0.01, 0.18)
                    .gain(0.28),
            );
            for k in 0..3 {
                let t = 0.22 + k as f32 * r.range(0.17, 0.21);
                // a swallow: the pitch of the throat goes up, then down
                o.push(
                    L::sine(260.0 * v)
                        .to(170.0, 0.09)
                        .via(420.0 * v, 0.35)
                        .at(t)
                        .swell(0.012, 0.085)
                        .gain(0.2),
                );
                o.push(tick(1200.0, 0.004, 0.5, t));
                o.push(
                    L::pink()
                        .bp(520.0, 300.0, 1.2)
                        .at(t)
                        .perc(0.004, 0.06)
                        .gain(0.8),
                );
                o.push(
                    L::bubbles(30.0, 500.0, 1400.0)
                        .at(t)
                        .swell(0.005, 0.07)
                        .gain(0.12),
                );
            }
            breath(
                o,
                &[(700.0, 3.0, 1.0), (1300.0, 4.0, 0.7)],
                0.05,
                0.25,
                0.3,
                0.82,
            );
            (0.1, 0.85)
        }
        Sfx::Eat => {
            for k in 0..3 {
                let t = k as f32 * r.range(0.16, 0.2);
                o.push(
                    L::crackle(2600.0)
                        .to(500.0, 0.07)
                        .bp(r.range(1100.0, 1800.0), 900.0, 1.0)
                        .at(t)
                        .swell(0.008, 0.075)
                        .gain(3.0),
                );
                // the jaw
                o.push(
                    L::pink()
                        .bp(480.0, 300.0, 1.2)
                        .at(t)
                        .perc(0.006, 0.05)
                        .gain(0.5),
                );
            }
            (0.06, 0.8)
        }
        Sfx::Herb => {
            // a tough root: two hard chews, a swallow, a breath
            for k in 0..2 {
                let t = k as f32 * r.range(0.2, 0.24);
                o.push(
                    L::crackle(1400.0)
                        .to(300.0, 0.09)
                        .grain(0.6)
                        .bp(r.range(1000.0, 1500.0), 800.0, 1.0)
                        .at(t)
                        .swell(0.008, 0.09)
                        .gain(3.0),
                );
                o.push(
                    L::pink()
                        .bp(480.0, 300.0, 1.2)
                        .at(t)
                        .perc(0.006, 0.05)
                        .gain(0.5),
                );
            }
            o.push(
                L::sine(250.0 * v)
                    .to(165.0, 0.09)
                    .via(400.0 * v, 0.35)
                    .at(0.5)
                    .swell(0.012, 0.085)
                    .gain(0.2),
            );
            o.push(
                L::pink()
                    .bp(520.0, 300.0, 1.2)
                    .at(0.5)
                    .perc(0.004, 0.06)
                    .gain(0.8),
            );
            breath(
                o,
                &[(700.0, 3.0, 1.0), (1300.0, 4.0, 0.7)],
                0.06,
                0.3,
                0.32,
                0.68,
            );
            (0.08, 0.85)
        }
        Sfx::Hunger => {
            // an empty stomach: slow, low bubbles
            o.push(
                L::bubbles(16.0, 130.0, 480.0)
                    .to(4.0, 0.9)
                    .lp(900.0, 500.0)
                    .swell(0.1, 0.9)
                    .gain(0.7),
            );
            o.push(
                L::throat(46.0 * v, 0.3, 0.6)
                    .to(34.0, 0.9)
                    .bp(310.0, 220.0, 3.0)
                    .trem(6.0, 0.6)
                    .swell(0.1, 0.8)
                    .gain(0.18),
            );
            o.push(
                L::pink()
                    .bp(520.0, 300.0, 1.5)
                    .trem(6.0, 0.7)
                    .swell(0.1, 0.8)
                    .gain(0.3),
            );
            (0.04, 0.8)
        }
        Sfx::Thirst => {
            // a dry swallow, a dry breath
            o.push(tick(1100.0, 0.005, 0.3, 0.0));
            o.push(
                L::sine(240.0 * v)
                    .to(170.0, 0.08)
                    .via(360.0 * v, 0.35)
                    .swell(0.012, 0.08)
                    .gain(0.12),
            );
            breath(
                o,
                &[(900.0, 3.0, 1.0), (1800.0, 4.0, 0.8), (3200.0, 4.0, 0.4)],
                0.08,
                0.3,
                0.3,
                0.16,
            );
            (0.06, 0.8)
        }
        Sfx::FireStart => {
            // flint on steel, twice; sparks; the tinder catches
            for t in [0.0f32, 0.17] {
                o.push(tick(4000.0, 0.004, 1.6, t));
                modal(o, r, 2500.0, &STONE, 0.3, 1.0, t);
                o.push(
                    L::crackle(500.0)
                        .to(30.0, 0.1)
                        .bp(5200.0, 3800.0, 1.0)
                        .at(t)
                        .swell(0.002, 0.1)
                        .gain(1.6),
                );
            }
            whoomp(o, 0.32, 0.6);
            o.push(
                L::crackle(18.0)
                    .to(42.0, 1.0)
                    .grain(0.5)
                    .bp(4200.0, 4800.0, 0.8)
                    .at(0.32)
                    .swell(0.3, 0.9)
                    .gain(3.2),
            );
            o.push(
                L::crackle(50.0)
                    .bp(1900.0, 2200.0, 0.9)
                    .at(0.35)
                    .swell(0.3, 0.85)
                    .gain(1.5),
            );
            o.push(
                L::brown()
                    .lp(190.0, 170.0)
                    .at(0.4)
                    .swell(0.4, 0.8)
                    .gain(0.14),
            );
            o.push(
                L::pink()
                    .bp(360.0, 300.0, 0.8)
                    .at(0.4)
                    .swell(0.4, 0.8)
                    .gain(0.5),
            );
            (0.15, 0.85)
        }
        Sfx::Cook => {
            // fat on the fire
            o.push(
                L::pink()
                    .bp(4200.0, 3600.0, 0.7)
                    .trem(17.0, 0.3)
                    .swell(0.1, 1.0)
                    .gain(1.0),
            );
            o.push(
                L::crackle(300.0)
                    .to(120.0, 1.0)
                    .bp(4200.0, 3600.0, 0.9)
                    .swell(0.08, 1.0)
                    .gain(1.8),
            );
            o.push(
                L::crackle(12.0)
                    .grain(0.8)
                    .bp(1800.0, 1800.0, 0.9)
                    .swell(0.05, 1.0)
                    .gain(2.4),
            );
            o.push(L::brown().lp(180.0, 160.0).swell(0.2, 0.9).gain(0.05));
            o.push(L::pink().bp(340.0, 300.0, 0.8).swell(0.2, 0.9).gain(0.25));
            (0.1, 0.85)
        }
        Sfx::Bow => {
            // the string, the slap on the bracer, the arrow leaving
            o.push(
                L::pluck(98.0 * v)
                    .lp(2200.0, 500.0)
                    .perc(0.001, 0.16)
                    .gain(0.8),
            );
            o.push(tick(1900.0, 0.006, 0.45, 0.0));
            o.push(whoosh(1300.0, 3400.0, 2300.0, 2.2, 0.02, 0.16, 0.6).at(0.01));
            o.push(
                L::creak(45.0, 0.2)
                    .to(30.0, 0.1)
                    .bp(1100.0, 1100.0, 3.0)
                    .swell(0.01, 0.1)
                    .gain(0.05),
            );
            (0.12, 0.9)
        }
        Sfx::ArrowHit => {
            o.push(
                L::sine(250.0 * v)
                    .to(120.0, 0.05)
                    .perc(0.001, 0.05)
                    .gain(0.08),
            );
            o.push(L::pink().bp(650.0, 300.0, 1.1).perc(0.001, 0.05).gain(2.2));
            o.push(tick(2000.0, 0.006, 1.4, 0.0));
            // the shaft quivers
            o.push(
                L::pluck(310.0 * v)
                    .lp(1800.0, 700.0)
                    .trem(38.0, 0.6)
                    .at(0.01)
                    .perc(0.002, 0.14)
                    .gain(0.22),
            );
            (0.15, 0.85)
        }
        Sfx::Splash => {
            o.push(
                L::pink()
                    .bp3(400.0, 1700.0 * v, 600.0, 0.15, 0.9)
                    .swell(0.015, 0.4)
                    .gain(1.3),
            );
            o.push(L::brown().lp(280.0, 110.0).perc(0.004, 0.12).gain(0.7));
            o.push(
                L::bubbles(160.0, 350.0, 3000.0)
                    .to(8.0, 0.6)
                    .at(0.03)
                    .swell(0.01, 0.65)
                    .gain(0.45),
            );
            // the drops fall back
            o.push(
                L::crackle(350.0)
                    .to(15.0, 0.9)
                    .bp(4200.0, 3000.0, 0.9)
                    .at(0.15)
                    .swell(0.02, 0.8)
                    .gain(0.22),
            );
            (0.4, 0.9)
        }
        Sfx::Equip(b) => {
            match b {
                Blade::Hands => {
                    o.push(whoosh(600.0, 1300.0, 800.0, 0.9, 0.02, 0.1, 0.5));
                    o.push(tick(1300.0, 0.005, 0.2, 0.08));
                    o.push(
                        L::brown()
                            .lp(300.0, 140.0)
                            .at(0.08)
                            .perc(0.002, 0.05)
                            .gain(0.3),
                    );
                }
                Blade::Oar => {
                    modal(o, r, 140.0, &WOOD, 0.45, 1.6, 0.0);
                    o.push(tick(1400.0, 0.006, 0.3, 0.0));
                    o.push(
                        L::crackle(900.0)
                            .to(200.0, 0.2)
                            .bp(1300.0, 900.0, 0.8)
                            .at(0.03)
                            .swell(0.02, 0.2)
                            .gain(0.3),
                    );
                }
                _ => {
                    // iron leaves its sheath and goes on ringing
                    let (base, ring) = match b {
                        Blade::Silver => (1900.0, 0.7),
                        Blade::Star => (1300.0, 1.4),
                        _ => (780.0, 0.5),
                    };
                    o.push(
                        L::pink()
                            .bp(2600.0 * v, 4600.0, 6.0)
                            .swell(0.03, 0.2)
                            .gain(1.0),
                    );
                    o.push(
                        L::creak(900.0, 0.3)
                            .to(1500.0, 0.2)
                            .bp(3600.0, 4800.0, 4.0)
                            .swell(0.03, 0.18)
                            .gain(0.03),
                    );
                    modal(o, r, base, &BAR, 0.035, ring, 0.17);
                }
            }
            (0.2, 0.85)
        }
        Sfx::EyeOpen => {
            o.push(L::brown().lp(90.0, 240.0).swell(1.0, 1.0).gain(1.2));
            o.push(L::sine(34.0).to(50.0, 1.6).swell(1.0, 0.9).gain(0.4));
            // a wet lid, slowly
            o.push(
                L::bubbles(12.0, 120.0, 500.0)
                    .to(40.0, 1.0)
                    .swell(0.4, 0.9)
                    .gain(0.35),
            );
            o.push(
                L::creak(9.0, 0.5)
                    .to(22.0, 1.2)
                    .bp(600.0, 1400.0, 3.0)
                    .swell(0.5, 0.8)
                    .gain(0.3),
            );
            // it breathes in
            o.push(
                L::pink()
                    .bp3(300.0, 1500.0, 2600.0, 0.8, 2.5)
                    .swell(0.9, 0.5)
                    .gain(0.6),
            );
            (0.5, 0.95)
        }
        Sfx::Roar => {
            let (s, g) = cry(o, r, v, Beast::Giant, Cry::Threat);
            o.push(L::sine(31.0).swell(0.15, 1.1).gain(0.35));
            (s + 0.2, g)
        }
        Sfx::Groan => {
            // the dead answer: three of them, not together
            for k in 0..3 {
                let f = r.range(80.0, 125.0);
                vox(
                    o,
                    &Vox {
                        f0: f,
                        top: f * 1.08,
                        pos: 0.3,
                        f1: f * 0.8,
                        len: r.range(0.8, 1.1),
                        rise: 0.2,
                        jitter: 0.2,
                        breath: 1.6,
                        mouth: [(480.0, 4.0, 1.0), (880.0, 5.0, 0.6), (2400.0, 6.0, 0.15)],
                        gain: 0.22,
                        at: k as f32 * r.range(0.12, 0.2),
                        seed: 20 + k,
                        trem: (0.0, 0.0),
                    },
                );
            }
            (0.6, 0.85)
        }
        Sfx::Shriek => {
            // wind over a well
            o.push(
                L::pink()
                    .bp3(700.0, 1150.0, 880.0, 0.35, 14.0)
                    .swell(0.12, 0.8)
                    .gain(0.5),
            );
            o.push(
                L::pink()
                    .bp3(1400.0, 2300.0, 1760.0, 0.35, 12.0)
                    .swell(0.12, 0.7)
                    .gain(0.22),
            );
            o.push(L::pink().bp(125.0, 110.0, 6.0).swell(0.2, 0.8).gain(0.3));
            o.push(
                L::throat(520.0, 0.1, 1.5)
                    .to(640.0, 0.9)
                    .via(820.0, 0.35)
                    .vib(7.0, 0.6)
                    .bp(1150.0, 1150.0, 4.0)
                    .swell(0.1, 0.8)
                    .gain(0.1),
            );
            (0.7, 0.9)
        }
        Sfx::UrnCrack => {
            o.push(tick(3400.0, 0.006, 0.8, 0.0));
            modal(o, r, 1150.0 * v, &CERAMIC, 0.3, 1.0, 0.0);
            o.push(
                L::crackle(900.0)
                    .to(60.0, 0.2)
                    .bp(3000.0, 2100.0, 0.8)
                    .at(0.01)
                    .swell(0.005, 0.2)
                    .gain(0.35),
            );
            // the river inside
            o.push(
                L::brown()
                    .bp(260.0, 420.0, 1.2)
                    .at(0.05)
                    .swell(0.2, 0.5)
                    .gain(0.8),
            );
            o.push(
                L::bubbles(30.0, 200.0, 900.0)
                    .lp(900.0, 900.0)
                    .at(0.1)
                    .swell(0.2, 0.5)
                    .gain(0.2),
            );
            (0.4, 0.9)
        }
        Sfx::UrnBreak => {
            // the crash, the shards, and the river is out
            o.push(L::noise().lp(6000.0, 1200.0).perc(0.0005, 0.06).gain(0.6));
            o.push(L::brown().lp(320.0, 120.0).perc(0.002, 0.12).gain(0.9));
            for _ in 0..9 {
                let u = r.f();
                let t = u * u * 0.5;
                let g = 0.2 * (1.0 - t * 1.4);
                let base = r.range(900.0, 3600.0);
                modal(o, r, base, &CERAMIC[..2], g, 1.3, t);
                o.push(tick(3000.0, 0.003, g * 0.6, t));
            }
            o.push(
                L::crackle(1500.0)
                    .to(40.0, 0.6)
                    .bp(3600.0, 2500.0, 0.8)
                    .swell(0.004, 0.6)
                    .gain(0.4),
            );
            o.push(
                L::pink()
                    .bp3(300.0, 1300.0, 700.0, 0.2, 0.8)
                    .at(0.05)
                    .swell(0.15, 1.4)
                    .gain(1.0),
            );
            o.push(
                L::bubbles(200.0, 250.0, 2600.0)
                    .to(30.0, 1.5)
                    .at(0.05)
                    .swell(0.1, 1.5)
                    .gain(0.4),
            );
            o.push(
                L::brown()
                    .lp(210.0, 160.0)
                    .at(0.05)
                    .swell(0.2, 1.3)
                    .gain(0.8),
            );
            (0.5, 0.95)
        }
        Sfx::Drain => {
            // something vast breathes in; the air dries
            for &(f, q, g) in [
                (420.0f32, 3.0, 1.0),
                (1100.0, 3.5, 0.7),
                (2500.0, 4.0, 0.35),
            ]
            .iter()
            {
                o.push(
                    L::pink()
                        .bp3(f * 0.6, f * 1.4, f * 1.7, 0.85, q)
                        .swell(0.75, 0.3)
                        .gain(0.9 * g),
                );
            }
            o.push(L::brown().lp(120.0, 300.0).swell(0.7, 0.3).gain(0.9));
            o.push(
                L::crackle(30.0)
                    .to(300.0, 0.9)
                    .bp(4200.0, 5200.0, 0.9)
                    .swell(0.7, 0.25)
                    .gain(0.25),
            );
            (0.5, 0.9)
        }
        Sfx::Death => {
            // you fall
            o.push(L::sine(90.0).to(40.0, 0.25).perc(0.004, 0.25).gain(0.4));
            o.push(L::brown().lp(240.0, 90.0).perc(0.004, 0.2).gain(1.0));
            o.push(whoosh(600.0, 1100.0, 600.0, 0.9, 0.02, 0.15, 0.5));
            // the lantern falls with you: iron and glass, twice, three times
            for (k, t) in [0.22f32, 0.42, 0.55].iter().enumerate() {
                let g = [1.0, 0.5, 0.3][k];
                o.push(tick(3200.0, 0.004, 0.5 * g, *t));
                modal(o, r, 1500.0, &BAR, 0.08 * g, 0.25, *t);
                modal(o, r, 2900.0, &GLASS, 0.05 * g, 0.6, *t + 0.015);
            }
            // it rolls; the flame hisses out
            o.push(
                L::creak(24.0, 0.3)
                    .to(9.0, 0.5)
                    .bp(1700.0, 1300.0, 2.0)
                    .at(0.6)
                    .swell(0.05, 0.5)
                    .gain(0.12),
            );
            o.push(L::pink().hp(2600.0).at(0.95).swell(0.02, 0.7).gain(0.4));
            o.push(
                L::crackle(200.0)
                    .to(8.0, 0.7)
                    .bp(5200.0, 3800.0, 0.9)
                    .at(0.95)
                    .swell(0.01, 0.7)
                    .gain(0.25),
            );
            o.push(L::sine(42.0).at(0.9).swell(0.3, 2.2).gain(0.22));
            // and far away, a bell
            beating(o, r, hz(55.0), &BELL[..8], 0.1, 1.0, 1.9, 0.004);
            (0.7, 0.95)
        }
        Sfx::Begin => {
            // a flame is lit; a bell, once
            o.push(tick(3600.0, 0.004, 0.4, 0.0));
            whoomp(o, 0.05, 0.8);
            o.push(
                L::crackle(60.0)
                    .to(8.0, 1.0)
                    .bp(4400.0, 3200.0, 0.9)
                    .at(0.08)
                    .swell(0.05, 1.0)
                    .gain(0.3),
            );
            beating(o, r, hz(62.0), &BELL, 0.13, 1.0, 0.35, 0.003);
            (0.7, 0.9)
        }
        Sfx::Dawn => {
            // a chord like light coming over a hill
            for (k, n) in [50.0, 57.0, 62.0, 66.0, 69.0, 76.0].iter().enumerate() {
                o.push(
                    L::tri(hz(*n))
                        .vib(4.0, 0.08)
                        .adsr(1.6, 3.2, 0.0, 0.0, 0.3)
                        .gain(0.07)
                        .pan((k as f32 - 2.5) * 0.25),
                );
            }
            o.push(L::pink().bp(900.0, 2400.0, 0.7).swell(2.0, 2.5).gain(0.1));
            (0.6, 0.85)
        }
        Sfx::Moth => {
            for k in 0..3 {
                let t = k as f32 * r.range(0.05, 0.09);
                o.push(tick(4000.0, 0.003, 0.3, t));
                let base = r.range(3000.0, 4200.0);
                modal(o, r, base, &GLASS, 0.03, 0.3, t);
            }
            o.push(
                L::pink()
                    .hp(1200.0)
                    .trem(r.range(38.0, 52.0), 0.95)
                    .swell(0.02, 0.22)
                    .gain(0.4),
            );
            (0.15, 0.8)
        }
        Sfx::Row => {
            for k in 0..3u32 {
                let t = k as f32 * 0.95;
                // the blade goes in, the water turns, the oarlock, the drips
                o.push(
                    L::pink()
                        .bp3(400.0, 1200.0, 500.0, 0.25, 0.9)
                        .at(t)
                        .swell(0.08, 0.45)
                        .gain(0.9),
                );
                o.push(
                    L::bubbles(60.0, 300.0, 1800.0)
                        .to(8.0, 0.5)
                        .at(t + 0.05)
                        .swell(0.05, 0.5)
                        .gain(0.3),
                );
                for &(f, q, g) in [(1200.0, 4.0, 1.0), (2200.0, 5.0, 0.5)].iter() {
                    o.push(
                        L::creak(26.0, 0.3)
                            .to(48.0, 0.3)
                            .bp(f, f, q)
                            .at(t + 0.35)
                            .swell(0.06, 0.25)
                            .gain(0.12 * g)
                            .seed(9 + k),
                    );
                }
                o.push(
                    L::crackle(120.0)
                        .to(10.0, 0.4)
                        .bp(4200.0, 3000.0, 0.9)
                        .at(t + 0.5)
                        .swell(0.02, 0.35)
                        .gain(0.18),
                );
            }
            (0.45, 0.85)
        }
    }
}
