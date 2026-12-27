//! Static game data: peoples, units, buildings, technologies.

use crate::math::ONE;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Res {
    Food,
    Timber,
    Clay,
    Metal,
}
impl Res {
    pub const ALL: [Res; 4] = [Res::Food, Res::Timber, Res::Clay, Res::Metal];
    pub fn name(self) -> &'static str {
        ["Food", "Timber", "Clay", "Copper"][self as usize]
    }
}
pub type Cost = [i32; 4];

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Era {
    /// About 3000 BC.
    Early,
    /// About 2000 BC.
    Middle,
    /// About 1550 BC.
    Late,
    /// About 1350 BC: the rulers of the Amarna letters.
    Great,
}
impl Era {
    pub const ALL: [Era; 4] = [Era::Early, Era::Middle, Era::Late, Era::Great];
    pub fn name(self) -> &'static str {
        ["Early Bronze Age", "Middle Bronze Age", "Late Bronze Age", "Age of Great Kings"][self as usize]
    }
    pub fn next(self) -> Option<Era> {
        Era::ALL.get(self as usize + 1).copied()
    }
    /// Cost and duration (ticks) of advancing *to* this era.
    pub fn advance(self) -> (Cost, u32) {
        match self {
            Era::Early => ([0; 4], 0),
            Era::Middle => ([450, 0, 0, 0], 1600),
            Era::Late => ([750, 0, 250, 0], 2000),
            Era::Great => ([950, 0, 0, 650], 2400),
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Civ {
    Egypt,
    Hatti,
    Mycenae,
    Crete,
    Cyprus,
    Canaan,
    Assyria,
    Babylon,
}
impl Civ {
    pub const ALL: [Civ; 8] = [Civ::Egypt, Civ::Hatti, Civ::Mycenae, Civ::Crete, Civ::Cyprus, Civ::Canaan, Civ::Assyria, Civ::Babylon];
    pub fn name(self) -> &'static str {
        ["Egyptians", "Hittites", "Mycenaeans", "Minoans", "Cypriots", "Canaanites", "Assyrians", "Babylonians"][self as usize]
    }
    pub fn epithet(self) -> &'static str {
        [
            "The Black Land of the Nile", "The Land of Hatti", "The Palaces of Ahhiyawa", "Keftiu, the Island of Palaces",
            "Alashiya, Island of Copper", "The Harbour Kings of Ugarit and Byblos", "The Land of Ashur", "Karduniash, between the Two Rivers",
        ][self as usize]
    }
    pub fn traits(self) -> [&'static str; 3] {
        match self {
            Civ::Egypt => ["Settlers and boats gather food 15% faster", "Fields hold 40% more food", "Fields the Nubian Bowman, a rapid archer"],
            Civ::Hatti => ["Horses and chariots cost 25% less", "Stables train in two thirds of the time", "Fields the Three-man Chariot, armoured in scales"],
            Civ::Mycenae => ["Builders work 25% faster", "Ships cost 15% less", "Fields the Panoply Bearer, who shrugs off arrows"],
            Civ::Crete => ["Ships sail 15% faster", "Boats net 25% more fish; Harbours cost half", "Fields the Great Shield, who needs no copper"],
            Civ::Cyprus => ["Settlers mine copper 25% faster", "Bronze crafts cost 25% less; better barter", "Sails the Ingot Ship, a trader laden with copper"],
            Civ::Canaan => ["Settlers cut timber 20% faster", "Merchants take a smaller cut", "Fields the Maryannu, an archer in a light chariot"],
            Civ::Assyria => ["Infantry have +1 armour", "Destroyed buildings yield plunder", "Fields the Sapper, who undermines walls"],
            Civ::Babylon => ["Fields hold 40% more food", "Crafts are learned 30% faster", "Sends the Physician, who mends the wounded"],
        }
    }
    /// Far from the sea: raided overland, by tribes driven on by drought.
    pub fn inland(self) -> bool {
        matches!(self, Civ::Assyria | Civ::Babylon)
    }
    /// Around the Aegean chariots carried warriors to the fight, and nobody is shown fighting from one.
    pub fn aegean(self) -> bool {
        matches!(self, Civ::Mycenae | Civ::Crete)
    }
    /// How well this people weathers the collapse, 1 (best) to 5, after table 5 of Cline's *After 1177 B.C.*
    pub fn fragility(self) -> i32 {
        match self {
            Civ::Cyprus | Civ::Canaan => 1,
            Civ::Assyria | Civ::Babylon => 2,
            Civ::Egypt => 3,
            Civ::Mycenae | Civ::Crete => 4,
            Civ::Hatti => 5,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Class {
    Worker,
    Infantry,
    Spear,
    Archer,
    Rider,
    Siege,
    Building,
    Beast,
    Ship,
}
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Dmg {
    Blade,
    Pierce,
    Siege,
}
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum ShotKind {
    Arrow,
    Pebble,
    Javelin,
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum UnitKind {
    Settler,
    Levy,
    Spearman,
    Swordsman,
    RoyalGuard,
    Slinger,
    Archer,
    Outrunner,
    Chariot,
    Ram,
    SiegeTower,
    NubianBowman,
    PanoplyBearer,
    Sapper,
    Maryannu,
    Gazelle,
    FishingBoat,
    Merchantman,
    Galley,
    BoardingShip,
    HeavyChariot,
    SeaRaider,
    RaiderShip,
    LandRaider,
    ChariotWarrior,
    GreatShield,
    HornedRaider,
    HornedShip,
    King,
    Physician,
    Caravan,
    IngotShip,
    OxCart,
}

pub struct UnitDef {
    pub name: &'static str,
    pub desc: &'static str,
    pub class: Class,
    pub hp: i32,
    /// Fixed-point distance per tick.
    pub speed: i32,
    pub sight: i32,
    /// Fixed-point reach beyond the unit's edge.
    pub range: i32,
    pub atk: i32,
    pub dmg: Dmg,
    pub reload: u16,
    /// Blade and pierce armour.
    pub armor: [i32; 2],
    pub bonus: &'static [(Class, i32)],
    pub shot: Option<ShotKind>,
    pub radius: i32,
    /// Sails instead of walking.
    pub sea: bool,
    /// Places aboard for passengers, counted in population.
    pub hold: i32,
    pub pop: i32,
    pub cost: Cost,
    pub train: u32,
    pub era: Era,
    pub from: BuildingKind,
    pub civ: Option<Civ>,
}

const fn spd(tiles_per_sec_x100: i32) -> i32 {
    tiles_per_sec_x100 * ONE / 100 / 20
}
const MELEE: i32 = ONE * 45 / 100;
const BASE: UnitDef = UnitDef {
    name: "", desc: "", class: Class::Infantry, hp: 50, speed: spd(105), sight: 7, range: MELEE, atk: 5,
    dmg: Dmg::Blade, reload: 30, armor: [0, 0], bonus: &[], shot: None, radius: 300, sea: false, hold: 0, pop: 1,
    cost: [50, 0, 0, 0], train: 400, era: Era::Early, from: BuildingKind::MusterYard, civ: None,
};
const SHIP: UnitDef = UnitDef {
    class: Class::Ship, sea: true, sight: 8, radius: 600, pop: 2, from: BuildingKind::Harbour, ..BASE
};
/// Widest body, so neighbours can be found from either side.
pub const RADIUS_MAX: i32 = 640;

impl UnitKind {
    pub const ALL: [UnitKind; 33] = [
        UnitKind::Settler, UnitKind::Levy, UnitKind::Spearman, UnitKind::Swordsman, UnitKind::RoyalGuard,
        UnitKind::Slinger, UnitKind::Archer, UnitKind::Outrunner, UnitKind::Chariot, UnitKind::Ram,
        UnitKind::SiegeTower, UnitKind::NubianBowman, UnitKind::PanoplyBearer, UnitKind::Sapper, UnitKind::Maryannu,
        UnitKind::Gazelle, UnitKind::FishingBoat, UnitKind::Merchantman, UnitKind::Galley, UnitKind::BoardingShip, UnitKind::HeavyChariot,
        UnitKind::SeaRaider, UnitKind::RaiderShip, UnitKind::LandRaider, UnitKind::ChariotWarrior, UnitKind::GreatShield,
        UnitKind::HornedRaider, UnitKind::HornedShip, UnitKind::King, UnitKind::Physician,
        UnitKind::Caravan, UnitKind::IngotShip, UnitKind::OxCart,
    ];
    pub fn def(self) -> &'static UnitDef {
        &UNITS[self as usize]
    }
    /// Peoples train it. The rest are wild, or come uninvited.
    pub fn trained(self) -> bool {
        !matches!(self, UnitKind::Gazelle | UnitKind::LandRaider | UnitKind::King | UnitKind::OxCart) && !self.sea_people()
    }
    /// One of the Sea Peoples, or a ship of theirs.
    pub fn sea_people(self) -> bool {
        matches!(self, UnitKind::SeaRaider | UnitKind::RaiderShip | UnitKind::HornedRaider | UnitKind::HornedShip)
    }
    /// What this people would say of it.
    pub fn desc(self, c: Civ) -> &'static str {
        match (self, c) {
            (UnitKind::RoyalGuard, Civ::Egypt) => "Sherden from over the sea, once taken captive, now sworn to guard the king.",
            _ => self.def().desc,
        }
    }
    /// This people can train it, once its era comes.
    pub fn open_to(self, c: Civ) -> bool {
        self.trained() && match self {
            UnitKind::Chariot => !c.aegean(),
            UnitKind::ChariotWarrior => c.aegean(),
            UnitKind::Merchantman => c != Civ::Cyprus,
            _ => self.def().civ.is_none_or(|o| o == c),
        }
    }
    pub fn military(self) -> bool {
        !matches!(self, UnitKind::Settler | UnitKind::Gazelle | UnitKind::FishingBoat | UnitKind::OxCart) && !self.trades()
    }
    pub fn sea(self) -> bool {
        self.def().sea
    }
    /// Gains from better bows; everyone else from better blades.
    pub fn archery(self) -> bool {
        matches!(self.def().shot, Some(ShotKind::Arrow | ShotKind::Pebble))
    }
    /// Can work this kind of resource.
    pub fn gathers(self, n: crate::NodeKind) -> bool {
        match self {
            UnitKind::Settler => n != crate::NodeKind::Fish,
            UnitKind::FishingBoat => n == crate::NodeKind::Fish,
            _ => false,
        }
    }
    /// Mends the wounded instead of making more of them.
    pub fn heals(self) -> bool {
        self == UnitKind::Physician
    }
    /// Buys and sells in lands beyond the map.
    pub fn trades(self) -> bool {
        self.haul() > 0
    }
    /// What it brings home, as a percentage of a caravan's load.
    pub fn haul(self) -> i32 {
        match self {
            UnitKind::Caravan => 100,
            UnitKind::Merchantman => 110,
            UnitKind::IngotShip => 160,
            _ => 0,
        }
    }
    /// Can be sent to uncover the map by itself.
    pub fn explores(self) -> bool {
        matches!(self, UnitKind::Outrunner | UnitKind::Galley)
    }
}

/// Nothing says that the feathered and the horned fought differently, so here they do not.
const RAIDER: UnitDef = UnitDef {
    hp: 82, atk: 10, armor: [1, 3], speed: spd(112), bonus: &[(Class::Spear, 3), (Class::Building, 7)], cost: [55, 0, 0, 30], era: Era::Great, ..BASE
};
const RAIDERS_SHIP: UnitDef = UnitDef {
    hp: 190, speed: spd(185), atk: 10, reload: 40, range: ONE * 6 / 10, armor: [2, 6], hold: 10, bonus: &[(Class::Ship, 10), (Class::Building, 6)],
    cost: [0, 100, 0, 0], era: Era::Great, ..SHIP
};

static UNITS: [UnitDef; 33] = [
    UnitDef { name: "Settler", desc: "Gathers, builds and repairs. The root of everything.", class: Class::Worker, hp: 32,
        speed: spd(115), sight: 6, atk: 3, reload: 32, bonus: &[(Class::Beast, 5)], radius: 260, cost: [50, 0, 0, 0],
        train: 380, from: BuildingKind::Palace, ..BASE },
    UnitDef { name: "Levy", desc: "Villager called to arms with a club.", hp: 48, atk: 5, armor: [0, 0],
        cost: [45, 10, 0, 0], train: 360, ..BASE },
    UnitDef { name: "Spearman", desc: "Holds the line against chariots.", class: Class::Spear, hp: 60, atk: 5, range: ONE * 75 / 100,
        armor: [0, 1], bonus: &[(Class::Rider, 20)], cost: [45, 25, 0, 0], train: 400, era: Era::Middle, ..BASE },
    UnitDef { name: "Swordsman", desc: "Bronze sword and shield. Strong against spears.", hp: 78, atk: 9, armor: [2, 1],
        bonus: &[(Class::Spear, 4), (Class::Building, 3)], cost: [55, 0, 0, 30], train: 440, era: Era::Late, ..BASE },
    UnitDef { name: "Royal Guard", desc: "The king's own household troops, in bronze scales.", hp: 125, atk: 13, armor: [4, 3], speed: spd(100),
        bonus: &[(Class::Spear, 5), (Class::Building, 4)], cost: [75, 0, 0, 60], train: 560, era: Era::Great, ..BASE },
    UnitDef { name: "Slinger", desc: "Light skirmisher who outranges and punishes archers.", class: Class::Archer, hp: 36, atk: 3,
        dmg: Dmg::Pierce, range: ONE * 5, sight: 8, armor: [0, 3], reload: 36, speed: spd(112), bonus: &[(Class::Archer, 5)],
        shot: Some(ShotKind::Pebble), cost: [30, 0, 25, 0], train: 400, era: Era::Middle, from: BuildingKind::BowLodge, ..BASE },
    UnitDef { name: "Archer", desc: "Ranged damage against infantry.", class: Class::Archer, hp: 42, atk: 7, dmg: Dmg::Pierce,
        range: ONE * 11 / 2, sight: 8, reload: 34, bonus: &[(Class::Spear, 2)], shot: Some(ShotKind::Arrow),
        cost: [25, 45, 0, 0], train: 440, era: Era::Middle, from: BuildingKind::BowLodge, ..BASE },
    UnitDef { name: "Outrunner", desc: "Mounted scout and messenger with long sight.", class: Class::Rider, hp: 60, atk: 4, armor: [0, 2],
        speed: spd(215), sight: 11, radius: 380, cost: [75, 0, 0, 0], train: 440, era: Era::Middle, from: BuildingKind::Stables, ..BASE },
    UnitDef { name: "War Chariot", desc: "Driver and bowman behind two horses. Runs down archers.", class: Class::Rider, hp: 110, atk: 8, armor: [1, 2],
        dmg: Dmg::Pierce, range: ONE * 7 / 2, reload: 32, shot: Some(ShotKind::Arrow), speed: spd(185), sight: 8, radius: 390,
        bonus: &[(Class::Archer, 5)], cost: [75, 0, 0, 50], train: 560,
        era: Era::Late, from: BuildingKind::Stables, ..BASE },
    UnitDef { name: "Battering Ram", desc: "Roofed ram on wheels. Ruins buildings, shrugs off arrows.", class: Class::Siege, hp: 180, atk: 4,
        dmg: Dmg::Siege, armor: [-3, 60], speed: spd(65), reload: 60, bonus: &[(Class::Building, 70)], radius: 480, pop: 3,
        cost: [0, 160, 0, 40], train: 700, era: Era::Late, from: BuildingKind::SiegeYard, ..BASE },
    UnitDef { name: "Siege Tower", desc: "Rolling tower whose archers clear a wall. Slow; arrows hardly harm it.", class: Class::Siege, hp: 170, atk: 10,
        dmg: Dmg::Pierce, armor: [-2, 40], speed: spd(60), range: ONE * 17 / 2, sight: 10, reload: 40, bonus: &[(Class::Building, 26)],
        shot: Some(ShotKind::Arrow), radius: 480, pop: 3, cost: [0, 170, 0, 50], train: 800,
        era: Era::Late, from: BuildingKind::SiegeYard, ..BASE },
    UnitDef { name: "Nubian Bowman", desc: "Archer from the south in Egyptian service, who looses in quick rhythm.", class: Class::Archer, hp: 44, atk: 6,
        dmg: Dmg::Pierce, range: ONE * 6, sight: 9, reload: 20, bonus: &[(Class::Spear, 2)], shot: Some(ShotKind::Arrow),
        cost: [30, 55, 0, 15], train: 440, era: Era::Late, from: BuildingKind::BowLodge, civ: Some(Civ::Egypt), ..BASE },
    UnitDef { name: "Panoply Bearer", desc: "Mycenaean in plates of bronze, nearly immune to arrows.", hp: 90, atk: 9, armor: [2, 7],
        speed: spd(118), bonus: &[(Class::Archer, 4)], cost: [60, 30, 0, 20], train: 460, era: Era::Late,
        civ: Some(Civ::Mycenae), ..BASE },
    UnitDef { name: "Sapper", desc: "Assyrian with pick and helmet, who digs out the foot of a wall.", hp: 105, atk: 14, armor: [3, 1],
        speed: spd(95), reload: 40, bonus: &[(Class::Building, 16), (Class::Infantry, 3)], cost: [65, 0, 0, 45], train: 500,
        era: Era::Late, civ: Some(Civ::Assyria), ..BASE },
    UnitDef { name: "Maryannu", desc: "Canaanite bowman, by charter of the king, in the lightest of chariots. Strikes from afar and is gone.", class: Class::Rider, hp: 72, atk: 6,
        dmg: Dmg::Pierce, range: ONE * 9 / 2, sight: 9, speed: spd(195), reload: 34, radius: 380, shot: Some(ShotKind::Arrow),
        cost: [55, 40, 0, 25], train: 520, era: Era::Late, from: BuildingKind::Stables, civ: Some(Civ::Canaan), ..BASE },
    UnitDef { name: "Gazelle", desc: "Wild game. Hunt it for food.", class: Class::Beast, hp: 14, speed: spd(150), sight: 4, atk: 0,
        radius: 320, pop: 0, cost: [0; 4], from: BuildingKind::Palace, ..BASE },
    UnitDef { name: "Fishing Boat", desc: "Nets fish and lands them at a Harbour.", hp: 50, speed: spd(135), sight: 7, atk: 0,
        armor: [0, 2], radius: 430, pop: 1, cost: [0, 50, 0, 0], train: 420, ..SHIP },
    UnitDef { name: "Merchantman", desc: "Broad cargo ship. Carries ten people, or trades with lands across the sea.", hp: 150, speed: spd(165), atk: 0,
        armor: [1, 5], hold: 10, pop: 1, cost: [0, 90, 0, 0], train: 480, era: Era::Middle, ..SHIP },
    UnitDef { name: "Galley", desc: "Swift oared ship full of archers. Scouts, raids and escorts.", hp: 135, speed: spd(180), sight: 10, atk: 7,
        dmg: Dmg::Pierce, range: ONE * 11 / 2, reload: 28, armor: [1, 4], bonus: &[(Class::Ship, 3)], shot: Some(ShotKind::Arrow),
        cost: [0, 100, 0, 20], train: 560, era: Era::Middle, ..SHIP },
    UnitDef { name: "Boarding Ship", desc: "Throws grappling hooks and takes ships by the spear.", hp: 230, speed: spd(190), atk: 16, reload: 44,
        range: ONE * 6 / 10, armor: [3, 7], bonus: &[(Class::Ship, 16), (Class::Building, 10)], radius: 620, cost: [0, 120, 0, 55], train: 640,
        era: Era::Late, ..SHIP },
    UnitDef { name: "Three-man Chariot", desc: "Hittite driver, shieldbearer and bowman. Scale armour covers men and horses.", class: Class::Rider, hp: 155,
        atk: 9, dmg: Dmg::Pierce, range: ONE * 7 / 2, reload: 32, shot: Some(ShotKind::Arrow), armor: [3, 5], speed: spd(165), sight: 8,
        radius: 400, bonus: &[(Class::Archer, 5)],
        cost: [95, 0, 0, 60], train: 600, era: Era::Late, from: BuildingKind::Stables, civ: Some(Civ::Hatti), ..BASE },
    UnitDef { name: "Feathered Raider", desc: "Of the Peleset, the Tjekker or their allies, with a long slashing sword. Nobody knows whence.", ..RAIDER },
    UnitDef { name: "Raiders' Ship", desc: "A bird's head at either end, and ten feathered raiders aboard.", ..RAIDERS_SHIP },
    UnitDef { name: "Overland Raider", desc: "Out of the dry lands or the mountains: Aramaean, Sutian, Mushki or Kaska.", hp: 76, atk: 9, armor: [1, 2],
        range: ONE * 75 / 100, speed: spd(120), bonus: &[(Class::Rider, 6), (Class::Building, 6)], cost: [55, 0, 0, 20], era: Era::Great, ..BASE },
    UnitDef { name: "Chariot Warrior", desc: "Rides to the fight, then steps down with spear and shield. Runs down archers.", class: Class::Rider, hp: 110,
        atk: 9, range: ONE * 75 / 100, reload: 32, armor: [1, 2], speed: spd(185), sight: 8, radius: 390,
        bonus: &[(Class::Archer, 6), (Class::Building, -6)], cost: [75, 0, 0, 50], train: 560, era: Era::Late, from: BuildingKind::Stables, ..BASE },
    UnitDef { name: "Great Shield", desc: "Minoan with a long spear, behind a man-high shield of hide and wicker. Slow; arrows hardly harm it.", class: Class::Spear, hp: 60,
        atk: 5, range: ONE * 9 / 10, armor: [0, 5], speed: spd(92), bonus: &[(Class::Rider, 18)], cost: [55, 40, 0, 0], train: 440,
        era: Era::Middle, civ: Some(Civ::Crete), ..BASE },
    UnitDef { name: "Horned Raider", desc: "Of the Sherden, or perhaps the Shekelesh, with a long tapering sword. Nobody knows whence.", ..RAIDER },
    UnitDef { name: "Raiders' Ship", desc: "A bird's head at either end, and ten horned raiders aboard.", ..RAIDERS_SHIP },
    UnitDef { name: "King", desc: "The king himself in his chariot, with the best team in the land. If he falls, all is lost.", class: Class::Rider, hp: 420,
        atk: 15, dmg: Dmg::Pierce, range: ONE * 9 / 2, reload: 24, shot: Some(ShotKind::Arrow), armor: [4, 6], speed: spd(195), sight: 10,
        radius: 400, bonus: &[(Class::Archer, 5)], cost: [0; 4], era: Era::Great, from: BuildingKind::Palace, ..BASE },
    UnitDef { name: "Physician", desc: "Babylonian healer, of the kind that kings asked each other for. Mends the wounded, one at a time, and does not fight.", hp: 45,
        atk: 0, speed: spd(110), sight: 8, reload: 20, armor: [0, 1], radius: 270, cost: [70, 0, 30, 0], train: 480, era: Era::Late,
        civ: Some(Civ::Babylon), ..BASE },
    UnitDef { name: "Caravan", desc: "Donkeys and their drivers. They trade with far lands by themselves, and every robber knows it.", class: Class::Worker,
        hp: 70, speed: spd(100), sight: 6, atk: 0, armor: [0, 1], radius: 400, cost: [55, 45, 0, 0], train: 420, era: Era::Middle,
        from: BuildingKind::Exchange, ..BASE },
    UnitDef { name: "Ingot Ship", desc: "Cypriot trader with copper stacked along the keel. Carries ten people, and brings home half as much again as other merchants.",
        hp: 190, speed: spd(165), atk: 0, armor: [2, 6], hold: 10, pop: 1, cost: [0, 95, 0, 0], train: 480, era: Era::Middle, civ: Some(Civ::Cyprus), ..SHIP },
    UnitDef { name: "Ox-cart", desc: "A family on the move with all it owns. It follows the warriors, and nobody strikes at it unless told to.", class: Class::Worker,
        hp: 160, speed: spd(52), sight: 5, atk: 0, armor: [1, 4], radius: 520, cost: [60, 60, 0, 0], era: Era::Great, ..BASE },
];

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum BuildingKind {
    Palace,
    Dwelling,
    Granary,
    Storehouse,
    Field,
    MusterYard,
    BowLodge,
    Stables,
    Smithy,
    Exchange,
    SiegeYard,
    Watchtower,
    Palisade,
    Gate,
    Monument,
    Harbour,
    Tent,
}

pub struct BuildingDef {
    pub name: &'static str,
    pub desc: &'static str,
    pub size: i32,
    pub hp: i32,
    pub cost: Cost,
    pub build: u32,
    pub era: Era,
    pub sight: i32,
    pub pop: i32,
    pub atk: i32,
    pub range: i32,
    pub armor: [i32; 2],
    /// Bit per `Res` accepted from settlers.
    pub drop: u8,
}
const BB: BuildingDef = BuildingDef {
    name: "", desc: "", size: 3, hp: 700, cost: [0; 4], build: 700, era: Era::Early, sight: 6, pop: 0, atk: 0, range: 0,
    armor: [1, 14], drop: 0,
};

impl BuildingKind {
    pub const ALL: [BuildingKind; 17] = [
        BuildingKind::Palace, BuildingKind::Dwelling, BuildingKind::Granary, BuildingKind::Storehouse, BuildingKind::Field,
        BuildingKind::MusterYard, BuildingKind::BowLodge, BuildingKind::Stables, BuildingKind::Smithy, BuildingKind::Exchange,
        BuildingKind::SiegeYard, BuildingKind::Watchtower, BuildingKind::Palisade, BuildingKind::Gate, BuildingKind::Monument,
        BuildingKind::Harbour, BuildingKind::Tent,
    ];
    pub fn def(self) -> &'static BuildingDef {
        &BUILDINGS[self as usize]
    }
    /// Settlers can raise it. The rest is there from the start.
    pub fn built(self) -> bool {
        self != BuildingKind::Tent
    }
    /// Units can walk across it.
    pub fn walkable(self) -> bool {
        self == BuildingKind::Field
    }
    pub fn trains(self) -> impl Iterator<Item = UnitKind> {
        UnitKind::ALL.into_iter().filter(move |u| u.def().from == self && u.trained())
    }
    pub fn techs(self) -> impl Iterator<Item = Tech> {
        Tech::ALL.into_iter().filter(move |t| t.def().at == self)
    }
}

static BUILDINGS: [BuildingDef; 17] = [
    BuildingDef { name: "Palace", desc: "Seat of rule, stores and scribes. Trains settlers, takes every resource.", size: 4, hp: 2400,
        cost: [0, 350, 250, 0], build: 2400, era: Era::Late, sight: 9, pop: 6, atk: 5, range: ONE * 6, armor: [3, 16], drop: 0b1111 },
    BuildingDef { name: "House", desc: "Houses six people.", size: 2, hp: 450, cost: [0, 35, 0, 0], build: 420, sight: 4, pop: 6, ..BB },
    BuildingDef { name: "Granary", desc: "Takes in food. Home of farming crafts.", size: 2, hp: 500, cost: [0, 90, 0, 0], build: 500,
        drop: 0b0001, ..BB },
    BuildingDef { name: "Storehouse", desc: "Takes in timber, clay and metal.", size: 2, hp: 500, cost: [0, 90, 0, 0], build: 500,
        drop: 0b1110, ..BB },
    BuildingDef { name: "Field", desc: "Steady food for one settler. Resown for timber.", size: 3, hp: 180, cost: [0, 60, 0, 0], build: 260,
        sight: 3, armor: [0, 0], ..BB },
    BuildingDef { name: "Muster Yard", desc: "Trains foot soldiers.", hp: 900, cost: [0, 130, 0, 0], build: 800, ..BB },
    BuildingDef { name: "Bow Lodge", desc: "Trains slingers and archers.", hp: 850, cost: [0, 150, 0, 0], build: 800, era: Era::Middle, ..BB },
    BuildingDef { name: "Stables", desc: "Keeps horses. Trains outrunners and chariots.", hp: 850, cost: [0, 150, 0, 0], build: 800, era: Era::Middle, ..BB },
    BuildingDef { name: "Bronze Workshop", desc: "Casts better arms and armour.", hp: 800, cost: [0, 110, 60, 0], build: 800, era: Era::Middle, ..BB },
    BuildingDef { name: "Merchants' Quarter", desc: "Barter one resource for another, and send caravans abroad.", hp: 700, cost: [0, 140, 40, 0], build: 700, era: Era::Middle, ..BB },
    BuildingDef { name: "Siege Yard", desc: "Builds battering rams and siege towers.", hp: 900, cost: [0, 180, 80, 0], build: 1000, era: Era::Late, ..BB },
    BuildingDef { name: "Watchtower", desc: "Looses arrows at approaching enemies.", size: 2, hp: 750, cost: [0, 40, 110, 0], build: 900,
        era: Era::Middle, sight: 10, atk: 7, range: ONE * 15 / 2, armor: [2, 16], ..BB },
    BuildingDef { name: "Palisade", desc: "Sharpened timber wall. Drag to lay a line.", size: 1, hp: 260, cost: [0, 4, 0, 0], build: 120,
        sight: 2, armor: [2, 16], ..BB },
    BuildingDef { name: "Gate", desc: "Opens only for your own people.", size: 1, hp: 420, cost: [0, 30, 0, 0], build: 300, sight: 3,
        armor: [2, 16], ..BB },
    BuildingDef { name: "Great Temple", desc: "Stand it for eight minutes and your name outlives the age.", size: 4, hp: 3200, cost: [600, 900, 900, 900],
        build: 7200, era: Era::Great, sight: 8, armor: [3, 18], ..BB },
    BuildingDef { name: "Harbour", desc: "Built on the shore. Launches ships, mends them, takes in food.", hp: 850, cost: [0, 120, 0, 0], build: 760,
        sight: 8, armor: [1, 12], drop: 0b0001, ..BB },
    BuildingDef { name: "Royal Tent", desc: "The heart of a camp. Physicians mend whoever rests beside it.", hp: 900, sight: 8, armor: [0, 10], ..BB },
];

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Tech {
    Irrigation,
    SeedStores,
    SharpAxes,
    KilnWorks,
    DeepShafts,
    OxCarts,
    ForgedBlades,
    TinBronze,
    HideArmour,
    ScaleArmour,
    ReedArrows,
    CompositeBows,
    StoneFootings,
    HorseBreeding,
    DragNets,
    CedarHulls,
    BrailedSails,
}
pub struct TechDef {
    pub name: &'static str,
    pub desc: &'static str,
    pub at: BuildingKind,
    pub era: Era,
    pub cost: Cost,
    pub time: u32,
    pub needs: Option<Tech>,
}
impl Tech {
    pub const ALL: [Tech; 17] = [
        Tech::Irrigation, Tech::SeedStores, Tech::SharpAxes, Tech::KilnWorks, Tech::DeepShafts, Tech::OxCarts,
        Tech::ForgedBlades, Tech::TinBronze, Tech::HideArmour, Tech::ScaleArmour, Tech::ReedArrows, Tech::CompositeBows,
        Tech::StoneFootings, Tech::HorseBreeding, Tech::DragNets, Tech::CedarHulls, Tech::BrailedSails,
    ];
    pub fn def(self) -> &'static TechDef {
        &TECHS[self as usize]
    }
}
static TECHS: [TechDef; 17] = [
    TechDef { name: "Irrigation", desc: "Settlers gather food 15% faster.", at: BuildingKind::Granary, era: Era::Middle, cost: [80, 100, 0, 0], time: 800, needs: None },
    TechDef { name: "Seed Stores", desc: "Fields hold 50% more food.", at: BuildingKind::Granary, era: Era::Late, cost: [120, 160, 0, 0], time: 1000, needs: Some(Tech::Irrigation) },
    TechDef { name: "Sharp Axes", desc: "Settlers cut timber 20% faster.", at: BuildingKind::Storehouse, era: Era::Middle, cost: [100, 60, 0, 0], time: 700, needs: None },
    TechDef { name: "Kiln Works", desc: "Settlers dig clay 20% faster.", at: BuildingKind::Storehouse, era: Era::Middle, cost: [90, 80, 0, 0], time: 700, needs: None },
    TechDef { name: "Deep Shafts", desc: "Settlers mine copper 20% faster.", at: BuildingKind::Storehouse, era: Era::Late, cost: [140, 110, 0, 0], time: 900, needs: None },
    TechDef { name: "Ox Carts", desc: "Settlers carry 5 more and walk 10% faster.", at: BuildingKind::Palace, era: Era::Middle, cost: [150, 80, 0, 0], time: 900, needs: None },
    TechDef { name: "Hammered Edges", desc: "Foot soldiers strike for +1.", at: BuildingKind::Smithy, era: Era::Middle, cost: [100, 0, 0, 40], time: 800, needs: None },
    TechDef { name: "Tin Bronze", desc: "A tenth part of tin. Foot soldiers strike for +2 more.", at: BuildingKind::Smithy, era: Era::Late, cost: [180, 0, 0, 120], time: 1100, needs: Some(Tech::ForgedBlades) },
    TechDef { name: "Hide Armour", desc: "Soldiers gain +1 armour.", at: BuildingKind::Smithy, era: Era::Middle, cost: [100, 0, 40, 0], time: 800, needs: None },
    TechDef { name: "Scale Armour", desc: "Soldiers gain +1 blade and +2 pierce armour.", at: BuildingKind::Smithy, era: Era::Late, cost: [160, 0, 0, 130], time: 1100, needs: Some(Tech::HideArmour) },
    TechDef { name: "Reed Arrows", desc: "Archers, chariots, towers and Galleys hit for +1 with more reach.", at: BuildingKind::BowLodge, era: Era::Middle, cost: [80, 70, 0, 0], time: 800, needs: None },
    TechDef { name: "Composite Bows", desc: "Wood, horn and sinew. Archers, chariots, towers and Galleys hit for +1 with more reach.", at: BuildingKind::BowLodge, era: Era::Late, cost: [140, 150, 0, 40], time: 1000, needs: Some(Tech::ReedArrows) },
    TechDef { name: "Stone Footings", desc: "Buildings have 25% more health.", at: BuildingKind::Smithy, era: Era::Late, cost: [0, 80, 200, 0], time: 1000, needs: None },
    TechDef { name: "Horse Breeding", desc: "Outrunners and chariots have 15 more health.", at: BuildingKind::Stables, era: Era::Late, cost: [160, 0, 0, 60], time: 900, needs: None },
    TechDef { name: "Drag Nets", desc: "Fishing Boats net 25% faster and carry 10 more.", at: BuildingKind::Harbour, era: Era::Middle, cost: [70, 90, 0, 0], time: 700, needs: None },
    TechDef { name: "Cedar Hulls", desc: "Ships have 25% more health.", at: BuildingKind::Harbour, era: Era::Late, cost: [0, 160, 80, 40], time: 1000, needs: None },
    TechDef { name: "Brailed Sails", desc: "Ships sail 15% faster.", at: BuildingKind::Harbour, era: Era::Late, cost: [130, 140, 0, 0], time: 900, needs: None },
];
