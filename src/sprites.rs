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
}
