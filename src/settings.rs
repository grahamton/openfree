//! The Settings page. Every change takes effect and is saved at once.

use crate::config::Appearance;
use crate::engine;
use crate::hotkeys::{self, Hotkeys, Shortcut};
use crate::session::Session;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::Button,
    form::{Field, Form},
    h_flex,
    input::{InputEvent, Textarea, TextareaState},
    radio::RadioGroup,
    scroll::ScrollableElement as _,
    switch::Switch,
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
                .rows(4)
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

    fn render_shortcut(&self, shortcut: Shortcut, cx: &mut Context<Self>) -> Field {
        let config = self.session.read(cx).config();
        let is_recording = self
            .recording
            .as_ref()
            .is_some_and(|(recording, _)| *recording == shortcut);
        let is_unavailable = cx.global::<Hotkeys>().unavailable.contains(&shortcut);
        Field::new()
            .label(shortcut.label())
            .when(is_unavailable, |field| {
                field.error("Another app is using these keys. Choose different ones.")
            })
            .child(
                h_flex().child(
                    Button::new(shortcut.label())
                        .outline()
                        .small()
                        .label(if is_recording {
                            "Press new keys, or Esc".to_string()
                        } else {
                            shortcut.keys(&config).to_string()
                        })
                        .accessibility_label(format!(
                            "{}: {}",
                            shortcut.label(),
                            shortcut.keys(&config)
                        ))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.record(shortcut, window, cx);
                        })),
                ),
            )
    }
}

fn section(title: &'static str, form: Form) -> impl IntoElement {
    v_flex()
        .gap_3()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(form)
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
        let shortcuts = Shortcut::ALL.map(|shortcut| self.render_shortcut(shortcut, cx));
        let content = v_flex()
            .max_w(rems(40.0))
            .p_6()
            .gap_8()
            .when(!missing.is_empty(), |content| {
                content.child(
                    v_flex()
                        .gap_1()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child("Some model files are missing:")
                        .children(missing),
                )
            })
            .child(section(
                "Shortcuts",
                Form::new().columns(2).children(shortcuts),
            ))
            .child(section(
                "Text",
                Form::new()
                    .child(
                        Field::new()
                            .label("Corrections")
                            .description(
                                "One name per line. Add what is heard instead after a colon: \
                                 kubectl: cube cuddle, cube control",
                            )
                            .child(Textarea::new(&self.corrections).aria_label("Corrections")),
                    )
                    .child(
                        Field::new()
                            .label("Your cleanup prompts")
                            .description(
                                "One per line, a name and what to do. Each becomes a button \
                                 beside Polished.",
                            )
                            .child(Textarea::new(&self.prompts).aria_label("Your cleanup prompts")),
                    ),
            ))
            .child(section(
                "App",
                Form::new()
                    .child(
                        Field::new().label("Theme").child(
                            RadioGroup::horizontal("appearance")
                                .children(["System", "Light", "Dark"])
                                .selected_index(
                                    APPEARANCES.iter().position(|a| *a == config.appearance),
                                )
                                .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                    let appearance = APPEARANCES[*ix];
                                    this.session.update(cx, |session, cx| {
                                        session.change_config(|c| c.appearance = appearance, cx);
                                    });
                                })),
                        ),
                    )
                    .child(
                        Field::new()
                            .label("Keep dictations for")
                            .description("Pinned dictations stay. Sound is never saved.")
                            .child(
                                RadioGroup::horizontal("keep-days")
                                    .children(["1 day", "7 days", "14 days", "30 days"])
                                    .selected_index(
                                        KEEP_DAYS.iter().position(|d| *d == config.keep_days),
                                    )
                                    .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                        let days = KEEP_DAYS[*ix];
                                        this.session.update(cx, |session, cx| {
                                            session.change_config(|c| c.keep_days = days, cx);
                                        });
                                    })),
                            ),
                    )
                    .child(
                        Field::new().child(
                            Switch::new("start-on-login")
                                .label("Start when you sign in to Windows")
                                .checked(config.start_on_login)
                                .on_change(cx.listener(|this, on: &bool, _, cx| {
                                    let on = *on;
                                    this.session.update(cx, |session, cx| {
                                        session.change_config(|c| c.start_on_login = on, cx);
                                    });
                                })),
                        ),
                    ),
            ));
        div().size_full().overflow_y_scrollbar().child(content)
    }
}
