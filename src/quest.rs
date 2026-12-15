//! Quest logic: items, inventory, story stages, flags, side quests, secrets
//! and all dialogue.
//!
//! The main story advances through a stage counter. Eleven side quests have
//! their own state, and twenty-two secrets wait to be found. NPC dialogue is
//! chosen from all of this, and every script carries effects that are
//! applied when the conversation ends. A script can end in a choice.
//!
//! Part two: Nhal, who keeps the water, is as old as Ysh. While Ysh kept
//! the vale dark, Nhal slept. The returning sun wakes it, and it calls every
//! river home. People in the first part already sense it: the voice in the
//! well, the sinking mere, the rivers nobody remembers, the pilgrim's pages,
//! the stone on the isle. Only those who finish the side quest of the Mere's
//! pearl get a choice at the very end; everyone else must strike.

use std::collections::HashSet;

// ---------------------------------------------------------------------------
// Items
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Item {
    LanternOil,
    FlameShard,
    Bitterroot,
    Locket,
    MothCharm,
    GraveIron,
    StarforgedBlade,
    BarrowKey,
    GraveCoin,
    Nightcap,
    StarIron,
    RustyPick,
    Shovel,
    TobinsLedger,
    BramsAxe,
    HuntingBow,
    Arrow,
    WoodsmanFlask,
    BellClapper,
    JournalPage,
    PilgrimCompass,
    SilverHairpin,
    Starglass,
    MoonGlass,
    SpareWick,
    DeadMouse,
    WoodenDuck,
    ShrineTooth,
    // the open world
    RawMeat,
    CookedMeat,
    Berries,
    BrownCap,
    GhostCap,
    RawFish,
    CookedFish,
    AnimalFat,
    FishingRod,
    Tinderbox,
    Feather,
    Sunstone,
    WolfFang,
    Bottle,
    // the drought
    MerePearl,
    Waterskin,
    SickFish,
    // weapons earned in side quests
    SilverKnife,
    CharonsOar,
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::LanternOil => "Lantern Oil",
            Item::FlameShard => "Flame Shard",
            Item::Bitterroot => "Bitterroot",
            Item::Locket => "Tarnished Locket",
            Item::MothCharm => "Moth Charm",
            Item::GraveIron => "Grave-Iron Blade",
            Item::StarforgedBlade => "Starforged Blade",
            Item::BarrowKey => "Barrow Key",
            Item::GraveCoin => "Grave Coin",
            Item::Nightcap => "Nightcap",
            Item::StarIron => "Star Iron",
            Item::RustyPick => "Rusty Pick",
            Item::Shovel => "Tobin's Shovel",
            Item::TobinsLedger => "Tobin's Ledger",
            Item::BramsAxe => "Bram's Axe",
            Item::HuntingBow => "Hunting Bow",
            Item::Arrow => "Arrow",
            Item::WoodsmanFlask => "Woodsman's Flask",
            Item::BellClapper => "Bell Clapper",
            Item::JournalPage => "Journal Page",
            Item::PilgrimCompass => "Pilgrim's Compass",
            Item::SilverHairpin => "Silver Hairpin",
            Item::Starglass => "Maren's Starglass",
            Item::MoonGlass => "Moon Glass",
            Item::SpareWick => "Spare Wick",
            Item::DeadMouse => "Dead Mouse",
            Item::WoodenDuck => "Wooden Duck",
            Item::ShrineTooth => "Shrine Tooth",
            Item::RawMeat => "Raw Meat",
            Item::CookedMeat => "Cooked Meat",
            Item::Berries => "Berries",
            Item::BrownCap => "Brown Cap",
            Item::GhostCap => "Ghost Cap",
            Item::RawFish => "Raw Fish",
            Item::CookedFish => "Cooked Fish",
            Item::AnimalFat => "Animal Fat",
            Item::FishingRod => "Fishing Rod",
            Item::Tinderbox => "Tinderbox",
            Item::Feather => "Feather",
            Item::Sunstone => "Sunstone",
            Item::WolfFang => "Wolf Fang",
            Item::Bottle => "Message in a Bottle",
            Item::MerePearl => "Mere Pearl",
            Item::Waterskin => "Waterskin",
            Item::SickFish => "Sick Fish",
            Item::SilverKnife => "Silver Knife",
            Item::CharonsOar => "Charon's Oar",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Item::LanternOil => "Shrine oil in a cloudy flask. Pour it on a cold wayshrine to rekindle it.",
            Item::FlameShard => "A splinter of fallen starfire, cold to the touch. The Spire's seal wants three.",
            Item::Bitterroot => "A pale, bitter root. Chew it to recover vigor. (key H)",
            Item::Locket => "Silver, tarnished black. A small eye is carved on the lid. It will not open.",
            Item::MothCharm => "Dried moth wings on a thread. Ash moths leave your flame alone, and your lantern burns slower.",
            Item::GraveIron => "A crooked blade beaten from coffin nails. Shades fear it: it bites shadows fully. (X switches)",
            Item::StarforgedBlade => "Star iron. The hardest blow; every strike flares and stuns, and costs a little oil.",
            Item::BarrowKey => "A heavy iron key, cold from twenty years in a gravedigger's pocket.",
            Item::GraveCoin => "An old coin with an eye stamped on both sides. Charon the ferryman wants six.",
            Item::Nightcap => "A glowing mushroom from the forest floor. Hester wants six.",
            Item::StarIron => "A heavy chunk of iron that fell from the sky. Garrick wants three.",
            Item::RustyPick => "Garrick's old pick. Strike glinting veins in the mine walls with it.",
            Item::Shovel => "Tobin's shovel. Walk into loose earth to dig up what was buried.",
            Item::TobinsLedger => "A brown ledger full of names, in Tobin's careful hand.",
            Item::BramsAxe => "A woodcutter's axe, notched and cold. Bram will want it back.",
            Item::HuntingBow => "Bram's old bow. Press F to loose an arrow the way you face.",
            Item::Arrow => "Fletched with grey feathers. Missed arrows can often be picked up again.",
            Item::WoodsmanFlask => "Fill it at a shrine; use it to feed your lantern anywhere, once per filling.",
            Item::BellClapper => "The iron tongue of the chapel bell. It still hums faintly.",
            Item::JournalPage => "A water stained page in a shaking hand. The pilgrim lost three.",
            Item::PilgrimCompass => "Its needle points to what you are looking for. See the bottom bar.",
            Item::SilverHairpin => "A silver hairpin with a tiny carved eye, like the locket's.",
            Item::Starglass => "A small brass telescope. Maren left it on the old watchtower.",
            Item::MoonGlass => "Pale glass from the isle. Your lantern holds more oil now.",
            Item::SpareWick => "A spare wick, and a note: thank you for playing in the dark.",
            Item::DeadMouse => "A gift from Soot. You are loved.",
            Item::WoodenDuck => "A little wooden duck. It squeaks. In the Black Mere, nothing is scarier.",
            Item::ShrineTooth => "A tooth from a shrine that was not a shrine. Do not think about it.",
            Item::RawMeat => "Raw meat. Better cooked at a campfire. Eat with G.",
            Item::CookedMeat => "Cooked meat. Very filling. Eat with G.",
            Item::Berries => "A handful of berries. A little food. Eat with G.",
            Item::BrownCap => "A plain brown mushroom. Safe, and a little filling.",
            Item::GhostCap => "A pale mushroom. Something about it feels wrong to eat.",
            Item::RawFish => "A fresh fish. Better cooked at a campfire.",
            Item::CookedFish => "A cooked fish. Filling. Eat with G.",
            Item::AnimalFat => "Rendered fat. Use it to feed your lantern a little.",
            Item::FishingRod => "Stand by water and press E facing it. When it bites, press E again.",
            Item::Tinderbox => "Flint and dry moss. Press B to build a campfire in front of you.",
            Item::Feather => "A feather. Use two from your pack to fletch three arrows.",
            Item::Sunstone => "A warm stone from the first morning. The temple wants five.",
            Item::WolfFang => "A wolf's fang. A trophy, nothing more.",
            Item::Bottle => "A note: if you are reading this, there is another vale. There always is.",
            Item::MerePearl => "A black pearl the Mother of the Mere let fall. It is always wet, even in the driest heat.",
            Item::Waterskin => "Three draughts of water. It fills itself whenever you drink at fresh water. Drink with T.",
            Item::SickFish => "A grey-eyed fish from a dying lake. Eating it is a bad idea, but so is starving.",
            Item::SilverKnife => "Wren's mother's knife. Very fast; silver bites the restless dead. Weak on shadows.",
            Item::CharonsOar => "Charon's old oar. Slow, sweeps three tiles at once, knocks foes far back. Weak on shadows.",
        }
    }

    /// How much hunger a food restores (open world).
    pub fn food(self) -> Option<f32> {
        match self {
            Item::CookedMeat => Some(35.0),
            Item::CookedFish => Some(25.0),
            Item::RawMeat => Some(12.0),
            Item::RawFish => Some(8.0),
            Item::Berries => Some(8.0),
            Item::BrownCap => Some(6.0),
            Item::GhostCap => Some(3.0),
            Item::SickFish => Some(6.0),
            _ => None,
        }
    }

    /// Kept when the world turns to morning.
    pub fn survives_dawn(self) -> bool {
        matches!(
            self,
            Item::Bitterroot
                | Item::MothCharm
                | Item::GraveIron
                | Item::StarforgedBlade
                | Item::Shovel
                | Item::RustyPick
                | Item::HuntingBow
                | Item::Arrow
                | Item::WoodsmanFlask
                | Item::PilgrimCompass
                | Item::MoonGlass
                | Item::SpareWick
                | Item::DeadMouse
                | Item::WoodenDuck
                | Item::ShrineTooth
                | Item::LanternOil
                | Item::MerePearl
                | Item::SilverKnife
                | Item::CharonsOar
        )
    }
}

