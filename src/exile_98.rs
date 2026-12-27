//! Ver.4 EXILE-98 v2 — Path of Exile 2–inspired Hack-and-Slash ARPG (Rust + WASM).
//! Full exploration maps, town camp, waypoint, stash, salvage, crafting orbs,
//! 4 active skill gems x 3 linked support gems, 36-node passive tree, 3 classes,
//! stagger/heavy-stun combat, flasks, energy shield, Atlas endgame, and save persistence.

use crate::exile_data::{
    apply_orb, calc_skill_stats, can_allocate_node, randf, roll_item, salvage_reward, xorshift32,
    AffixStat, CharClass, LootItem, OrbKind, OrbWallet, RareMod, SkillGem, SkillSlot, Slot,
    SupportGem, ZoneKind, PASSIVE_NODES,
};
use crate::exile_world::{
    generate_zone, slot_index, EnemyArchetype, EnemyTier, ExileSave, FacilityKind, ZoneMap,
};

pub const VIEW_W: f64 = 640.0;
pub const VIEW_H: f64 = 400.0;
pub const INVENTORY_CAP: usize = 16;
pub const STASH_CAP: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayMode {
    None,
    ClassSelect,
    Inventory,
    Skills,
    Passives,
    Waypoint,
    Stash,
    Salvage,
    AtlasDevice,
    Minimap,
}

#[derive(Debug, Clone)]
pub struct EEnemy {
    pub x: f64,
    pub y: f64,
    pub home_x: f64,
    pub home_y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub stagger: f64,
    pub max_stagger: f64,
    pub stunned_t: f64,
    pub speed: f64,
    pub atk: f64,
    pub radius: f64,
    pub tier: EnemyTier,
    pub archetype: EnemyArchetype,
    pub rare_mod: Option<RareMod>,
    pub aggro: bool,
    pub attack_cd: f64,
    pub hit_flash: f64,
    pub burn_t: f64,
    pub chill_t: f64,
    pub facing_left: bool,
    pub phase2: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElemKind {
    Physical,
    Fire,
    Cold,
    Light,
}

#[derive(Debug, Clone)]
pub struct EProj {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub dmg: f64,
    pub stagger: f64,
    pub life: f64,
    pub friendly: bool,
    pub color: &'static str,
    pub elem: ElemKind,
    pub radius: f64,
    pub pierce: u32,
    pub hit_ids: Vec<usize>,
    pub ignite: bool,
    pub freeze: bool,
    pub leech: f64,
    pub crit_bonus: f64,
    pub crit_mult_bonus: f64,
}

#[derive(Debug, Clone)]
pub struct Telegraph {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub timer: f64,
    pub max_timer: f64,
    pub dmg: f64,
    pub friendly: bool,
    pub color: &'static str,
    pub elem: ElemKind,
    pub stagger: f64,
}

#[derive(Debug, Clone)]
pub struct SlashFx {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub radius: f64,
    pub timer: f64,
    pub max_timer: f64,
    pub color: &'static str,
    pub is_ring: bool,
}

#[derive(Debug, Clone)]
pub struct BeamFx {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub timer: f64,
    pub color: &'static str,
}

#[derive(Debug, Clone)]
pub struct GroundLoot {
    pub x: f64,
    pub y: f64,
    pub item: Option<LootItem>,
    pub orb: Option<OrbKind>,
    pub gem: Option<SupportGem>,
    pub skill_gem: Option<SkillGem>,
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
pub struct ComputedStats {
    pub atk: f64,
    pub max_hp: f64,
    pub max_es: f64,
    pub max_mp: f64,
    pub speed: f64,
    pub atk_speed: f64,
    pub crit_chance: f64,
    pub crit_mult: f64,
    pub leech: f64,
    pub stagger_mult: f64,
    pub item_rarity: f64,
    pub fire_res: f64,
    pub cold_res: f64,
    pub light_res: f64,
}

#[derive(Debug, Clone)]
pub struct Exile98 {
    pub rng: u32,
    pub time: f64,
    pub save_dirty: bool,
    // Character
    pub class: CharClass,
    pub level: u32,
    pub exp: u32,
    pub next_exp: u32,
    pub passive_points: u32,
    pub allocated_nodes: Vec<usize>,
    pub equipped: [Option<LootItem>; 6],
    pub inventory: Vec<LootItem>,
    pub stash: Vec<LootItem>,
    pub orbs: OrbWallet,
    pub skills: [SkillSlot; 4],
    pub unlocked_skills: Vec<SkillGem>,
    pub unlocked_supports: Vec<SupportGem>,
    pub unlocked_zones: Vec<ZoneKind>,
    pub cleared_bosses: Vec<ZoneKind>,
    pub atlas_tier: u32,
    pub best_atlas_tier: u32,
    pub kills: u32,
    pub next_item_id: u32,
    // Compatibility field kept for main.rs best-score tracking
    pub best_wave: u32,
    // World
    pub map: ZoneMap,
    pub zone_seed: u32,
    pub zone_boss_alive: bool,
    pub atlas_mod_label: String,
    pub cam_x: f64,
    pub cam_y: f64,
    // Player runtime
    pub px: f64,
    pub py: f64,
    pub fx: f64,
    pub fy: f64,
    pub facing_left: bool,
    pub hp: f64,
    pub es: f64,
    pub es_delay: f64,
    pub mp: f64,
    // Flasks
    pub life_flask: u32,
    pub life_flask_max: u32,
    pub mana_flask: u32,
    pub mana_flask_max: u32,
    pub speed_flask: u32,
    pub speed_flask_max: u32,
    pub haste_buff_t: f64,
    // Cooldowns
    pub skill_cds: [f64; 4],
    pub roll_cd: f64,
    pub roll_timer: f64,
    pub invuln: f64,
    pub hitstop: f64,
    pub shake: f64,
    // Entities
    pub enemies: Vec<EEnemy>,
    pub projs: Vec<EProj>,
    pub telegraphs: Vec<Telegraph>,
    pub slashes: Vec<SlashFx>,
    pub beams: Vec<BeamFx>,
    pub loot: Vec<GroundLoot>,
    pub particles: Vec<Particle>,
    pub floats: Vec<FloatNum>,
    // UI state
    pub overlay: OverlayMode,
    pub class_cursor: usize,
    pub inv_cursor: usize,
    pub orb_cursor: usize,
    pub stash_cursor: usize,
    pub skill_cursor: usize,
    pub link_cursor: usize, // 0 = active, 1..=3 = support slots
    pub tree_cursor: usize,
    pub wp_cursor: usize,
    pub atlas_cursor: usize,
    pub toast: String,
    pub toast_timer: f64,
    pub toast_color: &'static str,
    pub input: ExileInput,
}

impl Exile98 {
    pub fn new(seed: u32, best_wave: u32) -> Self {
        let mut g = Self::build_fresh(CharClass::Warrior, seed, best_wave);
        g.overlay = OverlayMode::ClassSelect;
        g.show_toast("クラスを選択してください (←→ / Enter)", "#ffdf5c");
        g
    }

    pub fn build_fresh(class: CharClass, seed: u32, best_wave: u32) -> Self {
        let s = if seed == 0 { 0xE711_E980 } else { seed };
        let starter_skills = class.starter_skills();
        let skills = [
            SkillSlot { skill: starter_skills[0], supports: [Some(SupportGem::StaggerUp), None, None] },
            SkillSlot { skill: starter_skills[1], supports: [Some(SupportGem::IncAoE), None, None] },
            SkillSlot { skill: starter_skills[2], supports: [None, None, None] },
            SkillSlot { skill: starter_skills[3], supports: [None, None, None] },
        ];
        let mut equipped: [Option<LootItem>; 6] = [None, None, None, None, None, None];
        equipped[slot_index(Slot::Weapon)] = Some(class.starter_weapon());

        let map = generate_zone(ZoneKind::Camp, s, 1);
        let px = map.spawn_x;
        let py = map.spawn_y;
        let mut g = Self {
            rng: s,
            time: 0.0,
            save_dirty: false,
            class,
            level: 1,
            exp: 0,
            next_exp: 50,
            passive_points: 1,
            allocated_nodes: vec![0, class.start_node()],
            equipped,
            inventory: Vec::new(),
            stash: Vec::new(),
            orbs: OrbWallet::starter(),
            skills,
            unlocked_skills: vec![starter_skills[0], starter_skills[1], starter_skills[2], starter_skills[3]],
            unlocked_supports: vec![
                SupportGem::StaggerUp,
                SupportGem::IncAoE,
                SupportGem::MultiProj,
                SupportGem::Leech,
            ],
            unlocked_zones: vec![ZoneKind::Camp, ZoneKind::Ruins],
            cleared_bosses: Vec::new(),
            atlas_tier: 1,
            best_atlas_tier: best_wave.max(1),
            kills: 0,
            next_item_id: 10,
            best_wave: best_wave.max(1),
            map,
            zone_seed: s,
            zone_boss_alive: false,
            atlas_mod_label: "通常".to_string(),
            cam_x: 0.0,
            cam_y: 0.0,
            px,
            py,
            fx: 1.0,
            fy: 0.0,
            facing_left: false,
            hp: 100.0,
            es: 0.0,
            es_delay: 0.0,
            mp: 70.0,
            life_flask: 3,
            life_flask_max: 3,
            mana_flask: 3,
            mana_flask_max: 3,
            speed_flask: 2,
            speed_flask_max: 2,
            haste_buff_t: 0.0,
            skill_cds: [0.0; 4],
            roll_cd: 0.0,
            roll_timer: 0.0,
            invuln: 0.0,
            hitstop: 0.0,
            shake: 0.0,
            enemies: Vec::new(),
            projs: Vec::new(),
            telegraphs: Vec::new(),
            slashes: Vec::new(),
            beams: Vec::new(),
            loot: Vec::new(),
            particles: Vec::new(),
            floats: Vec::new(),
            overlay: OverlayMode::None,
            class_cursor: 0,
            inv_cursor: 0,
            orb_cursor: 0,
            stash_cursor: 0,
            skill_cursor: 0,
            link_cursor: 0,
            tree_cursor: class.start_node(),
            wp_cursor: 1,
            atlas_cursor: 0,
            toast: "拠点キャンプ — 北の転送陣で [E] を押して冒険へ！".to_string(),
            toast_timer: 4.0,
            toast_color: "#ffdf5c",
            input: ExileInput::default(),
        };
        let st = g.stats();
        g.hp = st.max_hp;
        g.es = st.max_es;
        g.mp = st.max_mp;
        g.center_camera();
        g
    }

