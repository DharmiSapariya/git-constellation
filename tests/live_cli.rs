use std::{fs, process::Command};
const BIN: &str = env!("CARGO_BIN_EXE_constel");
#[test]
fn source_grammar_and_missing_credentials_are_local() {
    for command in ["render", "stats", "card", "timelapse"] {
        for (args, code) in [
            (vec![command], 2),
            (vec![command, "me", "--from-file", "missing"], 2),
            (vec![command, "bad/name"], 2),
            (vec![command, "Ada"], 1),
        ] {
            let r = Command::new(BIN)
                .args(args)
                .env_remove("GH_TOKEN")
                .env_remove("GITHUB_TOKEN")
                .output()
                .unwrap();
            assert_eq!(r.status.code(), Some(code));
            assert!(r.stdout.is_empty());
            if code == 1 {
                assert!(String::from_utf8_lossy(&r.stderr).contains("GH_TOKEN"))
            }
        }
    }
    for (args, code) in [
        (vec!["explain", "a/b/c"], 2),
        (vec!["explain", "repo"], 2),
        (vec!["explain", "Ada/sky"], 1),
        (vec!["fetch", "Ada"], 1),
    ] {
        let r = Command::new(BIN)
            .args(args)
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .output()
            .unwrap();
        assert_eq!(r.status.code(), Some(code));
        assert!(r.stdout.is_empty());
    }
}
#[test]
fn configured_size_and_star_tint_reach_outputs() {
    let dir = std::env::temp_dir().join(format!("constel-options-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/medium.json");
    fs::write(
        dir.join("constellation.toml"),
        "width=480\nheight=320\n[colors]\nrust='#01abcd'",
    )
    .unwrap();
    let run = |args: &[&str]| {
        let r = Command::new(BIN)
            .current_dir(&dir)
            .args(args)
            .arg("--from-file")
            .arg(&fixture)
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env("HTTPS_PROXY", "http://127.0.0.1:1")
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        r.stdout
    };
    run(&["render"]);
    let svg = fs::read_to_string(dir.join("constellation.svg")).unwrap();
    assert!(svg.contains("width=\"480\" height=\"320\""));
    assert!(svg.contains("#01abcd"));
    let v: serde_json::Value =
        serde_json::from_slice(&run(&["explain", "tidepool", "--json"])).unwrap();
    assert_eq!(v["star"]["body_color"], "#01abcd");
    run(&["render", "--format", "png"]);
    let png = fs::read(dir.join("constellation.png")).unwrap();
    assert_eq!(&png[16..20], &480u32.to_be_bytes());
    assert_eq!(&png[20..24], &320u32.to_be_bytes());
    run(&["card", "--format", "svg"]);
    let card = fs::read_to_string(dir.join("constellation-card.svg")).unwrap();
    assert!(card.contains("width=\"1200\" height=\"630\""));
    assert!(card.contains("#01abcd"));
    fs::remove_dir_all(dir).unwrap();
}
