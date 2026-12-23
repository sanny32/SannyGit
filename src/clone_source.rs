//! Hosting-specific clone source forms. Authentication is delegated to Git.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Provider {
    #[default]
    Url,
    GitHub,
    GitHubEnterprise,
    Bitbucket,
    BitbucketServer,
    GitLab,
    GitLabSelfHosted,
    Codeberg,
    Gitea,
    Azure,
    AzureServer,
}

impl Provider {
    pub fn from_remote_url(remote: &str) -> Option<Self> {
        let host = if remote.contains("://") {
            let url = reqwest::Url::parse(remote).ok()?;
            if !matches!(url.scheme(), "https" | "http" | "ssh" | "git") {
                return None;
            }
            url.host_str()?.to_ascii_lowercase()
        } else {
            // SCP-style SSH addresses, e.g. git@github.com:owner/repository.git.
            let (authority, _) = remote.split_once(':')?;
            if authority.contains(['/', '\\']) {
                return None;
            }
            authority.rsplit('@').next()?.to_ascii_lowercase()
        };
        match host.as_str() {
            "github.com" | "ssh.github.com" => Some(Self::GitHub),
            "gitlab.com" | "altssh.gitlab.com" => Some(Self::GitLab),
            "bitbucket.org" | "altssh.bitbucket.org" => Some(Self::Bitbucket),
            "codeberg.org" => Some(Self::Codeberg),
            "dev.azure.com" | "ssh.dev.azure.com" => Some(Self::Azure),
            _ if host.ends_with(".visualstudio.com") => Some(Self::Azure),
            _ => None,
        }
    }

    pub fn from_remote_url_with_servers(
        remote: &str,
        servers: &[crate::hosting::HostingServer],
    ) -> Option<Self> {
        if let Some(host) = crate::hosting::extract_remote_host(remote) {
            if let Some(server) = crate::hosting::find_server_for_host(servers, &host) {
                return Some(server.to_clone_provider());
            }
        }
        Self::from_remote_url(remote)
    }

    pub const ALL: [Self; 11] = [
        Self::Url,
        Self::GitHub,
        Self::GitHubEnterprise,
        Self::Bitbucket,
        Self::BitbucketServer,
        Self::GitLab,
        Self::GitLabSelfHosted,
        Self::Codeberg,
        Self::Gitea,
        Self::Azure,
        Self::AzureServer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Url => "URL or Path",
            Self::GitHub => "GitHub",
            Self::GitHubEnterprise => "GitHub Enterprise",
            Self::Bitbucket => "Bitbucket",
            Self::BitbucketServer => "Bitbucket Server",
            Self::GitLab => "GitLab",
            Self::GitLabSelfHosted => "GitLab (Self Hosted)",
            Self::Codeberg => "Codeberg",
            Self::Gitea => "Gitea / Forgejo",
            Self::Azure => "Azure DevOps",
            Self::AzureServer => "Azure DevOps Server",
        }
    }

    pub fn self_hosted(self) -> bool {
        matches!(
            self,
            Self::GitHubEnterprise
                | Self::BitbucketServer
                | Self::GitLabSelfHosted
                | Self::Gitea
                | Self::AzureServer
        )
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Url => "https://server/path/repository.git or a local path",
            Self::GitHub | Self::GitHubEnterprise | Self::Codeberg | Self::Gitea => {
                "owner/repository"
            }
            Self::Bitbucket => "workspace/repository",
            Self::BitbucketServer => "project/repository",
            Self::GitLab | Self::GitLabSelfHosted => "group/subgroup/repository",
            Self::Azure => "organization/project/repository",
            Self::AzureServer => "project/repository (server URL includes collection)",
        }
    }
}

#[derive(Default)]
pub struct Form {
    pub provider: Provider,
    inputs: std::collections::BTreeMap<Provider, String>,
    servers: std::collections::BTreeMap<Provider, String>,
}

impl Form {
    pub fn input(&mut self) -> &mut String {
        self.inputs.entry(self.provider).or_default()
    }

