//! repository bookmarks implementation.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RepositoryGroup {
    pub name: String,
    pub paths: Vec<String>,
}

/// Repository-list icon saved with the bookmark. Generic repositories are omitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepositoryIcon {
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "gitlab")]
    GitLab,
    #[serde(rename = "bitbucket")]
    Bitbucket,
    #[serde(rename = "azure")]
    AzureDevOps,
}

impl RepositoryIcon {
    pub fn from_provider(provider: crate::clone_source::Provider) -> Option<Self> {
        use crate::clone_source::Provider;
        match provider {
            Provider::Url | Provider::Codeberg | Provider::Gitea => None,
            Provider::GitHub | Provider::GitHubEnterprise => Some(Self::GitHub),
            Provider::GitLab | Provider::GitLabSelfHosted => Some(Self::GitLab),
            Provider::Bitbucket | Provider::BitbucketServer => Some(Self::Bitbucket),
            Provider::Azure | Provider::AzureServer => Some(Self::AzureDevOps),
        }
    }

    /// Provider whose list icon matches this saved appearance.
    pub fn provider(self) -> crate::clone_source::Provider {
        use crate::clone_source::Provider;
        match self {
            Self::GitHub => Provider::GitHub,
            Self::GitLab => Provider::GitLab,
            Self::Bitbucket => Provider::Bitbucket,
            Self::AzureDevOps => Provider::Azure,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BookmarkPreferences {
    pub groups: Vec<RepositoryGroup>,
    pub selected_group: Option<String>,
    #[serde(default)]
    pub pull_defaults: std::collections::BTreeMap<String, PullDefaults>,
    /// Bookmark paths shown with a star. The directory itself is unchanged.
    #[serde(default)]
    pub favorites: Vec<String>,
    /// Display names for bookmarks. Missing paths keep the directory name.
    #[serde(default)]
    pub names: std::collections::BTreeMap<String, String>,
    /// Last known list icon for each bookmark. Loaded before hosting is read from Git.
    #[serde(default)]
    pub icons: std::collections::BTreeMap<String, RepositoryIcon>,
    /// Last known checked-out branch for each bookmark. Loaded on startup so the list does not ask Git.
    #[serde(default)]
    pub branches: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PullDefaults {
    pub remote: String,
    pub update_tags: bool,
    #[serde(default)]
    pub prune_tags: bool,
    #[serde(default)]
    pub rebase: bool,
}

/// Compare stored and Git-reported paths without filesystem work on the UI thread.
pub fn same_path(left: &str, right: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows_path(left).eq_ignore_ascii_case(&windows_path(right))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Path::new(normalized_path(left)) == Path::new(normalized_path(right))
    }
}

fn normalized_path(path: &str) -> &str {
    let path = path.trim_end_matches(['\r', '\n']);
    let trimmed = path.trim_end_matches(['/', '\\']);
    // Keep filesystem roots (`/` and `C:/`). A trailing slash on any longer path
    // is only a spelling difference.
    if trimmed.is_empty() || (trimmed.len() == 2 && trimmed.as_bytes()[1] == b':') {
        path
    } else {
        trimmed
    }
}

#[cfg(target_os = "windows")]
fn windows_path(path: &str) -> String {
    let path = normalized_path(path).replace('\\', "/");
    if let Some(unc) = path.strip_prefix("//?/UNC/") {
        format!("//{unc}")
    } else {
        path.strip_prefix("//?/").unwrap_or(&path).to_owned()
    }
}
