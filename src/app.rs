//! Application state and pure key handling.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use lastref_core::optimize::{OptimizeError, SelectionSuggestion};
use lastref_core::{Index, fewest_snapshots_to_free};

use crate::format::parse_byte_target;
use crate::model_view::{
    DetailEntry, DetailEntryKind, DetailRootInfo, DetailSort, LogicalSnapshot, delete_commands,
    detail_entries, detail_roots, invert_selection, logical_snapshots, parent_dir,
    set_all_selected, toggle_logical,
};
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

/// A non-blocking message shown between the header and the view body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Message text.
    pub message: String,
    /// True for errors, false for informational messages.
    pub is_error: bool,
}

/// Top-level screens inside a loaded index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// "Why is this disk full?" bucket overview.
    Opening,
    /// Snapshot timeline with selection.
    Timeline,
    /// Target-size suggestions.
    Suggestions,
    /// Per-file/folder detail view.
    Detail,
}

impl View {
    /// Cycle to the next view.
    pub fn next(self) -> Self {
        match self {
            Self::Opening => Self::Timeline,
            Self::Timeline => Self::Suggestions,
            Self::Suggestions => Self::Detail,
            Self::Detail => Self::Opening,
        }
    }

    /// Cycle to the previous view.
    pub fn previous(self) -> Self {
        match self {
            Self::Opening => Self::Detail,
            Self::Timeline => Self::Opening,
            Self::Suggestions => Self::Timeline,
            Self::Detail => Self::Suggestions,
        }
    }

    /// Short view label for headers and help.
    pub fn label(self) -> &'static str {
        match self {
            Self::Opening => "why",
            Self::Timeline => "timeline",
            Self::Suggestions => "suggest",
            Self::Detail => "detail",
        }
    }
}

/// Timeline state for a loaded index.
#[derive(Debug, Clone)]
pub struct TimelineState {
    /// Logical snapshots in chronological order.
    pub items: Vec<LogicalSnapshot>,
    /// Focused item index.
    pub focus: usize,
    /// Selected snapshot root ids.
    pub selection: BTreeSet<u64>,
}

impl TimelineState {
    /// Build timeline state from an index.
    pub fn new(index: &Index) -> Self {
        Self {
            items: logical_snapshots(index),
            focus: 0,
            selection: BTreeSet::new(),
        }
    }

    /// The currently focused logical snapshot, if any.
    pub fn focused(&self) -> Option<&LogicalSnapshot> {
        self.items.get(self.focus)
    }
}

/// Result of running the optimizer from the suggestions view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SuggestionOutcome {
    /// A suggestion was found (exact or approximate per `exact`).
    Success(SelectionSuggestion),
    /// The target exceeds the maximum freeable bytes.
    Unreachable {
        /// Maximum bytes freeable by deleting all snapshots.
        max_freeable_bytes: u64,
    },
}

/// State for the suggestions view.
#[derive(Debug, Clone, Default)]
pub struct SuggestionsState {
    /// Target text being edited.
    pub input: String,
    /// Inline parse/validation error.
    pub parse_error: Option<String>,
    /// Last optimizer result.
    pub outcome: Option<SuggestionOutcome>,
}

/// State for the read-only delete-command modal.
#[derive(Debug, Clone, Default)]
pub struct CommandModal {
    /// Vertical scroll offset.
    pub scroll: u16,
}

/// State for the per-file/folder detail view.
#[derive(Debug, Clone)]
pub struct DetailState {
    /// Roots that have file detail records.
    pub roots: Vec<DetailRootInfo>,
    /// Selected root id.
    pub root_id: Option<u64>,
    /// Current directory prefix within the root (`""` for root).
    pub dir: String,
    /// Path filter substring.
    pub filter: String,
    /// True while the filter input is being edited.
    pub editing_filter: bool,
    /// Sort mode.
    pub sort: DetailSort,
    /// Focused entry index.
    pub focus: usize,
    /// Cached entries for the selected root/dir/filter/sort.
    pub entries: Vec<DetailEntry>,
}

impl DetailState {
    /// Build detail state for an index (no root selected until the view opens).
    pub fn new(index: &Index) -> Self {
        Self {
            roots: detail_roots(index),
            root_id: None,
            dir: String::new(),
            filter: String::new(),
            editing_filter: false,
            sort: DetailSort::SizeDesc,
            focus: 0,
            entries: Vec::new(),
        }
    }

    /// Recompute root list and cached entries, dropping invalid selections.
    pub fn refresh_roots(&mut self, index: &Index) {
        self.roots = detail_roots(index);
        if let Some(root_id) = self.root_id
            && !self.roots.iter().any(|root| root.root_id == root_id)
        {
            self.root_id = None;
            self.dir.clear();
            self.filter.clear();
            self.editing_filter = false;
            self.focus = 0;
        }
        self.refresh_entries(index);
    }

    /// Recompute the cached entry list and clamp focus.
    pub fn refresh_entries(&mut self, index: &Index) {
        self.entries = match self.root_id {
            Some(root_id) => detail_entries(index, root_id, &self.dir, &self.filter, self.sort),
            None => Vec::new(),
        };
        let len = self.entries.len();
        self.focus = if len == 0 { 0 } else { self.focus.min(len - 1) };
    }

    /// Select a root, resetting directory/filter/focus when it changes.
    pub fn select_root(&mut self, index: &Index, root_id: Option<u64>) {
        if self.root_id != root_id {
            self.root_id = root_id;
            self.dir.clear();
            self.filter.clear();
            self.editing_filter = false;
            self.focus = 0;
        }
        self.refresh_entries(index);
    }

    /// Cycle root selection forward or backward.
    pub fn cycle_root(&mut self, index: &Index, forward: bool) {
        if self.roots.is_empty() {
            return;
        }
        let current = self
            .root_id
            .and_then(|id| self.roots.iter().position(|root| root.root_id == id));
        let next = match (current, forward) {
            (None, true) => 0,
            (None, false) => self.roots.len() - 1,
            (Some(index), true) => (index + 1) % self.roots.len(),
            (Some(index), false) => (index + self.roots.len() - 1) % self.roots.len(),
        };
        let root_id = self.roots[next].root_id;
        self.select_root(index, Some(root_id));
    }

