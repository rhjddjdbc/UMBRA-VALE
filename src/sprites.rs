//! Pixel art: hand drawn sprites, palettes and a 5x7 bitmap font.
//!
//! Sprites are tiny string grids. Every character picks an entry from a
//! palette: (char, albedo, emissive). An emissive value of 1.0 means
//! "glows with the strength passed at draw time" (the lantern glass, the
//! Flame Shard); smaller values are constant glows (eyes, ghostly fur).
//! A '.' is transparent. Creatures and animals are drawn facing left.

use crate::engine::{normalize, rgb, GBuffer, Rgb};
use crate::entities::{Dir, Kind, Player};
use crate::quest::{Item, NpcId};

pub type Pal = &'static [(char, Rgb, f32)];
pub type Rows = &'static [&'static str];

// ---------------------------------------------------------------------------
// The lantern bearer
// ---------------------------------------------------------------------------

pub const PLAYER_DOWN: [Rows; 2] = [
    &[
        ".HhH..", "HhhHH.", "HFFFH.", "CCCCCl", "CcCcCG", ".CCC.l", ".L.L..",
    ],
    &[
        ".HhH..", "HhhHH.", "HFFFH.", "CCCCCl", "CcCcCG", ".CCC.l", "L...L.",
    ],
];

pub const PLAYER_UP: [Rows; 2] = [
    &[
        ".HhH..", "HhhHH.", "HHhHH.", "CCCCCl", "CcCcCG", ".CCC.l", ".L.L..",
    ],
    &[
        ".HhH..", "HhhHH.", "HHhHH.", "CCCCCl", "CcCcCG", ".CCC.l", "L...L.",
    ],
];

pub const PLAYER_SIDE: [Rows; 2] = [
    &[
        ".HhH..", "HhhHF.", ".HHFF.", ".CCCCl", "CCcCCG", ".CCC.l", ".L.L..",
    ],
    &[
        ".HhH..", "HhhHF.", ".HHFF.", ".CCCCl", "CCcCCG", ".CCC.l", "L...L.",
    ],
];

/// The bearer's cloak. The hood is a shade lighter so the figure reads, and
/// every color is chosen to stand apart from the warm brown and green world
/// and the amber of the lantern. ('H' hood, 'h' hood highlight, 'C' cloak,
/// 'c' cloak shadow; the face, boots, handle and glass stay the same.)
pub const CLOAKS: [(&str, Pal); 7] = [
    (
        "DUSK VIOLET",
        &[
            ('H', rgb(0.33, 0.22, 0.52), 0.0),
            ('h', rgb(0.60, 0.46, 0.84), 0.0),
            ('F', rgb(0.64, 0.55, 0.48), 0.0),
            ('C', rgb(0.35, 0.22, 0.54), 0.0),
            ('c', rgb(0.20, 0.12, 0.34), 0.0),
            ('L', rgb(0.14, 0.13, 0.16), 0.0),
            ('l', rgb(0.46, 0.39, 0.26), 0.0),
            ('G', rgb(1.00, 0.80, 0.46), 1.0),
        ],
    ),
    (
        "ASH BLUE",
        &[
            ('H', rgb(0.31, 0.33, 0.44), 0.0),
            ('h', rgb(0.56, 0.59, 0.70), 0.0),
            ('F', rgb(0.64, 0.55, 0.48), 0.0),
            ('C', rgb(0.33, 0.36, 0.47), 0.0),
            ('c', rgb(0.20, 0.21, 0.29), 0.0),
            ('L', rgb(0.14, 0.13, 0.16), 0.0),
            ('l', rgb(0.46, 0.39, 0.26), 0.0),
            ('G', rgb(1.00, 0.80, 0.46), 1.0),
        ],
    ),
    (
        "WINE",
        &[
            ('H', rgb(0.46, 0.17, 0.26), 0.0),
            ('h', rgb(0.72, 0.36, 0.46), 0.0),
            ('F', rgb(0.64, 0.55, 0.48), 0.0),
            ('C', rgb(0.48, 0.17, 0.27), 0.0),
            ('c', rgb(0.28, 0.08, 0.14), 0.0),
            ('L', rgb(0.14, 0.13, 0.16), 0.0),
            ('l', rgb(0.46, 0.39, 0.26), 0.0),
            ('G', rgb(1.00, 0.80, 0.46), 1.0),
        ],
    ),
    (
        "EMBER",
        &[
            ('H', rgb(0.58, 0.18, 0.12), 0.0),
            ('h', rgb(0.84, 0.40, 0.28), 0.0),
            ('F', rgb(0.64, 0.55, 0.48), 0.0),
            ('C', rgb(0.60, 0.18, 0.12), 0.0),
            ('c', rgb(0.35, 0.09, 0.07), 0.0),
            ('L', rgb(0.14, 0.13, 0.16), 0.0),
            ('l', rgb(0.46, 0.39, 0.26), 0.0),
            ('G', rgb(1.00, 0.80, 0.46), 1.0),
        ],
    ),
    (
        "INDIGO",
        &[
            ('H', rgb(0.22, 0.26, 0.58), 0.0),
            ('h', rgb(0.46, 0.54, 0.88), 0.0),
            ('F', rgb(0.64, 0.55, 0.48), 0.0),
            ('C', rgb(0.24, 0.28, 0.62), 0.0),
            ('c', rgb(0.13, 0.15, 0.37), 0.0),
            ('L', rgb(0.14, 0.13, 0.16), 0.0),
            ('l', rgb(0.46, 0.39, 0.26), 0.0),
            ('G', rgb(1.00, 0.80, 0.46), 1.0),
        ],
    ),
    (
        "DEEP TEAL",
        &[
            ('H', rgb(0.10, 0.36, 0.38), 0.0),
            ('h', rgb(0.30, 0.64, 0.62), 0.0),
            ('F', rgb(0.64, 0.55, 0.48), 0.0),
            ('C', rgb(0.11, 0.38, 0.40), 0.0),
            ('c', rgb(0.05, 0.21, 0.23), 0.0),
            ('L', rgb(0.14, 0.13, 0.16), 0.0),
            ('l', rgb(0.46, 0.39, 0.26), 0.0),
            ('G', rgb(1.00, 0.80, 0.46), 1.0),
        ],
    ),
    (
        "PILGRIM BONE",
        &[
            ('H', rgb(0.64, 0.60, 0.52), 0.0),
            ('h', rgb(0.86, 0.83, 0.74), 0.0),
            ('F', rgb(0.64, 0.55, 0.48), 0.0),
            ('C', rgb(0.60, 0.56, 0.48), 0.0),
            ('c', rgb(0.38, 0.35, 0.30), 0.0),
            ('L', rgb(0.14, 0.13, 0.16), 0.0),
            ('l', rgb(0.46, 0.39, 0.26), 0.0),
            ('G', rgb(1.00, 0.80, 0.46), 1.0),
        ],
    ),
];

