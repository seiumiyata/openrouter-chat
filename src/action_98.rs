//! Ver.3: ACTION-98 — 640x400 PC-98 16-color real-time Action-RPG roguelike.
//! Pure simulation + Canvas2D renderer driven by a lightweight rAF loop in main.rs.

use crate::rogue_classic::Rng;

pub const VIEW_X: f64 = 16.0;
pub const VIEW_Y: f64 = 48.0;
pub const VIEW_W: f64 = 608.0;
pub const VIEW_H: f64 = 336.0;

pub const ARENA_X: f64 = 0.0;
pub const ARENA_Y: f64 = 0.0;
pub const ARENA_W: f64 = 1280.0;
pub const ARENA_H: f64 = 864.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpgUpgrade {
    AtkUp,
    SpeedUp,
    MaxHpUp,
    MagicUp,
    Lifesteal,
    FastSlash,
}

impl ArpgUpgrade {
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            ArpgUpgrade::AtkUp => ("剛剣", "斬撃ダメージ +5"),
            ArpgUpgrade::SpeedUp => ("疾風靴", "移動速度 +15%"),
            ArpgUpgrade::MaxHpUp => ("生命の器", "最大HP+25 & 全回復"),
            ArpgUpgrade::MagicUp => ("炎導書", "魔法威力+8 & MP+20"),
            ArpgUpgrade::Lifesteal => ("吸血紋", "撃破時 HP+4"),
            ArpgUpgrade::FastSlash => ("連撃", "斬撃CD短縮"),
        }
    }
}

