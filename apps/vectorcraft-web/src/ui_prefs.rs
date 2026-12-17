//! studioMID: the web build keeps the UI preferences between visits in the browser's local storage, as the
//! desktop app keeps them in `config.toml`: the hearts on Home templates and image categories, the workspaces
//! (Window > Workspace), the panels and toolbars and the other UI settings. Without it a visit started from
//! the defaults every time.

use vectorcraft_ui_egui::{UiState, VectorcraftApp, from_app, parse_legacy};

/// The local storage key of the saved UI state (its JSON, as an old `ui.json`).
pub(crate) const KEY: &str = "midcanvas-ui-prefs";

/// How often the UI state is sampled for a change to save, in milliseconds.
const SAVE_EVERY_MS: f64 = 2000.0;

/// The UI state of `app` as saved: what a start resets (status line, palette, popped-out panel) left out.
pub(crate) fn encode(app: &VectorcraftApp) -> String {
    serde_json::to_string(&from_app(app).ui).unwrap_or_default()
}

/// The UI state saved as `text`, made safe to use; `None` if it is not readable.
pub(crate) fn decode(text: &str) -> Option<UiState> {
    parse_legacy(text.as_bytes()).ok().map(|(settings, _)| settings.ui.sanitized())
}

/// Puts the saved UI state on a new `app`, with the engine preferences it carries.
pub(crate) fn apply(app: &mut VectorcraftApp, ui: UiState) {
    app.ui = ui;
    vectorcraft_ui_egui::prefs_dialog::restore(app);
}

/// When the state was last sampled and what was last written, so an unchanged state writes nothing.
#[derive(Default)]
pub(crate) struct Saver {
    last_sample: f64,
    last_written: String,
}

impl Saver {
    /// The text to write when `now_ms` is a sampling time and the state changed since the last write.
    pub(crate) fn due(&mut self, app: &VectorcraftApp, now_ms: f64) -> Option<String> {
        if now_ms - self.last_sample < SAVE_EVERY_MS {
            return None;
        }
        self.last_sample = now_ms;
        let text = encode(app);
        if text.is_empty() || text == self.last_written {
            return None;
        }
        self.last_written = text.clone();
        Some(text)
    }

    /// Records the state loaded at start as already written.
    pub(crate) fn loaded(&mut self, app: &VectorcraftApp) {
        self.last_written = encode(app);
    }

    /// Whether nothing has been recorded yet (a graphics restart carries the app on without a load).
    pub(crate) fn is_fresh(&self) -> bool {
        self.last_written.is_empty()
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use super::{KEY, Saver, VectorcraftApp, apply, decode};

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    /// At start: the saved UI state onto `app`, if there is one.
    pub(crate) fn load(app: &mut VectorcraftApp, saver: &mut Saver) {
        if let Some(ui) = storage().and_then(|s| s.get_item(KEY).ok().flatten()).and_then(|t| decode(&t)) {
            apply(app, ui);
        }
        saver.loaded(app);
    }

    /// Each frame: writes the UI state when it changed (sampled every two seconds).
    pub(crate) fn tick(app: &VectorcraftApp, saver: &mut Saver) {
        if let Some(text) = saver.due(app, js_sys::Date::now())
            && let Some(s) = storage()
            && let Err(e) = s.set_item(KEY, &text)
        {
            log::warn!("studiomid-illustration: the UI settings were not saved: {e:?}");
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use browser::{load, tick};

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> VectorcraftApp {
        VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default())
    }

    #[test]
    fn hearts_and_workspaces_come_back_after_a_new_visit() {
        let mut first = app();
        first.ui.mid_favorites = vec!["template:Cell".into(), "image:heart".into()];
        first.ui.mid_templates_grid = true;
        let saved = encode(&first);
        let mut second = app();
        apply(&mut second, decode(&saved).expect("readable"));
        assert_eq!(second.ui.mid_favorites, first.ui.mid_favorites);
        assert!(second.ui.mid_templates_grid);
        let a = serde_json::to_value(&from_app(&first).ui).unwrap();
        let b = serde_json::to_value(&from_app(&second).ui).unwrap();
        assert_eq!(a["custom_workspaces"], b["custom_workspaces"]);
    }

    #[test]
    fn unreadable_saved_text_is_ignored() {
        assert!(decode("not json").is_none());
    }

    #[test]
    fn writes_only_when_changed_and_at_most_every_two_seconds() {
        let mut a = app();
        let mut saver = Saver::default();
        saver.loaded(&a);
        assert!(saver.due(&a, 10_000.0).is_none(), "nothing changed");
        a.ui.mid_favorites.push("template:Cell".into());
        assert!(saver.due(&a, 10_500.0).is_none(), "too soon");
        assert!(saver.due(&a, 12_100.0).is_some(), "changed and due");
        assert!(saver.due(&a, 15_000.0).is_none(), "already written");
    }
}
