//! What the interface shows and changes: the log, the settings and the
//! progress of a cleanup.

use crate::cleanup;
use crate::config::{Appearance, Config, log};
use crate::dictation::{Event, LastText, SharedConfig};
use crate::history::{Dictation, History};
use crate::overlay::{self, Notice};
use crate::paste::{self, Outcome};
use crate::{hotkeys, system, tray};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, AppContext as _, Context, EventEmitter};
use jiff::Timestamp;
use uuid::Uuid;

pub enum SessionEvent {
    /// The entry's text changed other than by typing.
    TextReplaced(Uuid),
    Added(Uuid),
    CleanupFailed(String),
}

pub struct Session {
    config: SharedConfig,
    history: History,
    last: LastText,
    /// The entry and level a model is working on.
    cleaning: Option<(Uuid, String)>,
    is_listening: bool,
}

impl EventEmitter<SessionEvent> for Session {}

impl Session {
    pub fn new(config: SharedConfig, history: History, last: LastText) -> Self {
        Self {
            config,
            history,
            last,
            cleaning: None,
            is_listening: false,
        }
    }

    pub fn config(&self) -> Config {
        self.config.read().unwrap().clone()
    }

    pub fn entries(&self) -> &[Dictation] {
        &self.history.entries
    }

    pub fn entry(&self, id: Uuid) -> Option<&Dictation> {
        self.history.get(id)
    }

    pub fn cleaning(&self) -> Option<&(Uuid, String)> {
        self.cleaning.as_ref()
    }

    pub fn change_config(&mut self, change: impl FnOnce(&mut Config), cx: &mut Context<Self>) {
        let before = self.config();
        change(&mut self.config.write().unwrap());
        let config = self.config();
        if config == before {
            return;
        }
        if let Err(error) = config.save() {
            log(&format!("config.json could not be saved: {error}"));
        }
        if config.appearance != before.appearance {
            apply_appearance(config.appearance, cx);
        }
        if config.start_on_login != before.start_on_login {
            system::sync_start_on_login(config.start_on_login);
        }
        if !config.show_pill {
            overlay::hide(cx);
        }
        if config.keep_days != before.keep_days {
            self.forget_old();
        }
        if hotkeys::Shortcut::ALL
            .iter()
            .any(|s| s.keys(&config) != s.keys(&before))
        {
            hotkeys::register(&config, cx);
        }
        cx.notify();
    }

    fn forget_old(&mut self) {
        let days = self.config.read().unwrap().keep_days;
        if self.history.forget_old(days, Timestamp::now()) {
            self.history.save();
        }
    }

    pub fn on_dictation(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Listening => self.is_listening = true,
            Event::Working => self.is_listening = false,
            _ => {}
        }
        let notice = match event {
            Event::Listening => Notice::Listening,
            Event::Working => Notice::Working,
            Event::NothingHeard => Notice::NothingHeard,
            Event::Failed(problem) => Notice::Failed(problem.into()),
            Event::PastedLast(outcome) => outcome.into(),
            Event::Finished(entry, outcome) => {
                let id = entry.id;
                self.history.entries.insert(0, entry);
                self.forget_old();
                self.history.save();
                cx.emit(SessionEvent::Added(id));
                cx.notify();
                outcome.into()
            }
            Event::Prepared => {
                _ = self.config().save();
                return;
            }
        };
        // The end of one dictation must not hide that the next is being heard.
        if self.is_listening && notice != Notice::Listening {
            return;
        }
        tray::show(&notice, cx);
        let config = self.config();
        if config.show_pill {
            overlay::show(notice, config.appearance, cx);
        }
    }

    /// Records what the user typed.
    pub fn edit(&mut self, id: Uuid, text: String, cx: &mut Context<Self>) {
        let Some(entry) = self.history.get_mut(id) else {
            return;
        };
        if entry.text == text {
            return;
        }
        entry.text = text;
        entry.edited = true;
        self.text_changed(id, cx);
    }

    fn text_changed(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.history.save();
        // "Paste last dictation" pastes what the log shows.
        if let Some(newest) = self.history.entries.first().filter(|entry| entry.id == id) {
            *self.last.lock().unwrap() = Some(newest.text.clone());
        }
        cx.notify();
    }

    pub fn undo_cleanup(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if let Some(entry) = self.history.get_mut(id) {
            entry.undo();
            self.text_changed(id, cx);
            cx.emit(SessionEvent::TextReplaced(id));
        }
    }

    pub fn set_pinned(&mut self, id: Uuid, pinned: bool, cx: &mut Context<Self>) {
        if let Some(entry) = self.history.get_mut(id) {
            entry.pinned = pinned;
            self.history.save();
            cx.notify();
        }
    }

    pub fn delete(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.history.entries.retain(|entry| entry.id != id);
        *self.last.lock().unwrap() = self.history.entries.first().map(|e| e.text.clone());
        self.history.save();
        cx.notify();
    }

    pub fn copy(&self, id: Uuid) -> bool {
        self.entry(id)
            .is_some_and(|entry| paste::copy(&entry.text).is_ok())
    }

    /// Only one model cleanup runs at a time.
    pub fn clean_up(&mut self, id: Uuid, level: String, cx: &mut Context<Self>) {
        let config = self.config();
        let Some(entry) = self.history.get(id) else {
            return;
        };
        let source = cleanup::source(entry, &level, &config);
        if !cleanup::needs_model(&level) {
            if let Ok(text) = cleanup::run(&level, &source, &config) {
                self.replace(id, &level, text, cx);
            }
            return;
        }
        if self.cleaning.is_some() {
            return;
        }
        self.cleaning = Some((id, level.clone()));
        cx.notify();
        let work = cx.background_spawn({
            let level = level.clone();
            async move { cleanup::run(&level, &source, &config) }
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            _ = this.update(cx, |this, cx| {
                this.cleaning = None;
                match result {
                    Ok(text) => this.replace(id, &level, text, cx),
                    Err(error) => {
                        log(&format!("cleanup: {error:#}"));
                        cx.emit(SessionEvent::CleanupFailed(error.to_string()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn replace(&mut self, id: Uuid, level: &str, text: String, cx: &mut Context<Self>) {
        if let Some(entry) = self.history.get_mut(id) {
            entry.apply(level, text);
            self.text_changed(id, cx);
            cx.emit(SessionEvent::TextReplaced(id));
        }
    }
}

impl From<Outcome> for Notice {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Pasted => Self::Pasted,
            Outcome::Copied => Self::Copied,
            Outcome::ClipboardBusy => {
                Self::Failed("The clipboard is busy. The text is in OpenFree".into())
            }
        }
    }
}

pub fn apply_appearance(appearance: Appearance, cx: &mut App) {
    match appearance {
        Appearance::System => Theme::sync_system_appearance(None, cx),
        Appearance::Light => Theme::change(ThemeMode::Light, None, cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, None, cx),
    }
}