    pub fn load_from_json(&mut self, json: &str) -> bool {
        let Ok(save) = serde_json::from_str::<ExileSave>(json) else {
            return false;
        };
        self.class = save.class;
        self.level = save.level.max(1);
        self.exp = save.exp;
        self.next_exp = save.next_exp.max(40);
        self.passive_points = save.passive_points;
        self.allocated_nodes = if save.allocated_nodes.is_empty() {
            vec![0, save.class.start_node()]
        } else {
            save.allocated_nodes
        };
        self.equipped = save.equipped;
        self.inventory = save.inventory;
        self.stash = save.stash;
        self.orbs = save.orbs;
        self.skills = save.skills;
        self.unlocked_skills = save.unlocked_skills;
        self.unlocked_supports = save.unlocked_supports;
        self.unlocked_zones = if save.unlocked_zones.is_empty() {
            vec![ZoneKind::Camp, ZoneKind::Ruins]
        } else {
            save.unlocked_zones
        };
        self.cleared_bosses = save.cleared_bosses;
        self.atlas_tier = save.atlas_tier.max(1);
        self.best_atlas_tier = save.best_atlas_tier.max(self.best_atlas_tier);
        self.best_wave = self.best_atlas_tier;
        self.kills = save.kills;
        self.next_item_id = save.next_item_id.max(10);
        self.overlay = OverlayMode::None;
        self.enter_zone(ZoneKind::Camp, self.atlas_tier);
        let st = self.stats();
        self.hp = st.max_hp;
        self.es = st.max_es;
        self.mp = st.max_mp;
        self.show_toast("セーブデータを読み込みました", "#7bed9f");
        true
    }

    pub fn export_save_json(&self) -> String {
        let save = ExileSave {
            class: self.class,
            level: self.level,
            exp: self.exp,
            next_exp: self.next_exp,
            passive_points: self.passive_points,
            allocated_nodes: self.allocated_nodes.clone(),
            equipped: self.equipped.clone(),
            inventory: self.inventory.clone(),
            stash: self.stash.clone(),
            orbs: self.orbs.clone(),
            skills: self.skills.clone(),
            unlocked_skills: self.unlocked_skills.clone(),
            unlocked_supports: self.unlocked_supports.clone(),
            unlocked_zones: self.unlocked_zones.clone(),
            cleared_bosses: self.cleared_bosses.clone(),
            atlas_tier: self.atlas_tier,
            best_atlas_tier: self.best_atlas_tier,
            kills: self.kills,
            next_item_id: self.next_item_id,
        };
        serde_json::to_string(&save).unwrap_or_default()
    }

    pub fn stats(&self) -> ComputedStats {
        let (b_hp, b_es, b_mp, b_atk, b_spd, b_crit) = self.class.base_stats();
        let lv = (self.level.saturating_sub(1)) as f64;
        let mut atk = b_atk + lv * 2.5;
        let mut max_hp = b_hp + lv * 14.0;
        let mut max_es = b_es + lv * 6.0;
        let max_mp = b_mp + lv * 6.0;
        let mut flat_speed = b_spd;
        let mut speed_pct = 0.0;
        let mut atk_speed = 1.0;
        let mut crit_chance = b_crit;
        let mut crit_mult = 1.65;
        let mut leech = 0.0;
        let mut stagger_mult = 1.0;
        let mut item_rarity = 0.0;
        let mut fire_res = 0.0;
        let mut cold_res = 0.0;
        let mut light_res = 0.0;

        for item in self.equipped.iter().flatten() {
            atk += item.total_atk();
            max_hp += item.total_hp();
            max_es += item.total_es();
            flat_speed += item.base_speed;
            crit_chance += item.stat_sum(AffixStat::CritChance);
            crit_mult += item.stat_sum(AffixStat::CritMult);
            speed_pct += item.stat_sum(AffixStat::MoveSpeed);
            atk_speed += item.stat_sum(AffixStat::AtkSpeed);
            leech += item.stat_sum(AffixStat::LifeLeech);
            stagger_mult += item.stat_sum(AffixStat::Stagger);
            item_rarity += item.stat_sum(AffixStat::ItemRarity);
            fire_res += item.stat_sum(AffixStat::FireRes);
            cold_res += item.stat_sum(AffixStat::ColdRes);
            light_res += item.stat_sum(AffixStat::LightRes);
        }

        for &nid in &self.allocated_nodes {
            if let Some(n) = PASSIVE_NODES.get(nid) {
                atk += n.atk;
                max_hp += n.hp;
                max_es += n.es;
                crit_chance += n.crit;
                crit_mult += n.crit_mult;
                speed_pct += n.speed;
                atk_speed += n.atk_speed;
                leech += n.leech;
                stagger_mult += n.stagger;
                item_rarity += n.rarity;
            }
        }

        if self.haste_buff_t > 0.0 {
            speed_pct += 0.35;
        }

        ComputedStats {
            atk: atk.max(8.0),
            max_hp: max_hp.max(50.0),
            max_es: max_es.max(0.0),
            max_mp: max_mp.max(40.0),
            speed: (flat_speed * (1.0 + speed_pct)).clamp(90.0, 310.0),
            atk_speed: atk_speed.clamp(0.7, 2.5),
            crit_chance: crit_chance.clamp(0.05, 0.85),
            crit_mult: crit_mult.clamp(1.25, 4.0),
            leech: leech.max(0.0),
            stagger_mult: stagger_mult.max(0.5),
            item_rarity: item_rarity.max(0.0),
            fire_res: fire_res.clamp(-0.5, 0.75),
            cold_res: cold_res.clamp(-0.5, 0.75),
            light_res: light_res.clamp(-0.5, 0.75),
        }
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, color: &'static str) {
        self.toast = msg.into();
        self.toast_timer = 3.0;
        self.toast_color = color;
    }

    pub fn enter_zone(&mut self, zone: ZoneKind, atlas_tier: u32) {
        self.zone_seed = xorshift32(&mut self.rng);
        self.atlas_tier = atlas_tier.max(1);
        self.map = generate_zone(zone, self.zone_seed, self.atlas_tier);
        self.px = self.map.spawn_x;
        self.py = self.map.spawn_y;
        self.projs.clear();
        self.telegraphs.clear();
        self.slashes.clear();
        self.beams.clear();
        self.loot.clear();
        self.particles.clear();
        self.floats.clear();
        self.enemies.clear();
        self.zone_boss_alive = false;
        self.overlay = OverlayMode::None;
        self.input = ExileInput::default();

        let z_scale = match zone {
            ZoneKind::Camp => 1.0,
            ZoneKind::Ruins => 1.0,
            ZoneKind::CrystalCave => 1.75,
            ZoneKind::ObsidianForge => 2.65,
            ZoneKind::AtlasMap => 3.2 + (self.atlas_tier.saturating_sub(1) as f64) * 0.75,
        };
        self.atlas_mod_label = match zone {
            ZoneKind::AtlasMap => format!("Tier {} (+{}% 報酬)", self.atlas_tier, self.atlas_tier * 25),
            _ => "通常".to_string(),
        };

        for sp in &self.map.spawns {
            let tier_hp = match sp.tier {
                EnemyTier::Normal => 1.0,
                EnemyTier::Magic => 1.9,
                EnemyTier::Rare => 3.1,
                EnemyTier::Boss => 7.5,
            };
            let tier_atk = match sp.tier {
                EnemyTier::Normal => 1.0,
                EnemyTier::Magic => 1.25,
                EnemyTier::Rare => 1.5,
                EnemyTier::Boss => 2.0,
            };
            let (b_hp, b_spd, b_atk, rad) = match sp.archetype {
                EnemyArchetype::Blight => (36.0, 68.0, 9.0, 14.0),
                EnemyArchetype::Knight => (62.0, 56.0, 13.0, 17.0),
                EnemyArchetype::Cultist => (42.0, 50.0, 12.0, 15.0),
                EnemyArchetype::Golem => (88.0, 40.0, 16.0, 20.0),
                EnemyArchetype::Boss => (125.0, 54.0, 21.0, 28.0),
            };
            let armored = if sp.rare_mod == Some(RareMod::Armored) { 1.45 } else { 1.0 };
            let hasted = if sp.rare_mod == Some(RareMod::Hasted) { 1.45 } else { 1.0 };
            let hp = b_hp * z_scale * tier_hp * armored;
            let max_stagger = match sp.tier {
                EnemyTier::Normal => 45.0,
                EnemyTier::Magic => 85.0 * z_scale.sqrt(),
                EnemyTier::Rare => 140.0 * z_scale.sqrt(),
                EnemyTier::Boss => 240.0 * z_scale.sqrt(),
            };
            if sp.tier == EnemyTier::Boss {
                self.zone_boss_alive = true;
            }
            self.enemies.push(EEnemy {
                x: sp.x,
                y: sp.y,
                home_x: sp.x,
                home_y: sp.y,
                hp,
                max_hp: hp,
                stagger: 0.0,
                max_stagger,
                stunned_t: 0.0,
                speed: b_spd * hasted,
                atk: b_atk * z_scale * tier_atk,
                radius: rad,
                tier: sp.tier,
                archetype: sp.archetype,
                rare_mod: sp.rare_mod,
                aggro: false,
                attack_cd: 0.8 + randf(&mut self.rng) * 1.1,
                hit_flash: 0.0,
                burn_t: 0.0,
                chill_t: 0.0,
                facing_left: sp.x > self.px,
                phase2: false,
            });
        }

        if zone == ZoneKind::Camp {
            let st = self.stats();
            self.hp = st.max_hp;
            self.es = st.max_es;
            self.mp = st.max_mp;
            self.life_flask = self.life_flask_max;
            self.mana_flask = self.mana_flask_max;
            self.speed_flask = self.speed_flask_max;
            self.show_toast("拠点キャンプ — HP/ES/瓶を回復しました", "#5ce07f");
        } else {
            self.show_toast(format!("{} — BOSSを討伐せよ！", zone.title()), "#ffdf5c");
        }
        self.center_camera();
    }

    pub fn center_camera(&mut self) {
        let tx = self.px - VIEW_W * 0.5;
        let ty = self.py - VIEW_H * 0.48;
        let max_x = (self.map.world_w() - VIEW_W).max(0.0);
        let max_y = (self.map.world_h() - VIEW_H).max(0.0);
        self.cam_x = tx.clamp(0.0, max_x);
        self.cam_y = ty.clamp(0.0, max_y);
    }

    pub fn aim_at_canvas(&mut self, cx: f64, cy: f64) {
        let wx = self.cam_x + cx;
        let wy = self.cam_y + cy;
        let dx = wx - self.px;
        let dy = wy - self.py;
        let len = (dx * dx + dy * dy).sqrt();
        if len > 4.0 {
            self.fx = dx / len;
            self.fy = dy / len;
            self.facing_left = self.fx < -0.05;
        }
    }

    // ---------- Combat Actions ----------

