//! Rods, reels, lines and lures modelled after real-world fishing tackle brands
//! and models across spinning, baitcasting, float/iso and fly fishing.

use crate::rod::{Action, Power, Style};
use crate::rope::{water_profile, Buoyancy, Water};

/// Real-world tackle brands, rendered as pixel-art logos instead of text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brand {
    Shimano,
    Daiwa,
    AbuGarcia,
    Megabass,
    Rapala,
    Jackall,
    Gamakatsu,
    Sage,
    Orvis,
    Abel,
    Yamaga,
    Varivas,
    Seaguar,
    Ygk,
    Sunline,
    Keitech,
    Heddon,
    Umpqua,
    Osp,
    Berkley,
    Smith,
    Marukyu,
    Duo,
    Yamamoto,
    Mepps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    Bait,
    Spin,
    Fly,
}

#[derive(Clone, Copy, Debug)]
pub struct RodSpec {
    pub id: &'static str,
    pub brand: Brand,
    pub zh: &'static str,
    pub en: &'static str,
    pub model: &'static str,
    pub style: Style,
    pub mount: Mount,
    pub feet: f32,
    /// The power printed on the blank, and the one the physics uses.
    pub label: &'static str,
    pub power: Power,
    pub action: Action,
    /// A fly rod's line weight.
    pub wt: u8,
    pub price: u32,
    /// The blank's colour and the grip's.
    pub blank: u32,
    pub cork: bool,
}

