//! EXILE-98 v2 Canvas 640x400 renderer: biome worlds, PoE2 orbs/flasks/skills HUD,
//! loot beams, rarity auras, stagger bars, corner minimap, and crisp modal overlays.

#[cfg(target_arch = "wasm32")]
use web_sys::CanvasRenderingContext2d;

#[cfg(target_arch = "wasm32")]
use crate::exile_98::{Exile98, OverlayMode, VIEW_H, VIEW_W};
#[cfg(target_arch = "wasm32")]
use crate::exile_data::{
    calc_skill_stats, can_allocate_node, CharClass, NodeKind, OrbKind, Slot, ZoneKind,
    PASSIVE_NODES,
};
#[cfg(target_arch = "wasm32")]
use crate::exile_world::{
    slot_index, zone_palette, EnemyArchetype, EnemyTier, FacilityKind, Tile, TILE,
};
#[cfg(target_arch = "wasm32")]
use crate::sprites::SpriteBank;

#[cfg(target_arch = "wasm32")]
pub fn draw_exile98(g: &Exile98, ctx: &CanvasRenderingContext2d, sprites: &SpriteBank) {
    let pal = zone_palette(g.map.kind);
    let shake_x = if g.shake > 0.0 {
        ((g.time * 73.0).sin()) * g.shake * 0.8
    } else {
        0.0
    };
    let shake_y = if g.shake > 0.0 {
        ((g.time * 91.0).cos()) * g.shake * 0.8
    } else {
        0.0
    };

    // Background fill
    ctx.set_fill_style_str(pal.bg);
    ctx.fill_rect(0.0, 0.0, VIEW_W, VIEW_H);

    // Visible tile bounds
    let cam_x = g.cam_x - shake_x;
    let cam_y = g.cam_y - shake_y;
    let tx0 = (cam_x / TILE).floor().max(0.0) as usize;
    let ty0 = (cam_y / TILE).floor().max(0.0) as usize;
    let tx1 = ((cam_x + VIEW_W) / TILE).ceil().min(g.map.width as f64) as usize;
    let ty1 = ((cam_y + VIEW_H) / TILE).ceil().min(g.map.height as f64) as usize;

    let bg_img = match g.map.kind {
        ZoneKind::Camp => &sprites.exile_bg_camp,
        ZoneKind::Ruins => &sprites.exile_bg_ruins,
        ZoneKind::CrystalCave => &sprites.exile_bg_crystal,
        ZoneKind::ObsidianForge => &sprites.exile_bg_obsidian,
        ZoneKind::AtlasMap => &sprites.exile_bg_atlas,
    };
    let bg_loaded = bg_img.complete() && bg_img.natural_width() > 0;
    let bg_nat_w = bg_img.natural_width().max(1) as f64;
    let bg_nat_h = bg_img.natural_height().max(1) as f64;
    let tiles_per_tex = 8.0; // 8 tiles per 256px seamless tile = crisp world detail
    let sub_w = bg_nat_w / tiles_per_tex;
    let sub_h = bg_nat_h / tiles_per_tex;

    for ty in ty0..ty1 {
        for tx in tx0..tx1 {
            let sx = tx as f64 * TILE - cam_x;
            let sy = ty as f64 * TILE - cam_y;
            let explored = g.map.explored[g.map.idx(tx, ty)];
            if !explored {
                ctx.set_fill_style_str(pal.fog);
                ctx.fill_rect(sx, sy, TILE + 0.5, TILE + 0.5);
                continue;
            }
            let tile = g.map.tile(tx as i32, ty as i32);
            match tile {
                Tile::Wall => {
                    ctx.set_fill_style_str(pal.wall_top);
                    ctx.fill_rect(sx, sy, TILE + 0.5, TILE * 0.66);
                    // Subtle top highlight lip
                    ctx.set_fill_style_str("rgba(255,255,255,0.06)");
                    ctx.fill_rect(sx, sy, TILE + 0.5, 2.0);
                    ctx.set_fill_style_str(pal.wall_front);
                    ctx.fill_rect(sx, sy + TILE * 0.66, TILE + 0.5, TILE * 0.36);
                    // Masonry vertical seam hint
                    ctx.set_fill_style_str("rgba(0,0,0,0.28)");
                    let seam_x = sx + ((tx * 17 + ty * 9) % 24) as f64 + 6.0;
                    ctx.fill_rect(seam_x, sy + TILE * 0.66, 1.5, TILE * 0.34);
                    // Top bevel edge between wall cap and front face
                    ctx.set_fill_style_str("rgba(0,0,0,0.38)");
                    ctx.fill_rect(sx, sy + TILE * 0.65, TILE + 0.5, 2.0);
                }
                Tile::Floor | Tile::FloorAlt | Tile::CampStone | Tile::GlowAccent => {
                    if bg_loaded {
                        let u = ((tx % 8) as f64) * sub_w;
                        let v = ((ty % 8) as f64) * sub_h;
                        let _ = SpriteBank::draw_tile_subrect(
                            ctx, bg_img, u, v, sub_w, sub_h, sx, sy, TILE + 0.6, TILE + 0.6,
                        );
                        if tile == Tile::FloorAlt {
                            ctx.set_fill_style_str("rgba(0,0,0,0.16)");
                            ctx.fill_rect(sx, sy, TILE + 0.5, TILE + 0.5);
                        } else if tile == Tile::CampStone {
                            ctx.set_fill_style_str("rgba(255,220,165,0.08)");
                            ctx.fill_rect(sx, sy, TILE + 0.5, TILE + 0.5);
                            ctx.set_stroke_style_str("rgba(0,0,0,0.20)");
                            ctx.stroke_rect(sx + 0.5, sy + 0.5, TILE - 1.0, TILE - 1.0);
                        }
                    } else {
                        let fill = match tile {
                            Tile::FloorAlt => pal.floor_b,
                            Tile::CampStone => pal.camp_stone,
                            _ => pal.floor_a,
                        };
                        ctx.set_fill_style_str(fill);
                        ctx.fill_rect(sx, sy, TILE + 0.5, TILE + 0.5);
                    }
                    // Soft ambient occlusion shadow cast by wall immediately north
                    if ty > 0 && g.map.tile(tx as i32, ty as i32 - 1) == Tile::Wall {
                        ctx.set_fill_style_str("rgba(0,0,0,0.36)");
                        ctx.fill_rect(sx, sy, TILE + 0.5, 9.0);
                        ctx.set_fill_style_str("rgba(0,0,0,0.16)");
                        ctx.fill_rect(sx, sy + 9.0, TILE + 0.5, 6.0);
                    }
                    if tile == Tile::GlowAccent {
                        let pulse = 0.25 + 0.14 * (g.time * 3.0 + tx as f64).sin();
                        ctx.set_fill_style_str(pal.accent);
                        ctx.set_global_alpha(pulse);
                        ctx.begin_path();
                        let _ = ctx.arc(
                            sx + TILE * 0.5,
                            sy + TILE * 0.5,
                            10.0,
                            0.0,
                            std::f64::consts::TAU,
                        );
                        ctx.fill();
                        ctx.set_global_alpha(1.0);
                    }
                }
            }
        }
    }

    // Telegraphs (ground rings)
    for t in &g.telegraphs {
        let sx = t.x - cam_x;
        let sy = t.y - cam_y;
        let frac = (1.0 - t.timer / t.max_timer).clamp(0.0, 1.0);
        ctx.set_stroke_style_str(t.color);
        ctx.set_line_width(2.0);
        ctx.begin_path();
        let _ = ctx.arc(sx, sy, t.radius, 0.0, std::f64::consts::TAU);
        ctx.stroke();
        ctx.set_global_alpha(0.20 + frac * 0.30);
        ctx.set_fill_style_str(t.color);
        ctx.begin_path();
        let _ = ctx.arc(sx, sy, t.radius * frac, 0.0, std::f64::consts::TAU);
        ctx.fill();
        ctx.set_global_alpha(1.0);
    }

    // Facilities (Camp / Portal / Waypoint)
    for f in &g.map.facilities {
        let sx = f.x - cam_x;
        let sy = f.y - cam_y;
        let pulse = 1.0 + 0.08 * (g.time * 3.5).sin();
        ctx.set_fill_style_str(f.kind.color());
        ctx.set_global_alpha(0.28);
        ctx.begin_path();
        let _ = ctx.arc(sx, sy, 22.0 * pulse, 0.0, std::f64::consts::TAU);
        ctx.fill();
        ctx.set_global_alpha(1.0);
        ctx.set_stroke_style_str(f.kind.color());
        ctx.set_line_width(2.0);
        ctx.begin_path();
        let _ = ctx.arc(sx, sy, 14.0, 0.0, std::f64::consts::TAU);
        ctx.stroke();
        ctx.set_fill_style_str("#ffffff");
        ctx.set_font("bold 11px monospace");
        ctx.set_text_align("center");
        let icon = match f.kind {
            FacilityKind::Waypoint => "W",
            FacilityKind::Stash => "S",
            FacilityKind::Salvage => "分解",
            FacilityKind::AtlasDevice => "A",
            FacilityKind::HealingWell => "泉",
            FacilityKind::ExitPortal => "帰",
        };
        let _ = ctx.fill_text(icon, sx, sy + 4.0);
        ctx.set_fill_style_str(f.kind.color());
        ctx.set_font("bold 10px monospace");
        let _ = ctx.fill_text(f.kind.label(), sx, sy - 20.0);
    }
    ctx.set_text_align("left");

    // Chests
    for c in &g.map.chests {
        let sx = c.x - cam_x;
        let sy = c.y - cam_y;
        if sx < -30.0 || sx > VIEW_W + 30.0 || sy < -30.0 || sy > VIEW_H + 30.0 {
            continue;
        }
        ctx.set_fill_style_str(if c.opened { "#4a433d" } else if c.rare { "#ffdf5c" } else { "#c49a6c" });
        ctx.fill_rect(sx - 10.0, sy - 8.0, 20.0, 14.0);
        ctx.set_stroke_style_str("#1a1512");
        ctx.set_line_width(1.5);
        ctx.stroke_rect(sx - 10.0, sy - 8.0, 20.0, 14.0);
        if !c.opened && c.rare {
            ctx.set_fill_style_str("rgba(255,223,92,0.22)");
            ctx.fill_rect(sx - 4.0, sy - 46.0, 8.0, 38.0);
        }
    }

    // Ground Loot w/ PoE2 beams
    for gl in &g.loot {
        let sx = gl.x - cam_x;
        let sy = gl.y - cam_y;
        if sx < -40.0 || sx > VIEW_W + 40.0 || sy < -40.0 || sy > VIEW_H + 40.0 {
            continue;
        }
        let (color, beam, label) = if let Some(ref item) = gl.item {
            (item.rarity.color(), item.rarity.beam_rgba(), item.name.as_str())
        } else if let Some(orb) = gl.orb {
            (orb.color(), "rgba(255,223,92,0.35)", orb.label())
        } else if let Some(sup) = gl.gem {
            (sup.color(), "rgba(92,224,127,0.45)", sup.short())
        } else if let Some(sk) = gl.skill_gem {
            (sk.color(), "rgba(102,217,255,0.45)", sk.jp())
        } else {
            continue;
        };
        ctx.set_fill_style_str(beam);
        ctx.fill_rect(sx - 4.0, sy - 42.0, 8.0, 42.0);
        ctx.set_fill_style_str(color);
        ctx.begin_path();
        let _ = ctx.arc(sx, sy, 5.0, 0.0, std::f64::consts::TAU);
        ctx.fill();
        if ((gl.x - g.px).powi(2) + (gl.y - g.py).powi(2)).sqrt() < 110.0 {
            ctx.set_font("bold 10px monospace");
            let tw = label.chars().count() as f64 * 9.5 + 8.0;
            ctx.set_fill_style_str("rgba(10,12,20,0.86)");
            ctx.fill_rect(sx - tw * 0.5, sy - 24.0, tw, 14.0);
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(1.0);
            ctx.stroke_rect(sx - tw * 0.5, sy - 24.0, tw, 14.0);
            ctx.set_fill_style_str(color);
            ctx.set_text_align("center");
            let _ = ctx.fill_text(label, sx, sy - 13.0);
            ctx.set_text_align("left");
        }
    }

    // Enemies
    for e in &g.enemies {
        let sx = e.x - cam_x;
        let sy = e.y - cam_y;
        if sx < -50.0 || sx > VIEW_W + 50.0 || sy < -50.0 || sy > VIEW_H + 50.0 {
            continue;
        }
        // Ground shadow
        ctx.set_fill_style_str("rgba(0,0,0,0.38)");
        ctx.begin_path();
        let _ = ctx.ellipse(sx, sy + 10.0, e.radius * 0.9, e.radius * 0.42, 0.0, 0.0, std::f64::consts::TAU);
        ctx.fill();

        // Rarity aura
        if e.tier != EnemyTier::Normal {
            let aura = match e.tier {
                EnemyTier::Magic => "rgba(107,164,255,0.45)",
                EnemyTier::Rare => "rgba(255,223,92,0.55)",
                EnemyTier::Boss => "rgba(255,71,87,0.55)",
                EnemyTier::Normal => "",
            };
            ctx.set_stroke_style_str(aura);
            ctx.set_line_width(2.5);
            ctx.begin_path();
            let _ = ctx.arc(sx, sy + 4.0, e.radius + 4.0, 0.0, std::f64::consts::TAU);
            ctx.stroke();
        }

        let img = match e.archetype {
            EnemyArchetype::Blight => &sprites.exile_blight,
            EnemyArchetype::Knight => &sprites.exile_knight,
            EnemyArchetype::Cultist => &sprites.exile_cultist,
            EnemyArchetype::Golem => &sprites.exile_golem,
            EnemyArchetype::Boss => &sprites.exile_boss,
        };
        let sz = match e.archetype {
            EnemyArchetype::Boss => e.radius * 3.1,
            EnemyArchetype::Golem => e.radius * 2.9,
            _ => e.radius * 2.8,
        };
        let bob = (g.time * 4.5 + e.home_x * 0.07 + e.home_y * 0.13).sin() * 1.8;
        let flip_x = g.px < e.x;
        let drawn = SpriteBank::draw_sprite_ex(ctx, img, sx, sy + e.radius * 0.85 + bob, sz, sz, flip_x);
        if !drawn {
            ctx.set_fill_style_str(if e.hit_flash > 0.0 { "#ffffff" } else { "#d65a4f" });
            ctx.begin_path();
            let _ = ctx.arc(sx, sy, e.radius, 0.0, std::f64::consts::TAU);
            ctx.fill();
        } else if e.hit_flash > 0.0 {
            ctx.save();
            let _ = ctx.set_global_composite_operation("lighter");
            ctx.set_global_alpha(0.45);
            ctx.set_fill_style_str("#fff2d6");
            ctx.begin_path();
            let _ = ctx.arc(sx, sy - 2.0, e.radius * 0.95, 0.0, std::f64::consts::TAU);
            ctx.fill();
            ctx.restore();
        }
        if e.stunned_t > 0.0 {
            ctx.set_fill_style_str("#ffe066");
            ctx.set_font("bold 10px monospace");
            ctx.set_text_align("center");
            let _ = ctx.fill_text("STUN", sx, sy - e.radius - 14.0);
            ctx.set_text_align("left");
        } else if e.chill_t > 0.0 {
            ctx.set_stroke_style_str("#66d9ff");
            ctx.set_line_width(1.5);
            ctx.stroke_rect(sx - 12.0, sy - 12.0, 24.0, 24.0);
        }

        // HP bar + Stagger bar
        let bw = if e.tier == EnemyTier::Boss { 62.0 } else { 32.0 };
        let bx = sx - bw * 0.5;
        let by = sy - e.radius - 10.0;
        ctx.set_fill_style_str("rgba(0,0,0,0.75)");
        ctx.fill_rect(bx, by, bw, 4.0);
        let hp_f = (e.hp / e.max_hp).clamp(0.0, 1.0);
        ctx.set_fill_style_str(match e.tier {
            EnemyTier::Boss => "#ff4757",
            EnemyTier::Rare => "#ffdf5c",
            EnemyTier::Magic => "#6ba4ff",
            EnemyTier::Normal => "#e66767",
        });
        ctx.fill_rect(bx, by, bw * hp_f, 4.0);
        if e.tier != EnemyTier::Normal || e.stagger > 0.0 {
            let st_f = (e.stagger / e.max_stagger).clamp(0.0, 1.0);
            ctx.set_fill_style_str("rgba(0,0,0,0.7)");
            ctx.fill_rect(bx, by + 4.5, bw, 2.5);
            ctx.set_fill_style_str("#ffe066");
            ctx.fill_rect(bx, by + 4.5, bw * st_f, 2.5);
        }
        if let Some(rm) = e.rare_mod {
            ctx.set_fill_style_str(rm.color());
            ctx.set_font("bold 9px monospace");
            ctx.set_text_align("center");
            let _ = ctx.fill_text(rm.label(), sx, by - 2.0);
            ctx.set_text_align("left");
        }
    }

    // Player
    let psx = g.px - cam_x;
    let psy = g.py - cam_y;
    ctx.set_fill_style_str("rgba(0,0,0,0.44)");
    ctx.begin_path();
    let _ = ctx.ellipse(psx, psy + 12.0, 15.0, 6.5, 0.0, 0.0, std::f64::consts::TAU);
    ctx.fill();
    if g.es > 1.0 {
        ctx.set_stroke_style_str("rgba(102,217,255,0.55)");
        ctx.set_line_width(2.0);
        ctx.begin_path();
        let _ = ctx.arc(psx, psy, 21.0, 0.0, std::f64::consts::TAU);
        ctx.stroke();
    }
    if g.roll_timer > 0.0 {
        ctx.set_global_alpha(0.55);
    }
    let hero_img = match g.class {
        CharClass::Warrior => &sprites.exile_warrior,
        CharClass::Ranger => &sprites.exile_ranger,
        CharClass::Sorceress => &sprites.exile_sorceress,
    };
    let moving = g.input.up || g.input.down || g.input.left || g.input.right;
    let pbob = if moving {
        (g.time * 13.0).sin().abs() * -3.5
    } else {
        (g.time * 2.8).sin() * 1.2
    };
    let pflip = g.fx < -0.15;
    let pdrawn = SpriteBank::draw_sprite_ex(ctx, hero_img, psx, psy + 16.0 + pbob, 48.0, 48.0, pflip);
    if !pdrawn {
        ctx.set_fill_style_str(g.class.accent());
        ctx.begin_path();
        let _ = ctx.arc(psx, psy, 13.0, 0.0, std::f64::consts::TAU);
        ctx.fill();
    }
    ctx.set_global_alpha(1.0);

    // Facing indicator tick
    ctx.set_stroke_style_str(g.class.accent());
    ctx.set_line_width(2.0);
    ctx.begin_path();
    ctx.move_to(psx + g.fx * 17.0, psy + g.fy * 17.0);
    ctx.line_to(psx + g.fx * 26.0, psy + g.fy * 26.0);
    ctx.stroke();

    // Animated Slash / Ring VFX (Flux.1 Schnell alpha-keyed sprites w/ additive blend)
    for s in &g.slashes {
        let sx = s.x - cam_x;
        let sy = s.y - cam_y;
        let a = (s.timer / s.max_timer).clamp(0.0, 1.0); // 1 -> 0
        let prog = 1.0 - a; // 0 -> 1
        let ease = 1.0 - (1.0 - prog) * (1.0 - prog); // fast snap out

        if s.is_ring {
            let diam = s.radius * (1.55 + ease * 0.72);
            let drawn = if s.color == "#7bed9f" {
                // Whirlwind: counter-rotating dual slash crescents + ring aura
                let r1 = SpriteBank::draw_vfx_rotated(
                    ctx,
                    &sprites.exile_slash_frost,
                    sx,
                    sy,
                    diam,
                    diam,
                    s.angle + prog * 3.8,
                    a * 0.92,
                );
                let _ = SpriteBank::draw_vfx_rotated(
                    ctx,
                    &sprites.exile_slash_arc,
                    sx,
                    sy,
                    diam * 0.90,
                    diam * 0.90,
                    s.angle + std::f64::consts::PI + prog * 3.8,
                    a * 0.80,
                );
                r1
            } else if s.color == "#66d9ff" {
                // Frost Nova: expanding arcane ring + spinning frost crescent
                let r1 = SpriteBank::draw_vfx_rotated(
                    ctx,
                    &sprites.exile_ring_nova,
                    sx,
                    sy,
                    diam,
                    diam,
                    prog * 1.4,
                    a * 0.95,
                );
                let _ = SpriteBank::draw_vfx_rotated(
                    ctx,
                    &sprites.exile_slash_frost,
                    sx,
                    sy,
                    diam * 0.85,
                    diam * 0.85,
                    -prog * 2.6,
                    a * 0.75,
                );
                r1
            } else {
                // Ground Slam / telegraph burst: expanding fiery nova ring
                let r1 = SpriteBank::draw_vfx_rotated(
                    ctx,
                    &sprites.exile_ring_nova,
                    sx,
                    sy,
                    diam,
                    diam,
                    prog * 0.9,
                    a * 0.92,
                );
                let _ = SpriteBank::draw_vfx_rotated(
                    ctx,
                    &sprites.exile_slash_cleave,
                    sx,
                    sy,
                    diam * 0.88,
                    diam * 0.88,
                    -prog * 1.6,
                    a * 0.65,
                );
                r1
            };
            if !drawn {
                ctx.set_global_alpha(a);
                ctx.set_stroke_style_str(s.color);
                ctx.set_line_width(5.0);
                ctx.begin_path();
                let _ = ctx.arc(sx, sy, s.radius * (1.15 - a * 0.45), 0.0, std::f64::consts::TAU);
                ctx.stroke();
                ctx.set_global_alpha(1.0);
            }
        } else {
            // Directional sweeping weapon slash: forward lunge + curved rotation + crisp double trail
            let swing_ang = s.angle - 0.52 + ease * 1.04;
            let reach = s.radius * (0.28 + ease * 0.14);
            let ox = sx + s.angle.cos() * reach;
            let oy = sy + s.angle.sin() * reach;
            let diam = s.radius * (1.58 + ease * 0.34);
            let r1 = SpriteBank::draw_vfx_rotated(
                ctx,
                &sprites.exile_slash_arc,
                ox,
                oy,
                diam,
                diam,
                swing_ang,
                a * 0.98,
            );
            let _ = SpriteBank::draw_vfx_rotated(
                ctx,
                &sprites.exile_slash_cleave,
                ox,
                oy,
                diam * 0.94,
                diam * 0.94,
                swing_ang - 0.28,
                a * 0.72,
            );
            if !r1 {
                ctx.set_global_alpha(a);
                ctx.set_stroke_style_str(s.color);
                ctx.set_line_width(7.0);
                ctx.begin_path();
                let _ = ctx.arc(sx, sy, s.radius * 0.72, s.angle - 1.1, s.angle + 1.1);
                ctx.stroke();
                ctx.set_global_alpha(1.0);
            }
        }
    }

    // Lightning Beams
    for b in &g.beams {
        ctx.set_stroke_style_str(b.color);
        ctx.set_line_width(3.0);
        ctx.begin_path();
        ctx.move_to(b.x1 - cam_x, b.y1 - cam_y);
        let mx = (b.x1 + b.x2) * 0.5 - cam_x + ((g.time * 120.0).sin()) * 8.0;
        let my = (b.y1 + b.y2) * 0.5 - cam_y + ((g.time * 150.0).cos()) * 8.0;
        ctx.line_to(mx, my);
        ctx.line_to(b.x2 - cam_x, b.y2 - cam_y);
        ctx.stroke();
    }

    // Projectiles
    for p in &g.projs {
        ctx.set_fill_style_str(p.color);
        ctx.begin_path();
        let _ = ctx.arc(p.x - cam_x, p.y - cam_y, p.radius, 0.0, std::f64::consts::TAU);
        ctx.fill();
    }

    // Particles
    for p in &g.particles {
        ctx.set_global_alpha((p.life / p.max_life).clamp(0.0, 1.0));
        ctx.set_fill_style_str(p.color);
        ctx.fill_rect(p.x - cam_x, p.y - cam_y, p.size, p.size);
    }
    ctx.set_global_alpha(1.0);

    // Floating Damage Numbers
    ctx.set_text_align("center");
    for f in &g.floats {
        ctx.set_global_alpha((f.life / 0.7).clamp(0.0, 1.0));
        ctx.set_fill_style_str(f.color);
        ctx.set_font(if f.crit { "bold 14px monospace" } else { "bold 11px monospace" });
        let _ = ctx.fill_text(&f.text, f.x - cam_x, f.y - cam_y);
    }
    ctx.set_global_alpha(1.0);
    ctx.set_text_align("left");

    // HUD
    draw_hud(g, ctx);

    // Overlays
    match g.overlay {
        OverlayMode::None => {}
        OverlayMode::ClassSelect => draw_class_select(g, ctx),
        OverlayMode::Inventory => draw_inventory(g, ctx, false),
        OverlayMode::Salvage => draw_inventory(g, ctx, true),
        OverlayMode::Stash => draw_stash(g, ctx),
        OverlayMode::Skills => draw_skills(g, ctx),
        OverlayMode::Passives => draw_passives(g, ctx),
        OverlayMode::Waypoint => draw_waypoint(g, ctx),
        OverlayMode::AtlasDevice => draw_atlas_device(g, ctx),
        OverlayMode::Minimap => draw_full_minimap(g, ctx),
    }
}