/// The palette of the bearer in a given cloak.
pub fn cloak_pal(k: usize) -> Pal {
    CLOAKS[k % CLOAKS.len()].1
}

/// The highlight of a cloak (for the rim light and the title screen).
pub fn cloak_light(k: usize) -> Rgb {
    cloak_pal(k)
        .iter()
        .find(|e| e.0 == 'h')
        .map(|e| e.1)
        .unwrap_or(rgb(0.6, 0.6, 0.6))
}

// ---------------------------------------------------------------------------
// People
// ---------------------------------------------------------------------------

const MAREN: Rows = &[
    "t.hhh.", "thHHHh", "tHFFFH", "tCCCCC", "tCcCcC", "tCCCCC", "t.CCC.", "t.L.L.",
];
const MAREN_PAL: Pal = &[
    ('t', rgb(0.41, 0.34, 0.24), 0.0),
    ('h', rgb(0.55, 0.55, 0.57), 0.0),
    ('H', rgb(0.38, 0.38, 0.40), 0.0),
    ('F', rgb(0.72, 0.62, 0.54), 0.0),
    ('C', rgb(0.38, 0.36, 0.39), 0.0),
    ('c', rgb(0.22, 0.21, 0.24), 0.0),
    ('L', rgb(0.14, 0.12, 0.14), 0.0),
];

const ILSE: Rows = &[
    "..WW..", ".WWWW.", ".WFFW.", ".WFFW.", "WWbbWW", "WWWWWW", "WWWWWW", ".WWWW.",
];
const ILSE_PAL: Pal = &[
    ('W', rgb(0.65, 0.66, 0.70), 0.0),
    ('F', rgb(0.75, 0.65, 0.56), 0.0),
    ('b', rgb(0.17, 0.17, 0.22), 0.0),
];

const TOBIN: Rows = &[
    "..ccc.s", ".cccccs", "..FFF.s", ".BBBBBs", "BBbbBBs", ".BBBB.S", ".BB.B.S", ".L..L..",
];
const TOBIN_PAL: Pal = &[
    ('c', rgb(0.26, 0.25, 0.24), 0.0),
    ('F', rgb(0.70, 0.57, 0.49), 0.0),
    ('B', rgb(0.38, 0.33, 0.28), 0.0),
    ('b', rgb(0.17, 0.14, 0.11), 0.0),
    ('s', rgb(0.45, 0.36, 0.25), 0.0),
    ('S', rgb(0.55, 0.56, 0.59), 0.0),
    ('L', rgb(0.14, 0.12, 0.14), 0.0),
];

const WREN: Rows = &[".yyy.", "yyFyy", ".FFF.", ".ddd.", "ddddd", ".L.L."];
const WREN_PAL: Pal = &[
    ('y', rgb(0.75, 0.70, 0.57), 0.0),
    ('F', rgb(0.80, 0.69, 0.60), 0.0),
    ('d', rgb(0.40, 0.42, 0.55), 0.0),
    ('L', rgb(0.14, 0.12, 0.14), 0.0),
];

const PILGRIM: Rows = &[
    "..rrr.", ".rrrFr", "rrrFF.", ".rRRr.", "rRRRRr", ".RRRR.", "..L.L.",
];
const PILGRIM_PAL: Pal = &[
    ('r', rgb(0.36, 0.34, 0.30), 0.0),
    ('R', rgb(0.24, 0.22, 0.20), 0.0),
    ('F', rgb(0.68, 0.60, 0.54), 0.0),
    ('L', rgb(0.14, 0.12, 0.14), 0.0),
];

const HESTER: Rows = &[
    ".kkk..", "kkFkk.", ".FFF..", "SSSSS.", "SsSSSb", ".SSS.b", ".L.L..",
];
const HESTER_PAL: Pal = &[
    ('k', rgb(0.33, 0.38, 0.30), 0.0),
    ('F', rgb(0.72, 0.62, 0.55), 0.0),
    ('S', rgb(0.38, 0.32, 0.38), 0.0),
    ('s', rgb(0.25, 0.21, 0.25), 0.0),
    ('b', rgb(0.48, 0.40, 0.27), 0.0),
    ('L', rgb(0.14, 0.12, 0.14), 0.0),
];

