//! WIZ-98 — Classic PC-98 First-Person 3D Dungeon Crawler inspired by Wizardry.
//! Renders perspective 3D stone corridors, live automap, 4-member party status,
//! turn-based encounters with Pollinations.ai (Flux.1 Schnell) monster portraits,
//! treasure chests, stairs (B1F..B5F), and Ancient Dragon final boss.

use crate::rogue_classic::Rng;

pub const MAP_W: usize = 12;
pub const MAP_H: usize = 12;
pub const MAX_FLOOR: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizTile {
    Wall,
    Floor,
    StairsDown,
    Chest,
    Event,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone)]
pub struct PartyMember {
    pub name: &'static str,
    pub role: &'static str,
    pub lv: u32,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub atk: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizMonsterKind {
    Slime,
    Goblin,
    Skeleton,
    Wraith,
    Mage,
    Dragon,
}

#[derive(Debug, Clone)]
pub struct WizEnemy {
    pub kind: WizMonsterKind,
    pub name: &'static str,
    pub hp: i32,
    pub max_hp: i32,
    pub atk: i32,
    pub exp: u32,
    pub gold: u32,
    pub hit_flash: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WizItem {
    pub name: &'static str,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizView {
    Town,
    Maze,
    Training,
    Boltac,
    Temple,
    Inn,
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
    pub exp: u32,
    pub next_exp: u32,
    pub gold: u32,
    pub potions: u32,
    pub weapon_tier: u32,
    pub armor_tier: u32,
    pub bag: Vec<WizItem>,
    pub eq_weapon: Option<WizItem>,
    pub eq_armor: Option<WizItem>,
    pub eq_ring: Option<WizItem>,
    pub lore_seen: [bool; 5],
    pub battles_won: u32,
    pub enemy: Option<WizEnemy>,
    pub boss_defeated: bool,
    pub steps_since_battle: u32,
    pub game_over: bool,
    pub victory: bool,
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
            party: vec![
                PartyMember { name: "アレックス", role: "戦士", lv: 1, hp: 62, max_hp: 62, mp: 0, max_mp: 0, atk: 14 },
                PartyMember { name: "セシル", role: "騎士", lv: 1, hp: 56, max_hp: 56, mp: 8, max_mp: 8, atk: 12 },
                PartyMember { name: "リア", role: "僧侶", lv: 1, hp: 44, max_hp: 44, mp: 28, max_mp: 28, atk: 6 },
                PartyMember { name: "ノア", role: "魔術師", lv: 1, hp: 36, max_hp: 36, mp: 34, max_mp: 34, atk: 5 },
            ],
            exp: 0,
            next_exp: 45,
            gold: 120,
            potions: 1,
            weapon_tier: 0,
            armor_tier: 0,
            bag: Vec::new(),
            eq_weapon: None,
            eq_armor: None,
            eq_ring: None,
            lore_seen: [false; 5],
            battles_won: 0,
            enemy: None,
            boss_defeated: false,
            steps_since_battle: 0,
            game_over: false,
            victory: false,
            logs: Vec::new(),
        };
        g.generate_floor(1);
        g.log("城下町リルガミンへようこそ。1で迷宮、2〜5で各施設へ！");
        g.log("依頼: B5Fの「黒炎の古竜」を討ち、王都の封印を守れ。");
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

