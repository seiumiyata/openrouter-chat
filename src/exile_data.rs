//! EXILE-98 v2 core data definitions: classes, gear, random affixes, crafting orbs,
//! skill/support gems, passive skill tree (36 nodes), rare mods, and zone configs.

use serde::{Deserialize, Serialize};

// ---------- RNG Helper ----------

#[inline]
pub fn xorshift32(state: &mut u32) -> u32 {
    if *state == 0 {
        *state = 0xE711_E980;
    }
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

#[inline]
pub fn randf(state: &mut u32) -> f64 {
    (xorshift32(state) as f64) / (u32::MAX as f64)
}

// ---------- Character Classes ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CharClass {
    Warrior,
    Ranger,
    Sorceress,
}

impl CharClass {
    pub const ALL: [CharClass; 3] = [CharClass::Warrior, CharClass::Ranger, CharClass::Sorceress];

    pub fn name(self) -> &'static str {
        match self {
            CharClass::Warrior => "WARRIOR / 戦士",
            CharClass::Ranger => "RANGER / 弓手",
            CharClass::Sorceress => "SORCERESS / 魔導",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            CharClass::Warrior => "WARRIOR",
            CharClass::Ranger => "RANGER",
            CharClass::Sorceress => "SORCERESS",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            CharClass::Warrior => "STR特化 / 高HP・近接重撃・スタン狙い",
            CharClass::Ranger => "DEX特化 / 高機動力・貫通矢・会心連射",
            CharClass::Sorceress => "INT特化 / ES防御・火炎/雷連鎖/凍結",
        }
    }

    pub fn accent(self) -> &'static str {
        match self {
            CharClass::Warrior => "#f07154",
            CharClass::Ranger => "#5ce07f",
            CharClass::Sorceress => "#5cb8ff",
        }
    }

    pub fn base_stats(self) -> (f64, f64, f64, f64, f64, f64) {
        // (max_hp, max_es, max_mp, atk, speed, crit)
        match self {
            CharClass::Warrior => (180.0, 20.0, 70.0, 24.0, 145.0, 0.12),
            CharClass::Ranger => (135.0, 30.0, 90.0, 20.0, 168.0, 0.20),
            CharClass::Sorceress => (110.0, 80.0, 130.0, 22.0, 152.0, 0.16),
        }
    }

    pub fn start_node(self) -> usize {
        match self {
            CharClass::Warrior => 1,
            CharClass::Ranger => 13,
            CharClass::Sorceress => 25,
        }
    }

    pub fn starter_skills(self) -> [SkillGem; 4] {
        match self {
            CharClass::Warrior => [
                SkillGem::HeavyCleave,
                SkillGem::GroundSlam,
                SkillGem::Whirlwind,
                SkillGem::FrostNova,
            ],
            CharClass::Ranger => [
                SkillGem::PiercingArrow,
                SkillGem::RainOfArrows,
                SkillGem::FrostNova,
                SkillGem::HeavyCleave,
            ],
            CharClass::Sorceress => [
                SkillGem::Fireball,
                SkillGem::ArcLightning,
                SkillGem::FrostNova,
                SkillGem::RainOfArrows,
            ],
        }
    }

    pub fn starter_weapon(self) -> LootItem {
        let (name, atk, crit) = match self {
            CharClass::Warrior => ("錆びた大剣", 10.0, 0.02),
            CharClass::Ranger => ("猟師の短弓", 8.0, 0.06),
            CharClass::Sorceress => ("見習いの杖", 9.0, 0.04),
        };
        LootItem {
            id: 1,
            name: name.to_string(),
            slot: Slot::Weapon,
            rarity: Rarity::Normal,
            level: 1,
            base_atk: atk,
            base_hp: 0.0,
            base_es: 0.0,
            base_speed: 0.0,
            affixes: if crit > 0.0 {
                vec![Affix {
                    prefix: false,
                    name: "of Precision".to_string(),
                    stat: AffixStat::CritChance,
                    value: crit,
                }]
            } else {
                vec![]
            },
            unique_note: None,
        }
    }
}

// ---------- Zones & Biomes ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoneKind {
    Camp,
    Ruins,
    CrystalCave,
    ObsidianForge,
    AtlasMap,
}

impl ZoneKind {
    #[allow(dead_code)]
    pub const COMBAT_ZONES: [ZoneKind; 4] = [
        ZoneKind::Ruins,
        ZoneKind::CrystalCave,
        ZoneKind::ObsidianForge,
        ZoneKind::AtlasMap,
    ];

    #[allow(dead_code)]
    pub fn index(self) -> usize {
        match self {
            ZoneKind::Camp => 0,
            ZoneKind::Ruins => 1,
            ZoneKind::CrystalCave => 2,
            ZoneKind::ObsidianForge => 3,
            ZoneKind::AtlasMap => 4,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            ZoneKind::Camp => "夕暮れの拠点キャンプ",
            ZoneKind::Ruins => "ACT 1: 苔むした古代遺跡",
            ZoneKind::CrystalCave => "ACT 2: 蒼晶の月光洞窟",
            ZoneKind::ObsidianForge => "ACT 3: 黒曜と紅蓮の炉",
            ZoneKind::AtlasMap => "ENDGAME: 星界の地図回廊",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            ZoneKind::Camp => "CAMP",
            ZoneKind::Ruins => "ACT1 古代遺跡",
            ZoneKind::CrystalCave => "ACT2 蒼晶洞窟",
            ZoneKind::ObsidianForge => "ACT3 黒曜の炉",
            ZoneKind::AtlasMap => "ATLAS 星界地図",
        }
    }

    pub fn recommended_lv(self) -> u32 {
        match self {
            ZoneKind::Camp => 1,
            ZoneKind::Ruins => 1,
            ZoneKind::CrystalCave => 5,
            ZoneKind::ObsidianForge => 10,
            ZoneKind::AtlasMap => 15,
        }
    }