    pub fn trigger_skill(&mut self, slot_idx: usize) {
        if self.overlay != OverlayMode::None || slot_idx >= 4 {
            return;
        }
        if self.map.kind == ZoneKind::Camp {
            self.show_toast("拠点では攻撃できません。転送陣から出撃！", "#ffdf5c");
            return;
        }
        if self.skill_cds[slot_idx] > 0.0 {
            return;
        }
        let skill_slot = self.skills[slot_idx].clone();
        let eff = calc_skill_stats(&skill_slot);
        if self.mp < eff.mp_cost {
            self.show_toast("MP不足！ [2] マナフラスコを使用", "#66b2ff");
            return;
        }
        let st = self.stats();
        self.mp -= eff.mp_cost;
        self.skill_cds[slot_idx] = (eff.cooldown / st.atk_speed).max(0.14);

        let base_dmg = st.atk * eff.dmg_mult;
        let base_stagger = 22.0 * eff.stagger_mult * st.stagger_mult;
        let aim_ang = self.fy.atan2(self.fx);

        match skill_slot.skill {
            SkillGem::HeavyCleave => {
                self.slashes.push(SlashFx {
                    x: self.px,
                    y: self.py,
                    angle: aim_ang,
                    radius: eff.radius,
                    timer: 0.18,
                    max_timer: 0.18,
                    color: skill_slot.skill.color(),
                    is_ring: false,
                });
                self.hit_arc(aim_ang, eff.radius, 1.35, base_dmg, base_stagger, &eff, &st);
            }
            SkillGem::GroundSlam => {
                self.slashes.push(SlashFx {
                    x: self.px + self.fx * 26.0,
                    y: self.py + self.fy * 26.0,
                    angle: aim_ang,
                    radius: eff.radius,
                    timer: 0.28,
                    max_timer: 0.28,
                    color: "#ff9f43",
                    is_ring: true,
                });
                self.shake = self.shake.max(6.0);
                self.hit_circle(
                    self.px + self.fx * 26.0,
                    self.py + self.fy * 26.0,
                    eff.radius,
                    base_dmg,
                    base_stagger,
                    &eff,
                    &st,
                );
            }
            SkillGem::Whirlwind => {
                self.slashes.push(SlashFx {
                    x: self.px,
                    y: self.py,
                    angle: self.time * 12.0,
                    radius: eff.radius,
                    timer: 0.22,
                    max_timer: 0.22,
                    color: "#7bed9f",
                    is_ring: true,
                });
                self.hit_circle(self.px, self.py, eff.radius, base_dmg, base_stagger, &eff, &st);
            }
            SkillGem::PiercingArrow => {
                let n = eff.proj_count;
                for i in 0..n {
                    let spread = if n == 1 {
                        0.0
                    } else {
                        ((i as f64) / ((n - 1) as f64) - 0.5) * 0.34
                    };
                    let a = aim_ang + spread;
                    self.projs.push(EProj {
                        x: self.px + a.cos() * 14.0,
                        y: self.py + a.sin() * 14.0,
                        vx: a.cos() * 340.0,
                        vy: a.sin() * 340.0,
                        dmg: base_dmg,
                        stagger: base_stagger,
                        life: 0.95,
                        friendly: true,
                        color: "#7bed9f",
                        elem: ElemKind::Physical,
                        radius: 6.0,
                        pierce: eff.pierce,
                        hit_ids: Vec::new(),
                        ignite: eff.ignite,
                        freeze: eff.freeze,
                        leech: eff.leech_hit + st.leech,
                        crit_bonus: eff.crit_bonus,
                        crit_mult_bonus: eff.crit_mult_bonus,
                    });
                }
            }
            SkillGem::RainOfArrows => {
                let tx = self.px + self.fx * 92.0;
                let ty = self.py + self.fy * 92.0;
                self.telegraphs.push(Telegraph {
                    x: tx,
                    y: ty,
                    radius: eff.radius,
                    timer: 0.38,
                    max_timer: 0.38,
                    dmg: base_dmg,
                    friendly: true,
                    color: "#7bed9f",
                    elem: ElemKind::Physical,
                    stagger: base_stagger,
                });
            }
            SkillGem::Fireball => {
                let n = eff.proj_count;
                for i in 0..n {
                    let spread = if n == 1 {
                        0.0
                    } else {
                        ((i as f64) / ((n - 1) as f64) - 0.5) * 0.42
                    };
                    let a = aim_ang + spread;
                    self.projs.push(EProj {
                        x: self.px + a.cos() * 14.0,
                        y: self.py + a.sin() * 14.0,
                        vx: a.cos() * 270.0,
                        vy: a.sin() * 270.0,
                        dmg: base_dmg,
                        stagger: base_stagger,
                        life: 1.15,
                        friendly: true,
                        color: "#ff8c2e",
                        elem: ElemKind::Fire,
                        radius: 9.0,
                        pierce: eff.pierce,
                        hit_ids: Vec::new(),
                        ignite: true,
                        freeze: eff.freeze,
                        leech: eff.leech_hit + st.leech,
                        crit_bonus: eff.crit_bonus,
                        crit_mult_bonus: eff.crit_mult_bonus,
                    });
                }
            }
            SkillGem::ArcLightning => {
                self.cast_arc_lightning(eff.radius, eff.chains + 1, base_dmg, base_stagger, &eff, &st);
            }
            SkillGem::FrostNova => {
                self.slashes.push(SlashFx {
                    x: self.px,
                    y: self.py,
                    angle: 0.0,
                    radius: eff.radius,
                    timer: 0.32,
                    max_timer: 0.32,
                    color: "#66d9ff",
                    is_ring: true,
                });
                self.hit_circle(self.px, self.py, eff.radius, base_dmg, base_stagger, &eff, &st);
            }
        }
    }

    pub fn trigger_roll(&mut self) {
        if self.overlay != OverlayMode::None || self.roll_cd > 0.0 {
            return;
        }
        self.roll_timer = 0.24;
        self.roll_cd = 0.72;
        self.invuln = 0.30;
        self.emit_particles(self.px, self.py, "#b8d0ff", 8, 95.0);
    }

    pub fn use_life_flask(&mut self) {
        if self.life_flask == 0 {
            self.show_toast("ライフフラスコが空です", "#ff7a7a");
            return;
        }
        let st = self.stats();
        self.life_flask -= 1;
        let heal = st.max_hp * 0.55;
        self.hp = (self.hp + heal).min(st.max_hp);
        self.spawn_float(self.px, self.py - 26.0, format!("+{:.0}", heal), "#5ce07f", false);
        self.emit_particles(self.px, self.py, "#5ce07f", 10, 75.0);
    }

    pub fn use_mana_flask(&mut self) {
        if self.mana_flask == 0 {
            self.show_toast("マナフラスコが空です", "#66b2ff");
            return;
        }
        let st = self.stats();
        self.mana_flask -= 1;
        let gain = st.max_mp * 0.65;
        self.mp = (self.mp + gain).min(st.max_mp);
        self.spawn_float(self.px, self.py - 26.0, format!("+{:.0}MP", gain), "#66b2ff", false);
    }

    pub fn use_speed_flask(&mut self) {
        if self.speed_flask == 0 {
            self.show_toast("疾走フラスコが空です", "#ffe066");
            return;
        }
        self.speed_flask -= 1;
        self.haste_buff_t = 4.0;
        self.show_toast("疾走の瓶: 移動速度 +35% (4秒)", "#ffe066");
    }

    fn hit_arc(
        &mut self,
        aim_ang: f64,
        radius: f64,
        half_cone: f64,
        dmg: f64,
        stagger: f64,
        eff: &crate::exile_data::EffectiveSkill,
        st: &ComputedStats,
    ) {
        let mut hits = Vec::new();
        for (i, e) in self.enemies.iter().enumerate() {
            let dx = e.x - self.px;
            let dy = e.y - self.py;
            let d = (dx * dx + dy * dy).sqrt();
            if d > radius + e.radius {
                continue;
            }
            let ang = dy.atan2(dx);
            let mut diff = ang - aim_ang;
            while diff > std::f64::consts::PI {
                diff -= std::f64::consts::TAU;
            }
            while diff < -std::f64::consts::PI {
                diff += std::f64::consts::TAU;
            }
            if diff.abs() <= half_cone || d < e.radius + 22.0 {
                hits.push(i);
            }
        }
        for i in hits.into_iter().rev() {
            self.damage_enemy(i, dmg, stagger, eff.ignite, eff.freeze, eff.leech_hit + st.leech, eff.crit_bonus, eff.crit_mult_bonus);
        }
    }

    fn hit_circle(
        &mut self,
        cx: f64,
        cy: f64,
        radius: f64,
        dmg: f64,
        stagger: f64,
        eff: &crate::exile_data::EffectiveSkill,
        st: &ComputedStats,
    ) {
        let mut hits = Vec::new();
        for (i, e) in self.enemies.iter().enumerate() {
            let d = ((e.x - cx).powi(2) + (e.y - cy).powi(2)).sqrt();
            if d <= radius + e.radius {
                hits.push(i);
            }
        }
        for i in hits.into_iter().rev() {
            self.damage_enemy(i, dmg, stagger, eff.ignite, eff.freeze, eff.leech_hit + st.leech, eff.crit_bonus, eff.crit_mult_bonus);
        }
    }

    fn cast_arc_lightning(
        &mut self,
        range: f64,
        max_targets: u32,
        dmg: f64,
        stagger: f64,
        eff: &crate::exile_data::EffectiveSkill,
        st: &ComputedStats,
    ) {
        let mut visited: Vec<usize> = Vec::new();
        let mut cur_x = self.px;
        let mut cur_y = self.py;
        for _ in 0..max_targets {
            let mut best: Option<(usize, f64)> = None;
            for (i, e) in self.enemies.iter().enumerate() {
                if visited.contains(&i) {
                    continue;
                }
                let d = ((e.x - cur_x).powi(2) + (e.y - cur_y).powi(2)).sqrt();
                if d <= range && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                    best = Some((i, d));
                }
            }
            let Some((idx, _)) = best else { break };
            let ex = self.enemies[idx].x;
            let ey = self.enemies[idx].y;
            self.beams.push(BeamFx {
                x1: cur_x,
                y1: cur_y,
                x2: ex,
                y2: ey,
                timer: 0.16,
                color: "#ffe066",
            });
            cur_x = ex;
            cur_y = ey;
            visited.push(idx);
        }
        visited.sort_unstable();
        for idx in visited.into_iter().rev() {
            self.damage_enemy(idx, dmg, stagger, eff.ignite, eff.freeze, eff.leech_hit + st.leech, eff.crit_bonus, eff.crit_mult_bonus);
        }
    }

