//! Ver.4 EXILE-98: Path of Exile 2–inspired Dark Fantasy Hack-and-Slash ARPG (Rust + WASM).
//! Runs smoothly at 60fps on the 640x400 Canvas using static Flux.1 Schnell dark-fantasy sprites.
//!
//! Core ARPG systems:
//! - Heavy Cleave (`Z`/`Space`), Dodge Roll w/ i-frames (`X`/`Shift`),
//!   Fireball Nova (`C`), Frost Wave (`V`)
//! - Life & Mana Flasks (`1`/`2`) with kill-refilled charges
//! - Randomized loot drops w/ POE2-style rarity beams (Normal / Magic / Rare / Unique) & auto-compare (`E` to equip)
//! - Level-up 3-choice Skill/Support upgrades (Multishot, Crit, Leech, Pierce, Ignite, Haste, etc.)
//! - Telegraphed Boss Slams (red expanding ring — dodge roll out!) every 3 waves
//! - Hitstop, screen shake, floating damage/CRIT numbers, dynamic brazier lighting, ash/ember particles

const W: f64 = 640.0;
const H: f64 = 400.0;
const ARENA_X: f64 = 20.0;
const ARENA_Y: f64 = 44.0;
const ARENA_W: f64 = 600.0;
const ARENA_H: f64 = 304.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
}

