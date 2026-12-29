//! Preloaded static PNG sprites generated once via Pollinations.ai (black-forest-labs/flux.1-schnell).
//! Zero runtime API calls — works offline via PWA and falls back gracefully while loading.

#[cfg(target_arch = "wasm32")]
use web_sys::{CanvasRenderingContext2d, HtmlImageElement};

#[cfg(target_arch = "wasm32")]
pub struct SpriteBank {
    // Ver.2 ROGUE-98 NEO (PC-98 16-color pixel art)
    pub neo_hero: HtmlImageElement,
    pub neo_slime: HtmlImageElement,
    pub neo_goblin: HtmlImageElement,
    pub neo_skeleton: HtmlImageElement,
    pub neo_mage: HtmlImageElement,
    pub neo_dragon: HtmlImageElement,
    // Ver.3 ACTION-98 (Path of Exile 2–inspired dark fantasy)
    pub arpg_hero: HtmlImageElement,
    pub arpg_slime: HtmlImageElement,
    pub arpg_knight: HtmlImageElement,
    pub arpg_mage: HtmlImageElement,
    pub arpg_boss: HtmlImageElement,
    // WIZ-98 (Classic PC-98 Wizardry-style monster portraits)
    pub wiz_slime: HtmlImageElement,
    pub wiz_goblin: HtmlImageElement,
    pub wiz_skeleton: HtmlImageElement,
    pub wiz_wraith: HtmlImageElement,
    pub wiz_mage: HtmlImageElement,
    pub wiz_dragon: HtmlImageElement,
    // EXILE-98 v2 dedicated biome floor textures (seamless 256x256)
    pub exile_bg_camp: HtmlImageElement,
    pub exile_bg_ruins: HtmlImageElement,
    pub exile_bg_crystal: HtmlImageElement,
    pub exile_bg_obsidian: HtmlImageElement,
    pub exile_bg_atlas: HtmlImageElement,
    // EXILE-98 v2 dedicated player class sprites
    pub exile_warrior: HtmlImageElement,
    pub exile_ranger: HtmlImageElement,
    pub exile_sorceress: HtmlImageElement,
    // EXILE-98 v2 dedicated enemy archetype sprites
    pub exile_blight: HtmlImageElement,
    pub exile_knight: HtmlImageElement,
    pub exile_cultist: HtmlImageElement,
    pub exile_golem: HtmlImageElement,
    pub exile_boss: HtmlImageElement,
    // EXILE-98 v2 dedicated weapon slash & nova VFX (alpha-keyed on transparent bg)
    pub exile_slash_arc: HtmlImageElement,
    pub exile_slash_cleave: HtmlImageElement,
    pub exile_slash_frost: HtmlImageElement,
    pub exile_ring_nova: HtmlImageElement,
}

#[cfg(target_arch = "wasm32")]
impl SpriteBank {
    fn load(path: &str) -> HtmlImageElement {
        let img = HtmlImageElement::new().expect("create HtmlImageElement");
        img.set_src(path);
        img
    }