const ALL_UPGRADES: &[ArpgUpgrade] = &[
    ArpgUpgrade::AtkUp,
    ArpgUpgrade::SpeedUp,
    ArpgUpgrade::MaxHpUp,
    ArpgUpgrade::MagicUp,
    ArpgUpgrade::Lifesteal,
    ArpgUpgrade::FastSlash,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AEnemyKind {
    Slime,
    Knight,
    Mage,
    Boss,
}

#[derive(Debug, Clone)]
pub struct AEnemy {
    pub x: f64,
    pub y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub speed: f64,
    pub atk: f64,
    pub radius: f64,
    pub kind: AEnemyKind,
    pub shoot_cd: f64,
    pub hit_flash: f64,
}

#[derive(Debug, Clone)]
pub struct Projectile {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub friendly: bool,
    pub dmg: f64,
    pub life: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropKind {
    Heart,
    MpOrb,
    Gold,
}

#[derive(Debug, Clone)]
pub struct DropItem {
    pub x: f64,
    pub y: f64,
    pub kind: DropKind,
    pub life: f64,
}

#[derive(Debug, Clone, Default)]
pub struct InputState {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

#[derive(Debug, Clone)]
pub struct Action98 {
    rng: Rng,
    pub px: f64,
    pub py: f64,
    pub fx: f64,
    pub fy: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub mp: f64,
    pub max_mp: f64,
    pub atk: f64,
    pub magic_dmg: f64,
    pub speed: f64,
    pub slash_cd: f64,
    pub slash_cd_max: f64,
    pub slash_timer: f64,
    pub dash_cd: f64,
    pub dash_timer: f64,
    pub invuln: f64,
    pub hitstop: f64,
    pub lifesteal: f64,
    pub wave: u32,
    pub score: u32,
    pub best_wave: u32,
    pub enemies: Vec<AEnemy>,
    pub projectiles: Vec<Projectile>,
    pub drops: Vec<DropItem>,
    pub pending_upgrades: Option<[ArpgUpgrade; 3]>,
    pub game_over: bool,
    pub input: InputState,
}

impl Action98 {
    pub fn new(seed: u32, best_wave: u32) -> Self {
        let mut g = Self {
            rng: Rng::new(seed),
            px: ARENA_X + ARENA_W / 2.0,
            py: ARENA_Y + ARENA_H / 2.0,
            fx: 1.0,
            fy: 0.0,
            hp: 100.0,
            max_hp: 100.0,
            mp: 50.0,
            max_mp: 50.0,
            atk: 18.0,
            magic_dmg: 24.0,
            speed: 145.0,
            slash_cd: 0.0,
            slash_cd_max: 0.28,
            slash_timer: 0.0,
            dash_cd: 0.0,
            dash_timer: 0.0,
            invuln: 0.0,
            hitstop: 0.0,
            lifesteal: 0.0,
            wave: 1,
            score: 0,
            best_wave,
            enemies: Vec::new(),
            projectiles: Vec::new(),
            drops: Vec::new(),
            pending_upgrades: None,
            game_over: false,
            input: InputState::default(),
        };
        g.spawn_wave();
        g
    }

    pub fn restart(&mut self, seed: u32) {
        let best = self.best_wave.max(self.wave);
        *self = Self::new(seed, best);
    }

    pub fn spawn_wave(&mut self) {
        self.enemies.clear();
        self.projectiles.clear();
        let w = self.wave as f64;
        let is_boss_wave = self.wave % 3 == 0;
        let count = (3 + self.wave as usize).min(12);

        for i in 0..count {
            let side = i % 4;
            let (ex, ey) = match side {
                0 => (ARENA_X + 24.0, ARENA_Y + 30.0 + (i * 29) as f64 % (ARENA_H - 60.0)),
                1 => (ARENA_X + ARENA_W - 24.0, ARENA_Y + 30.0 + (i * 37) as f64 % (ARENA_H - 60.0)),
                2 => (ARENA_X + 30.0 + (i * 53) as f64 % (ARENA_W - 60.0), ARENA_Y + 24.0),
                _ => (ARENA_X + 30.0 + (i * 61) as f64 % (ARENA_W - 60.0), ARENA_Y + ARENA_H - 24.0),
            };
            let kind = match self.rng.range(0, 100) {
                0..=45 => AEnemyKind::Slime,
                46..=75 => AEnemyKind::Knight,
                _ => AEnemyKind::Mage,
            };
            let (hp, speed, atk, radius) = match kind {
                AEnemyKind::Slime => (26.0 + w * 6.0, 52.0 + w * 2.0, 8.0 + w, 10.0),
                AEnemyKind::Knight => (48.0 + w * 10.0, 42.0 + w * 1.5, 13.0 + w * 1.5, 12.0),
                AEnemyKind::Mage => (32.0 + w * 6.0, 34.0, 10.0 + w, 10.0),
                AEnemyKind::Boss => (160.0 + w * 30.0, 48.0, 18.0 + w * 2.0, 18.0),
            };
            self.enemies.push(AEnemy {
                x: ex,
                y: ey,
                hp,
                max_hp: hp,
                speed,
                atk,
                radius,
                kind,
                shoot_cd: 1.5 + (i as f64) * 0.2,
                hit_flash: 0.0,
            });
        }

        if is_boss_wave {
            let hp = 150.0 + w * 35.0;
            self.enemies.push(AEnemy {
                x: ARENA_X + ARENA_W / 2.0,
                y: ARENA_Y + 42.0,
                hp,
                max_hp: hp,
                speed: 50.0 + w,
                atk: 18.0 + w * 2.0,
                radius: 18.0,
                kind: AEnemyKind::Boss,
                shoot_cd: 1.2,
                hit_flash: 0.0,
            });
        }

        if self.wave > self.best_wave {
            self.best_wave = self.wave;
        }
    }

    pub fn trigger_slash(&mut self) {
        if self.game_over || self.pending_upgrades.is_some() || self.slash_cd > 0.0 {
            return;
        }
        self.slash_cd = self.slash_cd_max;
        self.slash_timer = 0.14;
        let sx = self.px + self.fx * 28.0;
        let sy = self.py + self.fy * 28.0;
        let mut hit_any = false;
        let mut kills = 0u32;

        for e in &mut self.enemies {
            let dx = e.x - sx;
            let dy = e.y - sy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 34.0 + e.radius {
                e.hp -= self.atk;
                e.hit_flash = 0.12;
                let nx = if dist > 0.1 { dx / dist } else { self.fx };
                let ny = if dist > 0.1 { dy / dist } else { self.fy };
                e.x = (e.x + nx * 18.0).clamp(ARENA_X + 12.0, ARENA_X + ARENA_W - 12.0);
                e.y = (e.y + ny * 18.0).clamp(ARENA_Y + 12.0, ARENA_Y + ARENA_H - 12.0);
                hit_any = true;
            }
        }
        if hit_any {
            self.hitstop = 0.025;
        }
        let mut spawned_drops = Vec::new();
        self.enemies.retain(|e| {
            if e.hp <= 0.0 {
                kills += 1;
                spawned_drops.push((e.x, e.y));
                false
            } else {
                true
            }
        });
        for (x, y) in spawned_drops {
            self.spawn_drop(x, y);
        }
        if kills > 0 {
            self.score += kills * 100;
            self.hp = (self.hp + self.lifesteal * kills as f64).min(self.max_hp);
        }
    }

    pub fn trigger_dash(&mut self) {
        if self.game_over || self.pending_upgrades.is_some() || self.dash_cd > 0.0 {
            return;
        }
        self.dash_cd = 0.9;
        self.dash_timer = 0.16;
        self.invuln = 0.24;
    }

    pub fn trigger_fireball(&mut self) {
        if self.game_over || self.pending_upgrades.is_some() || self.mp < 12.0 {
            return;
        }
        self.mp -= 12.0;
        self.projectiles.push(Projectile {
            x: self.px + self.fx * 14.0,
            y: self.py + self.fy * 14.0,
            vx: self.fx * 280.0,
            vy: self.fy * 280.0,
            friendly: true,
            dmg: self.magic_dmg,
            life: 2.0,
        });
    }

    pub fn choose_upgrade(&mut self, slot: usize) {
        let Some(ups) = self.pending_upgrades.take() else {
            return;
        };
        match ups[slot.min(2)] {
            ArpgUpgrade::AtkUp => self.atk += 5.0,
            ArpgUpgrade::SpeedUp => self.speed *= 1.15,
            ArpgUpgrade::MaxHpUp => {
                self.max_hp += 25.0;
                self.hp = self.max_hp;
            }
            ArpgUpgrade::MagicUp => {
                self.magic_dmg += 8.0;
                self.max_mp += 20.0;
                self.mp = self.max_mp;
            }
            ArpgUpgrade::Lifesteal => self.lifesteal += 4.0,
            ArpgUpgrade::FastSlash => self.slash_cd_max = (self.slash_cd_max * 0.82).max(0.14),
        }
        self.wave += 1;
        self.spawn_wave();
    }

    fn spawn_drop(&mut self, x: f64, y: f64) {
        let roll = self.rng.range(0, 100);
        let kind = if roll < 32 {
            DropKind::Heart
        } else if roll < 62 {
            DropKind::MpOrb
        } else {
            DropKind::Gold
        };
        self.drops.push(DropItem { x, y, kind, life: 12.0 });
    }

    pub fn step(&mut self, dt_raw: f64) {
        if self.game_over || self.pending_upgrades.is_some() {
            return;
        }
        let dt = dt_raw.clamp(0.0, 0.05);
        if self.hitstop > 0.0 {
            self.hitstop -= dt;
            return;
        }

        self.slash_cd = (self.slash_cd - dt).max(0.0);
        self.slash_timer = (self.slash_timer - dt).max(0.0);
        self.dash_cd = (self.dash_cd - dt).max(0.0);
        self.dash_timer = (self.dash_timer - dt).max(0.0);
        self.invuln = (self.invuln - dt).max(0.0);
        self.mp = (self.mp + 4.5 * dt).min(self.max_mp);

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
        }
        let spd = if self.dash_timer > 0.0 {
            self.speed * 2.8
        } else {
            self.speed
        };
        let move_x = if self.dash_timer > 0.0 && len == 0.0 { self.fx } else { mx };
        let move_y = if self.dash_timer > 0.0 && len == 0.0 { self.fy } else { my };
        self.px = (self.px + move_x * spd * dt).clamp(ARENA_X + 12.0, ARENA_X + ARENA_W - 12.0);
        self.py = (self.py + move_y * spd * dt).clamp(ARENA_Y + 12.0, ARENA_Y + ARENA_H - 12.0);

        // Update enemies
        let mut new_enemy_shots = Vec::new();
        for e in &mut self.enemies {
            e.hit_flash = (e.hit_flash - dt).max(0.0);
            let dx = self.px - e.x;
            let dy = self.py - e.y;
            let dist = (dx * dx + dy * dy).sqrt().max(0.001);
            let desired_move = match e.kind {
                AEnemyKind::Mage if dist < 130.0 => -0.3,
                _ => 1.0,
            };
            e.x = (e.x + (dx / dist) * e.speed * desired_move * dt)
                .clamp(ARENA_X + 12.0, ARENA_X + ARENA_W - 12.0);
            e.y = (e.y + (dy / dist) * e.speed * desired_move * dt)
                .clamp(ARENA_Y + 12.0, ARENA_Y + ARENA_H - 12.0);

            if matches!(e.kind, AEnemyKind::Mage | AEnemyKind::Boss) {
                e.shoot_cd -= dt;
                if e.shoot_cd <= 0.0 {
                    e.shoot_cd = if e.kind == AEnemyKind::Boss { 1.4 } else { 2.4 };
                    new_enemy_shots.push(Projectile {
                        x: e.x,
                        y: e.y,
                        vx: (dx / dist) * 140.0,
                        vy: (dy / dist) * 140.0,
                        friendly: false,
                        dmg: e.atk * 0.8,
                        life: 3.0,
                    });
                }
            }

            // Contact damage
            if dist < e.radius + 9.0 && self.invuln <= 0.0 {
                self.hp -= e.atk;
                self.invuln = 0.55;
            }
        }
        self.projectiles.extend(new_enemy_shots);

        // Update projectiles
        let mut drops_to_spawn = Vec::new();
        let mut kills = 0u32;
        self.projectiles.retain_mut(|p| {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
            if p.life <= 0.0
                || p.x < ARENA_X
                || p.x > ARENA_X + ARENA_W
                || p.y < ARENA_Y
                || p.y > ARENA_Y + ARENA_H
            {
                return false;
            }
            if p.friendly {
                for e in &mut self.enemies {
                    let dx = e.x - p.x;
                    let dy = e.y - p.y;
                    if (dx * dx + dy * dy).sqrt() <= e.radius + 6.0 {
                        e.hp -= p.dmg;
                        e.hit_flash = 0.12;
                        if e.hp <= 0.0 {
                            kills += 1;
                            drops_to_spawn.push((e.x, e.y));
                        }
                        return false;
                    }
                }
                true
            } else {
                let dx = self.px - p.x;
                let dy = self.py - p.y;
                if (dx * dx + dy * dy).sqrt() <= 11.0 {
                    if self.invuln <= 0.0 {
                        self.hp -= p.dmg;
                        self.invuln = 0.45;
                    }
                    return false;
                }
                true
            }
        });
        self.enemies.retain(|e| e.hp > 0.0);
        for (x, y) in drops_to_spawn {
            self.spawn_drop(x, y);
        }
        if kills > 0 {
            self.score += kills * 120;
            self.hp = (self.hp + self.lifesteal * kills as f64).min(self.max_hp);
        }

        // Update drops
        let mut collected_hp = 0.0;
        let mut collected_mp = 0.0;
        let mut collected_score = 0u32;
        self.drops.retain_mut(|d| {
            d.life -= dt;
            let dx = self.px - d.x;
            let dy = self.py - d.y;
            if (dx * dx + dy * dy).sqrt() <= 18.0 {
                match d.kind {
                    DropKind::Heart => collected_hp += 16.0,
                    DropKind::MpOrb => collected_mp += 18.0,
                    DropKind::Gold => collected_score += 50,
                }
                return false;
            }
            d.life > 0.0
        });
        self.hp = (self.hp + collected_hp).min(self.max_hp);
        self.mp = (self.mp + collected_mp).min(self.max_mp);
        self.score += collected_score;

        if self.hp <= 0.0 {
            self.hp = 0.0;
            self.game_over = true;
            if self.wave > self.best_wave {
                self.best_wave = self.wave;
            }
            return;
        }

        if self.enemies.is_empty() {
            let mut pool = ALL_UPGRADES.to_vec();
            let mut chosen = [ArpgUpgrade::AtkUp; 3];
            for slot in &mut chosen {
                let i = self.rng.range(0, pool.len());
                *slot = pool.remove(i);
            }
            self.pending_upgrades = Some(chosen);
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw(&self, ctx: &web_sys::CanvasRenderingContext2d, sprites: &crate::sprites::SpriteBank) {
        // Dark obsidian crypt backdrop (POE2 mood)
        ctx.set_fill_style_str("#09080c");
        ctx.fill_rect(0.0, 0.0, 640.0, 400.0);

        // Top HUD bar (weathered iron + ember gold)
        ctx.set_fill_style_str("#141117");
        ctx.fill_rect(0.0, 0.0, 640.0, 42.0);
        ctx.set_stroke_style_str("#6e3a28");
        ctx.stroke_rect(1.0, 1.0, 638.0, 40.0);

        ctx.set_font("bold 12px monospace");
        ctx.set_fill_style_str("#e6c27a");
        let _ = ctx.fill_text(&format!("ACTION-98  WAVE:{} (BEST:{})", self.wave, self.best_wave), 12.0, 18.0);
        ctx.set_fill_style_str("#d4d0c8");
        let _ = ctx.fill_text(&format!("SCORE:{}  ENEMY:{}", self.score, self.enemies.len()), 12.0, 34.0);

        // HP bar (crimson blood globe style)
        ctx.set_fill_style_str("#211214");
        ctx.fill_rect(260.0, 8.0, 150.0, 10.0);
        ctx.set_fill_style_str("#b82929");
        ctx.fill_rect(260.0, 8.0, 150.0 * (self.hp / self.max_hp.max(1.0)).clamp(0.0, 1.0), 10.0);
        ctx.set_fill_style_str("#f0e6d2");
        let _ = ctx.fill_text(&format!("HP {:.0}/{:.0}", self.hp, self.max_hp), 418.0, 17.0);

        // MP bar (cold sapphire)
        ctx.set_fill_style_str("#101624");
        ctx.fill_rect(260.0, 23.0, 150.0, 10.0);
        ctx.set_fill_style_str("#2d6cdf");
        ctx.fill_rect(260.0, 23.0, 150.0 * (self.mp / self.max_mp.max(1.0)).clamp(0.0, 1.0), 10.0);
        ctx.set_fill_style_str("#9ac2ff");
        let _ = ctx.fill_text(&format!("MP {:.0}/{:.0}", self.mp, self.max_mp), 418.0, 32.0);

        ctx.set_fill_style_str("#9a928a");
        let _ = ctx.fill_text("Z/SPC:斬 X/SHF:回避 C:魔法", 498.0, 34.0);

        // Clipped scrolling camera centered on the player
        let cam_x = (self.px - VIEW_W * 0.5).clamp(ARENA_X, (ARENA_X + ARENA_W - VIEW_W).max(ARENA_X));
        let cam_y = (self.py - VIEW_H * 0.5).clamp(ARENA_Y, (ARENA_Y + ARENA_H - VIEW_H).max(ARENA_Y));

        ctx.save();
        ctx.begin_path();
        ctx.rect(VIEW_X, VIEW_Y, VIEW_W, VIEW_H);
        ctx.clip();
        let _ = ctx.translate(VIEW_X - cam_x, VIEW_Y - cam_y);

        // Rich procedural ruined-crypt cobblestone floor
        const TILE: f64 = 48.0;
        let tx0 = (cam_x / TILE).floor().max(0.0) as i32;
        let ty0 = (cam_y / TILE).floor().max(0.0) as i32;
        let tx1 = ((cam_x + VIEW_W) / TILE).ceil().min(ARENA_W / TILE) as i32;
        let ty1 = ((cam_y + VIEW_H) / TILE).ceil().min(ARENA_H / TILE) as i32;

        for ty in ty0..ty1 {
            for tx in tx0..tx1 {
                let x = tx as f64 * TILE;
                let y = ty as f64 * TILE;
                let h = ((tx.wrapping_mul(73856093)) ^ (ty.wrapping_mul(19349663))) & 0xFF;
                let base = match (tx + ty) & 1 {
                    0 => "#191720",
                    _ => "#14121a",
                };
                ctx.set_fill_style_str(base);
                ctx.fill_rect(x, y, TILE, TILE);
                ctx.set_stroke_style_str("#26222f");
                ctx.stroke_rect(x + 0.5, y + 0.5, TILE - 1.0, TILE - 1.0);

                // Inner weathered bevel
                ctx.set_fill_style_str("rgba(255,240,220,0.025)");
                ctx.fill_rect(x + 2.0, y + 2.0, TILE - 4.0, 2.0);
                if h % 5 == 0 {
                    // Floor crack
                    ctx.set_fill_style_str("#0c0a10");
                    ctx.fill_rect(x + 12.0, y + 20.0, 14.0, 2.0);
                    ctx.fill_rect(x + 24.0, y + 22.0, 6.0, 2.0);
                } else if h % 9 == 0 {
                    // Moss patch
                    ctx.set_fill_style_str("rgba(48, 86, 54, 0.45)");
                    ctx.fill_rect(x + 8.0, y + 34.0, 10.0, 6.0);
                    ctx.fill_rect(x + 14.0, y + 30.0, 6.0, 5.0);
                } else if h % 13 == 0 {
                    // Scattered ash / pebbles
                    ctx.set_fill_style_str("#3a3444");
                    ctx.fill_rect(x + 30.0, y + 14.0, 4.0, 3.0);
                    ctx.fill_rect(x + 34.0, y + 19.0, 3.0, 2.0);
                }
            }
        }

        // Warm flickering torch braziers scattered through the crypt
        let braziers = [
            (180.0, 160.0), (640.0, 160.0), (1100.0, 160.0),
            (180.0, 432.0), (640.0, 432.0), (1100.0, 432.0),
            (180.0, 704.0), (640.0, 704.0), (1100.0, 704.0),
        ];
        for (bx, by) in braziers {
            if bx + 110.0 < cam_x || bx - 110.0 > cam_x + VIEW_W || by + 110.0 < cam_y || by - 110.0 > cam_y + VIEW_H {
                continue;
            }
            ctx.set_fill_style_str("rgba(255, 130, 35, 0.08)");
            ctx.begin_path();
            let _ = ctx.arc(bx, by, 104.0, 0.0, std::f64::consts::TAU);
            ctx.fill();
            ctx.set_fill_style_str("rgba(255, 180, 60, 0.14)");
            ctx.begin_path();
            let _ = ctx.arc(bx, by, 42.0, 0.0, std::f64::consts::TAU);
            ctx.fill();
            // Stone pedestal
            ctx.set_fill_style_str("#322c38");
            ctx.fill_rect(bx - 8.0, by - 4.0, 16.0, 12.0);
            ctx.set_fill_style_str("#ff9d2e");
            ctx.fill_rect(bx - 5.0, by - 10.0, 10.0, 8.0);
            ctx.set_fill_style_str("#ffe680");
            ctx.fill_rect(bx - 3.0, by - 12.0, 6.0, 6.0);
        }

        // World outer stone wall border
        ctx.set_stroke_style_str("#7a3a2a");
        ctx.set_line_width(6.0);
        ctx.stroke_rect(ARENA_X + 3.0, ARENA_Y + 3.0, ARENA_W - 6.0, ARENA_H - 6.0);
        ctx.set_line_width(1.0);

        // Drops
        for d in &self.drops {
            let col = match d.kind {
                DropKind::Heart => "#ff4d4d",
                DropKind::MpOrb => "#4f9dff",
                DropKind::Gold => "#ffd24d",
            };
            ctx.set_fill_style_str(col);
            ctx.begin_path();
            let _ = ctx.arc(d.x, d.y, 5.5, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }

        // Enemies (BIG POE2-inspired realistic dark fantasy sprites with grounded shadow + facing flip)
        for e in &self.enemies {
            ctx.set_fill_style_str("rgba(0,0,0,0.48)");
            ctx.begin_path();
            let _ = ctx.ellipse(e.x, e.y + e.radius * 0.78, e.radius * 1.25, e.radius * 0.45, 0.0, 0.0, std::f64::consts::TAU);
            ctx.fill();

            let (img, sz) = match e.kind {
                AEnemyKind::Slime => (&sprites.arpg_slime, 54.0),
                AEnemyKind::Knight => (&sprites.arpg_knight, 66.0),
                AEnemyKind::Mage => (&sprites.arpg_mage, 66.0),
                AEnemyKind::Boss => (&sprites.arpg_boss, 116.0),
            };
            ctx.save();
            let _ = ctx.translate(e.x, e.y + e.radius * 1.0);
            if e.x > self.px {
                let _ = ctx.scale(-1.0, 1.0);
            }
            let drew = crate::sprites::SpriteBank::draw_sprite(ctx, img, 0.0, 0.0, sz, sz, false);
            ctx.restore();

            if !drew || e.hit_flash > 0.0 {
                if !drew {
                    let col = match e.kind {
                        AEnemyKind::Slime => "#54a854",
                        AEnemyKind::Knight => "#a89870",
                        AEnemyKind::Mage => "#b868b8",
                        AEnemyKind::Boss => "#d93838",
                    };
                    ctx.set_fill_style_str(col);
                    ctx.fill_rect(e.x - e.radius, e.y - e.radius, e.radius * 2.0, e.radius * 2.0);
                } else {
                    ctx.set_stroke_style_str("#fff2cc");
                    ctx.set_line_width(2.0);
                    ctx.begin_path();
                    let _ = ctx.arc(e.x, e.y - 6.0, e.radius * 1.15, 0.0, std::f64::consts::TAU);
                    ctx.stroke();
                    ctx.set_line_width(1.0);
                }
            }

            let r = (e.hp / e.max_hp.max(1.0)).clamp(0.0, 1.0);
            let bar_y = e.y - sz * 0.82;
            let bar_w = (e.radius * 2.4).max(32.0);
            ctx.set_fill_style_str("#1a0c0c");
            ctx.fill_rect(e.x - bar_w * 0.5, bar_y, bar_w, 4.0);
            ctx.set_fill_style_str(if e.kind == AEnemyKind::Boss { "#ff4d2e" } else { "#c92a2a" });
            ctx.fill_rect(e.x - bar_w * 0.5, bar_y, bar_w * r, 4.0);
        }

        // Slash effect
        if self.slash_timer > 0.0 {
            let sx = self.px + self.fx * 32.0;
            let sy = self.py + self.fy * 32.0;
            ctx.set_stroke_style_str("#ffd27f");
            ctx.set_line_width(5.0);
            ctx.begin_path();
            let ang = self.fy.atan2(self.fx);
            let _ = ctx.arc(sx, sy, 28.0, ang - 1.15, ang + 1.15);
            ctx.stroke();
            ctx.set_line_width(1.0);
        }

        // Player (BIG POE2-inspired exile warrior sprite)
        ctx.set_fill_style_str("rgba(0,0,0,0.55)");
        ctx.begin_path();
        let _ = ctx.ellipse(self.px, self.py + 14.0, 18.0, 7.0, 0.0, 0.0, std::f64::consts::TAU);
        ctx.fill();

        let blink_skip = self.invuln > 0.0 && ((self.invuln * 20.0) as i32 % 2 == 0);
        if !blink_skip {
            ctx.save();
            let _ = ctx.translate(self.px, self.py + 17.0);
            if self.fx < -0.1 {
                let _ = ctx.scale(-1.0, 1.0);
            }
            let drew_hero = crate::sprites::SpriteBank::draw_sprite(
                ctx,
                &sprites.arpg_hero,
                0.0,
                0.0,
                64.0,
                64.0,
                false,
            );
            ctx.restore();
            if !drew_hero {
                ctx.set_fill_style_str("#54ffff");
                ctx.fill_rect(self.px - 9.0, self.py - 9.0, 18.0, 18.0);
            }
        }
        if self.dash_timer > 0.0 {
            ctx.set_stroke_style_str("#ffd27f");
            ctx.set_line_width(2.0);
            ctx.begin_path();
            let _ = ctx.arc(self.px, self.py - 6.0, 26.0, 0.0, std::f64::consts::TAU);
            ctx.stroke();
            ctx.set_line_width(1.0);
        }

        // Projectiles
        for p in &self.projectiles {
            ctx.set_fill_style_str(if p.friendly { "#ff9d2e" } else { "#d94dff" });
            ctx.begin_path();
            let _ = ctx.arc(p.x, p.y, 5.5, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }

        ctx.restore();

        // Viewport frame border
        ctx.set_stroke_style_str("#6e3a28");
        ctx.stroke_rect(VIEW_X - 0.5, VIEW_Y - 0.5, VIEW_W + 1.0, VIEW_H + 1.0);

        // Sleek corner minimap (bottom-right inside viewport)
        let mm_w = 96.0;
        let mm_h = 64.0;
        let mm_x = VIEW_X + VIEW_W - mm_w - 8.0;
        let mm_y = VIEW_Y + VIEW_H - mm_h - 8.0;
        ctx.set_fill_style_str("rgba(8,6,12,0.72)");
        ctx.fill_rect(mm_x, mm_y, mm_w, mm_h);
        ctx.set_stroke_style_str("#6e3a28");
        ctx.stroke_rect(mm_x, mm_y, mm_w, mm_h);
        for e in &self.enemies {
            let mx = mm_x + (e.x / ARENA_W) * mm_w;
            let my = mm_y + (e.y / ARENA_H) * mm_h;
            let sz = if e.kind == AEnemyKind::Boss { 4.5 } else { 2.5 };
            ctx.set_fill_style_str(if e.kind == AEnemyKind::Boss { "#ff4d2e" } else { "#cc3333" });
            ctx.fill_rect(mx - sz * 0.5, my - sz * 0.5, sz, sz);
        }
        let pmx = mm_x + (self.px / ARENA_W) * mm_w;
        let pmy = mm_y + (self.py / ARENA_H) * mm_h;
        ctx.set_fill_style_str("#ffd24d");
        ctx.fill_rect(pmx - 2.0, pmy - 2.0, 4.0, 4.0);

        // Wave-clear 3-choice upgrade overlay
        if let Some(ups) = self.pending_upgrades {
            ctx.set_fill_style_str("rgba(0, 0, 32, 0.92)");
            ctx.fill_rect(120.0, 110.0, 400.0, 170.0);
            ctx.set_stroke_style_str("#ffff54");
            ctx.stroke_rect(120.0, 110.0, 400.0, 170.0);
            ctx.set_font("bold 16px monospace");
            ctx.set_fill_style_str("#ffff54");
            let _ = ctx.fill_text(&format!("WAVE {} CLEAR! 強化を選択 ([1][2][3])", self.wave), 146.0, 144.0);
            ctx.set_font("14px monospace");
            for (i, u) in ups.iter().enumerate() {
                let (name, desc) = u.label();
                ctx.set_fill_style_str("#54ffff");
                let _ = ctx.fill_text(&format!("[{}] {} : {}", i + 1, name, desc), 150.0, 182.0 + i as f64 * 32.0);
            }
        }

        if self.game_over {
            ctx.set_fill_style_str("rgba(40, 0, 0, 0.85)");
            ctx.fill_rect(160.0, 140.0, 320.0, 110.0);
            ctx.set_stroke_style_str("#ff5454");
            ctx.stroke_rect(160.0, 140.0, 320.0, 110.0);
            ctx.set_font("bold 20px monospace");
            ctx.set_fill_style_str("#ff5454");
            let _ = ctx.fill_text("GAME OVER", 262.0, 178.0);
            ctx.set_font("13px monospace");
            ctx.set_fill_style_str("#ffffff");
            let _ = ctx.fill_text(&format!("WAVE:{}  SCORE:{}", self.wave, self.score), 240.0, 206.0);
            ctx.set_fill_style_str("#ffff54");
            let _ = ctx.fill_text("[R] 再挑戦   [ESC] 戻る", 224.0, 232.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawns_wave_and_clamps_player() {
        let mut g = Action98::new(11, 1);
        assert!(!g.enemies.is_empty());
        g.input.left = true;
        for _ in 0..200 {
            g.step(0.03);
        }
        assert!(g.px >= ARENA_X + 12.0);
    }

    #[test]
    fn slash_damages_enemy_in_front() {
        let mut g = Action98::new(22, 1);
        g.enemies.clear();
        g.fx = 1.0;
        g.fy = 0.0;
        g.enemies.push(AEnemy {
            x: g.px + 28.0,
            y: g.py,
            hp: 10.0,
            max_hp: 10.0,
            speed: 0.0,
            atk: 5.0,
            radius: 10.0,
            kind: AEnemyKind::Slime,
            shoot_cd: 1.0,
            hit_flash: 0.0,
        });
        g.trigger_slash();
        assert!(g.enemies.is_empty());
        assert!(g.score >= 100);
    }

    #[test]
    fn wave_upgrade_advances_wave() {
        let mut g = Action98::new(33, 1);
        g.pending_upgrades = Some([ArpgUpgrade::AtkUp, ArpgUpgrade::SpeedUp, ArpgUpgrade::MaxHpUp]);
        let atk_before = g.atk;
        g.choose_upgrade(0);
        assert_eq!(g.wave, 2);
        assert!(g.atk > atk_before);
    }
}
