//! Thin helpers over `web-sys` shared by every feature module.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{AddEventListenerOptions, CanvasRenderingContext2d, Document, Element, EventTarget, HtmlCanvasElement, Window};

pub fn window() -> Window {
    web_sys::window().expect("no window")
}

pub fn document() -> Document {
    window().document().expect("no document")
}

pub fn root() -> Element {
    document().document_element().expect("no <html>")
}

pub fn qs(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

pub fn qsa(selector: &str) -> Vec<Element> {
    let Ok(list) = document().query_selector_all(selector) else {
        return Vec::new();
    };

    (0..list.length())
        .filter_map(|i| list.item(i))
        .filter_map(|n| n.dyn_into().ok())
        .collect()
}

pub fn is_dark() -> bool {
    root().class_list().contains("dark")
}

pub fn reduced_motion() -> bool {
    window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|m| m.matches())
}

pub fn viewport() -> (f64, f64) {
    let w = window();
    (
        w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(0.0),
        w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0),
    )
}

pub fn rand() -> f64 {
    js_sys::Math::random()
}

pub fn store_get(key: &str) -> Option<String> {
    window().local_storage().ok().flatten()?.get_item(key).ok().flatten()
}

pub fn store_set(key: &str, value: &str) {
    if let Ok(Some(storage)) = window().local_storage() {
        let _ = storage.set_item(key, value);
    }
}

/// Registers a listener that lives for the rest of the page.
pub fn on<E: JsCast + 'static>(target: &EventTarget, event: &str, mut f: impl FnMut(E) + 'static) {
    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        if let Ok(e) = e.dyn_into::<E>() {
            f(e);
        }
    });
    let _ = target.add_event_listener_with_callback(event, cb.as_ref().unchecked_ref());
    cb.forget();
}

/// Same as [`on`], but registers a passive listener.
pub fn on_passive<E: JsCast + 'static>(target: &EventTarget, event: &str, mut f: impl FnMut(E) + 'static) {
    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        if let Ok(e) = e.dyn_into::<E>() {
            f(e);
        }
    });
    let opts = AddEventListenerOptions::new();
    opts.set_passive(true);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
        event,
        cb.as_ref().unchecked_ref(),
        &opts,
    );
    cb.forget();
}

pub fn timeout(ms: i32, f: impl FnOnce() + 'static) {
    let cb = Closure::once_into_js(f);
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), ms);
}

pub fn interval(ms: i32, f: impl FnMut() + 'static) {
    let cb = Closure::<dyn FnMut()>::new(f);
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), ms);
    cb.forget();
}

pub fn context_2d(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas.get_context("2d").ok().flatten()?.dyn_into().ok()
}

/// Backs `canvas` with `w`x`h` CSS pixels at the device pixel ratio and scales the context to match.
pub fn fit_canvas(canvas: &HtmlCanvasElement, ctx: &CanvasRenderingContext2d, w: f64, h: f64) {
    let dpr = window().device_pixel_ratio();
    canvas.set_width((w * dpr).ceil() as u32);
    canvas.set_height((h * dpr).ceil() as u32);
    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
}

/// On-demand `requestAnimationFrame` loop: `draw` returns whether another frame is wanted.
#[derive(Clone)]
pub struct Frames(Rc<FramesInner>);

struct FramesInner {
    callback: RefCell<Option<Closure<dyn FnMut()>>>,
    id: Cell<Option<i32>>,
    draw: RefCell<Box<dyn FnMut() -> bool>>,
}

impl Frames {
    pub fn new(draw: impl FnMut() -> bool + 'static) -> Self {
        let inner = Rc::new(FramesInner {
            callback: RefCell::new(None),
            id: Cell::new(None),
            draw: RefCell::new(Box::new(draw)),
        });
        let weak = Rc::downgrade(&inner);
        let callback = Closure::<dyn FnMut()>::new(move || {
            if let Some(inner) = weak.upgrade() {
                inner.id.set(None);
                Frames(inner).run_now();
            }
        });
        *inner.callback.borrow_mut() = Some(callback);
        Frames(inner)
    }

    pub fn is_pending(&self) -> bool {
        self.0.id.get().is_some()
    }

    /// Schedules a frame unless one is already pending.
    pub fn kick(&self) {
        if self.is_pending() {
            return;
        }
        if let Some(cb) = self.0.callback.borrow().as_ref() {
            if let Ok(id) = window().request_animation_frame(cb.as_ref().unchecked_ref()) {
                self.0.id.set(Some(id));
            }
        }
    }

    /// Draws immediately, then schedules the next frame if `draw` asks for one.
    pub fn run_now(&self) {
        let again = (self.0.draw.borrow_mut())();
        if again {
            self.kick();
        }
    }

    pub fn cancel(&self) {
        if let Some(id) = self.0.id.take() {
            let _ = window().cancel_animation_frame(id);
        }
    }
}