#[cfg(target_arch = "wasm32")]
fn draw_hud(g: &Exile98, ctx: &CanvasRenderingContext2d) {
    let st = g.stats();
    // Top bar
    ctx.set_fill_style_str("rgba(10,12,20,0.82)");
    ctx.fill_rect(0.0, 0.0, VIEW_W, 24.0);
    ctx.set_fill_style_str("#ffdf5c");
    ctx.set_font("bold 11px monospace");
    let boss_tag = if g.zone_boss_alive { " [BOSS生存]" } else if g.map.kind != ZoneKind::Camp { " [CLEAR!]" } else { "" };
    let _ = ctx.fill_text(
        &format!("{}  Lv.{}  {}  SP:{}{}", g.map.kind.short(), g.level, g.class.short(), g.passive_points, boss_tag),
        10.0,
        16.0,
    );
    ctx.set_fill_style_str("#9cc4ff");
    let _ = ctx.fill_text("[I]装備 [K]技能 [P]樹 [M]転送 [Tab]地図", 386.0, 16.0);

    // Corner minimap
    if g.map.kind != ZoneKind::Camp && g.overlay == OverlayMode::None {
        draw_minimap_box(g, ctx, VIEW_W - 108.0, 30.0, 100.0, 72.0);
    }

    // Nearby interaction prompt
    if g.overlay == OverlayMode::None {
        if let Some(prompt) = g.nearby_prompt() {
            ctx.set_fill_style_str("rgba(10,14,26,0.9)");
            ctx.fill_rect(200.0, 310.0, 240.0, 22.0);
            ctx.set_stroke_style_str("#ffdf5c");
            ctx.set_line_width(1.0);
            ctx.stroke_rect(200.0, 310.0, 240.0, 22.0);
            ctx.set_fill_style_str("#ffdf5c");
            ctx.set_font("bold 11px monospace");
            ctx.set_text_align("center");
            let _ = ctx.fill_text(&prompt, 320.0, 325.0);
            ctx.set_text_align("left");
        }
    }

    // Toast
    if g.toast_timer > 0.0 && !g.toast.is_empty() && g.overlay == OverlayMode::None {
        ctx.set_fill_style_str("rgba(10,12,20,0.85)");
        ctx.fill_rect(120.0, 30.0, 400.0, 20.0);
        ctx.set_fill_style_str(g.toast_color);
        ctx.set_font("bold 11px monospace");
        ctx.set_text_align("center");
        let _ = ctx.fill_text(&g.toast, 320.0, 44.0);
        ctx.set_text_align("left");
    }

    // Bottom PoE2-style bar
    ctx.set_fill_style_str("rgba(10,12,20,0.90)");
    ctx.fill_rect(0.0, 344.0, VIEW_W, 56.0);
    ctx.set_stroke_style_str("#3c4b75");
    ctx.set_line_width(1.0);
    ctx.begin_path();
    ctx.move_to(0.0, 344.5);
    ctx.line_to(VIEW_W, 344.5);
    ctx.stroke();

    // Left Life + ES Orb
    draw_orb(ctx, 42.0, 372.0, 24.0, g.hp / st.max_hp, "#d63031", "#5b1314");
    if st.max_es > 0.0 {
        let es_f = (g.es / st.max_es).clamp(0.0, 1.0);
        ctx.set_stroke_style_str("#66d9ff");
        ctx.set_line_width(3.0);
        ctx.begin_path();
        let _ = ctx.arc(42.0, 372.0, 26.0, -std::f64::consts::FRAC_PI_2, -std::f64::consts::FRAC_PI_2 + es_f * std::f64::consts::TAU);
        ctx.stroke();
    }
    ctx.set_fill_style_str("#ffffff");
    ctx.set_font("bold 10px monospace");
    ctx.set_text_align("center");
    let _ = ctx.fill_text(&format!("{:.0}", g.hp), 42.0, 375.0);
    ctx.set_fill_style_str("#66d9ff");
    let _ = ctx.fill_text(&format!("ES{:.0}", g.es), 42.0, 386.0);

    // Right Mana Orb
    draw_orb(ctx, 598.0, 372.0, 24.0, g.mp / st.max_mp, "#2980b9", "#0f2d47");
    ctx.set_fill_style_str("#ffffff");
    let _ = ctx.fill_text(&format!("{:.0}", g.mp), 598.0, 376.0);
    ctx.set_text_align("left");

    // Flasks [1][2][3]
    let flasks = [
        ("1", "HP", g.life_flask, g.life_flask_max, "#ff5c5c"),
        ("2", "MP", g.mana_flask, g.mana_flask_max, "#5cb8ff"),
        ("3", "SPD", g.speed_flask, g.speed_flask_max, "#ffe066"),
    ];
    for (i, (k, lbl, cur, mx, col)) in flasks.iter().enumerate() {
        let fx = 86.0 + i as f64 * 46.0;
        let fy = 351.0;
        ctx.set_fill_style_str("#181e30");
        ctx.fill_rect(fx, fy, 40.0, 36.0);
        ctx.set_stroke_style_str(if *cur > 0 { col } else { "#3b4252" });
        ctx.stroke_rect(fx, fy, 40.0, 36.0);
        let fill_h = 30.0 * (*cur as f64 / (*mx).max(1) as f64);
        ctx.set_global_alpha(0.35);
        ctx.set_fill_style_str(col);
        ctx.fill_rect(fx + 2.0, fy + 34.0 - fill_h, 36.0, fill_h);
        ctx.set_global_alpha(1.0);
        ctx.set_fill_style_str("#ffffff");
        ctx.set_font("bold 10px monospace");
        let _ = ctx.fill_text(&format!("[{k}]{lbl}"), fx + 4.0, fy + 14.0);
        let _ = ctx.fill_text(&format!("{cur}/{mx}"), fx + 10.0, fy + 29.0);
    }

    // Active Skill Slots [Z][C][V][F]
    let keys = ["Z", "C", "V", "F"];
    for i in 0..4 {
        let sx = 240.0 + i as f64 * 82.0;
        let sy = 351.0;
        let slot = &g.skills[i];
        let eff = calc_skill_stats(slot);
        let on_cd = g.skill_cds[i] > 0.0;
        ctx.set_fill_style_str(if on_cd { "#121520" } else { "#1a2238" });
        ctx.fill_rect(sx, sy, 76.0, 36.0);
        ctx.set_stroke_style_str(slot.skill.color());
        ctx.stroke_rect(sx, sy, 76.0, 36.0);
        ctx.set_fill_style_str(slot.skill.color());
        ctx.set_font("bold 10px monospace");
        let _ = ctx.fill_text(&format!("[{}]{}", keys[i], slot.skill.jp()), sx + 4.0, sy + 13.0);
        ctx.set_fill_style_str("#aab4d4");
        ctx.set_font("9px monospace");
        let sup_cnt = slot.supports.iter().filter(|x| x.is_some()).count();
        let _ = ctx.fill_text(&format!("MP{:.0} L{}", eff.mp_cost, sup_cnt), sx + 4.0, sy + 28.0);
        if on_cd {
            ctx.set_fill_style_str("rgba(0,0,0,0.62)");
            ctx.fill_rect(sx, sy, 76.0, 36.0);
            ctx.set_fill_style_str("#ffdf5c");
            ctx.set_text_align("center");
            let _ = ctx.fill_text(&format!("{:.1}", g.skill_cds[i]), sx + 38.0, sy + 22.0);
            ctx.set_text_align("left");
        }
    }

    // XP Bar
    ctx.set_fill_style_str("#151926");
    ctx.fill_rect(76.0, 392.0, 488.0, 5.0);
    let xpf = (g.exp as f64 / g.next_exp.max(1) as f64).clamp(0.0, 1.0);
    ctx.set_fill_style_str("#ffdf5c");
    ctx.fill_rect(76.0, 392.0, 488.0 * xpf, 5.0);
}

