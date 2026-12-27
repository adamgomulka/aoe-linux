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
        ["Food", "Timber", "Clay", "Metal"][self as usize]
    }
}
pub type Cost = [i32; 4];

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Era {
    Hearth,
    Clay,
    Bronze,
    Crown,
}
impl Era {
    pub const ALL: [Era; 4] = [Era::Hearth, Era::Clay, Era::Bronze, Era::Crown];
    pub fn name(self) -> &'static str {
        ["Hearth Era", "Clay Era", "Bronze Era", "Crown Era"][self as usize]
    }
    pub fn next(self) -> Option<Era> {
        Era::ALL.get(self as usize + 1).copied()
    }
    /// Cost and duration (ticks) of advancing *to* this era.
    pub fn advance(self) -> (Cost, u32) {
        match self {
            Era::Hearth => ([0; 4], 0),
            Era::Clay => ([450, 0, 0, 0], 1600),
            Era::Bronze => ([750, 0, 250, 0], 2000),
            Era::Crown => ([950, 0, 0, 650], 2400),
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Civ {
    Oshari,
    Velmar,
    Kethrun,
    Tamrek,
}
impl Civ {
    pub const ALL: [Civ; 4] = [Civ::Oshari, Civ::Velmar, Civ::Kethrun, Civ::Tamrek];
    pub fn name(self) -> &'static str {
        ["Oshari", "Velmar", "Kethrun", "Tamrek"][self as usize]
    }
    pub fn epithet(self) -> &'static str {
        ["People of the Reed Rivers", "Wardens of the Deep Wood", "Smiths of the High Veins", "Riders of the Long Grass"]
            [self as usize]
    }
    pub fn traits(self) -> [&'static str; 3] {
        match self {
            Civ::Oshari => ["Settlers and boats gather food 15% faster", "Fields hold 40% more food", "Fields the Reedbow, a rapid archer"],
            Civ::Velmar => ["Settlers cut timber 20% faster", "Builders work 25% faster", "Fields the Thornguard, who shrugs off arrows"],
            Civ::Kethrun => ["Settlers dig clay and metal 15% faster", "Infantry have +1 armour", "Fields the Hammerer, breaker of walls"],
            Civ::Tamrek => ["Riders cost 15% less", "Horse Pens train 25% faster", "Fields the Windrider, a mounted archer"],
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
    Boulder,
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum UnitKind {
    Settler,
    Cudgeler,
    Spearman,
    Bladesman,
    CrownGuard,
    Slinger,
    Archer,
    Outrunner,
    Lancer,
    Ram,
    Thrower,
    Reedbow,
    Thornguard,
    Hammerer,
    Windrider,
    Elk,
    Netter,
    Ferry,
    Longoar,
    Prowbreaker,
    StoneBarge,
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
    pub splash: i32,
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
    dmg: Dmg::Blade, reload: 30, armor: [0, 0], bonus: &[], shot: None, splash: 0, radius: 300, sea: false, hold: 0, pop: 1,
    cost: [50, 0, 0, 0], train: 400, era: Era::Hearth, from: BuildingKind::MusterYard, civ: None,
};
const SHIP: UnitDef = UnitDef {
    class: Class::Ship, sea: true, sight: 8, radius: 600, pop: 2, from: BuildingKind::Harbour, ..BASE
};
/// Widest body, so neighbours can be found from either side.
pub const RADIUS_MAX: i32 = 640;

impl UnitKind {
    pub const ALL: [UnitKind; 21] = [
        UnitKind::Settler, UnitKind::Cudgeler, UnitKind::Spearman, UnitKind::Bladesman, UnitKind::CrownGuard,
        UnitKind::Slinger, UnitKind::Archer, UnitKind::Outrunner, UnitKind::Lancer, UnitKind::Ram,
        UnitKind::Thrower, UnitKind::Reedbow, UnitKind::Thornguard, UnitKind::Hammerer, UnitKind::Windrider,
        UnitKind::Elk, UnitKind::Netter, UnitKind::Ferry, UnitKind::Longoar, UnitKind::Prowbreaker, UnitKind::StoneBarge,
    ];
    pub fn def(self) -> &'static UnitDef {
        &UNITS[self as usize]
    }
    pub fn military(self) -> bool {
        !matches!(self, UnitKind::Settler | UnitKind::Elk | UnitKind::Netter | UnitKind::Ferry)
    }
    pub fn sea(self) -> bool {
        self.def().sea
    }
    /// Can work this kind of resource.
    pub fn gathers(self, n: crate::NodeKind) -> bool {
        match self {
            UnitKind::Settler => n != crate::NodeKind::Fish,
            UnitKind::Netter => n == crate::NodeKind::Fish,
            _ => false,
        }
    }
    /// Can be sent to uncover the map by itself.
    pub fn explores(self) -> bool {
        matches!(self, UnitKind::Outrunner | UnitKind::Longoar)
    }
}

static UNITS: [UnitDef; 21] = [
    UnitDef { name: "Settler", desc: "Gathers, builds and repairs. The root of everything.", class: Class::Worker, hp: 32,
        speed: spd(115), sight: 6, atk: 3, reload: 32, bonus: &[(Class::Beast, 5)], radius: 260, cost: [50, 0, 0, 0],
        train: 380, from: BuildingKind::Hearthhall, ..BASE },
    UnitDef { name: "Cudgeler", desc: "Cheap early fighter with a hardwood club.", hp: 48, atk: 5, armor: [0, 0],
        cost: [45, 10, 0, 0], train: 360, ..BASE },
    UnitDef { name: "Spearman", desc: "Holds the line against riders.", class: Class::Spear, hp: 60, atk: 5, range: ONE * 75 / 100,
        armor: [0, 1], bonus: &[(Class::Rider, 20)], cost: [45, 25, 0, 0], train: 400, era: Era::Clay, ..BASE },
    UnitDef { name: "Bladesman", desc: "Bronze-armed infantry. Strong against spears.", hp: 78, atk: 9, armor: [2, 1],
        bonus: &[(Class::Spear, 4), (Class::Building, 3)], cost: [55, 0, 0, 30], train: 440, era: Era::Bronze, ..BASE },
    UnitDef { name: "Crown Guard", desc: "Heavily armoured elite infantry.", hp: 125, atk: 13, armor: [4, 3], speed: spd(100),
        bonus: &[(Class::Spear, 5), (Class::Building, 4)], cost: [75, 0, 0, 60], train: 560, era: Era::Crown, ..BASE },
    UnitDef { name: "Slinger", desc: "Light skirmisher who outranges and punishes archers.", class: Class::Archer, hp: 36, atk: 3,
        dmg: Dmg::Pierce, range: ONE * 5, sight: 8, armor: [0, 3], reload: 36, speed: spd(112), bonus: &[(Class::Archer, 5)],
        shot: Some(ShotKind::Pebble), cost: [30, 0, 25, 0], train: 400, era: Era::Clay, from: BuildingKind::BowLodge, ..BASE },
    UnitDef { name: "Archer", desc: "Ranged damage against infantry.", class: Class::Archer, hp: 42, atk: 7, dmg: Dmg::Pierce,
        range: ONE * 11 / 2, sight: 8, reload: 34, bonus: &[(Class::Spear, 2)], shot: Some(ShotKind::Arrow),
        cost: [25, 45, 0, 0], train: 440, era: Era::Clay, from: BuildingKind::BowLodge, ..BASE },
    UnitDef { name: "Outrunner", desc: "Fast mounted scout with long sight.", class: Class::Rider, hp: 60, atk: 4, armor: [0, 2],
        speed: spd(215), sight: 11, radius: 380, cost: [75, 0, 0, 0], train: 440, era: Era::Clay, from: BuildingKind::HorsePens, ..BASE },
    UnitDef { name: "Lancer", desc: "Shock rider. Runs down archers and siege.", class: Class::Rider, hp: 115, atk: 11, armor: [1, 2],
        speed: spd(190), sight: 8, radius: 390, bonus: &[(Class::Archer, 4), (Class::Siege, 8)], cost: [75, 0, 0, 50], train: 560,
        era: Era::Bronze, from: BuildingKind::HorsePens, ..BASE },
    UnitDef { name: "Ram", desc: "Roofed battering ram. Ruins buildings, shrugs off arrows.", class: Class::Siege, hp: 180, atk: 4,
        dmg: Dmg::Siege, armor: [-3, 60], speed: spd(65), reload: 60, bonus: &[(Class::Building, 70)], radius: 480, pop: 3,
        cost: [0, 160, 0, 40], train: 700, era: Era::Bronze, from: BuildingKind::EngineWorks, ..BASE },
    UnitDef { name: "Stone Thrower", desc: "Hurls boulders that burst on impact.", class: Class::Siege, hp: 70, atk: 34,
        dmg: Dmg::Siege, armor: [0, 6], speed: spd(65), range: ONE * 9, sight: 10, reload: 110, bonus: &[(Class::Building, 40)],
        shot: Some(ShotKind::Boulder), splash: ONE * 5 / 4, radius: 480, pop: 3, cost: [0, 130, 0, 90], train: 800,
        era: Era::Bronze, from: BuildingKind::EngineWorks, ..BASE },
    UnitDef { name: "Reedbow", desc: "Oshari archer who looses arrows in quick rhythm.", class: Class::Archer, hp: 44, atk: 6,
        dmg: Dmg::Pierce, range: ONE * 6, sight: 9, reload: 20, bonus: &[(Class::Spear, 2)], shot: Some(ShotKind::Arrow),
        cost: [30, 55, 0, 15], train: 440, era: Era::Bronze, from: BuildingKind::BowLodge, civ: Some(Civ::Oshari), ..BASE },
    UnitDef { name: "Thornguard", desc: "Velmar shieldbearer, nearly immune to arrows.", hp: 90, atk: 9, armor: [2, 7],
        speed: spd(118), bonus: &[(Class::Archer, 4)], cost: [60, 30, 0, 20], train: 460, era: Era::Bronze,
        civ: Some(Civ::Velmar), ..BASE },
    UnitDef { name: "Hammerer", desc: "Kethrun maul-bearer who cracks walls and shields.", hp: 105, atk: 14, armor: [3, 1],
        speed: spd(95), reload: 40, bonus: &[(Class::Building, 16), (Class::Infantry, 3)], cost: [65, 0, 0, 45], train: 500,
        era: Era::Bronze, civ: Some(Civ::Kethrun), ..BASE },
    UnitDef { name: "Windrider", desc: "Tamrek horse archer. Strikes and is gone.", class: Class::Rider, hp: 72, atk: 6,
        dmg: Dmg::Pierce, range: ONE * 9 / 2, sight: 9, speed: spd(195), reload: 34, radius: 380, shot: Some(ShotKind::Arrow),
        cost: [55, 40, 0, 25], train: 520, era: Era::Bronze, from: BuildingKind::HorsePens, civ: Some(Civ::Tamrek), ..BASE },
    UnitDef { name: "Elk", desc: "Wild game. Hunt it for food.", class: Class::Beast, hp: 14, speed: spd(150), sight: 4, atk: 0,
        radius: 320, pop: 0, cost: [0; 4], from: BuildingKind::Hearthhall, ..BASE },
    UnitDef { name: "Netter", desc: "Small boat that nets fish and lands them at a Harbour.", hp: 50, speed: spd(135), sight: 7, atk: 0,
        armor: [0, 2], radius: 430, pop: 1, cost: [0, 50, 0, 0], train: 420, ..SHIP },
    UnitDef { name: "Ferry", desc: "Carries ten over the water. Engines take three places.", hp: 150, speed: spd(165), atk: 0,
        armor: [1, 5], hold: 10, pop: 1, cost: [0, 90, 0, 0], train: 480, era: Era::Clay, ..SHIP },
    UnitDef { name: "Longoar", desc: "Swift warship full of archers. Scouts, raids and escorts.", hp: 135, speed: spd(180), sight: 10, atk: 7,
        dmg: Dmg::Pierce, range: ONE * 11 / 2, reload: 28, armor: [1, 4], bonus: &[(Class::Ship, 3)], shot: Some(ShotKind::Arrow),
        cost: [0, 100, 0, 20], train: 560, era: Era::Clay, ..SHIP },
    UnitDef { name: "Prowbreaker", desc: "Bronze-beaked hull that staves in other ships.", hp: 230, speed: spd(190), atk: 16, reload: 44,
        range: ONE * 6 / 10, armor: [3, 7], bonus: &[(Class::Ship, 16), (Class::Building, 10)], radius: 620, cost: [0, 120, 0, 55], train: 640,
        era: Era::Bronze, ..SHIP },
    UnitDef { name: "Stone Barge", desc: "Floating stone thrower. Levels towns from the water.", hp: 140, speed: spd(105), sight: 11, atk: 38,
        dmg: Dmg::Siege, range: ONE * 21 / 2, reload: 116, armor: [0, 3], bonus: &[(Class::Building, 48)], shot: Some(ShotKind::Boulder),
        splash: ONE * 5 / 4, radius: 640, pop: 3, cost: [0, 170, 0, 110], train: 860, era: Era::Crown, ..SHIP },
];

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum BuildingKind {
    Hearthhall,
    Dwelling,
    Granary,
    Storehouse,
    Field,
    MusterYard,
    BowLodge,
    HorsePens,
    Smithy,
    Exchange,
    EngineWorks,
    Watchtower,
    Palisade,
    Gate,
    Monument,
    Harbour,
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
    name: "", desc: "", size: 3, hp: 700, cost: [0; 4], build: 700, era: Era::Hearth, sight: 6, pop: 0, atk: 0, range: 0,
    armor: [1, 14], drop: 0,
};

impl BuildingKind {
    pub const ALL: [BuildingKind; 16] = [
        BuildingKind::Hearthhall, BuildingKind::Dwelling, BuildingKind::Granary, BuildingKind::Storehouse, BuildingKind::Field,
        BuildingKind::MusterYard, BuildingKind::BowLodge, BuildingKind::HorsePens, BuildingKind::Smithy, BuildingKind::Exchange,
        BuildingKind::EngineWorks, BuildingKind::Watchtower, BuildingKind::Palisade, BuildingKind::Gate, BuildingKind::Monument,
        BuildingKind::Harbour,
    ];
    pub fn def(self) -> &'static BuildingDef {
        &BUILDINGS[self as usize]
    }
    /// Units can walk across it.
    pub fn walkable(self) -> bool {
        self == BuildingKind::Field
    }
    pub fn trains(self) -> impl Iterator<Item = UnitKind> {
        UnitKind::ALL.into_iter().filter(move |u| u.def().from == self && *u != UnitKind::Elk)
    }
    pub fn techs(self) -> impl Iterator<Item = Tech> {
        Tech::ALL.into_iter().filter(move |t| t.def().at == self)
    }
}

static BUILDINGS: [BuildingDef; 16] = [
    BuildingDef { name: "Hearthhall", desc: "Heart of a settlement. Trains settlers, takes every resource.", size: 4, hp: 2400,
        cost: [0, 350, 250, 0], build: 2400, era: Era::Bronze, sight: 9, pop: 6, atk: 5, range: ONE * 6, armor: [3, 16], drop: 0b1111 },
    BuildingDef { name: "Dwelling", desc: "Houses six people.", size: 2, hp: 450, cost: [0, 35, 0, 0], build: 420, sight: 4, pop: 6, ..BB },
    BuildingDef { name: "Granary", desc: "Takes in food. Home of farming crafts.", size: 2, hp: 500, cost: [0, 90, 0, 0], build: 500,
        drop: 0b0001, ..BB },
    BuildingDef { name: "Storehouse", desc: "Takes in timber, clay and metal.", size: 2, hp: 500, cost: [0, 90, 0, 0], build: 500,
        drop: 0b1110, ..BB },
    BuildingDef { name: "Field", desc: "Steady food for one settler. Resown for timber.", size: 3, hp: 180, cost: [0, 60, 0, 0], build: 260,
        sight: 3, armor: [0, 0], ..BB },
    BuildingDef { name: "Muster Yard", desc: "Trains foot soldiers.", hp: 900, cost: [0, 130, 0, 0], build: 800, ..BB },
    BuildingDef { name: "Bow Lodge", desc: "Trains slingers and archers.", hp: 850, cost: [0, 150, 0, 0], build: 800, era: Era::Clay, ..BB },
    BuildingDef { name: "Horse Pens", desc: "Trains mounted units.", hp: 850, cost: [0, 150, 0, 0], build: 800, era: Era::Clay, ..BB },
    BuildingDef { name: "Smithy", desc: "Forges better arms and armour.", hp: 800, cost: [0, 110, 60, 0], build: 800, era: Era::Clay, ..BB },
    BuildingDef { name: "Exchange", desc: "Barter one resource for another.", hp: 700, cost: [0, 140, 40, 0], build: 700, era: Era::Clay, ..BB },
    BuildingDef { name: "Engine Works", desc: "Builds rams and stone throwers.", hp: 900, cost: [0, 180, 80, 0], build: 1000, era: Era::Bronze, ..BB },
    BuildingDef { name: "Watchtower", desc: "Looses arrows at approaching enemies.", size: 2, hp: 750, cost: [0, 40, 110, 0], build: 900,
        era: Era::Clay, sight: 10, atk: 7, range: ONE * 15 / 2, armor: [2, 16], ..BB },
    BuildingDef { name: "Palisade", desc: "Sharpened timber wall. Drag to lay a line.", size: 1, hp: 260, cost: [0, 4, 0, 0], build: 120,
        sight: 2, armor: [2, 16], ..BB },
    BuildingDef { name: "Gate", desc: "Opens only for your own people.", size: 1, hp: 420, cost: [0, 30, 0, 0], build: 300, sight: 3,
        armor: [2, 16], ..BB },
    BuildingDef { name: "Monument", desc: "Stand it for eight minutes and the age is yours.", size: 4, hp: 3200, cost: [600, 900, 900, 900],
        build: 7200, era: Era::Crown, sight: 8, armor: [3, 18], ..BB },
    BuildingDef { name: "Harbour", desc: "Built on the shore. Launches ships, mends them, takes in food.", hp: 850, cost: [0, 120, 0, 0], build: 760,
        sight: 8, armor: [1, 12], drop: 0b0001, ..BB },
];

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Tech {
    Irrigation,
    SeedStores,
    SharpAxes,
    KilnWorks,
    DeepShafts,
    Handcarts,
    ForgedBlades,
    TemperedBlades,
    HideArmour,
    ScaleArmour,
    TrueFletching,
    LongLimbs,
    FiredBrick,
    HorseBreeding,
    DragNets,
    TarredHulls,
    BroadSails,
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
        Tech::Irrigation, Tech::SeedStores, Tech::SharpAxes, Tech::KilnWorks, Tech::DeepShafts, Tech::Handcarts,
        Tech::ForgedBlades, Tech::TemperedBlades, Tech::HideArmour, Tech::ScaleArmour, Tech::TrueFletching, Tech::LongLimbs,
        Tech::FiredBrick, Tech::HorseBreeding, Tech::DragNets, Tech::TarredHulls, Tech::BroadSails,
    ];
    pub fn def(self) -> &'static TechDef {
        &TECHS[self as usize]
    }
}
static TECHS: [TechDef; 17] = [
    TechDef { name: "Irrigation", desc: "Settlers gather food 15% faster.", at: BuildingKind::Granary, era: Era::Clay, cost: [80, 100, 0, 0], time: 800, needs: None },
    TechDef { name: "Seed Stores", desc: "Fields hold 50% more food.", at: BuildingKind::Granary, era: Era::Bronze, cost: [120, 160, 0, 0], time: 1000, needs: Some(Tech::Irrigation) },
    TechDef { name: "Sharp Axes", desc: "Settlers cut timber 20% faster.", at: BuildingKind::Storehouse, era: Era::Clay, cost: [100, 60, 0, 0], time: 700, needs: None },
    TechDef { name: "Kiln Works", desc: "Settlers dig clay 20% faster.", at: BuildingKind::Storehouse, era: Era::Clay, cost: [90, 80, 0, 0], time: 700, needs: None },
    TechDef { name: "Deep Shafts", desc: "Settlers mine metal 20% faster.", at: BuildingKind::Storehouse, era: Era::Bronze, cost: [140, 110, 0, 0], time: 900, needs: None },
    TechDef { name: "Handcarts", desc: "Settlers carry 5 more and walk 10% faster.", at: BuildingKind::Hearthhall, era: Era::Clay, cost: [150, 80, 0, 0], time: 900, needs: None },
    TechDef { name: "Forged Blades", desc: "Infantry and riders strike for +1.", at: BuildingKind::Smithy, era: Era::Clay, cost: [100, 0, 0, 40], time: 800, needs: None },
    TechDef { name: "Tempered Blades", desc: "Infantry and riders strike for +2 more.", at: BuildingKind::Smithy, era: Era::Bronze, cost: [180, 0, 0, 120], time: 1100, needs: Some(Tech::ForgedBlades) },
    TechDef { name: "Hide Armour", desc: "Soldiers gain +1 armour.", at: BuildingKind::Smithy, era: Era::Clay, cost: [100, 0, 40, 0], time: 800, needs: None },
    TechDef { name: "Scale Armour", desc: "Soldiers gain +1 blade and +2 pierce armour.", at: BuildingKind::Smithy, era: Era::Bronze, cost: [160, 0, 0, 130], time: 1100, needs: Some(Tech::HideArmour) },
    TechDef { name: "True Fletching", desc: "Archers, towers and Longoars hit for +1 with more reach.", at: BuildingKind::BowLodge, era: Era::Clay, cost: [80, 70, 0, 0], time: 800, needs: None },
    TechDef { name: "Long Limbs", desc: "Archers, towers and Longoars hit for +1 with more reach.", at: BuildingKind::BowLodge, era: Era::Bronze, cost: [140, 150, 0, 40], time: 1000, needs: Some(Tech::TrueFletching) },
    TechDef { name: "Fired Brick", desc: "Buildings have 25% more health.", at: BuildingKind::Smithy, era: Era::Bronze, cost: [0, 80, 200, 0], time: 1000, needs: None },
    TechDef { name: "Horse Breeding", desc: "Riders have 15 more health.", at: BuildingKind::HorsePens, era: Era::Bronze, cost: [160, 0, 0, 60], time: 900, needs: None },
    TechDef { name: "Drag Nets", desc: "Netters fish 25% faster and carry 10 more.", at: BuildingKind::Harbour, era: Era::Clay, cost: [70, 90, 0, 0], time: 700, needs: None },
    TechDef { name: "Tarred Hulls", desc: "Ships have 25% more health.", at: BuildingKind::Harbour, era: Era::Bronze, cost: [0, 160, 80, 40], time: 1000, needs: None },
    TechDef { name: "Broad Sails", desc: "Ships sail 15% faster.", at: BuildingKind::Harbour, era: Era::Bronze, cost: [130, 140, 0, 0], time: 900, needs: None },
];
