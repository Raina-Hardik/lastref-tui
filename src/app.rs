//! Application state and pure key handling.

use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use lastref_core::Index;

use crate::source::{self, IndexSource};

/// Side effect requested by key handling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Nothing to do.
    None,
    /// Quit the application.
    Quit,
    /// Load (or reload) an index from this source.
    Load(IndexSource),
}

/// A non-blocking message shown in the loaded view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Message text.
    pub message: String,
    /// True for errors, false for informational messages.
    pub is_error: bool,
}

/// State for a loaded index.
#[derive(Debug, Clone)]
pub struct LoadedState {
    /// Where the index was loaded from.
    pub source: IndexSource,
    /// Validated index from `lastref-core`.
    pub index: Index,
    /// Last reload or informational notice.
    pub notice: Option<Notice>,
}

/// State for the open-index prompt.
#[derive(Debug, Clone, Default)]
pub struct OpenState {
    /// Path text being edited.
    pub input: String,
    /// Inline error from the last failed load.
    pub error: Option<String>,
    /// Index into recents cycled with Tab.
    pub recent_cursor: Option<usize>,
}

impl OpenState {
    /// Fresh empty prompt.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Complete application state.
#[derive(Debug, Clone)]
pub struct AppState {
    /// Currently loaded index, if any.
    pub loaded: Option<LoadedState>,
    /// Open prompt, if active.
    pub open: Option<OpenState>,
    /// Help overlay visibility.
    pub help_open: bool,
    /// Set when the event loop should exit.
    pub should_quit: bool,
    /// Recent index paths, newest first.
    pub recents: Vec<PathBuf>,
    /// Where recents are persisted (None disables persistence, e.g. in tests).
    pub recents_file: Option<PathBuf>,
}

impl AppState {
    /// Start with the open prompt and no loaded index.
    pub fn open_prompt(recents: Vec<PathBuf>, recents_file: Option<PathBuf>) -> Self {
        Self {
            loaded: None,
            open: Some(OpenState::new()),
            help_open: false,
            should_quit: false,
            recents,
            recents_file,
        }
    }

    /// Start with an already validated index.
    pub fn loaded(
        source: IndexSource,
        index: Index,
        recents: Vec<PathBuf>,
        recents_file: Option<PathBuf>,
    ) -> Self {
        let mut state = Self {
            loaded: None,
            open: None,
            help_open: false,
            should_quit: false,
            recents,
            recents_file,
        };
        state.apply_loaded(source, index);
        state
    }

    /// Install a successfully loaded index, close the prompt, and record the path.
    pub fn apply_loaded(&mut self, source: IndexSource, index: Index) {
        if let IndexSource::Path(path) = &source {
            source::remember_recent(&mut self.recents, path);
            if let Some(file) = &self.recents_file {
                let _ = source::save_recents(file, &self.recents);
            }
        }
        self.loaded = Some(LoadedState {
            source,
            index,
            notice: None,
        });
        self.open = None;
        self.help_open = false;
    }

    /// Show a load failure in the open prompt or as a reload notice.
    pub fn apply_load_error(&mut self, message: String) {
        if let Some(open) = &mut self.open {
            open.error = Some(message);
        } else if let Some(loaded) = &mut self.loaded {
            loaded.notice = Some(Notice {
                message: format!("reload failed: {message}"),
                is_error: true,
            });
        }
    }

    /// Handle one key press and return any side effect for the caller.
    pub fn handle_key(&mut self, key: KeyEvent) -> Action {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) {
            self.should_quit = true;
            return Action::Quit;
        }

        if self.help_open {
            match key.code {
                KeyCode::Esc | KeyCode::Char('?') => self.help_open = false,
                KeyCode::Char('q') => {
                    self.should_quit = true;
                    return Action::Quit;
                }
                _ => {}
            }
            return Action::None;
        }

        if self.open.is_some() {
            return self.handle_open_key(key);
        }
        self.handle_loaded_key(key)
    }