#[cfg(target_arch = "wasm32")]
fn draw_orb(ctx: &CanvasRenderingContext2d, cx: f64, cy: f64, r: f64, frac: f64, col: &str, bg: &str) {
    let f = frac.clamp(0.0, 1.0);
    ctx.save();
    ctx.begin_path();
    let _ = ctx.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
    ctx.clip();
    ctx.set_fill_style_str(bg);
    ctx.fill_rect(cx - r, cy - r, r * 2.0, r * 2.0);
    ctx.set_fill_style_str(col);
    let h = r * 2.0 * f;
    ctx.fill_rect(cx - r, cy + r - h, r * 2.0, h);
    ctx.restore();
    ctx.set_stroke_style_str("#cfd8ec");
    ctx.set_line_width(1.5);
    ctx.begin_path();
    let _ = ctx.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
    ctx.stroke();
}

#[cfg(target_arch = "wasm32")]
fn draw_minimap_box(g: &Exile98, ctx: &CanvasRenderingContext2d, x: f64, y: f64, w: f64, h: f64) {
    let pal = zone_palette(g.map.kind);
    ctx.set_fill_style_str("rgba(8,10,18,0.82)");
    ctx.fill_rect(x, y, w, h);
    let sx = w / g.map.width as f64;
    let sy = h / g.map.height as f64;
    for ty in 0..g.map.height {
        for tx in 0..g.map.width {
            if !g.map.explored[g.map.idx(tx, ty)] {
                continue;
            }
            ctx.set_fill_style_str(if g.map.tile(tx as i32, ty as i32).walkable() {
                pal.minimap_floor
            } else {
                pal.minimap_wall
            });
            ctx.fill_rect(x + tx as f64 * sx, y + ty as f64 * sy, sx + 0.4, sy + 0.4);
        }
    }
    for e in &g.enemies {
        let tx = e.x / TILE;
        let ty = e.y / TILE;
        if g.map.explored[g.map.idx((tx as usize).min(g.map.width - 1), (ty as usize).min(g.map.height - 1))] {
            ctx.set_fill_style_str(if e.tier == EnemyTier::Boss { "#ff4757" } else if e.tier == EnemyTier::Rare { "#ffdf5c" } else { "#ff9999" });
            ctx.fill_rect(x + tx * sx - 1.5, y + ty * sy - 1.5, if e.tier == EnemyTier::Boss { 4.5 } else { 2.5 }, if e.tier == EnemyTier::Boss { 4.5 } else { 2.5 });
        }
    }
    ctx.set_fill_style_str("#5ce07f");
    ctx.fill_rect(x + (g.px / TILE) * sx - 2.0, y + (g.py / TILE) * sy - 2.0, 4.0, 4.0);
    ctx.set_stroke_style_str("#55689e");
    ctx.set_line_width(1.0);
    ctx.stroke_rect(x, y, w, h);
}

