use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lastref-tui"))
}

#[test]
fn help_exits_zero_and_prints_usage() {
    let output = binary().arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Usage:"));
    assert!(stdout.contains("lastref-tui"));
    assert!(stdout.contains("INDEX"));
    assert!(output.stderr.is_empty());
}

#[test]
fn version_exits_zero_and_prints_version() {
    let output = binary().arg("--version").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("lastref-tui 0.4.0"));
    assert!(output.stderr.is_empty());
}

#[test]
fn missing_index_path_exits_nonzero_with_stderr() {
    let output = binary()
        .arg("/definitely/not/a/lastref-index.jsonl")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("error:"));
    assert!(stderr.contains("cannot read"));
    assert!(stderr.contains("lastref-index.jsonl"));
    assert!(output.stdout.is_empty());
}

#[test]
fn malformed_index_file_exits_nonzero_with_stderr() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.jsonl");
    fs::write(&path, "{not valid json}\n").unwrap();

    let output = binary().arg(&path).output().unwrap();
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("malformed index"));
    assert!(output.stdout.is_empty());
}

#[test]
fn no_index_without_tty_exits_cleanly_with_error() {
    let output = binary()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("error:"));
    assert!(stderr.contains("terminal"));
    assert!(output.stdout.is_empty());
}

#[test]
fn malformed_stdin_index_exits_nonzero_with_stderr() {
    let mut child = binary()
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"{not valid json}\n")
        .unwrap();
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("malformed index"));
    assert!(output.stdout.is_empty());
}
