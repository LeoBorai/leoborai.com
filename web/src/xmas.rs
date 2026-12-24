//! Christmas theme: snow, looping music and the two header toggles.
//!
//! `html.xmas` / `html.xmas-season` are set by the inline head script in `main.rs`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{HtmlAudioElement, HtmlCanvasElement};

use crate::dom::*;

struct Flake {
    x: f64,
    y: f64,
    r: f64,
    vy: f64,
    sway: f64,
    amp: f64,
}

impl Flake {
    fn new(width: f64, height: f64, anywhere: bool) -> Self {
        Flake {
            x: rand() * width,
            y: if anywhere { rand() * height } else { -10.0 },
            r: 0.8 + rand() * 2.6,
            vy: 0.4 + rand() * 1.1,
            sway: rand() * std::f64::consts::TAU,
            amp: 0.3 + rand() * 0.8,
        }
    }
}

#[derive(Default)]
struct SnowData {
    width: f64,
    height: f64,
    t: f64,
    flakes: Vec<Flake>,
}

struct Snow {
    canvas: HtmlCanvasElement,
    ctx: web_sys::CanvasRenderingContext2d,
    data: Rc<RefCell<SnowData>>,
    frames: Frames,
}

thread_local! {
    static SNOW: RefCell<Option<Snow>> = const { RefCell::new(None) };
    static AUDIO: RefCell<Option<HtmlAudioElement>> = const { RefCell::new(None) };
    static WAITING: Cell<bool> = const { Cell::new(false) };
}

fn is_on() -> bool {
    root().class_list().contains("xmas")
}

fn sound_enabled() -> bool {
    store_get("xmas-sound").as_deref() != Some("0")
}

fn resize_snow(snow: &Snow) {
    let (w, h) = viewport();
    fit_canvas(&snow.canvas, &snow.ctx, w, h);
    let count = ((w * h) / 9000.0).round().min(160.0) as usize;
    let mut d = snow.data.borrow_mut();
    d.width = w;
    d.height = h;
    d.flakes = (0..count).map(|_| Flake::new(w, h, true)).collect();
}

fn start_snow() {
    if reduced_motion() || SNOW.with(|s| s.borrow().is_some()) {
        return;
    }
    let doc = document();
    let Some(canvas) = doc.create_element("canvas").ok().and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok()) else {
        return;
    };
    canvas.set_id("snow");
    let _ = canvas.set_attribute("aria-hidden", "true");
    let Some(ctx) = context_2d(&canvas) else {
        return;
    };
    if let Some(body) = doc.body() {
        let _ = body.append_child(&canvas);
    }

    let data = Rc::new(RefCell::new(SnowData::default()));
    let frames = {
        let (data, ctx) = (data.clone(), ctx.clone());
        Frames::new(move || {
            if document().hidden() {
                return false;
            }
            let mut d = data.borrow_mut();
            d.t += 0.01;
            let (w, h, t) = (d.width, d.height, d.t);
            ctx.clear_rect(0.0, 0.0, w, h);
            let dark = is_dark();
            // white flakes vanish on the light background: tint and outline them there
            ctx.set_fill_style_str(if dark { "rgba(255,255,255,0.85)" } else { "rgba(150,185,230,0.9)" });
            ctx.set_stroke_style_str("rgba(90,130,190,0.35)");
            for f in d.flakes.iter_mut() {
                f.y += f.vy;
                f.x += (t * 2.0 + f.sway).sin() * f.amp;
                if f.y > h + 10.0 {
                    *f = Flake::new(w, h, false);
                }
                if f.x < -10.0 {
                    f.x = w + 10.0;
                } else if f.x > w + 10.0 {
                    f.x = -10.0;
                }
                ctx.begin_path();
                let _ = ctx.arc(f.x, f.y, f.r, 0.0, std::f64::consts::TAU);
                ctx.fill();
                if !dark {
                    ctx.stroke();
                }
            }
            true
        })
    };

    let snow = Snow { canvas, ctx, data, frames };
    resize_snow(&snow);
    snow.frames.kick();
    SNOW.with(|s| *s.borrow_mut() = Some(snow));
}

fn stop_snow() {
    if let Some(snow) = SNOW.with(|s| s.borrow_mut().take()) {
        snow.frames.cancel();
        snow.canvas.remove();
    }
}

fn sync_audio() {
    let src = qs("meta[name=\"xmas-audio\"]").and_then(|m| m.get_attribute("content"));
    let Some(src) = src.filter(|_| is_on() && sound_enabled()) else {
        AUDIO.with(|a| {
            if let Some(audio) = a.borrow().as_ref() {
                let _ = audio.pause();
            }
        });
        return;
    };

    let audio = AUDIO.with(|a| {
        let mut a = a.borrow_mut();
        if a.is_none() {
            if let Ok(audio) = HtmlAudioElement::new_with_src(&src) {
                audio.set_loop(true);
                *a = Some(audio);
            }
        }
        a.clone()
    });
    let Some(audio) = audio else {
        return;
    };

    if let Ok(promise) = audio.play() {
        // autoplay blocked: start on the first user gesture instead
        let blocked = Closure::once(move |_: JsValue| wait_for_gesture());
        let _ = promise.catch(&blocked);
        blocked.forget();
    }
}

fn wait_for_gesture() {
    if WAITING.with(|w| w.replace(true)) {
        return;
    }

    const EVENTS: [&str; 2] = ["pointerdown", "keydown"];
    let holder: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
    let handle = holder.clone();
    let retry = Closure::<dyn FnMut()>::new(move || {
        WAITING.with(|w| w.set(false));
        if let Some(cb) = handle.borrow_mut().take() {
            let win = window();
            for event in EVENTS {
                let _ = win.remove_event_listener_with_callback(event, cb.as_ref().unchecked_ref());
            }
            // dropping a closure while it runs is unsound; leak this one-off instead
            std::mem::forget(cb);
        }
        sync_audio();
    });

    let win = window();
    for event in EVENTS {
        let _ = win.add_event_listener_with_callback(event, retry.as_ref().unchecked_ref());
    }
    *holder.borrow_mut() = Some(retry);
}

fn sync() {
    let pressed = |on: bool| if on { "true" } else { "false" };
    for btn in qsa("[data-xmas-toggle]") {
        let _ = btn.set_attribute("aria-pressed", pressed(is_on()));
    }
    for btn in qsa("[data-sound-toggle]") {
        let _ = btn.set_attribute("aria-pressed", pressed(sound_enabled()));
    }
    if is_on() {
        start_snow();
    } else {
        stop_snow();
    }
    sync_audio();
}

pub fn init() {
    on::<web_sys::Event>(&window(), "resize", |_| {
        SNOW.with(|s| {
            if let Some(snow) = s.borrow().as_ref() {
                resize_snow(snow);
            }
        });
    });

    // resume the animation when the tab becomes visible again
    on::<web_sys::Event>(&document(), "visibilitychange", |_| {
        if !document().hidden() {
            SNOW.with(|s| {
                if let Some(snow) = s.borrow().as_ref() {
                    snow.frames.kick();
                }
            });
        }
    });

    for btn in qsa("[data-xmas-toggle]") {
        on::<web_sys::Event>(&btn, "click", |_| {
            let on = root().class_list().toggle("xmas").unwrap_or(false);
            store_set("xmas", if on { "1" } else { "0" });
            sync();
        });
    }

    for btn in qsa("[data-sound-toggle]") {
        on::<web_sys::Event>(&btn, "click", |_| {
            store_set("xmas-sound", if sound_enabled() { "0" } else { "1" });
            sync();
        });
    }

    sync();
}