    #[allow(dead_code)]
    pub fn boss_name(self) -> &'static str {
        match self {
            ZoneKind::Camp => "",
            ZoneKind::Ruins => "遺跡の守護巨兵",
            ZoneKind::CrystalCave => "蒼晶の女王",
            ZoneKind::ObsidianForge => "灰燼の鍛冶神",
            ZoneKind::AtlasMap => "星界の裁定者",
        }
    }

    pub fn next_zone(self) -> Option<ZoneKind> {
        match self {
            ZoneKind::Camp => Some(ZoneKind::Ruins),
            ZoneKind::Ruins => Some(ZoneKind::CrystalCave),
            ZoneKind::CrystalCave => Some(ZoneKind::ObsidianForge),
            ZoneKind::ObsidianForge => Some(ZoneKind::AtlasMap),
            ZoneKind::AtlasMap => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RareMod {
    Hasted,
    Pyromancer,
    Frostbound,
    Armored,
    Shocking,
}

impl RareMod {
    pub const ALL: [RareMod; 5] = [
        RareMod::Hasted,
        RareMod::Pyromancer,
        RareMod::Frostbound,
        RareMod::Armored,
        RareMod::Shocking,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RareMod::Hasted => "高速",
            RareMod::Pyromancer => "火炎付与",
            RareMod::Frostbound => "氷結",
            RareMod::Armored => "硬皮",
            RareMod::Shocking => "帯電",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            RareMod::Hasted => "#7df9a2",
            RareMod::Pyromancer => "#ff7a3b",
            RareMod::Frostbound => "#66d9ff",
            RareMod::Armored => "#c8c8d8",
            RareMod::Shocking => "#ffe066",
        }
    }
}

// ---------- Rarity, Slots, Affixes, Loot ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
}

impl Rarity {
    pub fn color(self) -> &'static str {
        match self {
            Rarity::Normal => "#e6e8ef",
            Rarity::Magic => "#6ba4ff",
            Rarity::Rare => "#ffdf5c",
            Rarity::Unique => "#ff8c2e",
        }
    }
    pub fn beam_rgba(self) -> &'static str {
        match self {
            Rarity::Normal => "rgba(230,232,239,0.22)",
            Rarity::Magic => "rgba(107,164,255,0.40)",
            Rarity::Rare => "rgba(255,223,92,0.52)",
            Rarity::Unique => "rgba(255,140,46,0.68)",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Rarity::Normal => "NORMAL",
            Rarity::Magic => "MAGIC",
            Rarity::Rare => "RARE",
            Rarity::Unique => "UNIQUE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    Weapon,
    Armor,
    Helm,
    Boots,
    Ring,
    Amulet,
}