    pub fn active_input_empty(&self) -> bool {
        self.inputs
            .get(&self.provider)
            .map_or("", String::as_str)
            .trim()
            .is_empty()
    }

    pub fn prefill_from_clipboard(&mut self, raw: &str) -> bool {
        if !self.active_input_empty() {
            return false;
        }
        let Some((provider, source)) = parse_clipboard_source(raw) else {
            return false;
        };
        if !self
            .inputs
            .get(&provider)
            .map_or("", String::as_str)
            .trim()
            .is_empty()
        {
            return false;
        }
        let mut preview = Self {
            provider,
            ..Default::default()
        };
        *preview.input() = source.clone();
        if preview.resolve().is_err() {
            return false;
        }
        self.provider = provider;
        *self.input() = source;
        true
    }

    pub fn server(&mut self) -> &mut String {
        self.servers.entry(self.provider).or_default()
    }

    pub fn resolve(&self) -> Result<String, String> {
        let input = self
            .inputs
            .get(&self.provider)
            .map_or("", String::as_str)
            .trim();
        if input.is_empty() {
            return Err("Enter a repository URL or path.".into());
        }
        if self.provider == Provider::Url
            || input.contains("://")
            || input.starts_with("git@")
            || is_scp_address(input)
        {
            return Ok(input.into());
        }
        let parts: Vec<_> = input.split('/').collect();
        let count = match self.provider {
            Provider::Azure => parts.len() == 3,
            Provider::GitLab | Provider::GitLabSelfHosted => parts.len() >= 2,
            _ => parts.len() == 2,
        };
        if !count
            || parts
                .iter()
                .any(|p| p.is_empty() || matches!(*p, "." | ".."))
            || input.chars().any(|c| {
                c.is_control()
                    || c.is_whitespace()
                    || matches!(c, '?' | '#' | '@' | ':' | '\\' | '%')
            })
        {
            return Err(format!(
                "Enter {} or paste a full clone URL.",
                self.provider.hint()
            ));
        }
        let base = match self.provider {
            Provider::GitHub => "https://github.com".to_owned(),
            Provider::Bitbucket => "https://bitbucket.org".to_owned(),
            Provider::GitLab => "https://gitlab.com".to_owned(),
            Provider::Codeberg => "https://codeberg.org".to_owned(),
            Provider::Azure => "https://dev.azure.com".to_owned(),
            _ => {
                let server = self
                    .servers
                    .get(&self.provider)
                    .map_or("", String::as_str)
                    .trim()
                    .trim_end_matches('/');
                let url =
                    reqwest::Url::parse(server).map_err(|_| "Enter a full HTTP(S) server URL.")?;
                if !matches!(url.scheme(), "http" | "https")
                    || url.host_str().is_none()
                    || !url.username().is_empty()
                    || url.password().is_some()
                    || url.query().is_some()
                    || url.fragment().is_some()
                {
                    return Err(
                        "Enter an HTTP(S) server URL without credentials, query, or fragment."
                            .into(),
                    );
                }
                server.to_owned()
            }
        };
        Ok(match self.provider {
            Provider::Azure => format!("{base}/{}/{}/_git/{}", parts[0], parts[1], parts[2]),
            Provider::AzureServer => format!("{base}/{}/_git/{}", parts[0], parts[1]),
            Provider::BitbucketServer => {
                format!("{base}/scm/{}.git", input.trim_end_matches(".git"))
            }
            _ => format!("{base}/{}.git", input.trim_end_matches(".git")),
        })
    }
}