const GARRICK: Rows = &[
    "..hhh..", ".hFFFh.", "..FFF..", "aSSSSSa", "aSPPPSa", ".SPPPS.", "..PPP..", "..L.L..",
];
const GARRICK_PAL: Pal = &[
    ('h', rgb(0.17, 0.15, 0.14), 0.0),
    ('F', rgb(0.70, 0.56, 0.47), 0.0),
    ('a', rgb(0.66, 0.53, 0.45), 0.0),
    ('S', rgb(0.36, 0.37, 0.40), 0.0),
    ('P', rgb(0.33, 0.25, 0.18), 0.0),
    ('L', rgb(0.14, 0.12, 0.14), 0.0),
];

const BRAM: Rows = &[
    ".ccc..", "cFFFc.", ".FbF..", ".bbb..", "JJJJJ.", "JjJjJ.", ".JJJ..", ".L.L..",
];
const BRAM_PAL: Pal = &[
    ('c', rgb(0.30, 0.26, 0.22), 0.0),
    ('F', rgb(0.70, 0.57, 0.48), 0.0),
    ('b', rgb(0.40, 0.32, 0.24), 0.0),
    ('J', rgb(0.40, 0.27, 0.22), 0.0),
    ('j', rgb(0.25, 0.18, 0.15), 0.0),
    ('L', rgb(0.14, 0.12, 0.14), 0.0),
];

const CHARON: Rows = &[
    "..ooo.r", ".ooFoor", ".oFFo.r", "ooooo.r", "ooooo.r", ".ooo..r", ".ooo..R", ".L.L..R",
];
const CHARON_PAL: Pal = &[
    ('o', rgb(0.24, 0.25, 0.28), 0.0),
    ('F', rgb(0.62, 0.56, 0.50), 0.0),
    ('r', rgb(0.42, 0.35, 0.25), 0.0),
    ('R', rgb(0.38, 0.31, 0.22), 0.0),
    ('L', rgb(0.14, 0.12, 0.14), 0.0),
];

const BOAT: Rows = &["...ooo..", "...oFo..", "...ooo.r", "bbbbbbbb", ".bbbbbb."];
const BOAT_PAL: Pal = &[
    ('o', rgb(0.24, 0.25, 0.28), 0.0),
    ('F', rgb(0.62, 0.56, 0.50), 0.0),
    ('r', rgb(0.42, 0.35, 0.25), 0.0),
    ('b', rgb(0.30, 0.22, 0.15), 0.0),
];

const SOOT: Rows = &["k.k...", "kekk.t", ".kkkkt", ".k..k."];
const SOOT_PAL: Pal = &[
    ('k', rgb(0.07, 0.07, 0.09), 0.0),
    ('t', rgb(0.07, 0.07, 0.09), 0.0),
    ('e', rgb(0.55, 0.75, 0.45), 0.55),
];

const SCARECROW: Rows = &[
    "..hhh..", ".hhhhh.", "..sFs..", "xxxxxxx", "..ccc..", "..ccc..", "..c.c..", "...p...",
    "...p...",
];
const SCARECROW_PAL: Pal = &[
    ('h', rgb(0.20, 0.18, 0.16), 0.0),
    ('s', rgb(0.55, 0.50, 0.35), 0.0),
    ('F', rgb(0.48, 0.44, 0.36), 0.0),
    ('x', rgb(0.36, 0.29, 0.21), 0.0),
    ('c', rgb(0.30, 0.28, 0.26), 0.0),
    ('p', rgb(0.33, 0.26, 0.19), 0.0),
];

/// The Grey Hart, drawn facing left.
const HART: Rows = &[
    "a...a.....",
    ".a.a.a....",
    "..aaa.....",
    ".EHH......",
    "HHHHBBBBB.",
    "...BBBBBBb",
    "...BBBBBB.",
    "...l.l.ll.",
    "...l.l.l.l",
];
const HART_PAL: Pal = &[
    ('a', rgb(0.64, 0.64, 0.62), 0.14),
    ('E', rgb(0.75, 0.88, 0.92), 0.9),
    ('H', rgb(0.56, 0.57, 0.60), 0.07),
    ('B', rgb(0.50, 0.51, 0.55), 0.06),
    ('b', rgb(0.64, 0.64, 0.66), 0.08),
    ('l', rgb(0.40, 0.40, 0.44), 0.04),
];

const FAWN: Rows = &["e.....", "EHH...", ".HBBBb", "..BBB.", "..l.l."];
const FAWN_PAL: Pal = &[
    ('e', rgb(0.75, 0.75, 0.74), 0.1),
    ('E', rgb(0.70, 0.85, 0.92), 0.6),
    ('H', rgb(0.80, 0.80, 0.80), 0.06),
    ('B', rgb(0.76, 0.76, 0.78), 0.06),
    ('b', rgb(0.90, 0.90, 0.90), 0.06),
    ('l', rgb(0.60, 0.60, 0.62), 0.0),
];

const LAST_SHADE: Rows = &[
    "..s..", ".sss.", "seses", "sssss", "sssss", ".sss.", "s.s.s",
];
const LAST_SHADE_PAL: Pal = &[
    ('s', rgb(0.30, 0.30, 0.36), 0.04),
    ('e', rgb(0.80, 0.85, 0.82), 0.5),
];

pub fn npc_sprite(id: NpcId) -> (Rows, Pal) {
    match id {
        NpcId::Maren => (MAREN, MAREN_PAL),
        NpcId::Ilse => (ILSE, ILSE_PAL),
        NpcId::Tobin => (TOBIN, TOBIN_PAL),
        NpcId::Wren => (WREN, WREN_PAL),
        NpcId::Hart => (HART, HART_PAL),
        NpcId::Pilgrim => (PILGRIM, PILGRIM_PAL),
        NpcId::Hester => (HESTER, HESTER_PAL),
        NpcId::Garrick => (GARRICK, GARRICK_PAL),
        NpcId::Bram => (BRAM, BRAM_PAL),
        NpcId::Charon => (CHARON, CHARON_PAL),
        NpcId::Boat => (BOAT, BOAT_PAL),
        NpcId::Soot => (SOOT, SOOT_PAL),
        NpcId::Scarecrow => (SCARECROW, SCARECROW_PAL),
        NpcId::Fawn => (FAWN, FAWN_PAL),
        NpcId::LastShade => (LAST_SHADE, LAST_SHADE_PAL),
    }
}