impl Slot {
    pub const ALL: [Slot; 6] = [
        Slot::Weapon,
        Slot::Armor,
        Slot::Helm,
        Slot::Boots,
        Slot::Ring,
        Slot::Amulet,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Slot::Weapon => "武器",
            Slot::Armor => "鎧",
            Slot::Helm => "兜",
            Slot::Boots => "靴",
            Slot::Ring => "指輪",
            Slot::Amulet => "護符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AffixStat {
    FlatAtk,
    MaxHp,
    MaxEs,
    CritChance,
    CritMult,
    MoveSpeed,
    AtkSpeed,
    FireRes,
    ColdRes,
    LightRes,
    LifeLeech,
    Stagger,
    ItemRarity,
}

impl AffixStat {
    pub fn fmt_val(self, v: f64) -> String {
        match self {
            AffixStat::FlatAtk => format!("+{:.0} 攻撃力", v),
            AffixStat::MaxHp => format!("+{:.0} 最大HP", v),
            AffixStat::MaxEs => format!("+{:.0} 最大ES", v),
            AffixStat::CritChance => format!("+{:.0}% 会心率", v * 100.0),
            AffixStat::CritMult => format!("+{:.0}% 会心倍率", v * 100.0),
            AffixStat::MoveSpeed => format!("+{:.0}% 移動速度", v * 100.0),
            AffixStat::AtkSpeed => format!("+{:.0}% 攻撃速度", v * 100.0),
            AffixStat::FireRes => format!("+{:.0}% 火耐性", v * 100.0),
            AffixStat::ColdRes => format!("+{:.0}% 氷耐性", v * 100.0),
            AffixStat::LightRes => format!("+{:.0}% 雷耐性", v * 100.0),
            AffixStat::LifeLeech => format!("+{:.1} HP吸収", v),
            AffixStat::Stagger => format!("+{:.0}% スタガー", v * 100.0),
            AffixStat::ItemRarity => format!("+{:.0}% 発見率", v * 100.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Affix {
    pub prefix: bool,
    pub name: String,
    pub stat: AffixStat,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootItem {
    pub id: u32,
    pub name: String,
    pub slot: Slot,
    pub rarity: Rarity,
    pub level: u32,
    pub base_atk: f64,
    pub base_hp: f64,
    pub base_es: f64,
    pub base_speed: f64,
    pub affixes: Vec<Affix>,
    pub unique_note: Option<String>,
}

impl LootItem {
    pub fn stat_sum(&self, stat: AffixStat) -> f64 {
        self.affixes
            .iter()
            .filter(|a| a.stat == stat)
            .map(|a| a.value)
            .sum()
    }

    pub fn total_atk(&self) -> f64 {
        self.base_atk + self.stat_sum(AffixStat::FlatAtk)
    }

    pub fn total_hp(&self) -> f64 {
        self.base_hp + self.stat_sum(AffixStat::MaxHp)
    }

    pub fn total_es(&self) -> f64 {
        self.base_es + self.stat_sum(AffixStat::MaxEs)
    }

    pub fn power(&self) -> f64 {
        let mut p = self.total_atk() * 3.0 + self.total_hp() * 0.45 + self.total_es() * 0.40;
        p += self.base_speed * 0.5;
        p += self.stat_sum(AffixStat::CritChance) * 180.0;
        p += self.stat_sum(AffixStat::CritMult) * 90.0;
        p += self.stat_sum(AffixStat::MoveSpeed) * 110.0;
        p += self.stat_sum(AffixStat::AtkSpeed) * 120.0;
        p += self.stat_sum(AffixStat::LifeLeech) * 16.0;
        p += self.stat_sum(AffixStat::Stagger) * 60.0;
        p += self.stat_sum(AffixStat::ItemRarity) * 50.0;
        p += (self.stat_sum(AffixStat::FireRes)
            + self.stat_sum(AffixStat::ColdRes)
            + self.stat_sum(AffixStat::LightRes))
            * 28.0;
        p
    }
}

const PREFIX_POOL: [(&str, AffixStat, f64, f64); 7] = [
    ("灼熱の", AffixStat::FlatAtk, 3.0, 1.4),
    ("重厚な", AffixStat::MaxHp, 18.0, 6.5),
    ("星輝の", AffixStat::MaxEs, 16.0, 5.5),
    ("破砕の", AffixStat::Stagger, 0.12, 0.025),
    ("吸血の", AffixStat::LifeLeech, 1.0, 0.25),
    ("疾風の", AffixStat::MoveSpeed, 0.06, 0.012),
    ("鋭利な", AffixStat::FlatAtk, 4.0, 1.7),
];

const SUFFIX_POOL: [(&str, AffixStat, f64, f64); 7] = [
    ("・会心", AffixStat::CritChance, 0.04, 0.008),
    ("・剛撃", AffixStat::CritMult, 0.14, 0.03),
    ("・迅雷", AffixStat::AtkSpeed, 0.06, 0.012),
    ("・炎護", AffixStat::FireRes, 0.10, 0.02),
    ("・氷護", AffixStat::ColdRes, 0.10, 0.02),
    ("・雷護", AffixStat::LightRes, 0.10, 0.02),
    ("・幸運", AffixStat::ItemRarity, 0.10, 0.02),
];

const BASE_WEAPONS: [&str; 4] = ["黒鉄の大剣", "猟月の長弓", "蒼晶の魔杖", "処刑人の戦斧"];
const BASE_ARMORS: [&str; 3] = ["鋼鉄の胸甲", "影縫いの外套", "星紋の法衣"];
const BASE_HELMS: [&str; 3] = ["鉄の兜", "鷹眼の頭巾", "月光のサークレット"];
const BASE_BOOTS: [&str; 3] = ["戦靴", "疾風の長靴", "銀糸の靴"];
const BASE_RINGS: [&str; 3] = ["紅玉の指輪", "青玉の指輪", "黒曜の指環"];
const BASE_AMULETS: [&str; 3] = ["琥珀の護符", "蒼水晶の首飾り", "古王のメダリオン"];

const RARE_NAMES: [&str; 8] = [
    "暁の裂け目",
    "星喰らいの誓い",
    "紅蓮の残り火",
    "忘却の冠",
    "雷鳴の刻印",
    "蒼氷の涙",
    "深淵の盾壁",
    "裁定者の証",
];

fn roll_affix(rng: &mut u32, prefix: bool, level: u32, used: &[AffixStat]) -> Option<Affix> {
    let pool = if prefix { &PREFIX_POOL } else { &SUFFIX_POOL };
    let start = (xorshift32(rng) as usize) % pool.len();
    for offset in 0..pool.len() {
        let (name, stat, base, per_lv) = pool[(start + offset) % pool.len()];
        if used.contains(&stat) {
            continue;
        }
        let jitter = 0.78 + randf(rng) * 0.44;
        let raw = (base + per_lv * (level.saturating_sub(1) as f64)) * jitter;
        let value = match stat {
            AffixStat::FlatAtk | AffixStat::MaxHp | AffixStat::MaxEs => raw.round(),
            AffixStat::LifeLeech => (raw * 10.0).round() / 10.0,
            _ => (raw * 100.0).round() / 100.0,
        };
        return Some(Affix {
            prefix,
            name: name.to_string(),
            stat,
            value,
        });
    }
    None
}

pub fn roll_item(rng: &mut u32, next_id: &mut u32, level: u32, bonus_rarity: f64, force_boss: bool) -> LootItem {
    let r = randf(rng) * 100.0 - bonus_rarity * 22.0;
    let rarity = if force_boss {
        if r < 24.0 {
            Rarity::Unique
        } else {
            Rarity::Rare
        }
    } else if r < 5.0 {
        Rarity::Unique
    } else if r < 24.0 {
        Rarity::Rare
    } else if r < 60.0 {
        Rarity::Magic
    } else {
        Rarity::Normal
    };

    let slot = Slot::ALL[(xorshift32(rng) as usize) % Slot::ALL.len()];
    let id = *next_id;
    *next_id += 1;
    let lv_f = (level.saturating_sub(1)) as f64;

    let (base_name, base_atk, base_hp, base_es, base_speed) = match slot {
        Slot::Weapon => (
            BASE_WEAPONS[(xorshift32(rng) as usize) % BASE_WEAPONS.len()],
            (9.0 + lv_f * 2.8).round(),
            0.0,
            0.0,
            0.0,
        ),
        Slot::Armor => (
            BASE_ARMORS[(xorshift32(rng) as usize) % BASE_ARMORS.len()],
            0.0,
            (24.0 + lv_f * 7.5).round(),
            (12.0 + lv_f * 4.5).round(),
            0.0,
        ),
        Slot::Helm => (
            BASE_HELMS[(xorshift32(rng) as usize) % BASE_HELMS.len()],
            0.0,
            (12.0 + lv_f * 4.0).round(),
            (10.0 + lv_f * 3.5).round(),
            0.0,
        ),
        Slot::Boots => (
            BASE_BOOTS[(xorshift32(rng) as usize) % BASE_BOOTS.len()],
            0.0,
            (10.0 + lv_f * 3.0).round(),
            (6.0 + lv_f * 2.0).round(),
            (8.0 + lv_f * 0.8).round(),
        ),
        Slot::Ring => (
            BASE_RINGS[(xorshift32(rng) as usize) % BASE_RINGS.len()],
            (2.0 + lv_f * 0.6).round(),
            (6.0 + lv_f * 2.0).round(),
            (6.0 + lv_f * 2.0).round(),
            0.0,
        ),
        Slot::Amulet => (
            BASE_AMULETS[(xorshift32(rng) as usize) % BASE_AMULETS.len()],
            (3.0 + lv_f * 0.9).round(),
            (10.0 + lv_f * 3.0).round(),
            (10.0 + lv_f * 3.0).round(),
            0.0,
        ),
    };

    if rarity == Rarity::Unique {
        return build_unique(rng, id, level, slot, base_atk, base_hp, base_es, base_speed);
    }

    let mut affixes = Vec::new();
    let mut used = Vec::new();
    let count = match rarity {
        Rarity::Normal => 0,
        Rarity::Magic => 1 + (xorshift32(rng) as usize % 2),
        Rarity::Rare => 3 + (xorshift32(rng) as usize % 2),
        Rarity::Unique => 0,
    };
    for i in 0..count {
        let prefix = i % 2 == 0;
        if let Some(a) = roll_affix(rng, prefix, level, &used) {
            used.push(a.stat);
            affixes.push(a);
        }
    }

    let name = match rarity {
        Rarity::Normal => base_name.to_string(),
        Rarity::Magic => {
            let pre = affixes.iter().find(|a| a.prefix).map(|a| a.name.as_str()).unwrap_or("");
            let suf = affixes.iter().find(|a| !a.prefix).map(|a| a.name.as_str()).unwrap_or("");
            format!("{pre}{base_name}{suf}")
        }
        Rarity::Rare => {
            let rn = RARE_NAMES[(xorshift32(rng) as usize) % RARE_NAMES.len()];
            format!("【{rn}】{base_name}")
        }
        Rarity::Unique => unreachable!(),
    };

    LootItem {
        id,
        name,
        slot,
        rarity,
        level,
        base_atk,
        base_hp,
        base_es,
        base_speed,
        affixes,
        unique_note: None,
    }
}

fn build_unique(
    rng: &mut u32,
    id: u32,
    level: u32,
    slot: Slot,
    base_atk: f64,
    base_hp: f64,
    base_es: f64,
    base_speed: f64,
) -> LootItem {
    let lv = (level.saturating_sub(1)) as f64;
    let pick = (xorshift32(rng) as usize) % 2;
    let (name, affixes, note) = match (slot, pick) {
        (Slot::Weapon, 0) => (
            "太陽砕きの大剣",
            vec![
                Affix { prefix: true, name: "灼熱の".into(), stat: AffixStat::FlatAtk, value: (12.0 + lv * 3.0).round() },
                Affix { prefix: true, name: "破砕の".into(), stat: AffixStat::Stagger, value: 0.35 },
                Affix { prefix: false, name: "・剛撃".into(), stat: AffixStat::CritMult, value: 0.45 },
            ],
            "重撃で敵を瞬時にスタンさせる伝説の剣",
        ),
        (Slot::Weapon, _) => (
            "蒼雷の星弓",
            vec![
                Affix { prefix: true, name: "鋭利な".into(), stat: AffixStat::FlatAtk, value: (10.0 + lv * 2.5).round() },
                Affix { prefix: false, name: "・会心".into(), stat: AffixStat::CritChance, value: 0.14 },
                Affix { prefix: false, name: "・迅雷".into(), stat: AffixStat::AtkSpeed, value: 0.22 },
            ],
            "稲妻を纏い急所を貫く古の武器",
        ),
        (Slot::Armor, _) => (
            "不滅の星鎧",
            vec![
                Affix { prefix: true, name: "重厚な".into(), stat: AffixStat::MaxHp, value: (55.0 + lv * 10.0).round() },
                Affix { prefix: true, name: "星輝の".into(), stat: AffixStat::MaxEs, value: (48.0 + lv * 9.0).round() },
                Affix { prefix: false, name: "・炎護".into(), stat: AffixStat::FireRes, value: 0.22 },
                Affix { prefix: false, name: "・氷護".into(), stat: AffixStat::ColdRes, value: 0.22 },
            ],
            "生命と蒼き障壁を同時に高める神装",
        ),
        (Slot::Boots, _) => (
            "閃光の戦靴",
            vec![
                Affix { prefix: true, name: "疾風の".into(), stat: AffixStat::MoveSpeed, value: 0.22 },
                Affix { prefix: false, name: "・迅雷".into(), stat: AffixStat::AtkSpeed, value: 0.12 },
                Affix { prefix: false, name: "・雷護".into(), stat: AffixStat::LightRes, value: 0.25 },
            ],
            "戦場を駆け抜ける雷の脚装備",
        ),
        _ => (
            "血渇の覇王輪",
            vec![
                Affix { prefix: true, name: "吸血の".into(), stat: AffixStat::LifeLeech, value: 3.5 },
                Affix { prefix: false, name: "・会心".into(), stat: AffixStat::CritChance, value: 0.10 },
                Affix { prefix: false, name: "・幸運".into(), stat: AffixStat::ItemRarity, value: 0.28 },
            ],
            "血を糧に希少な宝を引き寄せる遺物",
        ),
    };
    LootItem {
        id,
        name: name.to_string(),
        slot,
        rarity: Rarity::Unique,
        level,
        base_atk: (base_atk * 1.25).round(),
        base_hp: (base_hp * 1.25).round(),
        base_es: (base_es * 1.25).round(),
        base_speed: (base_speed * 1.2).round(),
        affixes,
        unique_note: Some(note.to_string()),
    }
}

// ---------- Crafting Currency Orbs ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrbKind {
    Transmutation,
    Augmentation,
    Alchemy,
    Chaos,
    Exalted,
}

impl OrbKind {
    pub const ALL: [OrbKind; 5] = [
        OrbKind::Transmutation,
        OrbKind::Augmentation,
        OrbKind::Alchemy,
        OrbKind::Chaos,
        OrbKind::Exalted,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OrbKind::Transmutation => "変成",
            OrbKind::Augmentation => "増強",
            OrbKind::Alchemy => "錬成",
            OrbKind::Chaos => "混沌",
            OrbKind::Exalted => "神聖",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            OrbKind::Transmutation => "Normal → Magic",
            OrbKind::Augmentation => "Magicに特性+1",
            OrbKind::Alchemy => "Normal → Rare",
            OrbKind::Chaos => "Rareを再抽選",
            OrbKind::Exalted => "Rareに特性+1",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            OrbKind::Transmutation => "#6ba4ff",
            OrbKind::Augmentation => "#8be9fd",
            OrbKind::Alchemy => "#ffdf5c",
            OrbKind::Chaos => "#f4a261",
            OrbKind::Exalted => "#ffeaa7",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrbWallet {
    pub transmutation: u32,
    pub augmentation: u32,
    pub alchemy: u32,
    pub chaos: u32,
    pub exalted: u32,
}

impl OrbWallet {
    pub fn starter() -> Self {
        Self {
            transmutation: 3,
            augmentation: 2,
            alchemy: 2,
            chaos: 1,
            exalted: 0,
        }
    }

    pub fn get(&self, kind: OrbKind) -> u32 {
        match kind {
            OrbKind::Transmutation => self.transmutation,
            OrbKind::Augmentation => self.augmentation,
            OrbKind::Alchemy => self.alchemy,
            OrbKind::Chaos => self.chaos,
            OrbKind::Exalted => self.exalted,
        }
    }

    pub fn add(&mut self, kind: OrbKind, n: u32) {
        match kind {
            OrbKind::Transmutation => self.transmutation += n,
            OrbKind::Augmentation => self.augmentation += n,
            OrbKind::Alchemy => self.alchemy += n,
            OrbKind::Chaos => self.chaos += n,
            OrbKind::Exalted => self.exalted += n,
        }
    }

    pub fn consume(&mut self, kind: OrbKind) -> bool {
        let cur = self.get(kind);
        if cur == 0 {
            return false;
        }
        match kind {
            OrbKind::Transmutation => self.transmutation -= 1,
            OrbKind::Augmentation => self.augmentation -= 1,
            OrbKind::Alchemy => self.alchemy -= 1,
            OrbKind::Chaos => self.chaos -= 1,
            OrbKind::Exalted => self.exalted -= 1,
        }
        true
    }
}

pub fn apply_orb(item: &mut LootItem, orb: OrbKind, wallet: &mut OrbWallet, rng: &mut u32) -> Result<&'static str, &'static str> {
    if item.rarity == Rarity::Unique {
        return Err("Unique装備にはオーブを使えません");
    }
    if wallet.get(orb) == 0 {
        return Err("オーブが足りません");
    }
    let used: Vec<AffixStat> = item.affixes.iter().map(|a| a.stat).collect();
    match orb {
        OrbKind::Transmutation => {
            if item.rarity != Rarity::Normal {
                return Err("Normal装備にのみ使用可能");
            }
            wallet.consume(orb);
            item.rarity = Rarity::Magic;
            if let Some(a) = roll_affix(rng, true, item.level, &used) {
                item.affixes.push(a);
                item.name = format!("{}{}", item.affixes[0].name, item.name);
            }
            Ok("変成成功: MAGIC化しました")
        }
        OrbKind::Augmentation => {
            if item.rarity != Rarity::Magic || item.affixes.len() >= 2 {
                return Err("特性1個のMagic装備に使用可能");
            }
            wallet.consume(orb);
            let want_prefix = item.affixes.iter().all(|a| !a.prefix);
            if let Some(a) = roll_affix(rng, want_prefix, item.level, &used) {
                let s = a.name.clone();
                item.affixes.push(a);
                if !want_prefix {
                    item.name = format!("{}{}", item.name, s);
                } else {
                    item.name = format!("{}{}", s, item.name);
                }
            }
            Ok("増強成功: 特性を追加しました")
        }
        OrbKind::Alchemy => {
            if item.rarity != Rarity::Normal {
                return Err("Normal装備にのみ使用可能");
            }
            wallet.consume(orb);
            item.rarity = Rarity::Rare;
            item.affixes.clear();
            let mut u = Vec::new();
            for i in 0..4 {
                if let Some(a) = roll_affix(rng, i % 2 == 0, item.level, &u) {
                    u.push(a.stat);
                    item.affixes.push(a);
                }
            }
            let rn = RARE_NAMES[(xorshift32(rng) as usize) % RARE_NAMES.len()];
            item.name = format!("【{rn}】{}", item.name);
            Ok("錬成成功: RARE化しました！")
        }
        OrbKind::Chaos => {
            if item.rarity != Rarity::Rare {
                return Err("Rare装備にのみ使用可能");
            }
            wallet.consume(orb);
            item.affixes.clear();
            let mut u = Vec::new();
            let cnt = 3 + (xorshift32(rng) as usize % 2);
            for i in 0..cnt {
                if let Some(a) = roll_affix(rng, i % 2 == 0, item.level, &u) {
                    u.push(a.stat);
                    item.affixes.push(a);
                }
            }
            Ok("混沌成功: Rare特性を再抽選しました")
        }
        OrbKind::Exalted => {
            if item.rarity != Rarity::Rare || item.affixes.len() >= 6 {
                return Err("特性5個以下のRare装備に使用可能");
            }
            wallet.consume(orb);
            let want_prefix = item.affixes.len() % 2 == 0;
            if let Some(a) = roll_affix(rng, want_prefix, item.level, &used) {
                item.affixes.push(a);
            }
            Ok("神聖成功: Rare特性を+1しました！")
        }
    }
}

pub fn salvage_reward(rarity: Rarity) -> OrbKind {
    match rarity {
        Rarity::Normal => OrbKind::Transmutation,
        Rarity::Magic => OrbKind::Augmentation,
        Rarity::Rare => OrbKind::Chaos,
        Rarity::Unique => OrbKind::Exalted,
    }
}

// ---------- Active Skill Gems & Support Gems ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkillGem {
    HeavyCleave,
    GroundSlam,
    Whirlwind,
    PiercingArrow,
    RainOfArrows,
    Fireball,
    ArcLightning,
    FrostNova,
}

impl SkillGem {
    pub const ALL: [SkillGem; 8] = [
        SkillGem::HeavyCleave,
        SkillGem::GroundSlam,
        SkillGem::Whirlwind,
        SkillGem::PiercingArrow,
        SkillGem::RainOfArrows,
        SkillGem::Fireball,
        SkillGem::ArcLightning,
        SkillGem::FrostNova,
    ];

    #[allow(dead_code)]
    pub fn name(self) -> &'static str {
        match self {
            SkillGem::HeavyCleave => "Heavy Cleave",
            SkillGem::GroundSlam => "Ground Slam",
            SkillGem::Whirlwind => "Whirlwind",
            SkillGem::PiercingArrow => "Piercing Arrow",
            SkillGem::RainOfArrows => "Rain of Arrows",
            SkillGem::Fireball => "Fireball",
            SkillGem::ArcLightning => "Arc Lightning",
            SkillGem::FrostNova => "Frost Nova",
        }
    }

    pub fn jp(self) -> &'static str {
        match self {
            SkillGem::HeavyCleave => "重斬撃",
            SkillGem::GroundSlam => "大地粉砕",
            SkillGem::Whirlwind => "旋風斬り",
            SkillGem::PiercingArrow => "貫通矢",
            SkillGem::RainOfArrows => "矢の雨",
            SkillGem::Fireball => "火球",
            SkillGem::ArcLightning => "連鎖雷",
            SkillGem::FrostNova => "氷結環",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            SkillGem::HeavyCleave | SkillGem::GroundSlam => "#f07154",
            SkillGem::Whirlwind | SkillGem::PiercingArrow | SkillGem::RainOfArrows => "#5ce07f",
            SkillGem::Fireball => "#ff8c2e",
            SkillGem::ArcLightning => "#ffe066",
            SkillGem::FrostNova => "#66d9ff",
        }
    }

    pub fn base_params(self) -> (f64, f64, f64, f64, f64) {
        // (dmg_mult, mp_cost, cooldown, radius, stagger_mult)
        match self {
            SkillGem::HeavyCleave => (1.25, 0.0, 0.34, 62.0, 1.35),
            SkillGem::GroundSlam => (1.85, 16.0, 1.6, 86.0, 2.2),
            SkillGem::Whirlwind => (0.95, 10.0, 0.48, 66.0, 0.8),
            SkillGem::PiercingArrow => (1.10, 0.0, 0.30, 16.0, 0.8),
            SkillGem::RainOfArrows => (1.65, 18.0, 2.0, 74.0, 1.1),
            SkillGem::Fireball => (1.45, 12.0, 0.52, 42.0, 1.0),
            SkillGem::ArcLightning => (1.35, 16.0, 1.05, 180.0, 0.9),
            SkillGem::FrostNova => (1.20, 15.0, 1.8, 92.0, 1.3),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SupportGem {
    MultiProj,
    Pierce,
    Chain,
    IncAoE,
    FasterAtk,
    CritDmg,
    Ignite,
    Freeze,
    Leech,
    StaggerUp,
}

impl SupportGem {
    pub const ALL: [SupportGem; 10] = [
        SupportGem::MultiProj,
        SupportGem::Pierce,
        SupportGem::Chain,
        SupportGem::IncAoE,
        SupportGem::FasterAtk,
        SupportGem::CritDmg,
        SupportGem::Ignite,
        SupportGem::Freeze,
        SupportGem::Leech,
        SupportGem::StaggerUp,
    ];

    pub fn short(self) -> &'static str {
        match self {
            SupportGem::MultiProj => "多重",
            SupportGem::Pierce => "貫通",
            SupportGem::Chain => "連鎖",
            SupportGem::IncAoE => "広域",
            SupportGem::FasterAtk => "高速",
            SupportGem::CritDmg => "会心",
            SupportGem::Ignite => "炎上",
            SupportGem::Freeze => "氷結",
            SupportGem::Leech => "吸収",
            SupportGem::StaggerUp => "崩し",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            SupportGem::MultiProj => "投射数+2 / 威力-10%",
            SupportGem::Pierce => "貫通+2",
            SupportGem::Chain => "連鎖対象+2",
            SupportGem::IncAoE => "効果範囲+32%",
            SupportGem::FasterAtk => "CD-22% / 消費+10%",
            SupportGem::CritDmg => "会心率+10% 倍率+45%",
            SupportGem::Ignite => "命中時に炎上継続",
            SupportGem::Freeze => "命中時に冷却減速",
            SupportGem::Leech => "命中ごとにHP+3",
            SupportGem::StaggerUp => "スタン蓄積+65%",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            SupportGem::MultiProj | SupportGem::Pierce | SupportGem::FasterAtk => "#5ce07f",
            SupportGem::IncAoE | SupportGem::Leech | SupportGem::StaggerUp => "#f07154",
            SupportGem::Chain | SupportGem::CritDmg | SupportGem::Ignite | SupportGem::Freeze => "#5cb8ff",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillSlot {
    pub skill: SkillGem,
    pub supports: [Option<SupportGem>; 3],
}

#[derive(Debug, Clone)]
pub struct EffectiveSkill {
    pub dmg_mult: f64,
    pub mp_cost: f64,
    pub cooldown: f64,
    pub radius: f64,
    pub stagger_mult: f64,
    pub proj_count: u32,
    pub pierce: u32,
    pub chains: u32,
    pub crit_bonus: f64,
    pub crit_mult_bonus: f64,
    pub ignite: bool,
    pub freeze: bool,
    pub leech_hit: f64,
}

pub fn calc_skill_stats(slot: &SkillSlot) -> EffectiveSkill {
    let (mut dmg_mult, mut mp_cost, mut cooldown, mut radius, mut stagger_mult) =
        slot.skill.base_params();
    let mut proj_count = 1u32;
    let mut pierce = if slot.skill == SkillGem::PiercingArrow { 1 } else { 0 };
    let mut chains = if slot.skill == SkillGem::ArcLightning { 3 } else { 0 };
    let mut crit_bonus = 0.0;
    let mut crit_mult_bonus = 0.0;
    let mut ignite = slot.skill == SkillGem::Fireball;
    let mut freeze = slot.skill == SkillGem::FrostNova;
    let mut leech_hit = 0.0;

    for sup in slot.supports.iter().flatten() {
        match sup {
            SupportGem::MultiProj => {
                proj_count += 2;
                dmg_mult *= 0.90;
                mp_cost *= 1.15;
            }
            SupportGem::Pierce => pierce += 2,
            SupportGem::Chain => chains += 2,
            SupportGem::IncAoE => {
                radius *= 1.32;
                mp_cost *= 1.08;
            }
            SupportGem::FasterAtk => {
                cooldown *= 0.78;
                mp_cost *= 1.10;
            }
            SupportGem::CritDmg => {
                crit_bonus += 0.10;
                crit_mult_bonus += 0.45;
            }
            SupportGem::Ignite => ignite = true,
            SupportGem::Freeze => freeze = true,
            SupportGem::Leech => leech_hit += 3.0,
            SupportGem::StaggerUp => stagger_mult *= 1.65,
        }
    }

    EffectiveSkill {
        dmg_mult,
        mp_cost,
        cooldown: cooldown.max(0.16),
        radius,
        stagger_mult,
        proj_count,
        pierce,
        chains,
        crit_bonus,
        crit_mult_bonus,
        ignite,
        freeze,
        leech_hit,
    }
}

// ---------- 36-Node Compact Passive Skill Tree ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Origin,
    Small,
    Notable,
    Keystone,
}

#[derive(Debug, Clone, Copy)]
pub struct PassiveNode {
    pub id: usize,
    pub name: &'static str,
    pub desc: &'static str,
    pub kind: NodeKind,
    /// Normalized layout coords on 640x400 canvas overlay
    pub x: f64,
    pub y: f64,
    pub color: &'static str,
    pub neighbors: &'static [usize],
    pub atk: f64,
    pub hp: f64,
    pub es: f64,
    pub crit: f64,
    pub crit_mult: f64,
    pub speed: f64,
    pub atk_speed: f64,
    pub leech: f64,
    pub stagger: f64,
    pub rarity: f64,
}

pub const PASSIVE_NODES: [PassiveNode; 36] = [
    // 0: Center Origin
    PassiveNode { id: 0, name: "起点の印", desc: "全能力+少し", kind: NodeKind::Origin, x: 320.0, y: 215.0, color: "#ffdf5c", neighbors: &[1, 13, 25], atk: 2.0, hp: 10.0, es: 10.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },

    // STR Branch (1..=12, Left-Down, Red)
    PassiveNode { id: 1, name: "剛力 I", desc: "ATK+3 HP+12", kind: NodeKind::Small, x: 274.0, y: 238.0, color: "#f07154", neighbors: &[0, 2, 3], atk: 3.0, hp: 12.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 2, name: "鉄壁 I", desc: "HP+22", kind: NodeKind::Small, x: 230.0, y: 262.0, color: "#f07154", neighbors: &[1, 4], atk: 0.0, hp: 22.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 3, name: "重撃 I", desc: "ATK+4 スタン+10%", kind: NodeKind::Small, x: 244.0, y: 205.0, color: "#f07154", neighbors: &[1, 5], atk: 4.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.10, rarity: 0.0 },
    PassiveNode { id: 4, name: "不屈の体躯", desc: "HP+45 吸収+0.8", kind: NodeKind::Notable, x: 186.0, y: 288.0, color: "#f07154", neighbors: &[2, 6, 7], atk: 0.0, hp: 45.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.8, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 5, name: "粉砕の勢い", desc: "ATK+6 スタン+18%", kind: NodeKind::Small, x: 196.0, y: 200.0, color: "#f07154", neighbors: &[3, 8], atk: 6.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.18, rarity: 0.0 },
    PassiveNode { id: 6, name: "鋼の皮膚", desc: "HP+28", kind: NodeKind::Small, x: 142.0, y: 312.0, color: "#f07154", neighbors: &[4, 9], atk: 0.0, hp: 28.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 7, name: "血の渇き", desc: "吸収+1.4", kind: NodeKind::Small, x: 170.0, y: 244.0, color: "#f07154", neighbors: &[4, 10], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 1.4, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 8, name: "巨人の一撃", desc: "ATK+9 スタン+25%", kind: NodeKind::Notable, x: 146.0, y: 185.0, color: "#f07154", neighbors: &[5, 11], atk: 9.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.25, rarity: 0.0 },
    PassiveNode { id: 9, name: "鉄の意志", desc: "HP+80 攻撃+10", kind: NodeKind::Keystone, x: 96.0, y: 328.0, color: "#ff9f43", neighbors: &[6], atk: 10.0, hp: 80.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: -0.04, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 10, name: "血の契約", desc: "吸収+2.8 HP+30", kind: NodeKind::Keystone, x: 120.0, y: 248.0, color: "#ff9f43", neighbors: &[7], atk: 4.0, hp: 30.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 2.8, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 11, name: "戦士の鍛錬", desc: "ATK+5 HP+15", kind: NodeKind::Small, x: 104.0, y: 196.0, color: "#f07154", neighbors: &[8, 12], atk: 5.0, hp: 15.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 12, name: "覇者の剛撃", desc: "ATK+12 会心倍率+25%", kind: NodeKind::Notable, x: 64.0, y: 162.0, color: "#f07154", neighbors: &[11], atk: 12.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.25, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },

    // DEX Branch (13..=24, Right-Down, Green)
    PassiveNode { id: 13, name: "敏捷 I", desc: "速度+5% 攻速+4%", kind: NodeKind::Small, x: 366.0, y: 238.0, color: "#5ce07f", neighbors: &[0, 14, 15], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.05, atk_speed: 0.04, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 14, name: "鋭眼 I", desc: "会心率+4%", kind: NodeKind::Small, x: 410.0, y: 262.0, color: "#5ce07f", neighbors: &[13, 16], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.04, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 15, name: "疾走 I", desc: "移動速度+7%", kind: NodeKind::Small, x: 396.0, y: 205.0, color: "#5ce07f", neighbors: &[13, 17], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.07, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 16, name: "鷹の眼", desc: "会心率+8% 倍率+20%", kind: NodeKind::Notable, x: 454.0, y: 288.0, color: "#5ce07f", neighbors: &[14, 18, 19], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.08, crit_mult: 0.20, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 17, name: "連射の技", desc: "攻速+8%", kind: NodeKind::Small, x: 444.0, y: 200.0, color: "#5ce07f", neighbors: &[15, 20], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.08, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 18, name: "急所狙い", desc: "会心倍率+22%", kind: NodeKind::Small, x: 498.0, y: 312.0, color: "#5ce07f", neighbors: &[16, 21], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.22, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 19, name: "トレハン", desc: "発見率+18%", kind: NodeKind::Small, x: 470.0, y: 244.0, color: "#5ce07f", neighbors: &[16, 22], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.18 },
    PassiveNode { id: 20, name: "風牙の型", desc: "攻速+12% 速度+6%", kind: NodeKind::Notable, x: 494.0, y: 185.0, color: "#5ce07f", neighbors: &[17, 23], atk: 4.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.06, atk_speed: 0.12, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 21, name: "暗殺者の極意", desc: "会心率+12% 倍率+45%", kind: NodeKind::Keystone, x: 544.0, y: 328.0, color: "#7bed9f", neighbors: &[18], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.12, crit_mult: 0.45, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 22, name: "影の歩法", desc: "速度+14% 発見率+25%", kind: NodeKind::Keystone, x: 520.0, y: 248.0, color: "#7bed9f", neighbors: &[19], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.04, crit_mult: 0.0, speed: 0.14, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.25 },
    PassiveNode { id: 23, name: "狩人の勘", desc: "ATK+4 会心率+4%", kind: NodeKind::Small, x: 536.0, y: 196.0, color: "#5ce07f", neighbors: &[20, 24], atk: 4.0, hp: 0.0, es: 0.0, crit: 0.04, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 24, name: "疾風の極", desc: "攻速+15% ATK+6", kind: NodeKind::Notable, x: 576.0, y: 162.0, color: "#5ce07f", neighbors: &[23], atk: 6.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.05, atk_speed: 0.15, leech: 0.0, stagger: 0.0, rarity: 0.0 },

    // INT Branch (25..=35, Up, Blue)
    PassiveNode { id: 25, name: "知性 I", desc: "ES+18 ATK+2", kind: NodeKind::Small, x: 320.0, y: 170.0, color: "#5cb8ff", neighbors: &[0, 26, 27], atk: 2.0, hp: 0.0, es: 18.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 26, name: "魔障壁 I", desc: "ES+26", kind: NodeKind::Small, x: 270.0, y: 142.0, color: "#5cb8ff", neighbors: &[25, 28], atk: 0.0, hp: 0.0, es: 26.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 27, name: "詠唱 I", desc: "ATK+4 攻速+5%", kind: NodeKind::Small, x: 370.0, y: 142.0, color: "#5cb8ff", neighbors: &[25, 29], atk: 4.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.05, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 28, name: "蒼光の盾", desc: "ES+46", kind: NodeKind::Notable, x: 230.0, y: 108.0, color: "#5cb8ff", neighbors: &[26, 30, 31], atk: 0.0, hp: 0.0, es: 46.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 29, name: "星屑の導き", desc: "ATK+6 会心率+4%", kind: NodeKind::Notable, x: 410.0, y: 108.0, color: "#5cb8ff", neighbors: &[27, 32, 33], atk: 6.0, hp: 0.0, es: 0.0, crit: 0.04, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 30, name: "氷結の芯", desc: "ES+24 スタン+12%", kind: NodeKind::Small, x: 184.0, y: 92.0, color: "#5cb8ff", neighbors: &[28, 34], atk: 0.0, hp: 0.0, es: 24.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.12, rarity: 0.0 },
    PassiveNode { id: 31, name: "魔力の泉", desc: "ES+20 吸収+0.8", kind: NodeKind::Small, x: 266.0, y: 78.0, color: "#5cb8ff", neighbors: &[28], atk: 0.0, hp: 0.0, es: 20.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.8, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 32, name: "雷脈 I", desc: "ATK+5 攻速+6%", kind: NodeKind::Small, x: 374.0, y: 78.0, color: "#5cb8ff", neighbors: &[29], atk: 5.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.06, leech: 0.0, stagger: 0.0, rarity: 0.0 },
    PassiveNode { id: 33, name: "探究心", desc: "発見率+20%", kind: NodeKind::Small, x: 456.0, y: 92.0, color: "#5cb8ff", neighbors: &[29, 35], atk: 0.0, hp: 0.0, es: 0.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.0, rarity: 0.20 },
    PassiveNode { id: 34, name: "氷結の心", desc: "ES+85 スタン+25%", kind: NodeKind::Keystone, x: 140.0, y: 70.0, color: "#74b9ff", neighbors: &[30], atk: 4.0, hp: 0.0, es: 85.0, crit: 0.0, crit_mult: 0.0, speed: 0.0, atk_speed: 0.0, leech: 0.0, stagger: 0.25, rarity: 0.0 },
    PassiveNode { id: 35, name: "雷光の連鎖", desc: "ATK+10 攻速+12% 発見+15%", kind: NodeKind::Keystone, x: 500.0, y: 70.0, color: "#74b9ff", neighbors: &[33], atk: 10.0, hp: 0.0, es: 0.0, crit: 0.05, crit_mult: 0.0, speed: 0.0, atk_speed: 0.12, leech: 0.0, stagger: 0.0, rarity: 0.15 },
];

pub fn can_allocate_node(allocated: &[usize], node_id: usize) -> bool {
    if node_id >= PASSIVE_NODES.len() || allocated.contains(&node_id) {
        return false;
    }
    let node = &PASSIVE_NODES[node_id];
    node.neighbors.iter().any(|n| allocated.contains(n))
}
