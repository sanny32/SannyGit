use super::*;
use crate::conflict::{build_request, prepare, Action};
use crate::git;
use crate::test_support::{TempRepo, SYSTEM_GIT};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::atomic::AtomicBool,
    time::Duration,
};

fn conflict_fixture() -> (TempRepo, Review, String) {
    let repo = TempRepo::new();
    repo.write("file.txt", "start\nbase\nend\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "incoming"]);
    repo.write("file.txt", "start\ntheirs\nend\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "incoming"]);
    repo.git(&["checkout", "main"]);
    repo.write("file.txt", "start\nours\nend\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "ours"]);
    assert!(git::run(
        &SYSTEM_GIT,
        &repo.0,
        &["-c", "merge.conflictStyle=diff3", "merge", "incoming"],
    )
    .is_err());
    let review = prepare(&SYSTEM_GIT, &repo.0, "file.txt", Action::Edit).unwrap();
    let text = review.text.clone().unwrap();
    (repo, review, text)
}

fn spawn_mock_llm(status: u16, response_body: String) -> (String, std::thread::JoinHandle<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(&mut socket);
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse::<usize>().unwrap();
            }
        }
        let mut raw = vec![0u8; length];
        reader.read_exact(&mut raw).unwrap();
        let captured: Value = serde_json::from_slice(&raw).unwrap();
        write!(
            socket,
            "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
            response_body.len()
        )
        .unwrap();
        captured
    });
    (format!("http://{address}/v1"), handle)
}

#[test]
fn solve_conflict_parses_json_and_extracts_usage_even_with_empty_commit_instructions() {
    let (_repo, review, text) = conflict_fixture();
    let request = build_request("file.txt", &text, &review, &[], true, None, 64 * 1024).unwrap();
    let body = json!({
        "model": "gpt-test",
        "choices": [{
            "message": {
                "content": r#"{"resolutions":[{"id":0,"content":"ours\ntheirs\n"}]}"#
            }
        }],
        "usage": {
            "prompt_tokens": 120,
            "completion_tokens": 30,
            "total_tokens": 150
        }
    })
    .to_string();
    let (endpoint, server) = spawn_mock_llm(200, body);
    let config = Config {
        endpoint,
        model: "gpt-test".into(),
        instructions: String::new(),
        store_api_key: false,
        ..Config::default()
    };

    let solved =
        solve_conflict(&config, &text, &request, &review, &AtomicBool::new(false)).unwrap();
    let sent = server.join().unwrap();
    assert_eq!(solved.draft, "start\nours\ntheirs\nend\n");
    assert_eq!(solved.model.as_deref(), Some("gpt-test"));
    assert_eq!(
        solved.usage,
        Some(TokenUsage {
            input: 120,
            output: 30,
            total: 150,
        })
    );
    let system_prompt = sent
        .pointer("/messages/0/content")
        .unwrap()
        .as_str()
        .unwrap();
    assert!(system_prompt.contains("Git merge conflict resolver"));
    let user_prompt = sent
        .pointer("/messages/1/content")
        .unwrap()
        .as_str()
        .unwrap();
    assert!(user_prompt.contains("--- OURS ---"));
    assert!(user_prompt.contains("--- THEIRS ---"));
}

#[test]
fn solve_conflict_accepts_markdown_fenced_json_and_rejects_bad_replies() {
    let (_repo, review, text) = conflict_fixture();
    let request = build_request("file.txt", &text, &review, &[], true, None, 64 * 1024).unwrap();

    let fenced = "```json\n{\"resolutions\":[{\"id\":0,\"content\":\"combined\"}]}\n```";
    let parsed = parse_conflict_response(fenced, &request.mode).unwrap();
    assert_eq!(parsed, AiResolution::Blocks(vec![(0, "combined".into())]));

    assert!(parse_conflict_response("not json", &request.mode).is_err());

    let bad_body = json!({
        "choices": [{
            "message": {
                "content": r#"{"resolutions":[{"id":0,"content":"<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> incoming\n"}]}"#
            }
        }]
    })
    .to_string();
    let (endpoint, server) = spawn_mock_llm(200, bad_body);
    let config = Config {
        endpoint,
        model: "gpt-test".into(),
        store_api_key: false,
        ..Config::default()
    };
    let error =
        solve_conflict(&config, &text, &request, &review, &AtomicBool::new(false)).unwrap_err();
    server.join().unwrap();
    assert!(error.contains("conflict markers"));
}

#[test]
fn solve_conflict_shows_provider_error_without_the_api_key() {
    let (_repo, review, text) = conflict_fixture();
    let request = build_request("file.txt", &text, &review, &[], true, None, 64 * 1024).unwrap();

    let (endpoint, server) = spawn_mock_llm(
        500,
        r#"{"error":{"message":"super-secret-api-key and conflict contents"}}"#.into(),
    );
    let config = Config {
        endpoint,
        model: "gpt-test".into(),
        api_key: "super-secret-api-key".into(),
        store_api_key: false,
        ..Config::default()
    };
    let error =
        solve_conflict(&config, &text, &request, &review, &AtomicBool::new(false)).unwrap_err();
    server.join().unwrap();
    assert!(error.contains("HTTP 500"));
    assert!(error.contains("conflict contents"), "{error}");
    assert!(!error.contains("super-secret-api-key"), "{error}");

    let cancelled =
        solve_conflict(&config, &text, &request, &review, &AtomicBool::new(true)).unwrap_err();
    assert_eq!(cancelled, "AI conflict resolution cancelled");
}
