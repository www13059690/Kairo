#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTab {
    Documents,
    Crawl,
    Jobs,
    Config,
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
        }
    }
}

impl UiState {
    pub fn next_tab(&mut self) {
        self.active_tab = match self.active_tab {
            UiTab::Documents => UiTab::Crawl,
            UiTab::Crawl => UiTab::Jobs,
            UiTab::Jobs => UiTab::Config,
            UiTab::Config => UiTab::Documents,
        };
    }

    pub fn previous_tab(&mut self) {
        self.active_tab = match self.active_tab {
            UiTab::Documents => UiTab::Config,
            UiTab::Crawl => UiTab::Documents,
            UiTab::Jobs => UiTab::Crawl,
            UiTab::Config => UiTab::Jobs,
        };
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
}
