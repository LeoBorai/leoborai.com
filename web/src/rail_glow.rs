//! Mesh + gold glow on the side rails (xl screens and up), canvas `#rail-glow`.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::Array;
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, MouseEvent, MutationObserver, MutationObserverInit};

use crate::dom::*;

const SIZE: f64 = 28.0; // must match the 56px tile (2x2 cells) of `.grid-background`
const CONTENT_HALF: f64 = 640.0; // content half-width (max-w-7xl = 80rem)
const MIN_WIDTH: f64 = 1280.0; // rails only exist from the `xl` breakpoint up
const RADIUS: f64 = 110.0;
const DECAY: f32 = 0.93;
const GOLD: &str = "255, 170, 30";

type Pt = (f64, f64);

struct Rail {
    ox: f64,
    width: f64,
    cols: usize,
    heat: Vec<f32>,
}

#[derive(Default)]
struct State {
    width: f64,
    height: f64,
    rows: usize,
    rails: Vec<Rail>,
}

fn triangle(ox: f64, col: usize, row: usize, k: usize) -> [Pt; 3] {
    let x = ox + col as f64 * SIZE;
    let y = row as f64 * SIZE;
    let (a, b, c, d) = ((x, y), (x + SIZE, y), (x + SIZE, y + SIZE), (x, y + SIZE));
    if (col + row) % 2 == 0 {
        if k == 0 { [a, b, c] } else { [a, c, d] }
    } else if k == 0 {
        [a, b, d]
    } else {
        [b, c, d]
    }
}

fn centroid(p: &[Pt; 3]) -> Pt {
    ((p[0].0 + p[1].0 + p[2].0) / 3.0, (p[0].1 + p[1].1 + p[2].1) / 3.0)
}

fn resize(s: &mut State, canvas: &HtmlCanvasElement, ctx: &CanvasRenderingContext2d) {
    let (w, h) = viewport();
    s.width = w;
    s.height = h;
    fit_canvas(canvas, ctx, w, h);

    s.rows = (h / SIZE).ceil() as usize;
    let rail_width = (w / 2.0 - CONTENT_HALF + 1.0).max(0.0);
    let cols = (rail_width / SIZE).ceil() as usize;
    let rows = s.rows;
    let make = |ox: f64| Rail {
        ox,
        width: rail_width,
        cols,
        heat: vec![0.0; cols * rows * 2],
    };
    // right rail starts after its 1px left border
    s.rails = if w >= MIN_WIDTH {
        vec![make(0.0), make(w - rail_width + 1.0)]
    } else {
        Vec::new()
    };
}

fn draw_mesh(ctx: &CanvasRenderingContext2d, rail: &Rail, rows: usize) {
    let (ox, cols) = (rail.ox, rail.cols);
    ctx.begin_path();
    for col in 0..=cols {
        let x = ox + col as f64 * SIZE + 0.5;
        ctx.move_to(x, 0.0);
        ctx.line_to(x, rows as f64 * SIZE);
    }
    for row in 0..=rows {
        let y = row as f64 * SIZE + 0.5;
        ctx.move_to(ox, y);
        ctx.line_to(ox + cols as f64 * SIZE, y);
    }
    for row in 0..rows {
        for col in 0..cols {
            let x = ox + col as f64 * SIZE + 0.5;
            let y = row as f64 * SIZE + 0.5;
            if (col + row) % 2 == 0 {
                ctx.move_to(x, y);
                ctx.line_to(x + SIZE, y + SIZE);
            } else {
                ctx.move_to(x + SIZE, y);
                ctx.line_to(x, y + SIZE);
            }
        }
    }
    ctx.set_stroke_style_str(if is_dark() { "rgba(255, 255, 255, 0.06)" } else { "rgba(0, 0, 0, 0.07)" });
    ctx.set_line_width(1.0);
    ctx.stroke();
}

