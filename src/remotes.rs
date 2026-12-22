//! Explicit remote operations. Authentication stays with Git; diagnostics omit credentials.
use crate::git::GitContext;
use crate::{branches, git, models::RefKind};
use std::{path::Path, sync::atomic::AtomicBool, time::Duration};

mod branch_actions;
mod depth;
mod network;
mod state;
mod tag_actions;
mod untracked_pull;

pub use branch_actions::delete_branch;
pub use branch_actions::preview_branch;
pub use branch_actions::preview_push_up_to;
pub use branch_actions::push_branch;
pub use branch_actions::push_branch_to;
pub use branch_actions::push_up_to;
pub use branch_actions::update_branch_tracking;
pub use branch_actions::BranchPreview;
pub use branch_actions::PushUpToPreview;
pub use depth::fetch_depth;
pub use depth::parse_depth;
pub use depth::DepthRequest;
pub use network::fetch_all;
use network::push_tip;
#[cfg(test)]
pub use network::run;
pub use network::run_with_options;
pub use network::set_upstream;
use network::update_tracking_ref;
use state::collect_remote_tips;
use state::head;
pub use state::load;
pub use state::ForcePushLease;
pub use state::Operation;
pub use state::PullStrategy;
pub use state::RemoteTip;
pub use state::ReviewedForcePush;
pub use state::RunOptions;
pub use state::State;
pub use state::SyncOrder;
pub use tag_actions::create_and_push_tag;
pub use tag_actions::delete_tag;
pub use tag_actions::preview_tag_delete;
pub use tag_actions::preview_tag_push;
pub use tag_actions::push_tag;
pub use tag_actions::TagDeletePreview;
pub use tag_actions::TagPushPreview;

#[cfg(test)]
mod tests;