impl RodSpec {
    pub fn length_m(&self) -> f32 {
        self.feet * 0.3048
    }
    /// 6'8" or 5.3 m.
    pub fn length_label(&self) -> String {
        if self.feet > 12.0 {
            format!("{:.1} m", self.length_m())
        } else {
            let inches = (self.feet * 12.0).round() as u32;
            format!("{}'{}\"", inches / 12, inches % 12)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReelKind {
    Bait,
    Spin,
    Fly,
    Round,
}

#[derive(Clone, Copy, Debug)]
pub struct ReelSpec {
    pub id: &'static str,
    pub brand: Brand,
    pub zh: &'static str,
    pub en: &'static str,
    pub model: &'static str,
    pub kind: ReelKind,
    /// The drag's maximum, kg; None for reels whose spec gives none (4 kg in a fight).
    pub drag_kg: Option<f32>,
    pub wt: (u8, u8),
    pub ratio: f32,
    pub grams: u32,
    pub price: u32,
    pub accent: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct LineSpec {
    pub id: &'static str,
    pub brand: Brand,
    pub zh: &'static str,
    pub en: &'static str,
    pub model: &'static str,
    /// Multiplies the breaking strength the reel's preset gives.
    pub strength: f32,
    /// Multiplies how long it lasts against rock and weed.
    pub abrasion: f32,
    /// How little the fish see it: more bites in clear water.
    pub stealth: f32,
    /// Multiplies the axial stiffness: low-stretch lines telegraph bites.
    pub stiffness: f32,
    pub price: u32,
    pub color: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LureKind {
    Lure,
    /// Bait under a float, for float rods.
    Bait,
    Fly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Minnow,
    Balsa,
    PaddleTail,
    Crank,
    Popper,
    Pencil,
    Bobber,
    Fly,
    Spinner,
    Spoon,
    Vib,
    Frog,
    Worm,
    Corn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bill {
    None,
    Short,
    Medium,
    Long,
}

#[derive(Clone, Copy, Debug)]
pub struct LureSpec {
    pub id: &'static str,
    pub brand: Brand,
    pub zh: &'static str,
    pub en: &'static str,
    pub model: &'static str,
    pub kind: LureKind,
    pub art: Art,
    pub grams: f32,
    pub size_m: f32,
    pub buoyancy: Buoyancy,
    pub drag: f32,
    #[allow(dead_code)]
    pub bill: Bill,
    /// Float-to-hook depth for baits.
    pub leader_m: f32,
    pub price: u32,
    /// Body, back and belly colours.
    pub colors: (u32, u32, u32),
    /// Baits suit some diets more than others: predator, grazer, mixed.
    pub appeal: (f32, f32, f32),
}

impl LureSpec {
    pub fn surface(&self) -> bool {
        self.buoyancy == Buoyancy::Surface || self.kind == LureKind::Bait
    }
    pub fn water(&self) -> Water {
        let b = if self.kind == LureKind::Bait { Buoyancy::Surface } else { self.buoyancy };
        water_profile(self.grams, self.size_m, self.art == Art::PaddleTail || self.art == Art::Worm, b, self.drag)
    }
}

macro_rules! rod {
    ($id:expr, $brand:expr, $zh:expr, $en:expr, $model:expr, $style:expr, $mount:expr, $feet:expr, $label:expr, $power:expr,
     $action:expr, $wt:expr, $price:expr, $blank:expr, $cork:expr) => {
        RodSpec {
            id: $id,
            brand: $brand,
            zh: $zh,
            en: $en,
            model: $model,
            style: $style,
            mount: $mount,
            feet: $feet,
            label: $label,
            power: $power,
            action: $action,
            wt: $wt,
            price: $price,
            blank: $blank,
            cork: $cork,
        }
    };
}

pub static RODS: &[RodSpec] = &[
    rod!(
        "rod.kuroshio68",
        Brand::Shimano,
        "Expride 168M",
        "Expride 168M",
        "168M-2",
        Style::Lure,
        Mount::Bait,
        6.0 + 8.0 / 12.0,
        "M",
        Power::M,
        Action::RF,
        0,
        300,
        0x2a3a48,
        false
    ),
    rod!(
        "rod.seabreeze80",
        Brand::Daiwa,
        "Seabass X 80ML",
        "Seabass X 80ML",
        "80ML",
        Style::Lure,
        Mount::Spin,
        8.0,
        "ML",
        Power::ML,
        Action::RF,
        0,
        0,
        0x3c5a6e,
        true
    ),
    rod!(
        "rod.farsurf87",
        Brand::Daiwa,
        "Morethan 87LML",
        "Morethan 87LML",
        "EX 87LML",
        Style::Lure,
        Mount::Spin,
        2.62 / 0.3048,
        "LML",
        Power::ML,
        Action::RF,
        0,
        180,
        0x5a6670,
        true
    ),
    rod!(
        "rod.isoshadow53",
        Brand::Shimano,
        "Basis ISO 53",
        "Basis ISO 53",
        "1.5-530",
        Style::Float,
        Mount::Spin,
        5.3 / 0.3048,
        "M",
        Power::ML,
        Action::R,
        0,
        600,
        0x4a2e2a,
        false
    ),
    rod!(
        "rod.gale66",
        Brand::Shimano,
        "World Shaula",
        "World Shaula",
        "1652R-3",
        Style::Lure,
        Mount::Bait,
        6.5,
        "M",
        Power::M,
        Action::RF,
        0,
        420,
        0x7a1e22,
        false
    ),
    rod!(
        "rod.feather890",
        Brand::Sage,
        "Maverick 890-4",
        "Maverick 890-4",
        "890-4",
        Style::Fly,
        Mount::Fly,
        9.0,
        "8WT",
        Power::M,
        Action::F,
        8,
        900,
        0x3e4a3a,
        true
    ),
    rod!(
        "rod.breaker70",
        Brand::Daiwa,
        "Steez C70MH",
        "Steez C70MH",
        "C70MH-SV",
        Style::Lure,
        Mount::Bait,
        7.0,
        "MH",
        Power::MH,
        Action::XF,
        0,
        260,
        0x1e2a30,
        false
    ),
    rod!(
        "rod.titan72",
        Brand::Megabass,
        "P5 F7-72X",
        "P5 F7-72X",
        "F7-72X",
        Style::Lure,
        Mount::Bait,
        7.0 + 2.0 / 12.0,
        "H",
        Power::H,
        Action::XF,
        0,
        520,
        0x101418,
        false
    ),
    rod!(
        "rod.wren64",
        Brand::Shimano,
        "Expride BFS",
        "Expride BFS",
        "164L-BFS",
        Style::Lure,
        Mount::Bait,
        6.0 + 4.0 / 12.0,
        "L",
        Power::L,
        Action::XF,
        0,
        240,
        0xb08a3a,
        true
    ),
    rod!(
        "rod.basshunter610",
        Brand::Shimano,
        "Zodias 1610M",
        "Zodias 1610M",
        "1610M-2",
        Style::Lure,
        Mount::Bait,
        6.0 + 10.0 / 12.0,
        "M",
        Power::M,
        Action::RF,
        0,
        200,
        0x2e4a2a,
        false
    ),
    rod!(
        "rod.brookshade69",
        Brand::Daiwa,
        "Blazon C69ML",
        "Blazon C69ML",
        "C69ML-2",
        Style::Lure,
        Mount::Bait,
        6.75,
        "ML",
        Power::ML,
        Action::F,
        0,
        380,
        0x5a3a5a,
        true
    ),
    rod!(
        "rod.ravine56",
        Brand::Shimano,
        "Cardiff S56UL",
        "Cardiff S56UL",
        "S56UL",
        Style::Lure,
        Mount::Spin,
        5.5,
        "UL",
        Power::UL,
        Action::F,
        0,
        160,
        0x6a8a5a,
        true
    ),
    rod!(
        "rod.reedbed45",
        Brand::Daiwa,
        "Liberty ISO 45",
        "Liberty ISO 45",
        "1.5-45",
        Style::Float,
        Mount::Spin,
        4.5 / 0.3048,
        "L",
        Power::L,
        Action::R,
        0,
        140,
        0x8a6a3a,
        true
    ),
    rod!(
        "rod.cloudriver76",
        Brand::Daiwa,
        "Gekkabijin 76L",
        "Gekkabijin 76L",
        "MX 76L-T",
        Style::Lure,
        Mount::Spin,
        7.5,
        "L",
        Power::L,
        Action::RF,
        0,
        320,
        0x6a7a9a,
        true
    ),
    // Expanded real-brand rods.
    rod!(
        "rod.silvercreek53",
        Brand::Daiwa,
        "Silver Creek",
        "Silver Creek",
        "53UL-S",
        Style::Lure,
        Mount::Spin,
        5.0 + 3.0 / 12.0,
        "UL",
        Power::UL,
        Action::F,
        0,
        290,
        0x4c6b58,
        true
    ),
    rod!(
        "rod.ultima1610m",
        Brand::Shimano,
        "Poison Ultima",
        "Poison Ultima",
        "1610M",
        Style::Lure,
        Mount::Bait,
        6.0 + 10.0 / 12.0,
        "M",
        Power::M,
        Action::F,
        0,
        760,
        0x22262e,
        false
    ),
    rod!(
        "rod.megabass611x",
        Brand::Megabass,
        "P5 F5-611X",
        "P5 F5-611X",
        "F5-611X",
        Style::Lure,
        Mount::Bait,
        6.0 + 11.0 / 12.0,
        "MH",
        Power::MH,
        Action::F,
        0,
        580,
        0x2e2438,
        false
    ),
    rod!(
        "rod.yamaga85tz",
        Brand::Yamaga,
        "BlueCurrent 85",
        "BlueCurrent 85",
        "85/TZ",
        Style::Lure,
        Mount::Spin,
        8.5,
        "ML",
        Power::ML,
        Action::F,
        0,
        490,
        0x22384c,
        false
    ),
    rod!(
        "rod.orvis590",
        Brand::Orvis,
        "Helios 4F 590",
        "Helios 4F 590",
        "590-4",
        Style::Fly,
        Mount::Fly,
        9.0,
        "5WT",
        Power::L,
        Action::F,
        5,
        780,
        0x364438,
        true
    ),
    rod!(
        "rod.gama_iso53",
        Brand::Gamakatsu,
        "G-Tune 53",
        "G-Tune 53",
        "1.75-53",
        Style::Float,
        Mount::Spin,
        5.3 / 0.3048,
        "MH",
        Power::M,
        Action::R,
        0,
        820,
        0x2b1a1c,
        false
    ),
];

macro_rules! reel {
    ($id:expr, $brand:expr, $zh:expr, $en:expr, $model:expr, $kind:expr, $drag:expr, $wt:expr, $ratio:expr, $grams:expr, $price:expr, $accent:expr) => {
        ReelSpec {
            id: $id,
            brand: $brand,
            zh: $zh,
            en: $en,
            model: $model,
            kind: $kind,
            drag_kg: $drag,
            wt: $wt,
            ratio: $ratio,
            grams: $grams,
            price: $price,
            accent: $accent,
        }
    };
}

pub static REELS: &[ReelSpec] = &[
    reel!(
        "reel.mirrorlake",
        Brand::Shimano,
        "Antares DC",
        "Antares DC",
        "100HG",
        ReelKind::Bait,
        Some(6.0),
        (0, 0),
        7.4,
        235,
        420,
        0xb8bcc0
    ),
    reel!(
        "reel.redfinch",
        Brand::AbuGarcia,
        "Revo SX",
        "Revo SX",
        "REVO5 SX",
        ReelKind::Bait,
        None,
        (0, 0),
        6.7,
        200,
        280,
        0xd53535
    ),
    reel!(
        "reel.stardust",
        Brand::Shimano,
        "Stella C3000",
        "Stella C3000",
        "C3000",
        ReelKind::Spin,
        Some(9.0),
        (0, 0),
        5.1,
        210,
        900,
        0xd5b64b
    ),
    reel!(
        "reel.twinvortex",
        Brand::Shimano,
        "Twin Power",
        "Twin Power",
        "C3000",
        ReelKind::Spin,
        Some(9.0),
        (0, 0),
        5.1,
        215,
        650,
        0x2b96d1
    ),
    reel!(
        "reel.drift3",
        Brand::Orvis,
        "Hydros III",
        "Hydros III",
        "5-7WT",
        ReelKind::Fly,
        None,
        (5, 7),
        1.0,
        173,
        350,
        0x768185
    ),
    reel!(
        "reel.drift4",
        Brand::Orvis,
        "Hydros IV",
        "Hydros IV",
        "7-9WT",
        ReelKind::Fly,
        None,
        (7, 9),
        1.0,
        193,
        400,
        0x9a7a4a
    ),
    reel!(
        "reel.daybreak",
        Brand::Daiwa,
        "Exist LT2500S",
        "Exist LT2500S",
        "LT2500S",
        ReelKind::Spin,
        Some(5.0),
        (0, 0),
        5.1,
        160,
        850,
        0xe0e4e8
    ),
    reel!(
        "reel.lightpath",
        Brand::Daiwa,
        "Airity LT2500S",
        "Airity LT2500S",
        "LT2500S",
        ReelKind::Spin,
        Some(5.0),
        (0, 0),
        5.1,
        150,
        500,
        0x6a4ab0
    ),
    reel!(
        "reel.falcon",
        Brand::Daiwa,
        "Steez SV TW",
        "Steez SV TW",
        "100H",
        ReelKind::Bait,
        Some(5.0),
        (0, 0),
        7.8,
        160,
        750,
        0xc04a2a
    ),
    reel!(
        "reel.waltz100",
        Brand::Shimano,
        "Conquest 100",
        "Conquest 100",
        "CC 100",
        ReelKind::Round,
        Some(4.5),
        (0, 0),
        5.6,
        220,
        480,
        0xd0b060
    ),
    reel!(
        "reel.waltz200",
        Brand::Shimano,
        "Conquest 200",
        "Conquest 200",
        "CC 200HG",
        ReelKind::Round,
        Some(6.0),
        (0, 0),
        6.5,
        240,
        540,
        0xc0a050
    ),
    reel!(
        "reel.tide3000",
        Brand::Shimano,
        "Stradic C3000",
        "Stradic C3000",
        "C3000",
        ReelKind::Spin,
        Some(9.0),
        (0, 0),
        5.1,
        225,
        280,
        0x3a6a8a
    ),
    reel!(
        "reel.tide2000",
        Brand::Shimano,
        "Stradic 2000S",
        "Stradic 2000S",
        "C2000S",
        ReelKind::Spin,
        Some(3.0),
        (0, 0),
        5.1,
        185,
        240,
        0x4a7a9a
    ),
    reel!(
        "reel.kestrel",
        Brand::Shimano,
        "Curado 70HG",
        "Curado 70HG",
        "MGL 70HG",
        ReelKind::Bait,
        Some(5.5),
        (0, 0),
        7.2,
        195,
        180,
        0x2a2a2a
    ),
    reel!(
        "reel.anvil",
        Brand::Daiwa,
        "Certate 4000-C",
        "Certate 4000-C",
        "LT4000-C",
        ReelKind::Spin,
        Some(12.0),
        (0, 0),
        5.2,
        235,
        600,
        0x8a2a2a
    ),
    reel!(
        "reel.whirlwind",
        Brand::Daiwa,
        "Tatula SV TW",
        "Tatula SV TW",
        "100H",
        ReelKind::Bait,
        Some(5.0),
        (0, 0),
        7.1,
        195,
        260,
        0x2a6a3a
    ),
    reel!(
        "reel.silverscale",
        Brand::AbuGarcia,
        "Revo ALC-BF8",
        "Revo ALC-BF8",
        "ALC-BF8",
        ReelKind::Bait,
        Some(5.5),
        (0, 0),
        8.0,
        129,
        380,
        0x9aa8b8
    ),
    reel!(
        "reel.aurora_ltx",
        Brand::AbuGarcia,
        "Zenon LTX",
        "Zenon LTX",
        "LTX",
        ReelKind::Bait,
        Some(5.0),
        (0, 0),
        8.3,
        150,
        480,
        0x3ac0b0
    ),
    reel!(
        "reel.aurora2500",
        Brand::AbuGarcia,
        "Zenon 2500S",
        "Zenon 2500S",
        "2500S",
        ReelKind::Spin,
        Some(5.0),
        (0, 0),
        5.2,
        148,
        420,
        0x3ac0b0
    ),
    reel!(
        "reel.starter",
        Brand::Shimano,
        "Sienna 2500",
        "Sienna 2500",
        "SN2500",
        ReelKind::Spin,
        Some(5.0),
        (0, 0),
        5.0,
        240,
        0,
        0x768185
    ),
    // Expanded real-brand reels.
    reel!(
        "reel.vanquish2500",
        Brand::Shimano,
        "Vanquish",
        "Vanquish",
        "C2500SXG",
        ReelKind::Spin,
        Some(3.0),
        (0, 0),
        6.3,
        150,
        720,
        0x2a3444
    ),
    reel!(
        "reel.metanium100",
        Brand::Shimano,
        "Metanium DC",
        "Metanium DC",
        "70HG",
        ReelKind::Bait,
        Some(5.0),
        (0, 0),
        7.1,
        175,
        560,
        0x8a929c
    ),
    reel!(
        "reel.aldebaran_bfs",
        Brand::Shimano,
        "Aldebaran BFS",
        "Aldebaran BFS",
        "BFS XG",
        ReelKind::Bait,
        Some(3.5),
        (0, 0),
        8.9,
        130,
        520,
        0x5a626e
    ),
    reel!(
        "reel.zillion1000",
        Brand::Daiwa,
        "Zillion SV TW",
        "Zillion SV TW",
        "1000H",
        ReelKind::Bait,
        Some(5.0),
        (0, 0),
        7.1,
        175,
        460,
        0x9a9ea4
    ),
    reel!(
        "reel.saltiga5000",
        Brand::Daiwa,
        "Saltiga 5000",
        "Saltiga 5000",
        "5000-XH",
        ReelKind::Spin,
        Some(15.0),
        (0, 0),
        6.2,
        365,
        1080,
        0x1f5ca8
    ),
    reel!(
        "reel.abel_tr",
        Brand::Abel,
        "TR 4/5",
        "TR 4/5",
        "4-5WT",
        ReelKind::Fly,
        None,
        (4, 6),
        1.0,
        118,
        620,
        0x3a3228
    ),
];

pub static LINES: &[LineSpec] = &[
    LineSpec {
        id: "line.nylon3",
        brand: Brand::Daiwa,
        zh: "Justron 尼龙 3号",
        en: "Justron #3",
        model: "NY 3.0",
        strength: 1.0,
        abrasion: 1.0,
        stealth: 1.0,
        stiffness: 1.0,
        price: 0,
        color: 0xf3dfad,
    },
    LineSpec {
        id: "line.fine08",
        brand: Brand::Varivas,
        zh: "Trout 细线 0.8号",
        en: "Trout #0.8",
        model: "NY 0.8",
        strength: 0.65,
        abrasion: 0.8,
        stealth: 1.5,
        stiffness: 1.0,
        price: 120,
        color: 0xc8e4f0,
    },
    LineSpec {
        id: "line.fluoro4",
        brand: Brand::Seaguar,
        zh: "R18 碳素线 4号",
        en: "R18 FC #4",
        model: "FC 4.0",
        strength: 1.1,
        abrasion: 1.8,
        stealth: 1.25,
        stiffness: 1.2,
        price: 160,
        color: 0xe8f0f4,
    },
    LineSpec {
        id: "line.pe15",
        brand: Brand::Ygk,
        zh: "X-Braid X8 1.5号",
        en: "X-Braid X8 #1.5",
        model: "PE 1.5",
        strength: 1.7,
        abrasion: 0.6,
        stealth: 0.85,
        stiffness: 1.6,
        price: 260,
        color: 0xd8f040,
    },
    LineSpec {
        id: "line.shock8",
        brand: Brand::Varivas,
        zh: "Ocean 大物线 8号",
        en: "Ocean #8",
        model: "NY 8.0",
        strength: 2.2,
        abrasion: 2.2,
        stealth: 0.7,
        stiffness: 1.1,
        price: 420,
        color: 0xf08a3a,
    },
    // Expanded real-brand lines.
    LineSpec {
        id: "line.pe04",
        brand: Brand::Ygk,
        zh: "Real Dtex 0.4号",
        en: "Real Dtex #0.4",
        model: "PE 0.4",
        strength: 1.05,
        abrasion: 0.55,
        stealth: 1.4,
        stiffness: 1.75,
        price: 340,
        color: 0x8ae8f0,
    },
    LineSpec {
        id: "line.pe08",
        brand: Brand::Shimano,
        zh: "Pitbull 8+ 0.8号",
        en: "Pitbull #0.8",
        model: "PE 0.8",
        strength: 1.35,
        abrasion: 0.65,
        stealth: 1.15,
        stiffness: 1.65,
        price: 210,
        color: 0x98f060,
    },
    LineSpec {
        id: "line.fc15",
        brand: Brand::Sunline,
        zh: "FC Sniper 1.5号",
        en: "FC Sniper #1.5",
        model: "FC 1.5",
        strength: 0.9,
        abrasion: 1.7,
        stealth: 1.45,
        stiffness: 1.25,
        price: 220,
        color: 0xdce8ee,
    },
    LineSpec {
        id: "line.pe25",
        brand: Brand::Daiwa,
        zh: "Saltiga X8 2.5号",
        en: "Saltiga X8 #2.5",
        model: "PE 2.5",
        strength: 2.0,
        abrasion: 0.9,
        stealth: 0.78,
        stiffness: 1.6,
        price: 380,
        color: 0x4ad0e8,
    },
    LineSpec {
        id: "line.pe40",
        brand: Brand::Varivas,
        zh: "Avani SMP 4号",
        en: "Avani SMP #4",
        model: "PE 4.0",
        strength: 2.4,
        abrasion: 1.4,
        stealth: 0.65,
        stiffness: 1.5,
        price: 540,
        color: 0xf4ece0,
    },
];

macro_rules! lure {
    ($id:expr, $brand:expr, $zh:expr, $en:expr, $model:expr, $kind:expr, $art:expr, $g:expr, $size:expr, $buoy:expr, $drag:expr,
     $bill:expr, $price:expr, $colors:expr) => {
        lure!(
            $id,
            $brand,
            $zh,
            $en,
            $model,
            $kind,
            $art,
            $g,
            $size,
            $buoy,
            $drag,
            $bill,
            $price,
            $colors,
            (1.0, 1.0, 1.0)
        )
    };
    ($id:expr, $brand:expr, $zh:expr, $en:expr, $model:expr, $kind:expr, $art:expr, $g:expr, $size:expr, $buoy:expr, $drag:expr,
     $bill:expr, $price:expr, $colors:expr, $appeal:expr) => {
        LureSpec {
            id: $id,
            brand: $brand,
            zh: $zh,
            en: $en,
            model: $model,
            kind: $kind,
            art: $art,
            grams: $g,
            size_m: $size,
            buoyancy: $buoy,
            drag: $drag,
            bill: $bill,
            leader_m: 0.7,
            price: $price,
            colors: $colors,
            appeal: $appeal,
        }
    };
}

use Art::*;
use Buoyancy::{Float, Sink, SlowSink, Surface, Suspend};
use LureKind as K;

pub static LURES: &[LureSpec] = &[
    lure!(
        "lure.dart99",
        Brand::Shimano,
        "Assassin 99F",
        "Assassin 99F",
        "XM-199N",
        K::Lure,
        Minnow,
        14.0,
        0.099,
        Float,
        0.9,
        Bill::Medium,
        80,
        (0xd8e4ec, 0x2a6aa0, 0xf4f8fa)
    ),
    lure!(
        "lure.farshadow125",
        Brand::Daiwa,
        "Vertice 125F",
        "Vertice 125F",
        "Z 125F",
        K::Lure,
        Minnow,
        20.3,
        0.125,
        Float,
        0.9,
        Bill::Short,
        80,
        (0xe8e0d0, 0x3a4a5a, 0xf8f0e8)
    ),
    lure!(
        "lure.fatswing",
        Brand::Keitech,
        "Swing FAT 3.8",
        "Swing FAT 3.8",
        "FAT 3.8\"",
        K::Lure,
        PaddleTail,
        5.0,
        0.0965,
        Sink,
        0.75,
        Bill::None,
        80,
        (0x9ab06a, 0x4a6a3a, 0xd8e0b0)
    ),
    lure!(
        "lure.pea38",
        Brand::Jackall,
        "Chubby 38F",
        "Chubby 38F",
        "38F",
        K::Lure,
        Crank,
        4.0,
        0.038,
        Float,
        1.45,
        Bill::Short,
        100,
        (0xe8a030, 0x6a3a1a, 0xf8e0a0)
    ),
    lure!(
        "lure.popper65",
        Brand::Megabass,
        "Pop-X",
        "Pop-X",
        "POP-X 64",
        K::Lure,
        Popper,
        7.087,
        0.0635,
        Surface,
        1.1,
        Bill::None,
        100,
        (0xf0f0e8, 0x3a8a5a, 0xf8f8f0)
    ),
    lure!(
        "lure.zigzag89",
        Brand::Heddon,
        "Super Spook Jr",
        "Super Spook Jr",
        "X9236",
        K::Lure,
        Pencil,
        14.175,
        0.0889,
        Surface,
        0.65,
        Bill::None,
        100,
        (0xf0e0c0, 0xc03a2a, 0xfaf0e0)
    ),
    lure!(
        "lure.seafloat",
        Brand::Gamakatsu,
        "海钓浮漂组",
        "Iso Float",
        "ISO 0.7M",
        K::Bait,
        Bobber,
        5.0,
        0.06,
        Surface,
        0.5,
        Bill::None,
        120,
        (0xff7334, 0xffebb2, 0xf3dfad),
        (0.2, 1.0, 1.0)
    ),
    lure!(
        "lure.clouser",
        Brand::Umpqua,
        "Clouser 毛钩",
        "Clouser #2",
        "#2",
        K::Fly,
        Fly,
        1.0,
        0.06,
        Sink,
        0.4,
        Bill::None,
        120,
        (0xf0f0f0, 0x3a9a5a, 0xfafaf0)
    ),
    lure!(
        "lure.hover110",
        Brand::Megabass,
        "Vision 110",
        "Vision 110",
        "110SW",
        K::Lure,
        Minnow,
        14.175,
        0.11,
        Suspend,
        0.95,
        Bill::Medium,
        120,
        (0xc8d8e0, 0x2a4a8a, 0xf0f4f8)
    ),
    lure!(
        "lure.balsa7",
        Brand::Rapala,
        "Original F07",
        "Original F07",
        "F07",
        K::Lure,
        Balsa,
        3.544,
        0.07,
        Float,
        0.7,
        Bill::Short,
        140,
        (0xd0d4d8, 0x2a2a2a, 0xf0f0f0)
    ),
    lure!(
        "lure.rover115",
        Brand::Osp,
        "Varuna 110SP",
        "Varuna 110SP",
        "110SP",
        K::Lure,
        Minnow,
        17.0,
        0.115,
        Suspend,
        0.95,
        Bill::Medium,
        140,
        (0xd8c890, 0x6a5a2a, 0xf4ecd0)
    ),
    lure!(
        "lure.dart129",
        Brand::Shimano,
        "Assassin 129F",
        "Assassin 129F",
        "XM-129N",
        K::Lure,
        Minnow,
        22.0,
        0.129,
        Float,
        1.05,
        Bill::Medium,
        140,
        (0xe0e8f0, 0x1a3a6a, 0xf8fafc)
    ),
    lure!(
        "lure.quick110sr",
        Brand::Daiwa,
        "Steez 110SP-SR",
        "Steez 110SP-SR",
        "110SP-SR",
        K::Lure,
        Minnow,
        14.4,
        0.11,
        Suspend,
        0.95,
        Bill::Short,
        160,
        (0xd0a060, 0x5a3a1a, 0xf0e0c0)
    ),
    lure!(
        "lure.deep125",
        Brand::Daiwa,
        "Set Upper 125S",
        "Set Upper 125S",
        "125S-DR",
        K::Lure,
        Minnow,
        26.0,
        0.125,
        SlowSink,
        1.25,
        Bill::Long,
        160,
        (0xc0c8d0, 0x3a2a6a, 0xe8ecf0)
    ),
    lure!(
        "lure.quick110mr",
        Brand::Daiwa,
        "Steez 110SP-MR",
        "Steez 110SP-MR",
        "110SP-MR",
        K::Lure,
        Minnow,
        15.0,
        0.11,
        Suspend,
        1.1,
        Bill::Medium,
        160,
        (0xa0c060, 0x3a5a1a, 0xe8f0c0)
    ),
    lure!(
        "lure.quick110dr",
        Brand::Daiwa,
        "Steez 110SP-DR",
        "Steez 110SP-DR",
        "110SP-DR",
        K::Lure,
        Minnow,
        15.6,
        0.11,
        Suspend,
        1.25,
        Bill::Long,
        180,
        (0xe0a0a0, 0x6a1a2a, 0xf8e0e0)
    ),
    lure!(
        "lure.pea38mr",
        Brand::Jackall,
        "Chubby 38MR",
        "Chubby 38MR",
        "38MR",
        K::Lure,
        Crank,
        4.2,
        0.038,
        Float,
        1.6,
        Bill::Medium,
        180,
        (0x80c0e0, 0x1a4a6a, 0xe0f0f8)
    ),
    lure!(
        "lure.pea38dd",
        Brand::Jackall,
        "Chubby 38DD",
        "Chubby 38DD",
        "38DD",
        K::Lure,
        Crank,
        4.2,
        0.038,
        Float,
        1.75,
        Bill::Long,
        180,
        (0xe0d040, 0x5a5a1a, 0xf8f0c0)
    ),
    lure!(
        "lure.basic",
        Brand::Berkley,
        "PowerBait 3\"",
        "PowerBait 3\"",
        "PB-3IN",
        K::Lure,
        PaddleTail,
        10.0,
        0.07,
        Sink,
        0.75,
        Bill::None,
        0,
        (0xc0a080, 0x6a4a30, 0xe8d8c0)
    ),
    lure!(
        "lure.spinner3",
        Brand::Smith,
        "AR-S 旋转亮片",
        "AR-S 3.5g",
        "AR-S 3.5",
        K::Lure,
        Spinner,
        3.5,
        0.04,
        Sink,
        1.2,
        Bill::None,
        100,
        (0xe8e0c8, 0xd04a2a, 0xf8f0e0)
    ),
    lure!(
        "lure.spoon5",
        Brand::Smith,
        "Pure 5g 亮片",
        "Pure 5g",
        "PURE 5G",
        K::Lure,
        Spoon,
        5.0,
        0.045,
        Sink,
        0.8,
        Bill::None,
        90,
        (0xd8a040, 0xc04030, 0xf0d080)
    ),
    lure!(
        "lure.vib12",
        Brand::Jackall,
        "TN60 VIB",
        "TN60",
        "TN60",
        K::Lure,
        Vib,
        12.7,
        0.06,
        Sink,
        0.9,
        Bill::None,
        140,
        (0xe0e0e8, 0x2a4a8a, 0xf8f8fa)
    ),
    lure!(
        "lure.frog55",
        Brand::Daiwa,
        "Steez 雷蛙 Jr",
        "Steez Frog Jr",
        "FROG JR",
        K::Lure,
        Frog,
        12.0,
        0.055,
        Surface,
        1.0,
        Bill::None,
        150,
        (0x6aa040, 0x2a5a2a, 0xe8e8b0)
    ),
    lure!(
        "lure.worm",
        Brand::Berkley,
        "Gulp! 蚯蚓",
        "Gulp! Worm",
        "GULP 4\"",
        K::Bait,
        Worm,
        3.0,
        0.05,
        Surface,
        0.5,
        Bill::None,
        30,
        (0xb05a5a, 0x7a3030, 0xd08a80),
        (0.8, 0.9, 1.4)
    ),
    lure!(
        "lure.corn",
        Brand::Marukyu,
        "玉米粒",
        "Sweet Corn",
        "CORN",
        K::Bait,
        Corn,
        3.0,
        0.03,
        Surface,
        0.5,
        Bill::None,
        30,
        (0xf0c830, 0xd0a020, 0xf8e070),
        (0.1, 1.6, 0.9)
    ),
    // Expanded real-brand lures.
    lure!(
        "lure.dcontact50",
        Brand::Smith,
        "D-Contact 50S",
        "D-Contact 50S",
        "DC-50S",
        K::Lure,
        Minnow,
        4.5,
        0.05,
        Sink,
        0.85,
        Bill::Short,
        130,
        (0xe8d080, 0x4a6a3a, 0xf8f0c8)
    ),
    lure!(
        "lure.cd7",
        Brand::Rapala,
        "CountDown CD07",
        "CountDown CD07",
        "CD07",
        K::Lure,
        Balsa,
        8.0,
        0.07,
        SlowSink,
        0.8,
        Bill::Short,
        115,
        (0xd8e0e8, 0x1e4a7a, 0xf6f8fa)
    ),
    lure!(
        "lure.xrap8",
        Brand::Rapala,
        "X-Rap XR08",
        "X-Rap XR08",
        "XR08",
        K::Lure,
        Minnow,
        7.0,
        0.08,
        Suspend,
        0.9,
        Bill::Short,
        125,
        (0xe0e8ec, 0x5a7a4a, 0xf8f4e8)
    ),
    lure!(
        "lure.oneten_jr",
        Brand::Megabass,
        "Oneten Jr",
        "Oneten Jr",
        "98SP",
        K::Lure,
        Minnow,
        10.5,
        0.098,
        Suspend,
        0.92,
        Bill::Medium,
        175,
        (0xd8e4d8, 0x2e6a4a, 0xf4f8f0)
    ),
    lure!(
        "lure.dogx",
        Brand::Megabass,
        "Dog-X",
        "Dog-X",
        "DIAMANTE",
        K::Lure,
        Pencil,
        21.0,
        0.12,
        Surface,
        0.6,
        Bill::None,
        190,
        (0xeae6d0, 0x2a5a7a, 0xfaf8ee)
    ),
    lure!(
        "lure.blitz_mr",
        Brand::Osp,
        "Blitz MR",
        "Blitz MR",
        "BLITZ MR",
        K::Lure,
        Crank,
        9.5,
        0.053,
        Float,
        1.55,
        Bill::Medium,
        155,
        (0xe0c848, 0x4a5a22, 0xf6e898)
    ),
    lure!(
        "lure.realis_vib",
        Brand::Duo,
        "Realis Vib 68",
        "Realis Vib 68",
        "VIB 68",
        K::Lure,
        Vib,
        16.0,
        0.068,
        Sink,
        0.95,
        Bill::None,
        165,
        (0xd8d8e4, 0x6a2a4a, 0xf4f0f6)
    ),
    lure!(
        "lure.senko4",
        Brand::Yamamoto,
        "Senko 4\"",
        "Senko 4\"",
        "9S-10",
        K::Lure,
        PaddleTail,
        7.5,
        0.102,
        SlowSink,
        0.7,
        Bill::None,
        95,
        (0x5a6a44, 0x3a462a, 0x8a9a6c)
    ),
    lure!(
        "lure.mepps2",
        Brand::Mepps,
        "Aglia #2 亮片",
        "Aglia #2",
        "AGLIA #2",
        K::Lure,
        Spinner,
        4.5,
        0.045,
        Sink,
        1.15,
        Bill::None,
        110,
        (0xf0d460, 0xb88420, 0xfcf0a8)
    ),
    lure!(
        "lure.woolly6",
        Brand::Orvis,
        "Woolly 毛钩 #6",
        "Woolly Bugger",
        "#6",
        K::Fly,
        Fly,
        0.8,
        0.05,
        Sink,
        0.42,
        Bill::None,
        95,
        (0x3a4236, 0x1e241c, 0x6a7662)
    ),
];

pub fn rod(id: &str) -> Option<&'static RodSpec> {
    RODS.iter().find(|r| r.id == id)
}
pub fn reel(id: &str) -> Option<&'static ReelSpec> {
    REELS.iter().find(|r| r.id == id)
}
pub fn line(id: &str) -> Option<&'static LineSpec> {
    LINES.iter().find(|r| r.id == id)
}
pub fn lure(id: &str) -> Option<&'static LureSpec> {
    LURES.iter().find(|r| r.id == id)
}

pub const STARTER: [&str; 4] = ["rod.seabreeze80", "reel.starter", "line.nylon3", "lure.basic"];

/// The four slots of a rig.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Rod,
    Reel,
    Line,
    Lure,
}

pub const SLOTS: [Slot; 4] = [Slot::Rod, Slot::Reel, Slot::Line, Slot::Lure];

impl Slot {
    pub fn key(self) -> &'static str {
        match self {
            Slot::Rod => "rod",
            Slot::Reel => "reel",
            Slot::Line => "line",
            Slot::Lure => "lure",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Slot::Rod => crate::text::tr("鱼竿", "Rods"),
            Slot::Reel => crate::text::tr("渔轮", "Reels"),
            Slot::Line => crate::text::tr("鱼线", "Lines"),
            Slot::Lure => crate::text::tr("饵", "Lures"),
        }
    }
    /// Every item id in this slot, in catalogue order.
    pub fn ids(self) -> Vec<&'static str> {
        match self {
            Slot::Rod => RODS.iter().map(|r| r.id).collect(),
            Slot::Reel => REELS.iter().map(|r| r.id).collect(),
            Slot::Line => LINES.iter().map(|r| r.id).collect(),
            Slot::Lure => LURES.iter().map(|r| r.id).collect(),
        }
    }
}

