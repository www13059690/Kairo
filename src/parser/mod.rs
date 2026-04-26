pub mod code;
pub mod image;
pub mod registry;
pub mod text;

#[cfg(feature = "pdf-support")]
pub mod pdf;
#[cfg(feature = "docx-support")]
pub mod docx;
#[cfg(feature = "pptx-support")]
pub mod pptx;