/// Things and how many: chest contents, buried treasure.
pub type Loot = Vec<(Item, u32)>;

/// What is in your hand when you walk into something that bites.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weapon {
    Hands,
    GraveIron,
    SilverKnife,
    Oar,
    Starforged,
}

impl Weapon {
    pub const ALL: [Weapon; 5] = [
        Weapon::Hands,
        Weapon::GraveIron,
        Weapon::SilverKnife,
        Weapon::Oar,
        Weapon::Starforged,
    ];

    pub fn item(self) -> Option<Item> {
        match self {
            Weapon::Hands => None,
            Weapon::GraveIron => Some(Item::GraveIron),
            Weapon::SilverKnife => Some(Item::SilverKnife),
            Weapon::Oar => Some(Item::CharonsOar),
            Weapon::Starforged => Some(Item::StarforgedBlade),
        }
    }

    pub fn of(item: Item) -> Option<Weapon> {
        Weapon::ALL.iter().copied().find(|w| w.item() == Some(item))
    }

    pub fn name(self) -> &'static str {
        match self {
            Weapon::Hands => "bare hands",
            Weapon::GraveIron => "Grave-Iron Blade",
            Weapon::SilverKnife => "Silver Knife",
            Weapon::Oar => "Charon's Oar",
            Weapon::Starforged => "Starforged Blade",
        }
    }

    /// For the HUD.
    pub fn short(self) -> &'static str {
        match self {
            Weapon::Hands => "FISTS",
            Weapon::GraveIron => "IRON",
            Weapon::SilverKnife => "SILVER",
            Weapon::Oar => "OAR",
            Weapon::Starforged => "STAR",
        }
    }

    pub fn damage(self) -> i32 {
        match self {
            Weapon::Hands => 1,
            Weapon::GraveIron | Weapon::SilverKnife => 2,
            Weapon::Oar | Weapon::Starforged => 3,
        }
    }

    /// Seconds between blows.
    pub fn cooldown(self) -> f32 {
        match self {
            Weapon::Hands | Weapon::GraveIron => 0.32,
            Weapon::SilverKnife => 0.17,
            Weapon::Oar => 0.48,
            Weapon::Starforged => 0.34,
        }
    }

    /// Tiles a struck foe is thrown back.
    pub fn knockback(self) -> i32 {
        if self == Weapon::Oar {
            2
        } else {
            1
        }
    }

    /// Which weapon is better, for picking one up.
    pub fn rank(self) -> u8 {
        match self {
            Weapon::Hands => 0,
            Weapon::GraveIron => 1,
            Weapon::SilverKnife | Weapon::Oar => 2,
            Weapon::Starforged => 3,
        }
    }
}

pub struct Inventory {
    pub items: Vec<(Item, u32)>,
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory::new()
    }
}

impl Inventory {
    pub fn new() -> Inventory {
        Inventory { items: Vec::new() }
    }

    pub fn count(&self, it: Item) -> u32 {
        self.items
            .iter()
            .find(|(i, _)| *i == it)
            .map(|(_, n)| *n)
            .unwrap_or(0)
    }

    pub fn has(&self, it: Item) -> bool {
        self.count(it) > 0
    }

    pub fn add(&mut self, it: Item, n: u32) {
        if n == 0 {
            return;
        }
        if let Some(e) = self.items.iter_mut().find(|(i, _)| *i == it) {
            e.1 += n;
        } else {
            self.items.push((it, n));
        }
    }

    pub fn take(&mut self, it: Item, n: u32) -> bool {
        if let Some(pos) = self.items.iter().position(|(i, c)| *i == it && *c >= n) {
            self.items[pos].1 -= n;
            if self.items[pos].1 == 0 {
                self.items.remove(pos);
            }
            true
        } else {
            false
        }
    }
}

// ---------------------------------------------------------------------------
// People
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NpcId {
    Maren,
    Ilse,
    Tobin,
    Wren,
    Hart,
    Pilgrim,
    Hester,
    Garrick,
    Bram,
    Charon,
    Boat,
    Soot,
    Scarecrow,
    Fawn,
    LastShade,
}