    /// Currently selected root metadata.
    pub fn root_info(&self) -> Option<&DetailRootInfo> {
        let root_id = self.root_id?;
        self.roots.iter().find(|root| root.root_id == root_id)
    }

    /// Currently focused entry.
    pub fn focused_entry(&self) -> Option<&DetailEntry> {
        self.entries.get(self.focus)
    }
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
    /// Active view.
    pub view: View,
    /// Timeline grouping and selection state.
    pub timeline: TimelineState,
    /// Suggestions input/result state.
    pub suggestions: SuggestionsState,
    /// Detail view state and cached entries.
    pub detail: DetailState,
    /// Read-only delete-command modal when open.
    pub command_modal: Option<CommandModal>,
}

impl LoadedState {
    /// Data bytes freed by the current selection (core math).
    pub fn freed_bytes(&self) -> u64 {
        self.index.freed_bytes(self.timeline.selection.iter())
    }

    /// Metadata bytes freed by the current selection (core math).
    pub fn freed_metadata_bytes(&self) -> u64 {
        self.index
            .freed_metadata_bytes(self.timeline.selection.iter())
    }

    /// Generated read-only delete commands for the current selection.
    pub fn delete_commands(&self) -> crate::model_view::DeleteCommands {
        delete_commands(&self.index, &self.timeline.selection)
    }

    /// Switch the detail root to the focused timeline snapshot when it has
    /// detail records, unless the current root already belongs to that
    /// snapshot.
    pub fn sync_detail_to_focused_snapshot(&mut self) {
        let focused_ids: Vec<u64> = self
            .timeline
            .focused()
            .map(|item| item.roots.iter().map(|root| root.root_id).collect())
            .unwrap_or_default();
        if focused_ids.is_empty() {
            return;
        }
        if self
            .detail
            .root_id
            .is_some_and(|root_id| focused_ids.contains(&root_id))
        {
            return;
        }
        if let Some(root_id) = focused_ids.iter().copied().find(|root_id| {
            self.detail
                .roots
                .iter()
                .any(|info| info.root_id == *root_id)
        }) {
            self.detail.select_root(&self.index, Some(root_id));
        }
    }

    /// Pick a root for the detail view if none is selected.
    pub fn ensure_detail_selection(&mut self) {
        if self
            .detail
            .root_id
            .is_some_and(|root_id| self.detail.roots.iter().any(|root| root.root_id == root_id))
        {
            return;
        }
        let preferred = self
            .timeline
            .focused()
            .and_then(|item| {
                item.roots.iter().find_map(|root| {
                    self.detail
                        .roots
                        .iter()
                        .any(|info| info.root_id == root.root_id)
                        .then_some(root.root_id)
                })
            })
            .or_else(|| {
                self.index.live_roots.iter().find_map(|live| {
                    self.detail
                        .roots
                        .iter()
                        .any(|info| info.root_id == live.root_id)
                        .then_some(live.root_id)
                })
            })
            .or_else(|| self.detail.roots.first().map(|root| root.root_id));
        match preferred {
            Some(root_id) => self.detail.select_root(&self.index, Some(root_id)),
            None => {
                self.detail.root_id = None;
                self.detail.entries.clear();
            }
        }
    }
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

