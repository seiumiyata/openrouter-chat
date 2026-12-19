//! Ver.2: ROGUE-98 NEO — 640x400 PC-98 16-color modern turn-based roguelike.
//! Features: Fog of War (lantern vision), minimap, 3-choice level-up perk draft,
//! active skills with cooldowns, burn/freeze status effects, and persistent high score.

use crate::rogue_classic::Rng;

pub const NEO_W: usize = 32;
pub const NEO_H: usize = 19;
pub const TILE_PX: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeoTile {
    Wall,
    Floor,
    Stairs,
    Torch,
}

impl NeoTile {
    pub fn walkable(self) -> bool {
        !matches!(self, NeoTile::Wall)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeoItemKind {
    Gold(u32),
    Potion,
    RelicAtk,
    RelicHp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeoItem {
    pub x: usize,
    pub y: usize,
    pub kind: NeoItemKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Slime,
    Goblin,
    Skeleton,
    Mage,
    Dragon,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeoEnemy {
    pub x: usize,
    pub y: usize,
    pub kind: EnemyKind,
    pub name: &'static str,
    pub hp: i32,
    pub max_hp: i32,
    pub atk: i32,
    pub exp: u32,
    pub burn_turns: u32,
    pub freeze_turns: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Perk {
    Might,      // ATK +3
    Vitality,   // MaxHP +12 & full heal
    QuickStep,  // Cooldowns -1 (min 2)
    Vampire,    // Heal 3 HP on kill
    FlameBlade, // Apply burn on hit
    FrostSigil, // Frost skill stronger & longer freeze
    Lantern,    // Vision radius +2
    Alchemy,    // +2 Potions & +40G
}

impl Perk {
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Perk::Might => ("剛力", "攻撃力 +3"),
            Perk::Vitality => ("頑丈", "最大HP+12 & 全回復"),
            Perk::QuickStep => ("俊足", "スキルCD短縮"),
            Perk::Vampire => ("吸血", "撃破時 HP+3"),
            Perk::FlameBlade => ("炎の刃", "攻撃時に炎上付与"),
            Perk::FrostSigil => ("氷結印", "凍結ターン+1 & 威力UP"),
            Perk::Lantern => ("ランタン", "視界範囲 +2"),
            Perk::Alchemy => ("錬金術", "回復薬+2 & 40G"),
        }
    }
}

const ALL_PERKS: &[Perk] = &[
    Perk::Might,
    Perk::Vitality,
    Perk::QuickStep,
    Perk::Vampire,
    Perk::FlameBlade,
    Perk::FrostSigil,
    Perk::Lantern,
    Perk::Alchemy,
];

#[derive(Debug, Clone, Copy)]
struct Room {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

impl Room {
    fn center(&self) -> (usize, usize) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
    fn intersects(&self, o: &Room) -> bool {
        self.x < o.x + o.w + 1
            && self.x + self.w + 1 > o.x
            && self.y < o.y + o.h + 1
            && self.y + self.h + 1 > o.y
    }
}

#[derive(Debug, Clone)]
pub struct RogueNeo {
    rng: Rng,
    pub floor: u32,
    pub tiles: Vec<NeoTile>,
    pub visible: Vec<bool>,
    pub explored: Vec<bool>,
    pub px: usize,
    pub py: usize,
    pub face_x: i32,
    pub face_y: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub atk: i32,
    pub lv: u32,
    pub exp: u32,
    pub next_exp: u32,
    pub gold: u32,
    pub kills: u32,
    pub potions: u32,
    pub vision_radius: i32,
    pub cd_spin: u32,
    pub cd_frost: u32,
    pub cd_blink: u32,
    pub cd_reduce: u32,
    pub has_vampire: bool,
    pub has_flame: bool,
    pub frost_bonus: u32,
    pub enemies: Vec<NeoEnemy>,
    pub items: Vec<NeoItem>,
    pub pending_perks: Option<[Perk; 3]>,
    pub logs: Vec<(String, &'static str)>,
    pub game_over: bool,
    pub best_floor: u32,
}

impl RogueNeo {
    pub fn new(seed: u32, best_floor: u32) -> Self {
        let mut g = Self {
            rng: Rng::new(seed),
            floor: 1,
            tiles: vec![NeoTile::Wall; NEO_W * NEO_H],
            visible: vec![false; NEO_W * NEO_H],
            explored: vec![false; NEO_W * NEO_H],
            px: 2,
            py: 2,
            face_x: 1,
            face_y: 0,
            hp: 36,
            max_hp: 36,
            atk: 7,
            lv: 1,
            exp: 0,
            next_exp: 18,
            gold: 0,
            kills: 0,
            potions: 2,
            vision_radius: 5,
            cd_spin: 0,
            cd_frost: 0,
            cd_blink: 0,
            cd_reduce: 0,
            has_vampire: false,
            has_flame: false,
            frost_bonus: 0,
            enemies: Vec::new(),
            items: Vec::new(),
            pending_perks: None,
            logs: vec![
                ("ROGUE-98 NEO 起動！ [1]回転斬り [2]氷結波 [3]疾風".to_string(), "#54ffff"),
                ("階段(黄)を目指して進め。LvUPで3択強化！".to_string(), "#ffff54"),
            ],
            game_over: false,
            best_floor,
        };
        g.generate_floor();
        g
    }

    pub fn restart(&mut self, seed: u32) {
        let best = self.best_floor.max(self.floor);
        *self = Self::new(seed, best);
    }

    fn idx(x: usize, y: usize) -> usize {
        y * NEO_W + x
    }

    fn push_log(&mut self, text: impl Into<String>, color: &'static str) {
        self.logs.push((text.into(), color));
        if self.logs.len() > 4 {
            self.logs.remove(0);
        }
    }

    pub fn generate_floor(&mut self) {
        self.tiles.fill(NeoTile::Wall);
        self.visible.fill(false);
        self.explored.fill(false);
        self.enemies.clear();
        self.items.clear();

        let mut rooms: Vec<Room> = Vec::new();
        for _ in 0..90 {
            if rooms.len() >= 7 {
                break;
            }
            let w = self.rng.range(5, 9);
            let h = self.rng.range(4, 7);
            let x = self.rng.range(1, NEO_W.saturating_sub(w + 1));
            let y = self.rng.range(1, NEO_H.saturating_sub(h + 1));
            let r = Room { x, y, w, h };
            if rooms.iter().any(|o| o.intersects(&r)) {
                continue;
            }
            for ry in r.y..r.y + r.h {
                for rx in r.x..r.x + r.w {
                    self.tiles[Self::idx(rx, ry)] = NeoTile::Floor;
                }
            }
            if let Some(prev) = rooms.last() {
                let (mut x1, mut y1) = prev.center();
                let (x2, y2) = r.center();
                while x1 != x2 {
                    self.tiles[Self::idx(x1, y1)] = NeoTile::Floor;
                    if x1 < x2 { x1 += 1; } else { x1 -= 1; }
                }
                while y1 != y2 {
                    self.tiles[Self::idx(x1, y1)] = NeoTile::Floor;
                    if y1 < y2 { y1 += 1; } else { y1 -= 1; }
                }
            }
            // Place a glowing torch in room corner
            self.tiles[Self::idx(r.x, r.y)] = NeoTile::Torch;
            rooms.push(r);
        }

        if rooms.is_empty() {
            for y in 2..8 {
                for x in 2..10 {
                    self.tiles[Self::idx(x, y)] = NeoTile::Floor;
                }
            }
            rooms.push(Room { x: 2, y: 2, w: 8, h: 6 });
        }

        let (sx, sy) = rooms[0].center();
        self.px = sx;
        self.py = sy;
        let (ex, ey) = rooms.last().unwrap().center();
        self.tiles[Self::idx(ex, ey)] = NeoTile::Stairs;

        for r in rooms.iter().skip(1) {
            let ix = self.rng.range(r.x + 1, (r.x + r.w).saturating_sub(1).max(r.x + 2));
            let iy = self.rng.range(r.y + 1, (r.y + r.h).saturating_sub(1).max(r.y + 2));
            if (ix, iy) != (ex, ey) {
                let roll = self.rng.range(0, 100);
                let kind = if roll < 45 {
                    NeoItemKind::Gold(15 + self.floor * 10 + self.rng.range(0, 20) as u32)
                } else if roll < 75 {
                    NeoItemKind::Potion
                } else if roll < 88 {
                    NeoItemKind::RelicAtk
                } else {
                    NeoItemKind::RelicHp
                };
                self.items.push(NeoItem { x: ix, y: iy, kind });
            }
        }

        let count = (rooms.len().saturating_sub(1)).min(4 + self.floor as usize);
        for i in 0..count {
            let r = rooms[1 + (i % rooms.len().saturating_sub(1).max(1))];
            let mx = self.rng.range(r.x, r.x + r.w);
            let my = self.rng.range(r.y, r.y + r.h);
            if (mx, my) == (self.px, self.py) || self.enemy_at(mx, my).is_some() {
                continue;
            }
            let e = self.spawn_enemy(mx, my);
            self.enemies.push(e);
        }

        if self.floor > self.best_floor {
            self.best_floor = self.floor;
        }
        self.recompute_fov();
    }

    fn spawn_enemy(&mut self, x: usize, y: usize) -> NeoEnemy {
        let f = self.floor as i32;
        let roll = self.rng.range(0, 100);
        let (kind, name, hp, atk, exp) = if self.floor >= 3 && roll > 90 {
            (EnemyKind::Dragon, "レッドドラゴン", 28 + f * 6, 8 + f, 32 + self.floor * 3)
        } else if roll < 35 {
            (EnemyKind::Slime, "スライム", 8 + f * 2, 3 + f, 8 + self.floor)
        } else if roll < 65 {
            (EnemyKind::Goblin, "ゴブリン", 12 + f * 3, 4 + f, 11 + self.floor)
        } else if roll < 86 {
            (EnemyKind::Skeleton, "スケルトン", 16 + f * 3, 5 + f, 15 + self.floor * 2)
        } else {
            (EnemyKind::Mage, "ダークメイジ", 13 + f * 2, 6 + f, 17 + self.floor * 2)
        };
        NeoEnemy {
            x,
            y,
            kind,
            name,
            hp,
            max_hp: hp,
            atk,
            exp,
            burn_turns: 0,
            freeze_turns: 0,
        }
    }

    pub fn recompute_fov(&mut self) {
        self.visible.fill(false);
        let r = self.vision_radius;
        for y in 0..NEO_H {
            for x in 0..NEO_W {
                let dx = x as i32 - self.px as i32;
                let dy = y as i32 - self.py as i32;
                if dx * dx + dy * dy <= r * r {
                    let i = Self::idx(x, y);
                    self.visible[i] = true;
                    self.explored[i] = true;
                }
            }
        }
    }

    fn enemy_at(&self, x: usize, y: usize) -> Option<usize> {
        self.enemies.iter().position(|e| e.x == x && e.y == y)
    }

    pub fn try_move(&mut self, dx: i32, dy: i32) {
        if self.game_over || self.pending_perks.is_some() {
            return;
        }
        self.face_x = dx;
        self.face_y = dy;
        let nx = self.px as i32 + dx;
        let ny = self.py as i32 + dy;
        if nx < 0 || ny < 0 || nx >= NEO_W as i32 || ny >= NEO_H as i32 {
            return;
        }
        let (ux, uy) = (nx as usize, ny as usize);

        if let Some(idx) = self.enemy_at(ux, uy) {
            let dmg = self.atk + self.rng.range(0, 3) as i32;
            self.hit_enemy(idx, dmg, self.has_flame, 0);
            self.end_turn();
            return;
        }

        if !self.tiles[Self::idx(ux, uy)].walkable() {
            return;
        }

        self.px = ux;
        self.py = uy;
        self.auto_pickup();
        if self.tiles[Self::idx(ux, uy)] == NeoTile::Stairs {
            self.push_log("階段の上だ！ [>] / [Enter] で次の階へ", "#ffff54");
        }
        self.recompute_fov();
        self.end_turn();
    }

    fn hit_enemy(&mut self, idx: usize, dmg: i32, apply_burn: bool, apply_freeze: u32) {
        let name = self.enemies[idx].name;
        self.enemies[idx].hp -= dmg;
        if apply_burn {
            self.enemies[idx].burn_turns = 3;
        }
        if apply_freeze > 0 {
            self.enemies[idx].freeze_turns = self.enemies[idx].freeze_turns.max(apply_freeze);
        }
        if self.enemies[idx].hp <= 0 {
            let exp_gain = self.enemies[idx].exp;
            self.enemies.remove(idx);
            self.exp += exp_gain;
            self.kills += 1;
            if self.has_vampire {
                self.hp = (self.hp + 3).min(self.max_hp);
            }
            self.push_log(format!("{name}を撃破！ (+{exp_gain}EXP)"), "#54ff54");
            self.check_level_up();
        } else {
            let mut extra = "";
            if apply_freeze > 0 {
                extra = " [凍結]";
            } else if apply_burn {
                extra = " [炎上]";
            }
            self.push_log(format!("{name}に{dmg}ダメージ{extra}"), "#54ffff");
        }
    }

    fn check_level_up(&mut self) {
        if self.exp >= self.next_exp {
            self.exp -= self.next_exp;
            self.lv += 1;
            self.next_exp = 18 + self.lv * 14;
            self.max_hp += 5;
            self.hp = self.max_hp;
            self.roll_perk_draft();
        }
    }

    fn roll_perk_draft(&mut self) {
        let mut pool = ALL_PERKS.to_vec();
        let mut chosen = [Perk::Might; 3];
        for slot in &mut chosen {
            let i = self.rng.range(0, pool.len());
            *slot = pool.remove(i);
        }
        self.pending_perks = Some(chosen);
        self.push_log(format!("LEVEL UP! Lv{} — [1][2][3]で強化を選択！", self.lv), "#ffff54");
    }

    pub fn choose_perk(&mut self, slot: usize) {
        let Some(perks) = self.pending_perks.take() else {
            return;
        };
        let p = perks[slot.min(2)];
        match p {
            Perk::Might => self.atk += 3,
            Perk::Vitality => {
                self.max_hp += 12;
                self.hp = self.max_hp;
            }
            Perk::QuickStep => self.cd_reduce += 1,
            Perk::Vampire => self.has_vampire = true,
            Perk::FlameBlade => self.has_flame = true,
            Perk::FrostSigil => self.frost_bonus += 1,
            Perk::Lantern => {
                self.vision_radius += 2;
                self.recompute_fov();
            }
            Perk::Alchemy => {
                self.potions += 2;
                self.gold += 40;
            }
        }
        let (title, _) = p.label();
        self.push_log(format!("強化習得: 「{title}」"), "#ffff54");
    }

    fn auto_pickup(&mut self) {
        if let Some(pos) = self.items.iter().position(|i| i.x == self.px && i.y == self.py) {
            let it = self.items.remove(pos);
            match it.kind {
                NeoItemKind::Gold(g) => {
                    self.gold += g;
                    self.push_log(format!("+{g}G 獲得！"), "#ffff54");
                }
                NeoItemKind::Potion => {
                    self.potions += 1;
                    self.push_log("回復薬を拾った！ [q]で使用", "#54ffff");
                }
                NeoItemKind::RelicAtk => {
                    self.atk += 2;
                    self.push_log("力のレリック！ ATK+2", "#ff5454");
                }
                NeoItemKind::RelicHp => {
                    self.max_hp += 8;
                    self.hp = (self.hp + 8).min(self.max_hp);
                    self.push_log("生命のレリック！ 最大HP+8", "#54ff54");
                }
            }
        }
    }

    pub fn skill_spin(&mut self) {
        if self.game_over || self.pending_perks.is_some() {
            return;
        }
        if self.cd_spin > 0 {
            self.push_log(format!("回転斬り CD残り {}", self.cd_spin), "#a8a8a8");
            return;
        }
        let dmg = self.atk + 4 + self.lv as i32;
        let targets: Vec<usize> = self
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                (e.x as i32 - self.px as i32).abs() <= 1 && (e.y as i32 - self.py as i32).abs() <= 1
            })
            .map(|(i, _)| i)
            .collect();
        for i in targets.into_iter().rev() {
            self.hit_enemy(i, dmg, self.has_flame, 0);
        }
        self.cd_spin = 4u32.saturating_sub(self.cd_reduce).max(2);
        self.push_log("スキル: 回転斬り！", "#54ffff");
        self.end_turn();
    }

    pub fn skill_frost(&mut self) {
        if self.game_over || self.pending_perks.is_some() {
            return;
        }
        if self.cd_frost > 0 {
            self.push_log(format!("氷結波 CD残り {}", self.cd_frost), "#a8a8a8");
            return;
        }
        let dmg = 4 + self.lv as i32 * 2 + (self.frost_bonus as i32) * 3;
        let freeze_turns = 2 + self.frost_bonus;
        let targets: Vec<usize> = self
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                (e.x as i32 - self.px as i32).abs() <= 2 && (e.y as i32 - self.py as i32).abs() <= 2
            })
            .map(|(i, _)| i)
            .collect();
        for i in targets.into_iter().rev() {
            self.hit_enemy(i, dmg, false, freeze_turns);
        }
        self.cd_frost = 6u32.saturating_sub(self.cd_reduce).max(2);
        self.push_log("スキル: 氷結波！ 周囲を凍結", "#54ffff");
        self.end_turn();
    }

    pub fn skill_blink(&mut self) {
        if self.game_over || self.pending_perks.is_some() {
            return;
        }
        if self.cd_blink > 0 {
            self.push_log(format!("疾風 CD残り {}", self.cd_blink), "#a8a8a8");
            return;
        }
        for _ in 0..2 {
            let nx = self.px as i32 + self.face_x;
            let ny = self.py as i32 + self.face_y;
            if nx < 0 || ny < 0 || nx >= NEO_W as i32 || ny >= NEO_H as i32 {
                break;
            }
            let (ux, uy) = (nx as usize, ny as usize);
            if !self.tiles[Self::idx(ux, uy)].walkable() {
                break;
            }
            if let Some(i) = self.enemy_at(ux, uy) {
                self.hit_enemy(i, self.atk + 3, self.has_flame, 0);
                break;
            }
            self.px = ux;
            self.py = uy;
            self.auto_pickup();
        }
        self.cd_blink = 5u32.saturating_sub(self.cd_reduce).max(2);
        self.recompute_fov();
        self.push_log("スキル: 疾風ステップ！", "#ffff54");
        self.end_turn();
    }

    pub fn use_potion(&mut self) {
        if self.game_over || self.pending_perks.is_some() {
            return;
        }
        if self.potions == 0 {
            self.push_log("回復薬がない", "#a8a8a8");
            return;
        }
        self.potions -= 1;
        let heal = 18 + (self.lv as i32) * 3;
        self.hp = (self.hp + heal).min(self.max_hp);
        self.push_log(format!("回復薬で HP+{heal}"), "#54ff54");
        self.end_turn();
    }

    pub fn descend(&mut self) {
        if self.game_over || self.pending_perks.is_some() {
            return;
        }
        if self.tiles[Self::idx(self.px, self.py)] == NeoTile::Stairs {
            self.floor += 1;
            self.generate_floor();
            self.push_log(format!("地下 {} 階へ降りた！", self.floor), "#ffff54");
        }
    }

    fn end_turn(&mut self) {
        self.cd_spin = self.cd_spin.saturating_sub(1);
        self.cd_frost = self.cd_frost.saturating_sub(1);
        self.cd_blink = self.cd_blink.saturating_sub(1);

        // Process burn DOT
        let mut burned_kills = 0u32;
        self.enemies.retain_mut(|e| {
            if e.burn_turns > 0 {
                e.hp -= 3;
                e.burn_turns -= 1;
                if e.hp <= 0 {
                    burned_kills += 1;
                    return false;
                }
            }
            true
        });
        if burned_kills > 0 {
            self.kills += burned_kills;
            self.exp += burned_kills * 8;
            self.check_level_up();
        }

        let occupied: Vec<(usize, usize)> = self.enemies.iter().map(|e| (e.x, e.y)).collect();
        let mut total_dmg = 0i32;
        for i in 0..self.enemies.len() {
            if self.enemies[i].freeze_turns > 0 {
                self.enemies[i].freeze_turns -= 1;
                continue;
            }
            let dx = self.px as i32 - self.enemies[i].x as i32;
            let dy = self.py as i32 - self.enemies[i].y as i32;
            let dist = dx.abs() + dy.abs();
            if dist == 1 {
                let d = self.enemies[i].atk.max(1);
                self.hp -= d;
                total_dmg += d;
            } else if dist <= 7 {
                let cands = if dx.abs() >= dy.abs() {
                    [
                        (self.enemies[i].x as i32 + dx.signum(), self.enemies[i].y as i32),
                        (self.enemies[i].x as i32, self.enemies[i].y as i32 + dy.signum()),
                    ]
                } else {
                    [
                        (self.enemies[i].x as i32, self.enemies[i].y as i32 + dy.signum()),
                        (self.enemies[i].x as i32 + dx.signum(), self.enemies[i].y as i32),
                    ]
                };
                for (nx, ny) in cands {
                    if nx < 0 || ny < 0 || nx >= NEO_W as i32 || ny >= NEO_H as i32 {
                        continue;
                    }
                    let (ux, uy) = (nx as usize, ny as usize);
                    if (ux, uy) == (self.px, self.py) {
                        continue;
                    }
                    if self.tiles[Self::idx(ux, uy)].walkable()
                        && !self.enemies.iter().any(|e| e.x == ux && e.y == uy)
                        && !occupied.contains(&(ux, uy))
                    {
                        self.enemies[i].x = ux;
                        self.enemies[i].y = uy;
                        break;
                    }
                }
            }
        }

        if total_dmg > 0 {
            self.push_log(format!("敵の攻撃で {total_dmg} ダメージ！"), "#ff5454");
        }
        if self.hp <= 0 {
            self.hp = 0;
            self.game_over = true;
            if self.floor > self.best_floor {
                self.best_floor = self.floor;
            }
            self.push_log("GAME OVER! [R]で再挑戦 / [ESC]で戻る", "#ff5454");
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw(&self, ctx: &web_sys::CanvasRenderingContext2d, sprites: &crate::sprites::SpriteBank) {
        // Clear 640x400 black background
        ctx.set_fill_style_str("#000000");
        ctx.fill_rect(0.0, 0.0, 640.0, 400.0);

        // Scrolling 32x32 tile camera inside the 512x304 dungeon viewport
        const VIEW_W: f64 = 512.0;
        const VIEW_H: f64 = 304.0;
        const CELL: f64 = 32.0;
        let world_w = NEO_W as f64 * CELL;
        let world_h = NEO_H as f64 * CELL;
        let cam_x = ((self.px as f64 + 0.5) * CELL - VIEW_W * 0.5).clamp(0.0, (world_w - VIEW_W).max(0.0));
        let cam_y = ((self.py as f64 + 0.5) * CELL - VIEW_H * 0.5).clamp(0.0, (world_h - VIEW_H).max(0.0));

        ctx.save();
        ctx.begin_path();
        ctx.rect(0.0, 0.0, VIEW_W, VIEW_H);
        ctx.clip();
        let _ = ctx.translate(-cam_x, -cam_y);

        let x0 = (cam_x / CELL).floor().max(0.0) as usize;
        let y0 = (cam_y / CELL).floor().max(0.0) as usize;
        let x1 = ((cam_x + VIEW_W) / CELL).ceil().min(NEO_W as f64) as usize;
        let y1 = ((cam_y + VIEW_H) / CELL).ceil().min(NEO_H as f64) as usize;

        // Draw textured PC-98 dungeon tiles
        for y in y0..y1 {
            for x in x0..x1 {
                let i = Self::idx(x, y);
                let vis = self.visible[i];
                let exp = self.explored[i];
                if !vis && !exp {
                    continue;
                }
                let px = x as f64 * CELL;
                let py = y as f64 * CELL;
                let h = ((x.wrapping_mul(73856093)) ^ (y.wrapping_mul(19349663))) & 0xFF;

                match self.tiles[i] {
                    NeoTile::Wall => {
                        // Stone brick wall with mortar & PC-98 top highlight bevel
                        ctx.set_fill_style_str(if vis { "#111a4a" } else { "#090c22" });
                        ctx.fill_rect(px, py, CELL, CELL);
                        ctx.set_fill_style_str(if vis { "#24358c" } else { "#121a3f" });
                        ctx.fill_rect(px + 1.0, py + 1.0, 14.0, 9.0);
                        ctx.fill_rect(px + 17.0, py + 1.0, 14.0, 9.0);
                        ctx.fill_rect(px + 1.0, py + 12.0, 8.0, 8.0);
                        ctx.fill_rect(px + 11.0, py + 12.0, 12.0, 8.0);
                        ctx.fill_rect(px + 25.0, py + 12.0, 6.0, 8.0);
                        ctx.fill_rect(px + 1.0, py + 22.0, 14.0, 9.0);
                        ctx.fill_rect(px + 17.0, py + 22.0, 14.0, 9.0);
                        if vis {
                            ctx.set_fill_style_str("#4f6dff");
                            ctx.fill_rect(px + 1.0, py + 1.0, 14.0, 2.0);
                            ctx.fill_rect(px + 17.0, py + 1.0, 14.0, 2.0);
                            ctx.fill_rect(px + 11.0, py + 12.0, 12.0, 1.0);
                            if h < 45 {
                                // Subtle moss speck on wall seam
                                ctx.set_fill_style_str("#2d7a4f");
                                ctx.fill_rect(px + 15.0, py + 20.0, 3.0, 3.0);
                            }
                        }
                    }
                    NeoTile::Floor => {
                        let base = if vis {
                            if (x + y) % 2 == 0 { "#222434" } else { "#1c1e2c" }
                        } else {
                            if (x + y) % 2 == 0 { "#10111a" } else { "#0c0d15" }
                        };
                        ctx.set_fill_style_str(base);
                        ctx.fill_rect(px, py, CELL, CELL);
                        // Subtle flagstone border
                        ctx.set_stroke_style_str(if vis { "#2e3248" } else { "#161826" });
                        ctx.stroke_rect(px + 0.5, py + 0.5, CELL - 1.0, CELL - 1.0);
                        if vis {
                            if h % 7 == 0 {
                                // Small stone crack
                                ctx.set_fill_style_str("#141520");
                                ctx.fill_rect(px + 8.0, py + 12.0, 6.0, 1.0);
                                ctx.fill_rect(px + 13.0, py + 13.0, 3.0, 2.0);
                            } else if h % 11 == 0 {
                                // Tiny pebble/moss cluster
                                ctx.set_fill_style_str("#3a4258");
                                ctx.fill_rect(px + 22.0, py + 21.0, 3.0, 2.0);
                                ctx.fill_rect(px + 20.0, py + 23.0, 2.0, 2.0);
                            } else {
                                ctx.set_fill_style_str("#2c3044");
                                ctx.fill_rect(px + 15.0, py + 15.0, 2.0, 2.0);
                            }
                        }
                    }
                    NeoTile::Stairs => {
                        ctx.set_fill_style_str("#2e2910");
                        ctx.fill_rect(px, py, CELL, CELL);
                        ctx.set_stroke_style_str("#ffd84d");
                        ctx.stroke_rect(px + 2.0, py + 2.0, CELL - 4.0, CELL - 4.0);
                        for step in 0..4 {
                            let sy = py + 5.0 + step as f64 * 6.0;
                            let sw = CELL - 8.0 - step as f64 * 4.0;
                            ctx.set_fill_style_str(if step % 2 == 0 { "#ffd84d" } else { "#b88a1e" });
                            ctx.fill_rect(px + 4.0 + step as f64 * 2.0, sy, sw, 4.0);
                        }
                    }
                    NeoTile::Torch => {
                        ctx.set_fill_style_str(if vis { "#2b1d0c" } else { "#140e06" });
                        ctx.fill_rect(px, py, CELL, CELL);
                        if vis {
                            ctx.set_fill_style_str("rgba(255, 190, 60, 0.22)");
                            ctx.begin_path();
                            let _ = ctx.arc(px + 16.0, py + 14.0, 38.0, 0.0, std::f64::consts::TAU);
                            ctx.fill();
                        }
                        // Torch stand & flame
                        ctx.set_fill_style_str("#7a4414");
                        ctx.fill_rect(px + 14.0, py + 14.0, 4.0, 12.0);
                        ctx.set_fill_style_str("#ff8822");
                        ctx.fill_rect(px + 11.0, py + 7.0, 10.0, 8.0);
                        ctx.set_fill_style_str(if vis { "#ffff66" } else { "#997700" });
                        ctx.fill_rect(px + 13.0, py + 5.0, 6.0, 7.0);
                    }
                }
            }
        }

        // Draw items (larger & glowing)
        for it in &self.items {
            if !self.visible[Self::idx(it.x, it.y)] {
                continue;
            }
            let px = it.x as f64 * CELL;
            let py = it.y as f64 * CELL;
            match it.kind {
                NeoItemKind::Gold(_) => {
                    ctx.set_fill_style_str("rgba(255, 220, 60, 0.22)");
                    ctx.begin_path();
                    let _ = ctx.arc(px + 16.0, py + 18.0, 11.0, 0.0, std::f64::consts::TAU);
                    ctx.fill();
                    ctx.set_fill_style_str("#ffdd44");
                    ctx.fill_rect(px + 9.0, py + 13.0, 14.0, 10.0);
                    ctx.set_fill_style_str("#aa7700");
                    ctx.fill_rect(px + 11.0, py + 15.0, 10.0, 6.0);
                }
                NeoItemKind::Potion => {
                    ctx.set_fill_style_str("rgba(80, 240, 255, 0.22)");
                    ctx.begin_path();
                    let _ = ctx.arc(px + 16.0, py + 17.0, 12.0, 0.0, std::f64::consts::TAU);
                    ctx.fill();
                    ctx.set_fill_style_str("#54ffff");
                    ctx.fill_rect(px + 10.0, py + 12.0, 12.0, 13.0);
                    ctx.set_fill_style_str("#ffffff");
                    ctx.fill_rect(px + 12.0, py + 7.0, 8.0, 5.0);
                    ctx.set_fill_style_str("#aaffff");
                    ctx.fill_rect(px + 12.0, py + 14.0, 3.0, 5.0);
                }
                NeoItemKind::RelicAtk => {
                    ctx.set_fill_style_str("rgba(255, 80, 80, 0.28)");
                    ctx.begin_path();
                    let _ = ctx.arc(px + 16.0, py + 16.0, 13.0, 0.0, std::f64::consts::TAU);
                    ctx.fill();
                    ctx.set_fill_style_str("#ff4d4d");
                    ctx.fill_rect(px + 8.0, py + 8.0, 16.0, 16.0);
                    ctx.set_fill_style_str("#ffd24d");
                    ctx.stroke_rect(px + 8.0, py + 8.0, 16.0, 16.0);
                }
                NeoItemKind::RelicHp => {
                    ctx.set_fill_style_str("rgba(80, 255, 110, 0.28)");
                    ctx.begin_path();
                    let _ = ctx.arc(px + 16.0, py + 16.0, 13.0, 0.0, std::f64::consts::TAU);
                    ctx.fill();
                    ctx.set_fill_style_str("#4dff77");
                    ctx.fill_rect(px + 8.0, py + 8.0, 16.0, 16.0);
                    ctx.set_fill_style_str("#ffffff");
                    ctx.stroke_rect(px + 8.0, py + 8.0, 16.0, 16.0);
                }
            }
        }

        // Draw enemies (larger PC-98 pixel-art sprites w/ grounded shadows)
        for e in &self.enemies {
            if !self.visible[Self::idx(e.x, e.y)] {
                continue;
            }
            let px = e.x as f64 * CELL;
            let py = e.y as f64 * CELL;
            ctx.set_fill_style_str("rgba(0,0,0,0.45)");
            ctx.begin_path();
            let _ = ctx.ellipse(px + 16.0, py + 28.0, 11.0, 4.5, 0.0, 0.0, std::f64::consts::TAU);
            ctx.fill();

            let (img, sz) = match e.kind {
                EnemyKind::Slime => (&sprites.neo_slime, 34.0),
                EnemyKind::Goblin => (&sprites.neo_goblin, 38.0),
                EnemyKind::Skeleton => (&sprites.neo_skeleton, 38.0),
                EnemyKind::Mage => (&sprites.neo_mage, 40.0),
                EnemyKind::Dragon => (&sprites.neo_dragon, 48.0),
            };
            let drew = crate::sprites::SpriteBank::draw_sprite(
                ctx,
                img,
                px + CELL * 0.5,
                py + CELL,
                sz,
                sz,
                true,
            );
            if !drew {
                ctx.set_fill_style_str("#ff5454");
                ctx.fill_rect(px + 6.0, py + 6.0, 20.0, 20.0);
            }
            if e.freeze_turns > 0 {
                ctx.set_stroke_style_str("#54ffff");
                ctx.stroke_rect(px + 2.0, py + 2.0, CELL - 4.0, CELL - 4.0);
            } else if e.burn_turns > 0 {
                ctx.set_stroke_style_str("#ff8800");
                ctx.stroke_rect(px + 2.0, py + 2.0, CELL - 4.0, CELL - 4.0);
            }
            let ratio = (e.hp.max(0) as f64) / (e.max_hp.max(1) as f64);
            ctx.set_fill_style_str("#2a0000");
            ctx.fill_rect(px + 3.0, py - 5.0, CELL - 6.0, 4.0);
            ctx.set_fill_style_str("#ff3b3b");
            ctx.fill_rect(px + 3.0, py - 5.0, (CELL - 6.0) * ratio, 4.0);
        }

        // Draw player (BIG crisp PC-98 pixel-art hero)
        let ppx = self.px as f64 * CELL;
        let ppy = self.py as f64 * CELL;
        ctx.set_fill_style_str("rgba(0,0,0,0.5)");
        ctx.begin_path();
        let _ = ctx.ellipse(ppx + 16.0, ppy + 29.0, 12.0, 5.0, 0.0, 0.0, std::f64::consts::TAU);
        ctx.fill();
        let hero_drew = crate::sprites::SpriteBank::draw_sprite(
            ctx,
            &sprites.neo_hero,
            ppx + CELL * 0.5,
            ppy + CELL,
            40.0,
            40.0,
            true,
        );
        if !hero_drew {
            ctx.set_fill_style_str(if self.game_over { "#ff5454" } else { "#54ffff" });
            ctx.fill_rect(ppx + 5.0, ppy + 5.0, 22.0, 22.0);
        }
        if self.game_over {
            ctx.set_stroke_style_str("#ff3b3b");
            ctx.stroke_rect(ppx + 1.0, ppy + 1.0, CELL - 2.0, CELL - 2.0);
        }

        ctx.restore();

        // Viewport frame border
        ctx.set_stroke_style_str("#5454ff");
        ctx.stroke_rect(0.5, 0.5, VIEW_W - 1.0, VIEW_H - 1.0);

        // Right-side PC-98 HUD panel (x: 512..640)
        ctx.set_fill_style_str("#000044");
        ctx.fill_rect(512.0, 0.0, 128.0, 400.0);
        ctx.set_stroke_style_str("#54ffff");
        ctx.stroke_rect(513.0, 1.0, 126.0, 398.0);

        ctx.set_font("bold 12px monospace");
        ctx.set_fill_style_str("#ffff54");
        let _ = ctx.fill_text(&format!("ROGUE-98 NEO"), 522.0, 20.0);
        ctx.set_fill_style_str("#ffffff");
        let _ = ctx.fill_text(&format!("B{}F  BEST:{}", self.floor, self.best_floor), 522.0, 40.0);
        let _ = ctx.fill_text(&format!("LV:{}  ATK:{}", self.lv, self.atk), 522.0, 58.0);
        let _ = ctx.fill_text(&format!("HP: {}/{}", self.hp, self.max_hp), 522.0, 78.0);
        let hp_r = (self.hp.max(0) as f64) / (self.max_hp.max(1) as f64);
        ctx.set_fill_style_str("#222222");
        ctx.fill_rect(522.0, 84.0, 108.0, 8.0);
        ctx.set_fill_style_str("#54ff54");
        ctx.fill_rect(522.0, 84.0, 108.0 * hp_r, 8.0);

        ctx.set_fill_style_str("#54ffff");
        let _ = ctx.fill_text(&format!("EXP:{}/{}", self.exp, self.next_exp), 522.0, 110.0);
        ctx.set_fill_style_str("#ffff54");
        let _ = ctx.fill_text(&format!("GOLD: {}G", self.gold), 522.0, 128.0);
        ctx.set_fill_style_str("#ffffff");
        let _ = ctx.fill_text(&format!("KILL: {}  !:{}", self.kills, self.potions), 522.0, 146.0);

        // Skills
        ctx.set_fill_style_str("#ffff54");
        let _ = ctx.fill_text("[SKILLS]", 522.0, 174.0);
        ctx.set_fill_style_str(if self.cd_spin == 0 { "#54ff54" } else { "#a8a8a8" });
        let _ = ctx.fill_text(&format!("1:回転斬 CD{}", self.cd_spin), 522.0, 192.0);
        ctx.set_fill_style_str(if self.cd_frost == 0 { "#54ffff" } else { "#a8a8a8" });
        let _ = ctx.fill_text(&format!("2:氷結波 CD{}", self.cd_frost), 522.0, 210.0);
        ctx.set_fill_style_str(if self.cd_blink == 0 { "#ffff54" } else { "#a8a8a8" });
        let _ = ctx.fill_text(&format!("3:疾風   CD{}", self.cd_blink), 522.0, 228.0);
        ctx.set_fill_style_str("#54ffff");
        let _ = ctx.fill_text("q:薬  >:階段", 522.0, 248.0);
        ctx.set_fill_style_str("#a8a8a8");
        let _ = ctx.fill_text("R:再挑戦 ESC:戻", 522.0, 266.0);

        // Minimap (32x19 scaled 3px)
        let mm_x = 528.0;
        let mm_y = 290.0;
        ctx.set_fill_style_str("#000000");
        ctx.fill_rect(mm_x - 2.0, mm_y - 2.0, NEO_W as f64 * 3.0 + 4.0, NEO_H as f64 * 3.0 + 4.0);
        for y in 0..NEO_H {
            for x in 0..NEO_W {
                let i = Self::idx(x, y);
                if !self.explored[i] {
                    continue;
                }
                let col = match self.tiles[i] {
                    NeoTile::Wall => "#334488",
                    NeoTile::Floor | NeoTile::Torch => "#7788aa",
                    NeoTile::Stairs => "#ffff54",
                };
                ctx.set_fill_style_str(col);
                ctx.fill_rect(mm_x + x as f64 * 3.0, mm_y + y as f64 * 3.0, 3.0, 3.0);
            }
        }
        ctx.set_fill_style_str("#54ffff");
        ctx.fill_rect(mm_x + self.px as f64 * 3.0, mm_y + self.py as f64 * 3.0, 3.0, 3.0);

        // Bottom message log (y: 304..400, x: 0..512)
        ctx.set_fill_style_str("#000022");
        ctx.fill_rect(0.0, 304.0, 512.0, 96.0);
        ctx.set_stroke_style_str("#5454ff");
        ctx.stroke_rect(1.0, 305.0, 510.0, 94.0);
        ctx.set_font("12px monospace");
        for (i, (text, col)) in self.logs.iter().enumerate() {
            ctx.set_fill_style_str(col);
            let _ = ctx.fill_text(text, 10.0, 326.0 + i as f64 * 19.0);
        }

        // Level-up 3-choice perk overlay
        if let Some(perks) = self.pending_perks {
            ctx.set_fill_style_str("rgba(0, 0, 32, 0.92)");
            ctx.fill_rect(76.0, 88.0, 360.0, 154.0);
            ctx.set_stroke_style_str("#ffff54");
            ctx.stroke_rect(76.0, 88.0, 360.0, 154.0);
            ctx.set_font("bold 14px monospace");
            ctx.set_fill_style_str("#ffff54");
            let _ = ctx.fill_text("LEVEL UP! 強化を選択 ([1][2][3])", 96.0, 114.0);
            ctx.set_font("13px monospace");
            for (i, p) in perks.iter().enumerate() {
                let (name, desc) = p.label();
                ctx.set_fill_style_str("#54ffff");
                let _ = ctx.fill_text(&format!("[{}] {} : {}", i + 1, name, desc), 96.0, 148.0 + i as f64 * 30.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_floor_with_fov_and_stairs() {
        let g = RogueNeo::new(123, 1);
        assert!(g.tiles[RogueNeo::idx(g.px, g.py)].walkable());
        assert!(g.visible[RogueNeo::idx(g.px, g.py)]);
        assert!(g.tiles.iter().any(|t| *t == NeoTile::Stairs));
    }

    #[test]
    fn perk_draft_applies_selected_perk() {
        let mut g = RogueNeo::new(7, 1);
        let atk_before = g.atk;
        g.pending_perks = Some([Perk::Might, Perk::Vitality, Perk::Alchemy]);
        g.choose_perk(0);
        assert!(g.pending_perks.is_none());
        assert_eq!(g.atk, atk_before + 3);
    }

    #[test]
    fn frost_skill_freezes_nearby_enemy() {
        let mut g = RogueNeo::new(9, 1);
        g.enemies.clear();
        g.enemies.push(NeoEnemy {
            x: g.px + 1,
            y: g.py,
            kind: EnemyKind::Slime,
            name: "スライム",
            hp: 50,
            max_hp: 50,
            atk: 1,
            exp: 5,
            burn_turns: 0,
            freeze_turns: 0,
        });
        g.skill_frost();
        assert!(!g.enemies.is_empty());
        assert!(g.enemies[0].freeze_turns > 0);
        assert!(g.cd_frost > 0);
    }
}