    fn reveal_around(&mut self) {
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let nx = self.px as i32 + dx;
                let ny = self.py as i32 + dy;
                if nx >= 0 && ny >= 0 && nx < MAP_W as i32 && ny < MAP_H as i32 {
                    self.explored[Self::idx(nx as usize, ny as usize)] = true;
                }
            }
        }
    }

    pub fn generate_floor(&mut self, floor: u32) {
        self.floor = floor;
        if floor > self.best_floor {
            self.best_floor = floor;
        }
        self.tiles = [WizTile::Wall; MAP_W * MAP_H];
        self.explored = [false; MAP_W * MAP_H];

        // Carve guaranteed connected corridors & rooms using randomized DFS + extra loops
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

        // Open a few extra loops for classic Wizardry navigation feel
        for _ in 0..8 {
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

        // Place stairs far from spawn
        let mut floors: Vec<(usize, usize)> = (1..MAP_H - 1)
            .flat_map(|y| (1..MAP_W - 1).map(move |x| (x, y)))
            .filter(|&(x, y)| self.tiles[Self::idx(x, y)] == WizTile::Floor && (x + y) >= 8)
            .collect();
        if let Some(&(sx, sy)) = floors.iter().max_by_key(|&&(x, y)| x + y) {
            if floor < MAX_FLOOR {
                self.tiles[Self::idx(sx, sy)] = WizTile::StairsDown;
            }
            floors.retain(|&p| p != (sx, sy));
        }

        // Place 2 treasure chests
        for _ in 0..2 {
            if floors.is_empty() {
                break;
            }
            let i = self.rng.range(0, floors.len());
            let (cx, cy) = floors.swap_remove(i);
            self.tiles[Self::idx(cx, cy)] = WizTile::Chest;
        }

        // Place 1 story lore monument per floor
        if !floors.is_empty() {
            let i = self.rng.range(0, floors.len());
            let (ex, ey) = floors.swap_remove(i);
            self.tiles[Self::idx(ex, ey)] = WizTile::Event;
        }

        self.steps_since_battle = 0;
        self.reveal_around();
    }

    pub fn turn_left(&mut self) {
        if self.enemy.is_some() || self.game_over || self.victory {
            return;
        }
        self.dir = self.dir.left();
    }

    pub fn turn_right(&mut self) {
        if self.enemy.is_some() || self.game_over || self.victory {
            return;
        }
        self.dir = self.dir.right();
    }

    pub fn turn_around(&mut self) {
        if self.enemy.is_some() || self.game_over || self.victory {
            return;
        }
        self.dir = self.dir.back();
    }

    pub fn step_forward(&mut self) {
        if self.enemy.is_some() || self.game_over || self.victory {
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

        match target {
            WizTile::Chest => {
                self.tiles[Self::idx(self.px, self.py)] = WizTile::Floor;
                let g = 40 + self.rng.range(0, 60) as u32 + self.floor * 25;
                self.gold += g;
                let drop = self.roll_unidentified_item(false);
                let unk = drop.slot.unknown_name();
                if self.bag.len() < 12 {
                    self.bag.push(drop);
                    self.log(format!("宝箱！ {g}G と「{unk}」を入手！ (商店で鑑定)"));
                } else {
                    self.log(format!("宝箱！ {g}G を見つけた。(袋がいっぱい)"));
                }
                return;
            }
            WizTile::Event => {
                self.tiles[Self::idx(self.px, self.py)] = WizTile::Floor;
                let fi = (self.floor.saturating_sub(1) as usize).min(4);
                self.lore_seen[fi] = true;
                match self.floor {
                    1 => {
                        self.gold += 60;
                        self.log("【石碑 B1F】『古竜はB5Fの黒炎に眠る。まずボルタックで鑑定し備えよ』(+60G)");
                    }
                    2 => {
                        self.gain_exp(40);
                        self.log("【遺言 B2F】『先に進んだ騎士団の地図を拾った。道は開けている！』(EXP+40)");
                    }
                    3 => {
                        for m in &mut self.party {
                            if m.hp > 0 { m.hp = m.max_hp; m.mp = m.max_mp; }
                        }
                        self.log("【封印の祭壇 B3F】清らかな光がパーティを包む！(HP/MP全回復)");
                    }
                    4 => {
                        for m in &mut self.party { m.atk += 3; }
                        self.log("【古の誓い B4F】王家の祝福が宿った！ (全員 攻撃力+3)");
                    }
                    _ => {
                        self.potions += 1;
                        self.log("【黒炎の扉 B5F】『竜を討つ者よ、この秘薬を携えよ』(秘薬+1)");
                    }
                }
                return;
            }
            WizTile::StairsDown => {
                self.log("下り階段を見つけた！ [Enter / >] で次の階層へ。");
                return;
            }
            _ => {}
        }

        // Boss encounter on B5F once player ventures deep
        if self.floor == MAX_FLOOR && !self.boss_defeated && (self.px + self.py) >= 12 {
            self.spawn_boss();
            return;
        }

        // Random encounter rate (gentle pacing)
        if self.steps_since_battle >= 3 && self.rng.range(0, 100) < 30 {
            self.spawn_encounter();
        }
    }

    pub fn try_descend(&mut self) {
        if self.enemy.is_some() || self.game_over || self.victory {
            return;
        }
        if self.tiles[Self::idx(self.px, self.py)] == WizTile::StairsDown && self.floor < MAX_FLOOR {
            let next_f = self.floor + 1;
            self.generate_floor(next_f);
            self.log(format!("B{next_f}F へ降りた！ 敵が強くなっている…"));
        } else {
            self.log("ここには階段がない。");
        }
    }

    pub fn camp_rest(&mut self) {
        if self.enemy.is_some() || self.game_over || self.victory {
            return;
        }
        for m in &mut self.party {
            if m.hp <= 0 {
                m.hp = m.max_hp / 3;
            } else {
                m.hp = (m.hp + m.max_hp / 3).min(m.max_hp);
            }
            m.mp = (m.mp + m.max_mp / 3).min(m.max_mp);
        }
        self.log("小休憩した。パーティの HP/MP が回復！");
    }

    fn spawn_boss(&mut self) {
        self.steps_since_battle = 0;
        let hp = 260;
        self.enemy = Some(WizEnemy {
            kind: WizMonsterKind::Dragon,
            name: "黒炎の古竜",
            hp,
            max_hp: hp,
            atk: 26,
            exp: 250,
            gold: 500,
            hit_flash: false,
        });
        self.log("★ ラスボス「黒炎の古竜」が現れた！！");
    }

    pub fn spawn_encounter(&mut self) {
        self.steps_since_battle = 0;
        let roll = self.rng.range(0, 100);
        let kind = match self.floor {
            1 => if roll < 50 { WizMonsterKind::Slime } else { WizMonsterKind::Goblin },
            2 => if roll < 30 { WizMonsterKind::Goblin } else if roll < 75 { WizMonsterKind::Skeleton } else { WizMonsterKind::Wraith },
            3 => if roll < 35 { WizMonsterKind::Skeleton } else if roll < 70 { WizMonsterKind::Wraith } else { WizMonsterKind::Mage },
            _ => if roll < 35 { WizMonsterKind::Wraith } else if roll < 75 { WizMonsterKind::Mage } else { WizMonsterKind::Skeleton },
        };
        let scale = 1 + (self.floor as i32 - 1) / 2;
        let (name, hp, atk, exp, gold) = match kind {
            WizMonsterKind::Slime => ("アシッドスライム", 28 * scale, 7 + self.floor as i32 * 2, 16, 18),
            WizMonsterKind::Goblin => ("コボルド掠奪兵", 36 * scale, 9 + self.floor as i32 * 2, 22, 28),
            WizMonsterKind::Skeleton => ("呪いの骸骨剣士", 52 * scale, 12 + self.floor as i32 * 2, 34, 42),
            WizMonsterKind::Wraith => ("彷徨うレイス", 60 * scale, 15 + self.floor as i32 * 2, 46, 58),
            WizMonsterKind::Mage => ("黒衣のリッチ", 72 * scale, 18 + self.floor as i32 * 2, 62, 85),
            WizMonsterKind::Dragon => ("黒炎の古竜", 260, 26, 250, 500),
        };
        self.enemy = Some(WizEnemy {
            kind,
            name,
            hp,
            max_hp: hp,
            atk,
            exp,
            gold,
            hit_flash: false,
        });
        self.log(format!("{name} が立ち塞がった！"));
    }

    fn gain_exp(&mut self, amount: u32) {
        self.exp += amount;
        if self.exp >= self.next_exp {
            self.exp -= self.next_exp;
            self.next_exp = (self.next_exp as f64 * 1.45) as u32;
            for m in &mut self.party {
                m.lv += 1;
                m.max_hp += 10;
                m.hp = m.max_hp;
                if m.max_mp > 0 {
                    m.max_mp += 6;
                    m.mp = m.max_mp;
                }
                m.atk += 3;
            }
            self.log(format!("★ パーティが LV{} に上がった！", self.party[0].lv));
        }
    }

    fn enemy_turn(&mut self) {
        let Some(ref enemy) = self.enemy else { return };
        let ename = enemy.name;
        let eatk = enemy.atk;
        let alive: Vec<usize> = self
            .party
            .iter()
            .enumerate()
            .filter(|(_, m)| m.hp > 0)
            .map(|(i, _)| i)
            .collect();
        if alive.is_empty() {
            self.game_over = true;
            return;
        }
        // Front-liners take hits more often
        let target_i = if self.rng.range(0, 100) < 65 {
            alive[0]
        } else {
            alive[self.rng.range(0, alive.len())]
        };
        let dmg = (eatk + self.rng.range(0, 5) as i32 - 2).max(2);
        let m = &mut self.party[target_i];
        m.hp = (m.hp - dmg).max(0);
        let mname = m.name;
        self.log(format!("{ename} の攻撃！ {mname} に {dmg} ダメージ！"));
        if self.party.iter().all(|m| m.hp <= 0) {
            self.game_over = true;
            self.log("パーティは全滅した… [R] で再挑戦。");
        }
    }

    fn check_enemy_defeated(&mut self) {
        if let Some(ref e) = self.enemy
            && e.hp <= 0
        {
            let (name, exp, gold, is_boss) = (e.name, e.exp, e.gold, e.kind == WizMonsterKind::Dragon);
            self.enemy = None;
            self.battles_won += 1;
            self.gold += gold;
            self.log(format!("{name} を倒した！ EXP+{exp} / +{gold}G"));
            if (is_boss || self.rng.range(0, 100) < 35) && self.bag.len() < 12 {
                let drop = self.roll_unidentified_item(is_boss);
                let unk = drop.slot.unknown_name();
                self.bag.push(drop);
                self.log(format!("戦利品: 「{unk}」を拾った！ (ボルタックで鑑定可)"));
            }
            self.gain_exp(exp);
            if is_boss {
                self.boss_defeated = true;
                self.victory = true;
                self.log("★ 迷宮を制覇した！ おめでとう！ [R] で再挑戦");
            }
        }
    }

    /// Battle command `1`: Physical attack by Warrior & Knight.
    pub fn cmd_attack(&mut self) {
        if self.game_over || self.victory || self.enemy.is_none() {
            return;
        }
        let mut total = 0;
        for m in &self.party {
            if m.hp > 0 {
                let swing = if m.role == "戦士" || m.role == "騎士" {
                    m.atk + self.rng.range(0, 6) as i32
                } else {
                    (m.atk / 2).max(2)
                };
                total += swing;
            }
        }
        if let Some(ref mut e) = self.enemy {
            e.hp -= total;
            e.hit_flash = true;
            let ename = e.name;
            self.log(format!("総攻撃！ {ename} に {total} ダメージ！"));
        }
        self.check_enemy_defeated();
        if self.enemy.is_some() {
            self.enemy_turn();
        }
    }

    /// Battle command `2`: Mage casts Fireball (heavy magic damage).
    pub fn cmd_fire(&mut self) {
        if self.game_over || self.victory || self.enemy.is_none() {
            return;
        }
        let mage = &mut self.party[3];
        if mage.hp <= 0 || mage.mp < 8 {
            self.log("ノアのMPが足りない！（または戦闘不能）");
            return;
        }
        mage.mp -= 8;
        let dmg = 26 + mage.lv as i32 * 9 + self.rng.range(0, 12) as i32;
        if let Some(ref mut e) = self.enemy {
            e.hp -= dmg;
            e.hit_flash = true;
            let ename = e.name;
            self.log(format!("ノアのファイアボール！ {ename} に {dmg} ダメージ！"));
        }
        self.check_enemy_defeated();
        if self.enemy.is_some() {
            self.enemy_turn();
        }
    }

    /// Battle command `3`: Priest casts Party Heal.
    pub fn cmd_heal(&mut self) {
        if self.game_over || self.victory || self.enemy.is_none() {
            return;
        }
        if self.party[2].hp <= 0 || self.party[2].mp < 7 {
            self.log("リアのMPが足りない！（または戦闘不能）");
            return;
        }
        self.party[2].mp -= 7;
        let heal = 22 + self.party[2].lv as i32 * 7;
        for m in &mut self.party {
            if m.hp > 0 {
                m.hp = (m.hp + heal).min(m.max_hp);
            }
        }
        self.log(format!("リアのヒール！ 生存者のHPが {heal} 回復！"));
        self.enemy_turn();
    }

    /// Battle command `4`: Try to flee.
    pub fn cmd_run(&mut self) {
        if self.game_over || self.victory || self.enemy.is_none() {
            return;
        }
        if let Some(ref e) = self.enemy
            && e.kind == WizMonsterKind::Dragon
        {
            self.log("古竜からは逃げられない！");
            self.enemy_turn();
            return;
        }
        if self.rng.range(0, 100) < 60 {
            self.enemy = None;
            self.log("うまく逃げ切った！");
        } else {
            self.log("逃げられなかった！");
            self.enemy_turn();
        }
    }

    /// Uses a healing potion purchased at Boltac's inside the maze.
    pub fn use_potion(&mut self) {
        if self.potions == 0 || self.game_over || self.victory {
            self.log("回復の秘薬を持っていない！ (ボルタックで購入可)");
            return;
        }
        self.potions -= 1;
        for m in &mut self.party {
            if m.hp > 0 {
                m.hp = m.max_hp;
                m.mp = (m.mp + m.max_mp / 2).min(m.max_mp);
            }
        }
        self.log(format!("回復の秘薬を使用！ 全員のHPが全回復 (残り{}個)", self.potions));
        if self.enemy.is_some() {
            self.enemy_turn();
        }
    }

    pub fn enter_town(&mut self) {
        if self.enemy.is_some() {
            self.log("戦闘中は町へ戻れない！ (まず 4 で逃走せよ)");
            return;
        }
        self.view = WizView::Town;
        self.log("城下町リルガミンへ帰還した。");
    }

    pub fn open_maze(&mut self) {
        if self.party.iter().all(|m| m.hp <= 0) {
            self.log("全員倒れている！ 先にカント寺院で蘇生してください。");
            return;
        }
        self.game_over = false;
        self.view = WizView::Maze;
        self.log(format!("B{}F の迷宮へ出発！ [T]で町へ帰還", self.floor));
    }

    pub fn train_member(&mut self, idx: usize) {
        if idx >= self.party.len() {
            return;
        }
        let cost = 80;
        if self.gold < cost {
            self.log(format!("訓練には {cost}G 必要だ！"));
            return;
        }
        self.gold -= cost;
        let m = &mut self.party[idx];
        m.max_hp += 10;
        m.hp = m.max_hp;
        m.atk += 2;
        if m.max_mp > 0 {
            m.max_mp += 5;
            m.mp = m.max_mp;
        }
        let name = m.name;
        self.log(format!("訓練完了！ {name} の HP+10 / 攻撃+2 (残:{0}G)", self.gold));
    }

    pub fn unidentified_count(&self) -> usize {
        self.bag.iter().filter(|it| !it.identified).count()
    }

    pub fn roll_unidentified_item(&mut self, is_boss: bool) -> WizItem {
        let r = self.rng.range(0, 100);
        let rarity = if is_boss {
            if r < 40 { WizRarity::Legend } else { WizRarity::Masterwork }
        } else if r < 8 {
            WizRarity::Legend
        } else if r < 28 {
            WizRarity::Masterwork
        } else if r < 62 {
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
            (WizSlot::Weapon, WizRarity::Legend) => ("竜殺しの魔剣", 4 * mult + tier * 2, 0, 0),
            (WizSlot::Weapon, WizRarity::Masterwork) => ("炎のロングソード", 3 * mult + tier * 2, 0, 0),
            (WizSlot::Weapon, WizRarity::Fine) => ("上質な鋼剣", 2 * mult + tier, 0, 0),
            (WizSlot::Weapon, WizRarity::Common) => ("錆びた鉄剣", 2 + tier, 0, 0),
            (WizSlot::Armor, WizRarity::Legend) => ("聖王の聖鎧", 0, 14 * mult + tier * 4, 0),
            (WizSlot::Armor, WizRarity::Masterwork) => ("黒鉄のプレート", 0, 10 * mult + tier * 3, 0),
            (WizSlot::Armor, WizRarity::Fine) => ("上質な鎖鎧", 0, 7 * mult + tier * 2, 0),
            (WizSlot::Armor, WizRarity::Common) => ("古びた革鎧", 0, 6 + tier * 2, 0),
            (WizSlot::Ring, WizRarity::Legend) => ("賢者の星指輪", 3, 12, 18),
            (WizSlot::Ring, WizRarity::Masterwork) => ("紅蓮の指輪", 3, 8, 8),
            (WizSlot::Ring, WizRarity::Fine) => ("銀の守護環", 1, 6, 5),
            (WizSlot::Ring, WizRarity::Common) => ("銅の指輪", 1, 3, 0),
        };
        let sell_value = (25 + (atk_bonus * 8 + hp_bonus * 2 + mp_bonus * 2).max(0) as u32)
            * (self.floor.max(1));
        WizItem {
            name,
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
            self.log("ボルタック: 未鑑定の品は持っていないようだ。");
            return;
        };
        let cost = 30;
        if self.gold < cost {
            self.log("鑑定代が足りない！ (30G 必要)");
            return;
        }
        self.gold -= cost;
        let mut item = self.bag.remove(pos);
        item.identified = true;

        let current_power = match item.slot {
            WizSlot::Weapon => self.eq_weapon.as_ref().map(|i| i.power()).unwrap_or(0),
            WizSlot::Armor => self.eq_armor.as_ref().map(|i| i.power()).unwrap_or(0),
            WizSlot::Ring => self.eq_ring.as_ref().map(|i| i.power()).unwrap_or(0),
        };

        if item.power() > current_power {
            // Apply stat delta vs previous equipped item
            let (old_atk, old_hp, old_mp) = match item.slot {
                WizSlot::Weapon => self.eq_weapon.as_ref().map(|i| (i.atk_bonus, i.hp_bonus, i.mp_bonus)).unwrap_or((0, 0, 0)),
                WizSlot::Armor => self.eq_armor.as_ref().map(|i| (i.atk_bonus, i.hp_bonus, i.mp_bonus)).unwrap_or((0, 0, 0)),
                WizSlot::Ring => self.eq_ring.as_ref().map(|i| (i.atk_bonus, i.hp_bonus, i.mp_bonus)).unwrap_or((0, 0, 0)),
            };
            for m in &mut self.party {
                m.atk = (m.atk + item.atk_bonus - old_atk).max(1);
                m.max_hp = (m.max_hp + item.hp_bonus - old_hp).max(10);
                m.hp = m.hp.min(m.max_hp);
                if m.max_mp > 0 {
                    m.max_mp = (m.max_mp + item.mp_bonus - old_mp).max(0);
                    m.mp = m.mp.min(m.max_mp);
                }
            }
            let rlab = item.rarity.label();
            let iname = item.name;
            let atk_b = item.atk_bonus;
            let hp_b = item.hp_bonus;
            match item.slot {
                WizSlot::Weapon => self.eq_weapon = Some(item),
                WizSlot::Armor => self.eq_armor = Some(item),
                WizSlot::Ring => self.eq_ring = Some(item),
            }
            self.log(format!("鑑定成功！ [{rlab}] {iname} を自動装備！(攻+{atk_b}/HP+{hp_b})"));
        } else {
            let rlab = item.rarity.label();
            let iname = item.name;
            let val = item.sell_value;
            self.bag.push(item);
            self.log(format!("鑑定: [{rlab}] {iname} (今の装備より弱め・売値{val}G)"));
        }
    }

    pub fn sell_bag_extras(&mut self) {
        let mut gained = 0u32;
        let mut sold = 0usize;
        self.bag.retain(|it| {
            if it.identified {
                gained += it.sell_value;
                sold += 1;
                false
            } else {
                true
            }
        });
        if sold == 0 {
            self.log("売却できる鑑定済みの余剰品がない。");
            return;
        }
        self.gold += gained;
        self.log(format!("余剰品 {sold} 点を売却！ +{gained}G (所持:{0}G)", self.gold));
    }

    pub fn buy_boltac(&mut self, slot: usize) {
        match slot {
            0 => {
                // Broadsword
                if self.gold < 120 { self.log("ゴールドが足りない！ (120G)"); return; }
                self.gold -= 120;
                self.weapon_tier = self.weapon_tier.max(1);
                for m in &mut self.party { m.atk += 4; }
                self.log("ブロードソードを購入！ 全員の攻撃力+4");
            }
            1 => {
                // Mithril Blade
                if self.gold < 280 { self.log("ゴールドが足りない！ (280G)"); return; }
                self.gold -= 280;
                self.weapon_tier = self.weapon_tier.max(2);
                for m in &mut self.party { m.atk += 8; }
                self.log("ミスリルブレードを購入！ 全員の攻撃力+8");
            }
            2 => {
                // Chainmail
                if self.gold < 140 { self.log("ゴールドが足りない！ (140G)"); return; }
                self.gold -= 140;
                self.armor_tier = self.armor_tier.max(1);
                for m in &mut self.party { m.max_hp += 16; m.hp += 16; }
                self.log("チェインメイルを購入！ 全員の最大HP+16");
            }
            3 => {
                // Plate Armor
                if self.gold < 300 { self.log("ゴールドが足りない！ (300G)"); return; }
                self.gold -= 300;
                self.armor_tier = self.armor_tier.max(2);
                for m in &mut self.party { m.max_hp += 30; m.hp += 30; }
                self.log("プレートアーマーを購入！ 全員の最大HP+30");
            }
            4 => {
                // Potion
                if self.gold < 60 { self.log("ゴールドが足りない！ (60G)"); return; }
                self.gold -= 60;
                self.potions += 1;
                self.log(format!("回復の秘薬を購入！ (所持: {}個 / 迷宮でPキー使用)", self.potions));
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
            self.log(format!("お布施が足りない！ ({cost}G 必要)"));
            return;
        }
        if self.gold >= cost {
            self.gold -= cost;
        }
        for i in dead {
            let m = &mut self.party[i];
            m.hp = (m.max_hp / 2).max(1);
        }
        self.game_over = false;
        self.log("「おお、聖なる光よ！」 倒れた仲間が蘇生した！");
    }

    pub fn temple_cure(&mut self) {
        let cost = 30;
        if self.gold < cost {
            self.log("お布施が足りない！ (30G 必要)");
            return;
        }
        self.gold -= cost;
        for m in &mut self.party {
            if m.hp > 0 {
                m.hp = m.max_hp;
            }
        }
        self.log("カント寺院の祈りで、生存者のHPが全回復した！");
    }

    pub fn stay_inn(&mut self) {
        let cost = 20;
        if self.gold < cost {
            self.log("宿代が足りない！ (20G 必要)");
            return;
        }
        self.gold -= cost;
        for m in &mut self.party {
            if m.hp > 0 {
                m.hp = m.max_hp;
                m.mp = m.max_mp;
            }
        }
        self.log("ぐっすり休んで HP/MP が全回復した！ 冒険の準備完了。");
    }

    #[cfg(target_arch = "wasm32")]
    fn draw_town_ui(&self, ctx: &web_sys::CanvasRenderingContext2d) {
        ctx.set_fill_style_str("#040410");
        ctx.fill_rect(0.0, 0.0, 640.0, 400.0);

        // Outer PC-98 classic border
        ctx.set_stroke_style_str("#54ffff");
        ctx.stroke_rect(10.0, 10.0, 620.0, 264.0);
        ctx.set_fill_style_str("#08081c");
        ctx.fill_rect(11.0, 11.0, 618.0, 262.0);

        let (title, lines): (&str, Vec<String>) = match self.view {
            WizView::Town => (
                "リルガミン城下町 — EDGE OF TOWN",
                vec![
                    format!("所持金: {}G  秘薬: {}  未鑑定: {}個  伝承: {}/5  最深: B{}F", self.gold, self.potions, self.unidentified_count(), self.lore_seen.iter().filter(|&&b| b).count(), self.best_floor),
                    "".into(),
                    "[1] 迷宮へ出発 (MAZE)         — 3Dダンジョン・石碑・宝箱".into(),
                    "[2] 訓練場 (TRAINING)         — 80Gで仲間を鍛錬 (HP/攻撃UP)".into(),
                    "[3] ボルタック商店 (BOLTAC'S) — 武具・秘薬・鑑定・売却".into(),
                    "[4] カント寺院 (TEMPLE)       — 倒れた仲間の蘇生・全回復の祈り".into(),
                    "[5] 冒険者の宿 (INN)          — 20Gで宿泊 (HP/MP全回復)".into(),
                ],
            ),
            WizView::Training => (
                "ギルガメッシュの訓練場 — TRAINING GROUNDS",
                vec![
                    format!("所持金: {}G   (1回 80G: MaxHP+10 / ATK+2 / MP+5)", self.gold),
                    "".into(),
                    format!("[1] {} ({})  LV{}  HP:{}/{}  ATK:{}", self.party[0].name, self.party[0].role, self.party[0].lv, self.party[0].hp, self.party[0].max_hp, self.party[0].atk),
                    format!("[2] {} ({})  LV{}  HP:{}/{}  ATK:{}", self.party[1].name, self.party[1].role, self.party[1].lv, self.party[1].hp, self.party[1].max_hp, self.party[1].atk),
                    format!("[3] {} ({})  LV{}  HP:{}/{}  MP:{}/{}", self.party[2].name, self.party[2].role, self.party[2].lv, self.party[2].hp, self.party[2].max_hp, self.party[2].mp, self.party[2].max_mp),
                    format!("[4] {} ({})  LV{}  HP:{}/{}  MP:{}/{}", self.party[3].name, self.party[3].role, self.party[3].lv, self.party[3].hp, self.party[3].max_hp, self.party[3].mp, self.party[3].max_mp),
                    "".into(),
                    "[ESC / 0] 城下町へ戻る".into(),
                ],
            ),
            WizView::Boltac => (
                "ボルタック商店 — BOLTAC'S TRADING POST",
                vec![
                    format!("所持金: {}G  秘薬: {}  未鑑定: {}個  余剰鑑定済: {}個", self.gold, self.potions, self.unidentified_count(), self.bag.iter().filter(|i| i.identified).count()),
                    "[1] ブロードソード    (全員 攻撃+4)   — 120G".into(),
                    "[2] ミスリルブレード  (全員 攻撃+8)   — 280G".into(),
                    "[3] チェインメイル    (全員 HP+16)    — 140G".into(),
                    "[4] プレートアーマー  (全員 HP+30)    — 300G".into(),
                    "[5] 回復の秘薬        (迷宮でP:全回復)—  60G".into(),
                    "[6] 未鑑定品を鑑定    (強ければ自動装備) — 30G".into(),
                    "[7] 鑑定済の余剰品を売却  [ESC / 0] 戻る".into(),
                ],
            ),
            WizView::Temple => (
                "カント寺院 — TEMPLE OF CANT",
                vec![
                    format!("所持金: {}G", self.gold),
                    "「迷いし魂に、聖なる導きを…」".into(),
                    "".into(),
                    "[1] 蘇生の祈り (倒れた仲間を復活) — 50G×LV (LV1は金欠でも無料)".into(),
                    "[2] 癒やしの祈り (生存者のHP全回復) — 30G".into(),
                    "".into(),
                    "[ESC / 0] 城下町へ戻る".into(),
                ],
            ),
            WizView::Inn => (
                "冒険者の宿 — ADVENTURER'S INN",
                vec![
                    format!("所持金: {}G", self.gold),
                    "「旅の疲れを癒やしていきなされ。」".into(),
                    "".into(),
                    "[1] 宿泊する (生存者の HP/MP 全回復) — 20G".into(),
                    "".into(),
                    "[ESC / 0] 城下町へ戻る".into(),
                ],
            ),
            WizView::Maze => unreachable!(),
        };

        ctx.set_font("bold 16px monospace");
        ctx.set_fill_style_str("#ffd84d");
        let _ = ctx.fill_text(title, 34.0, 44.0);
        ctx.set_stroke_style_str("#4f6dff");
        ctx.begin_path();
        ctx.move_to(28.0, 56.0);
        ctx.line_to(612.0, 56.0);
        ctx.stroke();

        ctx.set_font("13px monospace");
        for (i, line) in lines.iter().enumerate() {
            let col = if line.starts_with('[') { "#54ff54" } else { "#f0e6d2" };
            ctx.set_fill_style_str(col);
            let _ = ctx.fill_text(line, 40.0, 88.0 + i as f64 * 24.0);
        }

        // Bottom Party + Log Panel (shared style)
        ctx.set_fill_style_str("#080818");
        ctx.fill_rect(10.0, 282.0, 620.0, 108.0);
        ctx.set_stroke_style_str("#54ffff");
        ctx.stroke_rect(10.0, 282.0, 620.0, 108.0);
        for (i, m) in self.party.iter().enumerate() {
            let x = 20.0 + i as f64 * 152.0;
            let col = if m.hp <= 0 { "#ff4d4d" } else { "#54ff54" };
            ctx.set_font("bold 11px monospace");
            ctx.set_fill_style_str("#ffff54");
            let _ = ctx.fill_text(&format!("{} ({}L{})", m.name, m.role, m.lv), x, 298.0);
            ctx.set_fill_style_str(col);
            let _ = ctx.fill_text(&format!("HP:{}/{} MP:{}/{}", m.hp, m.max_hp, m.mp, m.max_mp), x, 313.0);
        }
        ctx.set_stroke_style_str("#2a3b8c");
        ctx.begin_path();
        ctx.move_to(18.0, 320.0);
        ctx.line_to(622.0, 320.0);
        ctx.stroke();
        ctx.set_font("11px monospace");
        for (i, line) in self.logs.iter().enumerate() {
            let y = 335.0 + i as f64 * 14.0;
            ctx.set_fill_style_str(if i + 1 == self.logs.len() { "#ffffff" } else { "#9c9cb0" });
            let _ = ctx.fill_text(line, 20.0, y);
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw(&self, ctx: &web_sys::CanvasRenderingContext2d, sprites: &crate::sprites::SpriteBank) {
        if self.view != WizView::Maze {
            self.draw_town_ui(ctx);
            return;
        }
        // PC-98 deep dungeon backdrop
        ctx.set_fill_style_str("#04040a");
        ctx.fill_rect(0.0, 0.0, 640.0, 400.0);

        // --- 3D First-Person Viewport (x:10..410, y:10..274) ---
        let vx = 10.0;
        let vy = 10.0;
        let vw = 400.0;
        let vh = 264.0;
        ctx.save();
        ctx.begin_path();
        ctx.rect(vx, vy, vw, vh);
        ctx.clip();

        // Ceiling & floor dark gradient bands
        ctx.set_fill_style_str("#0b0c18");
        ctx.fill_rect(vx, vy, vw, vh * 0.5);
        ctx.set_fill_style_str("#141219");
        ctx.fill_rect(vx, vy + vh * 0.5, vw, vh * 0.5);

        // 4 depth rings in perspective
        let rects = [
            (vx, vy, vw, vh),                         // depth 0 (viewer frame)
            (vx + 56.0, vy + 36.0, vw - 112.0, vh - 72.0), // depth 1
            (vx + 106.0, vy + 68.0, vw - 212.0, vh - 136.0), // depth 2
            (vx + 144.0, vy + 94.0, vw - 288.0, vh - 188.0), // depth 3
            (vx + 168.0, vy + 110.0, vw - 336.0, vh - 220.0), // horizon
        ];
        let wall_colors = ["#25337a", "#1c265e", "#141b44", "#0d122e"];
        let side_colors = ["#1b255c", "#141c46", "#0e1432", "#090d20"];

        let (fdx, fdy) = self.dir.dx_dy();
        let (ldx, ldy) = self.dir.left().dx_dy();
        let (rdx, rdy) = self.dir.right().dx_dy();

        for d in (0..4).rev() {
            let cx = self.px as i32 + fdx * d as i32;
            let cy = self.py as i32 + fdy * d as i32;
            let (ox, oy, ow, oh) = rects[d];
            let (ix, iy, iw, ih) = rects[d + 1];

            // Floor perspective line
            ctx.set_stroke_style_str("#2a2c40");
            ctx.begin_path();
            ctx.move_to(ox, oy + oh);
            ctx.line_to(ix, iy + ih);
            ctx.move_to(ox + ow, oy + oh);
            ctx.line_to(ix + iw, iy + ih);
            ctx.stroke();

            // Left side wall
            if self.tile_at(cx + ldx, cy + ldy) == WizTile::Wall {
                ctx.set_fill_style_str(side_colors[d]);
                ctx.begin_path();
                ctx.move_to(ox, oy);
                ctx.line_to(ix, iy);
                ctx.line_to(ix, iy + ih);
                ctx.line_to(ox, oy + oh);
                ctx.close_path();
                ctx.fill();
                ctx.set_stroke_style_str("#4f6dff");
                ctx.stroke();
            }
            // Right side wall
            if self.tile_at(cx + rdx, cy + rdy) == WizTile::Wall {
                ctx.set_fill_style_str(side_colors[d]);
                ctx.begin_path();
                ctx.move_to(ox + ow, oy);
                ctx.line_to(ix + iw, iy);
                ctx.line_to(ix + iw, iy + ih);
                ctx.line_to(ox + ow, oy + oh);
                ctx.close_path();
                ctx.fill();
                ctx.set_stroke_style_str("#4f6dff");
                ctx.stroke();
            }
            // Front wall ahead
            if self.tile_at(cx + fdx, cy + fdy) == WizTile::Wall {
                ctx.set_fill_style_str(wall_colors[d]);
                ctx.fill_rect(ix, iy, iw, ih);
                ctx.set_stroke_style_str("#5e84ff");
                ctx.stroke_rect(ix, iy, iw, ih);
                // Simple stone brick lines
                ctx.set_stroke_style_str("rgba(0,0,0,0.45)");
                let rows = 4;
                for r in 1..rows {
                    let ly = iy + (ih / rows as f64) * r as f64;
                    ctx.begin_path();
                    ctx.move_to(ix, ly);
                    ctx.line_to(ix + iw, ly);
                    ctx.stroke();
                }
            }
        }

        // Stairs / Chest signifier right in front of viewer
        let here = self.tiles[Self::idx(self.px, self.py)];
        if here == WizTile::StairsDown {
            ctx.set_fill_style_str("rgba(255, 220, 60, 0.25)");
            ctx.fill_rect(vx + 130.0, vy + 210.0, 140.0, 34.0);
            ctx.set_font("bold 14px monospace");
            ctx.set_fill_style_str("#ffd84d");
            let _ = ctx.fill_text("▼ 下り階段 [Enter]", vx + 138.0, vy + 232.0);
        }

        // Monster portrait overlay (Pollinations.ai Flux.1 Schnell!)
        if let Some(ref e) = self.enemy {
            ctx.set_fill_style_str("rgba(0,0,0,0.52)");
            ctx.begin_path();
            let _ = ctx.ellipse(vx + vw * 0.5, vy + 236.0, 74.0, 16.0, 0.0, 0.0, std::f64::consts::TAU);
            ctx.fill();

            let img = match e.kind {
                WizMonsterKind::Slime => &sprites.wiz_slime,
                WizMonsterKind::Goblin => &sprites.wiz_goblin,
                WizMonsterKind::Skeleton => &sprites.wiz_skeleton,
                WizMonsterKind::Wraith => &sprites.wiz_wraith,
                WizMonsterKind::Mage => &sprites.wiz_mage,
                WizMonsterKind::Dragon => &sprites.wiz_dragon,
            };
            let sz = if e.kind == WizMonsterKind::Dragon { 210.0 } else { 180.0 };
            let _ = crate::sprites::SpriteBank::draw_sprite(
                ctx,
                img,
                vx + vw * 0.5,
                vy + 238.0,
                sz,
                sz,
                false,
            );
            // Enemy name & HP bar at top of viewport
            ctx.set_fill_style_str("rgba(10,8,20,0.82)");
            ctx.fill_rect(vx + 60.0, vy + 8.0, 280.0, 32.0);
            ctx.set_stroke_style_str("#ff5c33");
            ctx.stroke_rect(vx + 60.0, vy + 8.0, 280.0, 32.0);
            ctx.set_font("bold 13px monospace");
            ctx.set_fill_style_str("#ffd84d");
            let _ = ctx.fill_text(&format!("{}  HP:{}/{}", e.name, e.hp.max(0), e.max_hp), vx + 74.0, vy + 25.0);
            let r = (e.hp.max(0) as f64 / e.max_hp.max(1) as f64).clamp(0.0, 1.0);
            ctx.set_fill_style_str("#ff3b3b");
            ctx.fill_rect(vx + 72.0, vy + 31.0, 256.0 * r, 5.0);
        }

        ctx.restore();
        ctx.set_stroke_style_str("#54ffff");
        ctx.stroke_rect(vx, vy, vw, vh);

        // --- Right Panel: Automap & Floor Info (x:420..630, y:10..274) ---
        ctx.set_fill_style_str("#080818");
        ctx.fill_rect(420.0, 10.0, 210.0, 264.0);
        ctx.set_stroke_style_str("#54ffff");
        ctx.stroke_rect(420.0, 10.0, 210.0, 264.0);
        ctx.set_font("bold 12px monospace");
        ctx.set_fill_style_str("#ffff54");
        let _ = ctx.fill_text(&format!("WIZ-98  B{}F  [{}]", self.floor, self.dir.label()), 434.0, 28.0);

        // 12x12 Automap
        let mx0 = 436.0;
        let my0 = 38.0;
        let cell = 14.0;
        for y in 0..MAP_H {
            for x in 0..MAP_W {
                let i = Self::idx(x, y);
                if !self.explored[i] {
                    ctx.set_fill_style_str("#050510");
                    ctx.fill_rect(mx0 + x as f64 * cell, my0 + y as f64 * cell, cell - 1.0, cell - 1.0);
                    continue;
                }
                let col = match self.tiles[i] {
                    WizTile::Wall => "#2a3b8c",
                    WizTile::Floor => "#151526",
                    WizTile::StairsDown => "#ffd84d",
                    WizTile::Chest => "#ff8c2e",
                    WizTile::Event => "#54ffff",
                };
                ctx.set_fill_style_str(col);
                ctx.fill_rect(mx0 + x as f64 * cell, my0 + y as f64 * cell, cell - 1.0, cell - 1.0);
            }
        }
        // Player arrow
        let pxm = mx0 + self.px as f64 * cell + cell * 0.5;
        let pym = my0 + self.py as f64 * cell + cell * 0.5;
        ctx.set_fill_style_str("#54ff54");
        ctx.begin_path();
        let _ = ctx.arc(pxm, pym, 4.0, 0.0, std::f64::consts::TAU);
        ctx.fill();

        ctx.set_font("11px monospace");
        ctx.set_fill_style_str("#f0e6d2");
        let _ = ctx.fill_text(&format!("GOLD: {}G", self.gold), 434.0, 226.0);
        let _ = ctx.fill_text(&format!("勝利: {}  最深: B{}F", self.battles_won, self.best_floor), 434.0, 244.0);
        let _ = ctx.fill_text(&format!("EXP: {}/{}", self.exp, self.next_exp), 434.0, 262.0);

        // --- Bottom Panel: Party Status + Log (x:10..630, y:282..390) ---
        ctx.set_fill_style_str("#080818");
        ctx.fill_rect(10.0, 282.0, 620.0, 108.0);
        ctx.set_stroke_style_str("#54ffff");
        ctx.stroke_rect(10.0, 282.0, 620.0, 108.0);

        // 4 Party cards
        for (i, m) in self.party.iter().enumerate() {
            let x = 20.0 + i as f64 * 152.0;
            let col = if m.hp <= 0 { "#ff4d4d" } else { "#54ff54" };
            ctx.set_font("bold 11px monospace");
            ctx.set_fill_style_str("#ffff54");
            let _ = ctx.fill_text(&format!("{} ({}L{})", m.name, m.role, m.lv), x, 298.0);
            ctx.set_fill_style_str(col);
            let _ = ctx.fill_text(&format!("HP:{}/{} MP:{}/{}", m.hp, m.max_hp, m.mp, m.max_mp), x, 313.0);
        }

        // Message log
        ctx.set_stroke_style_str("#2a3b8c");
        ctx.begin_path();
        ctx.move_to(18.0, 320.0);
        ctx.line_to(622.0, 320.0);
        ctx.stroke();

        ctx.set_font("11px monospace");
        for (i, line) in self.logs.iter().enumerate() {
            let y = 335.0 + i as f64 * 14.0;
            ctx.set_fill_style_str(if i + 1 == self.logs.len() { "#ffffff" } else { "#9c9cb0" });
            let _ = ctx.fill_text(line, 20.0, y);
        }

        // Command strip overlay on bottom-right
        let cmd = if self.game_over {
            "[R] 再挑戦  [ESC] 戻る"
        } else if self.victory {
            "★CLEAR! [R] もう一度  [ESC] 戻る"
        } else if self.enemy.is_some() {
            "[1]攻撃 [2]炎魔法 [3]全体回復 [4]逃走"
        } else {
            "[↑W]前進 [←→AD]旋回 [C]休憩 [P]秘薬 [T]町 [>]階段"
        };
        ctx.set_font("bold 11px monospace");
        ctx.set_fill_style_str("#54ffff");
        let _ = ctx.fill_text(cmd, 330.0, 384.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_floor_with_stairs_and_chests() {
        let g = Wiz98::new(42, 1);
        assert!(g.tiles.iter().any(|&t| t == WizTile::StairsDown));
        assert!(g.tiles.iter().any(|&t| t == WizTile::Chest));
        assert!(g.explored[Wiz98::idx(g.px, g.py)]);
    }

    #[test]
    fn turning_and_stepping_works() {
        let mut g = Wiz98::new(7, 1);
        let d0 = g.dir;
        g.turn_right();
        assert_ne!(g.dir, d0);
        g.turn_left();
        assert_eq!(g.dir, d0);
        g.turn_around();
        assert_eq!(g.dir, d0.back());
    }

    #[test]
    fn combat_attack_fire_heal_and_victory_work() {
        let mut g = Wiz98::new(99, 1);
        g.spawn_encounter();
        assert!(g.enemy.is_some());
        g.cmd_fire();
        if g.enemy.is_some() {
            g.party[0].hp = 10;
            g.cmd_heal();
            assert!(g.party[0].hp > 10);
        }
        let mut guard = 0;
        while g.enemy.is_some() && !g.game_over && guard < 20 {
            guard += 1;
            g.cmd_attack();
        }
        assert!(g.enemy.is_none() || g.game_over);
    }

    #[test]
    fn town_facilities_work() {
        let mut g = Wiz98::new(5, 1);
        g.gold = 500;
        let atk0 = g.party[0].atk;
        g.buy_boltac(0);
        assert_eq!(g.party[0].atk, atk0 + 4);
        let p0 = g.potions;
        g.buy_boltac(4);
        assert_eq!(g.potions, p0 + 1);
        let hp0 = g.party[1].max_hp;
        g.train_member(1);
        assert_eq!(g.party[1].max_hp, hp0 + 10);

        g.party[0].hp = 0;
        g.temple_resurrect();
        assert!(g.party[0].hp > 0);

        g.party[0].hp = 5;
        g.party[3].mp = 0;
        g.stay_inn();
        assert_eq!(g.party[0].hp, g.party[0].max_hp);
        assert_eq!(g.party[3].mp, g.party[3].max_mp);
    }

    #[test]
    fn story_and_loot_identify_work() {
        let mut g = Wiz98::new(11, 1);
        assert!(g.tiles.iter().any(|&t| t == WizTile::Event));

        g.gold = 300;
        let item = g.roll_unidentified_item(true);
        assert!(!item.identified);
        g.bag.push(item);
        assert_eq!(g.unidentified_count(), 1);
        let atk_before = g.party[0].atk + g.party[0].max_hp;
        g.identify_next_item();
        assert_eq!(g.unidentified_count(), 0);
        assert!(g.party[0].atk + g.party[0].max_hp >= atk_before);

        // Push a weaker identified item and sell it
        g.bag.push(WizItem {
            name: "錆びた鉄剣",
            slot: WizSlot::Weapon,
            rarity: WizRarity::Common,
            atk_bonus: 1,
            hp_bonus: 0,
            mp_bonus: 0,
            identified: true,
            sell_value: 45,
        });
        let gold_before = g.gold;
        g.sell_bag_extras();
        assert_eq!(g.gold, gold_before + 45);
    }
}
