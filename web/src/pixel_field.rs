//! Glyphs that light up under the pointer (hero canvas `#pixel-field`).

use std::cell::RefCell;
use std::rc::Rc;

use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, MouseEvent};
use wasm_bindgen::JsCast;

use crate::dom::*;

const CELL: f64 = 14.0; // cell edge in CSS px; one monospace glyph per cell
const RADIUS: i32 = 5; // pointer influence radius in cells
const GLYPHS: &[char] = &[
    '0', '1', '{', '}', '[', ']', '<', '>', '(', ')', '/', '\\', '|', '=', '+', '-', '*', '#', '$', '%', '&', ';',
    ':', '~', '^', '?', '!', '_',
];
const DECAY: f32 = 0.93;

fn random_glyph() -> char {
    GLYPHS[(rand() * GLYPHS.len() as f64) as usize % GLYPHS.len()]
}

#[derive(Default)]
struct State {
    cols: usize,
    rows: usize,
    width: f64,
    height: f64,
    heat: Vec<f32>,
    glyphs: Vec<char>,
    font: String,
    color: String,
}

/// `#rrggbb` -> `r g b` for `rgb(r g b / a)`.
fn accent_rgb(canvas: &HtmlCanvasElement) -> String {
    let value = window()
        .get_computed_style(canvas)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value("--color-accent").ok())
        .unwrap_or_default();
    let hex = value.trim().trim_start_matches('#');
    let channel = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
    match (channel(0), channel(2), channel(4)) {
        (Some(r), Some(g), Some(b)) if hex.len() == 6 => format!("{r} {g} {b}"),
        _ => "157 111 212".to_string(),
    }
}

fn resize(state: &mut State, canvas: &HtmlCanvasElement, ctx: &CanvasRenderingContext2d) {
    let (vw, vh) = viewport();
    state.width = vw;
    state.height = vh * 0.85;
    state.cols = (state.width / CELL).ceil() as usize;
    state.rows = (state.height / CELL).ceil() as usize;
    fit_canvas(canvas, ctx, state.width, state.height);
    state.heat = vec![0.0; state.cols * state.rows];
    state.glyphs = (0..state.cols * state.rows).map(|_| random_glyph()).collect();

    let mono = window()
        .get_computed_style(canvas)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value("--font-mono").ok())
        .map(|f| f.trim().to_string())
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| "monospace".to_string());
    state.font = format!("{}px {mono}", CELL - 2.0);
    state.color = accent_rgb(canvas);
}

pub fn init() {
    let Some(canvas) = qs("#pixel-field").and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok()) else {
        return;
    };
    let Some(ctx) = context_2d(&canvas) else {
        return;
    };
    if reduced_motion() {
        return;
    }

    let state = Rc::new(RefCell::new(State::default()));
    resize(&mut state.borrow_mut(), &canvas, &ctx);

    let frames = {
        let (state, ctx) = (state.clone(), ctx.clone());
        Frames::new(move || {
            let mut s = state.borrow_mut();
            ctx.clear_rect(0.0, 0.0, s.width, s.height);
            ctx.set_font(&s.font);
            ctx.set_text_align("center");
            ctx.set_text_baseline("middle");
            let mut alive = false;

            for i in 0..s.heat.len() {
                let v = s.heat[i];
                if v < 0.02 {
                    s.heat[i] = 0.0;
                    continue;
                }
                alive = true;
                if rand() < 0.12 {
                    s.glyphs[i] = random_glyph();
                }
                ctx.set_fill_style_str(&format!("rgb({} / {:.3})", s.color, (v * 0.9).min(1.0)));
                let (x, y) = ((i % s.cols) as f64 * CELL + CELL / 2.0, (i / s.cols) as f64 * CELL + CELL / 2.0);
                let _ = ctx.fill_text(&s.glyphs[i].to_string(), x, y);
                s.heat[i] = v * DECAY;
            }
            alive
        })
    };

    {
        let (state, canvas, ctx) = (state.clone(), canvas.clone(), ctx.clone());
        on::<web_sys::Event>(&window(), "resize", move |_| {
            resize(&mut state.borrow_mut(), &canvas, &ctx);
        });
    }

    {
        let canvas = canvas.clone();
        on_passive::<MouseEvent>(&window(), "pointermove", move |e| {
            let mut s = state.borrow_mut();
            let cx = (e.client_x() as f64 / CELL).floor() as i32;
            let cy = (e.client_y() as f64 / CELL).floor() as i32;

            for dy in -RADIUS..=RADIUS {
                for dx in -RADIUS..=RADIUS {
                    let (x, y) = (cx + dx, cy + dy);
                    if x < 0 || y < 0 || x as usize >= s.cols || y as usize >= s.rows {
                        continue;
                    }
                    let falloff = 1.0 - (dx as f32).hypot(dy as f32) / RADIUS as f32;
                    if falloff <= 0.0 {
                        continue;
                    }
                    let i = y as usize * s.cols + x as usize;
                    s.heat[i] = s.heat[i].max(falloff * (0.4 + rand() as f32 * 0.6));
                }
            }

            // the accent color changes with the Christmas theme: refresh it when a burst starts
            if !frames.is_pending() {
                s.color = accent_rgb(&canvas);
            }
            drop(s);
            frames.kick();
        });
    }
}
