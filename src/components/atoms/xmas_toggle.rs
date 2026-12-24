use dioxus::prelude::*;

use crate::components::*;

const BTN: &str = "h-8 w-8 cursor-pointer items-center justify-center rounded-md text-neutral-500 transition-colors hover:text-neutral-900 dark:hover:text-neutral-100";

/// Button group (snowflake + speaker). Hidden by CSS unless `html.xmas-season`
/// is set (Dec 24 - Jan 1).
#[component]
pub fn XmasToggle() -> Element {
    rsx! {
        div {
            "data-xmas-group": "",
            role: "group",
            "aria-label": "Christmas theme",
            class: "items-center gap-0.5 rounded-lg bg-neutral-100/70 p-0.5 dark:bg-neutral-800/50",
            button {
                r#type: "button",
                "data-xmas-toggle": "",
                "aria-label": "Toggle Christmas theme",
                "aria-pressed": "false",
                title: "Toggle Christmas theme",
                class: "flex {BTN}",
                Icon {
                    view_box: "0 0 24 24",
                    class: "h-4 w-4",
                    fill: "none".to_string(),
                    stroke: "currentColor".to_string(),
                    stroke_width: "1.5".to_string(),
                    inner: r#"<path stroke-linecap="round" stroke-linejoin="round" d="M12 12L12 2M12 5.5L14.77 3.9M12 5.5L9.23 3.9M12 8.2L13.56 7.3M12 8.2L10.44 7.3M12 12L3.34 7M6.37 8.75L6.37 5.55M6.37 8.75L3.6 10.35M8.71 10.1L8.71 8.3M8.71 10.1L7.15 11M12 12L3.34 17M6.37 15.25L3.6 13.65M6.37 15.25L6.37 18.45M8.71 13.9L7.15 13M8.71 13.9L8.71 15.7M12 12L12 22M12 18.5L9.23 20.1M12 18.5L14.77 20.1M12 15.8L10.44 16.7M12 15.8L13.56 16.7M12 12L20.66 17M17.63 15.25L17.63 18.45M17.63 15.25L20.4 13.65M15.29 13.9L15.29 15.7M15.29 13.9L16.85 13M12 12L20.66 7M17.63 8.75L20.4 10.35M17.63 8.75L17.63 5.55M15.29 10.1L16.85 11M15.29 10.1L15.29 8.3"/>"#,
                }
            }
            button {
                r#type: "button",
                "data-sound-toggle": "",
                "aria-label": "Toggle Christmas music",
                "aria-pressed": "true",
                title: "Toggle Christmas music",
                class: "flex {BTN}",
                Icon {
                    view_box: "0 0 24 24",
                    class: "snd-on h-4 w-4",
                    fill: "none".to_string(),
                    stroke: "currentColor".to_string(),
                    stroke_width: "1.5".to_string(),
                    inner: r#"<path stroke-linecap="round" stroke-linejoin="round" d="M19.114 5.636a9 9 0 0 1 0 12.728M16.463 8.288a5.25 5.25 0 0 1 0 7.424M6.75 8.25l4.72-4.72a.75.75 0 0 1 1.28.53v15.88a.75.75 0 0 1-1.28.53l-4.72-4.72H4.51c-.88 0-1.704-.507-1.938-1.354A9.009 9.009 0 0 1 2.25 12c0-.83.112-1.633.322-2.396C2.806 8.756 3.63 8.25 4.51 8.25H6.75Z"/>"#,
                }
                Icon {
                    view_box: "0 0 24 24",
                    class: "snd-off h-4 w-4",
                    fill: "none".to_string(),
                    stroke: "currentColor".to_string(),
                    stroke_width: "1.5".to_string(),
                    inner: r#"<path stroke-linecap="round" stroke-linejoin="round" d="M17.25 9.75 19.5 12m0 0 2.25 2.25M19.5 12l2.25-2.25M19.5 12l-2.25 2.25m-10.5-6 4.72-4.72a.75.75 0 0 1 1.28.53v15.88a.75.75 0 0 1-1.28.53l-4.72-4.72H4.51c-.88 0-1.704-.507-1.938-1.354A9.009 9.009 0 0 1 2.25 12c0-.83.112-1.633.322-2.396C2.806 8.756 3.63 8.25 4.51 8.25H6.75Z"/>"#,
                }
            }
        }
    }
}
