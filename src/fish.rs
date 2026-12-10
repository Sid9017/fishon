//! Every species, with what the book says about it. The 30 sea fish, their
//! colours, behaviour profiles and habitats are the H106 game's catalogue; the
//! wetland and stream fish are new. Values are a game economy, not market
//! prices; behaviour numbers are game calibration, not measured biology.

use crate::scene::Spot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Rock,
    Bream,
    Oval,
    Rabbit,
    Puffer,
    Bass,
    Grouper,
    Long,
    Torpedo,
    Trevally,
    Mahi,
    Slender,
    Mullet,
    Scat,
    Snapper,
    Giant,
    Ribbon,
    Tuna,
    Carp,
    Catfish,
    Snakehead,
    Trout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Plain,
    Mottle,
    Bars,
    Lines,
    Scales,
    Dots,
    Spots,
    Blue,
    Orange,
    Cloud,
    BigDots,
    RedBands,
    GoldStripe,
    BellyLines,
    /// A rainbow trout's pink band with black spots.
    Rainbow,
    /// Parr marks: dark ovals along the flank.
    Parr,
    /// Red and pale spots on a dark back (chars).
    Char,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diet {
    Predator,
    Grazer,
    Mixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Day,
    Twilight,
    Night,
}

/// How a hooked fish fights, 0–100 except the kilograms and seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Behavior {
    pub sprint_min_kg: f32,
    pub burst: f32,
    pub endurance: f32,
    pub agility: f32,
    pub headshake: f32,
    pub dive: f32,
    pub leap: f32,
    pub cover: f32,
    pub recovery: f32,
    pub caution: f32,
    pub hook_hold: f32,
    pub sprint_seconds: f32,
    pub sprint_cooldown: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habitat {
    /// Metres from the angler.
    pub dist: (f32, f32),
    /// Metres under the surface.
    pub depth: (f32, f32),
    pub abundance: f32,
    pub diet: Diet,
}

#[derive(Clone, Copy, Debug)]
pub struct Species {
    pub id: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
    pub latin: &'static str,
    pub spot: Spot,
    pub coins_per_kg: f32,
    pub min_kg: f32,
    pub max_kg: f32,
    pub shape: Shape,
    #[allow(dead_code)]
    pub body: u32,
    #[allow(dead_code)]
    pub back: u32,
    #[allow(dead_code)]
    pub belly: u32,
    #[allow(dead_code)]
    pub fin: u32,
    #[allow(dead_code)]
    pub mark: Mark,
    /// A reference specimen: length scales with the cube root of weight.
    pub ref_cm: f32,
    pub ref_kg: f32,
    pub behavior: Behavior,
    pub habitat: Habitat,
    pub period: Period,
    pub note_zh: &'static str,
    pub note_en: &'static str,
}

impl Species {
    pub fn cm(&self, kg: f32) -> f32 {
        (self.ref_cm * (kg / self.ref_kg).cbrt()).round().max(6.0)
    }

    pub fn value(&self, kg: f32) -> u32 {
        (kg * self.coins_per_kg + 0.5).floor() as u32
    }

    /// One to five stars: how hard it is to meet.
    pub fn rarity(&self) -> u8 {
        let a = self.habitat.abundance;
        if a >= 8.0 {
            1
        } else if a >= 5.0 {
            2
        } else if a >= 3.0 {
            3
        } else if a >= 1.0 {
            4
        } else {
            5
        }
    }

    pub fn name(&self) -> &'static str {
        crate::text::tr(self.zh, self.en)
    }

    pub fn note(&self) -> &'static str {
        crate::text::tr(self.note_zh, self.note_en)
    }
}

#[allow(clippy::too_many_arguments)]
const fn b(
    sprint_min_kg: f32,
    burst: f32,
    endurance: f32,
    agility: f32,
    headshake: f32,
    dive: f32,
    leap: f32,
    cover: f32,
    recovery: f32,
    caution: f32,
    hook_hold: f32,
    sprint_seconds: f32,
    sprint_cooldown: f32,
) -> Behavior {
    Behavior {
        sprint_min_kg,
        burst,
        endurance,
        agility,
        headshake,
        dive,
        leap,
        cover,
        recovery,
        caution,
        hook_hold,
        sprint_seconds,
        sprint_cooldown,
    }
}

const fn h(d0: f32, d1: f32, z0: f32, z1: f32, abundance: f32, diet: Diet) -> Habitat {
    Habitat { dist: (d0, d1), depth: (z0, z1), abundance, diet }
}

use Diet::*;
use Mark::*;
use Period::*;
use Shape::*;

macro_rules! fish {
    ($id:expr, $zh:expr, $en:expr, $latin:expr, $spot:expr, $cpk:expr, $min:expr, $max:expr, $shape:expr,
     $body:expr, $back:expr, $belly:expr, $fin:expr, $mark:expr, $cm:expr, $kg:expr, $beh:expr, $hab:expr, $per:expr,
     $nzh:expr, $nen:expr) => {
        Species {
            id: $id,
            zh: $zh,
            en: $en,
            latin: $latin,
            spot: $spot,
            coins_per_kg: $cpk,
            min_kg: $min,
            max_kg: $max,
            shape: $shape,
            body: $body,
            back: $back,
            belly: $belly,
            fin: $fin,
            mark: $mark,
            ref_cm: $cm,
            ref_kg: $kg,
            behavior: $beh,
            habitat: $hab,
            period: $per,
            note_zh: $nzh,
            note_en: $nen,
        }
    };
}

/// Sea habitats in the H106 catalogue were set for a longer reach than the
/// rope casts; the bay scales their distances by this.
pub const SEA_REACH: f32 = 0.4;

const SEA: Spot = Spot::Sea;
const WET: Spot = Spot::Wetland;
const STREAM: Spot = Spot::Stream;