pub fn price(id: &str) -> u32 {
    rod(id)
        .map(|r| r.price)
        .or_else(|| reel(id).map(|r| r.price))
        .or_else(|| line(id).map(|r| r.price))
        .or_else(|| lure(id).map(|r| r.price))
        .unwrap_or(0)
}

pub fn name(id: &str) -> &'static str {
    let pick = |zh, en| crate::text::tr(zh, en);
    rod(id)
        .map(|r| pick(r.zh, r.en))
        .or_else(|| reel(id).map(|r| pick(r.zh, r.en)))
        .or_else(|| line(id).map(|r| pick(r.zh, r.en)))
        .or_else(|| lure(id).map(|r| pick(r.zh, r.en)))
        .unwrap_or("?")
}

pub fn brand(id: &str) -> Option<Brand> {
    rod(id)
        .map(|r| r.brand)
        .or_else(|| reel(id).map(|r| r.brand))
        .or_else(|| line(id).map(|r| r.brand))
        .or_else(|| lure(id).map(|r| r.brand))
}

/// Whether `reel` fits `rod`'s seat.
pub fn reel_fits(rod: &RodSpec, reel: &ReelSpec) -> bool {
    match rod.mount {
        Mount::Fly => reel.kind == ReelKind::Fly && rod.wt >= reel.wt.0 && rod.wt <= reel.wt.1,
        Mount::Spin => reel.kind == ReelKind::Spin,
        Mount::Bait => rod.style == Style::Lure && matches!(reel.kind, ReelKind::Bait | ReelKind::Round),
    }
}

