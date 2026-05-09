#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTab {
    Documents,
    Crawl,
    Jobs,
    Config,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusZone {
    TabBar,
    SourceList,
    DetailPane,
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiJobKind {
    Crawl,
    Import,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiJobStatus {
    Running,
    Ok,
    Failed,
    Skipped,
}

#[derive(Debug, Clone)]
pub struct UiJob {
    pub id: usize,
    pub kind: UiJobKind,
    pub target: String,
    pub status: UiJobStatus,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct UiState {
    pub active_tab: UiTab,
    pub jobs: Vec<UiJob>,
    next_job_id: usize,
    pub status: String,
    pub dirty_sources: bool,
    pub sources: Vec<crate::model::config::Source>,
    pub selected_source_index: Option<usize>,
    pub sources_path: Option<std::path::PathBuf>,
    pub source_editor: Option<crate::tui::screens::source_editor::SourceEditorState>,
    pub collections: Vec<String>,
    pub selected_collection_index: Option<usize>,
    pub import_path: String,
    pub skip_existing: bool,
    pub confirm_quit: bool,
    pub focus: FocusZone,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            active_tab: UiTab::Documents,
            jobs: Vec::new(),
            next_job_id: 1,
            status: String::new(),
            dirty_sources: false,
            sources: Vec::new(),
            selected_source_index: None,
            sources_path: None,
            source_editor: None,
            collections: Vec::new(),
            selected_collection_index: None,
            import_path: String::from("./data/crawled"),
            skip_existing: true,
            confirm_quit: false,
            focus: FocusZone::TabBar,
        }
    }
}

impl UiState {
    pub fn next_tab(&mut self) {
        self.focus = FocusZone::TabBar;
        self.active_tab = match self.active_tab {
            UiTab::Documents => UiTab::Crawl,
            UiTab::Crawl => UiTab::Jobs,
            UiTab::Jobs => UiTab::Config,
            UiTab::Config => UiTab::Documents,
        };
    }

    pub fn previous_tab(&mut self) {
        self.focus = FocusZone::TabBar;
        self.active_tab = match self.active_tab {
            UiTab::Documents => UiTab::Config,
            UiTab::Crawl => UiTab::Documents,
            UiTab::Jobs => UiTab::Crawl,
            UiTab::Config => UiTab::Jobs,
        };
    }

    pub fn focusable_zones(&self) -> Vec<FocusZone> {
        match self.active_tab {
            UiTab::Crawl if self.source_editor.is_some() => {
                vec![FocusZone::TabBar, FocusZone::Editor]
            }
            UiTab::Crawl => {
                vec![FocusZone::TabBar, FocusZone::SourceList, FocusZone::DetailPane]
            }
            _ => vec![FocusZone::TabBar],
        }
    }

    pub fn next_focus(&mut self) {
        let zones = self.focusable_zones();
        let pos = zones.iter().position(|z| *z == self.focus).unwrap_or(0);
        self.focus = zones[(pos + 1) % zones.len()];
    }

    pub fn prev_focus(&mut self) {
        let zones = self.focusable_zones();
        let pos = zones.iter().position(|z| *z == self.focus).unwrap_or(0);
        self.focus = zones[(pos + zones.len() - 1) % zones.len()];
    }

    pub fn move_source_up(&mut self) {
        if let Some(idx) = self.selected_source_index {
            if idx > 0 {
                self.selected_source_index = Some(idx - 1);
            }
        }
    }

    pub fn move_source_down(&mut self) {
        if let Some(idx) = self.selected_source_index {
            if idx + 1 < self.sources.len() {
                self.selected_source_index = Some(idx + 1);
            }
        }
    }

    pub fn add_job(
        &mut self,
        kind: UiJobKind,
        target: impl Into<String>,
        status: UiJobStatus,
        message: impl Into<String>,
    ) -> usize {
        let id = self.next_job_id;
        self.next_job_id += 1;
        self.jobs.push(UiJob {
            id,
            kind,
            target: target.into(),
            status,
            message: message.into(),
        });
        id
    }

    pub fn set_sources(&mut self, sources: Vec<crate::model::config::Source>) {
        self.sources = sources;
        self.selected_source_index = if self.sources.is_empty() {
            None
        } else {
            Some(0)
        };
    }

    pub fn selected_source(&self) -> Option<&crate::model::config::Source> {
        self.selected_source_index
            .and_then(|idx| self.sources.get(idx))
    }

    pub fn selected_source_mut(&mut self) -> Option<&mut crate::model::config::Source> {
        self.selected_source_index
            .and_then(|idx| self.sources.get_mut(idx))
    }

    pub fn add_source(&mut self, source: crate::model::config::Source) {
        self.sources.push(source);
        self.selected_source_index = Some(self.sources.len() - 1);
        self.dirty_sources = true;
    }

    pub fn replace_selected_source(&mut self, source: crate::model::config::Source) {
        if let Some(idx) = self.selected_source_index {
            if let Some(slot) = self.sources.get_mut(idx) {
                *slot = source;
                self.dirty_sources = true;
            }
        }
    }

    pub fn delete_selected_source(&mut self) -> Option<crate::model::config::Source> {
        let idx = self.selected_source_index?;
        if idx >= self.sources.len() {
            return None;
        }
        let removed = self.sources.remove(idx);
        self.selected_source_index = if self.sources.is_empty() {
            None
        } else {
            Some(idx.min(self.sources.len() - 1))
        };
        self.dirty_sources = true;
        Some(removed)
    }

    pub fn open_new_source_editor(&mut self) {
        self.source_editor = Some(crate::tui::screens::source_editor::SourceEditorState::new());
    }

    pub fn open_selected_source_editor(&mut self) {
        self.source_editor = self
            .selected_source()
            .map(crate::tui::screens::source_editor::SourceEditorState::from_source);
    }

    pub fn close_source_editor(&mut self) {
        self.source_editor = None;
    }

    pub fn set_collections(&mut self, collections: Vec<String>) {
        self.collections = collections;
        self.selected_collection_index = if self.collections.is_empty() {
            None
        } else {
            Some(0)
        };
    }

    pub fn selected_collection(&self) -> Option<&str> {
        self.selected_collection_index
            .and_then(|idx| self.collections.get(idx))
            .map(String::as_str)
    }

    pub fn needs_quit_confirmation(&self) -> bool {
        self.dirty_sources && !self.confirm_quit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_next_tab_wraps() {
        let mut state = UiState::default();
        assert_eq!(state.active_tab, UiTab::Documents);
        state.next_tab();
        assert_eq!(state.active_tab, UiTab::Crawl);
        state.next_tab();
        state.next_tab();
        state.next_tab();
        assert_eq!(state.active_tab, UiTab::Documents);
    }

    #[test]
    fn test_add_job_assigns_incrementing_id() {
        let mut state = UiState::default();
        let first = state.add_job(UiJobKind::Crawl, "Rust Blog", UiJobStatus::Ok, "ok");
        let second = state.add_job(UiJobKind::Import, "docs", UiJobStatus::Failed, "bad");
        assert_eq!(first, 1);
        assert_eq!(second, 2);
        assert_eq!(state.jobs.len(), 2);
    }

    #[test]
    fn test_load_sources_sets_selection_to_first_source() {
        let mut state = UiState::default();
        state.set_sources(vec![
            crate::model::config::Source::new("A", "https://a.example"),
            crate::model::config::Source::new("B", "https://b.example"),
        ]);

        assert_eq!(state.selected_source_index, Some(0));
        assert_eq!(state.selected_source().unwrap().name, "A");
    }

    #[test]
    fn test_add_source_marks_dirty() {
        let mut state = UiState::default();
        state.add_source(crate::model::config::Source::new("A", "https://a.example"));
        assert!(state.dirty_sources);
        assert_eq!(state.sources.len(), 1);
        assert_eq!(state.selected_source_index, Some(0));
    }

    #[test]
    fn test_delete_selected_source_marks_dirty() {
        let mut state = UiState::default();
        state.set_sources(vec![crate::model::config::Source::new(
            "A",
            "https://a.example",
        )]);
        let removed = state.delete_selected_source();
        assert!(removed.is_some());
        assert!(state.dirty_sources);
        assert!(state.sources.is_empty());
    }

    #[test]
    fn test_set_collections_selects_first() {
        let mut state = UiState::default();
        state.set_collections(vec!["default".to_string(), "private".to_string()]);
        assert_eq!(state.selected_collection(), Some("default"));
    }

    #[test]
    fn test_quit_requires_confirmation_when_dirty() {
        let mut state = UiState::default();
        state.dirty_sources = true;
        assert!(state.needs_quit_confirmation());
    }

    #[test]
    fn test_focusable_zones_non_crawl() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Documents;
        assert_eq!(state.focusable_zones(), vec![FocusZone::TabBar]);
    }

    #[test]
    fn test_focusable_zones_crawl() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        assert_eq!(
            state.focusable_zones(),
            vec![FocusZone::TabBar, FocusZone::SourceList, FocusZone::DetailPane]
        );
    }

    #[test]
    fn test_focusable_zones_crawl_with_editor() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.open_new_source_editor();
        assert_eq!(
            state.focusable_zones(),
            vec![FocusZone::TabBar, FocusZone::Editor]
        );
    }

    #[test]
    fn test_next_focus_wraps() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.focus = FocusZone::TabBar;
        state.next_focus();
        assert_eq!(state.focus, FocusZone::SourceList);
        state.next_focus();
        assert_eq!(state.focus, FocusZone::DetailPane);
        state.next_focus();
        assert_eq!(state.focus, FocusZone::TabBar);
    }

    #[test]
    fn test_prev_focus_wraps() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.focus = FocusZone::TabBar;
        state.prev_focus();
        assert_eq!(state.focus, FocusZone::DetailPane);
    }

    #[test]
    fn test_next_tab_resets_focus() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.focus = FocusZone::SourceList;
        state.next_tab();
        assert_eq!(state.focus, FocusZone::TabBar);
    }

    #[test]
    fn test_move_source_down() {
        let mut state = UiState::default();
        state.set_sources(vec![
            crate::model::config::Source::new("A", "https://a.example"),
            crate::model::config::Source::new("B", "https://b.example"),
        ]);
        assert_eq!(state.selected_source_index, Some(0));
        state.move_source_down();
        assert_eq!(state.selected_source_index, Some(1));
        state.move_source_down();
        assert_eq!(state.selected_source_index, Some(1)); // stays at end
    }

    #[test]
    fn test_move_source_up() {
        let mut state = UiState::default();
        state.set_sources(vec![
            crate::model::config::Source::new("A", "https://a.example"),
            crate::model::config::Source::new("B", "https://b.example"),
        ]);
        state.selected_source_index = Some(1);
        state.move_source_up();
        assert_eq!(state.selected_source_index, Some(0));
        state.move_source_up();
        assert_eq!(state.selected_source_index, Some(0)); // stays at start
    }

    #[test]
    fn test_previous_tab_resets_focus() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.focus = FocusZone::SourceList;
        state.previous_tab();
        assert_eq!(state.focus, FocusZone::TabBar);
    }

    #[test]
    fn test_move_source_down_no_selection() {
        let mut state = UiState::default();
        state.selected_source_index = None;
        state.move_source_down();
        assert_eq!(state.selected_source_index, None);
    }

    #[test]
    fn test_move_source_up_no_selection() {
        let mut state = UiState::default();
        state.selected_source_index = None;
        state.move_source_up();
        assert_eq!(state.selected_source_index, None);
    }

    #[test]
    fn test_focus_stranded_on_editor_close() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.open_new_source_editor();
        state.focus = FocusZone::Editor;
        // Zones are now [TabBar, Editor], so Editor is valid
        assert_eq!(state.focusable_zones(), vec![FocusZone::TabBar, FocusZone::Editor]);

        // Close the editor — zones change back to [TabBar, SourceList, DetailPane]
        state.close_source_editor();
        assert_eq!(
            state.focusable_zones(),
            vec![FocusZone::TabBar, FocusZone::SourceList, FocusZone::DetailPane]
        );

        // Focus is stranded on Editor, which is no longer in focusable_zones
        // next_focus() should not get stuck
        state.next_focus();
        assert_eq!(state.focus, FocusZone::SourceList); // fell back to index 0 (TabBar), then wrapped to next
    }
}
