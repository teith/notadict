//! Platform-independent dictionary core: formats, index, search, rendering.
//!
//! Everything the app shows comes from [`Engine`]. The host (native app or
//! browser worker) only supplies files ([`Vfs`]) and a place for caches
//! ([`Store`]).

mod adapt;
mod common;
mod crew;
mod defs;
mod engine;
mod fold;
pub mod formats;
mod fulltext;
mod guess;
mod index;
mod ink;
mod io;
mod lang;
mod mask;
mod morph;
pub mod related;
mod render;
mod script;
mod sound;
mod text;

pub use engine::{Engine, Look, Store, Vfs};
pub use fold::{fold, fold_marks, has_letter_marks, is_letter_mark};
pub use index::{Index, IndexBuilder};
pub use io::{Draft, ReadAt, Scratch, Source};

#[derive(Debug)]
pub enum Error {
    /// The file is damaged or is not what its extension says.
    Bad(String),
    /// A valid file that uses a feature we do not read yet.
    Unsupported(String),
    Io(std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Bad(s) => write!(f, "damaged file: {s}"),
            Error::Unsupported(s) => write!(f, "not supported: {s}"),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
pub(crate) fn bad<T>(s: impl Into<String>) -> Result<T> {
    Err(Error::Bad(s.into()))
}