/// Whether `lure` can be fished on `rod`.
pub fn lure_fits(rod: &RodSpec, lure: &LureSpec) -> bool {
    match rod.style {
        Style::Fly => lure.kind == LureKind::Fly,
        Style::Float => lure.kind == LureKind::Bait,
        Style::Lure => lure.kind == LureKind::Lure,
    }
}

/// Whether item `id` can go on a rig with `rod`.
pub fn fits(rod: &RodSpec, id: &str) -> bool {
    if let Some(r) = reel(id) {
        return reel_fits(rod, r);
    }
    if let Some(l) = lure(id) {
        return lure_fits(rod, l);
    }
    true
}

/// The installed line's breaking strain and the drag it is fished at, newtons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    pub strength: f32,
    pub drag: f32,
    pub abrasion: f32,
    pub stealth: f32,
    pub capacity: f32,
}

pub fn setup(reel: &ReelSpec, line: &LineSpec) -> Setup {
    let (strength, drag) = match reel.kind {
        ReelKind::Fly => (30.0, 6.0),
        ReelKind::Round => (100.0, 22.0),
        ReelKind::Bait => (65.0, 15.0),
        ReelKind::Spin => (50.0, 12.0),
    };
    let max = reel.drag_kg.unwrap_or(4.0) * 9.81;
    Setup {
        strength: strength * line.strength,
        drag: f32::min(drag, max).min(strength * line.strength * 0.8),
        abrasion: line.abrasion,
        stealth: line.stealth,
        capacity: 100.0,
    }
}