fn draw(s: &mut State, ctx: &CanvasRenderingContext2d) -> bool {
    ctx.clear_rect(0.0, 0.0, s.width, s.height);
    let (height, rows) = (s.height, s.rows);
    let mut alive = false;

    for rail in s.rails.iter_mut() {
        ctx.save();
        ctx.begin_path();
        ctx.rect(rail.ox, 0.0, rail.width, height);
        ctx.clip();
        draw_mesh(ctx, rail, rows);

        for i in 0..rail.heat.len() {
            let v = rail.heat[i];
            if v < 0.02 {
                rail.heat[i] = 0.0;
                continue;
            }
            alive = true;

            let cell = i >> 1;
            let pts = triangle(rail.ox, cell % rail.cols, cell / rail.cols, i & 1);
            let (cx, _) = centroid(&pts);
            if cx < rail.ox || cx > rail.ox + rail.width {
                rail.heat[i] = 0.0;
                continue;
            }

            ctx.begin_path();
            for (n, (px, py)) in pts.iter().enumerate() {
                if n == 0 {
                    ctx.move_to(px + 0.5, py + 0.5);
                } else {
                    ctx.line_to(px + 0.5, py + 0.5);
                }
            }
            ctx.close_path();
            ctx.set_stroke_style_str(&format!("rgba({GOLD}, {:.3})", (v * 1.2).min(1.0)));
            ctx.set_line_width(1.5);
            ctx.set_line_join("round");
            ctx.stroke();
            rail.heat[i] = v * DECAY;
        }
        ctx.restore();
    }
    alive
}

pub fn init() {
    let Some(canvas) = qs("#rail-glow").and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok()) else {
        return;
    };
    let Some(ctx) = context_2d(&canvas) else {
        return;
    };

    let state = Rc::new(RefCell::new(State::default()));
    let frames = {
        let (state, ctx) = (state.clone(), ctx.clone());
        Frames::new(move || draw(&mut state.borrow_mut(), &ctx))
    };

    resize(&mut state.borrow_mut(), &canvas, &ctx);
    frames.run_now();

    {
        let (state, canvas, ctx, frames) = (state.clone(), canvas.clone(), ctx.clone(), frames.clone());
        on::<web_sys::Event>(&window(), "resize", move |_| {
            resize(&mut state.borrow_mut(), &canvas, &ctx);
            frames.run_now();
        });
    }

    if !reduced_motion() {
        let (state, frames) = (state.clone(), frames.clone());
        on_passive::<MouseEvent>(&window(), "pointermove", move |e| {
            let (px, py) = (e.client_x() as f64, e.client_y() as f64);
            let mut s = state.borrow_mut();
            let (rows, _) = (s.rows, ());

            for rail in s.rails.iter_mut() {
                if px < rail.ox - RADIUS || px > rail.ox + rail.width + RADIUS {
                    continue;
                }
                let (ox, cols) = (rail.ox, rail.cols as i64);
                let c0 = (((px - RADIUS - ox) / SIZE).floor() as i64).max(0);
                let c1 = (((px + RADIUS - ox) / SIZE).floor() as i64).min(cols - 1);
                let r0 = (((py - RADIUS) / SIZE).floor() as i64).max(0);
                let r1 = (((py + RADIUS) / SIZE).floor() as i64).min(rows as i64 - 1);

                for row in r0..=r1 {
                    for col in c0..=c1 {
                        for k in 0..2usize {
                            let (cx, cy) = centroid(&triangle(ox, col as usize, row as usize, k));
                            let falloff = 1.0 - (cx - px).hypot(cy - py) / RADIUS;
                            if falloff <= 0.0 {
                                continue;
                            }
                            let i = (row as usize * rail.cols + col as usize) * 2 + k;
                            rail.heat[i] = rail.heat[i].max((falloff * (0.5 + rand() * 0.5)) as f32);
                        }
                    }
                }
            }
            drop(s);
            frames.kick();
        });
    }

    // redraw the mesh when the theme class toggles
    let redraw = Closure::<dyn FnMut()>::new(move || frames.run_now());
    if let Ok(observer) = MutationObserver::new(redraw.as_ref().unchecked_ref()) {
        let init = MutationObserverInit::new();
        init.set_attributes(true);
        init.set_attribute_filter(&Array::of1(&"class".into()));
        let _ = observer.observe_with_options(&root(), &init);
    }
    redraw.forget();
}
