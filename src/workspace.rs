//! The main window: the log on the left, the chosen dictation on the right.

use crate::cleanup::{self, CLEAN, LIGHT, POLISHED};
use crate::history::{Dictation, RAW};
use crate::session::{Session, SessionEvent};
use crate::settings::SettingsView;
use crate::system;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, IndexPath, Selectable as _, Sizable as _,
    TitleBar, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    list::{List, ListDelegate, ListEvent, ListItem, ListState},
    notification::Notification,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{prelude::FluentBuilder as _, *};
use jiff::{Timestamp, tz::TimeZone};
use uuid::Uuid;

struct OpenWorkspace(Option<AnyWindowHandle>);
impl Global for OpenWorkspace {}

/// Opens the workspace, or brings it forward when it is already open.
pub fn open(session: &Entity<Session>, cx: &mut App) {
    if let Some(window) = cx.try_global::<OpenWorkspace>().and_then(|open| open.0)
        && window
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        cx.activate(true);
        return;
    }
    let size = size(px(940.0), px(620.0));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size, cx))),
        window_min_size: Some(gpui_kit::size(px(720.0), px(460.0))),
        ..TitleBar::window_options()
    };
    let session = session.clone();
    let opening = gpui_kit::open_window(options, cx, move |window, cx| {
        window.set_window_title("OpenFree");
        if let Some(handle) = system::handle(window) {
            system::hide_outline(handle);
        }
        cx.new(|cx| Workspace::new(session, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok((window, _)) = opening.await {
            cx.update(|cx| {
                cx.set_global(OpenWorkspace(Some(window)));
                cx.activate(true);
            });
        }
    })
    .detach();
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Dictations,
    Settings,
}

struct Workspace {
    session: Entity<Session>,
    page: Page,
    search: Entity<InputState>,
    list: Entity<ListState<Dictations>>,
    editor: Entity<TextareaState>,
    selected: Option<Uuid>,
    settings: Entity<SettingsView>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let editor = cx.new(|cx| TextareaState::new(window, cx));
        let list = cx.new(|cx| ListState::new(Dictations::default(), window, cx).searchable(false));
        let settings = cx.new(|cx| SettingsView::new(session.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&search, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refresh(window, cx);
                }
            }),
            cx.subscribe_in(&editor, window, |this, editor, event, _, cx| {
                if let (InputEvent::Change, Some(id)) = (event, this.selected) {
                    let text = editor.read(cx).value().to_string();
                    this.session
                        .update(cx, |session, cx| session.edit(id, text, cx));
                }
            }),
            cx.subscribe_in(&list, window, |this, list, event, window, cx| {
                if let ListEvent::Select(ix) | ListEvent::Confirm(ix) = event {
                    let id = list.read(cx).delegate().rows.get(ix.row).map(|row| row.id);
                    this.select(id, window, cx);
                }
            }),
            cx.observe_in(&session, window, |this, _, window, cx| {
                this.refresh(window, cx)
            }),
            cx.subscribe_in(&session, window, |this, _, event, window, cx| match event {
                // Show the new one, unless the user is in the middle of typing.
                SessionEvent::Added(id) => {
                    if !this.editor.focus_handle(cx).is_focused(window) {
                        this.select(Some(*id), window, cx);
                    }
                }
                SessionEvent::TextReplaced(id) => {
                    if this.selected == Some(*id) {
                        this.show_text(window, cx);
                    }
                }
                SessionEvent::CleanupFailed(problem) => window.push_notification(
                    Notification::error(format!("Couldn’t clean up. {problem}.")),
                    cx,
                ),
            }),
            cx.observe_window_appearance(window, |this, _, cx| {
                let appearance = this.session.read(cx).config().appearance;
                crate::session::apply_appearance(appearance, cx);
            }),
        ];
        let mut this = Self {
            session,
            page: Page::Dictations,
            search,
            list,
            editor,
            selected: None,
            settings,
            _subscriptions: subscriptions,
        };
        this.refresh(window, cx);
        this
    }

    /// Brings the rows in line with the log and the search.
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().to_lowercase();
        let rows: Vec<Row> = self
            .session
            .read(cx)
            .entries()
            .iter()
            .filter(|entry| query.is_empty() || entry.text.to_lowercase().contains(&query))
            .map(Row::new)
            .collect();
        // Keep the choice while it still exists, even when a search hides it.
        let selected = self
            .selected
            .filter(|id| self.session.read(cx).entry(*id).is_some())
            .or(rows.first().map(|row| row.id));
        let is_searching = !query.is_empty();
        self.list.update(cx, |list, cx| {
            let delegate = list.delegate_mut();
            delegate.rows = rows;
            delegate.is_searching = is_searching;
            cx.notify();
        });
        if selected == self.selected {
            self.mark_selected(window, cx);
        } else {
            self.select(selected, window, cx);
        }
        cx.notify();
    }

    fn select(&mut self, id: Option<Uuid>, window: &mut Window, cx: &mut Context<Self>) {
        if id != self.selected {
            self.selected = id;
            self.show_text(window, cx);
        }
        self.mark_selected(window, cx);
        cx.notify();
    }

    fn mark_selected(&self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.selected;
        self.list.update(cx, |list, cx| {
            let row = list
                .delegate()
                .rows
                .iter()
                .position(|row| Some(row.id) == selected);
            if list.delegate().selected != row {
                list.set_selected_index(row.map(IndexPath::new), window, cx);
            }
        });
    }

    fn show_text(&self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self
            .entry(cx)
            .map(|entry| entry.text.clone())
            .unwrap_or_default();
        self.editor
            .update(cx, |editor, cx| editor.set_value(text, window, cx));
    }

    fn entry<'a>(&self, cx: &'a App) -> Option<&'a Dictation> {
        self.session.read(cx).entry(self.selected?)
    }

    fn render_dictations(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.session.read(cx).entries().is_empty() {
            return self.render_welcome(cx).into_any_element();
        }
        h_flex()
            .items_stretch()
            .size_full()
            .child(
                v_flex()
                    .w_72()
                    .flex_none()
                    .border_r_1()
                    .border_color(cx.theme().border)
                    .child(
                        div().p_3().child(
                            Input::new(&self.search)
                                .small()
                                .cleanable(true)
                                .aria_label("Search dictations")
                                .prefix(Icon::new(IconName::Search).small()),
                        ),
                    )
                    .child(div().flex_1().min_h_0().px_1().child(List::new(&self.list))),
            )
            .child(self.render_detail(cx))
            .into_any_element()
    }

    fn render_welcome(&self, cx: &App) -> impl IntoElement {
        let config = self.session.read(cx).config();
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .child(
                Icon::new(IconName::Mic)
                    .large()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .text_lg()
                    .child(format!("Hold {} and talk", config.hold_hotkey)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Text goes to your cursor in any app, and shows up here for editing."),
            )
    }

    fn render_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(entry) = self.entry(cx) else {
            return div().flex_1().into_any_element();
        };
        let id = entry.id;
        let is_pinned = entry.pinned;
        let words = entry.text.split_whitespace().count();
        let about = format!(
            "{}  ·  {words} {}  ·  {}",
            when(entry.at),
            if words == 1 { "word" } else { "words" },
            if entry.edited {
                "Edited"
            } else {
                entry.level.as_str()
            },
        );
        v_flex()
            .flex_1()
            .min_w_0()
            .p_4()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(about),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("pin")
                                    .ghost()
                                    .small()
                                    .icon(if is_pinned {
                                        IconName::StarFill
                                    } else {
                                        IconName::Star
                                    })
                                    .label(if is_pinned { "Pinned" } else { "Pin" })
                                    .tooltip("Pinned dictations are never removed from the log")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.session.update(cx, |session, cx| {
                                            session.set_pinned(id, !is_pinned, cx);
                                        });
                                    })),
                            )
                            .child(
                                Button::new("delete")
                                    .ghost()
                                    .small()
                                    .label("Delete")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.confirm_delete(id, window, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div().flex_1().min_h_0().child(
                    Textarea::new(&self.editor)
                        .h(relative(1.0))
                        .aria_label("Dictation text"),
                ),
            )
            .child(self.render_actions(id, cx))
            .into_any_element()
    }

    fn render_actions(&self, id: Uuid, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let config = session.config();
        let cleaning = session.cleaning().cloned();
        let entry = session.entry(id);
        let current = entry
            .filter(|entry| !entry.edited)
            .map(|entry| entry.level.clone());
        let has_undo = entry.is_some_and(|entry| entry.before.is_some());
        let levels = [RAW, LIGHT, CLEAN, POLISHED]
            .into_iter()
            .chain(cleanup::user_prompts(&config.prompts).map(|(name, _)| name))
            .map(String::from)
            .collect::<Vec<_>>();
        h_flex()
            .items_end()
            .justify_between()
            .gap_4()
            .child(h_flex().flex_1().min_w_0().flex_wrap().gap_1().children(
                levels.into_iter().map(|level| {
                    let is_working = cleaning.as_ref() == Some(&(id, level.clone()));
                    Button::new(SharedString::from(format!("level-{level}")))
                        .outline()
                        .small()
                        .label(level.clone())
                        .selected(current.as_deref() == Some(level.as_str()))
                        .loading(is_working)
                        .disabled(cleaning.is_some() && cleanup::needs_model(&level))
                        .when_some(explain(&level), |button, text| button.tooltip(text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.session.update(cx, |session, cx| {
                                session.clean_up(id, level.clone(), cx);
                            });
                        }))
                }),
            ))
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .child(
                        Button::new("undo")
                            .ghost()
                            .small()
                            .icon(IconName::Undo2)
                            .label("Undo cleanup")
                            .disabled(!has_undo)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.session
                                    .update(cx, |session, cx| session.undo_cleanup(id, cx));
                            })),
                    )
                    .child(
                        Button::new("copy")
                            .small()
                            .icon(IconName::Copy)
                            .label("Copy")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let note = if this.session.read(cx).copy(id) {
                                    Notification::success("Copied")
                                } else {
                                    Notification::error(
                                        "Couldn’t copy. Another app is using the clipboard.",
                                    )
                                };
                                window.push_notification(note, cx);
                            })),
                    ),
            )
    }

    fn confirm_delete(&self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let session = session.clone();
            alert
                .title("Delete this dictation?")
                .description("It can’t be brought back.")
                .confirm()
                .ok_text("Delete")
                .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    _ = session.update(cx, |session, cx| session.delete(id, cx));
                    true
                })
        });
    }
}