#[cfg(target_arch = "wasm32")]
fn draw_modal_bg(ctx: &CanvasRenderingContext2d, title: &str, hint: &str) {
    ctx.set_fill_style_str("rgba(8,10,18,0.92)");
    ctx.fill_rect(18.0, 28.0, 604.0, 314.0);
    ctx.set_stroke_style_str("#5b74b8");
    ctx.set_line_width(1.5);
    ctx.stroke_rect(18.0, 28.0, 604.0, 314.0);
    ctx.set_fill_style_str("#ffdf5c");
    ctx.set_font("bold 14px monospace");
    let _ = ctx.fill_text(title, 34.0, 50.0);
    ctx.set_fill_style_str("#9cc4ff");
    ctx.set_font("10px monospace");
    let _ = ctx.fill_text(hint, 34.0, 332.0);
}

#[cfg(target_arch = "wasm32")]
fn draw_class_select(g: &Exile98, ctx: &CanvasRenderingContext2d) {
    draw_modal_bg(ctx, "EXILE-98 v2 — クラス選択", "←→:選択  Enter/1-3:開始  Esc:戻る");
    for (i, c) in CharClass::ALL.iter().enumerate() {
        let x = 36.0 + i as f64 * 194.0;
        let y = 78.0;
        let sel = i == g.class_cursor;
        ctx.set_fill_style_str(if sel { "#1f2a4a" } else { "#121728" });
        ctx.fill_rect(x, y, 180.0, 210.0);
        ctx.set_stroke_style_str(if sel { c.accent() } else { "#3b4b75" });
        ctx.set_line_width(if sel { 2.5 } else { 1.0 });
        ctx.stroke_rect(x, y, 180.0, 210.0);
        ctx.set_fill_style_str(c.accent());
        ctx.set_font("bold 13px monospace");
        let _ = ctx.fill_text(c.name(), x + 12.0, y + 32.0);
        ctx.set_fill_style_str("#dfe6ff");
        ctx.set_font("11px monospace");
        let _ = ctx.fill_text(c.desc(), x + 10.0, y + 64.0);
        let (hp, es, mp, atk, spd, crit) = c.base_stats();
        let _ = ctx.fill_text(&format!("HP: {:.0}  ES: {:.0}", hp, es), x + 14.0, y + 102.0);
        let _ = ctx.fill_text(&format!("MP: {:.0}  ATK: {:.0}", mp, atk), x + 14.0, y + 124.0);
        let _ = ctx.fill_text(&format!("SPD: {:.0}  CRIT: {:.0}%", spd, crit * 100.0), x + 14.0, y + 146.0);
        ctx.set_fill_style_str("#ffdf5c");
        ctx.set_font("bold 11px monospace");
        let _ = ctx.fill_text(&format!("[{}] 初期スキル:", i + 1), x + 14.0, y + 178.0);
        ctx.set_fill_style_str("#b8c7f0");
        ctx.set_font("10px monospace");
        let sk = c.starter_skills();
        let _ = ctx.fill_text(&format!("{} / {}", sk[0].jp(), sk[1].jp()), x + 14.0, y + 196.0);
    }
}