    fn damage_enemy(
        &mut self,
        idx: usize,
        base_dmg: f64,
        stagger_add: f64,
        ignite: bool,
        freeze: bool,
        leech_hit: f64,
        crit_bonus: f64,
        crit_mult_bonus: f64,
    ) {
        if idx >= self.enemies.len() {
            return;
        }
        let st = self.stats();
        let is_crit = randf(&mut self.rng) < (st.crit_chance + crit_bonus).min(0.95);
        let stunned_bonus = if self.enemies[idx].stunned_t > 0.0 { 1.45 } else { 1.0 };
        let dmg = base_dmg * stunned_bonus * if is_crit { st.crit_mult + crit_mult_bonus } else { 1.0 };

        let (ex, ey) = {
            let e = &mut self.enemies[idx];
            e.hp -= dmg;
            e.hit_flash = 0.12;
            e.aggro = true;
            if ignite {
                e.burn_t = 3.0;
            }
            if freeze {
                e.chill_t = 3.0;
            }
            if e.stunned_t <= 0.0 {
                let stag_mult = if e.rare_mod == Some(RareMod::Armored) { 0.58 } else { 1.0 };
                e.stagger += stagger_add * stag_mult;
                if e.stagger >= e.max_stagger {
                    e.stagger = 0.0;
                    e.stunned_t = 1.9;
                    self.floats.push(FloatNum {
                        x: e.x,
                        y: e.y - 34.0,
                        vy: -40.0,
                        text: "HEAVY STUN!".to_string(),
                        color: "#ffe066",
                        life: 0.9,
                        crit: true,
                    });
                }
            }
            (e.x, e.y)
        };

        if leech_hit > 0.0 {
            self.hp = (self.hp + leech_hit).min(st.max_hp);
        }
        if is_crit {
            self.hitstop = self.hitstop.max(0.025);
            self.shake = self.shake.max(4.0);
        }
        let fx_jitter = (randf(&mut self.rng) - 0.5) * 14.0;
        self.spawn_float(
            ex + fx_jitter,
            ey - 20.0,
            format!("{:.0}{}", dmg, if is_crit { "!" } else { "" }),
            if is_crit { "#ffdf5c" } else { "#ffffff" },
            is_crit,
        );
        self.emit_particles(ex, ey, if is_crit { "#ffdf5c" } else { "#ff7a59" }, if is_crit { 8 } else { 4 }, 80.0);

        if self.enemies[idx].hp <= 0.0 {
            let dead = self.enemies.remove(idx);
            self.on_enemy_killed(dead);
        }
    }

    fn on_enemy_killed(&mut self, e: EEnemy) {
        self.kills += 1;
        // Flask charge refill
        if self.kills % 4 == 0 && self.life_flask < self.life_flask_max {
            self.life_flask += 1;
        }
        if self.kills % 5 == 0 && self.mana_flask < self.mana_flask_max {
            self.mana_flask += 1;
        }
        if self.kills % 8 == 0 && self.speed_flask < self.speed_flask_max {
            self.speed_flask += 1;
        }

        let xp_gain = match e.tier {
            EnemyTier::Normal => 14,
            EnemyTier::Magic => 28,
            EnemyTier::Rare => 52,
            EnemyTier::Boss => 160,
        };
        self.gain_exp(xp_gain);

        let st = self.stats();
        let z_lv = self.map.kind.recommended_lv() + self.atlas_tier.saturating_sub(1);
        let drop_chance = match e.tier {
            EnemyTier::Normal => 0.16,
            EnemyTier::Magic => 0.40,
            EnemyTier::Rare => 0.90,
            EnemyTier::Boss => 1.0,
        };
        if randf(&mut self.rng) < drop_chance {
            let count = if e.tier == EnemyTier::Boss { 3 } else { 1 };
            for i in 0..count {
                let item = roll_item(&mut self.rng, &mut self.next_item_id, z_lv, st.item_rarity, e.tier == EnemyTier::Boss && i == 0);
                self.loot.push(GroundLoot {
                    x: e.x + (i as f64 - 0.5) * 22.0,
                    y: e.y + (randf(&mut self.rng) - 0.5) * 16.0,
                    item: Some(item),
                    orb: None,
                    gem: None,
                    skill_gem: None,
                });
            }
        }
        // Currency orb drops
        let orb_chance = match e.tier {
            EnemyTier::Normal => 0.10,
            EnemyTier::Magic => 0.25,
            EnemyTier::Rare => 0.55,
            EnemyTier::Boss => 1.0,
        };
        if randf(&mut self.rng) < orb_chance {
            let roll = xorshift32(&mut self.rng) % 100;
            let orb = if roll < 38 {
                OrbKind::Transmutation
            } else if roll < 64 {
                OrbKind::Augmentation
            } else if roll < 82 {
                OrbKind::Alchemy
            } else if roll < 95 {
                OrbKind::Chaos
            } else {
                OrbKind::Exalted
            };
            self.loot.push(GroundLoot {
                x: e.x + 14.0,
                y: e.y - 10.0,
                item: None,
                orb: Some(orb),
                gem: None,
                skill_gem: None,
            });
        }
        // Support / Skill Gem unlock drops
        if (e.tier == EnemyTier::Rare || e.tier == EnemyTier::Boss) && randf(&mut self.rng) < 0.45 {
            if let Some(&sup) = SupportGem::ALL.iter().find(|s| !self.unlocked_supports.contains(s)) {
                self.loot.push(GroundLoot {
                    x: e.x - 14.0,
                    y: e.y + 10.0,
                    item: None,
                    orb: None,
                    gem: Some(sup),
                    skill_gem: None,
                });
            } else if let Some(&sk) = SkillGem::ALL.iter().find(|s| !self.unlocked_skills.contains(s)) {
                self.loot.push(GroundLoot {
                    x: e.x - 14.0,
                    y: e.y + 10.0,
                    item: None,
                    orb: None,
                    gem: None,
                    skill_gem: Some(sk),
                });
            }
        }

        if e.tier == EnemyTier::Boss {
            self.zone_boss_alive = false;
            if !self.cleared_bosses.contains(&self.map.kind) {
                self.cleared_bosses.push(self.map.kind);
            }
            if let Some(next) = self.map.kind.next_zone() {
                if !self.unlocked_zones.contains(&next) {
                    self.unlocked_zones.push(next);
                    self.show_toast(format!("BOSS撃破！ {} を解放！", next.short()), "#ffdf5c");
                }
            } else if self.map.kind == ZoneKind::AtlasMap {
                self.atlas_tier += 1;
                if self.atlas_tier > self.best_atlas_tier {
                    self.best_atlas_tier = self.atlas_tier;
                    self.best_wave = self.best_atlas_tier;
                }
                self.show_toast(format!("ATLAS制覇！ Tier {} 解放！", self.atlas_tier), "#ffdf5c");
            }
            self.save_dirty = true;
        }
    }

    fn gain_exp(&mut self, amount: u32) {
        self.exp += amount;
        while self.exp >= self.next_exp {
            self.exp -= self.next_exp;
            self.level += 1;
            self.passive_points += 1;
            self.next_exp = (self.next_exp as f64 * 1.28) as u32 + 18;
            let st = self.stats();
            self.hp = st.max_hp;
            self.es = st.max_es;
            self.mp = st.max_mp;
            self.show_toast(format!("LEVEL UP! Lv.{} — [P] パッシブ +1！", self.level), "#ffdf5c");
            self.emit_particles(self.px, self.py, "#ffdf5c", 18, 120.0);
            self.save_dirty = true;
        }
    }

    // ---------- Interaction (E) ----------

    pub fn interact(&mut self) {
        if self.overlay != OverlayMode::None {
            return;
        }
        // 1. Loot pickup
        let mut best_loot: Option<(usize, f64)> = None;
        for (i, gl) in self.loot.iter().enumerate() {
            let d = ((gl.x - self.px).powi(2) + (gl.y - self.py).powi(2)).sqrt();
            if d < 52.0 && best_loot.map(|(_, bd)| d < bd).unwrap_or(true) {
                best_loot = Some((i, d));
            }
        }
        if let Some((idx, _)) = best_loot {
            let gl = self.loot.remove(idx);
            if let Some(orb) = gl.orb {
                self.orbs.add(orb, 1);
                self.show_toast(format!("{}の宝珠を入手", orb.label()), orb.color());
                self.save_dirty = true;
                return;
            }
            if let Some(sup) = gl.gem {
                if !self.unlocked_supports.contains(&sup) {
                    self.unlocked_supports.push(sup);
                }
                self.show_toast(format!("サポートジェム [{}] 解放！(Kキー)", sup.short()), sup.color());
                self.save_dirty = true;
                return;
            }
            if let Some(sk) = gl.skill_gem {
                if !self.unlocked_skills.contains(&sk) {
                    self.unlocked_skills.push(sk);
                }
                self.show_toast(format!("スキルジェム [{}] 解放！(Kキー)", sk.jp()), sk.color());
                self.save_dirty = true;
                return;
            }
            if let Some(item) = gl.item {
                if self.inventory.len() >= INVENTORY_CAP {
                    self.show_toast("インベントリ満杯！ [I] で装備/分解してください", "#ff7a7a");
                    self.loot.push(GroundLoot {
                        x: gl.x,
                        y: gl.y,
                        item: Some(item),
                        orb: None,
                        gem: None,
                        skill_gem: None,
                    });
                    return;
                }
                self.show_toast(format!("入手: {} [{}]", item.name, item.rarity.label()), item.rarity.color());
                self.inventory.push(item);
                self.save_dirty = true;
                return;
            }
        }

        // 2. Chests
        for i in 0..self.map.chests.len() {
            if self.map.chests[i].opened {
                continue;
            }
            let cx = self.map.chests[i].x;
            let cy = self.map.chests[i].y;
            let d = ((cx - self.px).powi(2) + (cy - self.py).powi(2)).sqrt();
            if d < 52.0 {
                self.map.chests[i].opened = true;
                let rare = self.map.chests[i].rare;
                let st = self.stats();
                let z_lv = self.map.kind.recommended_lv() + self.atlas_tier.saturating_sub(1);
                let item = roll_item(&mut self.rng, &mut self.next_item_id, z_lv, st.item_rarity + if rare { 0.8 } else { 0.0 }, rare);
                self.loot.push(GroundLoot {
                    x: cx,
                    y: cy + 16.0,
                    item: Some(item),
                    orb: None,
                    gem: None,
                    skill_gem: None,
                });
                self.orbs.add(if rare { OrbKind::Chaos } else { OrbKind::Transmutation }, 1);
                self.show_toast(if rare { "宝箱からRare装備と混沌の宝珠！" } else { "宝箱を開けた！" }, "#ffdf5c");
                self.save_dirty = true;
                return;
            }
        }

        // 3. Facilities
        for fac in self.map.facilities.clone() {
            let d = ((fac.x - self.px).powi(2) + (fac.y - self.py).powi(2)).sqrt();
            if d < 58.0 {
                match fac.kind {
                    FacilityKind::Waypoint => {
                        self.wp_cursor = 1.min(self.unlocked_zones.len().saturating_sub(1));
                        self.overlay = OverlayMode::Waypoint;
                    }
                    FacilityKind::Stash => {
                        self.stash_cursor = 0;
                        self.overlay = OverlayMode::Stash;
                    }
                    FacilityKind::Salvage => {
                        self.inv_cursor = 0;
                        self.overlay = OverlayMode::Salvage;
                    }
                    FacilityKind::AtlasDevice => {
                        self.atlas_cursor = 0;
                        self.overlay = OverlayMode::AtlasDevice;
                    }
                    FacilityKind::HealingWell => {
                        let st = self.stats();
                        self.hp = st.max_hp;
                        self.es = st.max_es;
                        self.mp = st.max_mp;
                        self.life_flask = self.life_flask_max;
                        self.mana_flask = self.mana_flask_max;
                        self.speed_flask = self.speed_flask_max;
                        self.show_toast("泉の加護: HP・ES・MP・全フラスコ回復！", "#5ce07f");
                    }
                    FacilityKind::ExitPortal => {
                        self.enter_zone(ZoneKind::Camp, self.atlas_tier);
                    }
                }
                return;
            }
        }
    }

