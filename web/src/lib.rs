//! Client-side enhancements for the site, compiled to WASM by `../build.rs` and
//! lazy-loaded by the small loader in `assets/site.js` after the first render.
//! The site stays fully readable without it.

mod dom;
mod pixel_field;
mod rail_glow;
mod ui;
mod xmas;

use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
fn start() {
    ui::init();
    pixel_field::init();
    rail_glow::init();
    xmas::init();
}
