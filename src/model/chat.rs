use serde::{Deserialize, Serialize};

/// Role of a chat message.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

/// A single message in a conversation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: Role::System,
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            content: content.into(),
        }
    }
}

/// A conversation history.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Conversation {
    pub messages: Vec<ChatMessage>,
}

impl Conversation {
    pub fn push(&mut self, msg: ChatMessage) {
        self.messages.push(msg);
    }

    pub fn clear(&mut self) {
        self.messages.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- ChatMessage creation tests ---

    #[test]
    fn test_chat_message_system() {
        let msg = ChatMessage::system("You are a helpful assistant.");
        assert_eq!(msg.role, Role::System);
        assert_eq!(msg.content, "You are a helpful assistant.");
    }

    #[test]
    fn test_chat_message_user() {
        let msg = ChatMessage::user("What is Rust?");
        assert_eq!(msg.role, Role::User);
        assert_eq!(msg.content, "What is Rust?");
    }

    #[test]
    fn test_chat_message_assistant() {
        let msg = ChatMessage::assistant("Rust is a systems language.");
        assert_eq!(msg.role, Role::Assistant);
        assert_eq!(msg.content, "Rust is a systems language.");
    }

    #[test]
    fn test_chat_message_with_string() {
        let s = String::from("owned string");
        let msg = ChatMessage::user(s);
        assert_eq!(msg.content, "owned string");
    }

    #[test]
    fn test_chat_message_with_empty_content() {
        let msg = ChatMessage::system("");
        assert_eq!(msg.role, Role::System);
        assert!(msg.content.is_empty());
    }

    // --- Role enum tests ---

    #[test]
    fn test_role_equality() {
        assert_eq!(Role::System, Role::System);
        assert_eq!(Role::User, Role::User);
        assert_eq!(Role::Assistant, Role::Assistant);
        assert_ne!(Role::System, Role::User);
        assert_ne!(Role::User, Role::Assistant);
    }

    #[test]
    fn test_role_debug() {
        assert_eq!(format!("{:?}", Role::System), "System");
        assert_eq!(format!("{:?}", Role::User), "User");
        assert_eq!(format!("{:?}", Role::Assistant), "Assistant");
    }

    #[test]
    fn test_role_clone() {
        let role = Role::User;
        let cloned = role.clone();
        assert_eq!(role, cloned);
    }

    // --- Conversation tests ---

    #[test]
    fn test_conversation_default() {
        let conv = Conversation::default();
        assert!(conv.messages.is_empty());
    }

    #[test]
    fn test_conversation_push() {
        let mut conv = Conversation::default();
        conv.push(ChatMessage::user("Hello"));
        conv.push(ChatMessage::assistant("Hi there!"));
        assert_eq!(conv.messages.len(), 2);
        assert_eq!(conv.messages[0].role, Role::User);
        assert_eq!(conv.messages[0].content, "Hello");
        assert_eq!(conv.messages[1].role, Role::Assistant);
        assert_eq!(conv.messages[1].content, "Hi there!");
    }

    #[test]
    fn test_conversation_clear() {
        let mut conv = Conversation::default();
        conv.push(ChatMessage::user("msg1"));
        conv.push(ChatMessage::assistant("msg2"));
        assert_eq!(conv.messages.len(), 2);
        conv.clear();
        assert!(conv.messages.is_empty());
    }

    #[test]
    fn test_conversation_clone() {
        let mut conv = Conversation::default();
        conv.push(ChatMessage::user("test"));
        let cloned = conv.clone();
        assert_eq!(cloned.messages.len(), 1);
        assert_eq!(cloned.messages[0].content, "test");
    }

    // --- Serialization round-trip tests ---

    #[test]
    fn test_chat_message_json_roundtrip() {
        let msg = ChatMessage::user("Hello, world!");
        let json = serde_json::to_string(&msg).unwrap();
        let deserialized: ChatMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.role, Role::User);
        assert_eq!(deserialized.content, "Hello, world!");
    }

    #[test]
    fn test_role_json_serialization() {
        // Verify rename_all = "lowercase"
        let msg_sys = ChatMessage::system("test");
        let json = serde_json::to_string(&msg_sys).unwrap();
        assert!(json.contains("\"system\""));

        let msg_user = ChatMessage::user("test");
        let json = serde_json::to_string(&msg_user).unwrap();
        assert!(json.contains("\"user\""));

        let msg_asst = ChatMessage::assistant("test");
        let json = serde_json::to_string(&msg_asst).unwrap();
        assert!(json.contains("\"assistant\""));
    }

    #[test]
    fn test_conversation_json_roundtrip() {
        let mut conv = Conversation::default();
        conv.push(ChatMessage::system("sys"));
        conv.push(ChatMessage::user("q"));
        conv.push(ChatMessage::assistant("a"));

        let json = serde_json::to_string(&conv).unwrap();
        let deserialized: Conversation = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.messages.len(), 3);
        assert_eq!(deserialized.messages[0].role, Role::System);
        assert_eq!(deserialized.messages[1].role, Role::User);
        assert_eq!(deserialized.messages[2].role, Role::Assistant);
    }

    #[test]
    fn test_chat_message_json_deserialize_from_literal() {
        let json = r#"{"role":"assistant","content":"I can help with that."}"#;
        let msg: ChatMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.role, Role::Assistant);
        assert_eq!(msg.content, "I can help with that.");
    }
}
