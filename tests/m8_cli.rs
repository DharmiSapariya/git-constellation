use git_constellation::{export::svg_to_png, init};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Self {
        let d = std::env::temp_dir().join(format!(
            "constel-m8-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&d).unwrap();
        Self(d)
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_constel"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn ok(o: Output) -> Vec<u8> {
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(o.stderr.is_empty());
    o.stdout
}
fn fixture(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.json"))
        .display()
        .to_string()
}

#[test]
fn help_and_usage_errors_do_not_open_files() {
    let d = Tmp::new();
    fs::write(d.0.join("constellation.toml"), "invalid [").unwrap();
    for c in [
        "render",
        "stats",
        "explain",
        "card",
        "timelapse",
        "init",
        "preview",
    ] {
        assert!(
            String::from_utf8(ok(d.run(&[c, "--help"])))
                .unwrap()
                .contains("Usage")
        );
    }
    for args in [
        &["stats"][..],
        &["card", "--from-file", "missing", "--format", "gif"],
        &["timelapse", "--frames", "1", "--from-file", "missing"],
        &["explain", "a/b/c", "--from-file", "missing"],
        &["stats", "username", "--from-file", "missing"],
    ] {
        assert_eq!(d.run(args).status.code(), Some(2));
    }
    ok(d.run(&["init", "--dir", "starter"]));
}
#[test]
fn init_end_to_end_and_conflicts() {
    let d = Tmp::new();
    ok(d.run(&["init"]));
    let config = d.0.join("constellation.toml");
    let modified = config.metadata().unwrap().modified().unwrap();
    let again = String::from_utf8(ok(d.run(&["init"]))).unwrap();
    assert_eq!(again.matches("current ").count(), 3);
    assert_eq!(config.metadata().unwrap().modified().unwrap(), modified);
    ok(d.run(&["render", "--from-file", "examples/activity.json"]));
    let svg = fs::read_to_string(d.0.join("constellation.svg")).unwrap();
    ok(d.run(&[
        "render",
        "--theme",
        "paper",
        "--from-file",
        "examples/activity.json",
    ]));
    assert_ne!(
        fs::read_to_string(d.0.join("constellation.svg")).unwrap(),
        svg
    );
    let stats = ok(d.run(&["stats", "--from-file", "examples/activity.json", "--json"]));
    assert_eq!(stats.last(), Some(&b'\n'));
    assert!(
        serde_json::from_slice::<serde_json::Value>(&stats).unwrap()["stars_drawn"].is_number()
    );
    fs::write(&config, "changed").unwrap();
    fs::remove_file(d.0.join("examples/activity.json")).unwrap();
    assert_eq!(d.run(&["init"]).status.code(), Some(1));
    assert!(!d.0.join("examples/activity.json").exists());
    assert_eq!(fs::read_to_string(config).unwrap(), "changed");
}
#[test]
fn init_concurrent_and_unsafe_parents() {
    let d = Tmp::new();
    std::thread::scope(|scope| {
        let first = scope.spawn(|| init::create(&d.0));
        let second = init::create(&d.0);
        assert!(first.join().unwrap().is_ok() || second.is_ok());
    });
    assert!(init::create(&d.0).is_ok());
    let other = Tmp::new();
    fs::write(other.0.join("examples"), "existing").unwrap();
    assert!(init::create(&other.0).is_err());
    assert!(!other.0.join("constellation.toml").exists());
    #[cfg(unix)]
    {
        let outside = Tmp::new();
        let linked = Tmp::new();
        std::os::unix::fs::symlink(&outside.0, linked.0.join("examples")).unwrap();
        assert!(init::create(&linked.0).is_err());
        assert!(outside.0.read_dir().unwrap().next().is_none());
    }
}
#[test]
fn reports_card_and_timelapse_use_real_files() {
    let d = Tmp::new();
    let f = fixture("medium");
    let inp = "a file.json";
    fs::copy(f, d.0.join(inp)).unwrap();
    let stats = ok(d.run(&["stats", "--from-file", inp, "--json"]));
    assert_eq!(stats, ok(d.run(&["stats", "--json", "--from-file", inp])));
    let summary: serde_json::Value = serde_json::from_slice(&stats).unwrap();
    let e: serde_json::Value = serde_json::from_slice(&ok(d.run(&[
        "explain",
        "MIRA-CODES/Tidepool",
        "--from-file",
        inp,
        "--json",
    ])))
    .unwrap();
    assert_eq!(e["score"]["total"], summary["top_stars"][0]["score"]);
    let missing = d.run(&["explain", "absent", "--from-file", inp]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    ok(d.run(&["card", "--from-file", inp, "--format", "svg"]));
    let svg = fs::read_to_string(d.0.join("constellation-card.svg")).unwrap();
    assert!(svg.contains("viewBox=\"0 0 1200 630\"") && !svg.contains("@keyframes"));
    assert!(svg.contains("22 stars") && svg.contains("5 constellations"));
    ok(d.run(&["card", "--from-file", inp, "--scale", "0.5"]));
    let png = fs::read(d.0.join("constellation-card.png")).unwrap();
    assert_eq!(png, svg_to_png(&svg, 0.5).unwrap());
    let map = tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert_eq!((map.width(), map.height()), (600, 315));
    for still in [false, true] {
        let mut args = vec![
            "timelapse",
            "--from-file",
            inp,
            "--frames",
            "3",
            "--scale",
            "0.2",
        ];
        if still {
            args.push("--static");
        }
        ok(d.run(&args));
        let file = d.0.join("constellation-year.gif");
        let bytes = fs::read(&file).unwrap();
        ok(d.run(&args));
        assert_eq!(fs::read(&file).unwrap(), bytes);
        assert_eq!(bytes.windows(11).any(|w| w == b"NETSCAPE2.0"), !still);
        let mut reader = gif::DecodeOptions::new()
            .read_info(bytes.as_slice())
            .unwrap();
        assert_eq!((reader.width(), reader.height()), (240, 126));
        let mut images = Vec::new();
        while let Some(frame) = reader.read_next_frame().unwrap() {
            assert_eq!(frame.delay, 20);
            images.push(frame.buffer[..240 * 120].to_vec());
        }
        assert_eq!(images.len(), if still { 1 } else { 3 });
        if !still {
            assert_ne!(images[0], images[2]);
        }
    }
    let year = d.0.join("constellation-year.gif");
    let previous = fs::read(&year).unwrap();
    assert_eq!(
        d.run(&["timelapse", "--from-file", inp, "--scale", "3"])
            .status
            .code(),
        Some(1)
    );
    assert_eq!(fs::read(year).unwrap(), previous);
}

#[test]
fn failures_are_actionable_and_preserve_existing_files() {
    let d = Tmp::new();
    let f = fixture("small");
    fs::write(d.0.join("keep"), "keep").unwrap();
    for args in [
        vec!["card", "--from-file", &f, "--scale", "20", "--out", "keep"],
        vec![
            "timelapse",
            "--date",
            "2099-01-01",
            "--from-file",
            &f,
            "--out",
            "keep",
        ],
        vec!["render", "--from-file", "missing file", "--out", "keep"],
        vec![
            "stats",
            "--config",
            "absent file",
            "--json",
            "--from-file",
            &f,
        ],
        vec!["explain", "wrong/repo", "--from-file", &f],
        vec!["preview", "--from-file", "missing file"],
    ] {
        let result = d.run(&args);
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
        assert_eq!(fs::read(d.0.join("keep")).unwrap(), b"keep");
    }
    fs::write(d.0.join("broken.json"), "{").unwrap();
    let err = d.run(&["stats", "--from-file", "broken.json"]);
    assert!(String::from_utf8_lossy(&err.stderr).contains("broken.json"));
    fs::write(d.0.join("bad.toml"), "=broken").unwrap();
    assert_eq!(
        d.run(&["explain", "x", "--config", "bad.toml", "--from-file", &f])
            .status
            .code(),
        Some(1)
    );
    let empty = fixture("empty");
    ok(d.run(&[
        "card",
        "--theme",
        "mono",
        "--from-file",
        &empty,
        "--format",
        "svg",
        "--out",
        "empty.svg",
    ]));
    assert!(
        fs::read_to_string(d.0.join("empty.svg"))
            .unwrap()
            .contains("0 stars")
    );
    ok(d.run(&[
        "card",
        "--from-file",
        &fixture("large"),
        "--theme",
        "paper",
        "--format",
        "svg",
        "--out",
        "large.svg",
    ]));
}
