//! EXILE-98 v2 world generation, biome palettes, camp facilities, fog-of-war, and save data.

use crate::exile_data::{
    randf, xorshift32, CharClass, LootItem, OrbWallet, RareMod, SkillGem, SkillSlot, Slot,
    SupportGem, ZoneKind,
};
use serde::{Deserialize, Serialize};

pub const TILE: f64 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Wall,
    Floor,
    FloorAlt,
    CampStone,
    GlowAccent,
}

impl Tile {
    pub fn walkable(self) -> bool {
        !matches!(self, Tile::Wall)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ZonePalette {
    pub bg: &'static str,
    pub wall_top: &'static str,
    pub wall_front: &'static str,
    pub floor_a: &'static str,
    pub floor_b: &'static str,
    pub camp_stone: &'static str,
    pub accent: &'static str,
    pub fog: &'static str,
    pub minimap_floor: &'static str,
    pub minimap_wall: &'static str,
}

pub fn zone_palette(zone: ZoneKind) -> ZonePalette {
    match zone {
        ZoneKind::Camp => ZonePalette {
            bg: "#1f1d28",
            wall_top: "#4e4552",
            wall_front: "#352e3a",
            floor_a: "#5a4d42",
            floor_b: "#4f4339",
            camp_stone: "#6f6256",
            accent: "#ffae42",
            fog: "rgba(25,20,30,0.0)",
            minimap_floor: "#8c7a68",
            minimap_wall: "#3a323e",
        },
        ZoneKind::Ruins => ZonePalette {
            bg: "#1d2722",
            wall_top: "#4b5f52",
            wall_front: "#314138",
            floor_a: "#465548",
            floor_b: "#3e4c40",
            camp_stone: "#60705e",
            accent: "#9be564",
            fog: "rgba(18,24,20,0.88)",
            minimap_floor: "#769478",
            minimap_wall: "#2a352e",
        },
        ZoneKind::CrystalCave => ZonePalette {
            bg: "#162033",
            wall_top: "#3b5278",
            wall_front: "#263654",
            floor_a: "#2d4060",
            floor_b: "#273854",
            camp_stone: "#496894",
            accent: "#66e0ff",
            fog: "rgba(12,18,30,0.88)",
            minimap_floor: "#638dc4",
            minimap_wall: "#1c2840",
        },
        ZoneKind::ObsidianForge => ZonePalette {
            bg: "#261a18",
            wall_top: "#5c3d35",
            wall_front: "#3d2721",
            floor_a: "#463532",
            floor_b: "#3d2e2b",
            camp_stone: "#6a4c42",
            accent: "#ff7043",
            fog: "rgba(22,14,12,0.88)",
            minimap_floor: "#946458",
            minimap_wall: "#301f1b",
        },
        ZoneKind::AtlasMap => ZonePalette {
            bg: "#181d38",
            wall_top: "#4c5385",
            wall_front: "#2f355c",
            floor_a: "#2f365c",
            floor_b: "#282e50",
            camp_stone: "#5f68a3",
            accent: "#ffdf5c",
            fog: "rgba(14,16,32,0.88)",
            minimap_floor: "#7e89d1",
            minimap_wall: "#202544",
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FacilityKind {
    Waypoint,
    Stash,
    Salvage,
    AtlasDevice,
    HealingWell,
    ExitPortal,
}

impl FacilityKind {
    pub fn label(self) -> &'static str {
        match self {
            FacilityKind::Waypoint => "転送陣 (Waypoint)",
            FacilityKind::Stash => "倉庫 (Stash)",
            FacilityKind::Salvage => "分解・交換",
            FacilityKind::AtlasDevice => "地図装置 (Atlas)",
            FacilityKind::HealingWell => "回復の泉",
            FacilityKind::ExitPortal => "拠点へ戻る",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            FacilityKind::Waypoint => "#66d9ff",
            FacilityKind::Stash => "#ffdf5c",
            FacilityKind::Salvage => "#f07154",
            FacilityKind::AtlasDevice => "#c084fc",
            FacilityKind::HealingWell => "#5ce07f",
            FacilityKind::ExitPortal => "#74b9ff",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Facility {
    pub kind: FacilityKind,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone)]
pub struct Room {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Room {
    pub fn center(&self) -> (usize, usize) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyTier {
    Normal,
    Magic,
    Rare,
    Boss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyArchetype {
    Blight,
    Knight,
    Cultist,
    Golem,
    Boss,
}

#[derive(Debug, Clone)]
pub struct EnemySpawn {
    pub x: f64,
    pub y: f64,
    pub tier: EnemyTier,
    pub archetype: EnemyArchetype,
    pub rare_mod: Option<RareMod>,
}

#[derive(Debug, Clone)]
pub struct Chest {
    pub x: f64,
    pub y: f64,
    pub opened: bool,
    pub rare: bool,
}

#[derive(Debug, Clone)]
pub struct ZoneMap {
    pub kind: ZoneKind,
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<Tile>,
    pub explored: Vec<bool>,
    pub rooms: Vec<Room>,
    pub spawn_x: f64,
    pub spawn_y: f64,
    pub boss_room_idx: usize,
    pub facilities: Vec<Facility>,
    pub chests: Vec<Chest>,
    pub spawns: Vec<EnemySpawn>,
    #[allow(dead_code)]
    pub atlas_tier: u32,
}

impl ZoneMap {
    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * self.width + x
    }

    pub fn tile(&self, x: i32, y: i32) -> Tile {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return Tile::Wall;
        }
        self.tiles[self.idx(x as usize, y as usize)]
    }

    pub fn set_tile(&mut self, x: usize, y: usize, t: Tile) {
        if x < self.width && y < self.height {
            let i = self.idx(x, y);
            self.tiles[i] = t;
        }
    }

    pub fn is_walkable_world(&self, wx: f64, wy: f64, radius: f64) -> bool {
        let min_x = ((wx - radius) / TILE).floor() as i32;
        let max_x = ((wx + radius) / TILE).floor() as i32;
        let min_y = ((wy - radius) / TILE).floor() as i32;
        let max_y = ((wy + radius) / TILE).floor() as i32;
        for ty in min_y..=max_y {
            for tx in min_x..=max_x {
                if !self.tile(tx, ty).walkable() {
                    return false;
                }
            }
        }
        true
    }

    pub fn reveal_around(&mut self, wx: f64, wy: f64, radius_tiles: i32) {
        let cx = (wx / TILE).floor() as i32;
        let cy = (wy / TILE).floor() as i32;
        let r2 = radius_tiles * radius_tiles;
        for dy in -radius_tiles..=radius_tiles {
            for dx in -radius_tiles..=radius_tiles {
                if dx * dx + dy * dy > r2 {
                    continue;
                }
                let tx = cx + dx;
                let ty = cy + dy;
                if tx >= 0 && ty >= 0 && tx < self.width as i32 && ty < self.height as i32 {
                    let i = self.idx(tx as usize, ty as usize);
                    self.explored[i] = true;
                }
            }
        }
    }

    pub fn world_w(&self) -> f64 {
        self.width as f64 * TILE
    }

    pub fn world_h(&self) -> f64 {
        self.height as f64 * TILE
    }
}

pub fn generate_zone(kind: ZoneKind, seed: u32, atlas_tier: u32) -> ZoneMap {
    if kind == ZoneKind::Camp {
        return generate_camp();
    }

    let mut rng = if seed == 0 { 0xCAFE_BEEF } else { seed };
    let width = 56usize;
    let height = 42usize;
    let mut map = ZoneMap {
        kind,
        width,
        height,
        tiles: vec![Tile::Wall; width * height],
        explored: vec![false; width * height],
        rooms: Vec::new(),
        spawn_x: 0.0,
        spawn_y: 0.0,
        boss_room_idx: 0,
        facilities: Vec::new(),
        chests: Vec::new(),
        spawns: Vec::new(),
        atlas_tier,
    };

    // Place 7–8 non-overlapping rooms arranged left→right for satisfying flow
    let room_count = 7usize;
    let cols = 4usize;
    for i in 0..room_count {
        let col = i % cols;
        let row = i / cols;
        let rw = 8 + (xorshift32(&mut rng) as usize % 4);
        let rh = 8 + (xorshift32(&mut rng) as usize % 4);
        let cell_x = 2 + col * 13;
        let cell_y = 3 + row * 19;
        let jx = (xorshift32(&mut rng) as usize) % 3;
        let jy = (xorshift32(&mut rng) as usize) % 4;
        let rx = (cell_x + jx).min(width - rw - 2);
        let ry = (cell_y + jy).min(height - rh - 2);
        let room = Room { x: rx, y: ry, w: rw, h: rh };
        carve_room(&mut map, &room, &mut rng);
        map.rooms.push(room);
    }

    // Connect rooms in order + 1 extra loop corridor for flanking
    let links: &[(usize, usize)] = &[(0, 1), (1, 2), (2, 3), (3, 6), (0, 4), (4, 5), (5, 6), (1, 5)];
    for &(a, b) in links {
        if a < map.rooms.len() && b < map.rooms.len() {
            let (ax, ay) = map.rooms[a].center();
            let (bx, by) = map.rooms[b].center();
            carve_corridor(&mut map, ax, ay, bx, by, &mut rng);
        }
    }

    let (sx, sy) = map.rooms[0].center();
    map.spawn_x = (sx as f64 + 0.5) * TILE;
    map.spawn_y = (sy as f64 + 0.5) * TILE;
    map.facilities.push(Facility {
        kind: FacilityKind::ExitPortal,
        x: (sx as f64 - 1.4) * TILE,
        y: (sy as f64 + 0.5) * TILE,
    });
    map.facilities.push(Facility {
        kind: FacilityKind::Waypoint,
        x: (sx as f64 + 2.2) * TILE,
        y: (sy as f64 + 0.5) * TILE,
    });

    // Farthest room = boss room
    let mut boss_idx = map.rooms.len() - 1;
    let mut best_dist = 0i64;
    for (i, r) in map.rooms.iter().enumerate().skip(1) {
        let (rx, ry) = r.center();
        let d = (rx as i64 - sx as i64).pow(2) + (ry as i64 - sy as i64).pow(2);
        if d > best_dist {
            best_dist = d;
            boss_idx = i;
        }
    }
    map.boss_room_idx = boss_idx;

    // Populate monster packs & chests
    for (ri, room) in map.rooms.iter().enumerate() {
        if ri == 0 {
            continue;
        }
        let (cx, cy) = room.center();
        if ri == boss_idx {
            // Boss + 2 guards
            map.spawns.push(EnemySpawn {
                x: (cx as f64 + 0.5) * TILE,
                y: (cy as f64 + 0.5) * TILE,
                tier: EnemyTier::Boss,
                archetype: EnemyArchetype::Boss,
                rare_mod: None,
            });
            for k in 0..2 {
                let off = if k == 0 { -2.0 } else { 2.0 };
                map.spawns.push(EnemySpawn {
                    x: (cx as f64 + 0.5 + off) * TILE,
                    y: (cy as f64 - 1.2) * TILE,
                    tier: EnemyTier::Magic,
                    archetype: EnemyArchetype::Knight,
                    rare_mod: None,
                });
            }
            // Rare chest behind boss
            map.chests.push(Chest {
                x: (cx as f64 + 0.5) * TILE,
                y: ((room.y + 1) as f64 + 0.5) * TILE,
                opened: false,
                rare: true,
            });
            continue;
        }

        // Regular pack: 3–5 enemies
        let pack_size = 3 + (xorshift32(&mut rng) as usize % 3);
        let is_rare_pack = ri % 2 == 1;
        let is_magic_pack = !is_rare_pack && (xorshift32(&mut rng) % 2 == 0);
        for p in 0..pack_size {
            let ex = (room.x + 1 + (xorshift32(&mut rng) as usize % (room.w - 2))) as f64 + 0.5;
            let ey = (room.y + 1 + (xorshift32(&mut rng) as usize % (room.h - 2))) as f64 + 0.5;
            let (tier, rare_mod) = if p == 0 && is_rare_pack {
                let m = RareMod::ALL[(xorshift32(&mut rng) as usize) % RareMod::ALL.len()];
                (EnemyTier::Rare, Some(m))
            } else if is_magic_pack && p < 2 {
                (EnemyTier::Magic, None)
            } else {
                (EnemyTier::Normal, None)
            };
            let archetype = match xorshift32(&mut rng) % 4 {
                0 => EnemyArchetype::Blight,
                1 => EnemyArchetype::Knight,
                2 => EnemyArchetype::Cultist,
                _ => EnemyArchetype::Golem,
            };
            map.spawns.push(EnemySpawn {
                x: ex * TILE,
                y: ey * TILE,
                tier,
                archetype,
                rare_mod,
            });
        }

        // Optional loot chest
        if xorshift32(&mut rng) % 100 < 55 {
            let chest_x = (room.x + 1 + (xorshift32(&mut rng) as usize % (room.w - 2))) as f64 + 0.5;
            let chest_y = (room.y + 1 + (xorshift32(&mut rng) as usize % (room.h - 2))) as f64 + 0.5;
            map.chests.push(Chest {
                x: chest_x * TILE,
                y: chest_y * TILE,
                opened: false,
                rare: is_rare_pack,
            });
        }
    }

    map.reveal_around(map.spawn_x, map.spawn_y, 7);
    map
}

fn generate_camp() -> ZoneMap {
    let width = 20usize;
    let height = 14usize;
    let mut map = ZoneMap {
        kind: ZoneKind::Camp,
        width,
        height,
        tiles: vec![Tile::Wall; width * height],
        explored: vec![true; width * height],
        rooms: vec![Room { x: 2, y: 2, w: 16, h: 10 }],
        spawn_x: 10.0 * TILE,
        spawn_y: 8.5 * TILE,
        boss_room_idx: 0,
        facilities: vec![
            Facility { kind: FacilityKind::Waypoint, x: 10.0 * TILE, y: 5.5 * TILE },
            Facility { kind: FacilityKind::Stash, x: 5.5 * TILE, y: 6.5 * TILE },
            Facility { kind: FacilityKind::Salvage, x: 14.5 * TILE, y: 6.5 * TILE },
            Facility { kind: FacilityKind::AtlasDevice, x: 10.0 * TILE, y: 3.6 * TILE },
            Facility { kind: FacilityKind::HealingWell, x: 10.0 * TILE, y: 9.8 * TILE },
        ],
        chests: Vec::new(),
        spawns: Vec::new(),
        atlas_tier: 1,
    };

    for y in 2..12 {
        for x in 2..18 {
            let t = if (x >= 7 && x <= 12 && y >= 4 && y <= 9) || (x == 5 || x == 14) {
                Tile::CampStone
            } else {
                Tile::Floor
            };
            map.set_tile(x, y, t);
        }
    }
    map.set_tile(10, 5, Tile::GlowAccent);
    map.set_tile(10, 3, Tile::GlowAccent);
    map
}

fn carve_room(map: &mut ZoneMap, room: &Room, rng: &mut u32) {
    for y in room.y..(room.y + room.h) {
        for x in room.x..(room.x + room.w) {
            let roll = xorshift32(rng) % 100;
            let t = if roll < 6 {
                Tile::GlowAccent
            } else if roll < 32 {
                Tile::FloorAlt
            } else {
                Tile::Floor
            };
            map.set_tile(x, y, t);
        }
    }
}

fn carve_corridor(map: &mut ZoneMap, x1: usize, y1: usize, x2: usize, y2: usize, rng: &mut u32) {
    let horiz_first = randf(rng) < 0.5;
    if horiz_first {
        carve_h(map, x1, x2, y1);
        carve_v(map, y1, y2, x2);
    } else {
        carve_v(map, y1, y2, x1);
        carve_h(map, x1, x2, y2);
    }
}

fn carve_h(map: &mut ZoneMap, x1: usize, x2: usize, y: usize) {
    let (a, b) = if x1 <= x2 { (x1, x2) } else { (x2, x1) };
    for x in a..=b {
        for dy in 0..=2usize {
            let yy = (y + dy).saturating_sub(1);
            if yy >= 1 && yy < map.height - 1 {
                map.set_tile(x, yy, Tile::FloorAlt);
            }
        }
    }
}

fn carve_v(map: &mut ZoneMap, y1: usize, y2: usize, x: usize) {
    let (a, b) = if y1 <= y2 { (y1, y2) } else { (y2, y1) };
    for y in a..=b {
        for dx in 0..=2usize {
            let xx = (x + dx).saturating_sub(1);
            if xx >= 1 && xx < map.width - 1 {
                map.set_tile(xx, y, Tile::FloorAlt);
            }
        }
    }
}

/// Checks via BFS that every room center is reachable from room 0 center.
#[allow(dead_code)]
pub fn is_map_connected(map: &ZoneMap) -> bool {
    if map.rooms.is_empty() {
        return true;
    }
    let (sx, sy) = map.rooms[0].center();
    let mut visited = vec![false; map.width * map.height];
    let mut queue = std::collections::VecDeque::new();
    visited[map.idx(sx, sy)] = true;
    queue.push_back((sx, sy));
    while let Some((x, y)) = queue.pop_front() {
        for (nx, ny) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if nx < map.width && ny < map.height {
                let i = map.idx(nx, ny);
                if !visited[i] && map.tiles[i].walkable() {
                    visited[i] = true;
                    queue.push_back((nx, ny));
                }
            }
        }
    }
    map.rooms.iter().all(|r| {
        let (rx, ry) = r.center();
        visited[map.idx(rx, ry)]
    })
}

// ---------- Persistent Save Data ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExileSave {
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
}

impl ExileSave {
    #[allow(dead_code)]
    pub fn find_slot(equipped: &[Option<LootItem>; 6], slot: Slot) -> &Option<LootItem> {
        &equipped[slot_index(slot)]
    }

    #[allow(dead_code)]
    pub fn set_slot(equipped: &mut [Option<LootItem>; 6], slot: Slot, item: Option<LootItem>) -> Option<LootItem> {
        std::mem::replace(&mut equipped[slot_index(slot)], item)
    }
}

pub fn slot_index(slot: Slot) -> usize {
    match slot {
        Slot::Weapon => 0,
        Slot::Armor => 1,
        Slot::Helm => 2,
        Slot::Boots => 3,
        Slot::Ring => 4,
        Slot::Amulet => 5,
    }
}
