//! What things sound like: the game's side of the sound.
//!
//! The audio module knows how grass, stone, iron, a wolf or a coin sound.
//! This module knows which tile is grass, which weapon is iron and which
//! creature has a wolf's throat. It also listens for the bearer: how near
//! water is, how near a fire.

use crate::audio::{Beast, Blade, Body, Matter, Sfx, Stuff, Surface};
use crate::entities::Kind;
use crate::game::{Game, Mode};
use crate::quest::{stage, Item, Portrait, Weapon};
use crate::typist::Hand;
use crate::world::{MapId, Tile};

/// What a footstep sounds like on a tile.
pub fn surface(t: Tile) -> Surface {
    match t {
        Tile::Bridge | Tile::Pier => Surface::Wood,
        Tile::Marsh | Tile::Bog => Surface::Mud,
        Tile::Sand | Tile::Snow | Tile::Ash | Tile::DryBed | Tile::CrackedPeat => Surface::Sand,
        Tile::Road
        | Tile::Plaza
        | Tile::Rubble
        | Tile::Bones
        | Tile::Stone
        | Tile::SpireFloor
        | Tile::SpireOpen
        | Tile::Rune
        | Tile::CryptFloor
        | Tile::NaveFloor
        | Tile::MineFloor
        | Tile::Rail
        | Tile::TempleFloor
        | Tile::DeepFloor
        | Tile::Pedestal
        | Tile::BrokenUrn
        | Tile::StairsDown
        | Tile::StairsUp => Surface::Hard,
        Tile::Reeds | Tile::Ford => Surface::Wet,
        t if t.is_water() => Surface::Wet,
        _ => Surface::Soft,
    }
}

/// What a tile is made of when you walk into it. Water, a drop and the
/// dark make no sound.
pub fn matter(t: Tile) -> Option<Matter> {
    use Tile::*;
    Some(match t {
        Void | Chasm | Pit | Water | Ocean | Lake | Pool | BogPool => return None,
        Tree | DeadTree | Pine | Oak | Birch | Snag | Stump | Woodpile | Fence | Door
        | HouseWall | Roof | Boards | Beam | Pew | Coffin | Table | Cart | Chest | ChestOpen
        | Lectern | TempleDoor | CryptDoor => Matter::Wood,
        Bush | BerryBush | BerryBushPicked | Thorn | DeadBush => Matter::Leaves,
        Banner => Matter::Cloth,
        Window | LitWindow | Crystal | Urn | BindingUrn => Matter::Glass,
        Anvil | Bell | Brazier | OreVein | SpireGate | CorpseCandle => Matter::Metal,
        _ => Matter::Stone,
    })
}

/// The sound of a weapon.
pub fn blade(w: Weapon) -> Blade {
    match w {
        Weapon::Hands => Blade::Hands,
        Weapon::GraveIron => Blade::Iron,
        Weapon::SilverKnife => Blade::Silver,
        Weapon::Oar => Blade::Oar,
        Weapon::Starforged => Blade::Star,
    }
}

/// The sound of a death.
pub fn body(k: Kind) -> Body {
    match k {
        Kind::Shade | Kind::Spawn | Kind::Echo => Body::Shadow,
        Kind::Wight | Kind::Husk | Kind::Mimic => Body::Bone,
        Kind::Moth | Kind::Leech | Kind::Crawler => Body::Small,
        _ => Body::Flesh,
    }
}

/// Whose throat a creature has. Moths have none.
pub fn beast(k: Kind) -> Option<Beast> {
    Some(match k {
        Kind::Shade | Kind::Spawn | Kind::Echo => Beast::Shade,
        Kind::Hollowed | Kind::Wight | Kind::Drowned | Kind::Husk => Beast::Undead,
        Kind::Crawler | Kind::Leech => Beast::Vermin,
        Kind::Antlered => Beast::Stag,
        Kind::BarrowKing => Beast::King,
        Kind::Mimic | Kind::MereMother | Kind::Burrower => Beast::Giant,
        Kind::Deer => Beast::Deer,
        Kind::Rabbit => Beast::Rabbit,
        Kind::Fox => Beast::Fox,
        Kind::Boar => Beast::Boar,
        Kind::Wolf => Beast::Wolf,
        Kind::Bear => Beast::Bear,
        Kind::Bird => Beast::Bird,
        Kind::Moth => return None,
    })
}

/// The sound of taking something up: what it is made of. What matters to
/// the story rings.
pub fn item_sound(item: Item) -> Sfx {
    use Item::*;
    Sfx::Pickup(match item {
        Bitterroot | Nightcap | RawMeat | CookedMeat | Berries | BrownCap | GhostCap | RawFish
        | CookedFish | AnimalFat | Feather | SickFish | DeadMouse | SpareWick | Waterskin => {
            Stuff::Soft
        }
        GraveCoin => Stuff::Coin,
        JournalPage | TobinsLedger => Stuff::Paper,
        LanternOil | Bottle | WoodsmanFlask => Stuff::Glass,
        StarIron | WolfFang | ShrineTooth => Stuff::Stone,
        Arrow | WoodenDuck | FishingRod | HuntingBow => Stuff::Wood,
        RustyPick | Shovel | BramsAxe | Tinderbox | BellClapper | BarrowKey | PilgrimCompass => {
            Stuff::Metal
        }
        _ => return Sfx::Treasure,
    })
}

