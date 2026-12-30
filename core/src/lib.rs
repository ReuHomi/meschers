//! Orthographic geometry processing with signed edge depths.
#![forbid(unsafe_code)]

mod dag;
mod dec;
mod embed;
mod input;
mod mesh;
mod ops;
pub mod render;
pub use dag::DepthDag;
pub use dec::{Hodge, Operators, apply};
pub use embed::{DepthLoop, Embedding};
pub use glam::{DVec2, DVec3};
pub use input::{ObjOptions, fourbar, from_obj, hexagon, penrose, stairs, torus, weave};
pub use mesh::{Face, Mescher};
pub use ops::Smooth;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("depth cycle (blocked faces: {0:?})")]
    Cycle(Vec<usize>),
    #[error("faces {0} and {1} cross in depth; split them before import")]
    Crossing(usize, usize),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Png(#[from] png::EncodingError),
}
pub type Result<T> = std::result::Result<T, Error>;
fn invalid(message: &str) -> Error {
    Error::Invalid(message.into())
}