    fn handle_open_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => {
                self.open = None;
                if self.loaded.is_none() {
                    self.should_quit = true;
                    return Action::Quit;
                }
                return Action::None;
            }
            KeyCode::Tab => {
                if self.recents.is_empty() {
                    return Action::None;
                }
                let next = match self.open.as_ref().and_then(|open| open.recent_cursor) {
                    Some(index) if index + 1 < self.recents.len() => index + 1,
                    _ => 0,
                };
                if let Some(open) = &mut self.open {
                    open.recent_cursor = Some(next);
                    open.input = self.recents[next].display().to_string();
                    open.error = None;
                }
                return Action::None;
            }
            KeyCode::Enter => {
                let Some(open) = self.open.as_mut() else {
                    return Action::None;
                };
                let input = open.input.trim().to_string();
                if input.is_empty() {
                    open.error = Some("enter an index path (or '-' for stdin)".to_string());
                    return Action::None;
                }
                open.error = None;
                return Action::Load(IndexSource::from_arg(&input));
            }
            _ => {}
        }

        let Some(open) = self.open.as_mut() else {
            return Action::None;
        };
        match key.code {
            KeyCode::Backspace => {
                open.input.pop();
                open.error = None;
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                open.input.push(c);
                open.error = None;
            }
            _ => {}
        }
        Action::None
    }

    fn handle_loaded_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Char('q') => {
                self.should_quit = true;
                Action::Quit
            }
            KeyCode::Char('?') => {
                self.help_open = true;
                Action::None
            }
            KeyCode::Char('o') => {
                self.open = Some(OpenState::new());
                if let Some(loaded) = &mut self.loaded {
                    loaded.notice = None;
                }
                Action::None
            }
            KeyCode::Char('r') => {
                let Some(loaded) = &mut self.loaded else {
                    return Action::None;
                };
                match &loaded.source {
                    IndexSource::Path(path) => {
                        let source = IndexSource::Path(path.clone());
                        loaded.notice = None;
                        Action::Load(source)
                    }
                    IndexSource::Stdin => {
                        loaded.notice = Some(Notice {
                            message: "stdin index cannot be reloaded".to_string(),
                            is_error: false,
                        });
                        Action::None
                    }
                }
            }
            _ => Action::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V2_FIXTURE: &str = include_str!("../tests/fixtures/snapper-v2.jsonl");

    fn fixture() -> Index {
        lastref_core::read_index_str(V2_FIXTURE).unwrap()
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn loaded_state(source: IndexSource) -> AppState {
        AppState::loaded(source, fixture(), Vec::new(), None)
    }

    #[test]
    fn open_prompt_accepts_typed_path_and_enter_loads() {
        let mut state = AppState::open_prompt(Vec::new(), None);
        for c in "/tmp/index.jsonl".chars() {
            assert_eq!(state.handle_key(key(KeyCode::Char(c))), Action::None);
        }
        assert_eq!(state.handle_key(key(KeyCode::Backspace)), Action::None);
        assert_eq!(state.handle_key(key(KeyCode::Char('l'))), Action::None);
        assert_eq!(
            state.handle_key(key(KeyCode::Enter)),
            Action::Load(IndexSource::Path(PathBuf::from("/tmp/index.jsonl")))
        );
    }

    #[test]
    fn open_prompt_dash_loads_stdin() {
        let mut state = AppState::open_prompt(Vec::new(), None);
        state.handle_key(key(KeyCode::Char('-')));
        assert_eq!(
            state.handle_key(key(KeyCode::Enter)),
            Action::Load(IndexSource::Stdin)
        );
    }

    #[test]
    fn open_prompt_empty_input_shows_error() {
        let mut state = AppState::open_prompt(Vec::new(), None);
        assert_eq!(state.handle_key(key(KeyCode::Enter)), Action::None);
        assert!(
            state
                .open
                .as_ref()
                .unwrap()
                .error
                .as_deref()
                .unwrap()
                .contains("enter an index path")
        );
    }

    #[test]
    fn open_prompt_esc_quits_when_no_index_is_loaded() {
        let mut state = AppState::open_prompt(Vec::new(), None);
        assert_eq!(state.handle_key(key(KeyCode::Esc)), Action::Quit);
        assert!(state.should_quit);
        assert!(state.open.is_none());
    }

    #[test]
    fn open_prompt_tab_cycles_recents() {
        let recents = vec![PathBuf::from("/a.jsonl"), PathBuf::from("/b.jsonl")];
        let mut state = AppState::open_prompt(recents, None);
        state.handle_key(key(KeyCode::Tab));
        assert_eq!(state.open.as_ref().unwrap().input, "/a.jsonl");
        state.handle_key(key(KeyCode::Tab));
        assert_eq!(state.open.as_ref().unwrap().input, "/b.jsonl");
        state.handle_key(key(KeyCode::Tab));
        assert_eq!(state.open.as_ref().unwrap().input, "/a.jsonl");
    }

    #[test]
    fn loaded_help_toggles_and_ctrl_c_quits() {
        let mut state = loaded_state(IndexSource::Path(PathBuf::from("/index.jsonl")));
        assert_eq!(state.handle_key(key(KeyCode::Char('?'))), Action::None);
        assert!(state.help_open);
        assert_eq!(state.handle_key(key(KeyCode::Esc)), Action::None);
        assert!(!state.help_open);
        state.handle_key(key(KeyCode::Char('?')));
        assert_eq!(state.handle_key(key(KeyCode::Char('?'))), Action::None);
        assert!(!state.help_open);

        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(state.handle_key(ctrl_c), Action::Quit);
        assert!(state.should_quit);
    }

    #[test]
    fn loaded_q_quits_without_modifiers_only() {
        let mut state = loaded_state(IndexSource::Path(PathBuf::from("/index.jsonl")));
        assert_eq!(state.handle_key(key(KeyCode::Char('q'))), Action::Quit);
        assert!(state.should_quit);
    }

    #[test]
    fn loaded_reload_path_returns_load_action() {
        let path = PathBuf::from("/index.jsonl");
        let mut state = loaded_state(IndexSource::Path(path.clone()));
        assert_eq!(
            state.handle_key(key(KeyCode::Char('r'))),
            Action::Load(IndexSource::Path(path))
        );
    }

    #[test]
    fn loaded_reload_stdin_sets_info_notice() {
        let mut state = loaded_state(IndexSource::Stdin);
        assert_eq!(state.handle_key(key(KeyCode::Char('r'))), Action::None);
        let notice = state.loaded.as_ref().unwrap().notice.as_ref().unwrap();
        assert!(!notice.is_error);
        assert!(notice.message.contains("stdin index cannot be reloaded"));
    }

    #[test]
    fn reload_error_keeps_previous_index_and_shows_notice() {
        let mut state = loaded_state(IndexSource::Path(PathBuf::from("/index.jsonl")));
        let before = state.loaded.as_ref().unwrap().index.clone();
        state.apply_load_error("boom".to_string());
        let loaded = state.loaded.as_ref().unwrap();
        assert_eq!(loaded.index, before);
        assert!(
            loaded
                .notice
                .as_ref()
                .unwrap()
                .message
                .contains("reload failed: boom")
        );
    }

    #[test]
    fn open_from_loaded_and_esc_returns_to_loaded() {
        let mut state = loaded_state(IndexSource::Path(PathBuf::from("/index.jsonl")));
        state.handle_key(key(KeyCode::Char('o')));
        assert!(state.open.is_some());
        assert!(state.loaded.is_some());
        assert_eq!(state.handle_key(key(KeyCode::Esc)), Action::None);
        assert!(state.open.is_none());
        assert!(state.loaded.is_some());
        assert!(!state.should_quit);
    }

    #[test]
    fn apply_loaded_records_recent_and_persists() {
        let dir = tempfile::tempdir().unwrap();
        let recents_file = dir.path().join("lastref").join("recent-indexes");
        let path = PathBuf::from("/tmp/some-index.jsonl");
        let mut state = AppState::open_prompt(Vec::new(), Some(recents_file.clone()));
        state.apply_loaded(IndexSource::Path(path.clone()), fixture());
        assert_eq!(state.recents, vec![path]);
        assert_eq!(source::load_recents(&recents_file), state.recents);
        assert!(state.open.is_none());
    }

    #[test]
    fn apply_loaded_from_stdin_does_not_record_recent() {
        let mut state = AppState::open_prompt(Vec::new(), None);
        state.apply_loaded(IndexSource::Stdin, fixture());
        assert!(state.recents.is_empty());
        assert!(state.open.is_none());
    }
}