    // ---------- Tick Update ----------

    pub fn step(&mut self, dt_raw: f64) {
        let dt = dt_raw.min(0.05);
        self.time += dt;
        if self.toast_timer > 0.0 {
            self.toast_timer -= dt;
        }
        if self.shake > 0.0 {
            self.shake = (self.shake - dt * 20.0).max(0.0);
        }
        if self.overlay != OverlayMode::None {
            return;
        }
        if self.hitstop > 0.0 {
            self.hitstop -= dt;
            return;
        }

        let st = self.stats();
        for cd in &mut self.skill_cds {
            if *cd > 0.0 {
                *cd = (*cd - dt).max(0.0);
            }
        }
        if self.roll_cd > 0.0 {
            self.roll_cd = (self.roll_cd - dt).max(0.0);
        }
        if self.roll_timer > 0.0 {
            self.roll_timer = (self.roll_timer - dt).max(0.0);
        }
        if self.invuln > 0.0 {
            self.invuln = (self.invuln - dt).max(0.0);
        }
        if self.haste_buff_t > 0.0 {
            self.haste_buff_t = (self.haste_buff_t - dt).max(0.0);
        }
        // Passive MP & ES recharge
        self.mp = (self.mp + dt * (5.5 + st.max_mp * 0.04)).min(st.max_mp);
        if self.es_delay > 0.0 {
            self.es_delay -= dt;
        } else if self.es < st.max_es {
            self.es = (self.es + dt * (st.max_es * 0.25 + 6.0)).min(st.max_es);
        }

        // Player movement with wall sliding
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
            self.facing_left = mx < -0.05;
        }
        let spd = if self.roll_timer > 0.0 {
            mx = self.fx;
            my = self.fy;
            st.speed * 2.15
        } else {
            st.speed
        };
        let nx = self.px + mx * spd * dt;
        let ny = self.py + my * spd * dt;
        if self.map.is_walkable_world(nx, self.py, 11.0) {
            self.px = nx;
        }
        if self.map.is_walkable_world(self.px, ny, 11.0) {
            self.py = ny;
        }
        self.map.reveal_around(self.px, self.py, 7);
        self.center_camera();

        if self.input.attack && self.skill_cds[0] <= 0.0 {
            self.trigger_skill(0);
        }

        self.update_enemies(dt);
        self.update_projectiles(dt);
        self.update_telegraphs(dt);
        self.update_fx(dt);
    }

    fn update_enemies(&mut self, dt: f64) {
        let px = self.px;
        let py = self.py;
        let mut pending_tele: Vec<Telegraph> = Vec::new();
        let mut pending_proj: Vec<EProj> = Vec::new();
        let mut player_dmg = 0.0;
        let mut burn_kills: Vec<usize> = Vec::new();

        for i in 0..self.enemies.len() {
            let e = &mut self.enemies[i];
            if e.hit_flash > 0.0 { e.hit_flash -= dt; }
            if e.chill_t > 0.0 { e.chill_t -= dt; }
            if e.burn_t > 0.0 {
                e.burn_t -= dt;
                e.hp -= e.max_hp * 0.06 * dt + 4.0 * dt;
                if e.hp <= 0.0 {
                    burn_kills.push(i);
                    continue;
                }
            }
            if e.stunned_t > 0.0 {
                e.stunned_t -= dt;
                continue;
            }
            // Slowly decay stagger if not hit
            e.stagger = (e.stagger - dt * 5.0).max(0.0);

            let dx = px - e.x;
            let dy = py - e.y;
            let d = (dx * dx + dy * dy).sqrt().max(0.001);
            if d < 245.0 {
                e.aggro = true;
            }
            if !e.aggro {
                continue;
            }
            // Leash non-boss enemies back toward home position if player retreats far
            if e.tier != EnemyTier::Boss && d > 440.0 {
                let hx = e.home_x - e.x;
                let hy = e.home_y - e.y;
                let hd = (hx * hx + hy * hy).sqrt();
                if hd > 10.0 {
                    e.x += (hx / hd) * e.speed * 0.8 * dt;
                    e.y += (hy / hd) * e.speed * 0.8 * dt;
                } else {
                    e.aggro = false;
                }
                continue;
            }
            if e.tier == EnemyTier::Boss && !e.phase2 && e.hp < e.max_hp * 0.5 {
                e.phase2 = true;
                pending_tele.push(Telegraph {
                    x: px,
                    y: py,
                    radius: 82.0,
                    timer: 0.95,
                    max_timer: 0.95,
                    dmg: e.atk * 1.4,
                    friendly: false,
                    color: "#ff4757",
                    elem: ElemKind::Fire,
                    stagger: 0.0,
                });
            }

            let slow = if e.chill_t > 0.0 { 0.55 } else { 1.0 };
            let haste_cd = if e.rare_mod == Some(RareMod::Hasted) { 0.72 } else { 1.0 };
            e.facing_left = dx < 0.0;
            if e.attack_cd > 0.0 {
                e.attack_cd -= dt;
            }

            let desired_range = match e.archetype {
                EnemyArchetype::Cultist => 140.0,
                EnemyArchetype::Boss => 95.0,
                _ => e.radius + 14.0,
            };
            if d > desired_range {
                let nx = e.x + (dx / d) * e.speed * slow * dt;
                let ny = e.y + (dy / d) * e.speed * slow * dt;
                if self.map.is_walkable_world(nx, e.y, e.radius * 0.6) {
                    e.x = nx;
                }
                if self.map.is_walkable_world(e.x, ny, e.radius * 0.6) {
                    e.y = ny;
                }
            }

            if e.attack_cd <= 0.0 {
                match e.archetype {
                    EnemyArchetype::Boss => {
                        e.attack_cd = (if e.phase2 { 1.65 } else { 2.2 }) * haste_cd;
                        let (b_elem, b_col) = match self.map.kind {
                            ZoneKind::CrystalCave => (ElemKind::Cold, "#66d9ff"),
                            ZoneKind::ObsidianForge => (ElemKind::Fire, "#ff6b35"),
                            ZoneKind::AtlasMap => (ElemKind::Light, "#ffe066"),
                            _ => (ElemKind::Physical, "#ff4757"),
                        };
                        pending_tele.push(Telegraph {
                            x: px,
                            y: py,
                            radius: if e.phase2 { 76.0 } else { 64.0 },
                            timer: 0.85,
                            max_timer: 0.85,
                            dmg: e.atk,
                            friendly: false,
                            color: b_col,
                            elem: b_elem,
                            stagger: 0.0,
                        });
                    }
                    EnemyArchetype::Cultist => {
                        if d < 240.0 {
                            e.attack_cd = 1.9 * haste_cd;
                            let (p_elem, p_col) = match e.rare_mod {
                                Some(RareMod::Pyromancer) => (ElemKind::Fire, "#ff7a3b"),
                                Some(RareMod::Frostbound) => (ElemKind::Cold, "#66d9ff"),
                                Some(RareMod::Shocking) => (ElemKind::Light, "#ffe066"),
                                _ => (ElemKind::Fire, "#ff7a7a"),
                            };
                            pending_proj.push(EProj {
                                x: e.x,
                                y: e.y,
                                vx: (dx / d) * 165.0,
                                vy: (dy / d) * 165.0,
                                dmg: e.atk,
                                stagger: 0.0,
                                life: 1.9,
                                friendly: false,
                                color: p_col,
                                elem: p_elem,
                                radius: 6.0,
                                pierce: 0,
                                hit_ids: Vec::new(),
                                ignite: false,
                                freeze: false,
                                leech: 0.0,
                                crit_bonus: 0.0,
                                crit_mult_bonus: 0.0,
                            });
                        }
                    }
                    _ => {
                        if e.rare_mod == Some(RareMod::Pyromancer) && d < 185.0 {
                            e.attack_cd = 2.4 * haste_cd;
                            pending_tele.push(Telegraph {
                                x: px,
                                y: py,
                                radius: 46.0,
                                timer: 0.85,
                                max_timer: 0.85,
                                dmg: e.atk * 1.1,
                                friendly: false,
                                color: "#ff7a3b",
                                elem: ElemKind::Fire,
                                stagger: 0.0,
                            });
                        } else if e.rare_mod == Some(RareMod::Shocking) && d < 145.0 {
                            e.attack_cd = 2.3 * haste_cd;
                            pending_tele.push(Telegraph {
                                x: e.x,
                                y: e.y,
                                radius: 62.0,
                                timer: 0.72,
                                max_timer: 0.72,
                                dmg: e.atk * 1.05,
                                friendly: false,
                                color: "#ffe066",
                                elem: ElemKind::Light,
                                stagger: 0.0,
                            });
                        } else if d <= e.radius + 22.0 {
                            e.attack_cd = 1.15 * haste_cd;
                            if e.rare_mod == Some(RareMod::Frostbound) {
                                player_dmg += e.atk * 0.5;
                                pending_proj.push(EProj {
                                    x: px,
                                    y: py,
                                    vx: 0.0,
                                    vy: 0.0,
                                    dmg: e.atk * 0.65,
                                    stagger: 0.0,
                                    life: 0.15,
                                    friendly: false,
                                    color: "#66d9ff",
                                    elem: ElemKind::Cold,
                                    radius: 14.0,
                                    pierce: 0,
                                    hit_ids: Vec::new(),
                                    ignite: false,
                                    freeze: false,
                                    leech: 0.0,
                                    crit_bonus: 0.0,
                                    crit_mult_bonus: 0.0,
                                });
                            } else {
                                player_dmg += e.atk;
                            }
                        }
                    }
                }
            }
        }

        for i in burn_kills.into_iter().rev() {
            if i < self.enemies.len() {
                let dead = self.enemies.remove(i);
                self.on_enemy_killed(dead);
            }
        }
        self.telegraphs.extend(pending_tele);
        self.projs.extend(pending_proj);
        if player_dmg > 0.0 {
            self.damage_player_elem(player_dmg, ElemKind::Physical);
        }
    }

