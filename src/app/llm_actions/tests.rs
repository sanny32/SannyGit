use super::*;
use crate::{
    models::{ChangeFile, ChangeKind, Repository},
    theme::ThemeChoice,
};

#[test]
fn llm_actions_blockers_effective_config_and_endpoint_validation() {
    let mut app = SannyGitApp::with_theme(ThemeChoice::Light);
    assert_eq!(
        app.generate_commit_message_blocker(),
        Some("Open a repository first")
    );

    app.repository_list.repositories = vec![Repository {
        name: "demo".into(),
        path: "D:/demo".into(),
    }];
    app.repository_list.selected_repository = 0;
    assert_eq!(
        app.generate_commit_message_blocker(),
        Some("Refresh the repository before generating a message")
    );

    app.set_view_current(true);
    app.workspace.commit.amend = true;
    app.workspace.commit.amend_head = None;
    assert_eq!(
        app.generate_commit_message_blocker(),
        Some("Load the last commit before generating a message")
    );

    app.workspace.commit.amend = false;
    app.workspace.commit.contents = git::CommitContents::Staged;
    assert_eq!(
        app.generate_commit_message_blocker(),
        Some("There are no staged changes to describe")
    );

    app.workspace.commit.contents = git::CommitContents::All;
    assert_eq!(
        app.generate_commit_message_blocker(),
        Some("There are no changes to describe")
    );

    app.workspace.changes.push(ChangeFile {
        path: "a.rs".into(),
        original_path: None,
        kind: ChangeKind::Modified,
        conflict_status: None,
        staged: false,
        unstaged: true,
        diff: String::new(),
    });
    assert_eq!(app.generate_commit_message_blocker(), None);

    // effective_generation_config merges repo instructions and subscription models.
    app.settings
        .repository_llm_instructions
        .insert("D:/demo".into(), "Use conventional commits".into());
    app.settings.llm_config.chatgpt_subscription = true;
    app.settings.llm_config.subscription_models.insert(
        "chatgpt".into(),
        crate::llm::SubscriptionModelSettings {
            model: "gpt-5".into(),
            reasoning_effort: "low".into(),
        },
    );
    let eff = app.effective_generation_config("D:/demo");
    assert_eq!(eff.instructions, "Use conventional commits");
    assert!(eff.chatgpt_subscription);
    assert!(eff.subscription_models.contains_key("chatgpt"));

    app.settings.llm_config.chatgpt_subscription = false;
    let eff_api = app.effective_generation_config("D:/demo");
    assert!(eff_api.subscription_models.is_empty());

    // Invalid endpoint in generate_commit_message sets workspace.error without spawning worker.
    app.settings.llm_config.endpoint = "not a valid url".into();
    app.generate_commit_message();
    assert!(app.workspace.error.is_some());
    assert!(!app.workspace.commit.generating_message);

    // cancel_commit_message_generation when not generating is a no-op.
    app.cancel_commit_message_generation();
}