#[cfg(target_arch = "wasm32")]
fn draw_inventory(g: &Exile98, ctx: &CanvasRenderingContext2d, salvage_mode: bool) {
    let title = if salvage_mode { "分解・クラフト (SALVAGE)" } else { "インベントリ & 装備クラフト (I)" };
    draw_modal_bg(ctx, title, "↑↓:装備選択  ←→:宝珠選択  E:装備/分解  C:宝珠使用  X:分解  T:倉庫へ  Esc:閉");

    // Left: Equipped 6 slots
    ctx.set_fill_style_str("#9cc4ff");
    ctx.set_font("bold 11px monospace");
    let _ = ctx.fill_text("【装備中】", 34.0, 74.0);
    for (i, slot) in Slot::ALL.iter().enumerate() {
        let y = 92.0 + i as f64 * 26.0;
        let eq = &g.equipped[slot_index(*slot)];
        ctx.set_fill_style_str("#b0bad6");
        ctx.set_font("10px monospace");
        let _ = ctx.fill_text(&format!("{}:", slot.label()), 34.0, y);
        if let Some(item) = eq {
            ctx.set_fill_style_str(item.rarity.color());
            let _ = ctx.fill_text(&item.name, 70.0, y);
        } else {
            ctx.set_fill_style_str("#545e75");
            let _ = ctx.fill_text("(なし)", 70.0, y);
        }
    }

    // Compact live stats & elemental resistances
    let st = g.stats();
    ctx.set_fill_style_str("#7bed9f");
    ctx.set_font("9px monospace");
    let _ = ctx.fill_text(
        &format!("ATK:{:.0} CRIT:{:.0}% SPD:{:.0}", st.atk, st.crit_chance * 100.0, st.speed),
        34.0,
        233.0,
    );
    ctx.set_fill_style_str("#ffe066");
    let _ = ctx.fill_text(
        &format!(
            "耐性 火:{:.0}% 氷:{:.0}% 雷:{:.0}%",
            st.fire_res * 100.0,
            st.cold_res * 100.0,
            st.light_res * 100.0
        ),
        34.0,
        246.0,
    );

    // Orb bar
    ctx.set_fill_style_str("#ffdf5c");
    ctx.set_font("bold 10px monospace");
    let _ = ctx.fill_text("【クラフト宝珠】", 34.0, 260.0);
    for (i, orb) in OrbKind::ALL.iter().enumerate() {
        let ox = 34.0 + i as f64 * 112.0;
        let sel = i == g.orb_cursor;
        ctx.set_fill_style_str(if sel { "#253359" } else { "#141a2c" });
        ctx.fill_rect(ox, 268.0, 106.0, 44.0);
        ctx.set_stroke_style_str(if sel { orb.color() } else { "#3b4b75" });
        ctx.stroke_rect(ox, 268.0, 106.0, 44.0);
        ctx.set_fill_style_str(orb.color());
        ctx.set_font("bold 10px monospace");
        let _ = ctx.fill_text(&format!("{}: {}", orb.label(), g.orbs.get(*orb)), ox + 6.0, 285.0);
        ctx.set_fill_style_str("#b0bad6");
        ctx.set_font("9px monospace");
        let _ = ctx.fill_text(orb.desc(), ox + 6.0, 302.0);
    }

    // Right: Backpack list
    ctx.set_fill_style_str("#9cc4ff");
    ctx.set_font("bold 11px monospace");
    let _ = ctx.fill_text(&format!("【バックパック {}/16】", g.inventory.len()), 260.0, 74.0);
    for (i, item) in g.inventory.iter().enumerate().take(9) {
        let y = 92.0 + i as f64 * 19.0;
        let sel = i == g.inv_cursor;
        if sel {
            ctx.set_fill_style_str("#253359");
            ctx.fill_rect(256.0, y - 12.0, 348.0, 17.0);
        }
        let eq_pow = g.equipped[slot_index(item.slot)].as_ref().map(|e| e.power()).unwrap_or(0.0);
        let diff = item.power() - eq_pow;
        ctx.set_fill_style_str(item.rarity.color());
        ctx.set_font("10px monospace");
        let _ = ctx.fill_text(&format!("[{}] {}", item.slot.label(), item.name), 262.0, y);
        ctx.set_fill_style_str(if diff >= 0.0 { "#5ce07f" } else { "#ff7a7a" });
        let _ = ctx.fill_text(&format!("{:+.0}", diff), 564.0, y);
    }
    if let Some(sel_item) = g.inventory.get(g.inv_cursor) {
        let mut ay = 260.0;
        ctx.set_fill_style_str(sel_item.rarity.color());
        ctx.set_font("bold 10px monospace");
        let _ = ctx.fill_text(&format!("{} ({})", sel_item.name, sel_item.rarity.label()), 260.0, ay - 2.0);
        for a in sel_item.affixes.iter().take(4) {
            ay += 12.0;
            ctx.set_fill_style_str("#a3d8ff");
            ctx.set_font("9px monospace");
            let _ = ctx.fill_text(&a.stat.fmt_val(a.value), 268.0, ay);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn draw_stash(g: &Exile98, ctx: &CanvasRenderingContext2d) {
    draw_modal_bg(ctx, &format!("倉庫 STASH ({}/24)", g.stash.len()), "↑↓:選択  Enter/E:バックパックへ取出  Esc:閉じる");
    for (i, item) in g.stash.iter().enumerate().take(12) {
        let y = 84.0 + i as f64 * 19.0;
        if i == g.stash_cursor {
            ctx.set_fill_style_str("#253359");
            ctx.fill_rect(34.0, y - 12.0, 560.0, 17.0);
        }
        ctx.set_fill_style_str(item.rarity.color());
        ctx.set_font("11px monospace");
        let _ = ctx.fill_text(&format!("[{}] {}  (Lv.{})", item.slot.label(), item.name, item.level), 42.0, y);
    }
}

#[cfg(target_arch = "wasm32")]
fn draw_skills(g: &Exile98, ctx: &CanvasRenderingContext2d) {
    draw_modal_bg(ctx, "スキルジェム & サポートリンク (K)", "↑↓:スロット  ←→:枠移動  Enter/Space:ジェム切替  Esc:閉じる");
    let keys = ["Z", "C", "V", "F"];
    for i in 0..4 {
        let y = 86.0 + i as f64 * 54.0;
        let slot = &g.skills[i];
        let eff = calc_skill_stats(slot);
        let row_sel = i == g.skill_cursor;
        // Active slot
        ctx.set_fill_style_str(if row_sel && g.link_cursor == 0 { "#283966" } else { "#141a2c" });
        ctx.fill_rect(34.0, y, 160.0, 42.0);
        ctx.set_stroke_style_str(slot.skill.color());
        ctx.set_line_width(if row_sel && g.link_cursor == 0 { 2.5 } else { 1.0 });
        ctx.stroke_rect(34.0, y, 160.0, 42.0);
        ctx.set_fill_style_str(slot.skill.color());
        ctx.set_font("bold 12px monospace");
        let _ = ctx.fill_text(&format!("[{}] {}", keys[i], slot.skill.jp()), 44.0, y + 19.0);
        ctx.set_fill_style_str("#b0bad6");
        ctx.set_font("9px monospace");
        let _ = ctx.fill_text(&format!("威力{:.0}% MP{:.0} CD{:.2}s", eff.dmg_mult * 100.0, eff.mp_cost, eff.cooldown), 44.0, y + 34.0);

        // 3 linked support sockets
        for s in 0..3 {
            let sx = 224.0 + s as f64 * 126.0;
            // Link line
            ctx.set_stroke_style_str("#6c82bd");
            ctx.set_line_width(2.0);
            ctx.begin_path();
            ctx.move_to(sx - 30.0, y + 21.0);
            ctx.line_to(sx, y + 21.0);
            ctx.stroke();

            let sel = row_sel && g.link_cursor == s + 1;
            ctx.set_fill_style_str(if sel { "#283966" } else { "#141a2c" });
            ctx.fill_rect(sx, y + 3.0, 96.0, 36.0);
            let sup = slot.supports[s];
            ctx.set_stroke_style_str(if sel { "#ffdf5c" } else { sup.map(|x| x.color()).unwrap_or("#3b4b75") });
            ctx.stroke_rect(sx, y + 3.0, 96.0, 36.0);
            ctx.set_font("bold 11px monospace");
            if let Some(sp) = sup {
                ctx.set_fill_style_str(sp.color());
                let _ = ctx.fill_text(sp.short(), sx + 10.0, y + 20.0);
                ctx.set_fill_style_str("#b0bad6");
                ctx.set_font("8px monospace");
                let _ = ctx.fill_text(sp.desc(), sx + 6.0, y + 33.0);
            } else {
                ctx.set_fill_style_str("#545e75");
                let _ = ctx.fill_text("(空ソケット)", sx + 10.0, y + 25.0);
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn draw_passives(g: &Exile98, ctx: &CanvasRenderingContext2d) {
    draw_modal_bg(
        ctx,
        &format!("パッシブスキルツリー (残りポイント: {})", g.passive_points),
        "矢印/WASD:移動  Enter/Space:取得  Esc/P:閉じる",
    );
    // Edges
    for n in &PASSIVE_NODES {
        for &nb in n.neighbors {
            if nb <= n.id { continue; }
            let m = &PASSIVE_NODES[nb];
            let both = g.allocated_nodes.contains(&n.id) && g.allocated_nodes.contains(&m.id);
            ctx.set_stroke_style_str(if both { "#ffdf5c" } else { "#36466d" });
            ctx.set_line_width(if both { 2.5 } else { 1.2 });
            ctx.begin_path();
            ctx.move_to(n.x, n.y);
            ctx.line_to(m.x, m.y);
            ctx.stroke();
        }
    }
    // Nodes
    for n in &PASSIVE_NODES {
        let taken = g.allocated_nodes.contains(&n.id);
        let avail = can_allocate_node(&g.allocated_nodes, n.id);
        let sel = n.id == g.tree_cursor;
        let r = match n.kind {
            NodeKind::Keystone => 10.0,
            NodeKind::Notable | NodeKind::Origin => 8.0,
            NodeKind::Small => 5.5,
        };
        ctx.set_fill_style_str(if taken { n.color } else if avail { "#2f406b" } else { "#141a2b" });
        ctx.begin_path();
        let _ = ctx.arc(n.x, n.y, r, 0.0, std::f64::consts::TAU);
        ctx.fill();
        ctx.set_stroke_style_str(if sel { "#ffffff" } else if taken { "#ffdf5c" } else { n.color });
        ctx.set_line_width(if sel { 2.8 } else { 1.2 });
        ctx.stroke();
    }
    // Selected node info
    let cur = &PASSIVE_NODES[g.tree_cursor];
    ctx.set_fill_style_str("#141a2e");
    ctx.fill_rect(34.0, 292.0, 572.0, 26.0);
    ctx.set_fill_style_str(cur.color);
    ctx.set_font("bold 11px monospace");
    let st_lbl = if g.allocated_nodes.contains(&cur.id) {
        "[取得済]"
    } else if can_allocate_node(&g.allocated_nodes, cur.id) {
        "[取得可]"
    } else {
        "[未接続]"
    };
    let _ = ctx.fill_text(&format!("{} {} — {}", cur.name, st_lbl, cur.desc), 44.0, 309.0);
}

#[cfg(target_arch = "wasm32")]
fn draw_waypoint(g: &Exile98, ctx: &CanvasRenderingContext2d) {
    draw_modal_bg(ctx, "転送陣 WAYPOINT", "↑↓:ゾーン選択  Enter/E:移動  Esc:閉じる");
    for (i, z) in g.unlocked_zones.iter().enumerate() {
        let y = 92.0 + i as f64 * 34.0;
        let sel = i == g.wp_cursor;
        ctx.set_fill_style_str(if sel { "#253359" } else { "#141a2c" });
        ctx.fill_rect(48.0, y - 20.0, 540.0, 28.0);
        ctx.set_stroke_style_str(if sel { "#66d9ff" } else { "#3b4b75" });
        ctx.stroke_rect(48.0, y - 20.0, 540.0, 28.0);
        ctx.set_fill_style_str("#ffffff");
        ctx.set_font("bold 12px monospace");
        let cleared = if g.cleared_bosses.contains(z) { " [BOSS撃破済]" } else { "" };
        let _ = ctx.fill_text(&format!("{} (推奨Lv.{}){}", z.title(), z.recommended_lv(), cleared), 62.0, y - 2.0);
    }
}

#[cfg(target_arch = "wasm32")]
fn draw_atlas_device(g: &Exile98, ctx: &CanvasRenderingContext2d) {
    draw_modal_bg(ctx, "エンドゲーム地図装置 ATLAS MAP DEVICE", "↑↓:Tier選択  Enter/E:地図を開く  Esc:閉じる");
    for i in 0..5 {
        let tier = g.atlas_tier + i as u32;
        let y = 92.0 + i as f64 * 36.0;
        let sel = i == g.atlas_cursor;
        ctx.set_fill_style_str(if sel { "#2f2454" } else { "#141a2c" });
        ctx.fill_rect(48.0, y - 20.0, 540.0, 30.0);
        ctx.set_stroke_style_str(if sel { "#c084fc" } else { "#3b4b75" });
        ctx.stroke_rect(48.0, y - 20.0, 540.0, 30.0);
        ctx.set_fill_style_str("#e0c3ff");
        ctx.set_font("bold 12px monospace");
        let _ = ctx.fill_text(
            &format!("星界の地図 Tier {}  —  敵強化 +{}% / レア・オーブ発見 +{}%", tier, tier * 35, tier * 25),
            62.0,
            y - 1.0,
        );
    }
}

#[cfg(target_arch = "wasm32")]
fn draw_full_minimap(g: &Exile98, ctx: &CanvasRenderingContext2d) {
    draw_modal_bg(ctx, &format!("{} — 全体マップ", g.map.kind.title()), "Tab / Esc: 閉じる");
    draw_minimap_box(g, ctx, 64.0, 66.0, 512.0, 244.0);
}