    fn update_projectiles(&mut self, dt: f64) {
        let mut i = 0;
        while i < self.projs.len() {
            self.projs[i].x += self.projs[i].vx * dt;
            self.projs[i].y += self.projs[i].vy * dt;
            self.projs[i].life -= dt;
            let px = self.projs[i].x;
            let py = self.projs[i].y;
            let friendly = self.projs[i].friendly;
            let remove_wall = !self.map.is_walkable_world(px, py, 2.0);
            if self.projs[i].life <= 0.0 || remove_wall {
                self.projs.remove(i);
                continue;
            }
            if friendly {
                let mut hit_idx: Option<usize> = None;
                for (ei, e) in self.enemies.iter().enumerate() {
                    if self.projs[i].hit_ids.contains(&ei) {
                        continue;
                    }
                    let d = ((e.x - px).powi(2) + (e.y - py).powi(2)).sqrt();
                    if d <= e.radius + self.projs[i].radius {
                        hit_idx = Some(ei);
                        break;
                    }
                }
                if let Some(ei) = hit_idx {
                    let p = self.projs[i].clone();
                    self.damage_enemy(ei, p.dmg, p.stagger, p.ignite, p.freeze, p.leech, p.crit_bonus, p.crit_mult_bonus);
                    if self.projs[i].pierce > 0 {
                        self.projs[i].pierce -= 1;
                        self.projs[i].hit_ids.push(ei);
                    } else {
                        self.projs.remove(i);
                        continue;
                    }
                }
            } else {
                let d = ((self.px - px).powi(2) + (self.py - py).powi(2)).sqrt();
                if d <= 14.0 + self.projs[i].radius {
                    let dmg = self.projs[i].dmg;
                    let elem = self.projs[i].elem;
                    self.projs.remove(i);
                    self.damage_player_elem(dmg, elem);
                    continue;
                }
            }
            i += 1;
        }
    }

    fn update_telegraphs(&mut self, dt: f64) {
        let mut i = 0;
        while i < self.telegraphs.len() {
            self.telegraphs[i].timer -= dt;
            if self.telegraphs[i].timer <= 0.0 {
                let t = self.telegraphs.remove(i);
                self.slashes.push(SlashFx {
                    x: t.x,
                    y: t.y,
                    angle: 0.0,
                    radius: t.radius,
                    timer: 0.24,
                    max_timer: 0.24,
                    color: t.color,
                    is_ring: true,
                });
                if t.friendly {
                    let st = self.stats();
                    let dummy = crate::exile_data::EffectiveSkill {
                        dmg_mult: 1.0,
                        mp_cost: 0.0,
                        cooldown: 1.0,
                        radius: t.radius,
                        stagger_mult: 1.0,
                        proj_count: 1,
                        pierce: 0,
                        chains: 0,
                        crit_bonus: 0.0,
                        crit_mult_bonus: 0.0,
                        ignite: false,
                        freeze: false,
                        leech_hit: 0.0,
                    };
                    self.hit_circle(t.x, t.y, t.radius, t.dmg, t.stagger, &dummy, &st);
                } else {
                    let d = ((self.px - t.x).powi(2) + (self.py - t.y).powi(2)).sqrt();
                    if d <= t.radius {
                        self.damage_player_elem(t.dmg, t.elem);
                    }
                    self.shake = self.shake.max(6.0);
                }
                continue;
            }
            i += 1;
        }
    }

    fn update_fx(&mut self, dt: f64) {
        self.slashes.retain_mut(|s| { s.timer -= dt; s.timer > 0.0 });
        self.beams.retain_mut(|b| { b.timer -= dt; b.timer > 0.0 });
        self.particles.retain_mut(|p| {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
            p.life > 0.0
        });
        self.floats.retain_mut(|f| {
            f.y += f.vy * dt;
            f.life -= dt;
            f.life > 0.0
        });
    }

    pub fn damage_player_elem(&mut self, raw: f64, elem: ElemKind) {
        if self.invuln > 0.0 || self.map.kind == ZoneKind::Camp {
            return;
        }
        let st = self.stats();
        let res = match elem {
            ElemKind::Physical => 0.0,
            ElemKind::Fire => st.fire_res,
            ElemKind::Cold => st.cold_res,
            ElemKind::Light => st.light_res,
        };
        let mitigated = (raw * (1.0 - res)).max(1.0);
        self.invuln = 0.25;
        self.es_delay = 2.6;
        let mut dmg = mitigated;
        if self.es > 0.0 {
            let absorbed = self.es.min(dmg);
            self.es -= absorbed;
            dmg -= absorbed;
        }
        if dmg > 0.0 {
            self.hp -= dmg;
        }
        self.shake = self.shake.max(5.0);
        let col = match elem {
            ElemKind::Physical => "#ff5c5c",
            ElemKind::Fire => "#ff9f43",
            ElemKind::Cold => "#66d9ff",
            ElemKind::Light => "#ffe066",
        };
        self.spawn_float(self.px, self.py - 28.0, format!("-{:.0}", mitigated), col, false);

        if self.hp <= 0.0 {
            // Softcore PoE2 penalty: respawn at Camp, small XP loss, keep all gear & stash!
            let penalty = self.next_exp / 10;
            self.exp = self.exp.saturating_sub(penalty);
            self.enter_zone(ZoneKind::Camp, self.atlas_tier);
            self.show_toast("力尽きた… 拠点キャンプへ帰還（装備・倉庫は維持）", "#ff7a7a");
            self.save_dirty = true;
        }
    }

    fn emit_particles(&mut self, x: f64, y: f64, color: &'static str, count: usize, speed: f64) {
        if self.particles.len() > 160 {
            return;
        }
        for _ in 0..count {
            let a = randf(&mut self.rng) * std::f64::consts::TAU;
            let s = (0.3 + randf(&mut self.rng) * 0.7) * speed;
            let life = 0.2 + randf(&mut self.rng) * 0.25;
            self.particles.push(Particle {
                x,
                y,
                vx: a.cos() * s,
                vy: a.sin() * s,
                color,
                size: 2.0 + randf(&mut self.rng) * 2.5,
                life,
                max_life: life,
            });
        }
    }

    fn spawn_float(&mut self, x: f64, y: f64, text: String, color: &'static str, crit: bool) {
        if self.floats.len() > 36 {
            self.floats.remove(0);
        }
        self.floats.push(FloatNum {
            x,
            y,
            vy: if crit { -50.0 } else { -36.0 },
            text,
            color,
            life: if crit { 0.85 } else { 0.62 },
            crit,
        });
    }

    // ---------- Key Routing (gameplay + all overlays) ----------

    /// Returns `true` if the outer app should exit EXILE-98 back to the Games Menu.
    pub fn handle_key(&mut self, key: &str) -> bool {
        match self.overlay {
            OverlayMode::ClassSelect => {
                match key {
                    "Escape" => return true,
                    "ArrowLeft" | "a" | "A" => self.class_cursor = (self.class_cursor + 2) % 3,
                    "ArrowRight" | "d" | "D" => self.class_cursor = (self.class_cursor + 1) % 3,
                    "1" => self.select_class_and_start(CharClass::Warrior),
                    "2" => self.select_class_and_start(CharClass::Ranger),
                    "3" => self.select_class_and_start(CharClass::Sorceress),
                    "Enter" | " " | "z" | "Z" => {
                        let c = CharClass::ALL[self.class_cursor];
                        self.select_class_and_start(c);
                    }
                    _ => {}
                }
                return false;
            }
            OverlayMode::Inventory | OverlayMode::Salvage => {
                let is_salvage = self.overlay == OverlayMode::Salvage;
                match key {
                    "Escape" | "i" | "I" => self.overlay = OverlayMode::None,
                    "ArrowUp" | "w" | "W" => {
                        if self.inv_cursor > 0 { self.inv_cursor -= 1; }
                    }
                    "ArrowDown" | "s" | "S" => {
                        if self.inv_cursor + 1 < self.inventory.len() { self.inv_cursor += 1; }
                    }
                    "ArrowLeft" | "a" | "A" => self.orb_cursor = (self.orb_cursor + 4) % 5,
                    "ArrowRight" | "d" | "D" => self.orb_cursor = (self.orb_cursor + 1) % 5,
                    "Enter" | "e" | "E" => {
                        if is_salvage {
                            self.salvage_selected();
                        } else {
                            self.equip_selected();
                        }
                    }
                    "c" | "C" => self.craft_selected(),
                    "x" | "X" | "Delete" | "Backspace" => self.salvage_selected(),
                    "t" | "T" => self.stash_selected(),
                    _ => {}
                }
                return false;
            }
            OverlayMode::Stash => {
                match key {
                    "Escape" => self.overlay = OverlayMode::None,
                    "ArrowUp" | "w" | "W" => {
                        if self.stash_cursor > 0 { self.stash_cursor -= 1; }
                    }
                    "ArrowDown" | "s" | "S" => {
                        if self.stash_cursor + 1 < self.stash.len() { self.stash_cursor += 1; }
                    }
                    "Enter" | "e" | "E" => {
                        if self.stash_cursor < self.stash.len() && self.inventory.len() < INVENTORY_CAP {
                            let item = self.stash.remove(self.stash_cursor);
                            self.show_toast(format!("倉庫から取出: {}", item.name), item.rarity.color());
                            self.inventory.push(item);
                            if self.stash_cursor >= self.stash.len() && self.stash_cursor > 0 {
                                self.stash_cursor -= 1;
                            }
                            self.save_dirty = true;
                        }
                    }
                    _ => {}
                }
                return false;
            }
            OverlayMode::Skills => {
                match key {
                    "Escape" | "k" | "K" => self.overlay = OverlayMode::None,
                    "ArrowUp" | "w" | "W" => self.skill_cursor = (self.skill_cursor + 3) % 4,
                    "ArrowDown" | "s" | "S" => self.skill_cursor = (self.skill_cursor + 1) % 4,
                    "ArrowLeft" | "a" | "A" => self.link_cursor = (self.link_cursor + 3) % 4,
                    "ArrowRight" | "d" | "D" => self.link_cursor = (self.link_cursor + 1) % 4,
                    "Enter" | " " | "e" | "E" => self.cycle_gem_slot(),
                    _ => {}
                }
                return false;
            }
            OverlayMode::Passives => {
                match key {
                    "Escape" | "p" | "P" => self.overlay = OverlayMode::None,
                    "ArrowLeft" | "a" | "A" => self.move_tree_cursor(-1.0, 0.0),
                    "ArrowRight" | "d" | "D" => self.move_tree_cursor(1.0, 0.0),
                    "ArrowUp" | "w" | "W" => self.move_tree_cursor(0.0, -1.0),
                    "ArrowDown" | "s" | "S" => self.move_tree_cursor(0.0, 1.0),
                    "Enter" | " " | "e" | "E" => self.allocate_selected_node(),
                    _ => {}
                }
                return false;
            }
            OverlayMode::Waypoint => {
                match key {
                    "Escape" => self.overlay = OverlayMode::None,
                    "ArrowUp" | "w" | "W" => {
                        if self.wp_cursor > 0 { self.wp_cursor -= 1; }
                    }
                    "ArrowDown" | "s" | "S" => {
                        if self.wp_cursor + 1 < self.unlocked_zones.len() { self.wp_cursor += 1; }
                    }
                    "Enter" | "e" | "E" => {
                        if let Some(&z) = self.unlocked_zones.get(self.wp_cursor) {
                            self.enter_zone(z, self.atlas_tier);
                        }
                    }
                    _ => {}
                }
                return false;
            }
            OverlayMode::AtlasDevice => {
                match key {
                    "Escape" => self.overlay = OverlayMode::None,
                    "ArrowUp" | "w" | "W" => {
                        if self.atlas_cursor > 0 { self.atlas_cursor -= 1; }
                    }
                    "ArrowDown" | "s" | "S" => {
                        if self.atlas_cursor < 4 { self.atlas_cursor += 1; }
                    }
                    "Enter" | "e" | "E" => {
                        let tier = self.atlas_tier + self.atlas_cursor as u32;
                        self.enter_zone(ZoneKind::AtlasMap, tier);
                    }
                    _ => {}
                }
                return false;
            }
            OverlayMode::Minimap => {
                if matches!(key, "Escape" | "Tab") {
                    self.overlay = OverlayMode::None;
                }
                return false;
            }
            OverlayMode::None => {}
        }

        // Gameplay controls
        match key {
            "Escape" => return true,
            "ArrowUp" | "w" | "W" => self.input.up = true,
            "ArrowDown" | "s" | "S" => self.input.down = true,
            "ArrowLeft" | "a" | "A" => self.input.left = true,
            "ArrowRight" | "d" | "D" => self.input.right = true,
            " " | "z" | "Z" => {
                self.input.attack = true;
                self.trigger_skill(0);
            }
            "c" | "C" => self.trigger_skill(1),
            "v" | "V" => self.trigger_skill(2),
            "f" | "F" => self.trigger_skill(3),
            "Shift" | "x" | "X" => self.trigger_roll(),
            "1" => self.use_life_flask(),
            "2" => self.use_mana_flask(),
            "3" => self.use_speed_flask(),
            "e" | "E" => self.interact(),
            "i" | "I" => { self.input = Default::default(); self.inv_cursor = self.inv_cursor.min(self.inventory.len().saturating_sub(1)); self.overlay = OverlayMode::Inventory; }
            "k" | "K" => { self.input = Default::default(); self.overlay = OverlayMode::Skills; }
            "p" | "P" => { self.input = Default::default(); self.overlay = OverlayMode::Passives; }
            "Tab" => { self.input = Default::default(); self.overlay = OverlayMode::Minimap; }
            "m" | "M" => { self.input = Default::default(); self.overlay = OverlayMode::Waypoint; }
            "r" | "R" => self.enter_zone(ZoneKind::Camp, self.atlas_tier),
            _ => {}
        }
        false
    }

