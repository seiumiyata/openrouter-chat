//! WIZ-98 — Modernized PC-98 First-Person 3D Dungeon RPG inspired by Wizardry.
//! Features:
//! - B1F..B10F (16x16) procedural labyrinths with loops, Doors, Dark Zones, Warps, Spinners
//! - Trapped Chests (Inspect/Disarm with Thief/Ninja bonus, Force Open, Leave)
//! - Multi-enemy group encounters (1-3 foes), Preemptive/Ambush, Poison/Paralysis ailments
//! - 6 battle commands: Attack, Fire AoE (MAHALITO), Lightning (BOLT), Heal, Cure, Run
//! - 7 classic classes with Training Grounds class-change (転職) & stat training
//! - Town hub: Llylgamyn (Training, Boltac's Buy/Identify/Sell, Temple of Cant, Inn)
//! - B1F-B10F story lore monuments, B5F Mid-Boss, B10F Ancient Dragon Final Boss
//! - Persistent JSON auto-save via `localStorage`

use crate::rogue_classic::Rng;
use serde::{Deserialize, Serialize};

pub const MAP_W: usize = 16;
pub const MAP_H: usize = 16;
pub const MAX_FLOOR: u32 = 10;
pub const WIZ_SAVE_KEY: &str = "wiz_98_save_v2";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WizTile {
    Wall,
    Floor,
    Door,
    StairsUp,
    StairsDown,
    Chest,
    Event,
    DarkZone,
    Warp,
    Spinner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dir {
    North,
    East,
    South,
    West,
}

impl Dir {
    pub fn dx_dy(self) -> (i32, i32) {
        match self {
            Dir::North => (0, -1),
            Dir::East => (1, 0),
            Dir::South => (0, 1),
            Dir::West => (-1, 0),
        }
    }

    pub fn left(self) -> Self {
        match self {
            Dir::North => Dir::West,
            Dir::West => Dir::South,
            Dir::South => Dir::East,
            Dir::East => Dir::North,
        }
    }

    pub fn right(self) -> Self {
        match self {
            Dir::North => Dir::East,
            Dir::East => Dir::South,
            Dir::South => Dir::West,
            Dir::West => Dir::North,
        }
    }

    pub fn back(self) -> Self {
        self.left().left()
    }

    pub fn label(self) -> &'static str {
        match self {
            Dir::North => "N",
            Dir::East => "E",
            Dir::South => "S",
            Dir::West => "W",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobClass {
    Fighter,
    Knight,
    Thief,
    Priest,
    Mage,
    Samurai,
    Ninja,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Race {
    #[default]
    Human,
    Elf,
    Dwarf,
    Gnome,
    Hobbit,
}

impl Race {
    pub const ALL: [Race; 5] = [Race::Human, Race::Elf, Race::Dwarf, Race::Gnome, Race::Hobbit];

    pub fn label(self) -> &'static str {
        match self {
            Race::Human => "人間",
            Race::Elf => "エルフ",
            Race::Dwarf => "ドワーフ",
            Race::Gnome => "ノーム",
            Race::Hobbit => "ホビット",
        }
    }

    /// Base stats: [STR, INT, PIE, VIT, AGI, LUC]
    pub fn base_stats(self) -> [u8; 6] {
        match self {
            Race::Human => [8, 8, 5, 8, 8, 9],
            Race::Elf => [7, 10, 10, 6, 9, 6],
            Race::Dwarf => [10, 7, 10, 10, 5, 6],
            Race::Gnome => [7, 7, 10, 8, 10, 7],
            Race::Hobbit => [5, 7, 7, 6, 10, 15],
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&r| r == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let i = Self::ALL.iter().position(|&r| r == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Alignment {
    #[default]
    Good,
    Neutral,
    Evil,
}

impl Alignment {
    pub const ALL: [Alignment; 3] = [Alignment::Good, Alignment::Neutral, Alignment::Evil];

    pub fn label(self) -> &'static str {
        match self {
            Alignment::Good => "善",
            Alignment::Neutral => "中立",
            Alignment::Evil => "悪",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Alignment::Good => Alignment::Neutral,
            Alignment::Neutral => Alignment::Evil,
            Alignment::Evil => Alignment::Good,
        }
    }
}

pub const STAT_NAMES: [&str; 6] = ["STR(力)", "INT(知)", "PIE(信)", "VIT(体)", "AGI(素)", "LUC(運)"];

pub const CREATOR_NAMES: &[&str] = &[
    "カイン", "リサ", "セシル", "ミレイ", "バルド", "フィーナ",
    "レオン", "ノア", "シオン", "ユリア", "ガイア", "エルナ",
    "オルガ", "ジェイド", "クロエ", "ザックス", "アリア", "ルーク",
    "レン", "ヴェラ", "ドラン", "セナ", "ハク", "ティナ",
];

fn default_stats() -> [u8; 6] {
    [10, 9, 9, 10, 10, 9]
}

impl JobClass {
    pub const ALL: [JobClass; 7] = [
        JobClass::Fighter,
        JobClass::Knight,
        JobClass::Thief,
        JobClass::Priest,
        JobClass::Mage,
        JobClass::Samurai,
        JobClass::Ninja,
    ];

    pub fn label(self) -> &'static str {
        match self {
            JobClass::Fighter => "戦士",
            JobClass::Knight => "騎士",
            JobClass::Thief => "盗賊",
            JobClass::Priest => "僧侶",
            JobClass::Mage => "魔術師",
            JobClass::Samurai => "侍",
            JobClass::Ninja => "忍者",
        }
    }

    pub fn next(self) -> Self {
        match self {
            JobClass::Fighter => JobClass::Knight,
            JobClass::Knight => JobClass::Thief,
            JobClass::Thief => JobClass::Priest,
            JobClass::Priest => JobClass::Mage,
            JobClass::Mage => JobClass::Samurai,
            JobClass::Samurai => JobClass::Ninja,
            JobClass::Ninja => JobClass::Fighter,
        }
    }

    pub fn qualifies(self, s: [u8; 6], a: Alignment) -> bool {
        let [str_, int_, pie, vit, agi, luc] = s;
        match self {
            JobClass::Fighter => str_ >= 11,
            JobClass::Mage => int_ >= 11,
            JobClass::Priest => pie >= 11,
            JobClass::Thief => agi >= 11 && a != Alignment::Good,
            JobClass::Knight => str_ >= 12 && pie >= 11 && vit >= 12 && a == Alignment::Good,
            JobClass::Samurai => str_ >= 13 && int_ >= 10 && pie >= 10 && vit >= 11 && agi >= 10 && a != Alignment::Evil,
            JobClass::Ninja => str_ >= 14 && int_ >= 12 && pie >= 11 && vit >= 13 && agi >= 14 && luc >= 12 && a == Alignment::Evil,
        }
    }

    pub fn req_hint(self) -> &'static str {
        match self {
            JobClass::Fighter => "STR11+",
            JobClass::Mage => "INT11+",
            JobClass::Priest => "PIE11+",
            JobClass::Thief => "AGI11+ 中立/悪",
            JobClass::Knight => "S12 P11 V12 善",
            JobClass::Samurai => "S13 I10 P10 V11 A10 非悪",
            JobClass::Ninja => "S14 I12 P11 V13 A14 L12 悪",
        }
    }

    pub fn disarm_bonus(self) -> usize {
        match self {
            JobClass::Ninja => 45,
            JobClass::Thief => 35,
            JobClass::Samurai => 12,
            _ => 8,
        }
    }

    pub fn crit_chance(self) -> usize {
        match self {
            JobClass::Ninja => 32,
            JobClass::Samurai => 24,
            JobClass::Fighter | JobClass::Knight => 12,
            JobClass::Thief => 16,
            _ => 5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyMember {
    pub name: String,
    pub job: JobClass,
    #[serde(default)]
    pub race: Race,
    #[serde(default)]
    pub alignment: Alignment,
    #[serde(default = "default_stats")]
    pub stats: [u8; 6],
    pub lv: u32,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub atk: i32,
    pub poisoned: bool,
    pub paralyzed: bool,
}

impl PartyMember {
    pub fn new(name: &str, job: JobClass, hp: i32, mp: i32, atk: i32) -> Self {
        Self {
            name: name.to_string(),
            job,
            race: Race::Human,
            alignment: Alignment::Good,
            stats: default_stats(),
            lv: 1,
            hp,
            max_hp: hp,
            mp,
            max_mp: mp,
            atk,
            poisoned: false,
            paralyzed: false,
        }
    }

    pub fn from_creator(name: String, race: Race, alignment: Alignment, stats: [u8; 6], job: JobClass) -> Self {
        let [str_, int_, pie, vit, agi, luc] = stats;
        let base_hp = match job {
            JobClass::Fighter | JobClass::Knight => 34,
            JobClass::Samurai | JobClass::Ninja => 30,
            JobClass::Priest => 26,
            JobClass::Thief => 24,
            JobClass::Mage => 20,
        };
        let hp = base_hp + vit as i32 * 2;
        let mp = match job {
            JobClass::Mage => 18 + int_ as i32 * 2,
            JobClass::Priest => 16 + pie as i32 * 2,
            JobClass::Samurai | JobClass::Knight => 8 + int_ as i32,
            JobClass::Ninja => 6 + pie as i32,
            _ => 4 + (pie as i32) / 2,
        };
        let atk = 6 + (str_ as i32) + (agi as i32) / 4 + (luc as i32) / 6;
        Self {
            name,
            job,
            race,
            alignment,
            stats,
            lv: 1,
            hp,
            max_hp: hp,
            mp,
            max_mp: mp,
            atk,
            poisoned: false,
            paralyzed: false,
        }
    }

    pub fn status_tag(&self) -> &'static str {
        if self.hp <= 0 {
            "DEAD"
        } else if self.paralyzed {
            "PAR"
        } else if self.poisoned {
            "PSN"
        } else {
            "OK"
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WizMonsterKind {
    Slime,
    Goblin,
    Skeleton,
    Wraith,
    Mage,
    Dragon,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WizEnemy {
    pub kind: WizMonsterKind,
    pub name: String,
    pub hp: i32,
    pub max_hp: i32,
    pub atk: i32,
    pub exp: u32,
    pub gold: u32,
    pub poison_atk: bool,
    pub paralyze_atk: bool,
    pub is_boss: bool,
    #[serde(default)]
    pub asleep: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WizRarity {
    Common,
    Fine,
    Masterwork,
    Legend,
}

impl WizRarity {
    pub fn label(self) -> &'static str {
        match self {
            WizRarity::Common => "並",
            WizRarity::Fine => "上物",
            WizRarity::Masterwork => "業物",
            WizRarity::Legend => "伝説",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WizSlot {
    Weapon,
    Armor,
    Ring,
}

impl WizSlot {
    pub fn unknown_name(self) -> &'static str {
        match self {
            WizSlot::Weapon => "?の剣",
            WizSlot::Armor => "?の鎧",
            WizSlot::Ring => "?の指輪",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WizItem {
    pub name: String,
    pub slot: WizSlot,
    pub rarity: WizRarity,
    pub atk_bonus: i32,
    pub hp_bonus: i32,
    pub mp_bonus: i32,
    pub identified: bool,
    pub sell_value: u32,
}

impl WizItem {
    pub fn power(&self) -> i32 {
        self.atk_bonus * 3 + self.hp_bonus + self.mp_bonus
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrapKind {
    PoisonNeedle,
    Bomb,
    Teleporter,
    Alarm,
}

impl TrapKind {
    pub fn label(self) -> &'static str {
        match self {
            TrapKind::PoisonNeedle => "毒針",
            TrapKind::Bomb => "爆弾",
            TrapKind::Teleporter => "テレポーター",
            TrapKind::Alarm => "警報装置",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WizView {
    Town,
    Maze,
    Training,
    CreateChar,
    Roster,
    Boltac,
    Temple,
    Inn,
}

#[derive(Debug, Clone)]
pub struct CharCreator {
    pub name_idx: usize,
    pub race: Race,
    pub alignment: Alignment,
    pub base_stats: [u8; 6],
    pub bonus_pool: u8,
    pub bonus_total: u8,
    pub alloc: [u8; 6],
    pub stat_cursor: usize,
    pub job: JobClass,
    pub roll_count: u32,
    pub best_roll: u8,
}

impl Default for CharCreator {
    fn default() -> Self {
        let race = Race::Human;
        Self {
            name_idx: 0,
            race,
            alignment: Alignment::Good,
            base_stats: race.base_stats(),
            bonus_pool: 10,
            bonus_total: 10,
            alloc: [0; 6],
            stat_cursor: 0,
            job: JobClass::Fighter,
            roll_count: 1,
            best_roll: 10,
        }
    }
}

impl CharCreator {
    pub fn current_stats(&self) -> [u8; 6] {
        let mut out = self.base_stats;
        for i in 0..6 {
            out[i] = out[i].saturating_add(self.alloc[i]).min(18);
        }
        out
    }

    pub fn name(&self) -> &'static str {
        CREATOR_NAMES[self.name_idx % CREATOR_NAMES.len()]
    }

    pub fn unlocked_jobs(&self) -> Vec<JobClass> {
        let s = self.current_stats();
        JobClass::ALL
            .iter()
            .copied()
            .filter(|j| j.qualifies(s, self.alignment))
            .collect()
    }

    pub fn ensure_valid_job(&mut self) {
        let ok = self.unlocked_jobs();
        if !ok.is_empty() && !ok.contains(&self.job) {
            self.job = ok[0];
        }
    }

    pub fn preview_member(&self) -> PartyMember {
        PartyMember::from_creator(
            self.name().to_string(),
            self.race,
            self.alignment,
            self.current_stats(),
            self.job,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct WizSaveData {
    floor: u32,
    best_floor: u32,
    tiles: Vec<WizTile>,
    explored: Vec<bool>,
    px: usize,
    py: usize,
    dir: Dir,
    party: Vec<PartyMember>,
    #[serde(default)]
    roster: Vec<PartyMember>,
    exp: u32,
    next_exp: u32,
    gold: u32,
    potions: u32,
    #[serde(default = "default_return_scrolls")]
    return_scrolls: u32,
    weapon_tier: u32,
    armor_tier: u32,
    bag: Vec<WizItem>,
    eq_weapon: Option<WizItem>,
    eq_armor: Option<WizItem>,
    eq_ring: Option<WizItem>,
    lore_seen: Vec<bool>,
    battles_won: u32,
    midboss_defeated: bool,
    boss_defeated: bool,
    #[serde(default)]
    modern_style: bool,
}

fn default_return_scrolls() -> u32 {
    1
}

#[derive(Debug, Clone)]
pub struct Wiz98 {
    pub rng: Rng,
    pub view: WizView,
    pub floor: u32,
    pub best_floor: u32,
    pub tiles: [WizTile; MAP_W * MAP_H],
    pub explored: [bool; MAP_W * MAP_H],
    pub px: usize,
    pub py: usize,
    pub dir: Dir,
    pub party: Vec<PartyMember>,
    pub roster: Vec<PartyMember>,
    pub roster_cursor: usize,
    pub creator: CharCreator,
    pub exp: u32,
    pub next_exp: u32,
    pub gold: u32,
    pub potions: u32,
    pub return_scrolls: u32,
    pub weapon_tier: u32,
    pub armor_tier: u32,
    pub bag: Vec<WizItem>,
    pub eq_weapon: Option<WizItem>,
    pub eq_armor: Option<WizItem>,
    pub eq_ring: Option<WizItem>,
    pub lore_seen: [bool; 10],
    pub battles_won: u32,
    pub enemies: Vec<WizEnemy>,
    pub pending_trap: Option<TrapKind>,
    pub midboss_defeated: bool,
    pub boss_defeated: bool,
    pub steps_since_battle: u32,
    pub game_over: bool,
    pub victory: bool,
    pub modern_style: bool,
    pub logs: Vec<String>,
}

impl Wiz98 {
    pub fn new(seed: u32, best_floor: u32) -> Self {
        let mut g = Self {
            rng: Rng::new(seed),
            view: WizView::Town,
            floor: 1,
            best_floor: best_floor.max(1),
            tiles: [WizTile::Wall; MAP_W * MAP_H],
            explored: [false; MAP_W * MAP_H],
            px: 1,
            py: 1,
            dir: Dir::East,
            party: Vec::new(),
            roster: Vec::new(),
            roster_cursor: 0,
            creator: CharCreator::default(),
            exp: 0,
            next_exp: 45,
            gold: 160,
            potions: 2,
            return_scrolls: 1,
            weapon_tier: 0,
            armor_tier: 0,
            bag: Vec::new(),
            eq_weapon: None,
            eq_armor: None,
            eq_ring: None,
            lore_seen: [false; 10],
            battles_won: 0,
            enemies: Vec::new(),
            pending_trap: None,
            midboss_defeated: false,
            boss_defeated: false,
            steps_since_battle: 0,
            game_over: false,
            victory: false,
            modern_style: false,
            logs: Vec::new(),
        };
        g.generate_floor(1);
        g.log("リルガミンへようこそ！ まずは [2]訓練場 → [N]キャラ作成 で仲間を作ろう！");
        g.log("(すぐに遊びたい場合は訓練場で [P]初期パーティ登録 も選べます / [V]表示切替)");
        g
    }

    pub fn toggle_style(&mut self) {
        self.modern_style = !self.modern_style;
        let label = if self.modern_style { "最新ゲーム風" } else { "PC-98クラシック風" };
        self.log(&format!("表示スタイルを「{label}」に切り替えました。"));
    }

    pub fn to_save_json(&self) -> String {
        let data = WizSaveData {
            floor: self.floor,
            best_floor: self.best_floor,
            tiles: self.tiles.to_vec(),
            explored: self.explored.to_vec(),
            px: self.px,
            py: self.py,
            dir: self.dir,
            party: self.party.clone(),
            roster: self.roster.clone(),
            exp: self.exp,
            next_exp: self.next_exp,
            gold: self.gold,
            potions: self.potions,
            return_scrolls: self.return_scrolls,
            weapon_tier: self.weapon_tier,
            armor_tier: self.armor_tier,
            bag: self.bag.clone(),
            eq_weapon: self.eq_weapon.clone(),
            eq_armor: self.eq_armor.clone(),
            eq_ring: self.eq_ring.clone(),
            lore_seen: self.lore_seen.to_vec(),
            battles_won: self.battles_won,
            midboss_defeated: self.midboss_defeated,
            boss_defeated: self.boss_defeated,
            modern_style: self.modern_style,
        };
        serde_json::to_string(&data).unwrap_or_default()
    }

    pub fn from_save_or_new(raw: &str, seed: u32, best_floor: u32) -> Self {
        if raw.trim().is_empty() {
            return Self::new(seed, best_floor);
        }
        let Ok(d) = serde_json::from_str::<WizSaveData>(raw) else {
            return Self::new(seed, best_floor);
        };
        if d.tiles.len() != MAP_W * MAP_H || d.explored.len() != MAP_W * MAP_H || d.party.len() > 4 {
            return Self::new(seed, best_floor);
        }
        let mut tiles = [WizTile::Wall; MAP_W * MAP_H];
        tiles.copy_from_slice(&d.tiles);
        let mut explored = [false; MAP_W * MAP_H];
        explored.copy_from_slice(&d.explored);
        let mut lore_seen = [false; 10];
        for (i, v) in d.lore_seen.into_iter().take(10).enumerate() {
            lore_seen[i] = v;
        }
        let mut g = Self {
            rng: Rng::new(seed),
            view: WizView::Town,
            floor: d.floor.clamp(1, MAX_FLOOR),
            best_floor: d.best_floor.max(best_floor).max(1),
            tiles,
            explored,
            px: d.px.min(MAP_W - 1),
            py: d.py.min(MAP_H - 1),
            dir: d.dir,
            party: d.party,
            roster: d.roster,
            roster_cursor: 0,
            creator: CharCreator::default(),
            exp: d.exp,
            next_exp: d.next_exp.max(40),
            gold: d.gold,
            potions: d.potions,
            return_scrolls: d.return_scrolls,
            weapon_tier: d.weapon_tier,
            armor_tier: d.armor_tier,
            bag: d.bag,
            eq_weapon: d.eq_weapon,
            eq_armor: d.eq_armor,
            eq_ring: d.eq_ring,
            lore_seen,
            battles_won: d.battles_won,
            enemies: Vec::new(),
            pending_trap: None,
            midboss_defeated: d.midboss_defeated,
            boss_defeated: d.boss_defeated,
            steps_since_battle: 0,
            game_over: false,
            victory: false,
            modern_style: d.modern_style,
            logs: Vec::new(),
        };
        g.log(format!("セーブデータを読み込みました (B{}F / {}G)", g.floor, g.gold));
        g
    }

    pub fn restart(&mut self, seed: u32) {
        let best = self.best_floor.max(self.floor);
        *self = Self::new(seed, best);
    }

    #[inline]
    fn idx(x: usize, y: usize) -> usize {
        y * MAP_W + x
    }

    fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
        if self.logs.len() > 4 {
            let overflow = self.logs.len() - 4;
            self.logs.drain(0..overflow);
        }
    }

    fn tile_at(&self, x: i32, y: i32) -> WizTile {
        if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            return WizTile::Wall;
        }
        self.tiles[Self::idx(x as usize, y as usize)]
    }

    fn is_dark_here(&self) -> bool {
        self.tiles[Self::idx(self.px, self.py)] == WizTile::DarkZone
    }

    fn reveal_around(&mut self) {
        let rad = if self.is_dark_here() { 0 } else { 1 };
        for dy in -rad..=rad {
            for dx in -rad..=rad {
                let nx = self.px as i32 + dx;
                let ny = self.py as i32 + dy;
                if nx >= 0 && ny >= 0 && nx < MAP_W as i32 && ny < MAP_H as i32 {
                    self.explored[Self::idx(nx as usize, ny as usize)] = true;
                }
            }
        }
    }

    pub fn generate_floor(&mut self, floor: u32) {
        self.floor = floor.clamp(1, MAX_FLOOR);
        if self.floor > self.best_floor {
            self.best_floor = self.floor;
        }
        self.tiles = [WizTile::Wall; MAP_W * MAP_H];
        self.explored = [false; MAP_W * MAP_H];
        self.pending_trap = None;

        // Randomized DFS maze carve
        let mut stack = vec![(1usize, 1usize)];
        self.tiles[Self::idx(1, 1)] = WizTile::Floor;
        while let Some(&(cx, cy)) = stack.last() {
            let mut dirs = [(2i32, 0i32), (-2, 0), (0, 2), (0, -2)];
            for i in (1..4).rev() {
                let j = self.rng.range(0, i + 1);
                dirs.swap(i, j);
            }
            let mut carved = false;
            for (dx, dy) in dirs {
                let nx = cx as i32 + dx;
                let ny = cy as i32 + dy;
                if nx >= 1 && ny >= 1 && nx < (MAP_W - 1) as i32 && ny < (MAP_H - 1) as i32 {
                    let (ux, uy) = (nx as usize, ny as usize);
                    if self.tiles[Self::idx(ux, uy)] == WizTile::Wall {
                        self.tiles[Self::idx((cx as i32 + dx / 2) as usize, (cy as i32 + dy / 2) as usize)] = WizTile::Floor;
                        self.tiles[Self::idx(ux, uy)] = WizTile::Floor;
                        stack.push((ux, uy));
                        carved = true;
                        break;
                    }
                }
            }
            if !carved {
                stack.pop();
            }
        }

        // Open extra loops for exploration richness
        for _ in 0..18 {
            let rx = self.rng.range(1, MAP_W - 1);
            let ry = self.rng.range(1, MAP_H - 1);
            self.tiles[Self::idx(rx, ry)] = WizTile::Floor;
        }

        self.px = 1;
        self.py = 1;
        self.dir = Dir::East;
        if self.tile_at(2, 1) == WizTile::Wall && self.tile_at(1, 2) == WizTile::Floor {
            self.dir = Dir::South;
        }

        let mut floors: Vec<(usize, usize)> = (1..MAP_H - 1)
            .flat_map(|y| (1..MAP_W - 1).map(move |x| (x, y)))
            .filter(|&(x, y)| self.tiles[Self::idx(x, y)] == WizTile::Floor && (x + y) >= 5)
            .collect();

        // Entrance / up stairs on every floor (B1F returns to town)
        self.tiles[Self::idx(1, 1)] = WizTile::StairsUp;

        // Stairs down on B1F..B9F
        if floor < MAX_FLOOR
            && let Some(&(sx, sy)) = floors.iter().max_by_key(|&&(x, y)| x + y)
        {
            self.tiles[Self::idx(sx, sy)] = WizTile::StairsDown;
            floors.retain(|&p| p != (sx, sy));
        }

        // Place 3 treasure chests
        for _ in 0..3 {
            if floors.is_empty() { break; }
            let i = self.rng.range(0, floors.len());
            let (cx, cy) = floors.swap_remove(i);
            self.tiles[Self::idx(cx, cy)] = WizTile::Chest;
        }

        // Place 1 story lore monument
        if !floors.is_empty() {
            let i = self.rng.range(0, floors.len());
            let (ex, ey) = floors.swap_remove(i);
            self.tiles[Self::idx(ex, ey)] = WizTile::Event;
        }

        // Classic Wizardry floor gimmicks!
        // Iron Doors (cosmetic passable doors in 3D view)
        for _ in 0..3 {
            if floors.is_empty() { break; }
            let i = self.rng.range(0, floors.len());
            let (dx, dy) = floors.swap_remove(i);
            self.tiles[Self::idx(dx, dy)] = WizTile::Door;
        }
        // Dark Zones (B2F+)
        let dark_n = if floor >= 4 { 3 } else if floor >= 2 { 2 } else { 0 };
        for _ in 0..dark_n {
            if floors.is_empty() { break; }
            let i = self.rng.range(0, floors.len());
            let (dx, dy) = floors.swap_remove(i);
            self.tiles[Self::idx(dx, dy)] = WizTile::DarkZone;
        }
        // Spinner tiles (B2F+)
        if floor >= 2 && !floors.is_empty() {
            let n = if floor >= 5 { 2 } else { 1 };
            for _ in 0..n {
                if floors.is_empty() { break; }
                let i = self.rng.range(0, floors.len());
                let (sx, sy) = floors.swap_remove(i);
                self.tiles[Self::idx(sx, sy)] = WizTile::Spinner;
            }
        }
        // Warp tile (B3F+)
        if floor >= 3 && !floors.is_empty() {
            let i = self.rng.range(0, floors.len());
            let (wx, wy) = floors.swap_remove(i);
            self.tiles[Self::idx(wx, wy)] = WizTile::Warp;
        }

        self.steps_since_battle = 0;
        self.reveal_around();
    }

    pub fn turn_left(&mut self) {
        if !self.enemies.is_empty() || self.pending_trap.is_some() || self.game_over || self.victory {
            return;
        }
        self.dir = self.dir.left();
    }

    pub fn turn_right(&mut self) {
        if !self.enemies.is_empty() || self.pending_trap.is_some() || self.game_over || self.victory {
            return;
        }
        self.dir = self.dir.right();
    }

    pub fn turn_around(&mut self) {
        if !self.enemies.is_empty() || self.pending_trap.is_some() || self.game_over || self.victory {
            return;
        }
        self.dir = self.dir.back();
    }

    fn apply_poison_tick(&mut self) {
        let mut any = false;
        for m in &mut self.party {
            if m.hp > 0 && m.poisoned {
                m.hp = (m.hp - 2).max(1);
                any = true;
            }
        }
        if any {
            self.log("毒が体を蝕む… (解毒か寺院で治療を)");
        }
    }

    pub fn step_forward(&mut self) {
        if !self.enemies.is_empty() || self.pending_trap.is_some() || self.game_over || self.victory {
            return;
        }
        let (dx, dy) = self.dir.dx_dy();
        let nx = self.px as i32 + dx;
        let ny = self.py as i32 + dy;
        let target = self.tile_at(nx, ny);
        if target == WizTile::Wall {
            self.log("壁だ！ 進めない。");
            return;
        }
        self.px = nx as usize;
        self.py = ny as usize;
        self.reveal_around();
        self.steps_since_battle += 1;
        self.apply_poison_tick();

        match target {
            WizTile::Door => {
                self.log("重い鉄扉を押し開けて進んだ。");
            }
            WizTile::DarkZone => {
                self.log("【ダークゾーン】漆黒の闇だ！ 周囲が見えない…");
            }
            WizTile::Spinner => {
                let spins = self.rng.range(1, 4);
                for _ in 0..spins {
                    self.dir = self.dir.right();
                }
                self.log(format!("【回転床】気がつくと {} を向いていた！", self.dir.label()));
            }
            WizTile::Warp => {
                let floors: Vec<(usize, usize)> = (1..MAP_H - 1)
                    .flat_map(|y| (1..MAP_W - 1).map(move |x| (x, y)))
                    .filter(|&(x, y)| self.tiles[Self::idx(x, y)] == WizTile::Floor)
                    .collect();
                if !floors.is_empty() {
                    let pick = floors[self.rng.range(0, floors.len())];
                    self.px = pick.0;
                    self.py = pick.1;
                    self.reveal_around();
                    self.log("【ワープ床】空間が歪み、別の場所へ飛ばされた！");
                }
                return;
            }
            WizTile::Chest => {
                let trap = match self.rng.range(0, 4) {
                    0 => TrapKind::PoisonNeedle,
                    1 => TrapKind::Bomb,
                    2 => TrapKind::Teleporter,
                    _ => TrapKind::Alarm,
                };
                self.pending_trap = Some(trap);
                self.log("宝箱を見つけた！ [1]罠を解除  [2]無理やり開ける  [3]立ち去る");
                return;
            }
            WizTile::Event => {
                self.tiles[Self::idx(self.px, self.py)] = WizTile::Floor;
                let fi = (self.floor.saturating_sub(1) as usize).min(9);
                self.lore_seen[fi] = true;
                match self.floor {
                    1 => { self.gold += 80; self.log("【石碑 B1F】『B5Fに死神、B10Fに黒炎の古竜が眠る』(+80G)"); }
                    2 => { self.gain_exp(50); self.log("【遺言 B2F】『闇と回転床に惑わされるな…』(EXP+50)"); }
                    3 => { self.heal_all_full(); self.log("【祭壇 B3F】聖なる光が満ちる！(HP/MP/状態異常 全回復)"); }
                    4 => { for m in &mut self.party { m.atk += 3; } self.log("【誓いの剣 B4F】先人の魂が宿る (全員 攻撃+3)"); }
                    5 => { self.potions += 1; self.log("【封印の門 B5F】『死神を超えし者よ、深淵へ進め』(秘薬+1)"); }
                    6 => { self.gold += 180; self.log("【財宝の記録 B6F】隠し金貨を発見！ (+180G)"); }
                    7 => { self.gain_exp(120); self.log("【古代書庫 B7F】戦術書を解読！ (EXP+120)"); }
                    8 => { self.heal_all_full(); self.log("【癒やしの泉 B8F】清らかな泉で全回復！"); }
                    9 => { for m in &mut self.party { m.atk += 4; m.max_hp += 15; m.hp = m.max_hp; } self.log("【竜騎士の墓標 B9F】力を受け継いだ！(攻+4/HP+15)"); }
                    _ => { self.potions += 2; self.log("【黒炎の玉座 B10F】『決戦の時だ！』(秘薬+2)"); }
                }
                return;
            }
            WizTile::StairsUp => {
                if self.floor == 1 {
                    self.log("城下町への出口！ [Enter / < / T] で街へ帰還。");
                } else {
                    self.log("上り階段！ [Enter / <] で上の階へ戻る。");
                }
                return;
            }
            WizTile::StairsDown => {
                self.log("下り階段を見つけた！ [Enter / >] で次の階層へ。");
                return;
            }
            _ => {}
        }

        // Fixed boss checks
        if self.floor == 5 && !self.midboss_defeated && (self.px + self.py) >= 16 {
            self.spawn_boss(false);
            return;
        }
        if self.floor == MAX_FLOOR && !self.boss_defeated && (self.px + self.py) >= 16 {
            self.spawn_boss(true);
            return;
        }

        // Random multi-enemy encounter
        if self.steps_since_battle >= 3 && self.rng.range(0, 100) < 28 {
            self.spawn_encounter();
        }
    }

    fn heal_all_full(&mut self) {
        for m in &mut self.party {
            if m.hp > 0 {
                m.hp = m.max_hp;
                m.mp = m.max_mp;
                m.poisoned = false;
                m.paralyzed = false;
            }
        }
    }

    fn open_chest_reward(&mut self) {
        self.tiles[Self::idx(self.px, self.py)] = WizTile::Floor;
        self.pending_trap = None;
        let g = 50 + self.rng.range(0, 80) as u32 + self.floor * 35;
        self.gold += g;
        let drop = self.roll_unidentified_item(false);
        let unk = drop.slot.unknown_name();
        if self.bag.len() < 12 {
            self.bag.push(drop);
            self.log(format!("宝箱開封！ {g}G と「{unk}」を入手！ (商店で鑑定)"));
        } else {
            self.log(format!("宝箱開封！ {g}G を入手 (袋がいっぱい)"));
        }
    }

    fn trigger_trap(&mut self, trap: TrapKind) {
        self.tiles[Self::idx(self.px, self.py)] = WizTile::Floor;
        self.pending_trap = None;
        match trap {
            TrapKind::PoisonNeedle => {
                if let Some(m) = self.party.iter_mut().find(|m| m.hp > 0) {
                    m.poisoned = true;
                    let n = m.name.clone();
                    self.log(format!("罠【{}】発動！ {n} が毒を受けた！", trap.label()));
                }
            }
            TrapKind::Bomb => {
                let dmg = 8 + self.floor as i32 * 3;
                for m in &mut self.party {
                    if m.hp > 0 {
                        m.hp = (m.hp - dmg).max(1);
                    }
                }
                self.log(format!("罠【{}】爆発！ 全員に {dmg} ダメージ！", trap.label()));
            }
            TrapKind::Teleporter => {
                let floors: Vec<(usize, usize)> = (1..MAP_H - 1)
                    .flat_map(|y| (1..MAP_W - 1).map(move |x| (x, y)))
                    .filter(|&(x, y)| self.tiles[Self::idx(x, y)] == WizTile::Floor)
                    .collect();
                if !floors.is_empty() {
                    let p = floors[self.rng.range(0, floors.len())];
                    self.px = p.0;
                    self.py = p.1;
                    self.reveal_around();
                }
                self.log(format!("罠【{}】発動！ 別の部屋へ転移した！", trap.label()));
            }
            TrapKind::Alarm => {
                self.log(format!("罠【{}】発動！ 敵が群がってきた！", trap.label()));
                self.spawn_encounter();
            }
        }
    }

    pub fn chest_disarm(&mut self) {
        let Some(trap) = self.pending_trap else { return };
        let best_bonus = self
            .party
            .iter()
            .filter(|m| m.hp > 0)
            .map(|m| m.job.disarm_bonus() + (m.stats[4] as usize) + (m.stats[5] as usize) / 2)
            .max()
            .unwrap_or(8);
        let chance = (42 + best_bonus).min(95);
        if self.rng.range(0, 100) < chance {
            self.log(format!("【{}】の解除に成功！", trap.label()));
            self.open_chest_reward();
        } else {
            self.trigger_trap(trap);
        }
    }

    pub fn chest_force_open(&mut self) {
        let Some(trap) = self.pending_trap else { return };
        if self.rng.range(0, 100) < 35 {
            self.open_chest_reward();
        } else {
            self.trigger_trap(trap);
        }
    }

    pub fn chest_leave(&mut self) {
        self.pending_trap = None;
        self.log("宝箱に手を出さずに立ち去った。");
    }

    pub fn try_ascend(&mut self) {
        if !self.enemies.is_empty() || self.pending_trap.is_some() || self.game_over || self.victory {
            return;
        }
        if self.tiles[Self::idx(self.px, self.py)] == WizTile::StairsUp {
            if self.floor <= 1 {
                self.view = WizView::Town;
                self.log("迷宮の入口から城下町リルガミンへ帰還し、自動セーブした。");
            } else {
                let pf = self.floor - 1;
                self.generate_floor(pf);
                self.log(format!("B{pf}F へ上がった。"));
            }
        } else {
            self.log("ここには上り階段がない。");
        }
    }

    pub fn try_descend(&mut self) {
        if !self.enemies.is_empty() || self.pending_trap.is_some() || self.game_over || self.victory {
            return;
        }
        match self.tiles[Self::idx(self.px, self.py)] {
            WizTile::StairsDown if self.floor < MAX_FLOOR => {
                let nf = self.floor + 1;
                self.generate_floor(nf);
                self.log(format!("B{nf}F へ降りた！ さらなる強敵が待ち受ける…"));
            }
            WizTile::StairsUp => self.try_ascend(),
            _ => self.log("ここには階段がない。"),
        }
    }

    pub fn camp_rest(&mut self) {
        if !self.enemies.is_empty() || self.pending_trap.is_some() || self.game_over || self.victory {
            return;
        }
        for m in &mut self.party {
            if m.hp > 0 {
                m.hp = (m.hp + m.max_hp / 3).min(m.max_hp);
                m.mp = (m.mp + m.max_mp / 3).min(m.max_mp);
                m.paralyzed = false;
            }
        }
        self.log("小休憩した。生存者の HP/MP が回復！(麻痺も回復)");
    }

    fn spawn_boss(&mut self, final_boss: bool) {
        self.steps_since_battle = 0;
        self.enemies.clear();
        if final_boss {
            self.enemies.push(WizEnemy {
                kind: WizMonsterKind::Dragon,
                name: "黒炎の古竜".to_string(),
                hp: 520,
                max_hp: 520,
                atk: 38,
                exp: 500,
                gold: 1000,
                poison_atk: false,
                paralyze_atk: true,
                is_boss: true,
                asleep: false,
            });
            self.log("★ ラスボス「黒炎の古竜」が現れた！！");
        } else {
            self.enemies.push(WizEnemy {
                kind: WizMonsterKind::Wraith,
                name: "漆黒の死神".to_string(),
                hp: 210,
                max_hp: 210,
                atk: 24,
                exp: 220,
                gold: 400,
                poison_atk: true,
                paralyze_atk: true,
                is_boss: true,
                asleep: false,
            });
            self.log("★ 中ボス「漆黒の死神」が立ち塞がった！");
        }
    }

    pub fn spawn_encounter(&mut self) {
        self.steps_since_battle = 0;
        self.enemies.clear();
        let count = 1 + self.rng.range(0, if self.floor >= 4 { 3 } else { 2 });
        for idx in 0..count {
            let roll = self.rng.range(0, 100);
            let kind = match self.floor {
                1..=2 => if roll < 45 { WizMonsterKind::Slime } else { WizMonsterKind::Goblin },
                3..=4 => if roll < 30 { WizMonsterKind::Goblin } else if roll < 75 { WizMonsterKind::Skeleton } else { WizMonsterKind::Wraith },
                5..=7 => if roll < 35 { WizMonsterKind::Skeleton } else if roll < 70 { WizMonsterKind::Wraith } else { WizMonsterKind::Mage },
                _ => if roll < 30 { WizMonsterKind::Wraith } else if roll < 75 { WizMonsterKind::Mage } else { WizMonsterKind::Skeleton },
            };
            let scale = 1 + (self.floor as i32 - 1) / 2;
            let (base_name, hp, atk, exp, gold, psn, par) = match kind {
                WizMonsterKind::Slime => ("アシッドスライム", 26 * scale, 6 + self.floor as i32 * 2, 16, 20, true, false),
                WizMonsterKind::Goblin => ("コボルド掠奪兵", 34 * scale, 8 + self.floor as i32 * 2, 22, 30, false, false),
                WizMonsterKind::Skeleton => ("骸骨剣士", 48 * scale, 11 + self.floor as i32 * 2, 34, 44, false, false),
                WizMonsterKind::Wraith => ("彷徨うレイス", 56 * scale, 13 + self.floor as i32 * 2, 46, 60, false, true),
                WizMonsterKind::Mage => ("黒衣のリッチ", 66 * scale, 15 + self.floor as i32 * 2, 62, 90, true, true),
                WizMonsterKind::Dragon => ("黒炎の古竜", 520, 38, 500, 1000, false, true),
            };
            let suffix = ['A', 'B', 'C'].get(idx).copied().unwrap_or('?');
            let name = if count > 1 { format!("{base_name}{suffix}") } else { base_name.to_string() };
            self.enemies.push(WizEnemy {
                kind,
                name,
                hp,
                max_hp: hp,
                atk,
                exp,
                gold,
                poison_atk: psn,
                paralyze_atk: par,
                is_boss: false,
                asleep: false,
            });
        }
        let head = self.enemies[0].name.clone();
        self.log(format!("{head} たち ({count}体) が現れた！"));
    }

    fn gain_exp(&mut self, amount: u32) {
        self.exp += amount;
        while self.exp >= self.next_exp {
            self.exp -= self.next_exp;
            self.next_exp = (self.next_exp as f64 * 1.42) as u32;
            for m in &mut self.party {
                m.lv += 1;
                m.max_hp += 11;
                m.hp = m.max_hp;
                if m.max_mp > 0 {
                    m.max_mp += 7;
                    m.mp = m.max_mp;
                }
                m.atk += 3;
            }
            if let Some(lead) = self.party.first() {
                self.log(format!("★ パーティが LV{} に上がった！", lead.lv));
            }
        }
    }

    pub fn party_ac(&self) -> i32 {
        let armor_eq = self.eq_armor.as_ref().map(|i| i.power()).unwrap_or(0);
        let avg_agi: i32 = if self.party.is_empty() {
            0
        } else {
            self.party.iter().map(|m| m.stats[4] as i32).sum::<i32>() / self.party.len() as i32
        };
        (10 - (self.armor_tier as i32 * 2) - armor_eq / 4 - (avg_agi - 8) / 2).max(-6)
    }

    fn enemy_turn(&mut self) {
        self.enemy_turn_with_guard(false);
    }

    fn enemy_turn_with_guard(&mut self, guarding: bool) {
        let ac_reduce = (10 - self.party_ac()).max(0) / 3;
        let mut logs: Vec<String> = Vec::new();
        for i in 0..self.enemies.len() {
            if self.enemies[i].asleep {
                if self.rng.range(0, 100) < 30 {
                    self.enemies[i].asleep = false;
                    let ename = self.enemies[i].name.clone();
                    logs.push(format!("{ename}は目を覚ました！"));
                } else {
                    let ename = self.enemies[i].name.clone();
                    logs.push(format!("{ename}は眠っている…"));
                }
                continue;
            }
            let alive: Vec<usize> = self
                .party
                .iter()
                .enumerate()
                .filter(|(_, m)| m.hp > 0)
                .map(|(idx, _)| idx)
                .collect();
            if alive.is_empty() {
                self.game_over = true;
                break;
            }
            let ti = if self.rng.range(0, 100) < 62 { alive[0] } else { alive[self.rng.range(0, alive.len())] };
            let eatk = self.enemies[i].atk;
            let ename = self.enemies[i].name.clone();
            let psn = self.enemies[i].poison_atk;
            let par = self.enemies[i].paralyze_atk;
            let mut dmg = (eatk + self.rng.range(0, 5) as i32 - 2 - ac_reduce).max(1);
            if guarding {
                dmg = (dmg / 2).max(1);
            }
            let m = &mut self.party[ti];
            m.hp = (m.hp - dmg).max(0);
            let mname = m.name.clone();
            let mut extra = "";
            if m.hp > 0 && psn && self.rng.range(0, 100) < 22 {
                m.poisoned = true;
                extra = " (毒!)";
            } else if m.hp > 0 && par && self.rng.range(0, 100) < 16 {
                m.paralyzed = true;
                extra = " (麻痺!)";
            }
            logs.push(format!("{ename}→{mname} {dmg}ダメ{extra}"));
        }
        if !logs.is_empty() {
            self.log(logs.join(" / "));
        }
        if self.party.iter().all(|m| m.hp <= 0) {
            self.game_over = true;
            self.log("パーティは全滅した… [R] で再挑戦 (またはTで町へ)");
        }
    }

    fn resolve_dead_enemies(&mut self) {
        let mut total_exp = 0u32;
        let mut total_gold = 0u32;
        let mut boss_killed = false;
        let mut final_killed = false;
        let mut names = Vec::new();
        self.enemies.retain(|e| {
            if e.hp <= 0 {
                total_exp += e.exp;
                total_gold += e.gold;
                names.push(e.name.clone());
                if e.is_boss {
                    boss_killed = true;
                    if e.kind == WizMonsterKind::Dragon {
                        final_killed = true;
                    }
                }
                false
            } else {
                true
            }
        });
        if names.is_empty() {
            return;
        }
        self.gold += total_gold;
        if self.enemies.is_empty() {
            self.battles_won += 1;
            self.log(format!("勝利！ EXP+{total_exp} / +{total_gold}G"));
            if (boss_killed || self.rng.range(0, 100) < 38) && self.bag.len() < 12 {
                let drop = self.roll_unidentified_item(boss_killed);
                let unk = drop.slot.unknown_name();
                self.bag.push(drop);
                self.log(format!("戦利品: 「{unk}」を入手！ (ボルタックで鑑定可)"));
            }
        } else {
            self.log(format!("{} を撃破！ (+{total_gold}G)", names.join(", ")));
        }
        self.gain_exp(total_exp);
        if boss_killed && !final_killed {
            self.midboss_defeated = true;
            self.log("★ B5Fの死神を討った！ さらに奥の B10F を目指せ！");
        }
        if final_killed {
            self.boss_defeated = true;
            self.victory = true;
            self.log("★ 黒炎の古竜を討伐！ 迷宮完全制覇！ [R]で再挑戦");
        }
    }

    /// `1`: Physical attack on front enemy (with Samurai/Ninja/Fighter crit bonus).
    pub fn cmd_attack(&mut self) {
        if self.game_over || self.victory || self.enemies.is_empty() { return; }
        let mut total = 0;
        let mut crit_hit = false;
        for m in &self.party {
            if m.hp > 0 && !m.paralyzed {
                let mut swing = m.atk + self.rng.range(0, 5) as i32;
                let crit = m.job.crit_chance() + (m.stats[5] as usize).saturating_sub(8);
                if self.rng.range(0, 100) < crit {
                    swing *= 2;
                    crit_hit = true;
                }
                total += swing;
            }
        }
        if total == 0 {
            self.log("動ける仲間がいない！");
            self.enemy_turn();
            return;
        }
        let target_name = self.enemies[0].name.clone();
        self.enemies[0].hp -= total;
        let tag = if crit_hit { " 【会心!】" } else { "" };
        self.log(format!("総攻撃！ {target_name} に {total} ダメージ{tag}"));
        self.resolve_dead_enemies();
        if !self.enemies.is_empty() {
            self.enemy_turn();
        }
    }

    /// `2`: Fire AoE (MAHALITO) — damages ALL enemies!
    pub fn cmd_fire(&mut self) {
        if self.game_over || self.victory || self.enemies.is_empty() { return; }
        let Some(caster) = self.party.iter_mut().find(|m| m.hp > 0 && !m.paralyzed && m.mp >= 8 && matches!(m.job, JobClass::Mage | JobClass::Samurai | JobClass::Knight)) else {
            self.log("火炎魔法を唱えられる仲間(MP8)がいない！");
            return;
        };
        caster.mp -= 8;
        let dmg = 20 + caster.lv as i32 * 8 + self.rng.range(0, 10) as i32;
        let cname = caster.name.clone();
        for e in &mut self.enemies {
            e.hp -= dmg;
        }
        self.log(format!("{cname}のマハリト！ 敵全体に {dmg} 炎ダメージ！"));
        self.resolve_dead_enemies();
        if !self.enemies.is_empty() {
            self.enemy_turn();
        }
    }

    /// `3`: Lightning Bolt — heavy single-target magic against front enemy / boss.
    pub fn cmd_lightning(&mut self) {
        if self.game_over || self.victory || self.enemies.is_empty() { return; }
        let Some(caster) = self.party.iter_mut().find(|m| m.hp > 0 && !m.paralyzed && m.mp >= 12 && matches!(m.job, JobClass::Mage | JobClass::Priest | JobClass::Samurai)) else {
            self.log("雷撃魔法を唱えられる仲間(MP12)がいない！");
            return;
        };
        caster.mp -= 12;
        let dmg = 38 + caster.lv as i32 * 13 + self.rng.range(0, 14) as i32;
        let cname = caster.name.clone();
        let ename = self.enemies[0].name.clone();
        self.enemies[0].hp -= dmg;
        self.log(format!("{cname}のサンダーボルト！ {ename} に {dmg} ダメージ！"));
        self.resolve_dead_enemies();
        if !self.enemies.is_empty() {
            self.enemy_turn();
        }
    }

    /// `4`: Heal Party (DIOS)
    pub fn cmd_heal(&mut self) {
        if self.game_over || self.victory || self.enemies.is_empty() { return; }
        let Some(ci) = self.party.iter().position(|m| m.hp > 0 && !m.paralyzed && m.mp >= 7 && matches!(m.job, JobClass::Priest | JobClass::Knight)) else {
            self.log("回復魔法を唱えられる仲間(MP7)がいない！");
            return;
        };
        self.party[ci].mp -= 7;
        let heal = 24 + self.party[ci].lv as i32 * 8;
        let cname = self.party[ci].name.clone();
        for m in &mut self.party {
            if m.hp > 0 {
                m.hp = (m.hp + heal).min(m.max_hp);
            }
        }
        self.log(format!("{cname}のディオス！ 生存者のHPが {heal} 回復！"));
        self.enemy_turn();
    }

    /// `5`: Cure Poison/Paralysis (LATUMOFIS)
    pub fn cmd_cure(&mut self) {
        if self.game_over || self.victory || self.enemies.is_empty() { return; }
        let Some(ci) = self.party.iter().position(|m| m.hp > 0 && !m.paralyzed && m.mp >= 5) else {
            self.log("解毒できる仲間(MP5)がいない！");
            return;
        };
        self.party[ci].mp -= 5;
        let cname = self.party[ci].name.clone();
        for m in &mut self.party {
            m.poisoned = false;
            m.paralyzed = false;
        }
        self.log(format!("{cname}のラツモフィス！ 毒・麻痺を浄化した！"));
        self.enemy_turn();
    }

    /// `6`: Flee
    pub fn cmd_run(&mut self) {
        if self.game_over || self.victory || self.enemies.is_empty() { return; }
        if self.enemies.iter().any(|e| e.is_boss) {
            self.log("ボス戦からは逃げられない！");
            self.enemy_turn();
            return;
        }
        if self.rng.range(0, 100) < 62 {
            self.enemies.clear();
            self.log("うまく逃げ切った！");
        } else {
            self.log("逃げられなかった！");
            self.enemy_turn();
        }
    }

    /// `7`: Katino (Sleep group crowd control)
    pub fn cmd_sleep(&mut self) {
        if self.game_over || self.victory || self.enemies.is_empty() { return; }
        let Some(ci) = self.party.iter().position(|m| m.hp > 0 && !m.paralyzed && m.mp >= 6) else {
            self.log("睡眠魔法(MP6)を唱えられる仲間がいない！");
            return;
        };
        self.party[ci].mp -= 6;
        let cname = self.party[ci].name.clone();
        let mut hit = 0usize;
        for e in &mut self.enemies {
            let chance = if e.is_boss { 25 } else { 70 };
            if self.rng.range(0, 100) < chance {
                e.asleep = true;
                hit += 1;
            }
        }
        if hit > 0 {
            self.log(format!("{cname}のカティノ！ 敵 {hit}体を眠らせた！"));
        } else {
            self.log(format!("{cname}のカティノ！ しかし効かなかった！"));
        }
        self.enemy_turn();
    }

    /// `8`: Guard (halve incoming damage this turn & recover 4 MP)
    pub fn cmd_guard(&mut self) {
        if self.game_over || self.victory || self.enemies.is_empty() { return; }
        for m in &mut self.party {
            if m.hp > 0 && !m.paralyzed {
                m.mp = (m.mp + 4).min(m.max_mp);
            }
        }
        self.log("全員で防御の構え！(被ダメ半減・MP+4)");
        self.enemy_turn_with_guard(true);
    }

    /// `Tab`: Cycle target enemy to the front slot
    pub fn cycle_target(&mut self) {
        if self.enemies.len() > 1 {
            self.enemies.rotate_left(1);
            let name = self.enemies[0].name.clone();
            self.log(format!("攻撃対象 → {name}"));
        }
    }

    pub fn use_potion(&mut self) {
        if self.potions == 0 || self.game_over || self.victory {
            self.log("回復の秘薬を持っていない！(ボルタックで購入)");
            return;
        }
        self.potions -= 1;
        self.heal_all_full();
        self.log(format!("回復の秘薬を使用！ 全員全回復 (残:{}個)", self.potions));
        if !self.enemies.is_empty() {
            self.enemy_turn();
        }
    }

    pub fn enter_town(&mut self) {
        if !self.enemies.is_empty() {
            self.log("戦闘中は町へ戻れない！(まず 6 で逃走)");
            return;
        }
        if self.pending_trap.is_some() {
            self.log("宝箱の前にいる！(まず 1-3 で対処)");
            return;
        }
        // Classic Wizardry rule: T only returns when standing at B1F entrance stairs
        if self.floor == 1 && self.tiles[Self::idx(self.px, self.py)] == WizTile::StairsUp {
            self.view = WizView::Town;
            self.log("城下町リルガミンへ帰還し、自動セーブした。");
            return;
        }
        self.log("街へ戻るには B1F の上り階段(<)へ！ ([Q]帰還の巻物 / [L]帰還呪文)");
    }

    pub fn use_return_scroll(&mut self) {
        if !self.enemies.is_empty() {
            self.log("戦闘中は巻物を使えない！(まず 6 で逃走)");
            return;
        }
        if self.pending_trap.is_some() {
            self.log("宝箱の前にいる！(まず 1-3 で対処)");
            return;
        }
        if self.return_scrolls == 0 {
            self.log("帰還の巻物を持っていない！ (ボルタック商店で購入可)");
            return;
        }
        self.return_scrolls -= 1;
        self.view = WizView::Town;
        self.log(format!("帰還の巻物を読み、城下町へ転移した！(残り巻物:{})", self.return_scrolls));
    }

    pub fn cast_loktofeit(&mut self) {
        if !self.enemies.is_empty() {
            self.log("戦闘中はロクトフェイトを唱えられない！(まず 6 で逃走)");
            return;
        }
        if self.pending_trap.is_some() {
            self.log("宝箱の前にいる！(まず 1-3 で対処)");
            return;
        }
        let Some(caster) = self.party.iter_mut().find(|m| m.hp > 0 && m.lv >= 5 && m.mp >= 18) else {
            self.log("ロクトフェイトには Lv5以上 かつ MP18以上 の生存者が必要！");
            return;
        };
        caster.mp -= 18;
        let name = caster.name.clone();
        // 75% success rate, 25% fizzle (MP spent, stays in dungeon)
        if self.rng.range(0, 100) < 75 {
            self.view = WizView::Town;
            self.log(format!("{name}のロクトフェイトが成功！ 城下町へ帰還した！"));
        } else {
            self.log(format!("{name}のロクトフェイトは失敗した… (MP18消費・その場に留まった)"));
        }
    }

    pub fn open_maze(&mut self) {
        if self.party.is_empty() {
            self.log("パーティに誰もいない！ [2]訓練場 → [N]キャラ作成 で仲間を作ろう！");
            return;
        }
        if self.party.iter().all(|m| m.hp <= 0) {
            self.log("全員倒れている！ カント寺院で蘇生してください。");
            return;
        }
        self.game_over = false;
        self.view = WizView::Maze;
        self.log(format!("B{}F の迷宮へ出発！ 帰還: B1F階段[T] / 巻物[Q]:{} / 呪文[L](Lv5+)", self.floor, self.return_scrolls));
    }

    pub fn add_default_party(&mut self) {
        let presets = [
            PartyMember::new("アレックス", JobClass::Fighter, 68, 0, 15),
            PartyMember::new("セシル", JobClass::Knight, 60, 10, 13),
            PartyMember::new("リア", JobClass::Priest, 48, 34, 7),
            PartyMember::new("ノア", JobClass::Mage, 40, 40, 6),
        ];
        let mut added = 0;
        for m in presets {
            if self.party.len() >= 4 { break; }
            self.party.push(m);
            added += 1;
        }
        if added > 0 {
            self.log(format!("初期パーティ候補 {} 人を編成した！(全{}/4人)", added, self.party.len()));
        } else {
            self.log("パーティは既に満員です (4/4人)。");
        }
    }

    pub fn train_member(&mut self, idx: usize) {
        if idx >= self.party.len() { return; }
        let cost = 80;
        if self.gold < cost {
            self.log(format!("訓練には {cost}G 必要だ！"));
            return;
        }
        self.gold -= cost;
        let m = &mut self.party[idx];
        m.max_hp += 12;
        m.hp = m.max_hp;
        m.atk += 3;
        if m.max_mp > 0 { m.max_mp += 6; m.mp = m.max_mp; }
        let n = m.name.clone();
        self.log(format!("訓練完了！ {n} HP+12 / ATK+3 (残:{}G)", self.gold));
    }

    pub fn change_class(&mut self, idx: usize) {
        if idx >= self.party.len() { return; }
        let m = &mut self.party[idx];
        m.job = m.job.next();
        if matches!(m.job, JobClass::Priest | JobClass::Mage | JobClass::Samurai | JobClass::Knight) && m.max_mp < 20 {
            m.max_mp = 24;
            m.mp = m.max_mp;
        }
        let n = m.name.clone();
        let j = m.job.label();
        self.log(format!("転職！ {n} は「{j}」になった！"));
    }

    // --- Character Creator (Wizardry-style + Jackpot Roll Tracker) ---

    pub fn open_creator(&mut self) {
        self.creator = CharCreator::default();
        self.creator_reroll();
        self.view = WizView::CreateChar;
    }

    pub fn creator_reroll(&mut self) {
        let r = self.rng.range(0, 100);
        let bonus = if r < 6 {
            19 + self.rng.range(0, 10) as u8 // Rare Wizardry jackpot 19..=28!
        } else if r < 28 {
            11 + self.rng.range(0, 8) as u8 // Strong roll 11..=18
        } else {
            5 + self.rng.range(0, 6) as u8 // Standard roll 5..=10
        };
        self.creator.alloc = [0; 6];
        self.creator.bonus_pool = bonus;
        self.creator.bonus_total = bonus;
        self.creator.roll_count += 1;
        if bonus > self.creator.best_roll {
            self.creator.best_roll = bonus;
        }
        self.creator.ensure_valid_job();
        if bonus >= 19 {
            self.log(format!("★大当たり！ ボーナスポイント {bonus}pt！！ (Roll #{})", self.creator.roll_count));
        } else {
            self.log(format!("ボーナスロール: {bonus}pt (最高記録: {}pt)", self.creator.best_roll));
        }
    }

    pub fn creator_cycle_race(&mut self, forward: bool) {
        self.creator.race = if forward {
            self.creator.race.next()
        } else {
            self.creator.race.prev()
        };
        self.creator.base_stats = self.creator.race.base_stats();
        // Refund any points exceeding 18
        let mut refunded = 0u8;
        for i in 0..6 {
            let max_add = 18u8.saturating_sub(self.creator.base_stats[i]);
            if self.creator.alloc[i] > max_add {
                refunded += self.creator.alloc[i] - max_add;
                self.creator.alloc[i] = max_add;
            }
        }
        self.creator.bonus_pool += refunded;
        self.creator.ensure_valid_job();
    }

    pub fn creator_cycle_align(&mut self) {
        self.creator.alignment = self.creator.alignment.next();
        self.creator.ensure_valid_job();
    }

    pub fn creator_cycle_name(&mut self, delta: i32) {
        let len = CREATOR_NAMES.len() as i32;
        let next = (self.creator.name_idx as i32 + delta).rem_euclid(len) as usize;
        self.creator.name_idx = next;
    }

    pub fn creator_move_stat(&mut self, delta: i32) {
        let next = (self.creator.stat_cursor as i32 + delta).rem_euclid(6) as usize;
        self.creator.stat_cursor = next;
    }

    pub fn creator_adjust_stat(&mut self, idx: usize, delta: i32) {
        if idx >= 6 { return; }
        self.creator.stat_cursor = idx;
        if delta > 0 {
            let cur = self.creator.base_stats[idx] + self.creator.alloc[idx];
            if self.creator.bonus_pool > 0 && cur < 18 {
                self.creator.alloc[idx] += 1;
                self.creator.bonus_pool -= 1;
            }
        } else if delta < 0 && self.creator.alloc[idx] > 0 {
            self.creator.alloc[idx] -= 1;
            self.creator.bonus_pool += 1;
        }
        self.creator.ensure_valid_job();
    }

    pub fn creator_cycle_job(&mut self) {
        let ok = self.creator.unlocked_jobs();
        if ok.is_empty() { return; }
        let pos = ok.iter().position(|&j| j == self.creator.job).unwrap_or(0);
        self.creator.job = ok[(pos + 1) % ok.len()];
    }

    pub fn creator_finish(&mut self) {
        self.creator.ensure_valid_job();
        let member = self.creator.preview_member();
        let label = format!("{} ({}・{}・{})", member.name, member.race.label(), member.alignment.label(), member.job.label());
        if self.party.len() < 4 {
            self.party.push(member);
            self.view = WizView::Training;
            self.log(format!("冒険者登録完了！ {label} がパーティ枠{}/4に加入した！", self.party.len()));
            return;
        }
        if self.roster.len() >= 12 {
            self.log("ギルド名簿が満杯です (最大12人)。不要なキャラを削除してください。");
            return;
        }
        self.roster.push(member);
        self.roster_cursor = self.roster.len().saturating_sub(1);
        self.view = WizView::Roster;
        self.log(format!("冒険者登録完了！ {label} を名簿に加えた！ [1-4]でパーティ編入"));
    }

    // --- Guild Roster Management ---

    pub fn open_roster(&mut self) {
        if !self.roster.is_empty() {
            self.roster_cursor = self.roster_cursor.min(self.roster.len() - 1);
        } else {
            self.roster_cursor = 0;
        }
        self.view = WizView::Roster;
    }

    pub fn roster_move(&mut self, delta: i32) {
        if self.roster.is_empty() { return; }
        let len = self.roster.len() as i32;
        self.roster_cursor = (self.roster_cursor as i32 + delta).rem_euclid(len) as usize;
    }

    pub fn roster_swap_into_slot(&mut self, slot: usize) {
        if self.roster_cursor >= self.roster.len() { return; }
        if slot >= self.party.len() {
            if self.party.len() < 4 {
                let incoming = self.roster.remove(self.roster_cursor);
                if self.roster_cursor >= self.roster.len() && self.roster_cursor > 0 {
                    self.roster_cursor -= 1;
                }
                let name = incoming.name.clone();
                self.party.push(incoming);
                self.log(format!("編成完了！ {} がパーティ枠{}/4に加入した！", name, self.party.len()));
            }
            return;
        }
        let incoming = self.roster[self.roster_cursor].clone();
        let outgoing = std::mem::replace(&mut self.party[slot], incoming.clone());
        self.roster[self.roster_cursor] = outgoing.clone();
        self.log(format!("編成変更！ 枠{} に {} を編入 ({} は控えへ)", slot + 1, incoming.name, outgoing.name));
    }

    pub fn roster_delete(&mut self) {
        if self.roster_cursor >= self.roster.len() { return; }
        let removed = self.roster.remove(self.roster_cursor);
        if self.roster_cursor >= self.roster.len() && self.roster_cursor > 0 {
            self.roster_cursor -= 1;
        }
        self.log(format!("名簿から {} を除名した。", removed.name));
    }

    pub fn unidentified_count(&self) -> usize {
        self.bag.iter().filter(|it| !it.identified).count()
    }

    pub fn roll_unidentified_item(&mut self, is_boss: bool) -> WizItem {
        let r = self.rng.range(0, 100);
        let rarity = if is_boss {
            if r < 45 { WizRarity::Legend } else { WizRarity::Masterwork }
        } else if r < 8 {
            WizRarity::Legend
        } else if r < 30 {
            WizRarity::Masterwork
        } else if r < 65 {
            WizRarity::Fine
        } else {
            WizRarity::Common
        };
        let slot = match self.rng.range(0, 3) {
            0 => WizSlot::Weapon,
            1 => WizSlot::Armor,
            _ => WizSlot::Ring,
        };
        let mult = match rarity {
            WizRarity::Common => 1,
            WizRarity::Fine => 2,
            WizRarity::Masterwork => 3,
            WizRarity::Legend => 5,
        };
        let tier = self.floor as i32;
        let (name, atk_bonus, hp_bonus, mp_bonus) = match (slot, rarity) {
            (WizSlot::Weapon, WizRarity::Legend) => ("ムラマサブレード", 5 * mult + tier * 2, 0, 0),
            (WizSlot::Weapon, WizRarity::Masterwork) => ("炎のロングソード", 3 * mult + tier * 2, 0, 0),
            (WizSlot::Weapon, WizRarity::Fine) => ("上質な鋼剣", 2 * mult + tier, 0, 0),
            (WizSlot::Weapon, WizRarity::Common) => ("錆びた鉄剣", 2 + tier, 0, 0),
            (WizSlot::Armor, WizRarity::Legend) => ("聖王の聖鎧", 0, 16 * mult + tier * 4, 0),
            (WizSlot::Armor, WizRarity::Masterwork) => ("黒鉄のプレート", 0, 11 * mult + tier * 3, 0),
            (WizSlot::Armor, WizRarity::Fine) => ("上質な鎖鎧", 0, 8 * mult + tier * 2, 0),
            (WizSlot::Armor, WizRarity::Common) => ("古びた革鎧", 0, 6 + tier * 2, 0),
            (WizSlot::Ring, WizRarity::Legend) => ("賢者の星指輪", 4, 15, 22),
            (WizSlot::Ring, WizRarity::Masterwork) => ("紅蓮の指輪", 3, 10, 10),
            (WizSlot::Ring, WizRarity::Fine) => ("銀の守護環", 1, 6, 5),
            (WizSlot::Ring, WizRarity::Common) => ("銅の指輪", 1, 3, 0),
        };
        let sell_value = (30 + (atk_bonus * 8 + hp_bonus * 2 + mp_bonus * 2).max(0) as u32) * self.floor.max(1);
        WizItem {
            name: name.to_string(),
            slot,
            rarity,
            atk_bonus,
            hp_bonus,
            mp_bonus,
            identified: false,
            sell_value,
        }
    }

    pub fn identify_next_item(&mut self) {
        let Some(pos) = self.bag.iter().position(|it| !it.identified) else {
            self.log("ボルタック: 未鑑定の品はない。");
            return;
        };
        if self.gold < 30 {
            self.log("鑑定代が足りない！ (30G 必要)");
            return;
        }
        self.gold -= 30;
        let mut item = self.bag.remove(pos);
        item.identified = true;
        let cur_pow = match item.slot {
            WizSlot::Weapon => self.eq_weapon.as_ref().map(|i| i.power()).unwrap_or(0),
            WizSlot::Armor => self.eq_armor.as_ref().map(|i| i.power()).unwrap_or(0),
            WizSlot::Ring => self.eq_ring.as_ref().map(|i| i.power()).unwrap_or(0),
        };
        if item.power() > cur_pow {
            let (oa, oh, om) = match item.slot {
                WizSlot::Weapon => self.eq_weapon.as_ref().map(|i| (i.atk_bonus, i.hp_bonus, i.mp_bonus)).unwrap_or((0,0,0)),
                WizSlot::Armor => self.eq_armor.as_ref().map(|i| (i.atk_bonus, i.hp_bonus, i.mp_bonus)).unwrap_or((0,0,0)),
                WizSlot::Ring => self.eq_ring.as_ref().map(|i| (i.atk_bonus, i.hp_bonus, i.mp_bonus)).unwrap_or((0,0,0)),
            };
            for m in &mut self.party {
                m.atk = (m.atk + item.atk_bonus - oa).max(1);
                m.max_hp = (m.max_hp + item.hp_bonus - oh).max(10);
                m.hp = m.hp.min(m.max_hp);
                if m.max_mp > 0 { m.max_mp = (m.max_mp + item.mp_bonus - om).max(0); m.mp = m.mp.min(m.max_mp); }
            }
            let rlab = item.rarity.label();
            let iname = item.name.clone();
            let (ab, hb) = (item.atk_bonus, item.hp_bonus);
            match item.slot {
                WizSlot::Weapon => self.eq_weapon = Some(item),
                WizSlot::Armor => self.eq_armor = Some(item),
                WizSlot::Ring => self.eq_ring = Some(item),
            }
            self.log(format!("鑑定！ [{rlab}] {iname} 自動装備 (攻+{ab}/HP+{hb})"));
        } else {
            let rlab = item.rarity.label();
            let iname = item.name.clone();
            let val = item.sell_value;
            self.bag.push(item);
            self.log(format!("鑑定: [{rlab}] {iname} (売値 {val}G)"));
        }
    }

    pub fn sell_bag_extras(&mut self) {
        let mut gained = 0u32;
        let mut sold = 0usize;
        self.bag.retain(|it| {
            if it.identified { gained += it.sell_value; sold += 1; false } else { true }
        });
        if sold == 0 {
            self.log("売却できる鑑定済みの余剰品がない。");
            return;
        }
        self.gold += gained;
        self.log(format!("余剰品 {sold} 点を売却！ +{gained}G"));
    }

    pub fn buy_boltac(&mut self, slot: usize) {
        match slot {
            0 => {
                if self.gold < 120 { self.log("ゴールド不足 (120G)"); return; }
                self.gold -= 120; self.weapon_tier = self.weapon_tier.max(1);
                for m in &mut self.party { m.atk += 4; }
                self.log("ブロードソード購入！ 全員 攻撃+4");
            }
            1 => {
                if self.gold < 280 { self.log("ゴールド不足 (280G)"); return; }
                self.gold -= 280; self.weapon_tier = self.weapon_tier.max(2);
                for m in &mut self.party { m.atk += 8; }
                self.log("ミスリルブレード購入！ 全員 攻撃+8");
            }
            2 => {
                if self.gold < 140 { self.log("ゴールド不足 (140G)"); return; }
                self.gold -= 140; self.armor_tier = self.armor_tier.max(1);
                for m in &mut self.party { m.max_hp += 16; m.hp += 16; }
                self.log("チェインメイル購入！ 全員 HP+16");
            }
            3 => {
                if self.gold < 300 { self.log("ゴールド不足 (300G)"); return; }
                self.gold -= 300; self.armor_tier = self.armor_tier.max(2);
                for m in &mut self.party { m.max_hp += 30; m.hp += 30; }
                self.log("プレートアーマー購入！ 全員 HP+30");
            }
            4 => {
                if self.gold < 60 { self.log("ゴールド不足 (60G)"); return; }
                self.gold -= 60; self.potions += 1;
                self.log(format!("回復の秘薬を購入！ (所持:{}個)", self.potions));
            }
            5 => {
                if self.gold < 120 { self.log("ゴールド不足 (120G)"); return; }
                self.gold -= 120; self.return_scrolls += 1;
                self.log(format!("帰還の巻物を購入！ (所持:{}枚)", self.return_scrolls));
            }
            _ => {}
        }
    }

    pub fn temple_resurrect(&mut self) {
        let dead: Vec<usize> = self.party.iter().enumerate().filter(|(_, m)| m.hp <= 0).map(|(i, _)| i).collect();
        if dead.is_empty() {
            self.log("カント寺院: 蘇生が必要な者はいない。");
            return;
        }
        let cost = 50 * self.party[dead[0]].lv;
        if self.gold < cost && self.party[dead[0]].lv > 1 {
            self.log(format!("お布施が足りない！ ({cost}G)"));
            return;
        }
        if self.gold >= cost { self.gold -= cost; }
        for i in dead {
            let m = &mut self.party[i];
            m.hp = (m.max_hp / 2).max(1);
            m.poisoned = false;
            m.paralyzed = false;
        }
        self.game_over = false;
        self.log("「おお、聖なる光よ！」 倒れた仲間が蘇生した！");
    }

    pub fn temple_cure(&mut self) {
        if self.gold < 30 { self.log("お布施が足りない！ (30G)"); return; }
        self.gold -= 30;
        for m in &mut self.party {
            if m.hp > 0 { m.hp = m.max_hp; m.poisoned = false; m.paralyzed = false; }
        }
        self.log("カント寺院の祈りで HP・状態異常を完治した！");
    }

    pub fn temple_bless(&mut self) {
        if self.gold < 50 { self.log("お布施が足りない！ (50G)"); return; }
        self.gold -= 50;
        for m in &mut self.party {
            if m.hp > 0 { m.atk += 2; m.max_hp += 4; m.hp = m.max_hp; }
        }
        self.log("カント寺院の戦いの祈り！ 生存者 全員 攻+2 / 最大HP+4！");
    }

    pub fn stay_inn(&mut self) {
        self.stay_inn_tier(1);
    }

    pub fn stay_inn_tier(&mut self, tier: u8) {
        match tier {
            0 => {
                // Stable (free, light recovery)
                for m in &mut self.party {
                    if m.hp > 0 {
                        m.hp = (m.hp + m.max_hp / 4).min(m.max_hp);
                        m.mp = (m.mp + m.max_mp / 4).min(m.max_mp);
                    }
                }
                self.log("馬小屋で仮眠した。(無料・HP/MP 25%回復)");
            }
            2 => {
                // Royal Suite (60G, full recovery + cure + small permanent vitality boost)
                if self.gold < 60 { self.log("宿代が足りない！ (60G)"); return; }
                self.gold -= 60;
                for m in &mut self.party {
                    if m.hp > 0 {
                        m.max_hp += 4;
                        m.hp = m.max_hp;
                        m.mp = m.max_mp;
                        m.poisoned = false;
                        m.paralyzed = false;
                    }
                }
                self.log("スイートルーム宿泊！ 全回復・完治・最大HP+4！(60G)");
            }
            _ => {
                if self.gold < 20 { self.log("宿代が足りない！ (20G)"); return; }
                self.gold -= 20;
                self.heal_all_full();
                self.log("相部屋で宿泊！ HP/MP/状態異常 全回復＆自動セーブ！(20G)");
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn draw_party_and_log(&self, ctx: &web_sys::CanvasRenderingContext2d) {
        let modern = self.modern_style;
        ctx.set_fill_style_str(if modern { "#101420" } else { "#080818" });
        ctx.fill_rect(10.0, 282.0, 620.0, 108.0);
        ctx.set_stroke_style_str(if modern { "#c9a45c" } else { "#54ffff" });
        ctx.set_line_width(if modern { 1.5 } else { 1.0 });
        ctx.stroke_rect(10.0, 282.0, 620.0, 108.0);
        if modern {
            ctx.set_stroke_style_str("rgba(201,164,92,0.28)");
            ctx.stroke_rect(13.0, 285.0, 614.0, 102.0);
        }
        for (i, m) in self.party.iter().enumerate() {
            let x = 18.0 + i as f64 * 154.0;
            let st = m.status_tag();
            let col = if st == "DEAD" { "#ff5252" } else if st != "OK" { "#ffaa44" } else if modern { "#7ee787" } else { "#54ff54" };
            ctx.set_font("bold 11px monospace");
            ctx.set_fill_style_str(if modern { "#f4d799" } else { "#ffff54" });
            let _ = ctx.fill_text(&format!("{} ({}L{})", m.name, m.job.label(), m.lv), x, 297.0);
            ctx.set_fill_style_str(col);
            let _ = ctx.fill_text(&format!("{}/{} MP:{}/{} [{}]", m.hp, m.max_hp, m.mp, m.max_mp, st), x, 311.0);
            if modern {
                let bw = 138.0;
                let hp_f = (m.hp.max(0) as f64 / m.max_hp.max(1) as f64).clamp(0.0, 1.0);
                let mp_f = (m.mp.max(0) as f64 / m.max_mp.max(1) as f64).clamp(0.0, 1.0);
                ctx.set_fill_style_str("rgba(0,0,0,0.65)");
                ctx.fill_rect(x, 314.0, bw * 0.62, 3.5);
                ctx.fill_rect(x + bw * 0.66, 314.0, bw * 0.34, 3.5);
                ctx.set_fill_style_str(if hp_f < 0.3 { "#ff5252" } else { "#4cd16d" });
                ctx.fill_rect(x, 314.0, bw * 0.62 * hp_f, 3.5);
                ctx.set_fill_style_str("#56b6f5");
                ctx.fill_rect(x + bw * 0.66, 314.0, bw * 0.34 * mp_f, 3.5);
            }
        }
        ctx.set_stroke_style_str(if modern { "rgba(201,164,92,0.35)" } else { "#2a3b8c" });
        ctx.begin_path();
        ctx.move_to(18.0, 321.0);
        ctx.line_to(622.0, 321.0);
        ctx.stroke();
        ctx.set_font("11px monospace");
        for (i, line) in self.logs.iter().enumerate() {
            let y = 336.0 + i as f64 * 14.0;
            ctx.set_fill_style_str(if i + 1 == self.logs.len() { "#ffffff" } else { "#9c9cb0" });
            let _ = ctx.fill_text(line, 18.0, y);
        }
        ctx.set_line_width(1.0);
    }

    #[cfg(target_arch = "wasm32")]
    fn draw_town_ui(&self, ctx: &web_sys::CanvasRenderingContext2d) {
        let modern = self.modern_style;
        ctx.set_fill_style_str(if modern { "#090b12" } else { "#040410" });
        ctx.fill_rect(0.0, 0.0, 640.0, 400.0);
        ctx.set_stroke_style_str(if modern { "#c9a45c" } else { "#54ffff" });
        ctx.set_line_width(if modern { 1.5 } else { 1.0 });
        ctx.stroke_rect(10.0, 10.0, 620.0, 264.0);
        ctx.set_fill_style_str(if modern { "#121624" } else { "#08081c" });
        ctx.fill_rect(11.0, 11.0, 618.0, 262.0);
        if modern {
            ctx.set_stroke_style_str("rgba(201,164,92,0.28)");
            ctx.stroke_rect(14.0, 14.0, 612.0, 256.0);
        }
        // Style mode badge (top-right inside town frame)
        ctx.set_font("bold 10px monospace");
        ctx.set_fill_style_str(if modern { "#f4d799" } else { "#54ffff" });
        let _ = ctx.fill_text(
            if modern { "[V] 最新ゲーム風" } else { "[V] PC-98風" },
            516.0,
            26.0,
        );
        ctx.set_line_width(1.0);

        if self.view == WizView::CreateChar {
            self.draw_creator_ui(ctx);
            self.draw_party_and_log(ctx);
            return;
        }
        if self.view == WizView::Roster {
            self.draw_roster_ui(ctx);
            self.draw_party_and_log(ctx);
            return;
        }

        let lore_cnt = self.lore_seen.iter().filter(|&&b| b).count();
        let (title, lines): (&str, Vec<String>) = match self.view {
            WizView::Town => (
                "リルガミン城下町 — EDGE OF TOWN [自動セーブ対応]",
                vec![
                    format!("所持金: {}G  秘薬: {}  未鑑定: {}  伝承: {}/10  最深: B{}F", self.gold, self.potions, self.unidentified_count(), lore_cnt, self.best_floor),
                    "".into(),
                    "[1] 迷宮へ出発 (MAZE)         — B1F〜B10F 3D探索・罠・ギミック".into(),
                    "[2] 訓練場 (TRAINING)         — キャラ作成 / 名簿 / 鍛錬 / 転職".into(),
                    "[3] ボルタック商店 (BOLTAC'S) — 武具・秘薬・巻物・鑑定・売却".into(),
                    "[4] カント寺院 (TEMPLE)       — 蘇生・解毒/麻痺治療".into(),
                    "[5] 冒険者の宿 (INN)          — 20Gで全回復＆セーブ".into(),
                ],
            ),
            WizView::Training => {
                let mut lines = vec![
                    format!("所持金: {}G  パーティ: {}/4人  名簿: {}/12人  ([P]初期パーティ一括登録)", self.gold, self.party.len(), self.roster.len()),
                    "[N] 新規キャラ作成 (5種族 / 3性格 / ボーナス抽選 / 7職業条件)".into(),
                    format!("[M] ギルド名簿・編成入替 (控え {}人 → 枠1〜4と入替)", self.roster.len()),
                ];
                let job_keys = ["Q", "W", "E", "R"];
                for i in 0..4 {
                    if let Some(m) = self.party.get(i) {
                        let stat = if i < 2 { format!("ATK:{}", m.atk) } else { format!("MP:{}", m.max_mp) };
                        lines.push(format!(
                            "[{}]鍛錬 / [{}]転職  {} ({}・{}・{}) LV{} HP:{}/{} {}",
                            i + 1, job_keys[i], m.name, m.race.label(), m.alignment.label(), m.job.label(), m.lv, m.hp, m.max_hp, stat
                        ));
                    } else {
                        lines.push(format!("[{}] (空き枠 — [N]キャラ作成 で加入 / [P]初期編成)", i + 1));
                    }
                }
                ("ギルガメッシュの訓練場 — TRAINING / CREATOR / ROSTER", lines)
            }
            WizView::Boltac => {
                let w = self.eq_weapon.as_ref().map(|i| format!("{} (+{})", i.name, i.power())).unwrap_or_else(|| "なし".into());
                let a = self.eq_armor.as_ref().map(|i| format!("{} (+{})", i.name, i.power())).unwrap_or_else(|| "なし".into());
                let r = self.eq_ring.as_ref().map(|i| format!("{} (+{})", i.name, i.power())).unwrap_or_else(|| "なし".into());
                (
                    "ボルタック商店 — BOLTAC'S TRADING POST",
                    vec![
                        format!("AC:{} 金:{}G 秘薬:{} 巻物:{} | 装備: 武器[{w}] 防具[{a}] 指[{r}]", self.party_ac(), self.gold, self.potions, self.return_scrolls),
                        "[1] ブロードソード (攻+4) 120G  |  [2] ミスリル (攻+8) 280G".into(),
                        "[3] チェインメイル (HP+16)140G  |  [4] プレート (HP+30)300G".into(),
                        "[5] 回復の秘薬 (P:全回復)  60G  |  [8] 帰還の巻物 (Q)  120G".into(),
                        format!("[6] 未鑑定品を鑑定 (残{}個・30G・強ければ自動装備)", self.unidentified_count()),
                        format!("[7] 鑑定済の余剰品を売却 ({}個)   [ESC/0] 戻る", self.bag.iter().filter(|i| i.identified).count()),
                    ],
                )
            }
            WizView::Temple => (
                "カント寺院 — TEMPLE OF CANT",
                vec![
                    format!("所持金: {}G   現在AC: {}", self.gold, self.party_ac()),
                    "「迷いし魂に、聖なる導きを…」".into(),
                    "".into(),
                    "[1] 蘇生の祈り   (倒れた仲間を復活)        — 50G×LV".into(),
                    "[2] 癒やしの祈り (HP/毒/麻痺 完治)         — 30G".into(),
                    "[3] 戦いの祈り   (生存者 攻+2 / 最大HP+4)  — 50G".into(),
                    "[ESC / 0] 城下町へ戻る".into(),
                ],
            ),
            WizView::Inn => (
                "冒険者の宿 — ADVENTURER'S INN",
                vec![
                    format!("所持金: {}G", self.gold),
                    "「旅の疲れを癒やしていきなされ。」".into(),
                    "".into(),
                    "[1] 馬小屋     (無料 — HP/MP 25%回復)".into(),
                    "[2] 相部屋     (20G  — HP/MP/状態異常 全回復)".into(),
                    "[3] スイート   (60G  — 全回復・完治・最大HP+4)".into(),
                    "[ESC / 0] 城下町へ戻る".into(),
                ],
            ),
            WizView::Maze | WizView::CreateChar | WizView::Roster => unreachable!(),
        };

        ctx.set_font("bold 15px monospace");
        ctx.set_fill_style_str("#ffd84d");
        let _ = ctx.fill_text(title, 26.0, 42.0);
        ctx.set_stroke_style_str("#4f6dff");
        ctx.begin_path();
        ctx.move_to(24.0, 54.0);
        ctx.line_to(616.0, 54.0);
        ctx.stroke();

        ctx.set_font("12px monospace");
        for (i, line) in lines.iter().enumerate() {
            let col = if line.starts_with('[') { "#54ff54" } else { "#f0e6d2" };
            ctx.set_fill_style_str(col);
            let _ = ctx.fill_text(line, 32.0, 86.0 + i as f64 * 24.0);
        }
        self.draw_party_and_log(ctx);
    }

    #[cfg(target_arch = "wasm32")]
    fn draw_creator_ui(&self, ctx: &web_sys::CanvasRenderingContext2d) {
        let c = &self.creator;
        let cur = c.current_stats();
        let preview = c.preview_member();
        let unlocked = c.unlocked_jobs();

        // Title bar
        ctx.set_font("bold 14px monospace");
        ctx.set_fill_style_str("#ffff54");
        let _ = ctx.fill_text("冒険者ギルド — 新規キャラクター作成", 24.0, 32.0);
        ctx.set_font("bold 12px monospace");
        ctx.set_fill_style_str(if c.bonus_total >= 19 { "#ffdc3c" } else { "#54ffff" });
        let jackpot = if c.bonus_total >= 19 { " ★JACKPOT! " } else { "" };
        let _ = ctx.fill_text(
            &format!("ROLL #{} / BEST:{}pt{}", c.roll_count, c.best_roll, jackpot),
            365.0,
            32.0,
        );

        ctx.set_stroke_style_str("#2a3b8c");
        ctx.begin_path();
        ctx.move_to(22.0, 42.0);
        ctx.line_to(618.0, 42.0);
        ctx.stroke();

        // Left column: Identity + Bonus + 6 Stats with bars
        ctx.set_font("bold 12px monospace");
        ctx.set_fill_style_str("#ffffff");
        let _ = ctx.fill_text(&format!("名前 [N/P]: {}", c.name()), 24.0, 62.0);
        ctx.set_fill_style_str("#54ffff");
        let _ = ctx.fill_text(&format!("種族 [G]: {}", c.race.label()), 24.0, 80.0);
        let align_col = match c.alignment {
            Alignment::Good => "#54ff54",
            Alignment::Neutral => "#ffff54",
            Alignment::Evil => "#ff6b6b",
        };
        ctx.set_fill_style_str(align_col);
        let _ = ctx.fill_text(&format!("性格 [L]: {}", c.alignment.label()), 180.0, 80.0);

        // Bonus Pool Banner
        ctx.set_fill_style_str(if c.bonus_total >= 19 {
            "rgba(255,216,77,0.22)"
        } else {
            "rgba(84,255,255,0.12)"
        });
        ctx.fill_rect(22.0, 90.0, 290.0, 22.0);
        ctx.set_stroke_style_str(if c.bonus_total >= 19 { "#ffd84d" } else { "#4f6dff" });
        ctx.stroke_rect(22.0, 90.0, 290.0, 22.0);
        ctx.set_fill_style_str(if c.bonus_pool > 0 { "#ffd84d" } else { "#54ff54" });
        let _ = ctx.fill_text(
            &format!("ボーナス残: {:2} / {:2} pt   [R]振り直し", c.bonus_pool, c.bonus_total),
            30.0,
            105.0,
        );

        // 6 Stats
        for i in 0..6 {
            let y = 132.0 + i as f64 * 20.0;
            let sel = i == c.stat_cursor;
            if sel {
                ctx.set_fill_style_str("rgba(84,255,255,0.16)");
                ctx.fill_rect(22.0, y - 13.0, 290.0, 17.0);
            }
            ctx.set_font("bold 11px monospace");
            ctx.set_fill_style_str(if sel { "#ffff54" } else { "#e0e0f0" });
            let mark = if sel { ">" } else { " " };
            let _ = ctx.fill_text(&format!("{mark}[{}] {} {:2}", i + 1, STAT_NAMES[i], cur[i]), 26.0, y);

            // Stat bar (max 18)
            let bx = 160.0;
            let bw = 112.0;
            ctx.set_fill_style_str("#1a1f36");
            ctx.fill_rect(bx, y - 9.0, bw, 8.0);
            let base_w = (c.base_stats[i] as f64 / 18.0) * bw;
            let add_w = (c.alloc[i] as f64 / 18.0) * bw;
            ctx.set_fill_style_str("#4f6dff");
            ctx.fill_rect(bx, y - 9.0, base_w, 8.0);
            if add_w > 0.0 {
                ctx.set_fill_style_str("#54ff54");
                ctx.fill_rect(bx + base_w, y - 9.0, add_w, 8.0);
            }
            if c.alloc[i] > 0 {
                ctx.set_fill_style_str("#54ff54");
                let _ = ctx.fill_text(&format!("+{}", c.alloc[i]), bx + bw + 6.0, y);
            }
        }

        // Right column: Live 7-Job Qualification Matrix
        ctx.set_stroke_style_str("#2a3b8c");
        ctx.begin_path();
        ctx.move_to(326.0, 48.0);
        ctx.line_to(326.0, 244.0);
        ctx.stroke();

        ctx.set_font("bold 12px monospace");
        ctx.set_fill_style_str("#ffff54");
        let _ = ctx.fill_text("転職可能職業 [Tab/Qで選択]", 340.0, 62.0);
        for (i, &job) in JobClass::ALL.iter().enumerate() {
            let y = 84.0 + i as f64 * 18.0;
            let ok = unlocked.contains(&job);
            let picked = c.job == job && ok;
            if picked {
                ctx.set_fill_style_str("rgba(84,255,84,0.18)");
                ctx.fill_rect(336.0, y - 12.0, 282.0, 16.0);
            }
            ctx.set_font("bold 11px monospace");
            ctx.set_fill_style_str(if picked { "#ffff54" } else if ok { "#54ff54" } else { "#6e6e88" });
            let tag = if picked { "▶" } else if ok { "●" } else { "・" };
            let _ = ctx.fill_text(&format!("{tag} {:<4}", job.label()), 342.0, y);
            ctx.set_font("10px monospace");
            ctx.set_fill_style_str(if ok { "#aaffaa" } else { "#5f5f78" });
            let _ = ctx.fill_text(job.req_hint(), 406.0, y);
        }

        // Live Stat Preview box
        ctx.set_fill_style_str("#0f142c");
        ctx.fill_rect(336.0, 212.0, 282.0, 32.0);
        ctx.set_stroke_style_str("#4f6dff");
        ctx.stroke_rect(336.0, 212.0, 282.0, 32.0);
        ctx.set_font("bold 11px monospace");
        ctx.set_fill_style_str("#ffffff");
        let disarm = (42 + preview.job.disarm_bonus() + preview.stats[4] as usize + preview.stats[5] as usize / 2).min(95);
        let crit = preview.job.crit_chance() + (preview.stats[5] as usize).saturating_sub(8);
        let _ = ctx.fill_text(
            &format!("{}  HP:{} MP:{} ATK:{} 罠:{}% 会心:{}%", preview.job.label(), preview.max_hp, preview.max_mp, preview.atk, disarm, crit),
            344.0,
            232.0,
        );

        // Key legend footer
        ctx.set_font("11px monospace");
        ctx.set_fill_style_str("#54ffff");
        let _ = ctx.fill_text(
            "↑↓:能力 ←→/1-6:振分 R:振直 G:種族 L:性格 N/P:名前 Tab/Q:職業 [Enter/C]登録 [ESC]戻る",
            22.0,
            262.0,
        );
    }

    #[cfg(target_arch = "wasm32")]
    fn draw_roster_ui(&self, ctx: &web_sys::CanvasRenderingContext2d) {
        ctx.set_font("bold 14px monospace");
        ctx.set_fill_style_str("#ffff54");
        let _ = ctx.fill_text(
            &format!("ギルド名簿・パーティ編成 ({}/12人)", self.roster.len()),
            24.0,
            32.0,
        );
        ctx.set_stroke_style_str("#2a3b8c");
        ctx.begin_path();
        ctx.move_to(22.0, 42.0);
        ctx.line_to(618.0, 42.0);
        ctx.stroke();

        if self.roster.is_empty() {
            ctx.set_font("13px monospace");
            ctx.set_fill_style_str("#b0b0c8");
            let _ = ctx.fill_text("控えの冒険者はまだいません。", 36.0, 108.0);
            ctx.set_fill_style_str("#54ff54");
            let _ = ctx.fill_text("[N] キーで新しいキャラクターを作成できます！", 36.0, 138.0);
        } else {
            let start = self.roster_cursor.saturating_sub(7);
            for (idx, m) in self.roster.iter().enumerate().skip(start).take(9) {
                let row = idx - start;
                let y = 66.0 + row as f64 * 20.0;
                let sel = idx == self.roster_cursor;
                if sel {
                    ctx.set_fill_style_str("rgba(84,255,255,0.18)");
                    ctx.fill_rect(22.0, y - 14.0, 596.0, 18.0);
                }
                ctx.set_font("bold 11px monospace");
                ctx.set_fill_style_str(if sel { "#ffff54" } else { "#54ff54" });
                let mark = if sel { ">" } else { " " };
                let _ = ctx.fill_text(
                    &format!(
                        "{mark} {:<6} ({}/{}/{}) LV{} HP:{} MP:{} ATK:{} S{} I{} P{} V{} A{} L{}",
                        m.name,
                        m.race.label(),
                        m.alignment.label(),
                        m.job.label(),
                        m.lv,
                        m.max_hp,
                        m.max_mp,
                        m.atk,
                        m.stats[0], m.stats[1], m.stats[2], m.stats[3], m.stats[4], m.stats[5]
                    ),
                    26.0,
                    y,
                );
            }
        }

        ctx.set_font("11px monospace");
        ctx.set_fill_style_str("#54ffff");
        let _ = ctx.fill_text(
            "↑↓/WS:選択  [1-4]:パーティ枠1〜4と入替  [N]:新規作成  [X]:除名  [ESC]:訓練場へ戻る",
            22.0,
            262.0,
        );
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw(&self, ctx: &web_sys::CanvasRenderingContext2d, sprites: &crate::sprites::SpriteBank) {
        if self.view != WizView::Maze {
            self.draw_town_ui(ctx);
            return;
        }
        let modern = self.modern_style;
        ctx.set_fill_style_str(if modern { "#090b12" } else { "#04040a" });
        ctx.fill_rect(0.0, 0.0, 640.0, 400.0);

        let vx = 10.0;
        let vy = 10.0;
        let vw = 400.0;
        let vh = 264.0;
        ctx.save();
        ctx.begin_path();
        ctx.rect(vx, vy, vw, vh);
        ctx.clip();

        if self.is_dark_here() && self.enemies.is_empty() {
            ctx.set_fill_style_str("#020204");
            ctx.fill_rect(vx, vy, vw, vh);
            ctx.set_font("bold 15px monospace");
            ctx.set_fill_style_str("#666688");
            let _ = ctx.fill_text("DARK ZONE — 漆黒の闇", vx + 114.0, vy + 132.0);
        } else {
            let (ceil_col, floor_col, wall_colors, side_colors, edge_col) = if self.floor >= 10 {
                ("#1a0709", "#240c0c", ["#6b1c1c", "#4f1414", "#380d0d", "#240808"], ["#521515", "#3b0e0e", "#280909", "#1a0606"], if modern { "#c9685c" } else { "#ff5c5c" })
            } else if self.floor >= 7 {
                ("#0d0818", "#161022", ["#3f246b", "#2f1a52", "#22123c", "#160b28"], ["#301b52", "#23133d", "#180d2a", "#10081c"], if modern { "#9e7cc9" } else { "#a86bff" })
            } else if self.floor >= 4 {
                ("#071412", "#0f1c18", ["#1c5a4f", "#14423b", "#0e2f2a", "#081e1b"], ["#15453c", "#0f332c", "#0a241f", "#061714"], if modern { "#4ca896" } else { "#42d9b8" })
            } else {
                ("#0b0c18", "#141219", ["#25337a", "#1c265e", "#141b44", "#0d122e"], ["#1b255c", "#141c46", "#0e1432", "#090d20"], if modern { "#7388b8" } else { "#5e84ff" })
            };
            if modern {
                // Atmospheric depth-graded ceiling & floor fading toward the horizon
                let cg = ctx.create_linear_gradient(0.0, vy, 0.0, vy + vh * 0.5);
                let _ = cg.add_color_stop(0.0, ceil_col);
                let _ = cg.add_color_stop(1.0, "#05060b");
                ctx.set_fill_style_canvas_gradient(&cg);
                ctx.fill_rect(vx, vy, vw, vh * 0.5);

                let fg = ctx.create_linear_gradient(0.0, vy + vh * 0.5, 0.0, vy + vh);
                let _ = fg.add_color_stop(0.0, "#05060b");
                let _ = fg.add_color_stop(1.0, floor_col);
                ctx.set_fill_style_canvas_gradient(&fg);
                ctx.fill_rect(vx, vy + vh * 0.5, vw, vh * 0.5);

                // Subtle warm torchlight center bounce
                let rg = ctx.create_radial_gradient(
                    vx + vw * 0.5, vy + vh * 0.54, 10.0,
                    vx + vw * 0.5, vy + vh * 0.54, 210.0,
                );
                if let Ok(g) = rg {
                    let _ = g.add_color_stop(0.0, "rgba(255,205,130,0.12)");
                    let _ = g.add_color_stop(1.0, "rgba(0,0,0,0.0)");
                    ctx.set_fill_style_canvas_gradient(&g);
                    ctx.fill_rect(vx, vy, vw, vh);
                }
            } else {
                ctx.set_fill_style_str(ceil_col);
                ctx.fill_rect(vx, vy, vw, vh * 0.5);
                ctx.set_fill_style_str(floor_col);
                ctx.fill_rect(vx, vy + vh * 0.5, vw, vh * 0.5);
            }

            let rects = [
                (vx, vy, vw, vh),
                (vx + 56.0, vy + 36.0, vw - 112.0, vh - 72.0),
                (vx + 106.0, vy + 68.0, vw - 212.0, vh - 136.0),
                (vx + 144.0, vy + 94.0, vw - 288.0, vh - 188.0),
                (vx + 168.0, vy + 110.0, vw - 336.0, vh - 220.0),
            ];

            let (fdx, fdy) = self.dir.dx_dy();
            let (ldx, ldy) = self.dir.left().dx_dy();
            let (rdx, rdy) = self.dir.right().dx_dy();

            for d in (0..4).rev() {
                let cx = self.px as i32 + fdx * d as i32;
                let cy = self.py as i32 + fdy * d as i32;
                let (ox, oy, ow, oh) = rects[d];
                let (ix, iy, iw, ih) = rects[d + 1];

                ctx.set_stroke_style_str(if modern { "rgba(255,225,175,0.12)" } else { "#2a2c40" });
                ctx.begin_path();
                ctx.move_to(ox, oy + oh);
                ctx.line_to(ix, iy + ih);
                ctx.move_to(ox + ow, oy + oh);
                ctx.line_to(ix + iw, iy + ih);
                ctx.stroke();

                if self.tile_at(cx + ldx, cy + ldy) == WizTile::Wall {
                    ctx.set_fill_style_str(side_colors[d]);
                    ctx.begin_path();
                    ctx.move_to(ox, oy);
                    ctx.line_to(ix, iy);
                    ctx.line_to(ix, iy + ih);
                    ctx.line_to(ox, oy + oh);
                    ctx.close_path();
                    ctx.fill();
                    if modern {
                        let sg = ctx.create_linear_gradient(ox, 0.0, ix, 0.0);
                        let _ = sg.add_color_stop(0.0, "rgba(255,220,170,0.09)");
                        let _ = sg.add_color_stop(1.0, "rgba(0,0,0,0.52)");
                        ctx.set_fill_style_canvas_gradient(&sg);
                        ctx.fill();
                        ctx.set_stroke_style_str("rgba(0,0,0,0.45)");
                        ctx.stroke();
                    } else {
                        ctx.set_stroke_style_str(edge_col);
                        ctx.stroke();
                    }
                }
                if self.tile_at(cx + rdx, cy + rdy) == WizTile::Wall {
                    ctx.set_fill_style_str(side_colors[d]);
                    ctx.begin_path();
                    ctx.move_to(ox + ow, oy);
                    ctx.line_to(ix + iw, iy);
                    ctx.line_to(ix + iw, iy + ih);
                    ctx.line_to(ox + ow, oy + oh);
                    ctx.close_path();
                    ctx.fill();
                    if modern {
                        let sg = ctx.create_linear_gradient(ox + ow, 0.0, ix + iw, 0.0);
                        let _ = sg.add_color_stop(0.0, "rgba(255,220,170,0.09)");
                        let _ = sg.add_color_stop(1.0, "rgba(0,0,0,0.52)");
                        ctx.set_fill_style_canvas_gradient(&sg);
                        ctx.fill();
                        ctx.set_stroke_style_str("rgba(0,0,0,0.45)");
                        ctx.stroke();
                    } else {
                        ctx.set_stroke_style_str(edge_col);
                        ctx.stroke();
                    }
                }
                let ahead = self.tile_at(cx + fdx, cy + fdy);
                match ahead {
                    WizTile::Wall => {
                        ctx.set_fill_style_str(wall_colors[d]);
                        ctx.fill_rect(ix, iy, iw, ih);
                        if modern {
                            // Subtle stone shade gradient + vertical pilaster trim
                            let wg = ctx.create_linear_gradient(ix, iy, ix, iy + ih);
                            let _ = wg.add_color_stop(0.0, "rgba(255,235,200,0.10)");
                            let _ = wg.add_color_stop(0.5, "rgba(0,0,0,0.0)");
                            let _ = wg.add_color_stop(1.0, "rgba(0,0,0,0.46)");
                            ctx.set_fill_style_canvas_gradient(&wg);
                            ctx.fill_rect(ix, iy, iw, ih);
                            // Masonry horizontal rows
                            ctx.set_stroke_style_str("rgba(0,0,0,0.34)");
                            for r in 1..4 {
                                let ly = iy + (ih / 4.0) * r as f64;
                                ctx.begin_path();
                                ctx.move_to(ix, ly);
                                ctx.line_to(ix + iw, ly);
                                ctx.stroke();
                            }
                            // Side pilaster stone columns
                            ctx.set_fill_style_str("rgba(0,0,0,0.22)");
                            ctx.fill_rect(ix, iy, (iw * 0.06).max(2.0), ih);
                            ctx.fill_rect(ix + iw - (iw * 0.06).max(2.0), iy, (iw * 0.06).max(2.0), ih);
                            // Base trim lip
                            ctx.set_fill_style_str("rgba(255,255,255,0.06)");
                            ctx.fill_rect(ix, iy, iw, 2.0);
                            ctx.set_stroke_style_str("rgba(0,0,0,0.55)");
                            ctx.stroke_rect(ix, iy, iw, ih);
                        } else {
                            ctx.set_stroke_style_str(edge_col);
                            ctx.stroke_rect(ix, iy, iw, ih);
                            ctx.set_stroke_style_str("rgba(0,0,0,0.45)");
                            for r in 1..4 {
                                let ly = iy + (ih / 4.0) * r as f64;
                                ctx.begin_path();
                                ctx.move_to(ix, ly);
                                ctx.line_to(ix + iw, ly);
                                ctx.stroke();
                            }
                        }
                    }
                    WizTile::Door => {
                        ctx.set_fill_style_str("#5c3a21");
                        ctx.fill_rect(ix + iw * 0.25, iy + ih * 0.18, iw * 0.5, ih * 0.82);
                        ctx.set_stroke_style_str(if modern { "#d4af6e" } else { "#c49a6c" });
                        ctx.stroke_rect(ix + iw * 0.25, iy + ih * 0.18, iw * 0.5, ih * 0.82);
                        if modern {
                            ctx.set_fill_style_str("#e2c275");
                            ctx.begin_path();
                            let _ = ctx.arc(ix + iw * 0.66, iy + ih * 0.62, (iw * 0.025).max(1.5), 0.0, std::f64::consts::TAU);
                            ctx.fill();
                        }
                    }
                    WizTile::Chest => {
                        ctx.set_fill_style_str("#8f5212");
                        ctx.fill_rect(ix + iw * 0.34, iy + ih * 0.72, iw * 0.32, ih * 0.24);
                        ctx.set_stroke_style_str("#ffd84d");
                        ctx.stroke_rect(ix + iw * 0.34, iy + ih * 0.72, iw * 0.32, ih * 0.24);
                    }
                    WizTile::Event => {
                        ctx.set_fill_style_str("rgba(84,255,255,0.45)");
                        ctx.fill_rect(ix + iw * 0.42, iy + ih * 0.26, iw * 0.16, ih * 0.72);
                        ctx.set_stroke_style_str("#54ffff");
                        ctx.stroke_rect(ix + iw * 0.42, iy + ih * 0.26, iw * 0.16, ih * 0.72);
                    }
                    WizTile::StairsUp => {
                        ctx.set_fill_style_str("rgba(84,255,170,0.28)");
                        ctx.fill_rect(ix + iw * 0.28, iy + ih * 0.06, iw * 0.44, ih * 0.35);
                        ctx.set_stroke_style_str("#54ffaa");
                        ctx.stroke_rect(ix + iw * 0.28, iy + ih * 0.06, iw * 0.44, ih * 0.35);
                    }
                    WizTile::StairsDown => {
                        ctx.set_fill_style_str("rgba(255,216,77,0.28)");
                        ctx.fill_rect(ix + iw * 0.28, iy + ih * 0.78, iw * 0.44, ih * 0.20);
                        ctx.set_stroke_style_str("#ffd84d");
                        ctx.stroke_rect(ix + iw * 0.28, iy + ih * 0.78, iw * 0.44, ih * 0.20);
                    }
                    WizTile::Warp => {
                        ctx.set_stroke_style_str("#ff54ff");
                        ctx.begin_path();
                        let _ = ctx.ellipse(ix + iw * 0.5, iy + ih * 0.55, iw * 0.22, ih * 0.30, 0.0, 0.0, std::f64::consts::TAU);
                        ctx.stroke();
                    }
                    _ => {}
                }
            }

            if modern {
                // Soft edge vignette framing the 3D dungeon view
                let vig = ctx.create_radial_gradient(
                    vx + vw * 0.5, vy + vh * 0.5, vh * 0.32,
                    vx + vw * 0.5, vy + vh * 0.5, vw * 0.68,
                );
                if let Ok(vg) = vig {
                    let _ = vg.add_color_stop(0.0, "rgba(0,0,0,0.0)");
                    let _ = vg.add_color_stop(1.0, "rgba(0,0,0,0.52)");
                    ctx.set_fill_style_canvas_gradient(&vg);
                    ctx.fill_rect(vx, vy, vw, vh);
                }
            }
        }

        // Stairs prompt
        if self.enemies.is_empty() && self.pending_trap.is_none() {
            let tile = self.tiles[Self::idx(self.px, self.py)];
            if tile == WizTile::StairsDown {
                ctx.set_fill_style_str("rgba(255,220,60,0.22)");
                ctx.fill_rect(vx + 120.0, vy + 210.0, 160.0, 32.0);
                ctx.set_font("bold 13px monospace");
                ctx.set_fill_style_str("#ffd84d");
                let _ = ctx.fill_text("▼ 下り階段 [Enter]", vx + 132.0, vy + 231.0);
            } else if tile == WizTile::StairsUp {
                ctx.set_fill_style_str("rgba(84,255,170,0.20)");
                ctx.fill_rect(vx + 106.0, vy + 210.0, 188.0, 32.0);
                ctx.set_font("bold 13px monospace");
                ctx.set_fill_style_str("#54ffaa");
                let label = if self.floor <= 1 { "▲ 街へ帰還 [Enter/<]" } else { "▲ 上り階段 [Enter/<]" };
                let _ = ctx.fill_text(label, vx + 122.0, vy + 231.0);
            }
        }

        // Trapped chest modal overlay
        if let Some(trap) = self.pending_trap {
            ctx.set_fill_style_str("rgba(12,8,20,0.92)");
            ctx.fill_rect(vx + 40.0, vy + 76.0, 320.0, 114.0);
            ctx.set_stroke_style_str("#ff9d2e");
            ctx.stroke_rect(vx + 40.0, vy + 76.0, 320.0, 114.0);
            ctx.set_font("bold 14px monospace");
            ctx.set_fill_style_str("#ffd84d");
            let _ = ctx.fill_text("宝箱を発見！（罠の可能性あり）", vx + 64.0, vy + 102.0);
            ctx.set_font("12px monospace");
            ctx.set_fill_style_str("#54ff54");
            let _ = ctx.fill_text(&format!("[1] 罠を解除 ({})", trap.label()), vx + 64.0, vy + 130.0);
            let _ = ctx.fill_text("[2] 無理やり開ける (危険)", vx + 64.0, vy + 152.0);
            let _ = ctx.fill_text("[3] 立ち去る", vx + 64.0, vy + 174.0);
        }

        // Enemies group portraits
        if !self.enemies.is_empty() {
            let count = self.enemies.len();
            for (i, e) in self.enemies.iter().enumerate() {
                let cx = vx + vw * ((i as f64 + 0.5) / count as f64);
                ctx.set_fill_style_str("rgba(0,0,0,0.52)");
                ctx.begin_path();
                let _ = ctx.ellipse(cx, vy + 234.0, 50.0, 12.0, 0.0, 0.0, std::f64::consts::TAU);
                ctx.fill();
                let img = match e.kind {
                    WizMonsterKind::Slime => &sprites.wiz_slime,
                    WizMonsterKind::Goblin => &sprites.wiz_goblin,
                    WizMonsterKind::Skeleton => &sprites.wiz_skeleton,
                    WizMonsterKind::Wraith => &sprites.wiz_wraith,
                    WizMonsterKind::Mage => &sprites.wiz_mage,
                    WizMonsterKind::Dragon => &sprites.wiz_dragon,
                };
                let sz = if e.is_boss { 205.0 } else if count == 1 { 172.0 } else if count == 2 { 142.0 } else { 116.0 };
                let _ = crate::sprites::SpriteBank::draw_sprite(ctx, img, cx, vy + 236.0, sz, sz, !modern);
            }
            // Top bar enemy HP list
            ctx.set_fill_style_str(if modern { "rgba(12,16,28,0.88)" } else { "rgba(10,8,20,0.85)" });
            ctx.fill_rect(vx + 10.0, vy + 6.0, 380.0, 26.0 + (count as f64 - 1.0) * 14.0);
            ctx.set_stroke_style_str(if modern { "#c9a45c" } else { "#ff5c33" });
            ctx.stroke_rect(vx + 10.0, vy + 6.0, 380.0, 26.0 + (count as f64 - 1.0) * 14.0);
            ctx.set_font("bold 11px monospace");
            for (i, e) in self.enemies.iter().enumerate() {
                let y = vy + 22.0 + i as f64 * 14.0;
                ctx.set_fill_style_str(if e.asleep { "#54ffff" } else if i == 0 { "#ffd84d" } else { "#f0e6d2" });
                let arrow = if i == 0 { "▶" } else { " " };
                let slp = if e.asleep { " [眠]" } else { "" };
                let _ = ctx.fill_text(&format!("{arrow}{}  HP:{}/{}{slp}", e.name, e.hp.max(0), e.max_hp), vx + 16.0, y);
                if modern {
                    let hf = (e.hp.max(0) as f64 / e.max_hp.max(1) as f64).clamp(0.0, 1.0);
                    ctx.set_fill_style_str("rgba(0,0,0,0.65)");
                    ctx.fill_rect(vx + 286.0, y - 8.0, 96.0, 6.0);
                    ctx.set_fill_style_str(if e.is_boss { "#ff4757" } else { "#e66767" });
                    ctx.fill_rect(vx + 286.0, y - 8.0, 96.0 * hf, 6.0);
                }
            }
        }

        ctx.restore();
        ctx.set_stroke_style_str(if modern { "#c9a45c" } else { "#54ffff" });
        ctx.set_line_width(if modern { 1.5 } else { 1.0 });
        ctx.stroke_rect(vx, vy, vw, vh);

        // --- Right Panel: 16x16 Automap ---
        ctx.set_fill_style_str(if modern { "#101420" } else { "#080818" });
        ctx.fill_rect(420.0, 10.0, 210.0, 264.0);
        ctx.set_stroke_style_str(if modern { "#c9a45c" } else { "#54ffff" });
        ctx.stroke_rect(420.0, 10.0, 210.0, 264.0);
        ctx.set_line_width(1.0);
        ctx.set_font("bold 11px monospace");
        ctx.set_fill_style_str(if modern { "#f4d799" } else { "#ffff54" });
        let _ = ctx.fill_text(&format!("B{}F ({:02},{:02}) [{}]", self.floor, self.px, self.py, self.dir.label()), 428.0, 28.0);
        ctx.set_font("bold 9px monospace");
        ctx.set_fill_style_str(if modern { "#8ecae6" } else { "#54ffff" });
        let _ = ctx.fill_text(if modern { "[V]最新" } else { "[V]PC98" }, 578.0, 28.0);

        let mx0 = 434.0;
        let my0 = 38.0;
        let cell = 11.2;
        for y in 0..MAP_H {
            for x in 0..MAP_W {
                let i = Self::idx(x, y);
                if !self.explored[i] {
                    ctx.set_fill_style_str(if modern { "#090c14" } else { "#050510" });
                } else {
                    let col = match self.tiles[i] {
                        WizTile::Wall => if modern { "#344675" } else { "#2a3b8c" },
                        WizTile::Floor => if modern { "#1b2030" } else { "#151526" },
                        WizTile::Door => "#8c5a32",
                        WizTile::StairsUp => "#54ffaa",
                        WizTile::StairsDown => "#ffd84d",
                        WizTile::Chest => "#ff8c2e",
                        WizTile::Event => "#54ffff",
                        WizTile::DarkZone => "#08080e",
                        WizTile::Warp => "#ff54ff",
                        WizTile::Spinner => "#88ff88",
                    };
                    ctx.set_fill_style_str(col);
                }
                ctx.fill_rect(mx0 + x as f64 * cell, my0 + y as f64 * cell, cell - 1.0, cell - 1.0);
            }
        }

        // Player directional arrow / triangle on automap
        let pmx = mx0 + self.px as f64 * cell + (cell - 1.0) * 0.5;
        let pmy = my0 + self.py as f64 * cell + (cell - 1.0) * 0.5;
        let (fdx, fdy) = self.dir.dx_dy();
        let ang = (fdy as f64).atan2(fdx as f64);
        ctx.save();
        let _ = ctx.translate(pmx, pmy);
        let _ = ctx.rotate(ang);
        ctx.begin_path();
        ctx.move_to(5.4, 0.0);    // sharp tip pointing forward
        ctx.line_to(-4.2, -3.9);  // rear left wing
        ctx.line_to(-2.1, 0.0);   // notched tail center
        ctx.line_to(-4.2, 3.9);   // rear right wing
        ctx.close_path();
        ctx.set_fill_style_str(if modern { "#ffd84d" } else { "#54ff54" });
        ctx.fill();
        ctx.set_stroke_style_str("#04040a");
        ctx.set_line_width(1.2);
        ctx.stroke();
        ctx.restore();

        ctx.set_font("10px monospace");
        ctx.set_fill_style_str("#f0e6d2");
        let _ = ctx.fill_text(&format!("G:{} AC:{} 薬:{} 巻:{}", self.gold, self.party_ac(), self.potions, self.return_scrolls), 428.0, 234.0);
        let _ = ctx.fill_text(&format!("勝:{} 最深:B{}F 未鑑:{}", self.battles_won, self.best_floor, self.unidentified_count()), 428.0, 250.0);
        let _ = ctx.fill_text("黄:降 緑:昇 橙:箱 水:碑 紫:ワ", 428.0, 266.0);

        self.draw_party_and_log(ctx);

        let cmd = if self.game_over {
            "[R]再挑戦 [T]町へ [V]表示"
        } else if self.victory {
            "★CLEAR! [R]再挑戦 [T]町へ [V]表示"
        } else if !self.enemies.is_empty() {
            "[1]攻 [2]炎 [3]雷 [4]回 [5]浄 [6]逃 [7]眠 [8]防 [Tab]対象 [V]表示"
        } else if self.pending_trap.is_some() {
            "[1]解除 [2]強制開封 [3]立ち去る [V]表示"
        } else {
            "[↑W]前 [←→AD]旋 [<>]階 [C]休 [P]薬 [T]階帰 [Q]巻 [L]呪 [V]表示"
        };
        ctx.set_font("bold 10px monospace");
        ctx.set_fill_style_str(if modern { "#f4d799" } else { "#54ffff" });
        let _ = ctx.fill_text(cmd, 250.0, 385.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_10_floor_gimmicks_and_lore() {
        let mut g = Wiz98::new(42, 1);
        g.generate_floor(3);
        assert!(g.tiles.iter().any(|&t| t == WizTile::StairsDown));
        assert!(g.tiles.iter().any(|&t| t == WizTile::Chest));
        assert!(g.tiles.iter().any(|&t| t == WizTile::Event));
        assert!(g.tiles.iter().any(|&t| t == WizTile::Warp));
        assert!(g.tiles.iter().any(|&t| t == WizTile::DarkZone));
    }

    #[test]
    fn starts_empty_and_creator_joins_party() {
        let mut g = Wiz98::new(11, 1);
        assert!(g.party.is_empty());
        g.open_maze();
        assert_eq!(g.view, WizView::Town); // cannot enter maze with 0 members
        g.open_creator();
        g.creator_finish();
        assert_eq!(g.party.len(), 1);
        g.open_maze();
        assert_eq!(g.view, WizView::Maze);
    }

    #[test]
    fn multi_enemy_combat_and_spells_work() {
        let mut g = Wiz98::new(7, 1);
        g.add_default_party();
        g.floor = 4;
        g.spawn_encounter();
        assert!(!g.enemies.is_empty());
        g.party[0].poisoned = true;
        g.cmd_cure();
        assert!(!g.party[0].poisoned);
        g.cmd_fire();
        if !g.enemies.is_empty() {
            g.cmd_lightning();
        }
        let mut guard = 0;
        while !g.enemies.is_empty() && !g.game_over && guard < 20 {
            guard += 1;
            g.cmd_attack();
        }
        assert!(g.enemies.is_empty() || g.game_over);
    }

    #[test]
    fn class_change_and_trap_disarm_work() {
        let mut g = Wiz98::new(9, 1);
        g.add_default_party();
        assert_eq!(g.party[0].job, JobClass::Fighter);
        g.change_class(0);
        assert_eq!(g.party[0].job, JobClass::Knight);
        g.pending_trap = Some(TrapKind::PoisonNeedle);
        g.chest_leave();
        assert!(g.pending_trap.is_none());
    }

    #[test]
    fn save_and_restore_round_trips() {
        let mut g = Wiz98::new(15, 1);
        g.gold = 777;
        g.floor = 4;
        g.generate_floor(4);
        let json = g.to_save_json();
        let restored = Wiz98::from_save_or_new(&json, 99, 1);
        assert_eq!(restored.gold, 777);
        assert_eq!(restored.floor, 4);
        assert_eq!(restored.best_floor, 4);
    }
}
