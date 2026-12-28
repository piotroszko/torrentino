#![allow(clippy::multiple_crate_versions)]

mod generic;

pub mod backends;

pub use generic::{Cache, CacheAside, CacheError};