/// The reel's drag as the rod's beam feels it, newtons (5 kg when unmarked).
pub fn beam_drag(reel: &ReelSpec) -> f32 {
    reel.drag_kg.unwrap_or(5.0) * 9.81
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_starter_rig_fits_and_every_rod_has_a_reel_and_a_lure() {
        let r = rod(STARTER[0]).unwrap();
        assert!(reel_fits(r, reel(STARTER[1]).unwrap()) && lure_fits(r, lure(STARTER[3]).unwrap()));
        for r in RODS {
            assert!(REELS.iter().any(|x| reel_fits(r, x)), "{}", r.id);
            assert!(LURES.iter().any(|x| lure_fits(r, x)), "{}", r.id);
        }
        // The 8 wt fly rod takes only the 7–9 wt reel.
        let fly = rod("rod.feather890").unwrap();
        assert!(reel_fits(fly, reel("reel.drift4").unwrap()) && !reel_fits(fly, reel("reel.drift3").unwrap()));
    }

    #[test]
    fn line_presets_follow_the_reel_and_the_line() {
        let s = setup(reel("reel.starter").unwrap(), line("line.nylon3").unwrap());
        assert_eq!((s.strength, s.drag), (50.0, 12.0));
        let braid = setup(reel("reel.anvil").unwrap(), line("line.pe15").unwrap());
        assert!(braid.strength > s.strength && braid.drag == 12.0);
        let fine = setup(reel("reel.tide2000").unwrap(), line("line.fine08").unwrap());
        assert!(fine.strength < 40.0 && fine.drag <= fine.strength * 0.8);
    }

    #[test]
    fn ids_are_unique() {
        let all: Vec<&str> = SLOTS.iter().flat_map(|s| s.ids()).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(!all[i + 1..].contains(a), "{a}");
        }
    }

    #[test]
    fn every_item_has_a_brand_and_omits_brand_text_from_display_names() {
        let forbidden = [
            "Shimano",
            "Daiwa",
            "Abu",
            "Megabass",
            "Rapala",
            "Jackall",
            "Gamakatsu",
            "Sage",
            "Orvis",
            "Abel",
            "Yamaga",
            "Varivas",
            "Seaguar",
            "YGK",
            "Sunline",
            "Keitech",
            "Heddon",
            "Umpqua",
            "O.S.P",
            "Berkley",
            "Smith",
            "Marukyu",
            "DUO",
            "Yamamoto",
            "Mepps",
        ];
        for id in SLOTS.iter().flat_map(|s| s.ids()) {
            assert!(brand(id).is_some(), "missing brand for {id}");
            for english in [false, true] {
                crate::text::set_english(english);
                let label = name(id);
                for b in forbidden {
                    assert!(!label.contains(b), "{id} still contains brand text {b}: {label}");
                }
            }
        }
        crate::text::set_english(false);
    }
}