/// True if the sprite is drawn facing left (flip to face right).
pub fn npc_faces_left(id: NpcId) -> bool {
    matches!(id, NpcId::Hart | NpcId::Fawn | NpcId::Soot)
}

// ---------------------------------------------------------------------------
// Creatures
// ---------------------------------------------------------------------------

const SHADE: [Rows; 2] = [
    &[
        "..s..", ".sss.", "seses", "sssss", "sssss", ".sss.", "s.s.s",
    ],
    &[
        "..s..", ".sss.", "seses", "sssss", "sssss", ".sss.", ".s.s.",
    ],
];
const SHADE_PAL: Pal = &[
    ('s', rgb(0.05, 0.04, 0.08), 0.0),
    ('e', rgb(0.70, 0.76, 0.72), 0.55),
];

const HOLLOWED: [Rows; 2] = [
    &[
        ".ggg.", ".kgk.", "..g..", "GGGGG", "gGGGg", ".GGG.", ".G.G.",
    ],
    &[
        ".ggg.", ".kgk.", "..g..", "GGGGG", "gGGGg", ".GGG.", "G..G.",
    ],
];
const HOLLOWED_PAL: Pal = &[
    ('g', rgb(0.40, 0.45, 0.39), 0.0),
    ('k', rgb(0.02, 0.02, 0.02), 0.0),
    ('G', rgb(0.25, 0.29, 0.25), 0.0),
];

const SPAWN: [Rows; 2] = [
    &[".tttt.", "ttEttt", "tttttt", "t.t.t."],
    &[".tttt.", "ttEttt", "tttttt", ".t.t.t"],
];
const SPAWN_PAL: Pal = &[
    ('t', rgb(0.07, 0.11, 0.11), 0.0),
    ('E', rgb(0.62, 0.82, 0.72), 0.7),
];

const WIGHT: [Rows; 2] = [
    &[
        ".bbb.", ".kbk.", "..b..", "bbbbb", "b.b.b", ".bbb.", ".b.b.",
    ],
    &[
        ".bbb.", ".kbk.", "..b..", "bbbbb", "b.b.b", ".bbb.", "b...b",
    ],
];
const WIGHT_PAL: Pal = &[
    ('b', rgb(0.60, 0.58, 0.52), 0.0),
    ('k', rgb(0.45, 0.60, 0.70), 0.45),
];

const DROWNED: [Rows; 2] = [
    &[
        ".ddd.", "dkdkd", ".ddd.", "DDDDD", "DdDdD", ".DDD.", ".D.D.",
    ],
    &[
        ".ddd.", "dkdkd", ".ddd.", "DDDDD", "DdDdD", ".DDD.", "D...D",
    ],
];
const DROWNED_PAL: Pal = &[
    ('d', rgb(0.38, 0.45, 0.42), 0.0),
    ('D', rgb(0.24, 0.30, 0.30), 0.0),
    ('k', rgb(0.70, 0.82, 0.76), 0.4),
];

const CRAWLER: [Rows; 2] = [
    &[".cccc.", "cEccEc", "c.c.c."],
    &[".cccc.", "cEccEc", ".c.c.c"],
];
const CRAWLER_PAL: Pal = &[
    ('c', rgb(0.20, 0.16, 0.13), 0.0),
    ('E', rgb(0.65, 0.58, 0.88), 0.5),
];

const ANTLERED: [Rows; 2] = [
    &[
        "a.....a", ".a...a.", "..aaa..", "..sss..", "..sss..", ".GGGGG.", "G.GGG.G", "..GGG..",
        "..G.G..", "..G.G..",
    ],
    &[
        "a.....a", ".a...a.", "..aaa..", "..sss..", "..sss..", ".GGGGG.", "G.GGG.G", "..GGG..",
        "..G.G..", ".G...G.",
    ],
];
const ANTLERED_PAL: Pal = &[
    ('a', rgb(0.60, 0.58, 0.52), 0.0),
    ('s', rgb(0.70, 0.70, 0.68), 0.05),
    ('G', rgb(0.20, 0.23, 0.19), 0.0),
];

const MIMIC: [Rows; 2] = [
    &["sssss", "twtwt", "s.k.s", ".sss.", "sssss"],
    &["sssss", "wtwtw", "s.k.s", ".sss.", "sssss"],
];
const MIMIC_PAL: Pal = &[
    ('s', rgb(0.42, 0.43, 0.47), 0.0),
    ('t', rgb(0.85, 0.84, 0.78), 0.0),
    ('w', rgb(0.08, 0.02, 0.04), 0.0),
    ('k', rgb(0.70, 0.85, 0.90), 0.6),
];

