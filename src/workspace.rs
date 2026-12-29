//! The main window: the log on the left, the chosen dictation on the right.

use crate::cleanup::{self, CLEAN, LIGHT, POLISHED};
use crate::history::{Dictation, RAW};
use crate::look;
use crate::motion::{self, Moment};
use crate::session::{Session, SessionEvent};
use crate::settings::SettingsView;
use crate::system;
use crate::terrain::{Shape, Strip};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, IndexPath, Sizable as _, TitleBar,
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    list::{List, ListDelegate, ListEvent, ListItem, ListState},
    notification::Notification,
    v_flex,
};
use gpui_kit::{prelude::FluentBuilder as _, *};
use jiff::{Timestamp, tz::TimeZone};
use std::time::Duration;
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
    system::follow_animation_setting(cx);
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
    /// When a cleanup or an undo last changed the text.
    replaced: Option<Moment>,
    copied: Option<(Uuid, Moment)>,
    settings: Entity<SettingsView>,
    welcome_strip: Entity<Strip>,
    cleaning_strip: Entity<Strip>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search dictations"));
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
                    let id = list.read(cx).delegate().row(*ix).map(|row| row.id);
                    this.select(id, window, cx);
                }
            }),
            cx.observe_in(&session, window, |this, _, window, cx| {
                this.refresh(window, cx)
            }),
            cx.subscribe_in(&session, window, |this, _, event, window, cx| match event {
                // Show the new one, unless the user is in the middle of typing.
                SessionEvent::Added(id) => {
                    let arrived = Some((*id, Moment::now()));
                    this.list
                        .update(cx, |list, _| list.delegate_mut().arrived = arrived);
                    if !this.editor.focus_handle(cx).is_focused(window) {
                        this.select(Some(*id), window, cx);
                    }
                }
                SessionEvent::TextReplaced(id) => {
                    if this.selected == Some(*id) {
                        this.replaced = Some(Moment::now());
                        this.show_text(window, cx);
                    }
                }
                SessionEvent::CleanupFailed(problem) => window
                    .push_notification(problem_note(format!("Couldn’t clean up. {problem}.")), cx),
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
            replaced: None,
            copied: None,
            settings,
            welcome_strip: cx.new(|_| Strip::new(Shape::Voice(0.35), px(180.0))),
            cleaning_strip: cx.new(|_| Strip::new(Shape::Laminar, px(190.0))),
            _subscriptions: subscriptions,
        };
        this.refresh(window, cx);
        this
    }

    /// Brings the rows in line with the log and the search.
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().to_lowercase();
        let entries: Vec<&Dictation> = self
            .session
            .read(cx)
            .entries()
            .iter()
            .filter(|entry| query.is_empty() || entry.text.to_lowercase().contains(&query))
            .collect();
        let newest = entries.first().map(|entry| entry.id);
        let days = Day::group(&entries);
        // Keep the choice while it still exists, even when a search hides it.
        let selected = self
            .selected
            .filter(|id| self.session.read(cx).entry(*id).is_some())
            .or(newest);
        let is_searching = !query.is_empty();
        self.list.update(cx, |list, cx| {
            let delegate = list.delegate_mut();
            delegate.days = days;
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
            self.replaced = None;
            self.show_text(window, cx);
        }
        self.mark_selected(window, cx);
        cx.notify();
    }

    fn mark_selected(&self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.selected;
        self.list.update(cx, |list, cx| {
            let row = selected.and_then(|id| list.delegate().index_of(id));
            if list.delegate().selected != row {
                list.set_selected_index(row, window, cx);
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
            return panel(cx)
                .size_full()
                .child(self.render_welcome(cx))
                .into_any_element();
        }
        let theme = cx.theme();
        h_flex()
            .items_stretch()
            .size_full()
            .gap_1p5()
            .child(
                panel(cx)
                    .w(rems(16.75))
                    .flex_none()
                    .child(
                        div().px_2().pt_2().child(
                            Input::new(&self.search)
                                .min_h_9()
                                .px_3()
                                .rounded_full()
                                .bg(theme.background)
                                .border_color(theme.border)
                                .text_xs()
                                .cleanable(true)
                                .aria_label("Search dictations")
                                .prefix(
                                    Icon::new(IconName::Search)
                                        .small()
                                        .text_color(theme.muted_foreground),
                                ),
                        ),
                    )
                    .child(
                        // Padding inside the list, so its scrollbar runs along the border.
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(List::new(&self.list).px_2().pb_2()),
                    ),
            )
            .child(self.render_detail(cx))
            .into_any_element()
    }

    fn render_welcome(&self, cx: &App) -> impl IntoElement {
        let config = self.session.read(cx).config();
        let theme = cx.theme();
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .px_6()
            .child(look::logo().size(rems(3.5)))
            .child(div().mt_5().child(self.welcome_strip.clone()))
            .child(
                h_flex()
                    .mt_6()
                    .flex_wrap()
                    .justify_center()
                    .gap_2()
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .child("Hold")
                    .child(
                        div()
                            .px_2p5()
                            .py_0p5()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(theme.input)
                            .bg(theme.popover)
                            .font_family(theme.mono_font_family.clone())
                            .text_sm()
                            .child(config.hold_hotkey),
                    )
                    .child("and talk"),
            )
            .child(
                div()
                    .mt_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Text goes to your cursor in any app, and shows up here for editing."),
            )
    }

    fn render_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(entry) = self.entry(cx) else {
            return panel(cx).flex_1().into_any_element();
        };
        let id = entry.id;
        let is_pinned = entry.pinned;
        let words = entry.text.split_whitespace().count();
        let about = format!(
            "{}  ·  {words} {}  ·  {}",
            when(entry.at),
            if words == 1 { "word" } else { "words" },
            level_of(entry),
        );
        let theme = cx.theme();
        let (border, strong) = (theme.border, theme.primary);
        let (muted, held, held_border) = (theme.muted_foreground, theme.list_hover, theme.input);
        panel(cx)
            .flex_1()
            .min_w_0()
            .child(
                sheet().pt_4().child(
                    h_flex()
                        .w_full()
                        .max_w(SHEET_WIDTH)
                        // Level with the text, which the editor sets in this far.
                        .px_2p5()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(muted)
                                .child(about),
                        )
                        .child(
                            h_flex()
                                .flex_none()
                                .gap_1p5()
                                .child(
                                    round_button("pin")
                                        .outline()
                                        .icon(if is_pinned {
                                            IconName::StarFill
                                        } else {
                                            IconName::Star
                                        })
                                        .label(if is_pinned { "Pinned" } else { "Pin" })
                                        .toggled(is_pinned)
                                        .map(|pin| {
                                            if is_pinned {
                                                pin.bg(held)
                                                    .border_color(held_border)
                                                    .text_color(strong)
                                            } else {
                                                pin.border_color(border).text_color(muted)
                                            }
                                        })
                                        .tooltip("Pinned dictations are never removed from the log")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.session.update(cx, |session, cx| {
                                                session.set_pinned(id, !is_pinned, cx);
                                            });
                                        })),
                                )
                                .child(
                                    round_button("delete")
                                        .outline()
                                        .label("Delete")
                                        .border_color(border)
                                        .text_color(muted)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.confirm_delete(id, window, cx);
                                        })),
                                ),
                        ),
                ),
            )
            .child(
                sheet().flex_1().min_h_0().pt_3().child(
                    div()
                        .relative()
                        .w_full()
                        .max_w(SHEET_WIDTH)
                        .child(
                            Textarea::new(&self.editor)
                                .appearance(false)
                                .h(relative(1.0))
                                .text_size(rems(1.0625))
                                .line_height(relative(1.68))
                                .aria_label("Dictation text"),
                        )
                        .children(self.replaced.and_then(|since| motion::sweep(since, cx))),
                ),
            )
            .child(self.render_dock(id, cx))
            .into_any_element()
    }

    /// The cleanup levels, undo and copy, in a capsule under the text.
    fn render_dock(&self, id: Uuid, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let config = session.config();
        let cleaning = session.cleaning().cloned();
        let entry = session.entry(id);
        let current = entry
            .filter(|entry| !entry.edited)
            .map(|entry| entry.level.clone());
        let has_undo = entry.is_some_and(|entry| entry.before.is_some());
        let own = cleanup::user_prompts(&config.prompts);
        let levels = [RAW, LIGHT, CLEAN, POLISHED]
            .into_iter()
            .chain(
                own.iter()
                    .map(|(name, _)| *name)
                    .filter(|name| ![CLEAN, POLISHED].contains(name)),
            )
            .map(String::from)
            .collect::<Vec<_>>();
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let copied = self
            .copied
            .filter(|(copied, since)| *copied == id && since.is_within(COPIED))
            .map(|(_, since)| since);
        let dock = h_flex()
            .items_end()
            .min_w_0()
            .p_1p5()
            .gap_1p5()
            .rounded(px(22.0))
            .border_1()
            .border_color(theme.input)
            .bg(theme.popover)
            .shadow_lg()
            .child(
                h_flex()
                    .min_w_0()
                    .flex_wrap()
                    .gap_1()
                    .children(levels.into_iter().map(|level| {
                        let is_working = cleaning.as_ref() == Some(&(id, level.clone()));
                        let is_own = own.iter().any(|(name, _)| *name == level);
                        let is_current = current.as_deref() == Some(level.as_str());
                        let is_waiting =
                            !is_working && cleaning.is_some() && cleanup::needs_model(&level);
                        let is_inverted = is_working || (is_current && cleaning.is_none());
                        round_button(SharedString::from(format!("level-{level}")))
                            .label(if is_working {
                                "Cleaning…".into()
                            } else {
                                SharedString::from(level.clone())
                            })
                            .accessibility_label(level.clone())
                            .toggled(is_current)
                            .map(|button| {
                                if is_inverted {
                                    button.primary()
                                } else {
                                    button.ghost().text_color(muted)
                                }
                            })
                            .disabled(is_waiting)
                            .when(is_waiting, |button| button.opacity(0.4))
                            .when_some(
                                if is_own {
                                    Some("Follows your prompt in Settings")
                                } else {
                                    explain(&level)
                                },
                                |button, text| button.tooltip(text),
                            )
                            .when(!is_working, |button| {
                                button.on_click(cx.listener(move |this, _, _, cx| {
                                    this.session.update(cx, |session, cx| {
                                        session.clean_up(id, level.clone(), cx);
                                    });
                                }))
                            })
                    })),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_1p5()
                    .child(div().w_px().h_4().bg(theme.border))
                    .child(
                        round_button("undo")
                            .ghost()
                            .icon(IconName::Undo2)
                            .label("Undo")
                            .accessibility_label("Undo cleanup")
                            .text_color(muted)
                            .disabled(!has_undo)
                            .when(!has_undo, |button| button.opacity(0.4))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.session
                                    .update(cx, |session, cx| session.undo_cleanup(id, cx));
                            })),
                    )
                    .child(
                        div()
                            .relative()
                            .child(
                                round_button("copy")
                                    .primary()
                                    // As wide as "Copied", so the dock holds still.
                                    .w(rems(5.5))
                                    .map(|button| {
                                        if copied.is_some() {
                                            button.icon(IconName::Check).label("Copied")
                                        } else {
                                            button.icon(IconName::Copy).label("Copy")
                                        }
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.copy(id, window, cx);
                                    })),
                            )
                            .children(copied.and_then(|since| motion::burst(since, cx))),
                    ),
            );
        div()
            .relative()
            .flex_none()
            .flex()
            .justify_center()
            .px_3()
            .pt_2()
            .pb_4()
            .when(cleaning.is_some(), |this| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_full()
                        .flex()
                        .justify_center()
                        .child(self.cleaning_strip.clone()),
                )
            })
            .child(dock)
    }

    /// The button itself says that it worked.
    fn copy(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        if !self.session.read(cx).copy(id) {
            let note = problem_note("Couldn’t copy. Another app is using the clipboard.");
            window.push_notification(note, cx);
            return;
        }
        self.copied = Some((id, Moment::now()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED).await;
            _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    fn confirm_delete(&self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.downgrade();
        window.open_alert_dialog(cx, move |alert, _, cx| {
            let session = session.clone();
            alert
                .bg(cx.theme().popover)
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

/// How long the Copy button says "Copied".
const COPIED: Duration = Duration::from_millis(1400);

/// The writing column: 580 wide, and the 10 the editor keeps clear on each side.
const SHEET_WIDTH: Rems = rems(37.5);

/// Centers the writing column in the space beside the log.
fn sheet() -> Div {
    div().flex().justify_center().px_5()
}

/// A small round button, as in the dock and beside the detail line.
fn round_button(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .xsmall()
        .rounded(px(999.0))
        .h_7()
        .px_3()
        .font_weight(FontWeight::MEDIUM)
}

/// Red is kept for deleting, so a problem shows by its icon and words.
fn problem_note(message: impl Into<SharedString>) -> Notification {
    Notification::error(message).icon(IconName::CircleAlert)
}

/// One bordered area of the window. The gaps between panels set them apart.
fn panel(cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
}

fn level_of(entry: &Dictation) -> &str {
    if entry.edited { "Edited" } else { &entry.level }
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
                div()
                    .relative()
                    .flex_none()
                    .child(
                        TitleBar::new()
                            .h_11()
                            .border_b_0()
                            .bg(cx.theme().title_bar)
                            .child(
                                h_flex().gap_2p5().child(look::small_logo().size_5()).child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child("OpenFree"),
                                ),
                            ),
                    )
                    // The tabs lie over the middle of the bar, so the window has
                    // one top edge. The bar drags the window, and a press on a
                    // tab must not.
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(div().occlude().child(look::page_tabs(
                                &["Dictations", "Settings"],
                                page as usize,
                                {
                                    let this = cx.weak_entity();
                                    move |ix, _, cx| {
                                        _ = this.update(cx, |this, cx| {
                                            this.page = if ix == 0 {
                                                Page::Dictations
                                            } else {
                                                Page::Settings
                                            };
                                            cx.notify();
                                        });
                                    }
                                },
                                cx,
                            ))),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px_1p5()
                    .pb_1p5()
                    .child(match page {
                        Page::Dictations => self.render_dictations(cx),
                        Page::Settings => panel(cx)
                            .size_full()
                            .bg(cx.theme().background)
                            .child(self.settings.clone())
                            .into_any_element(),
                    }),
            )
    }
}

/// One line of the log, ready to draw.
struct Row {
    id: Uuid,
    text: SharedString,
    about: SharedString,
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
            about: format!("{} · {}", time_of(entry.at), level_of(entry)).into(),
            is_pinned: entry.pinned,
        }
    }
}

