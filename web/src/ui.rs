//! Theme toggle, mobile menu, local clock and "Copy as MD".

use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::prelude::*;
use web_sys::Element;

use crate::dom::*;

pub fn init() {
    theme();
    mobile_menu();
    clock();
    copy_as_md();
}

fn theme() {
    fn sync() {
        let label = if is_dark() { "Switch to light theme" } else { "Switch to dark theme" };
        for btn in qsa("[data-theme-toggle]") {
            let _ = btn.set_attribute("aria-label", label);
        }
    }

    for btn in qsa("[data-theme-toggle]") {
        on::<web_sys::Event>(&btn, "click", |_| {
            let dark = root().class_list().toggle("dark").unwrap_or(false);
            store_set("theme", if dark { "dark" } else { "light" });
            sync();
        });
    }
    sync();
}

fn mobile_menu() {
    let (Some(button), Some(menu)) = (qs("#menu-toggle"), qs("#mobile-menu")) else {
        return;
    };

    let set_menu = {
        let button = button.clone();
        let menu = menu.clone();
        move |open: bool| {
            let _ = menu.class_list().toggle_with_force("hidden", !open);
            let _ = menu.class_list().toggle_with_force("flex", open);
            let _ = button.set_attribute("aria-expanded", &open.to_string());
            let _ = button.set_attribute("aria-label", if open { "Close menu" } else { "Open menu" });
            if let Ok(Some(icon)) = button.query_selector("[data-menu-open]") {
                let _ = icon.toggle_attribute_with_force("hidden", open);
            }
            if let Ok(Some(icon)) = button.query_selector("[data-menu-close]") {
                let _ = icon.toggle_attribute_with_force("hidden", !open);
            }
        }
    };

    {
        let (menu, set_menu) = (menu.clone(), set_menu.clone());
        on::<web_sys::Event>(&button, "click", move |_| {
            set_menu(menu.class_list().contains("hidden"));
        });
    }

    if let Ok(links) = menu.query_selector_all("a") {
        for i in 0..links.length() {
            if let Some(link) = links.item(i) {
                let set_menu = set_menu.clone();
                on::<web_sys::Event>(&link, "click", move |_| set_menu(false));
            }
        }
    }
}

fn clock() {
    let Some(clock) = qs("#clock") else {
        return;
    };

    let set = |opts: &Object, key: &str, value: &str| {
        let _ = Reflect::set(opts, &key.into(), &value.into());
    };
    let opts = Object::new();
    set(&opts, "timeZone", "Europe/Berlin");
    set(&opts, "hour", "2-digit");
    set(&opts, "minute", "2-digit");
    set(&opts, "second", "2-digit");
    set(&opts, "hourCycle", "h23");
    set(&opts, "timeZoneName", "short");

    let format = js_sys::Intl::DateTimeFormat::new(&Array::of1(&"en-GB".into()), &opts).format();
    let tick = move || {
        if let Ok(text) = format.call1(&JsValue::UNDEFINED, &js_sys::Date::new_0()) {
            clock.set_text_content(text.as_string().as_deref());
        }
    };
    tick();
    interval(1000, tick);
}

fn copy_as_md() {
    for btn in qsa("[data-copy-source]") {
        let Some(source_id) = btn.get_attribute("data-copy-source") else {
            continue;
        };
        let Some(source) = document().get_element_by_id(&source_id) else {
            continue;
        };
        let label = btn.query_selector("[data-copy-label]").ok().flatten();

        on::<web_sys::Event>(&btn, "click", move |_| {
            let Some(text) = Reflect::get(&source, &"value".into()).ok().and_then(|v| v.as_string()) else {
                return;
            };
            let clipboard = Reflect::get(&window().navigator(), &"clipboard".into()).unwrap_or(JsValue::UNDEFINED);
            let Some(write) = Reflect::get(&clipboard, &"writeText".into())
                .ok()
                .and_then(|f| f.dyn_into::<Function>().ok())
            else {
                return;
            };
            let Ok(promise) = write.call1(&clipboard, &text.into()) else {
                return;
            };

            let label = label.clone();
            let done = Closure::once(move |_: JsValue| flash(label));
            let _ = js_sys::Promise::from(promise).then(&done);
            done.forget();
        });
    }
}

fn flash(label: Option<Element>) {
    let Some(label) = label else {
        return;
    };
    label.set_text_content(Some("Copied"));
    timeout(2000, move || label.set_text_content(Some("Copy as MD")));
}