const KING: [Rows; 2] = [
    &[
        "..c.c.c..",
        "..ccccc..",
        "..bbbbb..",
        "..bkbkb..",
        "...bbb...",
        ".RRRRRRR.",
        "RRbRRRbRR",
        "R.bRRRb.R",
        "R.RRRRR.R",
        "..RRRRR..",
        "..b...b..",
        "..b...b..",
    ],
    &[
        "..c.c.c..",
        "..ccccc..",
        "..bbbbb..",
        "..bkbkb..",
        "...bbb...",
        ".RRRRRRR.",
        "RRbRRRbRR",
        "R.bRRRb.R",
        "R.RRRRR.R",
        "..RRRRR..",
        "..b...b..",
        ".b.....b.",
    ],
];
const KING_PAL: Pal = &[
    ('c', rgb(0.62, 0.64, 0.68), 0.08),
    ('b', rgb(0.62, 0.60, 0.54), 0.0),
    ('k', rgb(0.45, 0.65, 0.80), 0.7),
    ('R', rgb(0.20, 0.15, 0.24), 0.0),
];

const MOTHER: [Rows; 2] = [
    &[
        "...mmm...",
        "..mmmmm..",
        ".mEmmmEm.",
        ".mmmmmmm.",
        "..mtttm..",
        "...mmm...",
        "...mmm...",
        "..mmmmm..",
        ".mmmmmmm.",
        "mmmmmmmmm",
    ],
    &[
        "...mmm...",
        "..mmmmm..",
        ".mEmmmEm.",
        ".mmmmmmm.",
        "..mt.tm..",
        "...mmm...",
        "...mmm...",
        "..mmmmm..",
        ".mmmmmmm.",
        "mmmmmmmmm",
    ],
];
const MOTHER_PAL: Pal = &[
    ('m', rgb(0.12, 0.19, 0.19), 0.0),
    ('E', rgb(0.60, 0.90, 0.75), 0.8),
    ('t', rgb(0.72, 0.74, 0.66), 0.0),
];

const BURROWER: [Rows; 2] = [
    &[
        "..ttt..", ".twwwt.", "twwwwwt", "sssssss", ".sSsSs.", "..sss..",
    ],
    &[
        "..ttt..", ".tw.wt.", "tw...wt", "sssssss", ".sSsSs.", "..sss..",
    ],
];
const BURROWER_PAL: Pal = &[
    ('t', rgb(0.78, 0.76, 0.68), 0.0),
    ('w', rgb(0.06, 0.03, 0.05), 0.0),
    ('s', rgb(0.36, 0.30, 0.26), 0.0),
    ('S', rgb(0.55, 0.45, 0.70), 0.35),
];

// Animals of the open world.
const DEER: [Rows; 2] = [
    &[
        "a.a....", ".aa....", "EHH....", ".HBBBBt", "..BBBB.", "..l..l.",
    ],
    &[
        "a.a....", ".aa....", "EHH....", ".HBBBBt", "..BBBB.", ".l....l",
    ],
];
const DEER_PAL: Pal = &[
    ('a', rgb(0.48, 0.40, 0.31), 0.0),
    ('H', rgb(0.60, 0.46, 0.32), 0.0),
    ('B', rgb(0.58, 0.44, 0.30), 0.0),
    ('E', rgb(0.05, 0.04, 0.03), 0.0),
    ('t', rgb(0.88, 0.85, 0.78), 0.0),
    ('l', rgb(0.40, 0.30, 0.22), 0.0),
];

const RABBIT: [Rows; 2] = [&[".e...", "RRRR.", ".r.rw"], &[".e...", "RRRR.", "r..rw"]];
const RABBIT_PAL: Pal = &[
    ('e', rgb(0.62, 0.56, 0.50), 0.0),
    ('R', rgb(0.58, 0.52, 0.46), 0.0),
    ('r', rgb(0.45, 0.40, 0.35), 0.0),
    ('w', rgb(0.92, 0.92, 0.90), 0.0),
];

const FOX: [Rows; 2] = [
    &["e.....", "FFF...", ".FFFFT", ".l..l."],
    &["e.....", "FFF...", ".FFFFT", "l....l"],
];
const FOX_PAL: Pal = &[
    ('e', rgb(0.50, 0.26, 0.12), 0.0),
    ('F', rgb(0.78, 0.42, 0.18), 0.0),
    ('T', rgb(0.95, 0.92, 0.88), 0.0),
    ('l', rgb(0.20, 0.12, 0.08), 0.0),
];

const BOAR: [Rows; 2] = [
    &["..bbbb.", "tbbbbbb", "bbbbbbb", ".bbbbb.", ".l.l.l."],
    &["..bbbb.", "tbbbbbb", "bbbbbbb", ".bbbbb.", "l.l.l.."],
];
const BOAR_PAL: Pal = &[
    ('b', rgb(0.33, 0.26, 0.21), 0.0),
    ('t', rgb(0.88, 0.85, 0.78), 0.0),
    ('l', rgb(0.15, 0.12, 0.10), 0.0),
];

const WOLF: [Rows; 2] = [
    &["e......", "WEW....", ".WWWWWw", ".WWWW..", ".l..l.."],
    &["e......", "WEW....", ".WWWWWw", ".WWWW..", "l....l."],
];
const WOLF_PAL: Pal = &[
    ('e', rgb(0.38, 0.38, 0.40), 0.0),
    ('W', rgb(0.48, 0.49, 0.52), 0.0),
    ('w', rgb(0.40, 0.41, 0.44), 0.0),
    ('E', rgb(0.80, 0.85, 0.55), 0.35),
    ('l', rgb(0.22, 0.22, 0.24), 0.0),
];

const BEAR: [Rows; 2] = [
    &[
        ".e.e....", "BBBB....", "BEBBBBB.", ".BBBBBBB", ".BBBBBB.", ".ll..ll.",
    ],
    &[
        ".e.e....", "BBBB....", "BEBBBBB.", ".BBBBBBB", ".BBBBBB.", "ll....ll",
    ],
];
const BEAR_PAL: Pal = &[
    ('e', rgb(0.28, 0.20, 0.15), 0.0),
    ('B', rgb(0.33, 0.24, 0.17), 0.0),
    ('E', rgb(0.03, 0.02, 0.02), 0.0),
    ('l', rgb(0.18, 0.13, 0.10), 0.0),
];

