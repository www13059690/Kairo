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
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            active_tab: UiTab::Documents,
            jobs: Vec::new(),
            next_job_id: 1,
            status: String::new(),
            dirty_sources: false,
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
}
