//! Initialize a local project. An exclusive directory lock serializes concurrent initializers.
use crate::SkyError;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

const CONFIG: &str = "theme = \"midnight\"\nlabels = \"major\"\nfaces = true\n";
const WORKFLOW: &str = r#"name: Render constellation
on: workflow_dispatch
permissions:
  contents: read
jobs:
  render:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      # In a standalone project, copy the complete M8 crate into tools/git-constellation/.
      - name: Build and render the local snapshot
        shell: bash
        run: |
          manifest=tools/git-constellation/Cargo.toml
          if ! test -f "$manifest"; then manifest=Cargo.toml; fi
          if ! test -f "$manifest"; then echo "Place the M8 source in tools/git-constellation/"; exit 1; fi
          cargo run --locked --manifest-path "$manifest" --bin constel -- render --from-file examples/activity.json --out constellation.svg
      - uses: actions/upload-artifact@v4
        with:
          name: constellation
          path: constellation.svg
"#;
const FILES: [(&str, &str); 3] = [
    ("constellation.toml", CONFIG),
    (
        "examples/activity.json",
        include_str!("../tests/fixtures/small.json"),
    ),
    (".github/workflows/constellation.yml", WORKFLOW),
];

fn preflight(root: &Path, rel: &str, content: &str) -> std::io::Result<bool> {
    let mut path = root.to_path_buf();
    for part in Path::new(rel).components() {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(std::io::Error::other(format!("symlink {}", path.display())));
            }
            Ok(meta) if path != root.join(rel) && !meta.is_dir() => {
                return Err(std::io::Error::other(format!(
                    "expected directory {}",
                    path.display()
                )));
            }
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        }
    }
    if fs::read(path)? == content.as_bytes() {
        Ok(true)
    } else {
        Err(std::io::Error::other("existing contents differ"))
    }
}
pub fn create(root: &Path) -> Result<Vec<String>, SkyError> {
    create_mode(root, false)
}
pub fn create_mode(root: &Path, profile: bool) -> Result<Vec<String>, SkyError> {
    let profile_files = [
        ("constellation.toml", CONFIG),
        (
            ".github/workflows/constellation.yml",
            include_str!("../examples/profile/workflow.yml"),
        ),
        ("PROFILE.md", include_str!("../examples/profile/PROFILE.md")),
    ];
    let files = if profile { profile_files } else { FILES };
    let fail = |e: std::io::Error| SkyError::Export(format!("init {}: {e}", root.display()));
    fs::create_dir_all(root).map_err(fail)?;
    let lock = root.join(".constel-init.lock");
    fs::create_dir(&lock)
        .map_err(|e| SkyError::Export(format!("init lock {}: {e}", lock.display())))?;
    let mut made: Vec<PathBuf> = Vec::new();
    let result = (|| {
        let mut missing = Vec::new();
        let mut messages = Vec::new();
        let mut conflicts = Vec::new();
        for (rel, data) in files {
            match preflight(root, rel, data) {
                Ok(false) => missing.push((rel, data)),
                Ok(true) => messages.push(format!("current {rel}")),
                Err(e) => conflicts.push(format!("{rel}: {e}")),
            }
        }
        if !conflicts.is_empty() {
            return Err(SkyError::Export(conflicts.join(", ")));
        }
        for (rel, data) in missing {
            let path = root.join(rel);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(fail)?;
            }
            let mut file = fs::File::create_new(&path).map_err(fail)?;
            made.push(path);
            file.write_all(data.as_bytes())
                .and_then(|()| file.sync_all())
                .map_err(fail)?;
            messages.push(format!("created {rel}"));
        }
        Ok(messages)
    })();
    if result.is_err() {
        for path in made {
            let _ = fs::remove_file(path);
        }
    }
    fs::remove_dir(lock).map_err(fail)?;
    result
}