fn explain(level: &str) -> Option<&'static str> {
    Some(match level {
        RAW => "What was heard, with your corrections",
        LIGHT => "Drops fillers and repeated words. Instant, no model",
        CLEAN => "Fixes grammar and false starts. Loads a model for a few seconds",
        POLISHED => "Rewrites for clarity. Loads a model for a few seconds",
        _ => return None,
    })
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page;
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                // The tabs sit in the title bar, so the window has one top edge.
                TitleBar::new()
                    .bg(cx.theme().background)
                    .border_color(cx.theme().transparent)
                    // The bar drags the window, and a press on a tab must not.
                    .child(
                        div().occlude().child(
                            TabBar::new("pages")
                                .segmented()
                                .small()
                                .selected_index(page as usize)
                                .child(Tab::new().label("Dictations"))
                                .child(Tab::new().label("Settings"))
                                .on_click(cx.listener(|this, ix, _, cx| {
                                    this.page = if *ix == 0 {
                                        Page::Dictations
                                    } else {
                                        Page::Settings
                                    };
                                    cx.notify();
                                })),
                        ),
                    ),
            )
            .child(div().flex_1().min_h_0().child(match page {
                Page::Dictations => self.render_dictations(cx),
                Page::Settings => self.settings.clone().into_any_element(),
            }))
    }
}

