use crate::app::tasks::TaskHandle;
use crate::{
    llm::Config,
    logging::{self, Level},
};
use eframe::egui::Context;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[cfg(test)]
use std::sync::mpsc;

pub const STORAGE_KEY: &str = "sannygit.llm_models";

type ApiKeyLoader = fn(&mut Config, Option<&str>) -> Result<(), String>;

enum ModelLoad {
    Startup,
    InMemory,
    SavedKey(ApiKeyLoader),
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ModelCatalog {
    entries: BTreeMap<String, ModelList>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ModelList {
    pub options: Vec<String>,
    #[serde(skip)]
    pub error: Option<String>,
    #[serde(skip)]
    pub attempted: bool,
    #[serde(skip)]
    receiver: Option<TaskHandle<Result<Vec<String>, String>>>,
}

impl Clone for ModelList {
    fn clone(&self) -> Self {
        Self {
            options: self.options.clone(),
            error: self.error.clone(),
            attempted: self.attempted,
            receiver: None,
        }
    }
}

impl ModelCatalog {
    pub fn entry(&mut self, config: &Config, repository: Option<&str>) -> &mut ModelList {
        let endpoint = crate::llm::models_endpoint(&config.endpoint)
            .unwrap_or_else(|_| config.endpoint.trim().to_owned());
        let scope = repository.unwrap_or("");
        let key = format!("{}:{scope}:{endpoint}", scope.len());
        self.entries.entry(key).or_default()
    }

    pub fn update(&mut self) {
        for models in self.entries.values_mut() {
            models.update();
        }
    }

    pub fn load(&mut self, config: &Config, repository: Option<&str>, context: &Context) {
        self.start_load(config, repository, context, ModelLoad::InMemory);
    }

    pub fn load_from_dropdown(
        &mut self,
        config: &Config,
        repository: Option<&str>,
        context: &Context,
    ) {
        self.start_load(
            config,
            repository,
            context,
            ModelLoad::SavedKey(crate::llm::load_api_key_if_needed),
        );
    }

    pub(super) fn load_at_startup(
        &mut self,
        config: &Config,
        repository: Option<&str>,
        context: &Context,
    ) {
        self.start_load(config, repository, context, ModelLoad::Startup);
    }

    fn start_load(
        &mut self,
        config: &Config,
        repository: Option<&str>,
        context: &Context,
        load: ModelLoad,
    ) {
        let models = self.entry(config, repository);
        // Replace the receiver so a response using older credentials cannot
        // overwrite a newer refresh. Keep cached options until success.
        models.receiver = None;
        models.attempted = !matches!(load, ModelLoad::Startup)
            || !config.store_api_key
            || !config.api_key.trim().is_empty();
        models.error = None;
        let mut config = config.clone();
        let repository = repository.map(str::to_owned);
        let context = context.clone();
        match TaskHandle::spawn_channel(
            "llm-models",
            Some(context.clone()),
            None,
            false,
            move |sender, _cancel| {
                let result = (|| {
                    if let ModelLoad::SavedKey(read_key) = load {
                        read_key(&mut config, repository.as_deref())?;
                    }
                    crate::llm::list_models(&config)
                })();
                let _ = sender.send(result);
                context.request_repaint();
            },
        ) {
            Ok(receiver) => models.receiver = Some(receiver),
            Err(error) => {
                logging::emit(
                    logging::Event::new(
                        Level::Warn,
                        logging::Category::Llm,
                        "llm.models_worker_failed",
                    )
                    .outcome(logging::Outcome::StartFailed)
                    .detail(error.to_string()),
                );
                models.error = Some(format!("Cannot start model list worker: {error}"));
            }
        }
    }
}

impl ModelList {
    pub fn loading(&self) -> bool {
        self.receiver.is_some()
    }

    fn update(&mut self) {
        let Some(receiver) = &self.receiver else {
            return;
        };
        let result = match receiver.poll_next() {
            Some(Ok(result)) => result,
            None => return,
            Some(Err(())) => Err("Model list worker stopped unexpectedly".into()),
        };
        self.receiver = None;
        match result {
            Ok(models) => {
                self.options = models;
                self.error = None;
            }
            Err(error) => {
                logging::emit(
                    logging::Event::new(
                        Level::Warn,
                        logging::Category::Llm,
                        "llm.models_refresh_failed",
                    )
                    .outcome(logging::Outcome::Err)
                    .detail(error.lines().next().unwrap_or(&error)),
                );
                self.error = Some(error);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_are_scoped_to_endpoint_and_repository() {
        let config = Config::default();
        let mut catalogue = ModelCatalog::default();
        catalogue.entry(&config, None).options = vec!["global".into()];
        catalogue.entry(&config, Some("/repo")).options = vec!["repo".into()];
        let other = Config {
            endpoint: "http://localhost:1234/v1".into(),
            ..config.clone()
        };
        assert!(catalogue.entry(&other, None).options.is_empty());
        assert_eq!(catalogue.entry(&config, None).options, ["global"]);
        assert_eq!(catalogue.entry(&config, Some("/repo")).options, ["repo"]);
        let base = Config {
            endpoint: "https://api.openai.com/v1/".into(),
            ..config.clone()
        };
        assert_eq!(catalogue.entry(&base, None).options, ["global"]);
    }

    #[test]
    fn dropdown_request_uses_the_saved_key_for_its_repository() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
            time::{Duration, Instant},
        };

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let config = Config {
            endpoint: format!("http://{}/v1", listener.local_addr().unwrap()),
            ..Config::default()
        };
        let mut catalog = ModelCatalog::default();
        catalog.start_load(
            &config,
            Some("/repo"),
            &Context::default(),
            ModelLoad::SavedKey(|config, repository| {
                assert_eq!(repository, Some("/repo"));
                assert!(config.api_key.is_empty());
                config.api_key = "saved-test-key".into();
                Ok(())
            }),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "No model list request received");
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("Cannot accept model list request: {error}"),
            }
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut headers = BufReader::new(&mut socket).lines();
        assert_eq!(headers.next().unwrap().unwrap(), "GET /v1/models HTTP/1.1");
        assert!(headers
            .map(Result::unwrap)
            .take_while(|line| !line.is_empty())
            .any(|line| line == "authorization: Bearer saved-test-key"));
        let body = r#"{"data":[{"id":"saved-key-model"}]}"#;
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let models = catalog.entry(&config, Some("/repo"));
        let result = models
            .receiver
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        assert_eq!(result.unwrap(), ["saved-key-model"]);
        assert!(config.api_key.is_empty());
    }

    #[test]
    fn cache_survives_restart_and_refresh_failure() {
        let config = Config {
            api_key: "secret-not-to-save".into(),
            ..Config::default()
        };
        let mut catalogue = ModelCatalog::default();
        let models = catalogue.entry(&config, None);
        models.options = vec!["cached-model".into()];
        models.attempted = true;
        models.error = Some("transient error".into());
        let saved = serde_json::to_string(&catalogue).unwrap();
        assert!(!saved.contains(&config.api_key));
        assert!(!saved.contains("transient error"));
        let mut restored: ModelCatalog = serde_json::from_str(&saved).unwrap();
        let models = restored.entry(&config, None);
        assert_eq!(models.options, ["cached-model"]);
        assert!(!models.attempted);
        let (sender, receiver) = mpsc::channel();
        models.receiver = Some(receiver.into());
        models.update();
        assert!(models.loading());
        assert_eq!(models.options, ["cached-model"]);
        sender.send(Err("HTTP 401".into())).unwrap();
        models.update();
        assert!(!models.loading());
        assert_eq!(models.options, ["cached-model"]);
        assert_eq!(models.error.as_deref(), Some("HTTP 401"));
        let (sender, receiver) = mpsc::channel();
        models.receiver = Some(receiver.into());
        sender.send(Ok(vec!["updated-model".into()])).unwrap();
        models.update();
        assert_eq!(models.options, ["updated-model"]);
        assert!(models.error.is_none());
        assert_eq!(config.model, crate::llm::DEFAULT_MODEL);
    }
}