impl NpcId {
    pub fn name(self) -> &'static str {
        match self {
            NpcId::Maren => "Elder Maren",
            NpcId::Ilse => "Sister Ilse",
            NpcId::Tobin => "Tobin, the Gravedigger",
            NpcId::Wren => "Wren",
            NpcId::Hart => "The Grey Hart",
            NpcId::Pilgrim => "A Lost Pilgrim",
            NpcId::Hester => "Hester, the Herbwife",
            NpcId::Garrick => "Garrick, the Smith",
            NpcId::Bram => "Bram, the Woodcutter",
            NpcId::Charon | NpcId::Boat => "Charon, the Ferryman",
            NpcId::Soot => "Soot",
            NpcId::Scarecrow => "The Scarecrow",
            NpcId::Fawn => "A Pale Fawn",
            NpcId::LastShade => "The Last Shade",
        }
    }

    pub fn portrait(self) -> Portrait {
        match self {
            NpcId::Maren => Portrait::Maren,
            NpcId::Ilse => Portrait::Ilse,
            NpcId::Tobin => Portrait::Tobin,
            NpcId::Wren => Portrait::Wren,
            NpcId::Hart | NpcId::Fawn => Portrait::Hart,
            NpcId::Pilgrim => Portrait::Pilgrim,
            NpcId::Hester => Portrait::Hester,
            NpcId::Garrick => Portrait::Garrick,
            NpcId::Bram => Portrait::Bram,
            NpcId::Charon | NpcId::Boat => Portrait::Charon,
            NpcId::Soot => Portrait::Soot,
            NpcId::Scarecrow => Portrait::Scarecrow,
            NpcId::LastShade => Portrait::Shade,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Portrait {
    Maren,
    Ilse,
    Tobin,
    Wren,
    Hart,
    Pilgrim,
    Hester,
    Garrick,
    Bram,
    Charon,
    Soot,
    Scarecrow,
    Shade,
    Lantern,
    Ysh,
    Stone,
    Sun,
    Nhal,
}

// ---------------------------------------------------------------------------
// Stages, flags, side quests, secrets, effects
// ---------------------------------------------------------------------------

pub mod stage {
    pub const START: u8 = 0;
    pub const SEE_ILSE: u8 = 1;
    pub const SEEK_HART: u8 = 2;
    pub const SHARDS: u8 = 3;
    pub const TO_SPIRE: u8 = 4;
    pub const IN_SPIRE: u8 = 5;
    pub const BOSS: u8 = 6;
    pub const END: u8 = 7;
    pub const WILD: u8 = 8;
    /// part two: the wellspring has opened
    pub const THIRST: u8 = 9;
    /// Nhal is awake
    pub const DEEP: u8 = 10;
    /// the water has come home
    pub const HEALED: u8 = 11;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Flag {
    OilGiven,
    BladeGiven,
    WrenAsked,
    LocketReturned,
    MetPilgrim,
    KeyGiven,
    MarkersRevealed,
    HerbBonus,
    ShrinesBlessed,
    KingDead,
    MotherDead,
    BurrowerDead,
    BarrowOpen,
    MineOpen,
    TempleOpen,
    DawnSeen,
    NhalSlain,
    PearlGiven,
    /// you walked the streets of Lowfold, the drowned village
    LowfoldSeen,
    /// you gave the pale fawn water by the last pool
    FawnWatered,
    /// the pale fawn died of thirst
    FawnLost,
    /// you climbed what is left of the watchtower
    TowerClimbed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    Locket,
    Hairpin,
    Ledger,
    Nightcaps,
    StarIron,
    Axe,
    Ferry,
    Pages,
    Bell,
    Starglass,
    Pearl,
}

impl Side {
    pub const ALL: [Side; 11] = [
        Side::Locket,
        Side::Hairpin,
        Side::Ledger,
        Side::Nightcaps,
        Side::StarIron,
        Side::Axe,
        Side::Ferry,
        Side::Pages,
        Side::Bell,
        Side::Starglass,
        Side::Pearl,
    ];

    fn index(self) -> usize {
        Side::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn title(self) -> &'static str {
        match self {
            Side::Locket => "The Silver Locket",
            Side::Hairpin => "The Long Way Round",
            Side::Ledger => "Every Name",
            Side::Nightcaps => "Six Nightcaps",
            Side::StarIron => "Iron from the Sky",
            Side::Axe => "The Antlered Man",
            Side::Ferry => "Payment for the Ferryman",
            Side::Pages => "The Pilgrim's Pages",
            Side::Bell => "The Drowned Bell",
            Side::Starglass => "Maren's Starglass",
            Side::Pearl => "The Mere's Pearl",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SideState {
    Unknown,
    Active,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Egg {
    SaveGrave,
    WellVoice,
    SootGift,
    Scarecrow,
    DevRoom,
    MoonCode,
    WoodenDuck,
    ClockStone,
    YshDiary,
    MimicShrine,
    WorldsEnd,
    MothStatue,
    SunBlink,
    LastShade,
    Fawn,
    Bottle,
    LastFish,
    Pearl,
    DrownedBell,
    NightMass,
    DawnCircle,
    TableForTwo,
}

impl Egg {
    pub const ALL: [Egg; 22] = [
        Egg::SaveGrave,
        Egg::WellVoice,
        Egg::SootGift,
        Egg::Scarecrow,
        Egg::DevRoom,
        Egg::MoonCode,
        Egg::WoodenDuck,
        Egg::ClockStone,
        Egg::YshDiary,
        Egg::MimicShrine,
        Egg::WorldsEnd,
        Egg::MothStatue,
        Egg::SunBlink,
        Egg::LastShade,
        Egg::Fawn,
        Egg::Bottle,
        Egg::LastFish,
        Egg::Pearl,
        Egg::DrownedBell,
        Egg::NightMass,
        Egg::DawnCircle,
        Egg::TableForTwo,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Egg::SaveGrave => "The grave of your save file",
            Egg::WellVoice => "The voice in the well",
            Egg::SootGift => "Soot's gift",
            Egg::Scarecrow => "The scarecrow that sees",
            Egg::DevRoom => "The room behind the cracked wall",
            Egg::MoonCode => "The moon lantern",
            Egg::WoodenDuck => "The duck of the Black Mere",
            Egg::ClockStone => "The stone that knows the time",
            Egg::YshDiary => "Ysh's diary",
            Egg::MimicShrine => "The shrine with teeth",
            Egg::WorldsEnd => "The end of the world",
            Egg::MothStatue => "The moths bow",
            Egg::SunBlink => "The sun blinked",
            Egg::LastShade => "The last shade",
            Egg::Fawn => "The pale fawn",
            Egg::Bottle => "A message from another vale",
            Egg::LastFish => "The last fish",
            Egg::Pearl => "The daughter's pearl",
            Egg::DrownedBell => "The bell of Lowfold",
            Egg::NightMass => "The congregation of lights",
            Egg::DawnCircle => "The stones that remember the sun",
            Egg::TableForTwo => "A table set for two",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Effect {
    Stage(u8),
    Give(Item, u32),
    Take(Item, u32),
    Set(Flag),
    Msg(String),
    Start(Side),
    Finish(Side),
    Egg(Egg),
    MaxHp(i32),
    MaxFuel(f32),
    RelightShrines,
    FerryToIsle,
    FerryBack,
    /// 1: Nhal is slain, 2: the pearl is given back
    NhalEnding(u8),
    /// a sip from your waterskin for the pale fawn
    WaterFawn,
}

/// One answer at the end of a conversation.
#[derive(Clone, Debug)]
pub struct Choice {
    pub label: String,
    pub effects: Vec<Effect>,
}

#[derive(Clone, Debug)]
pub struct Script {
    pub speaker: String,
    pub portrait: Portrait,
    pub pages: Vec<String>,
    pub effects: Vec<Effect>,
    /// If not empty, the last page asks you to pick one.
    pub choices: Vec<Choice>,
}

impl Script {
    pub fn new(speaker: &str, portrait: Portrait, pages: &[&str], effects: Vec<Effect>) -> Script {
        Script {
            speaker: speaker.to_string(),
            portrait,
            pages: pages.iter().map(|s| s.to_string()).collect(),
            effects,
            choices: Vec::new(),
        }
    }

    pub fn text(
        speaker: &str,
        portrait: Portrait,
        pages: Vec<String>,
        effects: Vec<Effect>,
    ) -> Script {
        Script {
            speaker: speaker.to_string(),
            portrait,
            pages,
            effects,
            choices: Vec::new(),
        }
    }

    pub fn with_choices(mut self, choices: Vec<(&str, Vec<Effect>)>) -> Script {
        self.choices = choices
            .into_iter()
            .map(|(l, e)| Choice {
                label: l.to_string(),
                effects: e,
            })
            .collect();
        self
    }
}

pub struct Quest {
    pub stage: u8,
    flags: HashSet<Flag>,
    side: [SideState; 11],
    pub eggs: HashSet<Egg>,
    pub shards_found: u32,
}

impl Default for Quest {
    fn default() -> Self {
        Quest::new()
    }
}

impl Quest {
    pub fn new() -> Quest {
        Quest {
            stage: stage::START,
            flags: HashSet::new(),
            side: [SideState::Unknown; 11],
            eggs: HashSet::new(),
            shards_found: 0,
        }
    }

    pub fn has(&self, f: Flag) -> bool {
        self.flags.contains(&f)
    }

    pub fn set(&mut self, f: Flag) {
        self.flags.insert(f);
    }

    pub fn side(&self, s: Side) -> SideState {
        self.side[s.index()]
    }

    pub fn set_side(&mut self, s: Side, st: SideState) {
        self.side[s.index()] = st;
    }

    pub fn sides_done(&self) -> usize {
        self.side.iter().filter(|s| **s == SideState::Done).count()
    }

    pub fn objective(&self) -> String {
        match self.stage {
            stage::START => "Speak with Elder Maren at the village well.".into(),
            stage::SEE_ILSE => "Ask Sister Ilse at the chapel, north of the well, for shrine oil.".into(),
            stage::SEEK_HART => "Go east into Duskwood. Seek the Grey Hart in its northern glade.".into(),
            stage::SHARDS => {
                let mut left = Vec::new();
                if !self.has(Flag::KingDead) {
                    left.push("the Barrow under the cemetery");
                }
                if !self.has(Flag::MotherDead) {
                    left.push("the Nave under the Black Mere");
                }
                if !self.has(Flag::BurrowerDead) {
                    left.push("the Starfall Mine in the north");
                }
                if left.is_empty() {
                    format!("Flame Shards {}/3. Pick up what the guardians dropped.", self.shards_found)
                } else {
                    format!("Flame Shards {}/3. Seek {}.", self.shards_found, left.join(", "))
                }
            }
            stage::TO_SPIRE => "Carry the three Flame Shards east, to the gate of the Hollow Spire.".into(),
            stage::IN_SPIRE => "Go deeper into the Hollow Spire. Find Ysh.".into(),
            stage::BOSS => "Light the four braziers. Strike Ysh while its eye is open.".into(),
            stage::WILD => "The morning is yours. Five sunstones wait for the temple. Drink while there is water.".into(),
            stage::THIRST => "The lakes are gone. Go down the wellspring where the last water drained. Find Nhal.".into(),
            stage::DEEP => "Break the four urns that hold the rivers. Strike Nhal when it rises to breathe.".into(),
            stage::HEALED => "The water has come home.".into(),
            _ => "The lantern is going out.".into(),
        }
    }

    pub fn side_text(&self, s: Side, inv: &Inventory) -> String {
        if self.side(s) == SideState::Done {
            return "Done.".into();
        }
        match s {
            Side::Locket => "Find the silver locket Wren's mother lost in Duskwood.".into(),
            Side::Hairpin => "Wren hopes for any other sign of her mother. A silver hairpin?".into(),
            Side::Ledger => "Find Tobin's ledger somewhere in the Barrow.".into(),
            Side::Nightcaps => format!(
                "Bring Hester six glowing nightcaps from the forest floor ({}/6).",
                inv.count(Item::Nightcap).min(6)
            ),
            Side::StarIron => format!(
                "Mine star iron in the Starfall Mine for Garrick ({}/3).",
                inv.count(Item::StarIron).min(3)
            ),
            Side::Axe => "Take Bram's axe back from the Antlered Man, south of the road.".into(),
            Side::Ferry => format!(
                "Bring six grave coins to Charon at the Black Mere ({}/6).",
                inv.count(Item::GraveCoin).min(6)
            ),
            Side::Pages => format!(
                "Find the pilgrim's three lost journal pages ({}/3).",
                inv.count(Item::JournalPage).min(3)
            ),
            Side::Bell => "Bring the chapel bell's clapper up from the Drowned Nave.".into(),
            Side::Starglass => "Find Maren's starglass on the old watchtower, south-east of the wood.".into(),
            Side::Pearl => "Everything the mere takes washes up on the Isle of Whispers, Charon says. Find the Mother's black pearl there.".into(),
        }
    }
}

/// Everything dialogue may depend on.
pub struct Ctx<'a> {
    pub q: &'a Quest,
    pub inv: &'a Inventory,
    pub lantern_out: bool,
    pub oil_gift: u32,
    pub soot_pets: u32,
    /// sips left in the waterskin
    pub skin: u32,
    /// where the pale fawn is on its way: 0 meadow, 1 Lowfold, 2 the last
    /// pool, 3 the wellspring steps
    pub fawn_at: usize,
}

// ---------------------------------------------------------------------------
// Dialogue
// ---------------------------------------------------------------------------

pub fn intro_script(difficulty: &str) -> Script {
    Script::text(
        "UMBRA VALE",
        Portrait::Lantern,
        vec![
            "In Umbra Vale the sun has not risen for nine hundred nights. The villagers stopped counting at three hundred.".into(),
            "Far to the east, beneath the Hollow Spire, something old turns in its sleep. Its name is Ysh. Each time it stirs, every flame in the vale burns a little lower.".into(),
            "You carry the last lantern that still burns amber. It is dying, as everything here is dying. Elder Maren is waiting for you at the well.".into(),
            format!("Difficulty: {}. There is no saving, and death is final. If the dark takes you, the vale forgets you and you begin again.", difficulty),
            "WASD or arrows to move. Walk into people to speak, into shrines to pray, into enemies to strike. Space: dodge. L: open the lantern. I: pack, J: journal, M: map, ?: help.".into(),
        ],
        vec![Effect::Msg("Elder Maren waits by the well.".into())],
    )
}

pub fn ysh_intro_script() -> Script {
    Script::new(
        "YSH, THE WAKING GOD",
        Portrait::Ysh,
        &[
            "The chamber is warm and wet, like the inside of a mouth. Something vast lies coiled in the pit, and the walls breathe with it.",
            "Four dead braziers ring the pit. Your lantern trembles toward them, as if it knows what they are for.",
            "...small... light... you are... a dream I am having... hold still... so I can wake...",
        ],
        vec![
            Effect::Stage(stage::BOSS),
            Effect::Msg("Light the four braziers with your lantern. Strike when its eye opens.".into()),
        ],
    )
}

pub fn dawn_script(seed: u64) -> Script {
    Script::text(
        "THE MORNING",
        Portrait::Sun,
        vec![
            "You wake in grass that is wet with dew. Above you, the sky is the color of a held breath, and then, slowly, of morning.".into(),
            "The vale is not the vale you knew. The paths have moved. The hills have moved. It will be different every time you look away from it.".into(),
            "There are deer at the edge of the trees. Birds. The smell of smoke from somewhere. Your lantern still burns, out of habit.".into(),
            "Somewhere in this land wait five sunstones and a temple that remembers the first morning. Or you could simply live here. Nobody is keeping score. (Except the journal.)".into(),
            format!("Eat (G), hunt (F with the bow), fish (E at water), make fire (B). The nights still belong to the dark. World seed {:08X}.", seed as u32),
        ],
        vec![Effect::Stage(stage::WILD)],
    )
}

/// The drought is complete: the last lake drains and part two begins.
pub fn thirst_script() -> Script {
    Script::new(
        "PART TWO: THE THIRST",
        Portrait::Nhal,
        &[
            "The ground shudders. Out in the last lake, the water begins to turn, slowly at first, then faster, and drains away into a hole that was not there yesterday.",
            "From every dry riverbed at once comes a voice like water over stone: THE LIGHT CAME BACK. IT IS SO WARM. I AM SO THIRSTY.",
            "MINE. THE RIVERS ARE MINE. THE RAIN IS MINE. I KEPT THEM WHILE YSH DREAMED THE DARK, AND YOU WOKE ME WITH YOUR LITTLE SUN.",
            "Where the last lake was, a wellspring gapes in the cracked mud, breathing cold air. Nhal is down there, with all the water in the world.",
        ],
        vec![
            Effect::Stage(stage::THIRST),
            Effect::Msg("Find the wellspring where the last lake drained.".into()),
        ],
    )
}

pub fn nhal_wake_script() -> Script {
    Script::new(
        "NHAL, WHO KEEPS THE WATER",
        Portrait::Nhal,
        &[
            "The chamber is cold, and it drips. In the last pool in the world lies something vast and pale, coiled around itself like a sleeping eel.",
            "Four great urns stand around the pool, sweating. Inside them, you can hear rivers.",
            "...a thief... with a little sun... you took the dark from me... you took my daughter... and now you come for my water...",
        ],
        vec![
            Effect::Stage(stage::DEEP),
            Effect::Msg("Break the four urns. Without its rivers, Nhal must rise to breathe.".into()),
        ],
    )
}

/// Nhal lies gasping. Only with the Mere's pearl is there a choice.
pub fn nhal_final_script(has_pearl: bool) -> Script {
    let mut pages = vec![
        "Nhal lies gasping in the mud of its own pool, like the fish in the dry lakes above. Around you the freed rivers rush up the walls, toward the light.".to_string(),
        "...please... it is so dry up there... the sun takes everything... I only wanted to keep it safe...".to_string(),
    ];
    if !has_pearl {
        pages.push("You have nothing to give it. Nothing it would take. There is only the blade, and the rivers waiting to come home.".to_string());
        return Script::text("NHAL", Portrait::Nhal, pages, vec![Effect::NhalEnding(1)]);
    }
    pages.push("The black pearl in your pack is warm and wet. It belonged to the Mother of the Mere. To Nhal's daughter.".to_string());
    Script::text("NHAL", Portrait::Nhal, pages, vec![]).with_choices(vec![
        ("STRIKE", vec![Effect::NhalEnding(1)]),
        (
            "GIVE BACK THE PEARL",
            vec![
                Effect::Take(Item::MerePearl, 1),
                Effect::Set(Flag::PearlGiven),
                Effect::Egg(Egg::Pearl),
                Effect::NhalEnding(2),
            ],
        ),
    ])
}

pub fn npc_script(id: NpcId, c: &Ctx) -> Script {
    let name = id.name();
    let pt = id.portrait();
    let q = c.q;
    let inv = c.inv;
    let s = |pages: &[&str], eff: Vec<Effect>| Script::new(name, pt, pages, eff);
    match id {
        NpcId::Maren => match q.stage {
            stage::START => s(
                &[
                    "So the lantern chose you. It always picks the ones who cannot sleep.",
                    "Listen to me. The Spire in the east is not a tower. It is a lid. Ysh lies beneath it, and Ysh is waking.",
                    "When its eye opens, it drinks the light. Not only ours. All of it. The stars went first. Do you remember stars? No. You were too young.",
                    "Go to Sister Ilse at the chapel, north of here. She keeps the last shrine oil. Then go east through Duskwood and seek the Grey Hart. It remembers how the Spire was shut.",
                ],
                vec![Effect::Stage(stage::SEE_ILSE)],
            ),
            stage::SEE_ILSE | stage::SEEK_HART => s(
                &["The chapel is north, the wood is east. Do not let the flame go out. Not yet."],
                vec![],
            ),
            stage::SHARDS => {
                if q.side(Side::Starglass) == SideState::Unknown {
                    s(
                        &[
                            "Three shards. Of course it is three. Everything old comes in threes, like knocks on a door at night.",
                            "The Barrow lies beneath the cemetery. Tobin keeps the key, and the dead keep the rest.",
                            "One more thing. When I was young I watched the stars from the old watchtower, south-east, past the wood. I left my starglass up there.",
                            "If you find it, bring it to me. It still remembers where things are.",
                        ],
                        vec![Effect::Start(Side::Starglass)],
                    )
                } else if q.side(Side::Starglass) == SideState::Active && inv.has(Item::Starglass) {
                    s(
                        &[
                            "You found it. Look through it. No, not at me. At the dark.",
                            "There. Do you see the little lights? Places the stars remember. I will mark them on your map. Press M.",
                        ],
                        vec![
                            Effect::Take(Item::Starglass, 1),
                            Effect::Finish(Side::Starglass),
                            Effect::Set(Flag::MarkersRevealed),
                        ],
                    )
                } else {
                    Script::text(
                        name,
                        pt,
                        vec![format!(
                            "Three shards: the Barrow, the Black Mere, the Starfall Mine. You have found {}. Hurry, but do not run. Running people trip.",
                            q.shards_found
                        )],
                        vec![],
                    )
                }
            }
            stage::TO_SPIRE => s(
                &["You carry all three. I can feel the warmth of them from here. Or I remember warmth. It is hard to tell anymore."],
                vec![],
            ),
            _ => s(
                &["Do not look back at us. We are only shadows that have not noticed yet."],
                vec![],
            ),
        },
        NpcId::Ilse => {
            if q.stage == stage::START {
                s(
                    &["The shrine still burns, for now. Pray at it if your lantern hungers. Then speak to Maren at the well."],
                    vec![],
                )
            } else if !q.has(Flag::OilGiven) {
                Script::text(
                    name,
                    pt,
                    vec![
                        "Maren sent you. Of course she did. She has been waiting for someone foolish enough.".into(),
                        format!(
                            "Here. {} of shrine oil. The wayshrines in Duskwood have gone cold. Pour oil on a cold stone and it will remember what it was.",
                            if c.oil_gift == 1 { "A flask".to_string() } else { format!("{} flasks", c.oil_gift) }
                        ),
                        "Pray at any lit shrine and your lantern will drink. Nothing else feeds it now. Nothing else burns true.".into(),
                    ],
                    vec![
                        Effect::Give(Item::LanternOil, c.oil_gift),
                        Effect::Set(Flag::OilGiven),
                        Effect::Stage(stage::SEEK_HART),
                    ],
                )
            } else if q.side(Side::Bell) == SideState::Unknown {
                s(
                    &[
                        "Our bell has not rung in nine years. The drowned took its clapper down into the nave beneath the Sunken Chapel. They ring it there, under the water. You can hear it on still nights.",
                        "If you find the clapper, bring it to me. A rung bell remembers every flame it ever called. Every cold shrine in the vale will hear it.",
                    ],
                    vec![Effect::Start(Side::Bell)],
                )
            } else if q.side(Side::Bell) == SideState::Active && inv.has(Item::BellClapper) {
                s(
                    &[
                        "You found it. Wet, and cold, and still singing a little.",
                        "Stand back.",
                        "The bell rings, once, very low. Far away, in the wood and the hills, pale fires answer.",
                        "And something else answers, from very deep. Not a shrine. Something wet, turning over in its sleep. Did you hear it too?",
                    ],
                    vec![
                        Effect::Take(Item::BellClapper, 1),
                        Effect::Finish(Side::Bell),
                        Effect::RelightShrines,
                    ],
                )
            } else if q.side(Side::Bell) == SideState::Active {
                s(
                    &["The clapper is somewhere in the Drowned Nave, below the chapel on the island. Listen for the ringing."],
                    vec![],
                )
            } else {
                s(
                    &["Since the bell rang, I dream of water every night. Deep water, keeping very still, waiting for someone to bring the sun back. I do not like those dreams."],
                    vec![],
                )
            }
        }
        NpcId::Tobin => {
            if !q.has(Flag::BladeGiven) {
                s(
                    &[
                        "Another one walking east? I dig the holes in advance now. Saves everyone time.",
                        "Do not look at me like that. Here. Grave-iron. Old Corrin beat it out of coffin nails. Shades do not like the taste of it.",
                    ],
                    vec![Effect::Give(Item::GraveIron, 1), Effect::Set(Flag::BladeGiven)],
                )
            } else if q.stage >= stage::SHARDS && !q.has(Flag::KeyGiven) {
                s(
                    &[
                        "Maren told you about the Barrow, then. Here. The key is cold because it has been in my pocket for twenty years and I am a cold man.",
                        "The Barrow King is down there. He was a good king, once. That is what makes it worse.",
                        "And if you see a brown ledger down there, in my handwriting, it is mine. I write down everyone I bury. I dropped it running.",
                    ],
                    vec![
                        Effect::Give(Item::BarrowKey, 1),
                        Effect::Set(Flag::KeyGiven),
                        Effect::Start(Side::Ledger),
                    ],
                )
            } else if q.side(Side::Ledger) == SideState::Active && inv.has(Item::TobinsLedger) {
                s(
                    &[
                        "My ledger. Every name is still there. Good. Someone should remember them.",
                        "Take my old shovel. The vale is full of things people buried and forgot. Where the earth is loose, dig.",
                    ],
                    vec![
                        Effect::Take(Item::TobinsLedger, 1),
                        Effect::Give(Item::Shovel, 1),
                        Effect::Finish(Side::Ledger),
                    ],
                )
            } else {
                s(
                    &[
                        "The shades in the wood are not cruel. They are hungry. Your light is the last meal left in the vale.",
                        "Keep it bright and they keep their distance. When the flame gets low, they get bold. Remember that.",
                    ],
                    vec![],
                )
            }
        }
        NpcId::Wren => {
            if q.has(Flag::LocketReturned) {
                if q.side(Side::Hairpin) != SideState::Done && inv.has(Item::SilverHairpin) {
                    s(
                        &[
                            "A hairpin. Hers. With the little eye on it.",
                            "Then she went down into the earth, looking for where the stars fell. She always did go the long way round.",
                            "Take this. It was hers too. A silver knife. She said silver remembers what dead things forget.",
                        ],
                        vec![
                            Effect::Take(Item::SilverHairpin, 1),
                            Effect::Give(Item::SilverKnife, 1),
                            Effect::Give(Item::Bitterroot, 2),
                            Effect::Finish(Side::Hairpin),
                        ],
                    )
                } else if q.side(Side::Hairpin) == SideState::Unknown {
                    s(
                        &["I keep a candle in the window. She also wore a silver hairpin, you know. If you ever see it, I would like to know where."],
                        vec![Effect::Start(Side::Hairpin)],
                    )
                } else {
                    s(&["I keep a candle in the window. For when she comes back."], vec![])
                }
            } else if inv.has(Item::Locket) {
                s(
                    &[
                        "That is hers. That is her locket.",
                        "Then she is still in there, looking. She will come home when the light comes back. Won't she?",
                        "Take this. She made it. It is a moth charm. Moths are never afraid of a lantern.",
                    ],
                    vec![
                        Effect::Take(Item::Locket, 1),
                        Effect::Give(Item::MothCharm, 1),
                        Effect::Set(Flag::LocketReturned),
                        Effect::Finish(Side::Locket),
                    ],
                )
            } else if q.has(Flag::WrenAsked) {
                s(
                    &["Silver, with a little eye carved on the front. She said it was for luck. She went north, I think. Past the old road."],
                    vec![],
                )
            } else {
                s(
                    &[
                        "My mother went into Duskwood to look for the stars. She said they fell in there, between the trees.",
                        "She wore a silver locket. If you find it, will you bring it back? So she knows the way home?",
                    ],
                    vec![Effect::Set(Flag::WrenAsked), Effect::Start(Side::Locket)],
                )
            }
        }
        NpcId::Hart => {
            if q.stage < stage::SHARDS {
                s(
                    &[
                        "Small light. The wood has watched you since you left the old road.",
                        "I was here when the Spire was raised. We did not build it to honor Ysh. We built it to keep its eye shut.",
                        "Ysh is not the only old thing under the vale. There is another, older and colder, that keeps the water. They sleep in turns, those two. While one wakes, the other dreams.",
                        "The lid has cracked. The seal answers only to fire that fell from the sky, and three such fires fell, the night the stars went out.",
                        "One lies in the Barrow beneath your village, held by a king who would not die. One sank into the Black Mere, below the drowned chapel. One struck the northern hills, and men dug after it until the mine swallowed them.",
                        "Bring all three to the Spire's gate. Then go down to where Ysh dreams. What you will do there, I cannot see. My sight ends at that door.",
                    ],
                    vec![Effect::Stage(stage::SHARDS)],
                )
            } else if q.stage == stage::SHARDS {
                Script::text(
                    name,
                    pt,
                    vec![format!(
                        "Three fires. You carry {}. The wood is patient, small light. Ysh is not.",
                        q.shards_found
                    )],
                    vec![],
                )
            } else {
                s(&["It burns cold, does it not? All true fire does, in the end."], vec![])
            }
        }
        NpcId::Pilgrim => {
            if !q.has(Flag::MetPilgrim) {
                s(
                    &[
                        "Do not go in. Do not go in. I went in.",
                        "The stairs go down, but the rooms go up. The walls are thinking. You can hear them if you hold your breath.",
                        "It is not angry. That is the worst of it. It is only waking, the way you wake. It does not know we are here.",
                        "I lost my journal to the wind. Three pages. If you find them, bring them back. I would like to remember what I wrote, before I forget what I saw.",
                    ],
                    vec![Effect::Set(Flag::MetPilgrim), Effect::Start(Side::Pages)],
                )
            } else if q.side(Side::Pages) == SideState::Active && inv.count(Item::JournalPage) >= 3 {
                s(
                    &[
                        "My pages. Yes. Yes. That is my hand. I was braver when I wrote this.",
                        "Take the compass. It points at what you are looking for. It never once pointed at what I was looking for.",
                    ],
                    vec![
                        Effect::Take(Item::JournalPage, 3),
                        Effect::Give(Item::PilgrimCompass, 1),
                        Effect::Finish(Side::Pages),
                    ],
                )
            } else if q.side(Side::Pages) == SideState::Active {
                Script::text(
                    name,
                    pt,
                    vec![format!(
                        "Three pages. You have {}. The wind took them east, and down, and into the dark.",
                        inv.count(Item::JournalPage)
                    )],
                    vec![],
                )
            } else {
                s(
                    &["Ysh dreams the vale. When it wakes, the dream ends. Do you see? Do you see?"],
                    vec![],
                )
            }
        }
        NpcId::Hester => match q.side(Side::Nightcaps) {
            SideState::Unknown => s(
                &[
                    "Mind the jars. Some of them are still alive.",
                    "You have the look of someone about to walk into Duskwood. Then make yourself useful. The glowing nightcaps that grow there: bring me six.",
                    "Just walk over them, they come up easily. They want to be picked. That should worry you more than it does.",
                ],
                vec![Effect::Start(Side::Nightcaps)],
            ),
            SideState::Active if inv.count(Item::Nightcap) >= 6 => s(
                &[
                    "Six. Lovely. Hold still.",
                    "There. A tonic of nightcap and spite. Your heart will beat a little harder now, and your bitterroot will do more for you.",
                ],
                vec![
                    Effect::Take(Item::Nightcap, 6),
                    Effect::MaxHp(2),
                    Effect::Set(Flag::HerbBonus),
                    Effect::Finish(Side::Nightcaps),
                ],
            ),
            SideState::Active => Script::text(
                name,
                pt,
                vec![format!(
                    "Nightcaps: {} of six. They grow on the forest floor and glow like they know something.",
                    inv.count(Item::Nightcap)
                )],
                vec![],
            ),
            SideState::Done => s(
                &[
                    "If anything in the wood offers you a mushroom, decline. Unless it is me.",
                    "My grandmother said the vale had seven rivers. Seven! Now we have one mere and a lot of mud. Rivers do not simply leave, dear. Something called them home.",
                ],
                vec![],
            ),
        },
        NpcId::Garrick => match q.side(Side::StarIron) {
            SideState::Unknown => s(
                &[
                    "The forge has been cold for years. Nothing in the vale burns hot enough anymore.",
                    "But there is iron in the Starfall Mine that fell from the sky. Star iron. It does not need heat, only patience.",
                    "Take this pick. Bring me three chunks and I will make you a blade the dark will remember.",
                ],
                vec![Effect::Give(Item::RustyPick, 1), Effect::Start(Side::StarIron)],
            ),
            SideState::Active if inv.count(Item::StarIron) >= 3 => s(
                &[
                    "Star iron. Look at it, drinking your light.",
                    "Give me a moment and a cold anvil. There. It will never be warm, but it will never be dull either.",
                    "Every blow it lands flashes like a falling star. Whatever it hits forgets what it was doing. It sips at your lantern for that, mind.",
                ],
                vec![
                    Effect::Take(Item::StarIron, 3),
                    Effect::Give(Item::StarforgedBlade, 1),
                    Effect::Finish(Side::StarIron),
                ],
            ),
            SideState::Active => Script::text(
                name,
                pt,
                vec![format!(
                    "Star iron: {} of three. The veins glint in the mine walls. Walk into them with the pick.",
                    inv.count(Item::StarIron)
                )],
                vec![],
            ),
            SideState::Done => s(&["Use it well. Or at least use it often."], vec![]),
        },
        NpcId::Bram => match q.side(Side::Axe) {
            SideState::Unknown => s(
                &[
                    "Stay back from the door. Oh. You are real. Sorry. The wood plays tricks.",
                    "Something took my axe. Tall, with antlers growing out of where its face should be. It walks the deep wood south of the road.",
                    "Bring my axe back and you can have my old bow. I have not been able to aim straight since I saw that thing's face.",
                ],
                vec![Effect::Start(Side::Axe)],
            ),
            SideState::Active if inv.has(Item::BramsAxe) => s(
                &[
                    "My axe! And you are still in one piece. Mostly.",
                    "Here, the bow, and what arrows I have left. Press F to loose an arrow the way you face.",
                    "And this flask. Fill it at any shrine, and it will feed your lantern once, wherever you are. Use it from your pack.",
                ],
                vec![
                    Effect::Take(Item::BramsAxe, 1),
                    Effect::Give(Item::HuntingBow, 1),
                    Effect::Give(Item::Arrow, 12),
                    Effect::Give(Item::WoodsmanFlask, 1),
                    Effect::Finish(Side::Axe),
                ],
            ),
            SideState::Active => s(
                &["South of the road. Antlers. No face. You cannot miss it, though I wish you could."],
                vec![],
            ),
            SideState::Done => s(
                &["When this is over I am going to cut down every tree in this wood. Starting with the ones that watch."],
                vec![],
            ),
        },
        NpcId::Charon if q.has(Flag::MotherDead) && q.side(Side::Pearl) == SideState::Unknown => {
            let mut pages = vec![
                "So the Mother of the Mere is dead. I felt it in the oars, all the way across the water.",
                "She kept a black pearl, always wet, like a tear that never dries. When she sank, it would not have stayed with her.",
                "Everything the mere takes washes up on the Isle of Whispers, sooner or later. The dead go there to be quiet. So do pearls.",
                "If you find it, keep it. Keep it wet. Somebody will come asking for it one day, and you will want to have it.",
            ];
            let mut eff = vec![Effect::Start(Side::Pearl)];
            match q.side(Side::Ferry) {
                SideState::Unknown => {
                    pages.push("The ferry is six grave coins, mind. The old kind, with the eye on both sides.");
                    eff.push(Effect::Start(Side::Ferry));
                }
                SideState::Done => {
                    pages.push("You have paid already. In you get.");
                    eff.push(Effect::FerryToIsle);
                }
                SideState::Active => {}
            }
            s(&pages, eff)
        }
        NpcId::Charon => match q.side(Side::Ferry) {
            SideState::Unknown => s(
                &[
                    "Ferry's closed. Unless you can pay.",
                    "Grave coins. The old kind, with the eye on both sides. The dead used to pay me in those. Six, and I will row you somewhere nobody goes.",
                    "Mind, the mere is lower every year. A finger's width. Not into the ground. Down. Something under it is drinking, slow and patient.",
                ],
                vec![Effect::Start(Side::Ferry)],
            ),
            SideState::Active if inv.count(Item::GraveCoin) >= 6 => s(
                &[
                    "Six. Counted twice. Sit in the middle. Do not trail your hand in the water.",
                    "And take the old oar. I have a new one. This one has knocked more of the dead back into the water than you will ever meet.",
                ],
                vec![
                    Effect::Take(Item::GraveCoin, 6),
                    Effect::Give(Item::CharonsOar, 1),
                    Effect::Finish(Side::Ferry),
                    Effect::FerryToIsle,
                ],
            ),
            SideState::Active => Script::text(
                name,
                pt,
                vec![format!(
                    "Coins: {} of six. Look where the dead look: in the earth, in the dark, in their own pockets.",
                    inv.count(Item::GraveCoin)
                )],
                vec![],
            ),
            SideState::Done => s(
                &["Back again? Once you have paid, you have paid. In you get."],
                vec![Effect::FerryToIsle],
            ),
        },
        NpcId::Boat => s(
            &["Charon waits in the boat, oar across his knees. \"Seen enough?\""],
            vec![Effect::FerryBack],
        ),
        NpcId::Soot => {
            if c.soot_pets >= 2 && !q.eggs.contains(&Egg::SootGift) {
                s(
                    &["Soot drops something at your feet and looks at you, very pleased. A dead mouse. It is the nicest thing anyone has done for you in years."],
                    vec![Effect::Give(Item::DeadMouse, 1), Effect::Egg(Egg::SootGift)],
                )
            } else {
                let lines = [
                    "Mrrp.",
                    "Soot leans against your boots. The lantern makes her eyes into two small moons.",
                    "Soot ignores you with great dignity.",
                ];
                s(&[lines[(c.soot_pets as usize) % 3]], vec![])
            }
        }
        NpcId::Scarecrow => {
            if c.lantern_out {
                s(
                    &[
                        "Finally. Someone who can see in the dark.",
                        "Do not worry about the light going out. Worry about what it was keeping out.",
                    ],
                    vec![Effect::Egg(Egg::Scarecrow)],
                )
            } else {
                s(
                    &["It is a scarecrow. It does not move. It is definitely not looking at you."],
                    vec![],
                )
            }
        }
        NpcId::Fawn => fawn_script(c),
        NpcId::LastShade => s(
            &[
                "I used to be afraid of your light. Now there is light everywhere, and nothing to be afraid of.",
                "I do not know what to do with myself. Perhaps I will learn to like mornings. Do you think shades can learn?",
            ],
            vec![Effect::Egg(Egg::LastShade)],
        ),
    }
}

// ---------------------------------------------------------------------------
// Flavor text
// ---------------------------------------------------------------------------

/// The pale fawn, at each place it goes as the water leaves.
fn fawn_script(c: &Ctx) -> Script {
    let name = NpcId::Fawn.name();
    let pt = Portrait::Hart;
    let egg = vec![Effect::Egg(Egg::Fawn)];
    match c.fawn_at {
        0 => Script::new(
            name,
            pt,
            &[
                "A young deer of ash and new snow, grazing with the herd. It is not afraid of you.",
                "Somewhere, very far away, an old grey stag is proud of you both.",
            ],
            egg,
        ),
        1 => Script::new(
            name,
            pt,
            &[
                "The pale fawn is drinking from a puddle beside the old well, the last of a whole lake. It looks up at you as if you might know where the water went.",
                "You do not. It goes back to the puddle, and drinks slowly, to make it last.",
            ],
            egg,
        ),
        2 if c.q.has(Flag::FawnWatered) => Script::new(
            name,
            pt,
            &["The fawn is on its feet again, thin but steady. It keeps to the last green grass and watches the pool like a sentry."],
            egg,
        ),
        2 => {
            let mut pages = vec![
                "The pale fawn lies in the grass by the last pool. It is too weak to stand, and the water is a few steps away, which is the same as a mile.".to_string(),
                "It watches you. It does not ask for anything. Deer do not know how to ask.".to_string(),
            ];
            let mut sc = Script::text(name, pt, Vec::new(), egg);
            if c.skin > 0 {
                sc.choices = vec![
                    Choice {
                        label: "GIVE IT WATER FROM YOUR SKIN".to_string(),
                        effects: vec![Effect::WaterFawn],
                    },
                    Choice {
                        label: "LEAVE IT".to_string(),
                        effects: vec![Effect::Msg(
                            "You leave it lying in the grass. It does not watch you go.".to_string(),
                        )],
                    },
                ];
            } else {
                pages.push("Your waterskin is empty. The pool is right there. You could fill it.".to_string());
            }
            sc.pages = pages;
            sc
        }
        _ => Script::new(
            name,
            pt,
            &["The fawn waits at the top of the old steps, looking down into the dark where the water went. It will not follow you. But it will be here."],
            egg,
        ),
    }
}

// ---------------------------------------------------------------------------
// The handmade places of the open world
// ---------------------------------------------------------------------------

/// Lowfold, the drowned village, on its stone by the old road.
pub const LOWFOLD_SIGN: &str =
    "LOWFOLD. BUILT IN THE THIRD SUMMER WITHOUT RAIN, ON GOOD BLACK SOIL, WHERE THE LAKE HAD BEEN.";

/// The parish ledger in Lowfold's chapel. Pages are split at '|'.
pub const LOWFOLD_LEDGER: &str = "The parish ledger of Lowfold. The water has been through every page and left them stiff, but the ink held.|Third summer without rain. We built in the valley, where the lake had been. The soil is black and good. Old Wenna says the water is not gone, only kept, and that she who keeps it will want it back. We laughed. We were warm.|Ninth year. The sun closed today. Not behind a cloud: it closed, slowly, like an eye. Wenna went down to the dry well, listened, and came back smiling. She said: now SHE sleeps.|Same night. We can hear the rivers coming home.|The rest of the page is blank, except for a brown line straight across it, where the water stood.";

pub const LOWFOLD_EPITAPHS: [&str; 4] = [
    "HERE LIES WENNA, WHO WAS RIGHT.",
    "TOMAS COOPER. HE DUG THE WELL. IT NEVER HELD A DROP.",
    "OUR LITTLE ONE, BORN IN THE SUN.",
    "ABEL AND MARTA. THEY WOULD NOT LEAVE THE HOUSE.",
];

pub const LOWFOLD_WELL: &str = "Fish bones lie around the old well in a spiral, every one of them pointing down. Far below, very far, something breathes out.";

pub const LOWFOLD_ENTER: &str = "You walk into Lowfold. The streets are silt, the doorways full of mud and small bones. Somebody lived here. Somebody swept these steps.";

pub const LOWFOLD_BELL: &str =
    "You ring Lowfold's bell. It is the loudest thing that has happened here in two hundred years.";

pub const LOWFOLD_BELL_ANSWER: &str =
    "Far away, the last of the water shivers, as if something under it has turned its head.";

pub const BELL_UNDER_LAKE: &str = "Out on the lake, under the water, a bell rings once.";

/// Edrik's diary, on his chopping stump. Pages are split at '|'.
pub const EDRIK_DIARY: &str = "A diary on a chopping stump, weighed down with a stone. On the cover: EDRIK, WOODCUTTER. BRAM'S BROTHER, IF YOU KNOW BRAM.|Nine hundred nights I cut wood by feel. Bram wrote from Duskwood that a lantern bearer had gone east, and that the Antlered Man was dead. He sounded happy. Bram never sounds happy.|This morning the sun came up. I sat on this stump and watched it until my eyes ran. Then I cut wood anyway. A man should have firewood, sun or no sun.|The well water tasted of iron at sunrise. Then sweet. Then, for a moment, there was none at all, as if the whole valley were holding its breath. Then it came back. I told no one. Who would I tell?|Gone east to see the sea. The arrows are for whoever needs them. Leave the axe. It was our father's.";

/// The chapel of small lights, by day.
pub const CHAPEL_DAY: &str = "A hymnal lies open on the lectern. Every hymn in it is about the dark: how to wait in it, how to sing in it, how to sleep in it. The last page is blank, as if someone meant to write a hymn for the morning and never knew how to begin.|In the margin, in pencil, very small: THEY STILL COME, AFTER DARK. BE KIND TO THEM.";

/// ...and at night, when the congregation comes.
pub const CHAPEL_NIGHT: [&str; 3] = [
    "Small lights sit in the pews, each the size of a candle flame. When you step to the lectern they turn toward you, all at once, the way a congregation turns when the door opens.",
    "They are waiting for the hymn. You do not know any hymns. You hold your lantern up instead, as high as it will go.",
    "The lights bow, one by one, and go out, like people leaving quietly after a very long service.",
];

pub const CHAPEL_AGAIN: &str = "The small lights sit in the pews, as patient as ever. One of them moves over, to make room for you.";

/// The ring of the first morning.
pub const CIRCLE_STONE: &str =
    "THE RING REMEMBERS THE FIRST MORNING. STAND IN IT WHEN THE NEXT ONE COMES.";

pub const CIRCLE_DAWN: [&str; 3] = [
    "The first light comes through the ring and lands on the carved sun at your feet. For a moment the stones remember being warm, and so do you.",
    "Their long shadows swing across the grass and all point the same way. You follow them with your eyes to a lake you know, and in your mind you see under it: water, very deep, and something coiled at the bottom of it, counting.",
    "Then it is only morning.",
];

pub const CIRCLE_IDLE: &str = "A carved sun, worn almost smooth. The stones around it all face east, waiting for first light.";

/// The fallen watchtower, carved into its last step.
pub const TOWER_STEP: &str = "CARVED INTO THE LAST STEP: I WATCHED NINE HUNDRED NIGHTS FOR THE SUN. IT CAME WHILE I SLEPT. WHOEVER YOU ARE: IT WAS WORTH IT ANYWAY. NOW WATCH THE RIVERS FOR ME. COUNT THEM WHILE YOU CAN.";

pub const TOWER_GREEN: &str = "From up here the land looks like it could last forever. You count the rivers. It does not take long.";

pub const TOWER_DRY: &str = "From up here you can see the lakes shrinking, like puddles on a hot road. You count the rivers again. It takes even less time.";

/// The table set for two, deep in the rock.
pub const TABLE_LINES: [&str; 3] = [
    "A table, deep in the rock where nobody should have carried one. It is set for two: two plates, two cups, and a lantern like yours, cold.",
    "One chair faces the way you came in. The other faces the wall.",
    "The dust lies thick on everything, except the second plate. Someone has wiped it clean, and not long ago.",
];

pub const TABLE_AGAIN: &str =
    "The second plate is still clean. You do not touch it, and you do not sit down.";

/// The wellspring steps, before anyone knows what they are.
pub const STEPS_LORE: &str = "OLD STEPS GO DOWN INTO THE LAKE HERE, AND ON, UNDER THE WATER, FURTHER THAN THE LIGHT GOES. WHOEVER BUILT THEM MEANT TO COME BACK UP.";

/// The last green, late in the drought.
pub const REFUGE_LINE: &str = "Around this last pool the grass is still green. Every animal left in the world seems to be here, and none of them run from you.";

pub const FAWN_LOST: &str = "The pale fawn lies by the last pool, very still. The water was right there. It was not enough.";

/// Extra lines for the rain endings, depending on what you saw and did.
pub const ENDING_LOWFOLD: &str = "Lowfold goes under again, quietly, the way it did before.";
pub const ENDING_FAWN: &str = "A pale deer runs out across the green, chasing the rain.";
pub const ENDING_FAWN_LOST: &str =
    "By the last pool, new grass grows over something small and pale.";

pub const EPITAPHS: [&str; 8] = [
    "HERE LIES ODO FENN. HE KEPT THE LAMPS LIT.",
    "MARA VELL. SHE WALKED EAST.",
    "The stone is blank. The grass around it is not dead.",
    "An empty grave, freshly dug. Tobin is thorough.",
    "BREN AND SILA, WHO WAITED FOR MORNING.",
    "No name. Only a carved, closed eye.",
    "ALDER CROW. HE COUNTED THE NIGHTS UNTIL HE COULD NOT.",
    "The letters have been scratched out from the inside.",
];

pub const SAVE_GRAVE: &str =
    "HERE LIES YOUR SAVE FILE. IT NEVER EXISTED. REST WELL, LANTERN-BEARER.";

pub const ENDING_LINES: [&str; 7] = [
    "Ysh closes its eye.",
    "Your lantern leans toward it, the way a moth leans toward a window.",
    "The flame goes out.",
    "For a long time there is nothing at all.",
    "Then, far above the vale, a pale line opens along the edge of the world.",
    "It might be dawn.",
    "It might be an eye.",
];

pub const BARROW_LORE: &str = "THE KING WHO WOULD NOT DIE ASKED TO BE BURIED WITH HIS EYES OPEN. WE OBEYED. WE WERE AFRAID OF HIM. WE STILL ARE.";
pub const NAVE_LORE: &str = "WE RANG THE BELL UNTIL THE WATER CAME. IT DID NOT FALL AS RAIN. IT CAME UP FROM BELOW, AND IT WAS LOOKING FOR SOMETHING. WE ARE STILL RINGING.";
pub const MINE_LORE: &str = "DAY 40: THE STAR IS STILL WARM. DAY 41: THE STAR IS LISTENING. DAY 42: WE HAVE STOPPED DIGGING. IT HAS NOT.";
pub const YSH_DIARY: &str = "A diary, in a hand too large for the page. DAY ONE: I DREAMT A SMALL LIGHT. DAY TWO: THE SMALL LIGHT IS ANNOYING. DAY THREE: IT IS COMING CLOSER. I WILL WAKE UP NOW.";
pub const TOWER_LORE: &str = "FROM HERE WE COUNTED THE STARS EVERY NIGHT. ONE NIGHT THERE WERE NINE HUNDRED. THE NEXT NIGHT, NONE.";
pub const GLADE_LORE: &str =
    "WE BUILT THE LID FROM THE STONE OF THE SKY. IT HOLDS FOR AS LONG AS SOMEONE REMEMBERS WHY.";
pub const DEV_NOTE: &str = "Someone has scratched into the floor: THANK YOU FOR PLAYING IN THE DARK. Next to it lies a spare wick.";

/// What is written on the pilgrim's three lost pages.
pub const PAGE_TEXTS: [&str; 3] = [
    "...the stairs go down, but the rooms go up. I counted the steps twice and got two different numbers. The walls were listening to me count...",
    "...the old songs say there are TWO sleepers under the vale. One for the light and one for the water. The one for the light is restless. The other is only waiting...",
    "...if the light ever comes back, do not celebrate. Fill every jar you own. Something down there will wake up thirsty...",
];

pub const ISLE_LORE: &str = "BEFORE THE SPIRE THERE WERE TWO. YSH, WHO DRINKS THE LIGHT. NHAL, WHO KEEPS THE WATER. WHILE ONE WAKES, THE OTHER SLEEPS. PRAY THEY NEVER TRADE PLACES.";

pub const DEEP_LORE: [&str; 2] = [
    "THE RIVERS DID NOT LEAVE. THEY WERE CALLED HOME, ONE BY ONE, AND POURED INTO JARS.",
    "HERE THE DROWNED BECAME THE THIRSTY. NOTHING IN THE WELLSPRING HAS HAD A DRINK IN A THOUSAND YEARS.",
];

/// Stones that lay under the lakes, found when the water is gone.
pub const SUNKEN_LORE: [&str; 4] = [
    "A STONE THAT WAS UNDER WATER FOR A THOUSAND YEARS: THE WATER IS NOT LOST. IT IS KEPT.",
    "CARVED UNDER THE LAKE, WHERE NO ONE SHOULD EVER HAVE READ IT: WHEN THE SUN RETURNS, SHE WILL CALL HER RIVERS HOME.",
    "THE FISH KNOW. THE FISH ALWAYS KNOW FIRST.",
    "A LAKE IS ONLY A HELD BREATH. SOMEONE IS HOLDING IT.",
];

/// The drought, as the vale reports it. (level at which it is said, text)
pub const DROUGHT_LINES: [(f32, &str); 12] = [
    (
        0.02,
        "The river looks lower this morning. Probably nothing.",
    ),
    (
        0.12,
        "The rivers are drying up. The mud cracks where water ran yesterday.",
    ),
    (
        0.17,
        "One lake is dying faster than all the others. Out of it, something dark is standing up, like rooftops. (M)",
    ),
    (
        0.25,
        "The fish crowd into what is left of the water. They are easy to catch now.",
    ),
    (
        0.38,
        "The grass has gone the color of straw. It crackles under your boots.",
    ),
    (
        0.50,
        "The lakes are shrinking from the shore inward. The birds have gone quiet.",
    ),
    (
        0.62,
        "Dead fish lie in the mud. The animals are thin, and the wolves no longer wait for night.",
    ),
    (
        0.70,
        "You have not seen a deer all day. Their tracks all lead the same way, toward the last green.",
    ),
    (0.76, "The trees are dropping their leaves. In summer."),
    (
        0.88,
        "Even the sea is drawing back from the shore, as if something is pulling it.",
    ),
    (
        0.93,
        "It is very quiet. Even the flies have given up.",
    ),
    (
        0.97,
        "Somewhere a lake breathes out, and does not breathe in again.",
    ),
];

pub const NHAL_SLAIN_LINES: [&str; 7] = [
    "Nhal comes apart like a wave on a rock.",
    "Every drop it ever kept falls at once.",
    "It rains for three days. Nobody minds.",
    "The rivers find their old beds, and then new ones.",
    "The fish come back. Then the herons. Then the frogs, loudly.",
    "Some nights the lakes lie very still, as if listening for someone.",
    "Nobody answers. The water is only water now.",
];

pub const NHAL_PEARL_LINES: [&str; 7] = [
    "You hold out the black pearl.",
    "Nhal takes it, gently, the way one takes back a child's hand.",
    "Then it lets go of the rivers. All of them, all at once.",
    "It sinks back into the dark under the lakes, holding the pearl, and sleeps.",
    "The rain that falls that night is warm.",
    "Some say the lakes are deeper now. Some say they are kinder.",
    "Both are true. That is how old things say thank you.",
];

pub const WILD_LORE: [&str; 14] = [
    "THE SUN ROSE ON THE NINE HUNDRED AND FIRST MORNING. NOBODY CHEERED. WE HAD FORGOTTEN HOW.",
    "SOME SAY THE SUN IS NEW. SOME SAY IT IS VERY OLD, AND HAS ONLY NOW OPENED.",
    "THE DEER CAME BACK FIRST. THEN THE BIRDS. THEN, SLOWLY, THE PEOPLE WHO HAD STOPPED BEING AFRAID.",
    "HERE STOOD A LANTERN-MAKER'S HOUSE. HE HAS NO WORK NOW. HE SAYS HE HAS NEVER BEEN HAPPIER.",
    "IF THE SUN EVER BLINKS, DO NOT TELL ANYONE. LET THEM HAVE THIS.",
    "WOLVES DO NOT FEAR LANTERNS. WOLVES FEAR FIRE AND LONG MEMORIES.",
    "FIVE STONES OF THE FIRST MORNING WERE SCATTERED, SO THAT NO ONE COULD HOLD THE DAWN ALONE.",
    "THE TEMPLE WAITS FOR FIVE SUNSTONES. IT HAS WAITED LONGER FOR LESS.",
    "THE VALE IS DIFFERENT EVERY TIME YOU LOOK AWAY. THIS IS NORMAL NOW. TRY NOT TO LOOK AWAY TOO OFTEN.",
    "BERRIES THAT GLOW ARE NOT BERRIES. MUSHROOMS THAT ARE PALE ARE NOT FOOD.",
    "THE SHADES THAT REMAIN COME OUT AT NIGHT. THEY ARE NOT ANGRY. THEY ARE HOMESICK.",
    "SOMEWHERE A CHILD KEEPS A CANDLE IN A WINDOW, EVEN NOW. OLD HABITS ARE A KIND OF LOVE.",
    "THE RIVERS HERE ARE YOUNG. THEY REMEMBER BEING TAKEN, AND THEY DO NOT WANT TO TALK ABOUT IT.",
    "WHEN THE LIGHT CAME BACK, SOMETHING UNDER THE LAKES TURNED OVER IN ITS SLEEP.",
];

pub const TEMPLE_LINES: [&str; 4] = [
    "You set the five sunstones into the altar. For a moment nothing happens. Then the light in the stones rises, and keeps rising.",
    "Overhead, the sun closes, very slowly, like an eye. The world holds its breath.",
    "And opens again. Warmer. Kinder. As if it has decided something about you.",
    "There is nothing left that you must do. There is only the morning, and whatever you make of it.",
];
