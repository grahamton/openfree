//! The Settings page. Every change takes effect and is saved at once.

use crate::cleanup;
use crate::config::Appearance;
use crate::engine;
use crate::hotkeys::{self, Hotkeys, Shortcut};
use crate::look;
use crate::session::Session;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, Textarea, TextareaState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{prelude::FluentBuilder as _, *};

const APPEARANCES: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];
const KEEP_DAYS: [u32; 4] = [1, 7, 14, 30];

pub struct SettingsView {
    session: Entity<Session>,
    corrections: Entity<TextareaState>,
    prompts: Entity<TextareaState>,
    /// The shortcut waiting for new keys, and the listener that reads them.
    recording: Option<(Shortcut, Subscription)>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = session.read(cx).config();
        let corrections = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(5)
                .default_value(config.corrections)
        });
        let prompts = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(5)
                .default_value(config.prompts)
        });
        let subscriptions = vec![
            cx.subscribe(&corrections, |this, input, event, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.session.update(cx, |session, cx| {
                        session.change_config(|config| config.corrections = text, cx);
                    });
                }
            }),
            cx.subscribe(&prompts, |this, input, event, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.session.update(cx, |session, cx| {
                        session.change_config(|config| config.prompts = text, cx);
                    });
                }
            }),
            cx.observe(&session, |_, _, cx| cx.notify()),
            // Closing the window while recording must bring the shortcuts back.
            cx.on_release(|this, cx| {
                if this.recording.is_some() {
                    let config = this.session.read(cx).config();
                    hotkeys::register(&config, cx);
                }
            }),
        ];
        Self {
            session,
            corrections,
            prompts,
            recording: None,
            _subscriptions: subscriptions,
        }
    }

    fn record(&mut self, shortcut: Shortcut, window: &mut Window, cx: &mut Context<Self>) {
        hotkeys::unregister(cx);
        let this = cx.weak_entity();
        let own_window = window.window_handle();
        let listener = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != own_window {
                return;
            }
            cx.stop_propagation();
            let keystroke = &event.keystroke;
            let is_cancel = keystroke.key == "escape" && !keystroke.modifiers.modified();
            let keys = hotkeys::describe(keystroke);
            if is_cancel || keys.is_some() {
                _ = this.update(cx, |this, cx| this.finish_recording(shortcut, keys, cx));
            }
        });
        self.recording = Some((shortcut, listener));
        cx.notify();
    }

    fn finish_recording(
        &mut self,
        shortcut: Shortcut,
        keys: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.recording = None;
        let config = self.session.read(cx).config();
        let is_taken = |keys: &String| {
            Shortcut::ALL
                .iter()
                .any(|other| *other != shortcut && other.keys(&config) == keys)
        };
        if let Some(keys) = keys.filter(|keys| !is_taken(keys)) {
            self.session.update(cx, |session, cx| {
                session.change_config(|config| shortcut.set_keys(config, keys), cx);
            });
        }
        // Also covers cancelling and choosing the same keys again.
        let config = self.session.read(cx).config();
        hotkeys::register(&config, cx);
        cx.notify();
    }

    fn change(&self, change: impl FnOnce(&mut crate::config::Config), cx: &mut Context<Self>) {
        self.session
            .update(cx, |session, cx| session.change_config(change, cx));
    }

    fn render_shortcut(&self, shortcut: Shortcut, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.session.read(cx).config();
        let is_recording = self
            .recording
            .as_ref()
            .is_some_and(|(recording, _)| *recording == shortcut);
        let is_unavailable = cx.global::<Hotkeys>().unavailable.contains(&shortcut);
        let theme = cx.theme();
        let keycap = Button::new(shortcut.label())
            .xsmall()
            .rounded(theme.radius)
            .h_7()
            .px_2p5()
            .font_family(theme.mono_font_family.clone())
            .map(|keycap| {
                if is_recording {
                    keycap.primary()
                } else {
                    keycap.outline().bg(theme.background)
                }
            })
            .label(if is_recording {
                "Press new keys, or Esc".to_string()
            } else {
                shortcut.keys(&config).to_string()
            })
            .accessibility_label(format!("{}: {}", shortcut.label(), shortcut.keys(&config)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.record(shortcut, window, cx);
            }));
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(shortcut.label()),
                    )
                    .child(keycap),
            )
            .when(is_unavailable, |row| {
                row.child(warning(
                    ("keys-in-use", shortcut as usize),
                    "Another app is using these keys. Choose different ones.",
                    cx,
                ))
            })
    }

    fn render_app(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.session.read(cx).config();
        let muted = cx.theme().muted_foreground;
        let this = cx.weak_entity();
        let theme = look::picker(
            "appearance",
            &["System", "Light", "Dark"],
            APPEARANCES.iter().position(|a| *a == config.appearance),
            {
                let this = this.clone();
                move |ix, _, cx| {
                    _ = this.update(cx, |this, cx| {
                        this.change(|config| config.appearance = APPEARANCES[ix], cx);
                    });
                }
            },
            cx,
        );
        let days = look::picker(
            "keep-days",
            &["1 day", "7 days", "14 days", "30 days"],
            KEEP_DAYS.iter().position(|d| *d == config.keep_days),
            {
                let this = this.clone();
                move |ix, _, cx| {
                    _ = this.update(cx, |this, cx| {
                        this.change(|config| config.keep_days = KEEP_DAYS[ix], cx);
                    });
                }
            },
            cx,
        );
        let pill = look::switch_row(
            "show-pill",
            "Show the pill while dictating",
            config.show_pill,
            {
                let this = this.clone();
                move |on, _, cx| {
                    _ = this.update(cx, |this, cx| {
                        this.change(|config| config.show_pill = on, cx);
                    });
                }
            },
            cx,
        );
        let start = look::switch_row(
            "start-on-login",
            "Start when you sign in to Windows",
            config.start_on_login,
            move |on, _, cx| {
                _ = this.update(cx, |this, cx| {
                    this.change(|config| config.start_on_login = on, cx);
                });
            },
            cx,
        );
        let field = |name: &'static str| {
            v_flex()
                .items_start()
                .gap_1p5()
                .child(div().text_color(muted).child(name))
        };
        card("App", cx)
            .child(field("Theme").child(theme))
            .child(
                field("Keep dictations for").child(days).child(
                    div()
                        .text_color(muted)
                        .child("Pinned dictations stay. Sound is never saved."),
                ),
            )
            .child(
                v_flex().gap_1().child(pill).child(
                    div()
                        .text_color(muted)
                        .child("The icon by the clock shows the same stages."),
                ),
            )
            .child(start)
    }
}

