//! Rods, reels, lines and lures. The rods, reels and lures keep the H106
//! catalogue's specifications and prices under names of this game's own; the
//! freshwater rods, lures, baits and the whole line category are new.

use crate::rod::{Action, Power, Style};
use crate::rope::{water_profile, Buoyancy, Water};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    Bait,
    Spin,
    Fly,
}

#[derive(Clone, Copy, Debug)]
pub struct RodSpec {
    pub id: &'static str,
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
    pub zh: &'static str,
    pub en: &'static str,
    pub model: &'static str,
    pub kind: LureKind,
    pub art: Art,
    pub grams: f32,
    pub size_m: f32,
    pub buoyancy: Buoyancy,
    pub drag: f32,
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
    ($id:expr, $zh:expr, $en:expr, $model:expr, $style:expr, $mount:expr, $feet:expr, $label:expr, $power:expr,
     $action:expr, $wt:expr, $price:expr, $blank:expr, $cork:expr) => {
        RodSpec {
            id: $id,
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
        "黑潮 68",
        "Kuroshio 68",
        "C68M",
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
        "海风 80",
        "Seabreeze 80",
        "S80ML",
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
        "远浪 87",
        "Far Surf 87",
        "S87LML",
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
        "矶影 5.3",
        "Iso Shadow 5.3",
        "ISO-53",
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
        "疾风 66",
        "Gale 66",
        "C66M",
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
        "飞羽 890",
        "Featherline 890",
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
        "破浪 70",
        "Breaker 70",
        "C70MH",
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
        "巨物 72",
        "Titan 72",
        "C72H",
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
        "灵雀 64",
        "Wren 64",
        "C64L",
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
        "猎鲈 610",
        "Bass Hunter 610",
        "C610M",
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
        "溪影 69",
        "Brookshade 69",
        "C69ML",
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
        "山涧 56",
        "Ravine 56",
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
        "芦荡 4.5",
        "Reedbed 4.5",
        "FL-45",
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
        "云川 76",
        "Cloud River 76",
        "S76L",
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
];

macro_rules! reel {
    ($id:expr, $zh:expr, $en:expr, $model:expr, $kind:expr, $drag:expr, $wt:expr, $ratio:expr, $grams:expr, $price:expr, $accent:expr) => {
        ReelSpec {
            id: $id,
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
        "镜湖 DC",
        "Mirror Lake DC",
        "100HG",
        ReelKind::Bait,
        Some(6.0),
        (0, 0),
        7.4,
        235,
        420,
        0xb8bcc0
    ),
    reel!("reel.redfinch", "红雀 SX", "Redfinch SX", "SX LP", ReelKind::Bait, None, (0, 0), 6.7, 200, 280, 0xd53535),
    reel!(
        "reel.stardust",
        "星辰 C3000",
        "Stardust C3000",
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
        "双涡 C3000",
        "Twin Vortex C3000",
        "C3000",
        ReelKind::Spin,
        Some(9.0),
        (0, 0),
        5.1,
        215,
        650,
        0x2b96d1
    ),
    reel!("reel.drift3", "流云 III", "Drift III", "5-7WT", ReelKind::Fly, None, (5, 7), 1.0, 173, 350, 0x768185),
    reel!("reel.drift4", "流云 IV", "Drift IV", "7-9WT", ReelKind::Fly, None, (7, 9), 1.0, 193, 400, 0x9a7a4a),
    reel!(
        "reel.daybreak",
        "晨曦 2500S",
        "Daybreak 2500S",
        "2500S",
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
        "光迹 2500S",
        "Lightpath 2500S",
        "2500S",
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
        "隼 SV 100H",
        "Falcon SV 100H",
        "100H",
        ReelKind::Bait,
        Some(5.0),
        (0, 0),
        7.8,
        160,
        750,
        0xc04a2a
    ),
    reel!("reel.waltz100", "圆舞 100", "Waltz 100", "100", ReelKind::Round, Some(4.5), (0, 0), 5.6, 220, 480, 0xd0b060),
    reel!(
        "reel.waltz200",
        "圆舞 200HG",
        "Waltz 200HG",
        "200HG",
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
        "潮汐 C3000",
        "Tide C3000",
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
        "潮汐 C2000S",
        "Tide C2000S",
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
        "小鹰 70HG",
        "Kestrel 70HG",
        "70HG",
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
        "重锤 4000",
        "Anvil 4000",
        "4000-C",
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
        "旋风 TW",
        "Whirlwind TW",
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
        "银鳞 BF8",
        "Silverscale BF8",
        "BF8",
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
        "极光 LTX",
        "Aurora LTX",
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
        "极光 2500S",
        "Aurora 2500S",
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
        "启航 2500",
        "First Light 2500",
        "2500",
        ReelKind::Spin,
        Some(5.0),
        (0, 0),
        5.0,
        240,
        0,
        0x768185
    ),
];

pub static LINES: &[LineSpec] = &[
    LineSpec {
        id: "line.nylon3",
        zh: "尼龙线 3号",
        en: "Nylon #3",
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
        zh: "溪流细线 0.8号",
        en: "Fine Stream #0.8",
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
        zh: "碳素线 4号",
        en: "Fluorocarbon #4",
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
        zh: "PE 编织线 1.5号",
        en: "PE Braid #1.5",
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
        zh: "大物线 8号",
        en: "Heavy Shock #8",
        model: "NY 8.0",
        strength: 2.2,
        abrasion: 2.2,
        stealth: 0.7,
        stiffness: 1.1,
        price: 420,
        color: 0xf08a3a,
    },
];

macro_rules! lure {
    ($id:expr, $zh:expr, $en:expr, $model:expr, $kind:expr, $art:expr, $g:expr, $size:expr, $buoy:expr, $drag:expr,
     $bill:expr, $price:expr, $colors:expr) => {
        lure!($id, $zh, $en, $model, $kind, $art, $g, $size, $buoy, $drag, $bill, $price, $colors, (1.0, 1.0, 1.0))
    };
    ($id:expr, $zh:expr, $en:expr, $model:expr, $kind:expr, $art:expr, $g:expr, $size:expr, $buoy:expr, $drag:expr,
     $bill:expr, $price:expr, $colors:expr, $appeal:expr) => {
        LureSpec {
            id: $id,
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
        "银刺 99F",
        "Silver Dart 99F",
        "99F",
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
        "远影 125F",
        "Far Shadow 125F",
        "125F",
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
        "胖摆尾 3.8",
        "Fat Swing 3.8",
        "3.8 IN",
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
        "圆豆 38F",
        "Pea 38F",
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
        "啵啵 65",
        "Bloop 65",
        "POP 65",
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
        "之字笔 89",
        "Zigzag 89",
        "PENCIL 89",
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
        "海钓浮漂组",
        "Sea Float Rig",
        "BAIT 0.7M",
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
        "克劳瑟毛钩",
        "Clouser Fly",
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
        "悬停 110SW",
        "Hover 110SW",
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
        "轻木 F7",
        "Balsa F7",
        "F7",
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
        "漫游 115SP",
        "Rover 115SP",
        "115SP",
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
        "银刺 129F",
        "Silver Dart 129F",
        "129F",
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
        "疾影 110SR",
        "Quickshade 110SR",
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
        "深潜 125S",
        "Deep Diver 125S",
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
        "疾影 110MR",
        "Quickshade 110MR",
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
        "疾影 110DR",
        "Quickshade 110DR",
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
        "圆豆 38MR",
        "Pea 38MR",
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
        "圆豆 38DD",
        "Pea 38DD",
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
        "基础软饵",
        "Basic Soft Bait",
        "70MM",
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
    // New for fresh water.
    lure!(
        "lure.spinner3",
        "旋转亮片 3g",
        "Spinner 3g",
        "SP-3",
        K::Lure,
        Spinner,
        3.0,
        0.04,
        Sink,
        1.2,
        Bill::None,
        100,
        (0xe8e0c8, 0xd04a2a, 0xf8f0e0)
    ),
    lure!(
        "lure.spoon5",
        "小汤匙 5g",
        "Spoon 5g",
        "SPN-5",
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
        "震动 VIB 12g",
        "Vibe 12g",
        "VIB-60",
        K::Lure,
        Vib,
        12.0,
        0.06,
        Sink,
        0.9,
        Bill::None,
        140,
        (0xe0e0e8, 0x2a4a8a, 0xf8f8fa)
    ),
    lure!(
        "lure.frog55",
        "雷蛙 55",
        "Thunder Frog 55",
        "FROG-55",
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
        "蚯蚓",
        "Earthworm",
        "LIVE",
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
}