impl Rarity {
    pub fn color(self) -> &'static str {
        match self {
            Rarity::Normal => "#dcdcdc",
            Rarity::Magic => "#6699ff",
            Rarity::Rare => "#ffff66",
            Rarity::Unique => "#ff8c2e",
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Weapon,
    Armor,
    Ring,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LootItem {
    pub name: &'static str,
    pub slot: Slot,
    pub rarity: Rarity,
    pub atk: f64,
    pub max_hp: f64,
    pub crit_bonus: f64,
    pub leech_bonus: f64,
}

impl LootItem {
    pub fn power(&self) -> f64 {
        self.atk * 2.5 + self.max_hp * 0.4 + self.crit_bonus * 60.0 + self.leech_bonus * 12.0
    }
}

#[derive(Debug, Clone)]
pub struct GroundLoot {
    pub x: f64,
    pub y: f64,
    pub item: LootItem,
    pub life: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportPerk {
    Multishot,  // +1 fireball / frost shard
    LethalCrit, // +12% crit chance, +0.4x crit mult
    LifeLeech,  // +2 HP on hit
    SpellNova,  // +25% AoE & skill dmg
    Haste,      // +12% move & attack speed
    IronSkin,   // +35 max HP & full heal
    Ignite,     // Hits burn enemies
    Frostbite,  // Hits chill enemies
}

impl SupportPerk {
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            SupportPerk::Multishot => ("MULTI-PROJ", "魔法の弾数 +1"),
            SupportPerk::LethalCrit => ("CRITICAL+", "会心率 +12% / 倍率UP"),
            SupportPerk::LifeLeech => ("LIFE LEECH", "攻撃命中時 HP+2 吸収"),
            SupportPerk::SpellNova => ("NOVA AMP", "スキル範囲 & 威力 +25%"),
            SupportPerk::Haste => ("HASTE GEM", "移動/攻撃速度 +12%"),
            SupportPerk::IronSkin => ("IRON SKIN", "最大HP +35 & 全回復"),
            SupportPerk::Ignite => ("IGNITE", "攻撃に炎上継続ダメージ"),
            SupportPerk::Frostbite => ("FROSTBITE", "攻撃に冷却スロウ付与"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EEnemyKind {
    Blight,
    Knight,
    Cultist,
    Boss,
}

#[derive(Debug, Clone)]
pub struct EEnemy {
    pub x: f64,
    pub y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub speed: f64,
    pub atk: f64,
    pub radius: f64,
    pub kind: EEnemyKind,
    pub attack_cd: f64,
    pub hit_flash: f64,
    pub burn_t: f64,
    pub chill_t: f64,
    pub facing_left: bool,
}

#[derive(Debug, Clone)]
pub struct EProj {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub dmg: f64,
    pub life: f64,
    pub friendly: bool,
    pub is_frost: bool,
    pub pierce: u32,
}

#[derive(Debug, Clone)]
pub struct Telegraph {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub timer: f64,
    pub max_timer: f64,
    pub dmg: f64,
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub color: &'static str,
    pub size: f64,
    pub life: f64,
    pub max_life: f64,
}

#[derive(Debug, Clone)]
pub struct FloatNum {
    pub x: f64,
    pub y: f64,
    pub vy: f64,
    pub text: String,
    pub color: &'static str,
    pub life: f64,
    pub crit: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ExileInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub attack: bool,
}

#[derive(Debug, Clone)]
pub struct Exile98 {
    pub rng: u32,
    pub time: f64,
    pub wave: u32,
    pub best_wave: u32,
    pub score: u32,
    pub kills: u32,
    pub level: u32,
    pub exp: u32,
    pub next_exp: u32,
    // Player
    pub px: f64,
    pub py: f64,
    pub fx: f64,
    pub fy: f64,
    pub facing_left: bool,
    pub hp: f64,
    pub max_hp: f64,
    pub mp: f64,
    pub max_mp: f64,
    pub base_atk: f64,
    pub speed: f64,
    pub crit_chance: f64,
    pub crit_mult: f64,
    pub leech: f64,
    pub extra_proj: u32,
    pub nova_amp: f64,
    pub has_ignite: bool,
    pub has_frost: bool,
    // Equipped gear
    pub eq_weapon: Option<LootItem>,
    pub eq_armor: Option<LootItem>,
    pub eq_ring: Option<LootItem>,
    // Flasks (POE2 style)
    pub life_flask: u32,
    pub life_flask_max: u32,
    pub mana_flask: u32,
    pub mana_flask_max: u32,
    // Timers
    pub atk_cd: f64,
    pub slash_timer: f64,
    pub roll_cd: f64,
    pub roll_timer: f64,
    pub invuln: f64,
    pub fire_cd: f64,
    pub frost_cd: f64,
    pub hitstop: f64,
    pub shake: f64,
    // Entities
    pub enemies: Vec<EEnemy>,
    pub projs: Vec<EProj>,
    pub telegraphs: Vec<Telegraph>,
    pub loot: Vec<GroundLoot>,
    pub particles: Vec<Particle>,
    pub floats: Vec<FloatNum>,
    // Modals & status
    pub perk_choices: Vec<SupportPerk>,
    pub toast: String,
    pub toast_timer: f64,
    pub toast_color: &'static str,
    pub game_over: bool,
    pub input: ExileInput,
}

impl Exile98 {
    pub fn new(seed: u32, best_wave: u32) -> Self {
        let mut g = Self {
            rng: if seed == 0 { 0xE711_E980 } else { seed },
            time: 0.0,
            wave: 1,
            best_wave: best_wave.max(1),
            score: 0,
            kills: 0,
            level: 1,
            exp: 0,
            next_exp: 40,
            px: ARENA_X + ARENA_W * 0.5,
            py: ARENA_Y + ARENA_H * 0.5,
            fx: 1.0,
            fy: 0.0,
            facing_left: false,
            hp: 140.0,
            max_hp: 140.0,
            mp: 80.0,
            max_mp: 80.0,
            base_atk: 20.0,
            speed: 145.0,
            crit_chance: 0.14,
            crit_mult: 1.75,
            leech: 0.0,
            extra_proj: 0,
            nova_amp: 1.0,
            has_ignite: false,
            has_frost: false,
            eq_weapon: None,
            eq_armor: None,
            eq_ring: None,
            life_flask: 3,
            life_flask_max: 3,
            mana_flask: 3,
            mana_flask_max: 3,
            atk_cd: 0.0,
            slash_timer: 0.0,
            roll_cd: 0.0,
            roll_timer: 0.0,
            invuln: 0.0,
            fire_cd: 0.0,
            frost_cd: 0.0,
            hitstop: 0.0,
            shake: 0.0,
            enemies: Vec::new(),
            projs: Vec::new(),
            telegraphs: Vec::new(),
            loot: Vec::new(),
            particles: Vec::new(),
            floats: Vec::new(),
            perk_choices: Vec::new(),
            toast: "ACT I: 呪われた石窟 — 敵を討ち装備を拾え！".to_string(),
            toast_timer: 3.5,
            toast_color: "#e6c27a",
            game_over: false,
            input: ExileInput::default(),
        };
        g.spawn_wave(1);
        g
    }

    pub fn restart(&mut self, seed: u32) {
        let best = self.best_wave.max(self.wave);
        *self = Self::new(seed, best);
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn randf(&mut self) -> f64 {
        (self.next_rand() as f64) / (u32::MAX as f64)
    }

    pub fn total_atk(&self) -> f64 {
        self.base_atk
            + self.eq_weapon.as_ref().map(|i| i.atk).unwrap_or(0.0)
            + self.eq_ring.as_ref().map(|i| i.atk).unwrap_or(0.0)
    }

    pub fn total_crit(&self) -> f64 {
        (self.crit_chance
            + self.eq_weapon.as_ref().map(|i| i.crit_bonus).unwrap_or(0.0)
            + self.eq_ring.as_ref().map(|i| i.crit_bonus).unwrap_or(0.0))
        .min(0.85)
    }

    pub fn total_leech(&self) -> f64 {
        self.leech + self.eq_ring.as_ref().map(|i| i.leech_bonus).unwrap_or(0.0)
    }

    fn show_toast(&mut self, msg: impl Into<String>, color: &'static str) {
        self.toast = msg.into();
        self.toast_timer = 2.6;
        self.toast_color = color;
    }

    fn emit_particles(&mut self, x: f64, y: f64, color: &'static str, count: usize, speed: f64) {
        if self.particles.len() > 180 {
            return;
        }
        for _ in 0..count {
            let ang = self.randf() * std::f64::consts::TAU;
            let spd = (0.35 + self.randf() * 0.65) * speed;
            let life = 0.22 + self.randf() * 0.28;
            let size = 2.0 + self.randf() * 2.5;
            self.particles.push(Particle {
                x,
                y,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                color,
                size,
                life,
                max_life: life,
            });
        }
    }

    fn spawn_float(&mut self, x: f64, y: f64, text: String, color: &'static str, crit: bool) {
        if self.floats.len() > 40 {
            self.floats.remove(0);
        }
        self.floats.push(FloatNum {
            x,
            y,
            vy: if crit { -52.0 } else { -36.0 },
            text,
            color,
            life: if crit { 0.9 } else { 0.65 },
            crit,
        });
    }

    pub fn spawn_wave(&mut self, wave: u32) {
        self.wave = wave;
        if wave > self.best_wave {
            self.best_wave = wave;
        }
        self.projs.clear();
        self.telegraphs.clear();

        let count = 4 + (wave as usize * 2).min(14);
        for i in 0..count {
            let side = i % 4;
            let (x, y) = match side {
                0 => (ARENA_X + 24.0 + self.randf() * (ARENA_W - 48.0), ARENA_Y + 24.0),
                1 => (ARENA_X + 24.0 + self.randf() * (ARENA_W - 48.0), ARENA_Y + ARENA_H - 24.0),
                2 => (ARENA_X + 24.0, ARENA_Y + 24.0 + self.randf() * (ARENA_H - 48.0)),
                _ => (ARENA_X + ARENA_W - 24.0, ARENA_Y + 24.0 + self.randf() * (ARENA_H - 48.0)),
            };
            let roll = self.next_rand() % 100;
            let kind = if roll < 42 {
                EEnemyKind::Blight
            } else if roll < 76 {
                EEnemyKind::Knight
            } else {
                EEnemyKind::Cultist
            };
            let scale = 1.0 + (wave.saturating_sub(1) as f64) * 0.22;
            let (hp, speed, atk, radius) = match kind {
                EEnemyKind::Blight => (36.0 * scale, 56.0 + wave as f64 * 1.5, 9.0 * scale, 15.0),
                EEnemyKind::Knight => (68.0 * scale, 48.0 + wave as f64 * 1.2, 14.0 * scale, 18.0),
                EEnemyKind::Cultist => (46.0 * scale, 40.0, 12.0 * scale, 17.0),
                EEnemyKind::Boss => unreachable!(),
            };
            let attack_cd = 1.0 + self.randf() * 1.4;
            self.enemies.push(EEnemy {
                x,
                y,
                hp,
                max_hp: hp,
                speed,
                atk,
                radius,
                kind,
                attack_cd,
                hit_flash: 0.0,
                burn_t: 0.0,
                chill_t: 0.0,
                facing_left: x > self.px,
            });
        }

        // Act Boss every 3 waves!
        if wave % 3 == 0 {
            let scale = 1.0 + (wave.saturating_sub(1) as f64) * 0.28;
            let bhp = 360.0 * scale;
            self.enemies.push(EEnemy {
                x: ARENA_X + ARENA_W * 0.5,
                y: ARENA_Y + 46.0,
                hp: bhp,
                max_hp: bhp,
                speed: 44.0,
                atk: 26.0 * scale,
                radius: 30.0,
                kind: EEnemyKind::Boss,
                attack_cd: 1.6,
                hit_flash: 0.0,
                burn_t: 0.0,
                chill_t: 0.0,
                facing_left: false,
            });
            self.show_toast(format!("BOSS出現: 漆黒の魔王 (WAVE {wave}) — 赤円を回避せよ！"), "#ff5c33");
        } else {
            self.show_toast(format!("WAVE {wave} 開始！"), "#e6c27a");
        }
    }

    pub fn roll_loot(&mut self, is_boss: bool) -> LootItem {
        let r = self.next_rand() % 100;
        let rarity = if is_boss {
            if r < 28 { Rarity::Unique } else { Rarity::Rare }
        } else if r < 6 {
            Rarity::Unique
        } else if r < 24 {
            Rarity::Rare
        } else if r < 60 {
            Rarity::Magic
        } else {
            Rarity::Normal
        };
        let mult = match rarity {
            Rarity::Normal => 1.0,
            Rarity::Magic => 1.45,
            Rarity::Rare => 2.0,
            Rarity::Unique => 2.7,
        };
        let tier = 1.0 + (self.wave.saturating_sub(1) as f64) * 0.2;
        let slot = match self.next_rand() % 3 {
            0 => Slot::Weapon,
            1 => Slot::Armor,
            _ => Slot::Ring,
        };
        let (name, atk, max_hp, crit_bonus, leech_bonus) = match (slot, rarity) {
            (Slot::Weapon, Rarity::Unique) => ("灰燼の大剣", 18.0 * tier * mult, 0.0, 0.10, 0.0),
            (Slot::Weapon, Rarity::Rare) => ("黒鉄の処刑剣", 11.0 * tier * mult, 0.0, 0.05, 0.0),
            (Slot::Weapon, Rarity::Magic) => ("鋭利な長剣", 8.0 * tier * mult, 0.0, 0.02, 0.0),
            (Slot::Weapon, Rarity::Normal) => ("鉄の大剣", 5.0 * tier, 0.0, 0.0, 0.0),
            (Slot::Armor, Rarity::Unique) => ("深淵の黒鎧", 0.0, 48.0 * tier * mult, 0.0, 0.0),
            (Slot::Armor, Rarity::Rare) => ("聖堂の重鎧", 0.0, 32.0 * tier * mult, 0.0, 0.0),
            (Slot::Armor, Rarity::Magic) => ("鎖帷子の胸当", 0.0, 22.0 * tier * mult, 0.0, 0.0),
            (Slot::Armor, Rarity::Normal) => ("古びた鉄鎧", 0.0, 14.0 * tier, 0.0, 0.0),
            (Slot::Ring, Rarity::Unique) => ("血渇の紅指輪", 5.0 * tier, 15.0, 0.08, 2.5),
            (Slot::Ring, Rarity::Rare) => ("ルビーの指輪", 4.0 * tier, 12.0, 0.06, 1.0),
            (Slot::Ring, Rarity::Magic) => ("青玉の指環", 2.5 * tier, 8.0, 0.03, 0.5),
            (Slot::Ring, Rarity::Normal) => ("銅の指輪", 1.5 * tier, 5.0, 0.01, 0.0),
        };
        LootItem {
            name,
            slot,
            rarity,
            atk,
            max_hp,
            crit_bonus,
            leech_bonus,
        }
    }

    pub fn try_pickup_loot(&mut self) -> bool {
        let mut best_idx: Option<usize> = None;
        let mut best_d = 46.0;
        for (i, gl) in self.loot.iter().enumerate() {
            let d = ((gl.x - self.px).powi(2) + (gl.y - self.py).powi(2)).sqrt();
            if d < best_d {
                best_d = d;
                best_idx = Some(i);
            }
        }
        let Some(idx) = best_idx else { return false };
        let gl = self.loot.remove(idx);
        let item = gl.item;
        let old_hp = match item.slot {
            Slot::Armor => self.eq_armor.as_ref().map(|i| i.max_hp).unwrap_or(0.0),
            Slot::Ring => self.eq_ring.as_ref().map(|i| i.max_hp).unwrap_or(0.0),
            Slot::Weapon => 0.0,
        };
        match item.slot {
            Slot::Weapon => self.eq_weapon = Some(item.clone()),
            Slot::Armor => self.eq_armor = Some(item.clone()),
            Slot::Ring => self.eq_ring = Some(item.clone()),
        }
        if item.slot != Slot::Weapon {
            let delta = item.max_hp - old_hp;
            self.max_hp = (self.max_hp + delta).max(40.0);
            if delta > 0.0 {
                self.hp = (self.hp + delta).min(self.max_hp);
            } else {
                self.hp = self.hp.min(self.max_hp);
            }
        }
        self.emit_particles(self.px, self.py, item.rarity.color(), 10, 75.0);
        self.show_toast(format!("装備: [{}] {}", item.rarity.label(), item.name), item.rarity.color());
        true
    }

    pub fn use_life_flask(&mut self) {
        if self.game_over || self.life_flask == 0 || self.hp >= self.max_hp {
            return;
        }
        self.life_flask -= 1;
        let heal = self.max_hp * 0.45;
        self.hp = (self.hp + heal).min(self.max_hp);
        self.emit_particles(self.px, self.py, "#d93838", 12, 65.0);
        self.spawn_float(self.px, self.py - 28.0, format!("+{heal:.0}"), "#54ff77", false);
    }

    pub fn use_mana_flask(&mut self) {
        if self.game_over || self.mana_flask == 0 || self.mp >= self.max_mp {
            return;
        }
        self.mana_flask -= 1;
        let gain = self.max_mp * 0.6;
        self.mp = (self.mp + gain).min(self.max_mp);
        self.emit_particles(self.px, self.py, "#4f9dff", 10, 55.0);
        self.spawn_float(self.px, self.py - 28.0, format!("+{gain:.0}MP"), "#7bb8ff", false);
    }

    pub fn trigger_attack(&mut self) {
        if self.game_over || !self.perk_choices.is_empty() || self.atk_cd > 0.0 {
            return;
        }
        let spd_factor = 145.0 / self.speed.max(100.0);
        self.atk_cd = (0.28 * spd_factor).max(0.14);
        self.slash_timer = 0.14;
        let sx = self.px + self.fx * 32.0;
        let sy = self.py + self.fy * 32.0;
        let radius = 44.0 * self.nova_amp;
        let base_dmg = self.total_atk();
        let crit_c = self.total_crit();
        let crit_m = self.crit_mult;
        let leech = self.total_leech();
        let ignite = self.has_ignite;
        let frost = self.has_frost;

        let mut hit_any = false;
        let mut hit_events: Vec<(f64, f64, f64, bool)> = Vec::new();
        for i in 0..self.enemies.len() {
            let ex = self.enemies[i].x;
            let ey = self.enemies[i].y;
            let er = self.enemies[i].radius;
            let d = ((ex - sx).powi(2) + (ey - sy).powi(2)).sqrt();
            if d <= radius + er {
                let is_crit = self.randf() < crit_c;
                let dmg = if is_crit { base_dmg * crit_m } else { base_dmg };
                let e = &mut self.enemies[i];
                e.hp -= dmg;
                e.hit_flash = 0.11;
                if ignite { e.burn_t = 3.0; }
                if frost { e.chill_t = 3.0; }
                // Knockback
                let nx = (ex - self.px) / ((ex - self.px).powi(2) + (ey - self.py).powi(2)).sqrt().max(1.0);
                let ny = (ey - self.py) / ((ex - self.px).powi(2) + (ey - self.py).powi(2)).sqrt().max(1.0);
                let kb = if e.kind == EEnemyKind::Boss { 4.0 } else { 14.0 };
                e.x = (e.x + nx * kb).clamp(ARENA_X + er, ARENA_X + ARENA_W - er);
                e.y = (e.y + ny * kb).clamp(ARENA_Y + er, ARENA_Y + ARENA_H - er);
                hit_events.push((ex, ey, dmg, is_crit));
                hit_any = true;
            }
        }
        for (ex, ey, dmg, is_crit) in hit_events {
            self.spawn_float(
                ex,
                ey - 22.0,
                if is_crit { format!("{dmg:.0}!") } else { format!("{dmg:.0}") },
                if is_crit { "#ffd24d" } else { "#f0e6d2" },
                is_crit,
            );
            self.emit_particles(ex, ey, if is_crit { "#ffd24d" } else { "#b82929" }, if is_crit { 9 } else { 5 }, 95.0);
            if leech > 0.0 {
                self.hp = (self.hp + leech).min(self.max_hp);
            }
        }
        if hit_any {
            self.hitstop = 0.025;
            self.shake = self.shake.max(4.0);
        }
    }

    pub fn trigger_roll(&mut self) {
        if self.game_over || !self.perk_choices.is_empty() || self.roll_cd > 0.0 {
            return;
        }
        self.roll_cd = 0.85;
        self.roll_timer = 0.22;
        self.invuln = 0.34;
        self.emit_particles(self.px, self.py + 8.0, "#9a928a", 8, 70.0);
    }

    pub fn trigger_fireball(&mut self) {
        if self.game_over || !self.perk_choices.is_empty() || self.fire_cd > 0.0 || self.mp < 16.0 {
            return;
        }
        self.mp -= 16.0;
        self.fire_cd = 0.55;
        let base_ang = self.fy.atan2(self.fx);
        let count = 1 + self.extra_proj;
        let spread = 0.22;
        let dmg = self.total_atk() * 1.45 * self.nova_amp;
        for i in 0..count {
            let offset = (i as f64 - (count as f64 - 1.0) * 0.5) * spread;
            let a = base_ang + offset;
            self.projs.push(EProj {
                x: self.px + a.cos() * 14.0,
                y: self.py + a.sin() * 14.0,
                vx: a.cos() * 310.0,
                vy: a.sin() * 310.0,
                dmg,
                life: 1.5,
                friendly: true,
                is_frost: false,
                pierce: 0,
            });
        }
        self.emit_particles(self.px + self.fx * 14.0, self.py + self.fy * 14.0, "#ff9d2e", 7, 80.0);
    }

    pub fn trigger_frostwave(&mut self) {
        if self.game_over || !self.perk_choices.is_empty() || self.frost_cd > 0.0 || self.mp < 20.0 {
            return;
        }
        self.mp -= 20.0;
        self.frost_cd = 1.25;
        let base_ang = self.fy.atan2(self.fx);
        let count = 3 + self.extra_proj;
        let spread = 0.28;
        let dmg = self.total_atk() * 1.05 * self.nova_amp;
        for i in 0..count {
            let offset = (i as f64 - (count as f64 - 1.0) * 0.5) * spread;
            let a = base_ang + offset;
            self.projs.push(EProj {
                x: self.px + a.cos() * 12.0,
                y: self.py + a.sin() * 12.0,
                vx: a.cos() * 255.0,
                vy: a.sin() * 255.0,
                dmg,
                life: 0.9,
                friendly: true,
                is_frost: true,
                pierce: 2,
            });
        }
        self.emit_particles(self.px + self.fx * 12.0, self.py + self.fy * 12.0, "#70d6ff", 10, 90.0);
    }

    pub fn choose_perk(&mut self, idx: usize) {
        if idx >= self.perk_choices.len() {
            return;
        }
        let perk = self.perk_choices[idx];
        self.perk_choices.clear();
        match perk {
            SupportPerk::Multishot => self.extra_proj += 1,
            SupportPerk::LethalCrit => {
                self.crit_chance = (self.crit_chance + 0.12).min(0.8);
                self.crit_mult += 0.4;
            }
            SupportPerk::LifeLeech => self.leech += 2.0,
            SupportPerk::SpellNova => self.nova_amp *= 1.25,
            SupportPerk::Haste => self.speed *= 1.12,
            SupportPerk::IronSkin => {
                self.max_hp += 35.0;
                self.hp = self.max_hp;
            }
            SupportPerk::Ignite => self.has_ignite = true,
            SupportPerk::Frostbite => self.has_frost = true,
        }
        let (title, _) = perk.label();
        self.show_toast(format!("サポート強化: {title}"), "#ffd24d");
    }

    fn gain_exp(&mut self, amount: u32) {
        self.exp += amount;
        if self.exp >= self.next_exp {
            self.exp -= self.next_exp;
            self.level += 1;
            self.next_exp = (self.next_exp as f64 * 1.38) as u32;
            self.max_hp += 14.0;
            self.hp = self.max_hp;
            self.mp = self.max_mp;
            self.base_atk += 3.0;
            self.open_perk_draft();
        }
    }

    fn open_perk_draft(&mut self) {
        let pool = [
            SupportPerk::Multishot,
            SupportPerk::LethalCrit,
            SupportPerk::LifeLeech,
            SupportPerk::SpellNova,
            SupportPerk::Haste,
            SupportPerk::IronSkin,
            SupportPerk::Ignite,
            SupportPerk::Frostbite,
        ];
        self.perk_choices.clear();
        let mut guard = 0;
        while self.perk_choices.len() < 3 && guard < 40 {
            guard += 1;
            let pick = pool[(self.next_rand() as usize) % pool.len()];
            if !self.perk_choices.contains(&pick) {
                self.perk_choices.push(pick);
            }
        }
    }

    pub fn step(&mut self, dt: f64) {
        if self.game_over || !self.perk_choices.is_empty() {
            return;
        }
        self.time += dt;
        self.toast_timer = (self.toast_timer - dt).max(0.0);
        self.shake = (self.shake - dt * 18.0).max(0.0);

        if self.hitstop > 0.0 {
            self.hitstop = (self.hitstop - dt).max(0.0);
            return;
        }

        // Cooldowns & regen
        self.atk_cd = (self.atk_cd - dt).max(0.0);
        self.slash_timer = (self.slash_timer - dt).max(0.0);
        self.roll_cd = (self.roll_cd - dt).max(0.0);
        self.roll_timer = (self.roll_timer - dt).max(0.0);
        self.invuln = (self.invuln - dt).max(0.0);
        self.fire_cd = (self.fire_cd - dt).max(0.0);
        self.frost_cd = (self.frost_cd - dt).max(0.0);
        self.mp = (self.mp + 7.0 * dt).min(self.max_mp);

        if self.input.attack {
            self.trigger_attack();
        }

        // Player movement
        let mut mx: f64 = 0.0;
        let mut my: f64 = 0.0;
        if self.input.left { mx -= 1.0; }
        if self.input.right { mx += 1.0; }
        if self.input.up { my -= 1.0; }
        if self.input.down { my += 1.0; }
        let len = (mx * mx + my * my).sqrt();
        if len > 0.0 {
            mx /= len;
            my /= len;
            self.fx = mx;
            self.fy = my;
            if mx < -0.1 { self.facing_left = true; }
            else if mx > 0.1 { self.facing_left = false; }
        }
        let spd = if self.roll_timer > 0.0 { self.speed * 2.75 } else { self.speed };
        let vx = if self.roll_timer > 0.0 && len == 0.0 { self.fx } else { mx };
        let vy = if self.roll_timer > 0.0 && len == 0.0 { self.fy } else { my };
        self.px = (self.px + vx * spd * dt).clamp(ARENA_X + 16.0, ARENA_X + ARENA_W - 16.0);
        self.py = (self.py + vy * spd * dt).clamp(ARENA_Y + 18.0, ARENA_Y + ARENA_H - 16.0);

        // Enemies update
        let mut new_projs: Vec<EProj> = Vec::new();
        let mut new_teles: Vec<Telegraph> = Vec::new();
        let mut player_dmg = 0.0;
        for i in 0..self.enemies.len() {
            let e = &mut self.enemies[i];
            e.hit_flash = (e.hit_flash - dt).max(0.0);
            if e.burn_t > 0.0 {
                e.burn_t = (e.burn_t - dt).max(0.0);
                e.hp -= 10.0 * dt;
            }
            if e.chill_t > 0.0 {
                e.chill_t = (e.chill_t - dt).max(0.0);
            }
            let slow = if e.chill_t > 0.0 { 0.52 } else { 1.0 };
            let dx = self.px - e.x;
            let dy = self.py - e.y;
            let d = (dx * dx + dy * dy).sqrt().max(1.0);
            e.facing_left = dx < 0.0;

            if e.kind == EEnemyKind::Cultist && d < 170.0 {
                // Keep distance & fire
                if d < 110.0 {
                    e.x = (e.x - (dx / d) * e.speed * slow * dt).clamp(ARENA_X + e.radius, ARENA_X + ARENA_W - e.radius);
                    e.y = (e.y - (dy / d) * e.speed * slow * dt).clamp(ARENA_Y + e.radius, ARENA_Y + ARENA_H - e.radius);
                }
            } else {
                e.x = (e.x + (dx / d) * e.speed * slow * dt).clamp(ARENA_X + e.radius, ARENA_X + ARENA_W - e.radius);
                e.y = (e.y + (dy / d) * e.speed * slow * dt).clamp(ARENA_Y + e.radius, ARENA_Y + ARENA_H - e.radius);
            }

            e.attack_cd -= dt;
            if e.attack_cd <= 0.0 {
                match e.kind {
                    EEnemyKind::Cultist => {
                        e.attack_cd = 2.1;
                        new_projs.push(EProj {
                            x: e.x,
                            y: e.y,
                            vx: (dx / d) * 155.0,
                            vy: (dy / d) * 155.0,
                            dmg: e.atk,
                            life: 2.8,
                            friendly: false,
                            is_frost: false,
                            pierce: 0,
                        });
                    }
                    EEnemyKind::Boss => {
                        e.attack_cd = 2.4;
                        // Telegraphed POE2 boss slam at player position!
                        new_teles.push(Telegraph {
                            x: self.px,
                            y: self.py,
                            radius: 58.0,
                            timer: 0.95,
                            max_timer: 0.95,
                            dmg: e.atk * 1.15,
                        });
                        // Plus radial ember burst
                        for k in 0..8 {
                            let a = (k as f64) * (std::f64::consts::TAU / 8.0);
                            new_projs.push(EProj {
                                x: e.x,
                                y: e.y,
                                vx: a.cos() * 145.0,
                                vy: a.sin() * 145.0,
                                dmg: e.atk * 0.6,
                                life: 2.6,
                                friendly: false,
                                is_frost: false,
                                pierce: 0,
                            });
                        }
                    }
                    _ => {}
                }
            }

            // Contact damage
            if d < e.radius + 14.0 && self.invuln <= 0.0 {
                player_dmg += e.atk;
                self.invuln = 0.55;
            }
        }
        self.projs.extend(new_projs);
        self.telegraphs.extend(new_teles);

        // Telegraphed slams
        let mut slam_fx: Vec<(f64, f64)> = Vec::new();
        let mut i = 0;
        while i < self.telegraphs.len() {
            self.telegraphs[i].timer -= dt;
            if self.telegraphs[i].timer <= 0.0 {
                let t = self.telegraphs.remove(i);
                let d = ((self.px - t.x).powi(2) + (self.py - t.y).powi(2)).sqrt();
                if d <= t.radius && self.invuln <= 0.0 {
                    player_dmg += t.dmg;
                    self.invuln = 0.6;
                }
                slam_fx.push((t.x, t.y));
                self.shake = self.shake.max(8.0);
            } else {
                i += 1;
            }
        }
        for (sx, sy) in slam_fx {
            self.emit_particles(sx, sy, "#ff5c33", 18, 130.0);
        }

        if player_dmg > 0.0 {
            self.hp = (self.hp - player_dmg).max(0.0);
            self.shake = self.shake.max(5.5);
            self.spawn_float(self.px, self.py - 26.0, format!("-{player_dmg:.0}"), "#ff4d4d", false);
            if self.hp <= 0.0 {
                self.game_over = true;
                self.show_toast("倒れた... R / ENTER で再挑戦", "#ff4d4d");
                return;
            }
        }

        // Projectiles
        let mut proj_hits: Vec<(f64, f64, bool)> = Vec::new();
        let mut pi = 0;
        while pi < self.projs.len() {
            let mut remove = false;
            {
                let p = &mut self.projs[pi];
                p.x += p.vx * dt;
                p.y += p.vy * dt;
                p.life -= dt;
                if p.life <= 0.0
                    || p.x < ARENA_X
                    || p.x > ARENA_X + ARENA_W
                    || p.y < ARENA_Y
                    || p.y > ARENA_Y + ARENA_H
                {
                    remove = true;
                } else if p.friendly {
                    for e in &mut self.enemies {
                        let d = ((e.x - p.x).powi(2) + (e.y - p.y).powi(2)).sqrt();
                        if d < e.radius + 7.0 {
                            e.hp -= p.dmg;
                            e.hit_flash = 0.09;
                            if p.is_frost { e.chill_t = 3.5; }
                            else if self.has_ignite { e.burn_t = 3.0; }
                            proj_hits.push((p.x, p.y, p.is_frost));
                            if p.pierce > 0 {
                                p.pierce -= 1;
                            } else {
                                remove = true;
                                break;
                            }
                        }
                    }
                } else {
                    let d = ((self.px - p.x).powi(2) + (self.py - p.y).powi(2)).sqrt();
                    if d < 14.0 && self.invuln <= 0.0 {
                        self.hp = (self.hp - p.dmg).max(0.0);
                        self.invuln = 0.5;
                        self.shake = self.shake.max(4.5);
                        remove = true;
                        if self.hp <= 0.0 {
                            self.game_over = true;
                            self.show_toast("倒れた... R / ENTER で再挑戦", "#ff4d4d");
                        }
                    }
                }
            }
            if remove {
                self.projs.remove(pi);
            } else {
                pi += 1;
            }
        }
        for (hx, hy, is_frost) in proj_hits {
            self.emit_particles(hx, hy, if is_frost { "#70d6ff" } else { "#ff9d2e" }, 6, 85.0);
        }

        // Remove dead enemies & drop loot / flask charges / exp
        let mut dead_info: Vec<(f64, f64, bool)> = Vec::new();
        self.enemies.retain(|e| {
            if e.hp <= 0.0 {
                dead_info.push((e.x, e.y, e.kind == EEnemyKind::Boss));
                false
            } else {
                true
            }
        });
        for (dx, dy, is_boss) in dead_info {
            self.kills += 1;
            self.score += if is_boss { 500 } else { 40 };
            self.emit_particles(dx, dy, if is_boss { "#ff9d2e" } else { "#b82929" }, if is_boss { 24 } else { 10 }, 115.0);
            // Refill flasks every 4 kills (or on boss)
            if is_boss || self.kills % 4 == 0 {
                self.life_flask = (self.life_flask + 1).min(self.life_flask_max);
                self.mana_flask = (self.mana_flask + 1).min(self.mana_flask_max);
            }
            // Drop loot
            if is_boss || (self.next_rand() % 100) < 30 {
                let item = self.roll_loot(is_boss);
                self.loot.push(GroundLoot { x: dx, y: dy, item, life: 22.0 });
            }
            self.gain_exp(if is_boss { 65 } else { 14 });
        }

        // Ground loot timeout
        for gl in &mut self.loot {
            gl.life -= dt;
        }
        self.loot.retain(|gl| gl.life > 0.0);

        // Particles & floats
        for pt in &mut self.particles {
            pt.x += pt.vx * dt;
            pt.y += pt.vy * dt;
            pt.vx *= 0.94;
            pt.vy *= 0.94;
            pt.life -= dt;
        }
        self.particles.retain(|pt| pt.life > 0.0);

        for fl in &mut self.floats {
            fl.y += fl.vy * dt;
            fl.life -= dt;
        }
        self.floats.retain(|fl| fl.life > 0.0);

        // Next wave
        if self.enemies.is_empty() && !self.game_over {
            self.spawn_wave(self.wave + 1);
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw(&self, ctx: &web_sys::CanvasRenderingContext2d, sprites: &crate::sprites::SpriteBank) {
        let sx = if self.shake > 0.1 { (self.time * 97.0).sin() * self.shake } else { 0.0 };
        let sy = if self.shake > 0.1 { (self.time * 113.0).cos() * self.shake } else { 0.0 };

        ctx.save();
        ctx.set_fill_style_str("#070609");
        ctx.fill_rect(0.0, 0.0, W, H);
        let _ = ctx.translate(sx, sy);

        // Grim ruined cathedral floor
        ctx.set_fill_style_str("#141218");
        ctx.fill_rect(ARENA_X, ARENA_Y, ARENA_W, ARENA_H);
        ctx.set_stroke_style_str("#211e28");
        let mut gx = ARENA_X;
        while gx <= ARENA_X + ARENA_W {
            ctx.begin_path();
            ctx.move_to(gx, ARENA_Y);
            ctx.line_to(gx, ARENA_Y + ARENA_H);
            ctx.stroke();
            gx += 30.0;
        }
        let mut gy = ARENA_Y;
        while gy <= ARENA_Y + ARENA_H {
            ctx.begin_path();
            ctx.move_to(ARENA_X, gy);
            ctx.line_to(ARENA_X + ARENA_W, gy);
            ctx.stroke();
            gy += 30.0;
        }

        // Flickering torchlight pools in 4 corners (warm POE2 dungeon lighting)
        let flicker = 0.92 + (self.time * 7.5).sin() * 0.08;
        let corners = [
            (ARENA_X + 20.0, ARENA_Y + 20.0),
            (ARENA_X + ARENA_W - 20.0, ARENA_Y + 20.0),
            (ARENA_X + 20.0, ARENA_Y + ARENA_H - 20.0),
            (ARENA_X + ARENA_W - 20.0, ARENA_Y + ARENA_H - 20.0),
        ];
        for (tx, ty) in corners {
            ctx.set_fill_style_str("rgba(255, 130, 40, 0.08)");
            ctx.begin_path();
            let _ = ctx.arc(tx, ty, 82.0 * flicker, 0.0, std::f64::consts::TAU);
            ctx.fill();
            ctx.set_fill_style_str("rgba(255, 180, 70, 0.14)");
            ctx.begin_path();
            let _ = ctx.arc(tx, ty, 32.0 * flicker, 0.0, std::f64::consts::TAU);
            ctx.fill();
            ctx.set_fill_style_str("#ff9d2e");
            ctx.fill_rect(tx - 3.0, ty - 3.0, 6.0, 6.0);
        }

        ctx.set_stroke_style_str("#5a2d28");
        ctx.stroke_rect(ARENA_X, ARENA_Y, ARENA_W, ARENA_H);

        // Telegraphed boss slams
        for t in &self.telegraphs {
            let p = 1.0 - (t.timer / t.max_timer).clamp(0.0, 1.0);
            ctx.set_fill_style_str("rgba(220, 40, 20, 0.18)");
            ctx.begin_path();
            let _ = ctx.arc(t.x, t.y, t.radius, 0.0, std::f64::consts::TAU);
            ctx.fill();
            ctx.set_stroke_style_str("#ff4d2e");
            ctx.set_line_width(2.0);
            ctx.begin_path();
            let _ = ctx.arc(t.x, t.y, t.radius, 0.0, std::f64::consts::TAU);
            ctx.stroke();
            ctx.set_fill_style_str("rgba(255, 90, 40, 0.32)");
            ctx.begin_path();
            let _ = ctx.arc(t.x, t.y, t.radius * p, 0.0, std::f64::consts::TAU);
            ctx.fill();
            ctx.set_line_width(1.0);
        }

        // Ground loot w/ glowing POE2 loot beams
        ctx.set_font("bold 10px monospace");
        for gl in &self.loot {
            let col = gl.item.rarity.color();
            ctx.set_fill_style_str(col);
            if gl.item.rarity != Rarity::Normal {
                ctx.set_global_alpha(0.28);
                ctx.fill_rect(gl.x - 2.0, gl.y - 46.0, 4.0, 46.0);
                ctx.set_global_alpha(1.0);
            }
            ctx.fill_rect(gl.x - 5.0, gl.y - 4.0, 10.0, 8.0);
            ctx.set_fill_style_str("rgba(10,8,12,0.85)");
            ctx.fill_rect(gl.x - 38.0, gl.y - 22.0, 76.0, 13.0);
            ctx.set_stroke_style_str(col);
            ctx.stroke_rect(gl.x - 38.0, gl.y - 22.0, 76.0, 13.0);
            ctx.set_fill_style_str(col);
            let _ = ctx.fill_text(gl.item.name, gl.x - 34.0, gl.y - 12.0);
        }

        // Sort enemies by Y for depth!
        let mut order: Vec<usize> = (0..self.enemies.len()).collect();
        order.sort_by(|&a, &b| self.enemies[a].y.total_cmp(&self.enemies[b].y));

        for idx in order {
            let e = &self.enemies[idx];
            ctx.set_fill_style_str("rgba(0,0,0,0.5)");
            ctx.begin_path();
            let _ = ctx.ellipse(e.x, e.y + e.radius * 0.72, e.radius * 1.15, e.radius * 0.42, 0.0, 0.0, std::f64::consts::TAU);
            ctx.fill();

            let (img, sz) = match e.kind {
                EEnemyKind::Blight => (&sprites.arpg_slime, 44.0),
                EEnemyKind::Knight => (&sprites.arpg_knight, 54.0),
                EEnemyKind::Cultist => (&sprites.arpg_mage, 54.0),
                EEnemyKind::Boss => (&sprites.arpg_boss, 96.0),
            };
            ctx.save();
            let _ = ctx.translate(e.x, e.y + e.radius * 0.9);
            if e.facing_left {
                let _ = ctx.scale(-1.0, 1.0);
            }
            let drew = crate::sprites::SpriteBank::draw_sprite(ctx, img, 0.0, 0.0, sz, sz, false);
            ctx.restore();
            if !drew {
                ctx.set_fill_style_str("#9e3030");
                ctx.fill_rect(e.x - e.radius, e.y - e.radius, e.radius * 2.0, e.radius * 2.0);
            }
            if e.hit_flash > 0.0 {
                ctx.set_stroke_style_str("#fff2cc");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                let _ = ctx.arc(e.x, e.y - 4.0, e.radius * 1.05, 0.0, std::f64::consts::TAU);
                ctx.stroke();
                ctx.set_line_width(1.0);
            }
            if e.chill_t > 0.0 {
                ctx.set_stroke_style_str("#70d6ff");
                ctx.stroke_rect(e.x - e.radius, e.y - e.radius, e.radius * 2.0, e.radius * 2.0);
            } else if e.burn_t > 0.0 {
                ctx.set_stroke_style_str("#ff7b29");
                ctx.stroke_rect(e.x - e.radius, e.y - e.radius, e.radius * 2.0, e.radius * 2.0);
            }

            let ratio = (e.hp / e.max_hp.max(1.0)).clamp(0.0, 1.0);
            let bw = (e.radius * 2.3).max(28.0);
            let by = e.y - sz * 0.78;
            ctx.set_fill_style_str("#1a0c0c");
            ctx.fill_rect(e.x - bw * 0.5, by, bw, 4.0);
            ctx.set_fill_style_str(if e.kind == EEnemyKind::Boss { "#ff4d2e" } else { "#c92a2a" });
            ctx.fill_rect(e.x - bw * 0.5, by, bw * ratio, 4.0);
        }

        // Player slash arc
        if self.slash_timer > 0.0 {
            let ax = self.px + self.fx * 32.0;
            let ay = self.py + self.fy * 32.0;
            let ang = self.fy.atan2(self.fx);
            ctx.set_stroke_style_str(if self.has_ignite { "#ff9d2e" } else { "#ffd27f" });
            ctx.set_line_width(5.0);
            ctx.begin_path();
            let _ = ctx.arc(ax, ay, 30.0 * self.nova_amp, ang - 1.25, ang + 1.25);
            ctx.stroke();
            ctx.set_line_width(1.0);
        }

        // Player shadow + sprite
        ctx.set_fill_style_str("rgba(0,0,0,0.55)");
        ctx.begin_path();
        let _ = ctx.ellipse(self.px, self.py + 12.0, 16.0, 6.0, 0.0, 0.0, std::f64::consts::TAU);
        ctx.fill();

        let skip_blink = self.invuln > 0.0 && ((self.invuln * 20.0) as i32 % 2 == 0);
        if !skip_blink {
            ctx.save();
            let _ = ctx.translate(self.px, self.py + 15.0);
            if self.facing_left {
                let _ = ctx.scale(-1.0, 1.0);
            }
            let _ = crate::sprites::SpriteBank::draw_sprite(ctx, &sprites.arpg_hero, 0.0, 0.0, 52.0, 52.0, false);
            ctx.restore();
        }
        if self.roll_timer > 0.0 {
            ctx.set_stroke_style_str("#e6c27a");
            ctx.set_line_width(2.0);
            ctx.begin_path();
            let _ = ctx.arc(self.px, self.py - 4.0, 22.0, 0.0, std::f64::consts::TAU);
            ctx.stroke();
            ctx.set_line_width(1.0);
        }

        // Projectiles
        for p in &self.projs {
            let col = if p.friendly {
                if p.is_frost { "#70d6ff" } else { "#ff9d2e" }
            } else {
                "#d94dff"
            };
            ctx.set_fill_style_str(col);
            ctx.begin_path();
            let _ = ctx.arc(p.x, p.y, if p.friendly { 5.0 } else { 4.2 }, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }

        // Particles
        for pt in &self.particles {
            ctx.set_global_alpha((pt.life / pt.max_life).clamp(0.0, 1.0));
            ctx.set_fill_style_str(pt.color);
            ctx.fill_rect(pt.x - pt.size * 0.5, pt.y - pt.size * 0.5, pt.size, pt.size);
        }
        ctx.set_global_alpha(1.0);

        // Floating damage numbers
        for fl in &self.floats {
            ctx.set_font(if fl.crit { "bold 14px monospace" } else { "bold 11px monospace" });
            ctx.set_fill_style_str(fl.color);
            let _ = ctx.fill_text(&fl.text, fl.x - 10.0, fl.y);
        }

        ctx.restore();

        // Top bar (no shake)
        ctx.set_fill_style_str("#121015");
        ctx.fill_rect(0.0, 0.0, W, 42.0);
        ctx.set_stroke_style_str("#6e3a28");
        ctx.stroke_rect(1.0, 1.0, W - 2.0, 40.0);
        ctx.set_font("bold 12px monospace");
        ctx.set_fill_style_str("#e6c27a");
        let _ = ctx.fill_text(&format!("EXILE-98  ACT-I  WAVE:{} (BEST:{})", self.wave, self.best_wave), 12.0, 17.0);
        ctx.set_fill_style_str("#d4d0c8");
        let _ = ctx.fill_text(&format!("LV:{}  SCORE:{}  ATK:{:.0}  CRIT:{:.0}%", self.level, self.score, self.total_atk(), self.total_crit() * 100.0), 12.0, 34.0);
        ctx.set_fill_style_str("#9a928a");
        let _ = ctx.fill_text(&format!("敵:{}  KILL:{}", self.enemies.len(), self.kills), 495.0, 17.0);
        if self.toast_timer > 0.0 {
            ctx.set_fill_style_str(self.toast_color);
            let _ = ctx.fill_text(&self.toast, 280.0, 34.0);
        }

        // Bottom POE2-style HUD bar (orbs + flasks + skills)
        ctx.set_fill_style_str("#0f0d12");
        ctx.fill_rect(0.0, 350.0, W, 50.0);
        ctx.set_stroke_style_str("#6e3a28");
        ctx.stroke_rect(1.0, 351.0, W - 2.0, 48.0);

        // Life Orb
        let hp_r = (self.hp / self.max_hp.max(1.0)).clamp(0.0, 1.0);
        ctx.set_fill_style_str("#210d10");
        ctx.begin_path();
        let _ = ctx.arc(36.0, 375.0, 20.0, 0.0, std::f64::consts::TAU);
        ctx.fill();
        ctx.set_fill_style_str("#b82929");
        ctx.begin_path();
        let _ = ctx.arc(36.0, 375.0, 19.0 * hp_r.sqrt(), 0.0, std::f64::consts::TAU);
        ctx.fill();
        ctx.set_stroke_style_str("#8a5a3a");
        ctx.stroke();
        ctx.set_font("bold 10px monospace");
        ctx.set_fill_style_str("#ffffff");
        let _ = ctx.fill_text(&format!("{:.0}", self.hp), 24.0, 378.0);

        // Mana Orb
        let mp_r = (self.mp / self.max_mp.max(1.0)).clamp(0.0, 1.0);
        ctx.set_fill_style_str("#0d1524");
        ctx.begin_path();
        let _ = ctx.arc(604.0, 375.0, 20.0, 0.0, std::f64::consts::TAU);
        ctx.fill();
        ctx.set_fill_style_str("#2d6cdf");
        ctx.begin_path();
        let _ = ctx.arc(604.0, 375.0, 19.0 * mp_r.sqrt(), 0.0, std::f64::consts::TAU);
        ctx.fill();
        ctx.set_stroke_style_str("#8a5a3a");
        ctx.stroke();
        ctx.set_fill_style_str("#ffffff");
        let _ = ctx.fill_text(&format!("{:.0}", self.mp), 594.0, 378.0);

        // Skill & Flask bar
        ctx.set_fill_style_str("#e6c27a");
        let _ = ctx.fill_text("[Z]斬撃  [X]回避  [C]炎弾  [V]氷波  [E]装備", 80.0, 370.0);
        ctx.set_fill_style_str("#d9534f");
        let _ = ctx.fill_text(&format!("[1]HP瓶:{}/{}", self.life_flask, self.life_flask_max), 80.0, 388.0);
        ctx.set_fill_style_str("#5bc0de");
        let _ = ctx.fill_text(&format!("[2]MP瓶:{}/{}", self.mana_flask, self.mana_flask_max), 190.0, 388.0);
        // EXP bar
        ctx.set_fill_style_str("#222");
        ctx.fill_rect(310.0, 380.0, 250.0, 6.0);
        ctx.set_fill_style_str("#e6c27a");
        ctx.fill_rect(310.0, 380.0, 250.0 * (self.exp as f64 / self.next_exp.max(1) as f64).clamp(0.0, 1.0), 6.0);
        ctx.set_fill_style_str("#b5ada4");
        let _ = ctx.fill_text("EXP", 310.0, 375.0);

        // Level-up 3-choice Support Gem overlay
        if !self.perk_choices.is_empty() {
            ctx.set_fill_style_str("rgba(8,6,10,0.88)");
            ctx.fill_rect(90.0, 96.0, 460.0, 190.0);
            ctx.set_stroke_style_str("#e6c27a");
            ctx.stroke_rect(92.0, 98.0, 456.0, 186.0);
            ctx.set_font("bold 15px monospace");
            ctx.set_fill_style_str("#ffd24d");
            let _ = ctx.fill_text(&format!("LEVEL {} — サポート強化を選択 (1 / 2 / 3)", self.level), 130.0, 128.0);
            for (i, perk) in self.perk_choices.iter().enumerate() {
                let (name, desc) = perk.label();
                let y = 162.0 + i as f64 * 36.0;
                ctx.set_fill_style_str("#211a14");
                ctx.fill_rect(120.0, y - 18.0, 400.0, 28.0);
                ctx.set_stroke_style_str("#8a5a3a");
                ctx.stroke_rect(120.0, y - 18.0, 400.0, 28.0);
                ctx.set_font("bold 13px monospace");
                ctx.set_fill_style_str("#e6c27a");
                let _ = ctx.fill_text(&format!("[{}] {}  —  {}", i + 1, name, desc), 134.0, y);
            }
        }

        // Game Over overlay
        if self.game_over {
            ctx.set_fill_style_str("rgba(10,0,0,0.75)");
            ctx.fill_rect(150.0, 130.0, 340.0, 110.0);
            ctx.set_stroke_style_str("#ff4d2e");
            ctx.stroke_rect(152.0, 132.0, 336.0, 106.0);
            ctx.set_font("bold 22px monospace");
            ctx.set_fill_style_str("#ff4d2e");
            let _ = ctx.fill_text("YOU HAVE FALLEN", 216.0, 174.0);
            ctx.set_font("bold 13px monospace");
            ctx.set_fill_style_str("#f0e6d2");
            let _ = ctx.fill_text(&format!("WAVE {} / SCORE {} — [R/ENTER] 再挑戦", self.wave, self.score), 178.0, 212.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loot_roll_and_equip_boost_stats() {
        let mut g = Exile98::new(42, 1);
        let item = g.roll_loot(true);
        assert!(matches!(item.rarity, Rarity::Rare | Rarity::Unique));
        let before = g.total_atk() + g.max_hp;
        g.loot.push(GroundLoot { x: g.px, y: g.py, item, life: 10.0 });
        assert!(g.try_pickup_loot());
        let after = g.total_atk() + g.max_hp;
        assert!(after > before);
    }

    #[test]
    fn flasks_restore_hp_and_mp() {
        let mut g = Exile98::new(7, 1);
        g.hp = 50.0;
        g.mp = 20.0;
        g.use_life_flask();
        g.use_mana_flask();
        assert!(g.hp > 50.0);
        assert!(g.mp > 20.0);
        assert_eq!(g.life_flask, 2);
        assert_eq!(g.mana_flask, 2);
    }

    #[test]
    fn level_up_offers_3_support_perks_and_applies() {
        let mut g = Exile98::new(99, 1);
        g.gain_exp(100);
        assert_eq!(g.level, 2);
        assert_eq!(g.perk_choices.len(), 3);
        g.choose_perk(0);
        assert!(g.perk_choices.is_empty());
    }

    #[test]
    fn wave_3_spawns_boss_and_step_runs_cleanly() {
        let mut g = Exile98::new(123, 1);
        g.enemies.clear();
        g.spawn_wave(3);
        assert!(g.enemies.iter().any(|e| e.kind == EEnemyKind::Boss));
        g.input.right = true;
        g.trigger_frostwave();
        g.step(0.016);
        assert!(!g.projs.is_empty());
    }
}
