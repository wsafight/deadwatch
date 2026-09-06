//! Data-defined run attributes/upgrades and bounded UI choice offers.
mod catalog;
mod choices;
mod state;
#[cfg(test)]
mod tests;
pub use catalog::*;
pub use choices::*;
pub use state::*;
