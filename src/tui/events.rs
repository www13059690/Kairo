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
    NextFocus,
    PrevFocus,
    MoveUp,
    MoveDown,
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
            KeyCode::Enter => Some(Self::Edit),
            KeyCode::Tab => Some(Self::NextFocus),
            KeyCode::BackTab => Some(Self::PrevFocus),
            KeyCode::Up => Some(Self::MoveUp),
            KeyCode::Down => Some(Self::MoveDown),
            KeyCode::Esc => Some(Self::Cancel),
            _ => None,
        }
    }

    pub fn from_editor_key(event: KeyEvent) -> Option<Self> {
        if event.kind != KeyEventKind::Press {
            return None;
        }

        match event.code {
            KeyCode::Up => Some(Self::EditorPreviousField),
            KeyCode::Down => Some(Self::EditorNextField),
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

    #[test]
    fn test_map_tab_to_next_focus() {
        let event = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::NextFocus));
    }

    #[test]
    fn test_map_backtab_to_prev_focus() {
        let event = KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::PrevFocus));
    }

    #[test]
    fn test_map_up_to_move_up() {
        let event = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::MoveUp));
    }

    #[test]
    fn test_map_down_to_move_down() {
        let event = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::MoveDown));
    }

    #[test]
    fn test_editor_up_maps_to_previous_field() {
        let event = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(
            UiAction::from_editor_key(event),
            Some(UiAction::EditorPreviousField)
        );
    }

    #[test]
    fn test_editor_down_maps_to_next_field() {
        let event = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(
            UiAction::from_editor_key(event),
            Some(UiAction::EditorNextField)
        );
    }
}