/// One line of the log, ready to draw.
struct Row {
    id: Uuid,
    text: SharedString,
    when: SharedString,
    is_pinned: bool,
}

impl Row {
    fn new(entry: &Dictation) -> Self {
        // A row shows one line, so a long dictation needn't be laid out whole.
        let text: String = entry
            .text
            .chars()
            .take(120)
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .collect();
        Self {
            id: entry.id,
            text: text.into(),
            when: when(entry.at).into(),
            is_pinned: entry.pinned,
        }
    }
}

fn when(at: Timestamp) -> String {
    let zone = TimeZone::system();
    let at = at.to_zoned(zone.clone());
    let today = Timestamp::now().to_zoned(zone).date();
    let time = at.strftime("%-I:%M %p");
    if at.date() == today {
        format!("Today, {time}")
    } else if today
        .yesterday()
        .is_ok_and(|yesterday| yesterday == at.date())
    {
        format!("Yesterday, {time}")
    } else {
        format!("{}, {time}", at.strftime("%a, %b %-d"))
    }
}

#[derive(Default)]
struct Dictations {
    rows: Vec<Row>,
    selected: Option<usize>,
    is_searching: bool,
}

impl ListDelegate for Dictations {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.rows.len()
    }

    fn item_accessibility_label(&self, ix: IndexPath, _: &App) -> Option<SharedString> {
        self.rows.get(ix.row).map(|row| row.text.clone())
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let row = self.rows.get(ix.row)?;
        Some(
            ListItem::new(SharedString::from(row.id.to_string()))
                .selected(self.selected == Some(ix.row))
                .child(
                    v_flex()
                        .w_full()
                        .min_w_0()
                        .py_1()
                        .gap_0p5()
                        .child(div().w_full().text_sm().truncate().child(row.text.clone()))
                        .child(
                            h_flex()
                                .gap_1()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(row.when.clone())
                                .when(row.is_pinned, |line| {
                                    line.child(Icon::new(IconName::StarFill).xsmall())
                                }),
                        ),
                ),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        div()
            .p_4()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .when(self.is_searching, |this| this.child("No matches"))
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix.map(|ix| ix.row);
        cx.notify();
    }
}