    pub fn select_class_and_start(&mut self, class: CharClass) {
        let best = self.best_atlas_tier;
        *self = Self::build_fresh(class, self.rng.wrapping_add(77), best);
        self.save_dirty = true;
    }

    pub fn equip_selected(&mut self) {
        if self.inv_cursor >= self.inventory.len() {
            return;
        }
        let item = self.inventory.remove(self.inv_cursor);
        let idx = slot_index(item.slot);
        let old = self.equipped[idx].replace(item);
        if let Some(prev) = old {
            self.inventory.push(prev);
        }
        if self.inv_cursor >= self.inventory.len() && self.inv_cursor > 0 {
            self.inv_cursor -= 1;
        }
        let st = self.stats();
        self.hp = self.hp.min(st.max_hp);
        self.es = self.es.min(st.max_es);
        self.show_toast("装備を変更しました", "#7bed9f");
        self.save_dirty = true;
    }

    pub fn salvage_selected(&mut self) {
        if self.inv_cursor >= self.inventory.len() {
            return;
        }
        let item = self.inventory.remove(self.inv_cursor);
        let reward = salvage_reward(item.rarity);
        self.orbs.add(reward, 1);
        if self.inv_cursor >= self.inventory.len() && self.inv_cursor > 0 {
            self.inv_cursor -= 1;
        }
        self.show_toast(format!("分解完了: {}の宝珠 +1", reward.label()), reward.color());
        self.save_dirty = true;
    }

    pub fn stash_selected(&mut self) {
        if self.inv_cursor >= self.inventory.len() || self.stash.len() >= STASH_CAP {
            return;
        }
        let item = self.inventory.remove(self.inv_cursor);
        self.show_toast(format!("倉庫へ預けました: {}", item.name), "#ffdf5c");
        self.stash.push(item);
        if self.inv_cursor >= self.inventory.len() && self.inv_cursor > 0 {
            self.inv_cursor -= 1;
        }
        self.save_dirty = true;
    }

    pub fn craft_selected(&mut self) {
        if self.inv_cursor >= self.inventory.len() {
            return;
        }
        let orb = OrbKind::ALL[self.orb_cursor];
        let res = apply_orb(&mut self.inventory[self.inv_cursor], orb, &mut self.orbs, &mut self.rng);
        match res {
            Ok(msg) => {
                self.show_toast(msg, orb.color());
                self.save_dirty = true;
            }
            Err(err) => self.show_toast(err, "#ff7a7a"),
        }
    }

    pub fn cycle_gem_slot(&mut self) {
        if self.link_cursor == 0 {
            if self.unlocked_skills.is_empty() {
                return;
            }
            let cur = self.skills[self.skill_cursor].skill;
            let pos = self.unlocked_skills.iter().position(|s| *s == cur).unwrap_or(0);
            let next = self.unlocked_skills[(pos + 1) % self.unlocked_skills.len()];
            self.skills[self.skill_cursor].skill = next;
            self.show_toast(format!("スキル変更: {}", next.jp()), next.color());
        } else {
            let si = self.link_cursor - 1;
            let cur = self.skills[self.skill_cursor].supports[si];
            let next = match cur {
                None => self.unlocked_supports.first().copied(),
                Some(s) => {
                    let pos = self.unlocked_supports.iter().position(|x| *x == s).unwrap_or(0);
                    if pos + 1 >= self.unlocked_supports.len() {
                        None
                    } else {
                        Some(self.unlocked_supports[pos + 1])
                    }
                }
            };
            self.skills[self.skill_cursor].supports[si] = next;
            self.show_toast(
                next.map(|s| format!("サポート接続: {}", s.short())).unwrap_or_else(|| "サポート解除".into()),
                "#7bed9f",
            );
        }
        self.save_dirty = true;
    }

    fn move_tree_cursor(&mut self, dx: f64, dy: f64) {
        let cur = &PASSIVE_NODES[self.tree_cursor];
        let mut best: Option<(usize, f64)> = None;
        for n in &PASSIVE_NODES {
            if n.id == cur.id {
                continue;
            }
            let vx = n.x - cur.x;
            let vy = n.y - cur.y;
            let dot = vx * dx + vy * dy;
            if dot <= 10.0 {
                continue;
            }
            let dist = (vx * vx + vy * vy).sqrt();
            let score = dist - dot * 0.35;
            if best.map(|(_, bs)| score < bs).unwrap_or(true) {
                best = Some((n.id, score));
            }
        }
        if let Some((nid, _)) = best {
            self.tree_cursor = nid;
        }
    }

    pub fn allocate_selected_node(&mut self) {
        if self.passive_points == 0 {
            self.show_toast("パッシブポイントが不足しています", "#ff7a7a");
            return;
        }
        if !can_allocate_node(&self.allocated_nodes, self.tree_cursor) {
            self.show_toast("取得済みノードに隣接するノードのみ選択できます", "#ffdf5c");
            return;
        }
        self.passive_points -= 1;
        self.allocated_nodes.push(self.tree_cursor);
        let n = &PASSIVE_NODES[self.tree_cursor];
        self.show_toast(format!("取得: {} ({})", n.name, n.desc), "#7bed9f");
        self.save_dirty = true;
    }

