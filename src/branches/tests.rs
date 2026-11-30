use super::*;
use crate::test_support::TempRepo;
use crate::test_support::SYSTEM_GIT;

mod branch_checkout;
mod branch_delete;
mod branch_listing;
mod reset_modes;

fn committed_repo() -> TempRepo {
    let repo = TempRepo::new();
    repo.write("file", "base\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "fixture"]);
    repo
}
