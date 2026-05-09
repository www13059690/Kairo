use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    Quit,
    NextTab,
    PreviousTab,
    RunSelected,
    RunAll,
    ImportPath,
    NewSource,
    Edit,
    Delete,
    Save,
    Cancel,
    EditorNextField,
    EditorPreviousField,
    EditorBackspace,
    EditorSubmit,
    EditorChar(char),
    None,
}

impl UiAction {
    pub fn from_key(event: KeyEvent) -> Option<Self> {
        if event.kind != KeyEventKind::Press {
            return None;
        }

        match event.code {
            KeyCode::Char('q') => Some(Self::Quit),
            KeyCode::Right => Some(Self::NextTab),
            KeyCode::Left => Some(Self::PreviousTab),
            KeyCode::Char('r') => Some(Self::RunSelected),
            KeyCode::Char('a') => Some(Self::RunAll),
            KeyCode::Char('i') => Some(Self::ImportPath),
            KeyCode::Char('n') => Some(Self::NewSource),
            KeyCode::Char('e') => Some(Self::Edit),
            KeyCode::Char('d') => Some(Self::Delete),
            KeyCode::Char('s') => Some(Self::Save),
            KeyCode::Esc => Some(Self::Cancel),
            _ => None,
        }
    }

    pub fn from_editor_key(event: KeyEvent) -> Option<Self> {
        if event.kind != KeyEventKind::Press {
            return None;
        }

        match event.code {
            KeyCode::Esc => Some(Self::Cancel),
            KeyCode::Tab => Some(Self::EditorNextField),
            KeyCode::BackTab => Some(Self::EditorPreviousField),
            KeyCode::Backspace => Some(Self::EditorBackspace),
            KeyCode::Enter => Some(Self::EditorSubmit),
            KeyCode::Char(ch) => Some(Self::EditorChar(ch)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

    #[test]
    fn test_map_quit() {
        let event = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::Quit));
    }

    #[test]
    fn test_map_next_tab() {
        let event = KeyEvent::new(KeyCode::Right, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::NextTab));
    }

    #[test]
    fn test_release_event_is_ignored_for_navigation() {
        let event =
            KeyEvent::new_with_kind(KeyCode::Right, KeyModifiers::NONE, KeyEventKind::Release);
        assert_eq!(UiAction::from_key(event), None);
    }

    #[test]
    fn test_release_event_is_ignored_for_editor_input() {
        let event = KeyEvent::new_with_kind(
            KeyCode::Char('a'),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        );
        assert_eq!(UiAction::from_editor_key(event), None);
    }
}