const BIRD: [Rows; 2] = [&["w.w", ".b."], &["...", "wbw"]];
const BIRD_PAL: Pal = &[
    ('b', rgb(0.28, 0.25, 0.23), 0.0),
    ('w', rgb(0.38, 0.35, 0.33), 0.0),
];

// The Wellspring: the drowned, dried out; and what lives in brine.
const HUSK: [Rows; 2] = [
    &[
        ".hhh.", "hkhkh", ".hhh.", "HHHHH", "H.H.H", ".HHH.", ".H.H.",
    ],
    &[
        ".hhh.", "hkhkh", ".hhh.", "HHHHH", "H.H.H", ".HHH.", "H...H",
    ],
];
const HUSK_PAL: Pal = &[
    ('h', rgb(0.55, 0.50, 0.40), 0.0),
    ('H', rgb(0.40, 0.36, 0.29), 0.0),
    ('k', rgb(0.55, 0.75, 0.85), 0.35),
];

const LEECH: [Rows; 2] = [
    &["..lll.", ".llLll", "lEllll"],
    &[".lll..", "llLll.", "lElll."],
];
const LEECH_PAL: Pal = &[
    ('l', rgb(0.20, 0.28, 0.30), 0.0),
    ('L', rgb(0.30, 0.40, 0.42), 0.0),
    ('E', rgb(0.70, 0.85, 0.80), 0.45),
];

// Ash moths, dusty and drawn to any flame.
const MOTH: [Rows; 2] = [&["ww.ww", "wWbWw", ".w.w."], &["..b..", "wWbWw", "w...w"]];
const MOTH_PAL: Pal = &[
    ('w', rgb(0.48, 0.45, 0.40), 0.0),
    ('W', rgb(0.70, 0.66, 0.58), 0.12),
    ('b', rgb(0.28, 0.25, 0.22), 0.0),
];

// A shadow torn loose from Ysh: darker than the dark, one eye.
const ECHO: [Rows; 2] = [
    &[".ooo.", "osEso", "ossso", ".sss.", "o.s.o", "..o.."],
    &[".ooo.", "osEso", "ossso", ".sss.", ".o.o.", "o...o"],
];
const ECHO_PAL: Pal = &[
    ('s', rgb(0.02, 0.02, 0.04), 0.0),
    ('o', rgb(0.08, 0.16, 0.15), 0.25),
    ('E', rgb(0.45, 0.88, 0.74), 0.9),
];

pub fn creature_sprite(kind: Kind, frame: usize) -> (Rows, Pal) {
    let f = frame & 1;
    match kind {
        Kind::Shade => (SHADE[f], SHADE_PAL),
        Kind::Hollowed => (HOLLOWED[f], HOLLOWED_PAL),
        Kind::Spawn => (SPAWN[f], SPAWN_PAL),
        Kind::Wight => (WIGHT[f], WIGHT_PAL),
        Kind::Drowned => (DROWNED[f], DROWNED_PAL),
        Kind::Crawler => (CRAWLER[f], CRAWLER_PAL),
        Kind::Antlered => (ANTLERED[f], ANTLERED_PAL),
        Kind::Mimic => (MIMIC[f], MIMIC_PAL),
        Kind::BarrowKing => (KING[f], KING_PAL),
        Kind::MereMother => (MOTHER[f], MOTHER_PAL),
        Kind::Burrower => (BURROWER[f], BURROWER_PAL),
        Kind::Deer => (DEER[f], DEER_PAL),
        Kind::Rabbit => (RABBIT[f], RABBIT_PAL),
        Kind::Fox => (FOX[f], FOX_PAL),
        Kind::Boar => (BOAR[f], BOAR_PAL),
        Kind::Wolf => (WOLF[f], WOLF_PAL),
        Kind::Bear => (BEAR[f], BEAR_PAL),
        Kind::Bird => (BIRD[f], BIRD_PAL),
        Kind::Husk => (HUSK[f], HUSK_PAL),
        Kind::Leech => (LEECH[f], LEECH_PAL),
        Kind::Moth => (MOTH[f], MOTH_PAL),
        Kind::Echo => (ECHO[f], ECHO_PAL),
    }
}

// ---------------------------------------------------------------------------
// Items
// ---------------------------------------------------------------------------

