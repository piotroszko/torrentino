#![allow(clippy::multiple_crate_versions)]

mod keyed;
mod worker;

pub use keyed::KeyedJobs;
pub use worker::SerialWorker;