    pub fn new() -> Self {
        Self {
            neo_hero: Self::load("sprites/neo_hero.png"),
            neo_slime: Self::load("sprites/neo_slime.png"),
            neo_goblin: Self::load("sprites/neo_goblin.png"),
            neo_skeleton: Self::load("sprites/neo_skeleton.png"),
            neo_mage: Self::load("sprites/neo_mage.png"),
            neo_dragon: Self::load("sprites/neo_dragon.png"),
            arpg_hero: Self::load("sprites/arpg_hero.png"),
            arpg_slime: Self::load("sprites/arpg_slime.png"),
            arpg_knight: Self::load("sprites/arpg_knight.png"),
            arpg_mage: Self::load("sprites/arpg_mage.png"),
            arpg_boss: Self::load("sprites/arpg_boss.png"),
            wiz_slime: Self::load("sprites/wiz_slime.png"),
            wiz_goblin: Self::load("sprites/wiz_goblin.png"),
            wiz_skeleton: Self::load("sprites/wiz_skeleton.png"),
            wiz_wraith: Self::load("sprites/wiz_wraith.png"),
            wiz_mage: Self::load("sprites/wiz_mage.png"),
            wiz_dragon: Self::load("sprites/wiz_dragon.png"),
            exile_bg_camp: Self::load("sprites/exile_bg_camp.png"),
            exile_bg_ruins: Self::load("sprites/exile_bg_ruins.png"),
            exile_bg_crystal: Self::load("sprites/exile_bg_crystal.png"),
            exile_bg_obsidian: Self::load("sprites/exile_bg_obsidian.png"),
            exile_bg_atlas: Self::load("sprites/exile_bg_atlas.png"),
            exile_warrior: Self::load("sprites/exile_warrior.png"),
            exile_ranger: Self::load("sprites/exile_ranger.png"),
            exile_sorceress: Self::load("sprites/exile_sorceress.png"),
            exile_blight: Self::load("sprites/exile_blight.png"),
            exile_knight: Self::load("sprites/exile_knight.png"),
            exile_cultist: Self::load("sprites/exile_cultist.png"),
            exile_golem: Self::load("sprites/exile_golem.png"),
            exile_boss: Self::load("sprites/exile_boss.png"),
            exile_slash_arc: Self::load("sprites/exile_slash_arc.png"),
            exile_slash_cleave: Self::load("sprites/exile_slash_cleave.png"),
            exile_slash_frost: Self::load("sprites/exile_slash_frost.png"),
            exile_ring_nova: Self::load("sprites/exile_ring_nova.png"),
        }
    }

    /// Draws an image centered horizontally & bottom-aligned at `(cx, bottom_y)` if loaded.
    /// Returns `true` if drawn, `false` if still loading.
    pub fn draw_sprite(
        ctx: &CanvasRenderingContext2d,
        img: &HtmlImageElement,
        cx: f64,
        bottom_y: f64,
        w: f64,
        h: f64,
        pixelated: bool,
    ) -> bool {
        if !img.complete() || img.natural_width() == 0 {
            return false;
        }
        ctx.set_image_smoothing_enabled(!pixelated);
        let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
            img,
            cx - w * 0.5,
            bottom_y - h,
            w,
            h,
        );
        true
    }

    /// Draws a sprite centered horizontally & bottom-aligned at `(cx, bottom_y)` with optional horizontal flip.
    pub fn draw_sprite_ex(
        ctx: &CanvasRenderingContext2d,
        img: &HtmlImageElement,
        cx: f64,
        bottom_y: f64,
        w: f64,
        h: f64,
        flip_x: bool,
    ) -> bool {
        if !img.complete() || img.natural_width() == 0 {
            return false;
        }
        ctx.set_image_smoothing_enabled(true);
        ctx.save();
        let _ = ctx.translate(cx, bottom_y);
        if flip_x {
            let _ = ctx.scale(-1.0, 1.0);
        }
        let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(img, -w * 0.5, -h, w, h);
        ctx.restore();
        true
    }

    /// Draws a VFX image centered at `(cx, cy)`, rotated by `angle` radians, with additive `"lighter"` blending.
    pub fn draw_vfx_rotated(
        ctx: &CanvasRenderingContext2d,
        img: &HtmlImageElement,
        cx: f64,
        cy: f64,
        w: f64,
        h: f64,
        angle: f64,
        alpha: f64,
    ) -> bool {
        if !img.complete() || img.natural_width() == 0 {
            return false;
        }
        ctx.save();
        let _ = ctx.set_global_composite_operation("lighter");
        ctx.set_global_alpha(alpha.clamp(0.0, 1.0));
        ctx.set_image_smoothing_enabled(true);
        let _ = ctx.translate(cx, cy);
        let _ = ctx.rotate(angle);
        let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
            img,
            -w * 0.5,
            -h * 0.5,
            w,
            h,
        );
        ctx.restore();
        true
    }

    /// Draws a repeating world-locked sub-rectangle of a seamless texture onto `(dx, dy, dw, dh)`.
    pub fn draw_tile_subrect(
        ctx: &CanvasRenderingContext2d,
        img: &HtmlImageElement,
        sx: f64,
        sy: f64,
        sw: f64,
        sh: f64,
        dx: f64,
        dy: f64,
        dw: f64,
        dh: f64,
    ) -> bool {
        if !img.complete() || img.natural_width() == 0 {
            return false;
        }
        let _ = ctx.draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            img, sx, sy, sw, sh, dx, dy, dw, dh,
        );
        true
    }
}