const BLADE: Rows = &["..b", ".b.", "h.."];
const BLADE_PAL: Pal = &[
    ('b', rgb(0.70, 0.72, 0.76), 0.1),
    ('h', rgb(0.40, 0.30, 0.20), 0.0),
];
const OIL: Rows = &[".n.", "gog", "gog", ".g."];
const OIL_PAL: Pal = &[
    ('n', rgb(0.60, 0.60, 0.65), 0.0),
    ('g', rgb(0.42, 0.49, 0.55), 0.0),
    ('o', rgb(0.15, 0.11, 0.07), 0.0),
];
const SHARD: Rows = &[".f.", "fFf", ".Ff", ".f."];
const SHARD_PAL: Pal = &[
    ('f', rgb(0.50, 0.70, 0.92), 0.55),
    ('F', rgb(0.85, 0.95, 1.00), 1.0),
];
const ROOT: Rows = &["r.r", ".r.", ".R."];
const ROOT_PAL: Pal = &[
    ('r', rgb(0.48, 0.58, 0.38), 0.0),
    ('R', rgb(0.55, 0.46, 0.36), 0.0),
];
const TRINKET: Rows = &["c.c", ".c.", ".S."];
const TRINKET_PAL: Pal = &[
    ('c', rgb(0.42, 0.42, 0.45), 0.0),
    ('S', rgb(0.70, 0.72, 0.76), 0.15),
];
const COIN: Rows = &["cc", "cC"];
const COIN_PAL: Pal = &[
    ('c', rgb(0.62, 0.63, 0.66), 0.05),
    ('C', rgb(0.80, 0.82, 0.86), 0.12),
];
const PAGE: Rows = &["ppp", "pkp", "ppp"];
const PAGE_PAL: Pal = &[
    ('p', rgb(0.70, 0.68, 0.60), 0.0),
    ('k', rgb(0.25, 0.24, 0.22), 0.0),
];
const IRON: Rows = &["ss.", "sSs"];
const IRON_PAL: Pal = &[
    ('s', rgb(0.40, 0.44, 0.55), 0.05),
    ('S', rgb(0.65, 0.70, 0.90), 0.3),
];
const KEY: Rows = &["k..", "kkk", "k.k"];
const KEY_PAL: Pal = &[('k', rgb(0.42, 0.42, 0.44), 0.0)];
const TOOL: Rows = &["hhh", ".s.", ".s."];
const TOOL_PAL: Pal = &[
    ('h', rgb(0.50, 0.50, 0.53), 0.0),
    ('s', rgb(0.42, 0.33, 0.22), 0.0),
];
const ARROWS: Rows = &["f.f", "s.s", "t.t"];
const ARROWS_PAL: Pal = &[
    ('f', rgb(0.60, 0.60, 0.62), 0.0),
    ('s', rgb(0.48, 0.38, 0.26), 0.0),
    ('t', rgb(0.55, 0.56, 0.60), 0.0),
];
const BOOK: Rows = &["bbb", "bpb", "bbb"];
const BOOK_PAL: Pal = &[
    ('b', rgb(0.40, 0.30, 0.20), 0.0),
    ('p', rgb(0.70, 0.66, 0.56), 0.0),
];
const GLASS: Rows = &[".m.", "mMm", ".m."];
const GLASS_PAL: Pal = &[
    ('m', rgb(0.55, 0.65, 0.80), 0.25),
    ('M', rgb(0.85, 0.92, 1.00), 0.6),
];
const DUCK: Rows = &[".d.", "ddd", "ddd"];
const DUCK_PAL: Pal = &[('d', rgb(0.62, 0.52, 0.38), 0.0)];
const MEAT: Rows = &["mm.", "mmb"];
const MEAT_PAL: Pal = &[
    ('m', rgb(0.62, 0.30, 0.28), 0.0),
    ('b', rgb(0.85, 0.82, 0.75), 0.0),
];
const BERRIES: Rows = &["b.b", ".b."];
const BERRIES_PAL: Pal = &[('b', rgb(0.60, 0.18, 0.30), 0.0)];
const FISH: Rows = &["fff.", ".fff"];
const FISH_PAL: Pal = &[('f', rgb(0.55, 0.60, 0.65), 0.05)];
const SUNSTONE: Rows = &[".s.", "sSs", ".s."];
const SUNSTONE_PAL: Pal = &[
    ('s', rgb(0.95, 0.75, 0.35), 0.5),
    ('S', rgb(1.00, 0.95, 0.70), 1.0),
];
const BOTTLE: Rows = &[".n.", "gpg", "ggg"];
const BOTTLE_PAL: Pal = &[
    ('n', rgb(0.45, 0.40, 0.30), 0.0),
    ('g', rgb(0.40, 0.55, 0.50), 0.1),
    ('p', rgb(0.80, 0.78, 0.70), 0.0),
];
const PEARL: Rows = &[".p.", "pPp", ".p."];
const PEARL_PAL: Pal = &[
    ('p', rgb(0.10, 0.12, 0.16), 0.08),
    ('P', rgb(0.45, 0.55, 0.70), 0.45),
];
const SKIN: Rows = &[".t.", "sss", "sSs", ".s."];
const SKIN_PAL: Pal = &[
    ('t', rgb(0.30, 0.24, 0.18), 0.0),
    ('s', rgb(0.48, 0.36, 0.24), 0.0),
    ('S', rgb(0.58, 0.46, 0.32), 0.0),
];
const SICK_FISH: Rows = &["fff.", ".fkf"];
const SICK_FISH_PAL: Pal = &[
    ('f', rgb(0.45, 0.46, 0.40), 0.0),
    ('k', rgb(0.75, 0.75, 0.70), 0.0),
];