pub fn parse_clipboard_source(raw: &str) -> Option<(Provider, String)> {
    let candidate = raw.trim();
    if candidate.is_empty() || candidate.starts_with('-') || candidate.chars().any(char::is_control)
    {
        return None;
    }
    if candidate.split_once("::").is_some_and(|(prefix, _)| {
        !prefix.is_empty()
            && prefix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) {
        return None;
    }
    if let Some((raw_scheme, _)) = candidate.split_once("://") {
        if !matches!(raw_scheme, "https" | "http" | "ssh" | "git" | "file")
            || candidate.chars().any(char::is_whitespace)
        {
            return None;
        }
        let url = reqwest::Url::parse(candidate).ok()?;
        let scheme = url.scheme();
        if url.query().is_some() || url.fragment().is_some() {
            return None;
        }
        if url.password().is_some()
            || (matches!(scheme, "http" | "https") && !url.username().is_empty())
        {
            return None;
        }
        if scheme == "file" {
            return (!url.path().trim_matches('/').is_empty())
                .then(|| (Provider::Url, candidate.to_owned()));
        }
        if url.host_str().is_none_or(str::is_empty) {
            return None;
        }
        let segments: Vec<_> = url.path().split('/').filter(|s| !s.is_empty()).collect();
        if segments.is_empty() {
            return None;
        }
        let provider = Provider::from_remote_url(candidate).unwrap_or(Provider::Url);
        return matches_provider_path(provider, &segments)
            .then(|| (provider, candidate.to_owned()));
    }
    if is_scp_address(candidate) {
        let (_, path) = candidate.split_once(':')?;
        let segments: Vec<_> = path.split('/').filter(|s| !s.is_empty()).collect();
        if segments.is_empty() {
            return None;
        }
        let provider = Provider::from_remote_url(candidate).unwrap_or(Provider::Url);
        return matches_provider_path(provider, &segments)
            .then(|| (provider, candidate.to_owned()));
    }
    is_local_path_candidate(candidate).then(|| (Provider::Url, candidate.to_owned()))
}

fn is_scp_address(input: &str) -> bool {
    if input.is_empty()
        || input.starts_with('-')
        || input.contains("://")
        || input.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return false;
    }
    let Some((authority, path)) = input.split_once(':') else {
        return false;
    };
    let Some((user, host)) = authority.split_once('@') else {
        return false;
    };
    if user.is_empty()
        || host.is_empty()
        || host.contains('@')
        || user.contains(['/', '\\'])
        || host.contains(['/', '\\'])
    {
        return false;
    }
    let valid_host = !host.starts_with(['.', '-'])
        && !host.ends_with(['.', '-'])
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
    let valid_path = !path.is_empty() && !path.starts_with(':') && !path.contains(['?', '#']);
    valid_host && valid_path
}

fn matches_provider_path(provider: Provider, segments: &[&str]) -> bool {
    match provider {
        Provider::GitHub | Provider::Bitbucket => segments.len() == 2,
        Provider::GitLab => segments.len() >= 2 && !segments.contains(&"-"),
        Provider::Azure => {
            (segments.len() >= 2 && segments.contains(&"_git") && segments.last() != Some(&"_git"))
                || (segments.len() >= 4 && segments.first() == Some(&"v3"))
        }
        _ => !segments.is_empty(),
    }
}

fn is_local_path_candidate(candidate: &str) -> bool {
    let has_non_ws_rest =
        |rest: &str| !rest.is_empty() && !rest.chars().next().is_some_and(char::is_whitespace);
    if let Some(rest) = candidate.strip_prefix('/') {
        return !rest.starts_with('/') && !rest.starts_with('*') && has_non_ws_rest(rest);
    }
    if let Some(rest) = candidate
        .strip_prefix("~/")
        .or_else(|| candidate.strip_prefix("~\\"))
        .or_else(|| candidate.strip_prefix("./"))
        .or_else(|| candidate.strip_prefix(".\\"))
        .or_else(|| candidate.strip_prefix("../"))
        .or_else(|| candidate.strip_prefix("..\\"))
    {
        return has_non_ws_rest(rest);
    }
    if let Some(rest) = candidate.strip_prefix("\\\\") {
        let Some((server, tail)) = rest.split_once('\\') else {
            return false;
        };
        let share = tail.split('\\').next().unwrap_or("");
        let valid_part =
            |part: &str| !part.is_empty() && !part.chars().any(|c| c.is_whitespace() || c == '/');
        return valid_part(server) && valid_part(share);
    }
    let bytes = candidate.as_bytes();
    if bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/')
    {
        return has_non_ws_rest(&candidate[3..]);
    }
    false
}

#[cfg(test)]
mod tests;