pub static SPECIES: &[Species] = &[
    // ---- The bay: the H106 catalogue, in its order ----
    fish!("sea.rockfish", "褐菖鲉", "Marbled Rockfish", "Sebastiscus marmoratus", SEA, 60.0, 0.05, 0.5, Rock,
        0x997258, 0x594e48, 0xbb9877, 0x88654f, Mottle, 24.0, 0.32,
        b(0.0, 22.0, 18.0, 35.0, 80.0, 65.0, 0.0, 95.0, 40.0, 30.0, 65.0, 0.0, 5.0), h(1.0, 24.0, 1.0, 12.0, 7.0, Mixed), Night,
        "礁石缝里的夜行者，大理石花纹让它和岩石融为一体。背鳍硬棘带轻微毒性，取钩要小心。",
        "A night prowler of reef cracks; its marbling melts into the rock. The dorsal spines sting, so unhook it carefully."),
    fish!("sea.black_bream", "黑鲷", "Black Sea Bream", "Acanthopagrus schlegelii", SEA, 48.0, 0.3, 2.0, Bream,
        0x89979a, 0x455d68, 0xc5d3cf, 0x445864, Bars, 38.0, 1.1,
        b(1.2, 48.0, 55.0, 62.0, 55.0, 60.0, 0.0, 55.0, 45.0, 75.0, 70.0, 1.8, 6.0), h(2.0, 30.0, 0.1, 9.0, 8.0, Mixed), Twilight,
        "矶钓的头号目标，警觉而狡猾，咬口轻。中鱼后贴着礁石往下钻，线要稳住。",
        "The rock angler's classic: wary, cunning and light-biting. Hooked, it bores for the rocks, so keep the line firm."),
    fish!("sea.yellowfin_bream", "黄鳍鲷", "Yellowfin Seabream", "Acanthopagrus latus", SEA, 52.0, 0.2, 1.5, Bream,
        0xa7afa0, 0x60766c, 0xe0dfb5, 0xceac48, Lines, 32.0, 0.65,
        b(1.0, 45.0, 48.0, 68.0, 50.0, 55.0, 0.0, 45.0, 48.0, 72.0, 65.0, 1.5, 6.0), h(2.0, 26.0, 0.1, 7.0, 8.0, Mixed), Day,
        "腹鳍和臀鳍带着亮黄色，常在河口和红树林边觅食，白天最活跃。",
        "Bright yellow fins below; it forages along estuaries and mangroves and feeds best by day."),
    fish!("sea.blackfish", "大鳞黑毛", "Largescale Blackfish", "Girella punctata", SEA, 44.0, 0.3, 1.5, Oval,
        0x4a646d, 0x293e4c, 0x75888b, 0x304952, Scales, 35.0, 0.85,
        b(1.0, 55.0, 65.0, 68.0, 50.0, 65.0, 0.0, 65.0, 48.0, 85.0, 65.0, 1.8, 7.0), h(2.0, 30.0, 0.1, 5.0, 6.0, Grazer), Day,
        "啃食礁石上的海藻，只吃饵不追拟饵。个头不大却拉力惊人。",
        "Grazes weed off the rocks and ignores lures, taking only bait. Small, yet it pulls astonishingly hard."),
    fish!("sea.rabbitfish", "褐蓝子鱼", "Dusky Rabbitfish", "Siganus fuscescens", SEA, 32.0, 0.1, 0.6, Rabbit,
        0x8b9671, 0x526c61, 0xb6c5a2, 0x9aab70, Dots, 25.0, 0.35,
        b(0.0, 35.0, 40.0, 72.0, 45.0, 40.0, 0.0, 65.0, 50.0, 65.0, 55.0, 0.0, 5.0), h(1.0, 22.0, 0.1, 4.0, 7.0, Grazer), Day,
        "成群在浅滩吃藻类，鳍棘有毒，俗称“泥猛”。",
        "Shoals over the shallows grazing algae. Its fin spines are venomous."),
    fish!("sea.puffer", "铅点东方鲀", "Grass Puffer", "Takifugu alboplumbeus", SEA, 12.0, 0.03, 0.25, Puffer,
        0x839476, 0x4d6554, 0xe0dec5, 0xafba97, Dots, 18.0, 0.15,
        b(0.0, 12.0, 15.0, 25.0, 25.0, 20.0, 0.0, 30.0, 35.0, 25.0, 75.0, 0.0, 5.0), h(1.0, 22.0, 0.0, 6.0, 4.0, Mixed), Day,
        "受惊会鼓成一个球。牙齿锋利，常把饵偷得精光。含剧毒，不可食用。",
        "Puffs into a ball when alarmed and strips baits with its sharp teeth. Deadly toxic; never eat it."),
    fish!("sea.seabass", "花鲈", "Spotted Sea Bass", "Lateolabrax maculatus", SEA, 38.0, 0.5, 4.0, Bass,
        0x98b3b6, 0x4c7782, 0xd1ded6, 0x688c95, Spots, 62.0, 2.4,
        b(2.0, 72.0, 50.0, 85.0, 85.0, 30.0, 55.0, 55.0, 58.0, 70.0, 55.0, 2.5, 6.0), h(3.0, 45.0, 0.0, 5.0, 12.0, Predator), Twilight,
        "路亚入门的明星鱼种，晨昏追食小鱼。中鱼后爱跃出水面甩头，小心脱钩。",
        "The lure angler's favourite, chasing baitfish at dawn and dusk. It leaps and shakes its head to throw the hook."),
    fish!("sea.coral_trout", "豹纹鳃棘鲈", "Leopard Coral Trout", "Plectropomus leopardus", SEA, 180.0, 0.5, 3.0, Grouper,
        0xb66b53, 0x754d53, 0xd29a72, 0x945a51, Blue, 48.0, 1.6,
        b(1.5, 76.0, 48.0, 45.0, 65.0, 95.0, 0.0, 98.0, 35.0, 60.0, 78.0, 1.4, 8.0), h(10.0, 55.0, 1.0, 18.0, 3.0, Predator), Day,
        "满身蓝色斑点的珊瑚礁霸主，价值极高。一中鱼就往礁洞里钻。",
        "A blue-spotted king of the coral, prized above all. Once hooked it dives straight for a hole in the reef."),
    fish!("sea.barracuda", "大魣", "Great Barracuda", "Sphyraena barracuda", SEA, 24.0, 0.5, 5.0, Long,
        0xa7bfc2, 0x477882, 0xd9e2d8, 0x678f92, Bars, 85.0, 3.6,
        b(2.0, 92.0, 55.0, 65.0, 60.0, 15.0, 20.0, 10.0, 50.0, 60.0, 62.0, 3.5, 7.0), h(8.0, 55.0, 0.0, 8.0, 4.0, Predator), Day,
        "身形如箭，突击速度极快，满口獠牙能轻松切断细线。",
        "Arrow-shaped and lightning in the strike, with fangs that slice light line."),
    fish!("sea.mackerel", "蓝点马鲛", "Spanish Mackerel", "Scomberomorus niphonius", SEA, 30.0, 1.0, 8.0, Torpedo,
        0x8baeb9, 0x306c82, 0xd0dedb, 0x52798e, Bars, 78.0, 3.1,
        b(3.0, 95.0, 75.0, 60.0, 45.0, 35.0, 10.0, 5.0, 55.0, 45.0, 55.0, 4.2, 7.0), h(15.0, 65.0, 0.0, 10.0, 4.0, Predator), Twilight,
        "鲅鱼，洄游的速度型猎手，中鱼瞬间就是一阵狂奔出线。",
        "A migrating speedster: the first run after the hook strips line off the reel."),
    fish!("sea.gt", "浪人鲹", "Giant Trevally", "Caranx ignobilis", SEA, 42.0, 2.0, 15.0, Trevally,
        0x78919b, 0x3b596a, 0xb2c6c8, 0x405d70, Scales, 70.0, 6.2,
        b(5.0, 98.0, 92.0, 75.0, 50.0, 55.0, 10.0, 35.0, 55.0, 55.0, 85.0, 5.5, 9.0), h(18.0, 70.0, 0.0, 14.0, 1.0, Predator), Day,
        "GT，钓友口中的“暴力之王”。冲刺持久而凶猛，需要最强的装备。",
        "GT, the king of brute force. Long, savage runs that demand the strongest tackle."),
    fish!("sea.mahi", "鲯鳅", "Mahi-Mahi", "Coryphaena hippurus", SEA, 28.0, 2.0, 12.0, Mahi,
        0x85b94f, 0x2b8c91, 0xc9ca5b, 0x318590, Blue, 95.0, 5.4,
        b(4.0, 85.0, 70.0, 90.0, 75.0, 15.0, 95.0, 0.0, 62.0, 40.0, 60.0, 3.6, 6.0), h(35.0, 100.0, 0.0, 5.0, 1.0, Predator), Day,
        "金绿色的外海杂技演员，中鱼后会连续高高跃起，离水后颜色迅速褪去。",
        "A gold-green acrobat of open water that leaps again and again; its colours fade fast out of the sea."),
    fish!("sea.barramundi", "尖吻鲈", "Barramundi", "Lates calcarifer", SEA, 46.0, 1.0, 6.0, Bass,
        0x8aaba6, 0x426966, 0xcbd8c4, 0x779a89, Scales, 70.0, 3.3,
        b(3.0, 78.0, 65.0, 75.0, 82.0, 45.0, 45.0, 65.0, 52.0, 65.0, 65.0, 2.8, 7.0), h(2.0, 35.0, 0.0, 7.0, 6.0, Predator), Twilight,
        "金目鲈，在咸淡水交界处伏击猎物。眼睛在暗处会反出金光。",
        "Ambushes prey where fresh water meets salt; its eyes glow gold in the dark."),
    fish!("sea.sillago", "多鳞鱚", "Silver Sillago", "Sillago sihama", SEA, 56.0, 0.05, 0.25, Slender,
        0xb8c6b7, 0x7d9585, 0xe2e5cb, 0xa6b894, Plain, 22.0, 0.12,
        b(0.0, 18.0, 18.0, 60.0, 45.0, 15.0, 0.0, 10.0, 55.0, 60.0, 30.0, 0.0, 5.0), h(1.0, 25.0, 1.0, 8.0, 7.0, Mixed), Twilight,
        "沙滩上的“沙钻”，受惊会钻进沙里。肉质细嫩，很受欢迎。",
        "The beach whiting, which dives into the sand when startled. Delicate and much sought after."),
    fish!("sea.mullet", "鲻鱼", "Flathead Grey Mullet", "Mugil cephalus", SEA, 20.0, 0.3, 1.5, Mullet,
        0x9aafaf, 0x516c73, 0xd1dcd4, 0x6c878c, Lines, 40.0, 0.8,
        b(1.0, 65.0, 70.0, 80.0, 40.0, 20.0, 45.0, 5.0, 60.0, 85.0, 35.0, 2.0, 6.0), h(1.0, 30.0, 0.0, 4.0, 4.0, Grazer), Day,
        "成群在水面翻腾，吃藻类和碎屑。嘴唇很软，搏鱼时容易脱钩。",
        "Schools flip at the surface feeding on algae and detritus. Soft lips make it easy to lose."),
    fish!("sea.scat", "金钱鱼", "Spotted Scat", "Scatophagus argus", SEA, 26.0, 0.1, 0.5, Scat,
        0xb3a369, 0x77744f, 0xd8cf99, 0x8d955f, BigDots, 20.0, 0.25,
        b(0.0, 25.0, 35.0, 70.0, 45.0, 40.0, 0.0, 60.0, 50.0, 60.0, 45.0, 0.0, 5.0), h(1.0, 24.0, 0.1, 5.0, 5.0, Grazer), Day,
        "身上缀满铜钱般的圆斑，在港湾和红树林里很常见。",
        "Covered in coin-like spots, a regular of harbours and mangroves."),
    fish!("sea.red_bream", "真鲷", "Red Sea Bream", "Pagrus major", SEA, 76.0, 0.5, 3.0, Bream,
        0xc18485, 0x8f586f, 0xe1b9b2, 0xa76272, Blue, 45.0, 1.5,
        b(2.0, 65.0, 65.0, 60.0, 70.0, 70.0, 0.0, 40.0, 45.0, 75.0, 75.0, 2.3, 7.0), h(10.0, 55.0, 1.0, 20.0, 4.0, Mixed), Twilight,
        "粉红鱼身点缀蓝色亮点，被视为喜庆之鱼。上钩后会一阵阵地往深处点头冲。",
        "Rose-pink with blue flecks, a fish of celebration. It nods hard for the depths in pulses."),
    fish!("sea.mangrove_jack", "紫红笛鲷", "Mangrove Jack", "Lutjanus argentimaculatus", SEA, 68.0, 0.3, 3.0, Snapper,
        0xa46d59, 0x674d4c, 0xcb9e7a, 0x925749, Scales, 42.0, 1.3,
        b(1.5, 82.0, 58.0, 80.0, 65.0, 75.0, 15.0, 90.0, 45.0, 70.0, 80.0, 2.2, 7.0), h(2.0, 35.0, 0.2, 10.0, 6.0, Predator), Day,
        "红树林里的“红魔”，咬饵后第一时间冲回树根，几米之内定胜负。",
        "The mangrove's red devil: it bolts for the roots on the strike, and the fight is won or lost in metres."),
    fish!("sea.red_emperor", "川纹笛鲷", "Red Emperor", "Lutjanus sebae", SEA, 88.0, 0.5, 4.0, Bream,
        0xd9bb9d, 0xb9907f, 0xe8d6b8, 0xa75455, RedBands, 35.0, 0.9,
        b(2.0, 70.0, 70.0, 55.0, 60.0, 75.0, 0.0, 60.0, 40.0, 60.0, 75.0, 2.4, 7.0), h(12.0, 60.0, 1.0, 18.0, 3.0, Predator), Day,
        "三道红色宽带像皇帝的绶带，幼鱼斑纹最鲜明，成年后渐渐变淡。",
        "Three red bands like an emperor's sash, boldest in the young and fading with age."),
    fish!("sea.orange_grouper", "斜带石斑", "Orange-Spotted Grouper", "Epinephelus coioides", SEA, 96.0, 0.5, 4.0, Grouper,
        0xa99c74, 0x6b735e, 0xd0c09a, 0x878467, Orange, 48.0, 1.8,
        b(2.0, 72.0, 50.0, 38.0, 62.0, 92.0, 0.0, 95.0, 35.0, 55.0, 75.0, 1.5, 8.0), h(2.0, 40.0, 1.0, 14.0, 6.0, Predator), Twilight,
        "青斑，守在礁洞口伏击过路的鱼虾，中鱼后要立刻把它拉离洞穴。",
        "Waits at a reef hole for passing prey. Hooked, it must be pulled clear of its cave at once."),
    fish!("sea.tiger_grouper", "棕点石斑", "Brown-Marbled Grouper", "Epinephelus fuscoguttatus", SEA, 120.0, 1.0, 6.0, Grouper,
        0x9b946e, 0x565b46, 0xc6b990, 0x787a54, Mottle, 55.0, 2.8,
        b(3.0, 78.0, 58.0, 35.0, 70.0, 98.0, 0.0, 98.0, 32.0, 60.0, 85.0, 1.6, 9.0), h(10.0, 55.0, 2.0, 20.0, 2.0, Predator), Twilight,
        "老虎斑，迷彩斑纹在珊瑚间几乎隐形，力量大得出奇。",
        "The tiger grouper, all but invisible in coral camouflage, and astonishingly strong."),
    fish!("sea.giant_grouper", "鞍带石斑", "Giant Grouper", "Epinephelus lanceolatus", SEA, 110.0, 5.0, 40.0, Giant,
        0x74756a, 0x454f4b, 0x9c9e87, 0x5c6858, Mottle, 130.0, 38.0,
        b(10.0, 95.0, 80.0, 22.0, 85.0, 100.0, 0.0, 100.0, 25.0, 45.0, 95.0, 2.3, 12.0), h(15.0, 70.0, 3.0, 25.0, 0.25, Predator), Twilight,
        "龙趸，珊瑚礁中最大的硬骨鱼之一。传说中的巨物，一旦钻洞几乎无法拉出。",
        "One of the largest reef fish of all. A legend: once it reaches its cave, it is almost impossible to move."),
    fish!("sea.hk_grouper", "赤点石斑", "Hong Kong Grouper", "Epinephelus akaara", SEA, 140.0, 0.2, 1.5, Grouper,
        0xb99a81, 0x806d66, 0xd3bfa1, 0x9c795e, Orange, 32.0, 0.65,
        b(1.0, 65.0, 42.0, 45.0, 62.0, 88.0, 0.0, 95.0, 38.0, 65.0, 70.0, 1.2, 7.0), h(2.0, 35.0, 1.0, 14.0, 5.0, Predator), Twilight,
        "红斑，身上布满橙红色小点，是石斑中最名贵的一种。",
        "Dotted with orange-red; the most prized of the small groupers."),
    fish!("sea.kelp_grouper", "云纹石斑", "Kelp Grouper", "Epinephelus moara", SEA, 100.0, 1.0, 6.0, Grouper,
        0x857d63, 0x494e3d, 0xaca38b, 0x68634d, Cloud, 58.0, 3.3,
        b(3.0, 80.0, 60.0, 42.0, 70.0, 96.0, 0.0, 98.0, 32.0, 75.0, 85.0, 1.8, 9.0), h(12.0, 60.0, 2.0, 22.0, 2.0, Predator), Twilight,
        "身上有云朵般的暗色斜纹，喜欢较冷的深水礁区。",
        "Dark cloud bands slant across it; it keeps to cooler, deeper reef."),
    fish!("sea.scad", "蓝圆鲹", "Mackerel Scad", "Decapterus maruadsi", SEA, 10.0, 0.08, 0.35, Slender,
        0x8fb8bc, 0x387f8b, 0xd2e2d9, 0x639c9a, Plain, 24.0, 0.18,
        b(0.0, 40.0, 35.0, 80.0, 35.0, 25.0, 0.0, 0.0, 65.0, 40.0, 35.0, 0.0, 5.0), h(8.0, 55.0, 0.0, 8.0, 8.0, Predator), Twilight,
        "巴浪鱼，成群结队地游，是大型掠食者最爱的饵鱼。",
        "Travels in great schools; the favourite meal of every big predator."),
    fish!("sea.bluefin_trevally", "黑点鲹", "Bluefin Trevally", "Caranx melampygus", SEA, 50.0, 1.0, 5.0, Trevally,
        0x84a78d, 0x47796f, 0xc0ceaa, 0x338ecc, Blue, 55.0, 2.6,
        b(2.5, 88.0, 80.0, 90.0, 55.0, 45.0, 10.0, 25.0, 58.0, 75.0, 75.0, 4.0, 7.0), h(12.0, 60.0, 0.0, 12.0, 2.0, Predator), Day,
        "电光蓝的鳍，常跟在鲨鱼或大鱼身边捡漏，速度和耐力都一流。",
        "Electric-blue fins. It shadows bigger hunters for scraps, with speed and stamina to spare."),
    fish!("sea.amberjack", "高体鰤", "Greater Amberjack", "Seriola dumerili", SEA, 36.0, 2.0, 15.0, Torpedo,
        0x94a996, 0x517a77, 0xc9d6bd, 0x829760, GoldStripe, 80.0, 5.5,
        b(5.0, 92.0, 90.0, 60.0, 45.0, 90.0, 0.0, 30.0, 50.0, 55.0, 80.0, 4.8, 9.0), h(20.0, 80.0, 1.0, 25.0, 2.0, Predator), Twilight,
        "金色侧线贯穿全身，中鱼后会死命往深处扎，考验竿子的腰力。",
        "A gold stripe runs nose to tail. Hooked, it digs for the bottom and tests the rod's backbone."),
    fish!("sea.hairtail", "带鱼", "Largehead Hairtail", "Trichiurus lepturus", SEA, 40.0, 0.2, 1.2, Ribbon,
        0xb4cbd0, 0x7298ae, 0xe0e8df, 0x8aa8b3, Plain, 90.0, 0.8,
        b(0.8, 60.0, 35.0, 75.0, 78.0, 45.0, 0.0, 5.0, 58.0, 50.0, 40.0, 1.5, 6.0), h(12.0, 60.0, 1.0, 18.0, 4.0, Predator), Night,
        "银白如带，夜里浮上来捕食，常竖直悬停在水中。牙齿锋利。",
        "A silver ribbon that rises at night to hunt, often hanging upright in the water. Sharp teeth."),
    fish!("sea.yellowfin_tuna", "黄鳍金枪鱼", "Yellowfin Tuna", "Thunnus albacares", SEA, 80.0, 5.0, 40.0, Tuna,
        0x799cab, 0x2c576f, 0xc4d5d5, 0xd6bb4b, Plain, 110.0, 22.0,
        b(10.0, 96.0, 100.0, 58.0, 35.0, 82.0, 5.0, 0.0, 55.0, 50.0, 90.0, 6.5, 10.0), h(40.0, 110.0, 0.0, 15.0, 0.5, Predator), Day,
        "外海的耐力怪兽，长长的黄色背鳍和臀鳍是标志。一场搏斗可能持续很久。",
        "An open-ocean engine with long yellow fins. A fight with one can go on and on."),
    fish!("sea.skipjack", "鲣鱼", "Skipjack Tuna", "Katsuwonus pelamis", SEA, 22.0, 1.0, 5.0, Tuna,
        0x7a9ca4, 0x354f66, 0xbcd0cb, 0x4d7480, BellyLines, 55.0, 3.2,
        b(3.0, 85.0, 85.0, 72.0, 45.0, 60.0, 5.0, 0.0, 65.0, 45.0, 70.0, 3.8, 7.0), h(25.0, 85.0, 0.0, 12.0, 2.0, Predator), Day,
        "腹部有几道深色纵纹，成群追逐饵鱼时海面像沸腾一样。",
        "Dark stripes run along its belly; when a school chases bait the sea seems to boil."),
    // ---- The wetland: reeds, lilies and still water ----
    fish!("wet.crucian", "鲫鱼", "Crucian Carp", "Carassius auratus", WET, 46.0, 0.05, 0.8, Oval,
        0xa59a62, 0x5e5a34, 0xd8cf9a, 0x8a7f48, Scales, 22.0, 0.3,
        b(0.0, 30.0, 40.0, 55.0, 45.0, 35.0, 0.0, 60.0, 55.0, 60.0, 55.0, 0.0, 5.0), h(1.0, 30.0, 0.2, 3.0, 10.0, Mixed), Day,
        "最亲民的淡水鱼，几乎哪里都有。咬口轻巧，浮漂一点一顿就是它来了。",
        "The everyday freshwater fish, found almost everywhere. A delicate bite: a dip and a pause of the float."),
    fish!("wet.carp", "鲤鱼", "Common Carp", "Cyprinus carpio", WET, 30.0, 0.5, 12.0, Carp,
        0xb08a4c, 0x6b5528, 0xe2c98e, 0xa0683a, Scales, 62.0, 4.0,
        b(2.0, 70.0, 80.0, 45.0, 40.0, 55.0, 15.0, 50.0, 45.0, 75.0, 70.0, 3.0, 8.0), h(3.0, 38.0, 0.5, 3.5, 5.0, Mixed), Twilight,
        "嘴边两对须，力气大、耐力足，大鲤鱼的第一次冲刺能拉得渔轮吱吱响。",
        "Two pairs of barbels, great strength and stamina; a big carp's first run sets the drag singing."),
    fish!("wet.grass_carp", "草鱼", "Grass Carp", "Ctenopharyngodon idella", WET, 18.0, 1.0, 15.0, Carp,
        0x9a9a6a, 0x58603a, 0xd4d0a0, 0x7a7a50, Scales, 75.0, 5.0,
        b(2.5, 75.0, 75.0, 50.0, 35.0, 30.0, 20.0, 30.0, 50.0, 70.0, 65.0, 3.2, 8.0), h(2.0, 35.0, 0.3, 3.0, 4.0, Grazer), Day,
        "只吃水草和植物性的饵，体长圆滚。上钩后一路直冲，后劲十足。",
        "Eats weed and plant baits only. Round and long, it charges straight off and keeps on pulling."),
    fish!("wet.snakehead", "乌鳢", "Northern Snakehead", "Channa argus", WET, 45.0, 0.5, 6.0, Snakehead,
        0x5e5c40, 0x2e2e1e, 0xb8b088, 0x45452c, Mottle, 60.0, 2.0,
        b(1.5, 85.0, 55.0, 60.0, 80.0, 70.0, 30.0, 95.0, 40.0, 50.0, 80.0, 1.8, 7.0), h(2.0, 30.0, 0.0, 2.0, 4.0, Predator), Twilight,
        "黑鱼，草丛里的伏击者，会冲出水面吞下青蛙。能用鳃上器官直接呼吸空气。",
        "The weed-bed ambusher that bursts up to swallow frogs, and can breathe air straight from the surface."),
    fish!("wet.mandarin", "鳜鱼", "Mandarin Fish", "Siniperca chuatsi", WET, 120.0, 0.2, 3.0, Grouper,
        0xb3a066, 0x5f5232, 0xe0d3a2, 0x8a7a48, Mottle, 38.0, 1.0,
        b(1.2, 70.0, 45.0, 50.0, 70.0, 80.0, 0.0, 90.0, 40.0, 70.0, 70.0, 1.4, 7.0), h(4.0, 38.0, 1.0, 3.5, 3.0, Predator), Night,
        "“桃花流水鳜鱼肥”。大嘴配满身豹斑，只吃活食，是湿地里最名贵的猎手。",
        "Big-mouthed and leopard-spotted, taking only live prey: the wetland's most prized hunter."),
    fish!("wet.yellow_catfish", "黄颡鱼", "Yellow Catfish", "Tachysurus fulvidraco", WET, 60.0, 0.05, 0.4, Catfish,
        0xc8a040, 0x5a4a20, 0xe8d690, 0x9a7a30, Cloud, 22.0, 0.18,
        b(0.0, 35.0, 35.0, 50.0, 70.0, 50.0, 0.0, 70.0, 50.0, 40.0, 60.0, 0.0, 5.0), h(1.0, 30.0, 0.5, 3.5, 7.0, Mixed), Night,
        "黄辣丁，出水会“嘎嘎”叫。胸鳍和背鳍的硬刺扎手，夜里特别爱咬钩。",
        "Croaks when lifted from the water. Spiny pectoral and dorsal fins; it bites best at night."),
    fish!("wet.catfish", "鲶鱼", "Amur Catfish", "Silurus asotus", WET, 26.0, 0.5, 8.0, Catfish,
        0x6a6a52, 0x34362a, 0xb8b49a, 0x4c4c3a, Mottle, 70.0, 3.0,
        b(2.0, 65.0, 60.0, 40.0, 75.0, 80.0, 0.0, 80.0, 40.0, 35.0, 75.0, 2.0, 8.0), h(3.0, 38.0, 1.0, 3.5, 3.0, Predator), Night,
        "大嘴长须，白天藏在泥底，夜里出来巡游。中鱼后沉重地往底下贴。",
        "Wide-mouthed and whiskered; it hides in the mud by day and patrols at night, hugging the bottom when hooked."),
    fish!("wet.culter", "翘嘴鲌", "Topmouth Culter", "Culter alburnus", WET, 50.0, 0.2, 4.0, Long,
        0xc8d0cc, 0x6a7a80, 0xeef0ea, 0x98a6a8, Plain, 55.0, 1.2,
        b(1.0, 88.0, 55.0, 75.0, 55.0, 20.0, 40.0, 10.0, 55.0, 55.0, 55.0, 2.2, 6.0), h(5.0, 38.0, 0.0, 2.0, 5.0, Predator), Twilight,
        "嘴巴向上翘，专门从下往上偷袭水面的小鱼，路亚爱好者的心头好。",
        "Its upturned mouth strikes baitfish from below the surface; a lure angler's delight."),
    fish!("wet.bass", "大口黑鲈", "Largemouth Bass", "Micropterus salmoides", WET, 55.0, 0.3, 4.0, Bass,
        0x7a9450, 0x3e5a2a, 0xd8dca8, 0x5e7a3a, Mottle, 45.0, 1.5,
        b(1.5, 75.0, 55.0, 75.0, 80.0, 55.0, 60.0, 80.0, 50.0, 55.0, 65.0, 2.0, 7.0), h(2.0, 32.0, 0.0, 3.0, 6.0, Predator), Twilight,
        "嘴大到能吞下半个自己，躲在水草和倒木边。中鱼爱跳跃甩头，非常刺激。",
        "A mouth big enough for half itself, lurking by weed and timber. It jumps and shakes when hooked."),
    fish!("wet.wuchang", "团头鲂", "Wuchang Bream", "Megalobrama amblycephala", WET, 34.0, 0.3, 2.0, Bream,
        0xb4b8a8, 0x5c6460, 0xe4e6da, 0x7c8478, Scales, 36.0, 0.9,
        b(1.0, 45.0, 55.0, 55.0, 40.0, 35.0, 0.0, 40.0, 50.0, 70.0, 55.0, 1.5, 6.0), h(3.0, 36.0, 0.5, 3.0, 5.0, Mixed), Day,
        "武昌鱼，侧扁的菱形身体，喜欢在中下层慢慢吃食。",
        "Flat and diamond-shaped, feeding unhurriedly in the middle and lower water."),
    fish!("wet.silver_carp", "鲢鱼", "Silver Carp", "Hypophthalmichthys molitrix", WET, 10.0, 1.0, 10.0, Carp,
        0xc8ccc4, 0x7a8480, 0xf0f2ea, 0x9aa09a, Plain, 65.0, 3.5,
        b(2.0, 80.0, 60.0, 55.0, 30.0, 15.0, 90.0, 0.0, 55.0, 80.0, 40.0, 2.0, 7.0), h(5.0, 40.0, 0.0, 2.0, 4.0, Grazer), Day,
        "滤食浮游生物的白鲢，受惊会成群跃出水面，场面壮观。",
        "Filters plankton; startled, whole schools leap from the water at once."),
    fish!("wet.bitterling", "高体鳑鲏", "Rose Bitterling", "Rhodeus ocellatus", WET, 400.0, 0.005, 0.03, Oval,
        0xc8a8b8, 0x6a6a8a, 0xf0d8d8, 0xd07080, Plain, 6.0, 0.015,
        b(0.0, 15.0, 15.0, 80.0, 30.0, 20.0, 0.0, 60.0, 60.0, 50.0, 30.0, 0.0, 5.0), h(1.0, 15.0, 0.1, 1.5, 6.0, Mixed), Day,
        "指甲盖大小，繁殖期雄鱼泛出彩虹般的粉紫色。把卵产在河蚌体内。",
        "Fingernail-sized; breeding males flush rainbow pink and violet. It lays its eggs inside mussels."),
    // ---- The mountain stream: cold, clear, quick water ----
    fish!("stream.hooksnout", "马口鱼", "Chinese Hook Snout Carp", "Opsariichthys bidens", STREAM, 90.0, 0.02, 0.3, Slender,
        0x9ab0b8, 0x3c5a6a, 0xe8ece4, 0xd86848, Bars, 20.0, 0.1,
        b(0.0, 55.0, 35.0, 85.0, 45.0, 20.0, 25.0, 20.0, 60.0, 55.0, 45.0, 0.0, 5.0), h(1.0, 22.0, 0.0, 0.6, 10.0, Predator), Day,
        "溪流里的小霸王，嘴裂像钩子。繁殖期雄鱼身上浮现蓝绿色横纹和橙红色的鳍。",
        "The stream's little tyrant with a hooked jaw; breeding males show blue-green bars and orange fins."),
    fish!("stream.chub", "宽鳍鱲", "Pale Chub", "Zacco platypus", STREAM, 120.0, 0.01, 0.12, Slender,
        0xc0b4c0, 0x4c6a7a, 0xf0e8e8, 0xe08a9a, Bars, 14.0, 0.05,
        b(0.0, 40.0, 30.0, 85.0, 40.0, 15.0, 30.0, 20.0, 60.0, 50.0, 40.0, 0.0, 5.0), h(1.0, 18.0, 0.0, 0.5, 10.0, Mixed), Day,
        "溪哥，臀鳍宽大，雄鱼身披粉红和蓝绿的婚姻色，在急流浅滩里成群游动。",
        "Broad-finned; males wear pink and blue-green in spawning season, shoaling in the quick shallows."),
    fish!("stream.acrossocheilus", "光唇鱼", "Barred Stream Barbel", "Acrossocheilus fasciatus", STREAM, 80.0, 0.05, 0.5, Bass,
        0xa89a70, 0x4a4a32, 0xe0d8b0, 0x8a7a50, Bars, 22.0, 0.2,
        b(0.0, 50.0, 45.0, 65.0, 50.0, 55.0, 0.0, 70.0, 50.0, 60.0, 55.0, 0.0, 5.0), h(1.0, 24.0, 0.1, 0.8, 7.0, Mixed), Day,
        "溪石斑，身上几道黑色竖纹，用嘴刮食石头上的藻类，也会追小饵。",
        "Dark vertical bars; it scrapes algae off stones but will chase a small lure too."),
    fish!("stream.rainbow", "虹鳟", "Rainbow Trout", "Oncorhynchus mykiss", STREAM, 60.0, 0.3, 4.0, Trout,
        0xa8b0a0, 0x4a6a58, 0xe8e6d8, 0x8a9a80, Rainbow, 45.0, 1.2,
        b(1.0, 80.0, 60.0, 80.0, 65.0, 35.0, 75.0, 40.0, 55.0, 65.0, 60.0, 2.2, 6.0), h(2.0, 28.0, 0.1, 1.0, 5.0, Predator), Twilight,
        "侧线上一道粉红色彩带，在冷水急流中追食昆虫和小鱼。中鱼后常常腾空跳跃。",
        "A pink band along its side; it chases insects and minnows in cold, quick water, leaping when hooked."),
    fish!("stream.lenok", "细鳞鲑", "Lenok", "Brachymystax lenok", STREAM, 110.0, 0.5, 5.0, Trout,
        0x9a8a6a, 0x4a4030, 0xdcd0b0, 0x8a6a48, Char, 50.0, 1.6,
        b(1.5, 78.0, 65.0, 70.0, 70.0, 55.0, 30.0, 60.0, 50.0, 70.0, 70.0, 2.4, 7.0), h(4.0, 30.0, 0.2, 1.2, 3.0, Predator), Twilight,
        "冷水山溪里的珍贵鲑鱼，鳞片细小，体侧散布深色斑点。只在清澈的上游出没。",
        "A rare salmonid of cold mountain streams, fine-scaled and dark-spotted, found only in clear headwaters."),
    fish!("stream.taimen", "哲罗鲑", "Taimen", "Hucho taimen", STREAM, 90.0, 3.0, 30.0, Trout,
        0x8a6a58, 0x3a3a34, 0xd8c0a8, 0xb05a40, Char, 110.0, 15.0,
        b(6.0, 92.0, 85.0, 55.0, 80.0, 70.0, 20.0, 60.0, 45.0, 60.0, 90.0, 3.5, 10.0), h(10.0, 30.0, 0.4, 1.5, 0.3, Predator), Twilight,
        "传说中的“河中老虎”，世界上最大的鲑科鱼之一，尾鳍泛着铁锈红。能等到它，是溪流钓者一生的荣耀。",
        "The river tiger, one of the largest salmonids on Earth, its tail rust-red. Meeting one is a stream angler's lifetime honour."),
    fish!("stream.masu", "马苏大麻哈鱼", "Cherry Salmon", "Oncorhynchus masou", STREAM, 150.0, 0.1, 1.0, Trout,
        0xb0b4a4, 0x5a6a58, 0xecead8, 0xc08070, Parr, 28.0, 0.35,
        b(0.0, 65.0, 50.0, 85.0, 55.0, 30.0, 45.0, 40.0, 55.0, 80.0, 55.0, 0.0, 5.0), h(2.0, 26.0, 0.1, 0.8, 4.0, Predator), Day,
        "山女鳟，体侧一列椭圆形幼鱼斑，像一串淡紫色的指印。极其敏感，脚步声都会把它吓跑。",
        "A row of parr marks like violet fingerprints along its flank. So shy that footsteps on the bank scatter it."),
    fish!("stream.char", "花羔红点鲑", "Dolly Varden", "Salvelinus malma", STREAM, 130.0, 0.2, 2.0, Trout,
        0x6a7a70, 0x34443c, 0xd8c8a8, 0xc04a3a, Char, 38.0, 0.8,
        b(1.0, 70.0, 60.0, 70.0, 60.0, 55.0, 20.0, 60.0, 50.0, 70.0, 65.0, 1.8, 6.0), h(3.0, 30.0, 0.2, 1.3, 3.0, Predator), Night,
        "墨绿的背上缀着红色和乳白色的斑点，鳍缘镶着白边。喜欢最冷的深潭。",
        "Red and cream spots on a moss-green back, fins edged in white. It keeps to the coldest pools."),
    fish!("stream.onychostoma", "白甲鱼", "Onychostoma Barbel", "Onychostoma sima", STREAM, 40.0, 0.2, 2.5, Carp,
        0xb8b8a8, 0x5a6058, 0xe6e6da, 0x8a8a78, Scales, 38.0, 1.0,
        b(1.0, 60.0, 65.0, 60.0, 40.0, 45.0, 10.0, 50.0, 50.0, 65.0, 60.0, 2.0, 6.0), h(2.0, 28.0, 0.1, 0.9, 5.0, Grazer), Day,
        "下颌有锋利的角质边缘，像铲子一样铲食石头上的藻类。只吃饵。",
        "A horny, shovel-edged lower jaw scrapes algae from stones. Takes bait only."),
    fish!("stream.spinibarbus", "中华倒刺鲃", "Chinese Spiny Barbel", "Spinibarbus sinensis", STREAM, 45.0, 0.5, 6.0, Carp,
        0x9a9a70, 0x4a5030, 0xd8d8b0, 0x8a6a40, Scales, 50.0, 2.0,
        b(1.5, 80.0, 75.0, 60.0, 50.0, 60.0, 10.0, 60.0, 50.0, 70.0, 70.0, 2.6, 8.0), h(5.0, 30.0, 0.2, 1.3, 3.0, Mixed), Twilight,
        "青波，背鳍前有一根倒刺，力量在溪流鱼中数一数二，常把钓者拖进激流里。",
        "A backward spine before its dorsal fin and some of the stream's strongest shoulders."),
];