    /// Install a freshly loaded index.
    ///
    /// Reloading the same filesystem keeps the active view, timeline focus,
    /// and selection root ids still present in the new index. Loading a
    /// different filesystem resets to the opening view with an empty
    /// selection.
    pub fn apply_loaded(&mut self, source: IndexSource, index: Index) {
        let next_roots = index.snapshot_root_ids();
        let mut timeline = TimelineState::new(&index);
        let mut detail = DetailState::new(&index);
        let mut view = View::Opening;
        let mut suggestions = SuggestionsState::default();

        if let Some(old) = self.loaded.take()
            && old.index.filesystem.uuid == index.filesystem.uuid
        {
            view = old.view;
            timeline.selection = old
                .timeline
                .selection
                .intersection(&next_roots)
                .copied()
                .collect();
            if !timeline.items.is_empty() {
                timeline.focus = old.timeline.focus.min(timeline.items.len() - 1);
            }
            suggestions.input = old.suggestions.input;
            detail.root_id = old.detail.root_id;
            detail.dir = old.detail.dir;
            detail.filter = old.detail.filter;
            detail.sort = old.detail.sort;
            detail.focus = old.detail.focus;
            detail.refresh_roots(&index);
        }

        if let IndexSource::Path(path) = &source {
            let recent_path = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
            source::remember_recent(&mut self.recents, &recent_path);
            if let Some(file) = &self.recents_file {
                let _ = source::save_recents(file, &self.recents);
            }
        }

        self.loaded = Some(LoadedState {
            source,
            index,
            notice: None,
            view,
            timeline,
            suggestions,
            detail,
            command_modal: None,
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

        if self.loaded.is_none() {
            return Action::None;
        }

        if self
            .loaded
            .as_ref()
            .is_some_and(|loaded| loaded.command_modal.is_some())
        {
            return self.handle_modal_key(key);
        }

        if self
            .loaded
            .as_ref()
            .is_some_and(|loaded| loaded.view == View::Detail && loaded.detail.editing_filter)
        {
            return self.handle_detail_filter_key(key);
        }

        let view = self.loaded.as_ref().map(|loaded| loaded.view);
        if view == Some(View::Suggestions) {
            return self.handle_suggestions_key(key);
        }

        match key.code {
            KeyCode::Char('q') => {
                self.should_quit = true;
                return Action::Quit;
            }
            KeyCode::Char('?') => {
                self.help_open = true;
                return Action::None;
            }
            KeyCode::Char('o') => {
                self.open = Some(OpenState::new());
                if let Some(loaded) = &mut self.loaded {
                    loaded.notice = None;
                }
                return Action::None;
            }
            KeyCode::Char('r') => return self.reload_loaded(),
            KeyCode::Char('1') => return self.set_view(View::Opening),
            KeyCode::Char('2') => return self.set_view(View::Timeline),
            KeyCode::Char('3') => return self.set_view(View::Suggestions),
            KeyCode::Char('4') => return self.set_view(View::Detail),
            KeyCode::Tab => {
                let next = view.unwrap_or(View::Opening).next();
                return self.set_view(next);
            }
            KeyCode::BackTab => {
                let previous = view.unwrap_or(View::Opening).previous();
                return self.set_view(previous);
            }
            KeyCode::Char('d') => {
                self.open_command_modal();
                return Action::None;
            }
            _ => {}
        }

        match view {
            Some(View::Timeline) => self.handle_timeline_key(key),
            Some(View::Detail) => self.handle_detail_key(key),
            _ => {}
        }
        Action::None
    }

    fn set_view(&mut self, view: View) -> Action {
        let previous_view = self.loaded.as_ref().map(|loaded| loaded.view);
        if let Some(loaded) = &mut self.loaded {
            loaded.view = view;
            loaded.notice = None;
            if view == View::Detail && previous_view != Some(View::Detail) {
                if previous_view == Some(View::Timeline) {
                    loaded.sync_detail_to_focused_snapshot();
                }
                loaded.ensure_detail_selection();
            }
        }
        Action::None
    }

    fn reload_loaded(&mut self) -> Action {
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

    fn open_command_modal(&mut self) {
        let Some(loaded) = &mut self.loaded else {
            return;
        };
        if loaded.timeline.selection.is_empty() {
            loaded.notice = Some(Notice {
                message: "select at least one snapshot first to see delete commands".to_string(),
                is_error: false,
            });
            return;
        }
        loaded.notice = None;
        loaded.command_modal = Some(CommandModal::default());
    }

    fn handle_timeline_key(&mut self, key: KeyEvent) {
        let Some(loaded) = &mut self.loaded else {
            return;
        };
        let len = loaded.timeline.items.len();
        match key.code {
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Left | KeyCode::Char('h') => {
                loaded.timeline.focus = loaded.timeline.focus.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Right | KeyCode::Char('l') => {
                if len > 0 && loaded.timeline.focus + 1 < len {
                    loaded.timeline.focus += 1;
                }
            }
            KeyCode::PageUp => {
                loaded.timeline.focus = loaded.timeline.focus.saturating_sub(10);
            }
            KeyCode::PageDown => {
                if len > 0 {
                    loaded.timeline.focus = (loaded.timeline.focus + 10).min(len - 1);
                }
            }
            KeyCode::Home => loaded.timeline.focus = 0,
            KeyCode::End => loaded.timeline.focus = len.saturating_sub(1),
            KeyCode::Enter | KeyCode::Char(' ') => {
                if let Some(item) = loaded.timeline.items.get(loaded.timeline.focus).cloned() {
                    toggle_logical(&mut loaded.timeline.selection, &item);
                }
            }
            KeyCode::Char('a') => {
                set_all_selected(&mut loaded.timeline.selection, &loaded.timeline.items, true);
            }
            KeyCode::Char('c') => {
                set_all_selected(
                    &mut loaded.timeline.selection,
                    &loaded.timeline.items,
                    false,
                );
            }
            KeyCode::Char('i') => {
                invert_selection(&mut loaded.timeline.selection, &loaded.timeline.items);
            }
            _ => return,
        }
        loaded.notice = None;
    }

    fn handle_modal_key(&mut self, key: KeyEvent) -> Action {
        let Some(loaded) = &mut self.loaded else {
            return Action::None;
        };
        match key.code {
            KeyCode::Esc | KeyCode::Char('d') => loaded.command_modal = None,
            KeyCode::Char('q') => {
                self.should_quit = true;
                return Action::Quit;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if let Some(modal) = &mut loaded.command_modal {
                    modal.scroll = modal.scroll.saturating_sub(1);
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if let Some(modal) = &mut loaded.command_modal {
                    modal.scroll = modal.scroll.saturating_add(1);
                }
            }
            KeyCode::PageUp => {
                if let Some(modal) = &mut loaded.command_modal {
                    modal.scroll = modal.scroll.saturating_sub(5);
                }
            }
            KeyCode::PageDown => {
                if let Some(modal) = &mut loaded.command_modal {
                    modal.scroll = modal.scroll.saturating_add(5);
                }
            }
            KeyCode::Home => {
                if let Some(modal) = &mut loaded.command_modal {
                    modal.scroll = 0;
                }
            }
            _ => {}
        }
        Action::None
    }

    fn handle_detail_key(&mut self, key: KeyEvent) {
        let Some(loaded) = &mut self.loaded else {
            return;
        };
        let len = loaded.detail.entries.len();
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                loaded.detail.focus = loaded.detail.focus.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if len > 0 && loaded.detail.focus + 1 < len {
                    loaded.detail.focus += 1;
                }
            }
            KeyCode::PageUp => {
                loaded.detail.focus = loaded.detail.focus.saturating_sub(10);
            }
            KeyCode::PageDown => {
                if len > 0 {
                    loaded.detail.focus = (loaded.detail.focus + 10).min(len - 1);
                }
            }
            KeyCode::Home => loaded.detail.focus = 0,
            KeyCode::End => loaded.detail.focus = len.saturating_sub(1),
            KeyCode::Enter => {
                if let Some(entry) = loaded.detail.entries.get(loaded.detail.focus).cloned()
                    && matches!(entry.kind, DetailEntryKind::Folder { .. })
                {
                    loaded.detail.dir = entry.path;
                    loaded.detail.filter.clear();
                    loaded.detail.focus = 0;
                    loaded.detail.refresh_entries(&loaded.index);
                }
            }
            KeyCode::Backspace | KeyCode::Left => {
                if let Some(parent) = parent_dir(&loaded.detail.dir) {
                    loaded.detail.dir = parent;
                    loaded.detail.filter.clear();
                    loaded.detail.focus = 0;
                    loaded.detail.refresh_entries(&loaded.index);
                }
            }
            KeyCode::Char('[') => loaded.detail.cycle_root(&loaded.index, false),
            KeyCode::Char(']') => loaded.detail.cycle_root(&loaded.index, true),
            KeyCode::Char('/') | KeyCode::Char('f') => {
                loaded.detail.editing_filter = true;
            }
            KeyCode::Char('s') => {
                loaded.detail.sort = loaded.detail.sort.next();
                loaded.detail.focus = 0;
                loaded.detail.refresh_entries(&loaded.index);
            }
            _ => return,
        }
        loaded.notice = None;
    }

    fn handle_detail_filter_key(&mut self, key: KeyEvent) -> Action {
        let Some(loaded) = &mut self.loaded else {
            return Action::None;
        };
        match key.code {
            KeyCode::Enter => loaded.detail.editing_filter = false,
            KeyCode::Esc => {
                loaded.detail.editing_filter = false;
                loaded.detail.filter.clear();
                loaded.detail.focus = 0;
                loaded.detail.refresh_entries(&loaded.index);
            }
            KeyCode::Backspace => {
                loaded.detail.filter.pop();
                loaded.detail.focus = 0;
                loaded.detail.refresh_entries(&loaded.index);
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                loaded.detail.filter.push(c);
                loaded.detail.focus = 0;
                loaded.detail.refresh_entries(&loaded.index);
            }
            _ => {}
        }
        Action::None
    }

    fn handle_suggestions_key(&mut self, key: KeyEvent) -> Action {
        let Some(loaded) = &mut self.loaded else {
            return Action::None;
        };
        match key.code {
            KeyCode::Tab => {
                loaded.view = loaded.view.next();
                loaded.notice = None;
            }
            KeyCode::BackTab => {
                loaded.view = loaded.view.previous();
                loaded.notice = None;
            }
            KeyCode::Esc => {
                loaded.view = View::Timeline;
            }
            KeyCode::Enter => run_suggestion(loaded),
            KeyCode::Backspace => {
                loaded.suggestions.input.pop();
                loaded.suggestions.parse_error = None;
                preview_suggestion(loaded);
            }
            KeyCode::Char('y') => {
                apply_suggestion(loaded);
            }
            KeyCode::Char('t') => {
                if let Some(SuggestionOutcome::Unreachable { max_freeable_bytes }) =
                    loaded.suggestions.outcome.clone()
                {
                    loaded.suggestions.input = max_freeable_bytes.to_string();
                    loaded.suggestions.parse_error = None;
                    run_suggestion(loaded);
                } else {
                    loaded.suggestions.input.push('t');
                    loaded.suggestions.parse_error = None;
                    preview_suggestion(loaded);
                }
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                loaded.suggestions.input.push(c);
                loaded.suggestions.parse_error = None;
                preview_suggestion(loaded);
            }
            _ => {}
        }
        Action::None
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
            KeyCode::Tab | KeyCode::Down | KeyCode::Up => {
                if self.recents.is_empty() {
                    return Action::None;
                }
                let forward = key.code != KeyCode::Up;
                let current = self.open.as_ref().and_then(|open| open.recent_cursor);
                let next = match (current, forward) {
                    (None, true) => 0,
                    (None, false) => self.recents.len() - 1,
                    (Some(index), true) => (index + 1) % self.recents.len(),
                    (Some(index), false) => (index + self.recents.len() - 1) % self.recents.len(),
                };
                if let Some(open) = &mut self.open {
                    open.recent_cursor = Some(next);
                    open.input = self.recents[next].display().to_string();
                    open.error = None;
                }
                return Action::None;
            }
            KeyCode::Enter => {
                let typed = self
                    .open
                    .as_ref()
                    .map(|open| open.input.trim().to_string())
                    .unwrap_or_default();
                let choice = if typed.is_empty() {
                    let index = self
                        .open
                        .as_ref()
                        .and_then(|open| open.recent_cursor)
                        .unwrap_or(0);
                    self.recents
                        .get(index)
                        .or_else(|| self.recents.first())
                        .map(|path| path.display().to_string())
                } else {
                    Some(typed)
                };
                let Some(choice) = choice else {
                    if let Some(open) = &mut self.open {
                        open.error = Some("enter an index path (or '-' for stdin)".to_string());
                    }
                    return Action::None;
                };
                if let Some(open) = &mut self.open {
                    open.error = None;
                    open.input = choice.clone();
                }
                return Action::Load(IndexSource::from_arg(&choice));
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
}

fn run_suggestion(loaded: &mut LoadedState) {
    match parse_byte_target(&loaded.suggestions.input) {
        Err(error) => {
            loaded.suggestions.parse_error = Some(error.to_string());
            loaded.suggestions.outcome = None;
        }
        Ok(target) => {
            loaded.suggestions.parse_error = None;
            loaded.suggestions.outcome =
                Some(match fewest_snapshots_to_free(&loaded.index, target) {
                    Ok(suggestion) => SuggestionOutcome::Success(suggestion),
                    Err(OptimizeError::Unreachable { max_freeable_bytes }) => {
                        SuggestionOutcome::Unreachable { max_freeable_bytes }
                    }
                });
        }
    }
}

/// Update the optimizer result as the user types when the target is valid;
/// incomplete inputs stay quiet until Enter reports a parse error.
fn preview_suggestion(loaded: &mut LoadedState) {
    match parse_byte_target(&loaded.suggestions.input) {
        Ok(target) => {
            loaded.suggestions.parse_error = None;
            loaded.suggestions.outcome =
                Some(match fewest_snapshots_to_free(&loaded.index, target) {
                    Ok(suggestion) => SuggestionOutcome::Success(suggestion),
                    Err(OptimizeError::Unreachable { max_freeable_bytes }) => {
                        SuggestionOutcome::Unreachable { max_freeable_bytes }
                    }
                });
        }
        Err(_) => {
            loaded.suggestions.outcome = None;
        }
    }
}

fn apply_suggestion(loaded: &mut LoadedState) -> bool {
    let Some(SuggestionOutcome::Success(suggestion)) = &loaded.suggestions.outcome else {
        return false;
    };
    let suggested_roots = suggestion.snapshot_root_ids.clone();
    loaded.timeline.selection = suggested_roots.iter().copied().collect();
    if let Some(position) = loaded.timeline.items.iter().position(|item| {
        item.roots
            .iter()
            .any(|root| suggested_roots.contains(&root.root_id))
    }) {
        loaded.timeline.focus = position;
    }
    loaded.view = View::Timeline;
    loaded.notice = Some(Notice {
        message: format!(
            "Applied suggestion: {} root id(s) selected",
            suggested_roots.len()
        ),
        is_error: false,
    });
    true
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

    fn timeline_state(source: IndexSource) -> AppState {
        let mut state = loaded_state(source);
        state.handle_key(key(KeyCode::Char('2')));
        state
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
    fn open_prompt_empty_enter_loads_first_or_selected_recent() {
        let recents = vec![PathBuf::from("/a.jsonl"), PathBuf::from("/b.jsonl")];
        let mut state = AppState::open_prompt(recents.clone(), None);
        assert_eq!(
            state.handle_key(key(KeyCode::Enter)),
            Action::Load(IndexSource::Path(PathBuf::from("/a.jsonl")))
        );
        // Up/Down move the recent selection and fill the path field.
        state.handle_key(key(KeyCode::Up));
        assert_eq!(state.open.as_ref().unwrap().recent_cursor, Some(1));
        assert_eq!(state.open.as_ref().unwrap().input, "/b.jsonl");
        state.handle_key(key(KeyCode::Down));
        assert_eq!(state.open.as_ref().unwrap().input, "/a.jsonl");
        state.handle_key(key(KeyCode::Down));
        assert_eq!(
            state.handle_key(key(KeyCode::Enter)),
            Action::Load(IndexSource::Path(PathBuf::from("/b.jsonl")))
        );
    }

    #[test]
    fn open_prompt_typed_path_overrides_recent_selection() {
        let recents = vec![PathBuf::from("/a.jsonl")];
        let mut state = AppState::open_prompt(recents, None);
        for c in "/typed.jsonl".chars() {
            state.handle_key(key(KeyCode::Char(c)));
        }
        assert_eq!(
            state.handle_key(key(KeyCode::Enter)),
            Action::Load(IndexSource::Path(PathBuf::from("/typed.jsonl")))
        );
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
        let mut state = timeline_state(IndexSource::Path(PathBuf::from("/index.jsonl")));
        state.handle_key(key(KeyCode::Char('o')));
        assert!(state.open.is_some());
        assert!(state.loaded.is_some());
        assert_eq!(state.handle_key(key(KeyCode::Esc)), Action::None);
        assert!(state.open.is_none());
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Timeline);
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

    #[test]
    fn reload_same_filesystem_preserves_selection_view_and_focus() {
        let mut state = timeline_state(IndexSource::Path(PathBuf::from("/index.jsonl")));
        state.handle_key(key(KeyCode::Char(' ')));
        state.handle_key(key(KeyCode::Down));
        state.handle_key(key(KeyCode::Char(' ')));
        assert_eq!(
            state.loaded.as_ref().unwrap().timeline.selection,
            BTreeSet::from([257, 258])
        );

        let mut reloaded = fixture();
        reloaded
            .snapshots
            .retain(|snapshot| snapshot.root_id != 258);
        reloaded.groups.retain(|group| !group.owners.contains(&258));
        // Keep totals consistent enough for this state-level test.
        reloaded.files.clear();
        reloaded.metadata_groups.clear();
        state.apply_loaded(IndexSource::Path(PathBuf::from("/index.jsonl")), reloaded);
        let loaded = state.loaded.as_ref().unwrap();
        assert_eq!(loaded.view, View::Timeline);
        assert_eq!(
            loaded.timeline.selection,
            BTreeSet::from([257]),
            "stale root id 258 must be dropped"
        );
        assert_eq!(loaded.timeline.focus, 0);
    }

    #[test]
    fn reload_different_filesystem_resets_view_and_selection() {
        let mut state = timeline_state(IndexSource::Path(PathBuf::from("/index.jsonl")));
        state.handle_key(key(KeyCode::Char(' ')));
        let mut different = fixture();
        different.filesystem.uuid = "99999999-8888-7777-6666-555555555555".to_string();
        state.apply_loaded(IndexSource::Path(PathBuf::from("/other.jsonl")), different);
        let loaded = state.loaded.as_ref().unwrap();
        assert_eq!(loaded.view, View::Opening);
        assert!(loaded.timeline.selection.is_empty());
    }

    #[test]
    fn view_switching_with_digits_and_tab() {
        let mut state = loaded_state(IndexSource::Stdin);
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Opening);
        state.handle_key(key(KeyCode::Char('2')));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Timeline);
        state.handle_key(key(KeyCode::Char('3')));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Suggestions);
        state.handle_key(key(KeyCode::Tab));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Detail);
        state.handle_key(key(KeyCode::BackTab));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Suggestions);
        state.handle_key(key(KeyCode::Esc));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Timeline);
        state.handle_key(key(KeyCode::Char('4')));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Detail);
        state.handle_key(key(KeyCode::Char('1')));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Opening);
    }

    #[test]
    fn timeline_focus_toggle_select_all_clear_invert() {
        let mut state = timeline_state(IndexSource::Stdin);
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.timeline.focus, 0);
            assert_eq!(loaded.timeline.items.len(), 2);
        }
        state.handle_key(key(KeyCode::Up));
        assert_eq!(state.loaded.as_ref().unwrap().timeline.focus, 0);
        state.handle_key(key(KeyCode::Down));
        assert_eq!(state.loaded.as_ref().unwrap().timeline.focus, 1);
        state.handle_key(key(KeyCode::Down));
        assert_eq!(state.loaded.as_ref().unwrap().timeline.focus, 1);
        state.handle_key(key(KeyCode::End));
        assert_eq!(state.loaded.as_ref().unwrap().timeline.focus, 1);
        state.handle_key(key(KeyCode::Home));
        assert_eq!(state.loaded.as_ref().unwrap().timeline.focus, 0);

        state.handle_key(key(KeyCode::Char(' ')));
        assert_eq!(
            state.loaded.as_ref().unwrap().timeline.selection,
            BTreeSet::from([257])
        );
        // Core math matches the selection.
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.freed_bytes(), loaded.index.freed_bytes([257]));
        }
        state.handle_key(key(KeyCode::Char('a')));
        assert_eq!(
            state.loaded.as_ref().unwrap().timeline.selection,
            BTreeSet::from([257, 258])
        );
        state.handle_key(key(KeyCode::Char('i')));
        assert!(state.loaded.as_ref().unwrap().timeline.selection.is_empty());
        state.handle_key(key(KeyCode::Char('a')));
        state.handle_key(key(KeyCode::Char('c')));
        assert!(state.loaded.as_ref().unwrap().timeline.selection.is_empty());
    }

    #[test]
    fn timeline_timeshift_toggle_selects_all_roots() {
        // Build a Timeshift two-root index from the fixture's two snapshots.
        let mut index = fixture();
        index.snapshots[0].manager = "timeshift".to_string();
        index.snapshots[0].display_name = "2026-01-01_00-00-00".to_string();
        index.snapshots[0].timestamp = Some("2026-01-01T00:00:00Z".to_string());
        index.snapshots[1].manager = "timeshift".to_string();
        index.snapshots[1].display_name = "2026-01-01_00-00-00".to_string();
        index.snapshots[1].timestamp = Some("2026-01-01T00:00:00Z".to_string());
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        state.handle_key(key(KeyCode::Char('2')));
        assert_eq!(state.loaded.as_ref().unwrap().timeline.items.len(), 1);
        state.handle_key(key(KeyCode::Char(' ')));
        assert_eq!(
            state.loaded.as_ref().unwrap().timeline.selection,
            BTreeSet::from([257, 258])
        );
    }

    #[test]
    fn command_modal_requires_selection_and_scrolls_and_closes() {
        let mut state = timeline_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('d')));
        let loaded = state.loaded.as_ref().unwrap();
        assert!(loaded.command_modal.is_none());
        assert!(
            loaded
                .notice
                .as_ref()
                .unwrap()
                .message
                .contains("select at least one")
        );

        state.handle_key(key(KeyCode::Char(' ')));
        state.handle_key(key(KeyCode::Char('d')));
        assert!(state.loaded.as_ref().unwrap().command_modal.is_some());
        state.handle_key(key(KeyCode::Down));
        assert_eq!(
            state
                .loaded
                .as_ref()
                .unwrap()
                .command_modal
                .as_ref()
                .unwrap()
                .scroll,
            1
        );
        state.handle_key(key(KeyCode::PageUp));
        assert_eq!(
            state
                .loaded
                .as_ref()
                .unwrap()
                .command_modal
                .as_ref()
                .unwrap()
                .scroll,
            0
        );
        state.handle_key(key(KeyCode::Esc));
        assert!(state.loaded.as_ref().unwrap().command_modal.is_none());
    }

    #[test]
    fn opening_view_can_open_command_modal_with_selection() {
        let mut state = timeline_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char(' ')));
        state.handle_key(key(KeyCode::Char('1')));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Opening);
        state.handle_key(key(KeyCode::Char('d')));
        assert!(state.loaded.as_ref().unwrap().command_modal.is_some());
    }

    #[test]
    fn suggestions_input_accepts_digits_without_switching_views() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('3')));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Suggestions);
        for c in "10 GiB".chars() {
            state.handle_key(key(KeyCode::Char(c)));
        }
        let loaded = state.loaded.as_ref().unwrap();
        assert_eq!(loaded.view, View::Suggestions);
        assert_eq!(loaded.suggestions.input, "10 GiB");
        // Lowercase q is typed into the target input, not quit.
        state.handle_key(key(KeyCode::Char('q')));
        assert!(!state.should_quit);
        assert_eq!(state.loaded.as_ref().unwrap().suggestions.input, "10 GiBq");
    }

    #[test]
    fn suggestions_parse_error_is_inline() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('3')));
        for c in "10 GB".chars() {
            state.handle_key(key(KeyCode::Char(c)));
        }
        state.handle_key(key(KeyCode::Enter));
        let suggestions = &state.loaded.as_ref().unwrap().suggestions;
        assert!(suggestions.outcome.is_none());
        assert!(
            suggestions
                .parse_error
                .as_deref()
                .unwrap()
                .contains("ambiguous")
        );
    }

    #[test]
    fn suggestions_success_and_apply_to_timeline() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('3')));
        for c in "2048 B".chars() {
            state.handle_key(key(KeyCode::Char(c)));
        }
        state.handle_key(key(KeyCode::Enter));
        let outcome = state
            .loaded
            .as_ref()
            .unwrap()
            .suggestions
            .outcome
            .clone()
            .unwrap();
        let SuggestionOutcome::Success(suggestion) = outcome else {
            panic!("expected a success outcome");
        };
        assert!(suggestion.exact);
        assert!(!suggestion.snapshot_root_ids.is_empty());
        state.handle_key(key(KeyCode::Char('y')));
        let loaded = state.loaded.as_ref().unwrap();
        assert_eq!(loaded.view, View::Timeline);
        assert_eq!(
            loaded.timeline.selection,
            suggestion.snapshot_root_ids.into_iter().collect()
        );
        assert_eq!(
            loaded.freed_bytes(),
            loaded.index.freed_bytes(loaded.timeline.selection.iter())
        );
    }

    #[test]
    fn suggestions_unreachable_and_set_max_shortcut() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('3')));
        for c in "1 TiB".chars() {
            state.handle_key(key(KeyCode::Char(c)));
        }
        state.handle_key(key(KeyCode::Enter));
        let outcome = state
            .loaded
            .as_ref()
            .unwrap()
            .suggestions
            .outcome
            .clone()
            .unwrap();
        let SuggestionOutcome::Unreachable { max_freeable_bytes } = outcome else {
            panic!("expected unreachable");
        };
        assert_eq!(max_freeable_bytes, 2048 + 4096);
        // y does nothing on an unreachable outcome.
        state.handle_key(key(KeyCode::Char('y')));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Suggestions);
        // t fills the target with the maximum and reruns the optimizer.
        state.handle_key(key(KeyCode::Char('t')));
        let loaded = state.loaded.as_ref().unwrap();
        assert_eq!(loaded.suggestions.input, max_freeable_bytes.to_string());
        match loaded.suggestions.outcome.as_ref().unwrap() {
            SuggestionOutcome::Success(suggestion) => {
                assert_eq!(suggestion.freed_bytes, max_freeable_bytes);
                assert!(suggestion.exact);
            }
            other => panic!("expected success after t, got {other:?}"),
        }
    }

    #[test]
    fn suggestions_preview_updates_live_while_typing() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('3')));
        for c in "2048 B".chars() {
            state.handle_key(key(KeyCode::Char(c)));
        }
        let loaded = state.loaded.as_ref().unwrap();
        let outcome = loaded.suggestions.outcome.as_ref().expect("live result");
        match outcome {
            SuggestionOutcome::Success(suggestion) => {
                assert_eq!(suggestion.freed_bytes, 2048);
                assert!(suggestion.exact);
            }
            other => panic!("expected live success, got {other:?}"),
        }
        assert!(loaded.suggestions.parse_error.is_none());

        // Incomplete input stays quiet while typing; Enter reports the error.
        state.handle_key(key(KeyCode::Char('x')));
        let loaded = state.loaded.as_ref().unwrap();
        assert!(loaded.suggestions.outcome.is_none());
        assert!(loaded.suggestions.parse_error.is_none());
        state.handle_key(key(KeyCode::Enter));
        assert!(
            state
                .loaded
                .as_ref()
                .unwrap()
                .suggestions
                .parse_error
                .is_some()
        );
    }

    #[test]
    fn suggestions_esc_returns_to_timeline_and_table_cycles() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('3')));
        state.handle_key(key(KeyCode::Esc));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Timeline);
        state.handle_key(key(KeyCode::Char('3')));
        state.handle_key(key(KeyCode::Tab));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Detail);
        state.handle_key(key(KeyCode::Tab));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Opening);
    }

    #[test]
    fn detail_view_picks_focused_snapshot_root_and_cycles_roots() {
        let mut state = timeline_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.view, View::Detail);
            assert_eq!(loaded.detail.root_id, Some(257));
            assert_eq!(loaded.detail.roots.len(), 3);
            assert_eq!(loaded.detail.entries.len(), 1);
            assert_eq!(loaded.detail.entries[0].path, "/file.bin");
        }
        state.handle_key(key(KeyCode::Char('[')));
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.detail.root_id, Some(256));
            assert_eq!(loaded.detail.entries.len(), 2);
        }
        state.handle_key(key(KeyCode::Char(']')));
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(257));
        state.handle_key(key(KeyCode::Char(']')));
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(258));
    }

    #[test]
    fn detail_folder_drilldown_and_up() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.detail.select_root(&loaded.index, Some(256));
            assert_eq!(
                loaded
                    .detail
                    .entries
                    .iter()
                    .map(|e| e.path.as_str())
                    .collect::<Vec<_>>(),
                vec!["/file.bin", "/dir"]
            );
        }
        state.handle_key(key(KeyCode::End));
        assert_eq!(state.loaded.as_ref().unwrap().detail.focus, 1);
        state.handle_key(key(KeyCode::Enter));
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.detail.dir, "/dir");
            assert_eq!(loaded.detail.entries.len(), 1);
            assert_eq!(loaded.detail.entries[0].path, "/dir/other.bin");
        }
        state.handle_key(key(KeyCode::Backspace));
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.detail.dir, "");
            assert_eq!(loaded.detail.entries.len(), 2);
        }
    }

    #[test]
    fn detail_root_cycle_resets_directory_and_filter() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.detail.select_root(&loaded.index, Some(256));
            loaded.detail.dir = "/dir".to_string();
            loaded.detail.filter = "other".to_string();
            loaded.detail.refresh_entries(&loaded.index);
        }
        assert_eq!(state.loaded.as_ref().unwrap().detail.entries.len(), 1);
        state.handle_key(key(KeyCode::Char('[')));
        let loaded = state.loaded.as_ref().unwrap();
        assert_eq!(loaded.detail.dir, "");
        assert_eq!(loaded.detail.filter, "");
        assert_eq!(loaded.detail.focus, 0);
    }

    #[test]
    fn detail_filter_editing_captures_text_and_digits() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.detail.select_root(&loaded.index, Some(256));
        }
        state.handle_key(key(KeyCode::Char('/')));
        assert!(state.loaded.as_ref().unwrap().detail.editing_filter);
        for c in "DIR".chars() {
            state.handle_key(key(KeyCode::Char(c)));
        }
        // Digits and q are typed into the filter, not treated as view/quit keys.
        state.handle_key(key(KeyCode::Char('1')));
        state.handle_key(key(KeyCode::Char('q')));
        assert!(!state.should_quit);
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.view, View::Detail);
            assert_eq!(loaded.detail.filter, "DIR1q");
        }
        state.handle_key(key(KeyCode::Backspace));
        state.handle_key(key(KeyCode::Backspace));
        state.handle_key(key(KeyCode::Backspace));
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.detail.filter, "DI");
            assert_eq!(loaded.detail.entries.len(), 1);
        }
        // Enter finishes editing and keeps the filter.
        state.handle_key(key(KeyCode::Enter));
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert!(!loaded.detail.editing_filter);
            assert_eq!(loaded.detail.filter, "DI");
            assert_eq!(loaded.detail.entries[0].path, "/dir");
        }
        // Re-enter editing and Esc clears the filter.
        state.handle_key(key(KeyCode::Char('/')));
        state.handle_key(key(KeyCode::Esc));
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert!(!loaded.detail.editing_filter);
            assert_eq!(loaded.detail.filter, "");
            assert_eq!(loaded.detail.entries.len(), 2);
        }
    }

    #[test]
    fn detail_sort_key_cycles_order() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.detail.select_root(&loaded.index, Some(256));
            assert_eq!(loaded.detail.sort, DetailSort::SizeDesc);
            assert_eq!(loaded.detail.entries[0].path, "/file.bin");
        }
        state.handle_key(key(KeyCode::Char('s')));
        assert_eq!(
            state.loaded.as_ref().unwrap().detail.sort,
            DetailSort::ExclusiveDesc
        );
        state.handle_key(key(KeyCode::Char('s')));
        assert_eq!(
            state.loaded.as_ref().unwrap().detail.sort,
            DetailSort::SharedDesc
        );
        state.handle_key(key(KeyCode::Char('s')));
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.detail.sort, DetailSort::PathAsc);
            assert_eq!(loaded.detail.entries[0].path, "/dir");
        }
        state.handle_key(key(KeyCode::Char('s')));
        assert_eq!(
            state.loaded.as_ref().unwrap().detail.sort,
            DetailSort::SizeDesc
        );
    }

    #[test]
    fn detail_missing_records_keeps_views_usable() {
        let mut index = fixture();
        index.files.clear();
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        state.handle_key(key(KeyCode::Char('4')));
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.view, View::Detail);
            assert!(loaded.detail.root_id.is_none());
            assert!(loaded.detail.entries.is_empty());
        }
        state.handle_key(key(KeyCode::Char('s')));
        state.handle_key(key(KeyCode::Char('/')));
        state.handle_key(key(KeyCode::Esc));
        state.handle_key(key(KeyCode::Char('2')));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Timeline);
    }

    #[test]
    fn detail_state_survives_same_filesystem_reload() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.detail.select_root(&loaded.index, Some(256));
            loaded.detail.dir = "/dir".to_string();
            loaded.detail.filter = "other".to_string();
            loaded.detail.sort = DetailSort::PathAsc;
            loaded.detail.refresh_entries(&loaded.index);
        }
        let index = fixture();
        state.apply_loaded(IndexSource::Stdin, index);
        {
            let loaded = state.loaded.as_ref().unwrap();
            assert_eq!(loaded.detail.root_id, Some(256));
            assert_eq!(loaded.detail.dir, "/dir");
            assert_eq!(loaded.detail.filter, "other");
            assert_eq!(loaded.detail.sort, DetailSort::PathAsc);
            assert_eq!(loaded.detail.entries.len(), 1);
        }
    }

    #[test]
    fn detail_command_modal_and_global_keys_still_work() {
        let mut state = timeline_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char(' ')));
        state.handle_key(key(KeyCode::Char('4')));
        state.handle_key(key(KeyCode::Char('d')));
        assert!(state.loaded.as_ref().unwrap().command_modal.is_some());
        state.handle_key(key(KeyCode::Esc));
        state.handle_key(key(KeyCode::Char('?')));
        assert!(state.help_open);
        state.handle_key(key(KeyCode::Esc));
        state.handle_key(key(KeyCode::Char('q')));
        assert!(state.should_quit);
    }

    #[test]
    fn entering_detail_from_timeline_follows_focused_snapshot() {
        let mut state = timeline_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(257));
        // User cycles to another root while staying in detail.
        state.handle_key(key(KeyCode::Char(']')));
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(258));
        // Returning from timeline with the same focus retargets to the focused snapshot.
        state.handle_key(key(KeyCode::Char('2')));
        state.handle_key(key(KeyCode::Char('4')));
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(257));
        // Focusing snapshot 2 in timeline then opening detail selects root 258.
        state.handle_key(key(KeyCode::Char('2')));
        state.handle_key(key(KeyCode::Down));
        state.handle_key(key(KeyCode::Char('4')));
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(258));
    }

    #[test]
    fn detail_entering_from_non_timeline_keeps_chosen_root() {
        let mut state = timeline_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        state.handle_key(key(KeyCode::Char('[')));
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(256));
        state.handle_key(key(KeyCode::Char('1')));
        state.handle_key(key(KeyCode::Char('4')));
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(256));
    }

    #[test]
    fn detail_going_up_clears_filter() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.detail.select_root(&loaded.index, Some(256));
            loaded.detail.dir = "/dir".to_string();
            loaded.detail.filter = "other".to_string();
            loaded.detail.refresh_entries(&loaded.index);
        }
        state.handle_key(key(KeyCode::Backspace));
        let loaded = state.loaded.as_ref().unwrap();
        assert_eq!(loaded.detail.dir, "");
        assert_eq!(loaded.detail.filter, "");
        assert_eq!(loaded.detail.entries.len(), 2);
    }

    #[test]
    fn detail_filter_escape_clears_and_enter_keeps() {
        let mut state = loaded_state(IndexSource::Stdin);
        state.handle_key(key(KeyCode::Char('4')));
        state.handle_key(key(KeyCode::Char('/')));
        state.handle_key(key(KeyCode::Char('f')));
        state.handle_key(key(KeyCode::Enter));
        assert_eq!(state.loaded.as_ref().unwrap().detail.filter, "f");
        assert!(!state.loaded.as_ref().unwrap().detail.editing_filter);
        state.handle_key(key(KeyCode::Char('/')));
        state.handle_key(key(KeyCode::Esc));
        assert_eq!(state.loaded.as_ref().unwrap().detail.filter, "");
        assert!(!state.loaded.as_ref().unwrap().detail.editing_filter);
    }
}