/// The dictations of one day, under its name.
struct Day {
    name: SharedString,
    rows: Vec<Row>,
}

impl Day {
    /// Splits the log, which is in order of time, at the change of each day.
    fn group(entries: &[&Dictation]) -> Vec<Self> {
        let mut days: Vec<Self> = Vec::new();
        for entry in entries {
            let name = day_of(entry.at);
            if days.last().is_none_or(|day| day.name != name) {
                days.push(Self {
                    name: name.into(),
                    rows: Vec::new(),
                });
            }
            if let Some(day) = days.last_mut() {
                day.rows.push(Row::new(entry));
            }
        }
        days
    }
}

fn time_of(at: Timestamp) -> String {
    at.to_zoned(TimeZone::system())
        .strftime("%-I:%M %p")
        .to_string()
}

fn day_of(at: Timestamp) -> String {
    let zone = TimeZone::system();
    let date = at.to_zoned(zone.clone()).date();
    let today = Timestamp::now().to_zoned(zone).date();
    if date == today {
        "Today".into()
    } else if today.yesterday().is_ok_and(|yesterday| yesterday == date) {
        "Yesterday".into()
    } else if date.year() == today.year() {
        date.strftime("%b %-d").to_string()
    } else {
        date.strftime("%b %-d, %Y").to_string()
    }
}

