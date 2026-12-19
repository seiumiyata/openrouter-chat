//! Ver.1: CLASSIC ROGUE — faithful 80x25 ASCII turn-based roguelike.
//! Fits neatly inside rows 1..=22 of the PC-98 terminal buffer.

use crate::screen::{Color, TextBuffer};

pub const MAP_W: usize = 78;
pub const MAP_H: usize = 19;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Void,
    WallH,
    WallV,
    Floor,
    Corridor,
    StairsDown,
}

impl Tile {
    pub fn is_walkable(self) -> bool {
        matches!(self, Tile::Floor | Tile::Corridor | Tile::StairsDown)
    }

    pub fn glyph(self) -> (char, Color) {
        match self {
            Tile::Void => (' ', Color::Black),
            Tile::WallH => ('-', Color::DimWhite),
            Tile::WallV => ('|', Color::DimWhite),
            Tile::Floor => ('.', Color::DimWhite),
            Tile::Corridor => ('#', Color::Blue),
            Tile::StairsDown => ('>', Color::Yellow),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Gold(u32),
    Potion,
    Scroll,
    Food,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub x: usize,
    pub y: usize,
    pub kind: ItemKind,
}

impl Item {
    pub fn glyph(&self) -> (char, Color) {
        match self.kind {
            ItemKind::Gold(_) => ('$', Color::Yellow),
            ItemKind::Potion => ('!', Color::Cyan),
            ItemKind::Scroll => ('?', Color::Magenta),
            ItemKind::Food => ('%', Color::Green),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enemy {
    pub x: usize,
    pub y: usize,
    pub glyph: char,
    pub name: &'static str,
    pub hp: i32,
    pub atk: i32,
    pub exp: u32,
    pub color: Color,
}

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

    fn intersects(&self, other: &Room) -> bool {
        self.x < other.x + other.w + 1
            && self.x + self.w + 1 > other.x
            && self.y < other.y + other.h + 1
            && self.y + self.h + 1 > other.y
    }
}

#[derive(Debug, Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x9E37_79B9 } else { seed })
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    pub fn range(&mut self, lo: usize, hi_exclusive: usize) -> usize {
        if hi_exclusive <= lo {
            return lo;
        }
        lo + (self.next_u32() as usize % (hi_exclusive - lo))
    }
}

#[derive(Debug, Clone)]
pub struct ClassicRogue {
    rng: Rng,
    pub floor: u32,
    pub map: Vec<Tile>,
    pub px: usize,
    pub py: usize,
    pub hp: i32,
    pub max_hp: i32,
    pub atk: i32,
    pub lv: u32,
    pub exp: u32,
    pub next_exp: u32,
    pub gold: u32,
    pub food: i32,
    pub potions: u32,
    pub scrolls: u32,
    pub rations: u32,
    pub enemies: Vec<Enemy>,
    pub items: Vec<Item>,
    pub msg: String,
    pub msg_color: Color,
    pub game_over: bool,
    pub turns: u32,
}

impl ClassicRogue {
    pub fn new(seed: u32) -> Self {
        let mut game = Self {
            rng: Rng::new(seed),
            floor: 1,
            map: vec![Tile::Void; MAP_W * MAP_H],
            px: 1,
            py: 1,
            hp: 24,
            max_hp: 24,
            atk: 5,
            lv: 1,
            exp: 0,
            next_exp: 15,
            gold: 0,
            food: 100,
            potions: 1,
            scrolls: 1,
            rations: 1,
            enemies: Vec::new(),
            items: Vec::new(),
            msg: "迷宮へ足を踏み入れた。階段(>)を目指せ！".to_string(),
            msg_color: Color::Cyan,
            game_over: false,
            turns: 0,
        };
        game.generate_floor();
        game
    }

    pub fn restart(&mut self, seed: u32) {
        *self = Self::new(seed);
    }

    fn idx(x: usize, y: usize) -> usize {
        y * MAP_W + x
    }

    fn get(&self, x: usize, y: usize) -> Tile {
        if x >= MAP_W || y >= MAP_H {
            return Tile::Void;
        }
        self.map[Self::idx(x, y)]
    }

    fn set(&mut self, x: usize, y: usize, t: Tile) {
        if x < MAP_W && y < MAP_H {
            self.map[Self::idx(x, y)] = t;
        }
    }

    pub fn generate_floor(&mut self) {
        self.map.fill(Tile::Void);
        self.enemies.clear();
        self.items.clear();

        let mut rooms: Vec<Room> = Vec::new();
        for _ in 0..80 {
            if rooms.len() >= 8 {
                break;
            }
            let w = self.rng.range(7, 15);
            let h = self.rng.range(4, 7);
            let x = self.rng.range(1, MAP_W.saturating_sub(w + 1));
            let y = self.rng.range(1, MAP_H.saturating_sub(h + 1));
            let cand = Room { x, y, w, h };
            if rooms.iter().any(|r| r.intersects(&cand)) {
                continue;
            }
            self.carve_room(&cand);
            if let Some(prev) = rooms.last() {
                let (x1, y1) = prev.center();
                let (x2, y2) = cand.center();
                self.carve_corridor(x1, y1, x2, y2);
            }
            rooms.push(cand);
        }

        if rooms.is_empty() {
            let fallback = Room { x: 4, y: 4, w: 12, h: 6 };
            self.carve_room(&fallback);
            rooms.push(fallback);
        }

        let (sx, sy) = rooms[0].center();
        self.px = sx;
        self.py = sy;

        let (ex, ey) = rooms.last().unwrap().center();
        self.set(ex, ey, Tile::StairsDown);

        // Spawn items across rooms
        for r in rooms.iter().skip(1) {
            let roll = self.rng.range(0, 100);
            let ix = self.rng.range(r.x + 1, r.x + r.w - 1);
            let iy = self.rng.range(r.y + 1, r.y + r.h - 1);
            if (ix, iy) == (ex, ey) {
                continue;
            }
            let kind = if roll < 42 {
                ItemKind::Gold(10 + (self.floor * 8) + self.rng.range(0, 20) as u32)
            } else if roll < 68 {
                ItemKind::Potion
            } else if roll < 86 {
                ItemKind::Food
            } else {
                ItemKind::Scroll
            };
            self.items.push(Item { x: ix, y: iy, kind });
        }

        // Spawn enemies across rooms
        let enemy_count = (rooms.len().saturating_sub(1)).min(4 + self.floor as usize);
        for i in 0..enemy_count {
            let r = rooms[1 + (i % (rooms.len().saturating_sub(1)).max(1))];
            let mx = self.rng.range(r.x + 1, r.x + r.w - 1);
            let my = self.rng.range(r.y + 1, r.y + r.h - 1);
            if (mx, my) == (self.px, self.py) || self.enemy_at(mx, my).is_some() {
                continue;
            }
            let enemy = self.spawn_enemy(mx, my);
            self.enemies.push(enemy);
        }
    }

    fn spawn_enemy(&mut self, x: usize, y: usize) -> Enemy {
        let f = self.floor as i32;
        match self.rng.range(0, 100) {
            0..=44 => Enemy {
                x,
                y,
                glyph: 'g',
                name: "ゴブリン",
                hp: 6 + f * 2,
                atk: 2 + f,
                exp: 6 + self.floor,
                color: Color::Green,
            },
            45..=74 => Enemy {
                x,
                y,
                glyph: 's',
                name: "ヘビ",
                hp: 5 + f * 2,
                atk: 3 + f,
                exp: 7 + self.floor,
                color: Color::Yellow,
            },
            75..=92 => Enemy {
                x,
                y,
                glyph: 'o',
                name: "オーク",
                hp: 11 + f * 3,
                atk: 4 + f,
                exp: 11 + self.floor * 2,
                color: Color::Red,
            },
            _ => Enemy {
                x,
                y,
                glyph: 'T',
                name: "トロール",
                hp: 18 + f * 4,
                atk: 6 + f,
                exp: 18 + self.floor * 2,
                color: Color::Magenta,
            },
        }
    }

    fn carve_room(&mut self, r: &Room) {
        for y in r.y..(r.y + r.h) {
            for x in r.x..(r.x + r.w) {
                let is_top_or_bot = y == r.y || y == r.y + r.h - 1;
                let is_left_or_right = x == r.x || x == r.x + r.w - 1;
                if is_top_or_bot {
                    self.set(x, y, Tile::WallH);
                } else if is_left_or_right {
                    self.set(x, y, Tile::WallV);
                } else {
                    self.set(x, y, Tile::Floor);
                }
            }
        }
    }

    fn carve_corridor(&mut self, mut x1: usize, mut y1: usize, x2: usize, y2: usize) {
        while x1 != x2 {
            if !self.get(x1, y1).is_walkable() {
                self.set(x1, y1, Tile::Corridor);
            }
            if x1 < x2 {
                x1 += 1;
            } else {
                x1 -= 1;
            }
        }
        while y1 != y2 {
            if !self.get(x1, y1).is_walkable() {
                self.set(x1, y1, Tile::Corridor);
            }
            if y1 < y2 {
                y1 += 1;
            } else {
                y1 -= 1;
            }
        }
    }

    fn enemy_at(&self, x: usize, y: usize) -> Option<usize> {
        self.enemies.iter().position(|e| e.x == x && e.y == y)
    }

    pub fn try_move(&mut self, dx: i32, dy: i32) {
        if self.game_over {
            return;
        }
        let nx = self.px as i32 + dx;
        let ny = self.py as i32 + dy;
        if nx < 0 || ny < 0 || nx >= MAP_W as i32 || ny >= MAP_H as i32 {
            return;
        }
        let (nx, ny) = (nx as usize, ny as usize);

        if let Some(eidx) = self.enemy_at(nx, ny) {
            self.attack_enemy(eidx);
            self.end_turn();
            return;
        }

        if !self.get(nx, ny).is_walkable() {
            return;
        }

        self.px = nx;
        self.py = ny;
        self.pickup_item_here();
        self.end_turn();
    }

    fn attack_enemy(&mut self, eidx: usize) {
        let dmg = (self.atk + self.rng.range(0, 3) as i32).max(1);
        let name = self.enemies[eidx].name;
        self.enemies[eidx].hp -= dmg;
        if self.enemies[eidx].hp <= 0 {
            let exp_gain = self.enemies[eidx].exp;
            self.enemies.remove(eidx);
            self.exp += exp_gain;
            self.msg = format!("{name} に {dmg} ダメージ！ 倒した！ (+{exp_gain} EXP)");
            self.msg_color = Color::Green;
            self.check_level_up();
        } else {
            self.msg = format!("{name} に {dmg} のダメージ！");
            self.msg_color = Color::Cyan;
        }
    }

    fn check_level_up(&mut self) {
        while self.exp >= self.next_exp {
            self.exp -= self.next_exp;
            self.lv += 1;
            self.next_exp = 15 + self.lv * 12;
            self.max_hp += 6;
            self.hp = self.max_hp;
            self.atk += 2;
            self.msg = format!("レベル {} に上がった！ HP全回復 & ATK+2", self.lv);
            self.msg_color = Color::Yellow;
        }
    }

    fn pickup_item_here(&mut self) {
        if let Some(pos) = self.items.iter().position(|i| i.x == self.px && i.y == self.py) {
            let item = self.items.remove(pos);
            match item.kind {
                ItemKind::Gold(g) => {
                    self.gold += g;
                    self.msg = format!("金貨 {g}G を拾った！");
                    self.msg_color = Color::Yellow;
                }
                ItemKind::Potion => {
                    self.potions += 1;
                    self.msg = "回復薬(!)を拾った！ [q]キーで使用".to_string();
                    self.msg_color = Color::Cyan;
                }
                ItemKind::Scroll => {
                    self.scrolls += 1;
                    self.msg = "雷の巻物(?)を拾った！ [r]キーで使用".to_string();
                    self.msg_color = Color::Magenta;
                }
                ItemKind::Food => {
                    self.rations += 1;
                    self.msg = "食料(%)を拾った！ [e]キーで使用".to_string();
                    self.msg_color = Color::Green;
                }
            }
        }
    }

    pub fn descend(&mut self) {
        if self.game_over {
            return;
        }
        if self.get(self.px, self.py) == Tile::StairsDown {
            self.floor += 1;
            self.generate_floor();
            self.msg = format!("地下 {} 階へ降りた...", self.floor);
            self.msg_color = Color::Yellow;
        } else {
            self.msg = "ここには下り階段(>)がない。".to_string();
            self.msg_color = Color::DimWhite;
        }
    }

    pub fn use_potion(&mut self) {
        if self.game_over {
            return;
        }
        if self.potions == 0 {
            self.msg = "回復薬を持っていない。".to_string();
            self.msg_color = Color::DimWhite;
            return;
        }
        self.potions -= 1;
        let heal = 14 + (self.lv as i32) * 2;
        self.hp = (self.hp + heal).min(self.max_hp);
        self.msg = format!("回復薬を飲んだ！ HPが {heal} 回復！");
        self.msg_color = Color::Green;
        self.end_turn();
    }

    pub fn use_scroll(&mut self) {
        if self.game_over {
            return;
        }
        if self.scrolls == 0 {
            self.msg = "巻物を持っていない。".to_string();
            self.msg_color = Color::DimWhite;
            return;
        }
        self.scrolls -= 1;
        let mut killed = 0u32;
        let dmg = 10 + (self.lv as i32) * 3;
        let px = self.px as i32;
        let py = self.py as i32;
        let mut exp_total = 0u32;
        self.enemies.retain_mut(|e| {
            let dist = (e.x as i32 - px).abs() + (e.y as i32 - py).abs();
            if dist <= 6 {
                e.hp -= dmg;
                if e.hp <= 0 {
                    killed += 1;
                    exp_total += e.exp;
                    return false;
                }
            }
            true
        });
        self.exp += exp_total;
        self.msg = format!("雷の巻物！ 周囲に {dmg} ダメージ ({killed}体撃破)");
        self.msg_color = Color::Magenta;
        self.check_level_up();
        self.end_turn();
    }

    pub fn eat_food(&mut self) {
        if self.game_over {
            return;
        }
        if self.rations == 0 {
            self.msg = "食料を持っていない。".to_string();
            self.msg_color = Color::DimWhite;
            return;
        }
        self.rations -= 1;
        self.food = (self.food + 60).min(100);
        self.msg = "食料を食べた。満腹度が回復した！".to_string();
        self.msg_color = Color::Green;
        self.end_turn();
    }

    fn end_turn(&mut self) {
        self.turns += 1;
        if self.turns % 3 == 0 {
            self.food -= 1;
            if self.food <= 0 {
                self.food = 0;
                self.hp -= 1;
                self.msg = "空腹で倒れそうだ... HP-1！ ([e]で食料)".to_string();
                self.msg_color = Color::Red;
            }
        }

        // Move enemies toward player if within sight range
        let occupied: Vec<(usize, usize)> = self.enemies.iter().map(|e| (e.x, e.y)).collect();
        let mut dmg_taken = 0i32;
        let mut attacker_name = "";
        for i in 0..self.enemies.len() {
            let (ex, ey) = (self.enemies[i].x as i32, self.enemies[i].y as i32);
            let dx = self.px as i32 - ex;
            let dy = self.py as i32 - ey;
            let dist = dx.abs() + dy.abs();
            if dist == 1 {
                let d = (self.enemies[i].atk - 1).max(1) + (self.rng.range(0, 2) as i32);
                self.hp -= d;
                dmg_taken += d;
                attacker_name = self.enemies[i].name;
            } else if dist <= 8 {
                let step_x = dx.signum();
                let step_y = dy.signum();
                let cands = if dx.abs() >= dy.abs() {
                    [(ex + step_x, ey), (ex, ey + step_y)]
                } else {
                    [(ex, ey + step_y), (ex + step_x, ey)]
                };
                for (nx, ny) in cands {
                    if nx < 0 || ny < 0 || nx >= MAP_W as i32 || ny >= MAP_H as i32 {
                        continue;
                    }
                    let (ux, uy) = (nx as usize, ny as usize);
                    if (ux, uy) == (self.px, self.py) {
                        continue;
                    }
                    if self.get(ux, uy).is_walkable()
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

        if dmg_taken > 0 {
            self.msg = format!("{attacker_name} の反撃！ {dmg_taken} ダメージを受けた！");
            self.msg_color = Color::Red;
        }

        if self.hp <= 0 {
            self.hp = 0;
            self.game_over = true;
            self.msg = format!(
                "GAME OVER! B{}F で力尽きた (GOLD:{}G) — [R]で再挑戦",
                self.floor, self.gold
            );
            self.msg_color = Color::Red;
        }
    }

    /// Renders the classic rogue game directly onto rows 1..=22 of the 80x25 TextBuffer.
    pub fn render(&self, buf: &mut TextBuffer) {
        buf.put_field(1, 1, 78, &self.msg, self.msg_color, Color::Black);

        for y in 0..MAP_H {
            for x in 0..MAP_W {
                let (ch, col) = self.get(x, y).glyph();
                buf.set_cell(2 + y, 1 + x, ch, col, Color::Black);
            }
        }

        for item in &self.items {
            let (ch, col) = item.glyph();
            buf.set_cell(2 + item.y, 1 + item.x, ch, col, Color::Black);
        }

        for enemy in &self.enemies {
            buf.set_cell(2 + enemy.y, 1 + enemy.x, enemy.glyph, enemy.color, Color::Black);
        }

        let player_color = if self.game_over { Color::Red } else { Color::White };
        buf.set_cell(2 + self.py, 1 + self.px, '@', player_color, Color::Black);

        let stats = format!(
            "B{}F HP:{}/{} ATK:{} LV:{} EXP:{}/{} FOOD:{}% G:{} !:{} ?:{} %:{}",
            self.floor,
            self.hp,
            self.max_hp,
            self.atk,
            self.lv,
            self.exp,
            self.next_exp,
            self.food,
            self.gold,
            self.potions,
            self.scrolls,
            self.rations
        );
        buf.put_field(21, 1, 78, &stats, Color::Yellow, Color::Black);
        buf.put_field(
            22,
            1,
            78,
            "hjkl/矢印:移動  >:階段  q:薬  r:巻物  e:食料  R:やり直す  ESC:戻る",
            Color::DimWhite,
            Color::Black,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_walkable_floor_with_stairs() {
        let g = ClassicRogue::new(42);
        assert!(g.get(g.px, g.py).is_walkable());
        let has_stairs = g.map.iter().any(|t| *t == Tile::StairsDown);
        assert!(has_stairs);
    }

    #[test]
    fn descends_stairs_and_uses_potion() {
        let mut g = ClassicRogue::new(7);
        g.set(g.px, g.py, Tile::StairsDown);
        g.descend();
        assert_eq!(g.floor, 2);

        g.hp = 5;
        let p_before = g.potions;
        g.use_potion();
        assert_eq!(g.potions, p_before - 1);
        assert!(g.hp > 5);
    }

    #[test]
    fn scroll_damages_nearby_enemies() {
        let mut g = ClassicRogue::new(99);
        g.enemies.clear();
        g.enemies.push(Enemy {
            x: g.px + 1,
            y: g.py,
            glyph: 'g',
            name: "ゴブリン",
            hp: 5,
            atk: 1,
            exp: 5,
            color: Color::Green,
        });
        g.use_scroll();
        assert!(g.enemies.is_empty());
        assert!(g.exp >= 5);
    }
}
