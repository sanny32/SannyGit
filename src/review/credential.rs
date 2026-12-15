use super::Target;

const SERVICE: &str = "SannyGit GitHub Review";

fn account(target: &Target) -> String {
    format!("{}/{}", target.owner, target.repo).to_ascii_lowercase()
}

pub(crate) fn load_token(target: &Target) -> Result<Option<String>, String> {
    crate::secret_store::read(SERVICE, &account(target))
        .map_err(|_| "review.token_read_error".into())
}

pub(crate) fn update_token(target: &Target, token: Option<&str>) -> Result<(), String> {
    let user = account(target);
    match token {
        Some(token) => crate::secret_store::write(SERVICE, &user, token),
        None => crate::secret_store::delete(SERVICE, &user),
    }
    .map_err(|_| "review.token_write_error".into())
}