fn when(at: Timestamp) -> String {
    format!("{}, {}", day_of(at), time_of(at))
}

#[derive(Default)]
struct Dictations {
    days: Vec<Day>,
    selected: Option<IndexPath>,
    /// The newest dictation, and when it came in.
    arrived: Option<(Uuid, Moment)>,
    is_searching: bool,
}

impl Dictations {
    fn row(&self, ix: IndexPath) -> Option<&Row> {
        self.days.get(ix.section)?.rows.get(ix.row)
    }

    fn index_of(&self, id: Uuid) -> Option<IndexPath> {
        self.days.iter().enumerate().find_map(|(section, day)| {
            let row = day.rows.iter().position(|row| row.id == id)?;
            Some(IndexPath::new(row).section(section))
        })
    }
}

impl ListDelegate for Dictations {
    type Item = ListItem;

    fn sections_count(&self, _: &App) -> usize {
        self.days.len().max(1)
    }

    fn items_count(&self, section: usize, _: &App) -> usize {
        self.days.get(section).map_or(0, |day| day.rows.len())
    }

    fn item_accessibility_label(&self, ix: IndexPath, _: &App) -> Option<SharedString> {
        self.row(ix).map(|row| row.text.clone())
    }

    fn render_section_header(
        &mut self,
        section: usize,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<impl IntoElement> {
        let day = self.days.get(section)?;
        Some(
            div()
                .px_3()
                .pt_3()
                .pb_1()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(day.name.clone()),
        )
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let row = self.row(ix)?;
        let is_selected = self.selected == Some(ix);
        let arrived = self.arrived.filter(|(id, _)| *id == row.id);
        let theme = cx.theme();
        let line = v_flex()
            .w_full()
            .min_w_0()
            .gap_1()
            .text_xs()
            .child(
                div()
                    .w_full()
                    .truncate()
                    .map(|text| {
                        if is_selected {
                            text.font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.primary)
                        } else {
                            text.font_weight(FontWeight::MEDIUM)
                        }
                    })
                    .child(row.text.clone()),
            )
            .child(
                h_flex()
                    .justify_between()
                    .text_color(theme.muted_foreground)
                    .child(div().min_w_0().truncate().child(row.about.clone()))
                    .when(row.is_pinned, |line| {
                        line.child(Icon::new(IconName::StarFill).xsmall())
                    }),
            );
        Some(
            ListItem::new(SharedString::from(row.id.to_string()))
                .selected(is_selected)
                .rounded(theme.radius)
                .border_1()
                .border_color(if is_selected {
                    theme.list_active_border
                } else {
                    theme.transparent
                })
                .px_3()
                .py_2()
                .child(match arrived {
                    Some((_, since)) => motion::arrive(line, since, cx),
                    None => line.into_any_element(),
                }),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        div()
            .px_3()
            .py_4()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .when(self.is_searching, |this| this.child("No matches found"))
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
        cx.notify();
    }
}