#[derive(Debug)]
pub struct Junk {
    pub id: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
    pub kg: f32,
    pub cm: f32,
}

pub static JUNK: &[Junk] = &[
    Junk { id: "junk.can", zh: "压扁的易拉罐", en: "Crushed Can", kg: 0.08, cm: 12.0 },
    Junk { id: "junk.book", zh: "湿透的笔记本", en: "Wet Notebook", kg: 0.30, cm: 21.0 },
    Junk { id: "junk.bottle", zh: "漂流瓶", en: "Message Bottle", kg: 0.25, cm: 24.0 },
    Junk { id: "junk.boot", zh: "旧胶鞋", en: "Old Boot", kg: 0.6, cm: 28.0 },
];

pub fn by_id(id: &str) -> Option<&'static Species> {
    SPECIES.iter().find(|s| s.id == id)
}

pub fn at(spot: Spot) -> impl Iterator<Item = &'static Species> {
    SPECIES.iter().filter(move |s| s.spot == spot)
}

/// The fish's distance band as fished at its spot.
pub fn reach(s: &Species) -> (f32, f32) {
    let k = if s.spot == Spot::Sea { SEA_REACH } else { 1.0 };
    (s.habitat.dist.0 * k, s.habitat.dist.1 * k)
}

/// How hungry a species is at `hour` with wind level 0–3.
pub fn feeding(period: Period, hour: f32, wind: usize) -> f32 {
    let (winds, night, day, dawn) = match period {
        Period::Day => ([0.8, 1.0, 1.15, 0.65], 0.35, 1.0, 1.15),
        Period::Twilight => ([0.75, 1.0, 1.3, 0.75], 0.7, 0.75, 1.5),
        Period::Night => ([0.85, 1.0, 1.1, 0.6], 1.35, 0.45, 1.1),
    };
    let hour = hour.rem_euclid(24.0);
    let daylight = ((hour - 5.0) / 2.0).min((20.0 - hour) / 2.0).clamp(0.0, 1.0);
    let peak = (1.0 - (hour - 6.0).abs() / 2.0).max(1.0 - (hour - 18.0).abs() / 2.0).max(0.0);
    let mut t = night * (1.0 - daylight) + day * daylight;
    t += (dawn - t) * peak;
    t * winds[wind.min(3)]
}

