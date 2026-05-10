pub mod listing_filter;

use crate::infra::error::Result;
use crate::model::chat::ChatMessage;

/// Generic prompt template trait using GATs.
/// Each implementation defines its own Input type (with lifetime)
/// and Output type.
pub trait PromptTemplate: Send + Sync {
    type Input<'a>;
    type Output;

    fn build_messages(&self, input: &Self::Input<'_>) -> Result<Vec<ChatMessage>>;
    fn parse_response(&self, response: &str) -> Result<Self::Output>;
}