    /// Handles left-clicks on the 640x400 canvas. Returns `true` if handled by UI/HUD.
    pub fn handle_canvas_click(&mut self, cx: f64, cy: f64) -> bool {
        // Click top-right quick menu bar [I][K][P][M][Tab]
        if cy <= 24.0 && cx >= 380.0 && self.overlay != OverlayMode::ClassSelect {
            if cx < 432.0 {
                self.overlay = if self.overlay == OverlayMode::Inventory { OverlayMode::None } else { OverlayMode::Inventory };
            } else if cx < 484.0 {
                self.overlay = if self.overlay == OverlayMode::Skills { OverlayMode::None } else { OverlayMode::Skills };
            } else if cx < 528.0 {
                self.overlay = if self.overlay == OverlayMode::Passives { OverlayMode::None } else { OverlayMode::Passives };
            } else if cx < 580.0 {
                self.overlay = if self.overlay == OverlayMode::Waypoint { OverlayMode::None } else { OverlayMode::Waypoint };
            } else {
                self.overlay = if self.overlay == OverlayMode::Minimap { OverlayMode::None } else { OverlayMode::Minimap };
            }
            return true;
        }

        // Click bottom HUD flasks [1-3] and skills [Z/C/V/F] during gameplay
        if self.overlay == OverlayMode::None && cy >= 344.0 {
            if cy >= 351.0 && cy <= 388.0 {
                for i in 0..3 {
                    let fx = 86.0 + i as f64 * 46.0;
                    if cx >= fx && cx <= fx + 40.0 {
                        match i {
                            0 => self.use_life_flask(),
                            1 => self.use_mana_flask(),
                            _ => self.use_speed_flask(),
                        }
                        return true;
                    }
                }
                for i in 0..4 {
                    let sx = 240.0 + i as f64 * 82.0;
                    if cx >= sx && cx <= sx + 76.0 {
                        self.trigger_skill(i);
                        return true;
                    }
                }
            }
            return true;
        }

        // Clicking outside modal closes it (except ClassSelect)
        if self.overlay != OverlayMode::None && self.overlay != OverlayMode::ClassSelect {
            if cx < 18.0 || cx > 622.0 || cy < 28.0 || cy > 342.0 {
                self.overlay = OverlayMode::None;
                return true;
            }
        }

        match self.overlay {
            OverlayMode::ClassSelect => {
                for (i, c) in CharClass::ALL.iter().enumerate() {
                    let x = 36.0 + i as f64 * 194.0;
                    if cx >= x && cx <= x + 180.0 && cy >= 78.0 && cy <= 288.0 {
                        self.select_class_and_start(*c);
                        return true;
                    }
                }
                true
            }
            OverlayMode::Inventory | OverlayMode::Salvage => {
                let is_salvage = self.overlay == OverlayMode::Salvage;
                // Orb bar
                if cy >= 268.0 && cy <= 312.0 {
                    for i in 0..5 {
                        let ox = 34.0 + i as f64 * 112.0;
                        if cx >= ox && cx <= ox + 106.0 {
                            self.orb_cursor = i;
                            return true;
                        }
                    }
                }
                // Backpack rows
                if cx >= 256.0 && cx <= 604.0 {
                    for i in 0..self.inventory.len().min(9) {
                        let y = 92.0 + i as f64 * 19.0;
                        if cy >= y - 12.0 && cy <= y + 6.0 {
                            if self.inv_cursor == i {
                                if is_salvage {
                                    self.salvage_selected();
                                } else {
                                    self.equip_selected();
                                }
                            } else {
                                self.inv_cursor = i;
                            }
                            return true;
                        }
                    }
                }
                true
            }
            OverlayMode::Stash => {
                for i in 0..self.stash.len().min(12) {
                    let y = 84.0 + i as f64 * 19.0;
                    if cx >= 34.0 && cx <= 594.0 && cy >= y - 12.0 && cy <= y + 6.0 {
                        if self.stash_cursor == i && self.inventory.len() < INVENTORY_CAP {
                            let item = self.stash.remove(i);
                            self.show_toast(format!("倉庫から取出: {}", item.name), item.rarity.color());
                            self.inventory.push(item);
                            self.stash_cursor = self.stash_cursor.min(self.stash.len().saturating_sub(1));
                            self.save_dirty = true;
                        } else {
                            self.stash_cursor = i;
                        }
                        return true;
                    }
                }
                true
            }
            OverlayMode::Skills => {
                for i in 0..4 {
                    let y = 86.0 + i as f64 * 54.0;
                    if cy >= y && cy <= y + 42.0 {
                        if cx >= 34.0 && cx <= 194.0 {
                            let same = self.skill_cursor == i && self.link_cursor == 0;
                            self.skill_cursor = i;
                            self.link_cursor = 0;
                            if same {
                                self.cycle_gem_slot();
                            }
                            return true;
                        }
                        for s in 0..3 {
                            let sx = 224.0 + s as f64 * 126.0;
                            if cx >= sx && cx <= sx + 96.0 {
                                let same = self.skill_cursor == i && self.link_cursor == s + 1;
                                self.skill_cursor = i;
                                self.link_cursor = s + 1;
                                if same {
                                    self.cycle_gem_slot();
                                }
                                return true;
                            }
                        }
                    }
                }
                true
            }
            OverlayMode::Passives => {
                for n in &PASSIVE_NODES {
                    let d = ((cx - n.x).powi(2) + (cy - n.y).powi(2)).sqrt();
                    if d <= 14.0 {
                        let same = self.tree_cursor == n.id;
                        self.tree_cursor = n.id;
                        if same || can_allocate_node(&self.allocated_nodes, n.id) {
                            self.allocate_selected_node();
                        }
                        return true;
                    }
                }
                true
            }
            OverlayMode::Waypoint => {
                for i in 0..self.unlocked_zones.len() {
                    let y = 92.0 + i as f64 * 34.0;
                    if cx >= 48.0 && cx <= 588.0 && cy >= y - 20.0 && cy <= y + 8.0 {
                        let z = self.unlocked_zones[i];
                        self.wp_cursor = i;
                        self.enter_zone(z, self.atlas_tier);
                        return true;
                    }
                }
                true
            }
            OverlayMode::AtlasDevice => {
                for i in 0..5 {
                    let y = 92.0 + i as f64 * 36.0;
                    if cx >= 48.0 && cx <= 588.0 && cy >= y - 20.0 && cy <= y + 10.0 {
                        self.atlas_cursor = i;
                        let tier = self.atlas_tier + i as u32;
                        self.enter_zone(ZoneKind::AtlasMap, tier);
                        return true;
                    }
                }
                true
            }
            OverlayMode::Minimap => {
                self.overlay = OverlayMode::None;
                true
            }
            OverlayMode::None => false,
        }
    }

    pub fn nearby_prompt(&self) -> Option<String> {
        for gl in &self.loot {
            if ((gl.x - self.px).powi(2) + (gl.y - self.py).powi(2)).sqrt() < 52.0 {
                let name = gl.item.as_ref().map(|i| i.name.as_str())
                    .or_else(|| gl.orb.map(|o| o.label()))
                    .or_else(|| gl.gem.map(|g| g.short()))
                    .or_else(|| gl.skill_gem.map(|s| s.jp()))
                    .unwrap_or("ITEM");
                return Some(format!("[E] 拾う: {name}"));
            }
        }
        for c in &self.map.chests {
            if !c.opened && ((c.x - self.px).powi(2) + (c.y - self.py).powi(2)).sqrt() < 52.0 {
                return Some(format!("[E] {}宝箱を開ける", if c.rare { "希少な" } else { "" }));
            }
        }
        for f in &self.map.facilities {
            if ((f.x - self.px).powi(2) + (f.y - self.py).powi(2)).sqrt() < 58.0 {
                return Some(format!("[E] {}", f.kind.label()));
            }
        }
        None
    }
}

// ---------- Unit Tests ----------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exile_data::Rarity;
    use crate::exile_world::is_map_connected;

    #[test]
    fn zone_maps_are_fully_connected() {
        for z in ZoneKind::COMBAT_ZONES {
            let map = generate_zone(z, 12345, 1);
            assert!(is_map_connected(&map), "Zone {:?} must be connected", z);
            assert!(!map.spawns.is_empty());
        }
    }

    #[test]
    fn crafting_orbs_upgrade_and_reroll() {
        let mut rng = 42u32;
        let mut id = 1u32;
        let mut wallet = OrbWallet { transmutation: 1, augmentation: 1, alchemy: 1, chaos: 1, exalted: 1 };
        let mut item = LootItem {
            id: 1,
            name: "鉄の大剣".into(),
            slot: Slot::Weapon,
            rarity: Rarity::Normal,
            level: 3,
            base_atk: 12.0,
            base_hp: 0.0,
            base_es: 0.0,
            base_speed: 0.0,
            affixes: vec![],
            unique_note: None,
        };
        assert!(apply_orb(&mut item, OrbKind::Transmutation, &mut wallet, &mut rng).is_ok());
        assert_eq!(item.rarity, Rarity::Magic);
        assert_eq!(item.affixes.len(), 1);
        assert!(apply_orb(&mut item, OrbKind::Augmentation, &mut wallet, &mut rng).is_ok());
        assert_eq!(item.affixes.len(), 2);

        let mut item2 = roll_item(&mut rng, &mut id, 5, 0.0, false);
        item2.rarity = Rarity::Rare;
        item2.affixes.clear();
        assert!(apply_orb(&mut item2, OrbKind::Chaos, &mut wallet, &mut rng).is_ok());
        assert!(item2.affixes.len() >= 3);
        let prev = item2.affixes.len();
        assert!(apply_orb(&mut item2, OrbKind::Exalted, &mut wallet, &mut rng).is_ok());
        assert_eq!(item2.affixes.len(), prev + 1);
    }

    #[test]
    fn passive_tree_enforces_adjacency() {
        let mut g = Exile98::build_fresh(CharClass::Warrior, 7, 1);
        assert!(!can_allocate_node(&g.allocated_nodes, 35)); // far node denied
        assert!(can_allocate_node(&g.allocated_nodes, 2)); // adjacent to node 1
        g.tree_cursor = 2;
        g.allocate_selected_node();
        assert!(g.allocated_nodes.contains(&2));
        assert_eq!(g.passive_points, 0);
    }

    #[test]
    fn save_roundtrip_preserves_progress() {
        let mut g = Exile98::build_fresh(CharClass::Sorceress, 99, 3);
        g.level = 7;
        g.kills = 42;
        g.orbs.add(OrbKind::Chaos, 5);
        let json = g.export_save_json();
        let mut loaded = Exile98::new(1, 1);
        assert!(loaded.load_from_json(&json));
        assert_eq!(loaded.class, CharClass::Sorceress);
        assert_eq!(loaded.level, 7);
        assert_eq!(loaded.kills, 42);
        assert_eq!(loaded.orbs.chaos, g.orbs.chaos);
    }

    #[test]
    fn skill_support_links_modify_effective_stats() {
        let slot = SkillSlot {
            skill: SkillGem::Fireball,
            supports: [Some(SupportGem::MultiProj), Some(SupportGem::IncAoE), Some(SupportGem::StaggerUp)],
        };
        let eff = calc_skill_stats(&slot);
        assert_eq!(eff.proj_count, 3);
        assert!(eff.radius > 50.0);
        assert!(eff.stagger_mult > 1.5);
    }

    #[test]
    fn elemental_resistance_mitigates_damage() {
        let mut g = Exile98::build_fresh(CharClass::Warrior, 55, 1);
        g.enter_zone(ZoneKind::Ruins, 1);
        g.equipped[slot_index(Slot::Ring)] = Some(LootItem {
            id: 99,
            name: "炎護の指輪".into(),
            slot: Slot::Ring,
            rarity: Rarity::Magic,
            level: 1,
            base_atk: 0.0,
            base_hp: 0.0,
            base_es: 0.0,
            base_speed: 0.0,
            affixes: vec![crate::exile_data::Affix {
                prefix: false,
                name: "・炎護".into(),
                stat: AffixStat::FireRes,
                value: 0.50,
            }],
            unique_note: None,
        });
        g.es = 0.0;
        let hp_before = g.hp;
        g.damage_player_elem(100.0, ElemKind::Fire);
        let taken = hp_before - g.hp;
        assert!((taken - 50.0).abs() < 0.01, "expected 50 fire dmg, got {taken}");
    }

    #[test]
    fn canvas_click_handles_class_select_and_hud() {
        let mut g = Exile98::new(12, 1);
        assert_eq!(g.overlay, OverlayMode::ClassSelect);
        // Click Sorceress card (3rd card)
        assert!(g.handle_canvas_click(450.0, 150.0));
        assert_eq!(g.overlay, OverlayMode::None);
        assert_eq!(g.class, CharClass::Sorceress);
        // Click top-right [I] tab
        assert!(g.handle_canvas_click(400.0, 10.0));
        assert_eq!(g.overlay, OverlayMode::Inventory);
        // Click outside modal to close
        assert!(g.handle_canvas_click(10.0, 200.0));
        assert_eq!(g.overlay, OverlayMode::None);
        // Click in gameplay area returns false (triggers attack)
        assert!(!g.handle_canvas_click(320.0, 200.0));
    }
}