/// Action weights for a hooked fish, in the order run, turn, shake, dive, jump, recover.
pub fn action_weights(
    b: &Behavior,
    kg: f32,
    energy: f32,
    near_cover: bool,
    near_surface: bool,
    cooldown: f32,
    last: Option<usize>,
) -> [f32; 6] {
    let energy = energy.clamp(0.0, 1.0);
    let can_run = b.sprint_min_kg > 0.0 && kg >= b.sprint_min_kg && energy > 0.35 && cooldown <= 0.0;
    let mut w = [
        if can_run { b.burst * b.endurance / 100.0 * energy } else { 0.0 },
        b.agility * 0.5,
        b.headshake * 0.45,
        b.dive * 0.35 * if near_cover { 1.0 + b.cover / 100.0 } else { 0.45 },
        if near_surface { b.leap * 0.3 * energy } else { 0.0 },
        12.0 + (1.0 - energy) * b.recovery,
    ];
    if let Some(i) = last {
        w[i] *= 0.5;
    }
    let total: f32 = w.iter().sum();
    w.map(|x| x / total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_is_whole_and_ids_are_unique() {
        assert_eq!(at(Spot::Sea).count(), 30);
        assert!(at(Spot::Wetland).count() >= 10 && at(Spot::Stream).count() >= 8);
        for (i, a) in SPECIES.iter().enumerate() {
            assert!(SPECIES[i + 1..].iter().all(|b| b.id != a.id), "{}", a.id);
            assert!(a.min_kg < a.max_kg && a.habitat.dist.0 < a.habitat.dist.1, "{}", a.id);
            assert!(!a.note_zh.is_empty() && !a.note_en.is_empty() && !a.latin.is_empty());
        }
    }

    #[test]
    fn values_and_lengths_follow_the_h106_formulas() {
        let bass = by_id("sea.seabass").unwrap();
        assert_eq!(bass.value(1.2), 46);
        assert_eq!(bass.cm(2.4), 62.0);
        assert!(bass.cm(0.5) < bass.cm(4.0));
    }

    #[test]
    fn behaviour_weights_sum_to_one_and_small_fish_never_run() {
        for s in SPECIES {
            let w = action_weights(&s.behavior, s.max_kg, 1.0, true, true, 0.0, Some(1));
            assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-4);
            if s.behavior.sprint_min_kg == 0.0 {
                assert_eq!(w[0], 0.0, "{}", s.id);
            }
        }
        let gt = by_id("sea.gt").unwrap();
        assert_eq!(action_weights(&gt.behavior, 10.0, 0.2, false, true, 0.0, None)[0], 0.0, "tired fish don't run");
    }

    #[test]
    fn night_fish_feed_more_at_night() {
        assert!(feeding(Period::Night, 22.0, 1) > feeding(Period::Night, 12.0, 1));
        assert!(feeding(Period::Twilight, 6.0, 1) > feeding(Period::Twilight, 12.0, 1));
    }
}
