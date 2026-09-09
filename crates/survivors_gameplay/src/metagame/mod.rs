//! Optional, single-active-run account progression with host-owned content and storage.
mod catalog;
mod condition;
mod items;
mod progress;
mod slots;
mod store;
#[cfg(test)]
mod tests;
mod view;

pub use catalog::*;
pub use condition::*;
pub use items::*;
pub use progress::*;
pub use slots::*;
pub use store::*;
pub use view::*;

use crate::content::ContentId;
use bevy::prelude::*;

/// UI sends intent only; the host processes it through `MetaProgress::apply` and storage.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub enum MetaRequest {
    Purchase(ContentId),
    Select(ContentId),
    PinItem(ContentId),
    UnpinItem(ContentId),
}

#[derive(Message, Debug, Clone)]
pub struct MetaResponse {
    pub request: MetaRequest,
    pub result: Result<MetaChange, String>,
}

/// Registers channels only. The host schedules its persistence adapter and state gates.
pub struct MetagamePlugin;
impl Plugin for MetagamePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<MetaRequest>()
            .add_message::<MetaResponse>();
    }
}