/// How someone's words are heard while they are written out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speech {
    /// the cat says what cats say, once a page
    Meow,
    /// typed on their own typewriter (its number, see audio::sfx)
    Types(u8),
}

/// How someone speaks, and how they type (see typist.rs: their pace, how
/// even their hand is, how often they stop to think).
pub fn speech(p: Portrait) -> (Speech, Hand) {
    use Portrait::*;
    match p {
        // the story itself, stones and books: a machine of their own, and
        // an even hand that never stops to think
        Stone | Sun | Lantern => (Speech::Types(6), Hand::new(0.9, 0.12, 0.0)),
        Soot => (Speech::Meow, Hand::new(1.0, 0.3, 0.03)),
        // the gravedigger's careful hand, the smith's heavy one
        Tobin => (Speech::Types(0), Hand::new(1.05, 0.15, 0.05)),
        Garrick => (Speech::Types(0), Hand::new(0.95, 0.25, 0.03)),
        // the Grey Hart and the ferryman: slow, and sure of every word
        Hart | Charon => (Speech::Types(1), Hand::new(1.15, 0.16, 0.05)),
        // the elder weighs her words
        Maren => (Speech::Types(2), Hand::new(1.05, 0.2, 0.07)),
        // the woodcutter types straight on; the pilgrim has lost the way
        Bram => (Speech::Types(3), Hand::new(1.0, 0.2, 0.03)),
        Pilgrim => (Speech::Types(3), Hand::new(1.0, 0.3, 0.09)),
        Ilse => (Speech::Types(4), Hand::new(1.05, 0.18, 0.04)),
        Hester => (Speech::Types(5), Hand::new(1.0, 0.25, 0.05)),
        // a child: quick, in fits and starts
        Wren => (Speech::Types(7), Hand::new(0.95, 0.38, 0.07)),
        // the dead and the straw man: unsteady, halting
        Shade | Scarecrow => (Speech::Types(8), Hand::new(1.2, 0.4, 0.12)),
        // the gods: slow, and they stop to think
        Ysh | Nhal => (Speech::Types(9), Hand::new(1.25, 0.3, 0.12)),
    }
}

/// Who types on typewriter `m` (for the sound gallery).
pub fn typist_of(m: u8) -> Portrait {
    use Portrait::*;
    match m {
        0 => Tobin,
        1 => Hart,
        2 => Maren,
        3 => Bram,
        4 => Ilse,
        5 => Hester,
        6 => Lantern,
        7 => Wren,
        8 => Shade,
        _ => Ysh,
    }
}

impl Game {
    /// How near water and fire are to the bearer (0..1 each): a lake laps,
    /// a river runs, a campfire crackles. When the drought has taken the
    /// water, the bed is dry and silent.
    pub fn air(&self) -> (f32, f32) {
        if !matches!(
            self.mode,
            Mode::Playing | Mode::Dialogue | Mode::Inventory | Mode::Journal
        ) {
            return (0.0, 0.0);
        }
        let (px, py) = (self.player.x, self.player.y);
        let m = self.map();
        let reach = 7;
        let (mut water, mut fire) = (0.0f32, 0.0f32);
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                if d > reach as f32 {
                    continue;
                }
                let near = 1.0 - d / (reach as f32 + 1.0);
                match m.get(px + dx, py + dy) {
                    // running water is loud, still water only laps
                    Tile::Ford => water += near * 0.5,
                    Tile::Water => water += near * 0.22,
                    Tile::Ocean => water += near * 0.12,
                    Tile::Lake | Tile::Pool | Tile::BogPool => water += near * 0.07,
                    Tile::Campfire | Tile::CorpseCandle => fire = fire.max(near * near),
                    _ => {}
                }
            }
        }
        if self.cur == MapId::Spire {
            for b in self.braziers.iter().filter(|b| b.lit) {
                fire = fire.max(self.fire_near(b.x, b.y, reach) * 0.8);
            }
        }
        // a lit shrine burns with a small, steady flame
        for s in self.shrines.iter().filter(|s| s.lit && s.map == self.cur) {
            fire = fire.max(self.fire_near(s.x, s.y, reach) * 0.45);
        }
        // the land is drying: what water is left is still
        if self.cur == MapId::Wild && self.quest.stage < stage::HEALED {
            water *= (1.0 - self.drought * 1.4).max(0.0);
        }
        (water.min(1.0), fire.min(1.0))
    }

    fn fire_near(&self, x: i32, y: i32, reach: i32) -> f32 {
        let dx = (x - self.player.x) as f32;
        let dy = (y - self.player.y) as f32;
        let near = (1.0 - (dx * dx + dy * dy).sqrt() / (reach as f32 + 1.0)).max(0.0);
        near * near
    }
}
