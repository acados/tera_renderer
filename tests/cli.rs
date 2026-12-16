use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "tera-renderer-test-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("templates")).unwrap();
        Self(path)
    }

    fn run(&self, template: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_t_renderer"))
            .current_dir(&self.0)
            .args(["templates/**/*", template, "context.json", "output.txt"])
            .output()
            .unwrap()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn renders_nested_templates_from_glob() {
    let dir = TestDir::new();
    fs::create_dir(dir.0.join("templates/nested")).unwrap();
    fs::write(
        dir.0.join("templates/nested/main.txt"),
        "{% include \"part.txt\" %} {{ user.name }}!",
    )
    .unwrap();
    fs::write(dir.0.join("templates/part.txt"), "Hello").unwrap();
    fs::write(dir.0.join("context.json"), r#"{"user":{"name":"Tera"}}"#).unwrap();

    let output = dir.run("nested/main.txt");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(dir.0.join("output.txt")).unwrap(),
        "Hello Tera!"
    );
}

#[test]
fn reports_missing_context() {
    let dir = TestDir::new();
    fs::write(dir.0.join("templates/main.txt"), "{{ missing }}").unwrap();
    fs::write(dir.0.join("context.json"), "{}").unwrap();

    let output = dir.run("main.txt");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("missing context value `missing`"),
        "{}",
        stderr
    );
    assert!(!dir.0.join("output.txt").exists());
}

#[test]
fn reports_invalid_templates() {
    let dir = TestDir::new();
    fs::write(dir.0.join("templates/main.txt"), "{% if %}").unwrap();
    fs::write(dir.0.join("context.json"), "{}").unwrap();

    let output = dir.run("main.txt");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Template parsing error"));
    assert!(!dir.0.join("output.txt").exists());
}
