use super::Target;
use crate::clone_source::Provider;

const SERVICE: &str = "SannyGit GitHub Review";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TokenSource {
    #[default]
    None,
    Repository,
    HostingProvider,
}

fn account(target: &Target) -> String {
    match target.provider {
        Provider::GitHub => format!("{}/{}", target.owner, target.repo).to_ascii_lowercase(),
        Provider::GitLab => format!("gitlab:{}/{}", target.owner, target.repo).to_ascii_lowercase(),
        Provider::Bitbucket => {
            format!("bitbucket:{}/{}", target.owner, target.repo).to_ascii_lowercase()
        }
        Provider::Codeberg => {
            format!("codeberg:{}/{}", target.owner, target.repo).to_ascii_lowercase()
        }
        Provider::Azure => format!("azure:{}/{}", target.owner, target.repo).to_ascii_lowercase(),
        Provider::GitHubEnterprise
        | Provider::GitLabSelfHosted
        | Provider::BitbucketServer
        | Provider::Gitea
        | Provider::AzureServer => {
            format!("{}:{}/{}", target.web_base_url(), target.owner, target.repo)
                .to_ascii_lowercase()
        }
        Provider::Url => format!("{}/{}", target.owner, target.repo).to_ascii_lowercase(),
    }
}

pub(crate) fn token_source(target: &Target) -> Result<TokenSource, String> {
    if crate::secret_store::read(SERVICE, &account(target))
        .map_err(|_| "review.token_read_error".to_owned())?
        .is_some()
    {
        return Ok(TokenSource::Repository);
    }
    if let Some(server_id) = target.server_id.as_deref() {
        if crate::hosting::load_server_token(server_id)?.is_some() {
            return Ok(TokenSource::HostingProvider);
        }
    }
    Ok(TokenSource::None)
}

pub(crate) fn load_token(target: &Target) -> Result<Option<String>, String> {
    if let Some(token) = crate::secret_store::read(SERVICE, &account(target))
        .map_err(|_| "review.token_read_error".to_owned())?
    {
        return Ok(Some(token));
    }
    if let Some(server_id) = target.server_id.as_deref() {
        return crate::hosting::load_server_token(server_id);
    }
    Ok(None)
}

pub(crate) fn update_token(target: &Target, token: Option<&str>) -> Result<(), String> {
    let user = account(target);
    match token {
        Some(token) => crate::secret_store::write(SERVICE, &user, token),
        None => crate::secret_store::delete(SERVICE, &user),
    }
    .map_err(|_| "review.token_write_error".into())
}
