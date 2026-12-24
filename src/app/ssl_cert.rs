//! App state and background orchestration for trusting a server's SSL certificate.
use super::{operation::OperationKind, worker::WorkerResult, RepositoryJob, SannyGitApp};
use crate::{
    git, remotes,
    ssl_cert::{self, CertificateInfo, HttpsOrigin},
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::AtomicBool,
        mpsc::{self, TryRecvError},
        Arc,
    },
    thread,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PendingRemoteRetry {
    pub(crate) root: PathBuf,
    pub(crate) action: RemoteRetryAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RemoteRetryAction {
    FetchAll,
    Remote {
        operation: remotes::Operation,
        remote: String,
        target: String,
        expected_branch: Option<String>,
        tag_policy: Option<bool>,
        prune_tags: bool,
        pull_strategy: Option<remotes::PullStrategy>,
        sync_order: remotes::SyncOrder,
        set_upstream: bool,
        force_push: Option<remotes::ReviewedForcePush>,
        recurse_submodules: bool,
        depth_request: Option<remotes::DepthRequest>,
    },
}

impl RemoteRetryAction {
    pub(super) fn operation_kind(&self) -> OperationKind {
        match self {
            Self::FetchAll => remotes::Operation::Fetch.into(),
            Self::Remote { operation, .. } => (*operation).into(),
        }
    }

    pub(crate) fn execute(
        &self,
        git: &git::GitContext,
        root: &Path,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        match self {
            Self::FetchAll => remotes::fetch_all(git, root, cancel),
            Self::Remote {
                operation,
                remote,
                target,
                expected_branch,
                tag_policy,
                prune_tags,
                pull_strategy,
                sync_order,
                set_upstream,
                force_push,
                recurse_submodules,
                depth_request,
            } => {
                if let Some(request) = *depth_request {
                    remotes::fetch_depth(git, root, remote, request, cancel)
                } else {
                    remotes::run_with_options(
                        git,
                        root,
                        *operation,
                        remote,
                        target,
                        cancel,
                        remotes::RunOptions {
                            expected_branch: expected_branch.as_deref(),
                            update_tags: *tag_policy,
                            prune_tags: *prune_tags,
                            pull_strategy: *pull_strategy,
                            sync_order: *sync_order,
                            force_push: force_push.as_ref(),
                            recurse_submodules: *recurse_submodules,
                        },
                    )
                    .and_then(|()| {
                        if *set_upstream {
                            remotes::set_upstream(
                                git,
                                root,
                                expected_branch.as_deref().unwrap_or(""),
                                remote,
                                target,
                            )
                            .map_err(|error| {
                                format!("Push completed, but upstream could not be set: {error}")
                            })
                        } else {
                            Ok(())
                        }
                    })
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TrustCertTarget {
    Repository {
        root: PathBuf,
        retry: Option<RemoteRetryAction>,
    },
    Clone {
        step: usize,
        source: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TrustCertState {
    Loading,
    Loaded {
        info: CertificateInfo,
        imported_path: Option<PathBuf>,
    },
    Failed(String),
}

pub(crate) struct TrustCertDialog {
    pub(crate) origin: HttpsOrigin,
    pub(crate) target: TrustCertTarget,
    pub(crate) state: TrustCertState,
    fetch_rx: Option<mpsc::Receiver<Result<CertificateInfo, String>>>,
}

impl TrustCertDialog {
    #[cfg(test)]
    pub(crate) fn for_test(
        origin: HttpsOrigin,
        target: TrustCertTarget,
        state: TrustCertState,
    ) -> Self {
        Self {
            origin,
            target,
            state,
            fetch_rx: None,
        }
    }
}

impl SannyGitApp {
    pub(crate) fn can_trust_repository_ssl_cert(&self) -> bool {
        self.current_repo_path().is_some()
            && self.manager.dialog != Some(super::RepositoryDialog::Clone)
    }

    pub(crate) fn open_trust_cert_for_repository(&mut self, raw_url: &str, ctx: &egui::Context) {
        let Some(root) = self.current_repo_path().map(PathBuf::from) else {
            return;
        };
        let Some(origin) = HttpsOrigin::parse(raw_url) else {
            return;
        };
        let retry = self
            .last_remote_retry
            .take()
            .filter(|pending| {
                crate::repository::same_path(
                    &pending.root.to_string_lossy(),
                    &root.to_string_lossy(),
                )
            })
            .map(|pending| pending.action);
        self.dismiss_error();
        self.start_trust_cert_dialog(origin, TrustCertTarget::Repository { root, retry }, ctx);
    }

    pub(crate) fn open_trust_cert_for_clone(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.manager.clone_ssl_prompt.take() else {
            return;
        };
        let Some(origin) = HttpsOrigin::parse(&prompt.source) else {
            self.manager.clone_ssl_prompt = Some(prompt);
            return;
        };
        self.start_trust_cert_dialog(
            origin,
            TrustCertTarget::Clone {
                step: prompt.step,
                source: prompt.source,
            },
            ctx,
        );
    }

    fn start_trust_cert_dialog(
        &mut self,
        origin: HttpsOrigin,
        target: TrustCertTarget,
        ctx: &egui::Context,
    ) {
        let (tx, rx) = mpsc::channel();
        let fetch_origin = origin.clone();
        let repaint = ctx.clone();
        thread::spawn(move || {
            let result = ssl_cert::fetch_server_certificate(&fetch_origin);
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        self.trust_cert = Some(TrustCertDialog {
            origin,
            target,
            state: TrustCertState::Loading,
            fetch_rx: Some(rx),
        });
    }

    pub(super) fn poll_trust_cert(&mut self) {
        let Some(dialog) = self.trust_cert.as_mut() else {
            return;
        };
        let Some(rx) = dialog.fetch_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(info)) => {
                dialog.state = TrustCertState::Loaded {
                    info,
                    imported_path: None,
                };
                dialog.fetch_rx = None;
            }
            Ok(Err(error)) => {
                dialog.state = TrustCertState::Failed(error);
                dialog.fetch_rx = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                dialog.state = TrustCertState::Failed(
                    "Certificate inspection stopped unexpectedly.".to_owned(),
                );
                dialog.fetch_rx = None;
            }
        }
    }

    pub(crate) fn import_trust_cert_pem(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PEM / CRT certificates", &["pem", "crt", "cer"])
            .pick_file()
        else {
            return;
        };
        self.load_imported_trust_cert_pem(path);
    }

    pub(crate) fn load_imported_trust_cert_pem(&mut self, path: PathBuf) {
        let Some(dialog) = self.trust_cert.as_mut() else {
            return;
        };
        dialog.fetch_rx = None;
        match ssl_cert::load_pem_file(&path) {
            Ok(info) => {
                dialog.state = TrustCertState::Loaded {
                    info,
                    imported_path: Some(path),
                };
            }
            Err(error) => {
                dialog.state = TrustCertState::Failed(error);
            }
        }
    }

    pub(crate) fn confirm_trust_cert(&mut self) {
        if self.busy() {
            return;
        }
        let Some(dialog) = self.trust_cert.take() else {
            return;
        };
        let TrustCertState::Loaded { info, .. } = dialog.state else {
            return;
        };
        match dialog.target {
            TrustCertTarget::Repository { root, retry } => {
                let origin = dialog.origin;
                let pem = info.pem_chain;
                if let Some(action) = retry {
                    let cancel = Arc::new(AtomicBool::new(false));
                    let launch =
                        self.mark_operation("Trusting SSL certificate and retrying…", true);
                    self.manager.cancel = Some(cancel.clone());
                    let started = self.start_background_operation(move |git| {
                        let outcome = ssl_cert::save_trusted_certificate(&origin, &pem)
                            .and_then(|cert_path| {
                                crate::repository::trust_ssl_certificate(
                                    git,
                                    &root,
                                    &origin.git_origin,
                                    &cert_path,
                                )
                            })
                            .and_then(|()| action.execute(git, &root, &cancel));
                        crate::app::worker::counted_operation(
                            git,
                            &root,
                            false,
                            action.operation_kind(),
                            outcome,
                            true,
                        )
                    });
                    self.finish_operation_launch(launch, started);
                } else {
                    let launch = self.mark_operation("Trusting SSL certificate…", false);
                    let started = self.start_worker(move |git| {
                        let result = ssl_cert::save_trusted_certificate(&origin, &pem)
                            .and_then(|cert_path| {
                                crate::repository::trust_ssl_certificate(
                                    git,
                                    &root,
                                    &origin.git_origin,
                                    &cert_path,
                                )
                            })
                            .and_then(|()| git::load(git, &root));
                        WorkerResult::Repository(result)
                    });
                    self.finish_operation_launch(launch, started);
                }
            }
            TrustCertTarget::Clone { step, source } => {
                match ssl_cert::save_trusted_certificate(&dialog.origin, &info.pem_chain) {
                    Ok(cert_path) => {
                        let ca_entry = (
                            dialog.origin.git_origin,
                            ssl_cert::git_config_path(&cert_path),
                        );
                        self.manager.clone_options.disable_ssl_verify = false;
                        self.manager.clone_options.trusted_ssl_ca = Some(ca_entry.clone());
                        self.manager.clone_retry_error = None;
                        let job = if step == 0 {
                            RepositoryJob::InspectClone {
                                source,
                                disable_ssl_verify: false,
                                trusted_ssl_ca: Some(ca_entry),
                            }
                        } else {
                            let parent = self.manager.clone_parent.trim().to_owned();
                            RepositoryJob::Clone {
                                source: self.manager.clone_source.clone(),
                                destination: crate::repository::expand_path(&parent)
                                    .join(&self.manager.clone_name)
                                    .display()
                                    .to_string(),
                                parent,
                                group: self.manager.clone_group.clone(),
                                options: self.manager.clone_options.clone(),
                            }
                        };
                        self.run_repository_job(job);
                    }
                    Err(error) => {
                        self.workspace.error = Some(error);
                    }
                }
            }
        }
    }

    pub(crate) fn dismiss_trust_cert(&mut self) {
        self.trust_cert = None;
    }
}