/// One group of settings. Two fit side by side in all but a narrow window.
fn card(title: &'static str, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .flex_grow(1.0)
        .flex_basis(rems(21.5))
        .min_w(rems(21.5))
        .p_5()
        .gap_4()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .text_xs()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

/// A card that holds one box of text, one entry to a line.
fn text_card(
    title: &'static str,
    text: &Entity<TextareaState>,
    help: &'static str,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    card(title, cx)
        .gap_2p5()
        .child(
            Textarea::new(text)
                .rounded(theme.radius)
                .bg(theme.background)
                .border_color(theme.border)
                .font_family(theme.mono_font_family.clone())
                .text_xs()
                .line_height(relative(1.625))
                .aria_label(title),
        )
        .child(div().text_color(theme.muted_foreground).child(help))
}

/// Red is kept for deleting, so a warning shows by its icon. The label is for
/// screen readers, which skip plain text.
fn warning(id: impl Into<ElementId>, text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let text = text.into();
    h_flex()
        .id(id)
        .role(Role::Status)
        .aria_label(text.clone())
        .items_start()
        .gap_1p5()
        .text_color(cx.theme().foreground)
        .child(Icon::new(IconName::CircleAlert).xsmall().flex_none().mt_1())
        .child(div().min_w_0().child(text))
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.session.read(cx).config();
        let missing: Vec<String> = engine::speech_files(&config)
            .into_iter()
            .chain([config.models_dir.join(&config.cleanup_model)])
            .filter(|path| !path.is_file())
            .map(|path| path.display().to_string())
            .collect();
        let skipped = cleanup::skipped_prompts(&config.prompts);
        let shortcuts =
            Shortcut::ALL.map(|shortcut| self.render_shortcut(shortcut, cx).into_any_element());
        let cards = h_flex()
            .items_stretch()
            .flex_wrap()
            .w_full()
            .max_w(rems(48.75))
            .gap_4()
            .when(!missing.is_empty(), |cards| {
                cards.child(
                    card("Some model files are missing", cx)
                        .w_full()
                        .gap_2()
                        .children(
                            missing
                                .into_iter()
                                .enumerate()
                                .map(|(ix, path)| warning(("missing", ix), path, cx)),
                        ),
                )
            })
            .child(card("Shortcuts", cx).gap_3().children(shortcuts))
            .child(self.render_app(cx))
            .child(text_card(
                "Corrections",
                &self.corrections,
                "One name per line. Add what is heard instead after a colon: \
                 kubectl: cube cuddle, cube control",
                cx,
            ))
            .child(
                text_card(
                    "Your cleanup prompts",
                    &self.prompts,
                    "One per line, a name and what to do. Each becomes a button beside Polished. \
                 Name one Clean or Polished to replace that level.",
                    cx,
                )
                .children(
                    skipped
                        .into_iter()
                        .take(3)
                        .enumerate()
                        .map(|(ix, text)| warning(("skipped", ix), text, cx)),
                ),
            );
        div()
            .size_full()
            .overflow_y_scrollbar()
            .child(h_flex().w_full().justify_center().p_6().child(cards))
    }
}