pub fn item_sprite(item: Item) -> (Rows, Pal) {
    match item {
        Item::LanternOil | Item::WoodsmanFlask => (OIL, OIL_PAL),
        Item::FlameShard => (SHARD, SHARD_PAL),
        Item::Bitterroot | Item::Nightcap | Item::BrownCap | Item::GhostCap => (ROOT, ROOT_PAL),
        Item::GraveCoin => (COIN, COIN_PAL),
        Item::JournalPage => (PAGE, PAGE_PAL),
        Item::StarIron => (IRON, IRON_PAL),
        Item::BarrowKey => (KEY, KEY_PAL),
        Item::RustyPick | Item::Shovel | Item::BramsAxe | Item::FishingRod => (TOOL, TOOL_PAL),
        Item::Arrow | Item::HuntingBow | Item::Feather => (ARROWS, ARROWS_PAL),
        Item::TobinsLedger | Item::Starglass => (BOOK, BOOK_PAL),
        Item::MoonGlass | Item::SpareWick => (GLASS, GLASS_PAL),
        Item::WoodenDuck => (DUCK, DUCK_PAL),
        Item::RawMeat | Item::CookedMeat | Item::AnimalFat => (MEAT, MEAT_PAL),
        Item::Berries => (BERRIES, BERRIES_PAL),
        Item::RawFish | Item::CookedFish => (FISH, FISH_PAL),
        Item::Sunstone => (SUNSTONE, SUNSTONE_PAL),
        Item::Bottle => (BOTTLE, BOTTLE_PAL),
        Item::MerePearl => (PEARL, PEARL_PAL),
        Item::Waterskin => (SKIN, SKIN_PAL),
        Item::SickFish => (SICK_FISH, SICK_FISH_PAL),
        Item::GraveIron | Item::StarforgedBlade | Item::SilverKnife => (BLADE, BLADE_PAL),
        Item::CharonsOar => (TOOL, TOOL_PAL),
        _ => (TRINKET, TRINKET_PAL),
    }
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------

/// Draw a sprite into the G-buffer. `left`/`bottom` are world pixels
/// (bottom is one past the last row). `glow` scales emissive entries of 1.0.
#[allow(clippy::too_many_arguments)]
pub fn draw_sprite(
    gb: &mut GBuffer,
    rows: &[&str],
    pal: Pal,
    left: i32,
    bottom: i32,
    flip: bool,
    ground_y: f32,
    alpha: f32,
    glow: f32,
    tint: Option<(Rgb, f32)>,
    outline: bool,
) {
    let h = rows.len() as i32;
    if outline {
        // A dark one pixel outline keeps sprites readable on lit ground,
        // like the outlined sprites of 16 bit era games.
        let filled = |c: i32, r: i32| -> bool {
            if r < 0 || r >= h {
                return false;
            }
            let line = rows[r as usize].as_bytes();
            if c < 0 || c >= line.len() as i32 {
                return false;
            }
            let ch = line[c as usize] as char;
            ch != '.' && ch != ' '
        };
        let w = rows.iter().map(|l| l.len()).max().unwrap_or(0) as i32;
        for r in -1..=h {
            for c in -1..=w {
                if filled(c, r) {
                    continue;
                }
                if filled(c - 1, r) || filled(c + 1, r) || filled(c, r - 1) || filled(c, r + 1) {
                    let cx = if flip { w - 1 - c } else { c };
                    gb.put(
                        left + cx,
                        bottom - h + r,
                        rgb(0.02, 0.02, 0.03),
                        normalize([0.0, 0.2, 0.95]),
                        ground_y,
                        0.75 * alpha,
                    );
                }
            }
        }
    }
    for (r, line) in rows.iter().enumerate() {
        let bytes = line.as_bytes();
        let w = bytes.len() as i32;
        for (c, &b) in bytes.iter().enumerate() {
            let ch = b as char;
            if ch == '.' || ch == ' ' {
                continue;
            }
            let entry = match pal.iter().find(|p| p.0 == ch) {
                Some(e) => e,
                None => continue,
            };
            let cx = if flip { w - 1 - c as i32 } else { c as i32 };
            let wx = left + cx;
            let wy = bottom - h + r as i32;
            let mut alb = entry.1;
            if let Some((tc, k)) = tint {
                alb = alb.lerp(tc, k.clamp(0.0, 1.0));
            }
            let nx = ((cx as f32 + 0.5) / w as f32 - 0.5) * 1.3;
            gb.put(wx, wy, alb, normalize([nx, 0.2, 0.95]), ground_y, alpha);
            let em = entry.2;
            if em > 0.0 {
                let k = if em >= 1.0 { glow } else { em };
                gb.emit(wx, wy, entry.1 * (k * alpha));
            }
        }
    }
}

/// Where and how the player sprite is drawn this frame.
pub struct Pose {
    pub rows: Rows,
    pub flip: bool,
    pub left: i32,
    pub bottom: i32,
    pub foot_x: f32,
    pub foot_y: f32,
}

pub fn player_pose(p: &Player) -> Pose {
    let (rx, ry) = p.render_pos();
    let foot_x = rx * 4.0 + 2.0;
    let foot_y = ry * 4.0 + 4.0;
    let moving = p.move_t < 1.0;
    let frame = if moving {
        ((p.walk_phase * 2.0) as i32 & 1) as usize
    } else {
        0
    };
    let (rows, flip) = match p.facing {
        Dir::Down => (PLAYER_DOWN[frame], false),
        Dir::Up => (PLAYER_UP[frame], false),
        Dir::Right => (PLAYER_SIDE[frame], false),
        Dir::Left => (PLAYER_SIDE[frame], true),
    };
    let left = (foot_x - if flip { 3.5 } else { 2.5 }).round() as i32;
    let bob = if moving && frame == 1 { 1 } else { 0 };
    Pose {
        rows,
        flip,
        left,
        bottom: foot_y.round() as i32 - bob,
        foot_x,
        foot_y,
    }
}

/// World pixel center of the lantern glass.
pub fn lantern_px(pose: &Pose) -> (f32, f32) {
    let h = pose.rows.len() as i32;
    let w = pose.rows[0].len() as i32;
    let mut found = (w - 1, h / 2);
    for (r, line) in pose.rows.iter().enumerate() {
        if let Some(c) = line.find('G') {
            found = (c as i32, r as i32);
        }
    }
    let cx = if pose.flip { w - 1 - found.0 } else { found.0 };
    (
        (pose.left + cx) as f32 + 0.5,
        (pose.bottom - h + found.1) as f32 + 0.5,
    )
}

// ---------------------------------------------------------------------------
// 5x7 bitmap font (title and ending lettering)
// ---------------------------------------------------------------------------

pub fn glyph(c: char) -> Option<[u8; 7]> {
    Some(match c {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        _ => return None,
    })
}
