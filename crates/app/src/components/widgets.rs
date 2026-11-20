//! Small building blocks shared by the tabs: icons, state pills, work item type icons,
//! avatars (ADO profile pictures over initials), the "assign to me" disc, dates, and work item
//! IDs with a copy button.

use dioxus::prelude::*;
use kanban_core::card::Person;
use kanban_core::{CardId, StateCategory};
use time::Date;

use crate::components::avatars::avatar_src;
use crate::components::icons;
use crate::services;
use crate::state::use_app;

#[component]
pub fn Icon(svg: &'static str) -> Element {
    rsx! {
        span { class: "ico", dangerous_inner_html: svg }
    }
}

thread_local! {
    /// Kept for the app's lifetime: on X11 the clipboard's content is served by its owner, so a
    /// dropped `Clipboard` could take the copied text with it.
    static CLIPBOARD: std::cell::RefCell<Option<arboard::Clipboard>> =
        const { std::cell::RefCell::new(None) };
}

/// Puts `text` on the OS clipboard. `navigator.clipboard` isn't available to the webview's
/// custom-protocol page on every platform, so this goes through the OS directly.
pub fn copy_text(text: &str) -> bool {
    CLIPBOARD.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            match arboard::Clipboard::new() {
                Ok(c) => *slot = Some(c),
                Err(e) => {
                    tracing::warn!(error = %e, "no clipboard");
                    return false;
                }
            }
        }
        let Some(c) = slot.as_mut() else { return false };
        c.set_text(text)
            .inspect_err(|e| tracing::warn!(error = %e, "couldn't copy"))
            .is_ok()
    })
}

/// A work item ID (`#` in front when `hash`) followed by a small button that copies the plain
/// number. The button shows while its row, card or panel is hovered, or when focused, and turns
/// into a tick for a moment after copying. Clicking it never opens or drags what it sits in.
#[component]
pub fn CopyId(id: CardId, #[props(default)] hash: bool) -> Element {
    let mut copied = use_signal(|| false);
    let tip = if copied() { "Copied" } else { "Copy ID" };
    rsx! {
        span { class: "id-copy",
            span { class: "id selectable", if hash { "#" } "{id}" }
            button {
                class: if copied() { "copy-id done" } else { "copy-id" },
                r#type: "button",
                draggable: "false",
                aria_label: "Copy ID {id}",
                "data-tip": "{tip}",
                onclick: move |e| {
                    e.stop_propagation();
                    if copy_text(&id.to_string()) {
                        copied.set(true);
                        spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                            copied.set(false);
                        });
                    }
                },
                Icon { svg: if copied() { icons::CHECK_14 } else { icons::COPY } }
            }
        }
    }
}

/// CSS-friendly slug of a state name (`TEST-FAILED` → `test-failed`).
pub fn slug(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

/// A state with its ADO `color` (hex without `#`).
#[component]
pub fn StatePill(state: String, category: StateCategory, color: String) -> Element {
    let class = format!("pill c-{} s-{}", category.as_str(), slug(&state));
    rsx! {
        span { class: "{class}", style: "--sc: #{color}", i {} "{state}" }
    }
}

#[component]
pub fn Avatar(
    person: Person,
    #[props(default)] large: bool,
    #[props(default)] small: bool,
) -> Element {
    // The descriptor whose image failed to load.
    let mut failed = use_signal(|| None::<String>);
    let initials = person.initials();
    let class = if large {
        "av lg"
    } else if small {
        "av sm"
    } else {
        "av"
    };
    let src = person
        .descriptor
        .clone()
        .filter(|d| failed.read().as_ref() != Some(d));
    rsx! {
        span { class: "{class}", "data-tip": "{person.display_name}", aria_label: "Assigned to {person.display_name}",
            "{initials}"
            if let Some(d) = src {
                img {
                    src: avatar_src(&d),
                    alt: "",
                    draggable: "false",
                    onerror: move |_| failed.set(Some(d.clone())),
                }
            }
        }
    }
}

/// Avatar when assigned, otherwise a dashed disc that assigns the item to the signed-in user.
#[component]
pub fn Assignee(id: CardId, person: Option<Person>, title: String) -> Element {
    let st = use_app();
    match person {
        Some(p) => rsx! { Avatar { person: p } },
        None => {
            rsx! {
                button {
                    class: "assign",
                    r#type: "button",
                    "data-tip": "Assign to me",
                    aria_label: "Assign {title} to me",
                    draggable: "false",
                    onclick: move |e| {
                        e.stop_propagation();
                        services::assign_to_me(st, id);
                    },
                    span { class: "disc", Icon { svg: icons::ASSIGN } }
                }
            }
        }
    }
}

pub fn today() -> Date {
    time::OffsetDateTime::now_local()
        .unwrap_or_else(|_| time::OffsetDateTime::now_utc())
        .date()
}

/// `20 Nov` this year, `20 Nov 2027` otherwise.
pub fn short_date(d: Date) -> String {
    let month = kanban_core::timeline::short_month(d.month());
    if d.year() == today().year() {
        format!("{} {month}", d.day())
    } else {
        format!("{} {month} {}", d.day(), d.year())
    }
}

/// Target date. When it is past and the item is still open, it turns amber and says how late
/// it is ("2 days late"), so the warning doesn't rely on colour.
#[component]
pub fn DateLabel(
    date: Option<Date>,
    #[props(default)] open: bool,
    /// Late: only "N days late" (the date moves to the tooltip). For the kanban's cards.
    #[props(default)]
    compact: bool,
) -> Element {
    let Some(d) = date else {
        return rsx! {};
    };
    let days_late = (today() - d).whole_days();
    let late = open && days_late > 0;
    let class = if late { "date late" } else { "date" };
    let text = short_date(d);
    let late_text = match days_late {
        1 => "1 day late".to_owned(),
        n => format!("{n} days late"),
    };
    if late && compact {
        return rsx! {
            span { class: "{class}", "data-tip": "Target date {text}",
                Icon { svg: icons::CALENDAR }
                span { class: "sr-only", "Target date {text}: " }
                "{late_text}"
            }
        };
    }
    rsx! {
        span { class: "{class}", "data-tip": if late { "Overdue" } else { "Target date" },
            Icon { svg: icons::CALENDAR }
            span { class: "sr-only", "Target date: " }
            "{text}"
            if late { span { class: "late-by", "· {late_text}" } }
        }
    }
}

/// A work item type's icon. `src` is Azure DevOps's own icon in the type colour (a `data:` URI,
/// shown as an image so its SVG can't run anything); without it the app draws `icon` (the ADO
/// icon id, `icon_book`, …) itself, and unknown ids show a coloured dot. `color` is the type
/// colour without `#`.
#[component]
pub fn TypeIcon(
    icon: Option<String>,
    src: Option<String>,
    color: String,
    label: String,
) -> Element {
    if let Some(src) = src {
        return rsx! {
            span { class: "ty ado", role: "img", aria_label: "{label}", "data-tip": "{label}",
                img { src: "{src}", alt: "", draggable: "false" }
            }
        };
    }
    let svg = icon.as_deref().and_then(icons::type_icon);
    let class = if svg.is_some() { "ty" } else { "ty dot" };
    rsx! {
        span { class: "{class}", style: "--tc: #{color}", role: "img", aria_label: "{label}", "data-tip": "{label}",
            if let Some(svg) = svg { span { class: "ico", dangerous_inner_html: svg } }
        }
    }
}
