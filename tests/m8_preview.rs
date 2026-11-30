//! Watch file content and exercise the actual loopback HTTP protocol.
use git_constellation::{
    Options,
    config::Overrides,
    export::render_svg,
    files,
    preview::{Preview, serve},
};
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tiny_http::Server;

#[test]
fn loopback_routes_reload_and_preserve_the_last_good_sky() {
    let root = std::env::temp_dir().join(format!("constel-preview-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let input = root.join("activity.json");
    let config = root.join("theme.toml");
    let snapshot = include_str!("fixtures/small.json");
    fs::write(&input, snapshot).unwrap();
    fs::write(&config, "theme='paper'").unwrap();
    let overrides = Overrides {
        config: Some(config.clone()),
        ..Default::default()
    };
    let mut state = Preview::open(&input, overrides.clone()).unwrap();
    let original = render_svg(
        &files::load(&input).unwrap(),
        &Options::resolve(&overrides).unwrap(),
        false,
    )
    .unwrap();
    assert_eq!(state.svg, original);
    state.refresh();
    assert_eq!(state.revision, 1);
    let server = Server::http(("127.0.0.1", 0)).unwrap();
    let addr = server.server_addr().to_ip().unwrap();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| serve(&server, state, &stop));
        struct Shutdown<'a>(&'a AtomicBool);
        impl Drop for Shutdown<'_> {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Relaxed);
            }
        }
        let guard = Shutdown(&stop);
        let fetch = |method: &str, path: &str| {
            let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            write!(
                stream,
                "{method} {path} HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            let mut result = String::new();
            stream.read_to_string(&mut result).unwrap();
            result
        };
        assert!(fetch("GET", "/").contains("text/html"));
        assert!(fetch("GET", "/sky.svg").ends_with(&original));
        assert!(fetch("GET", "/secret").contains("404"));
        assert!(fetch("POST", "/").contains("405"));
        let wait = |revision: u64, error: bool| {
            let deadline = Instant::now() + Duration::from_secs(6);
            loop {
                let reply = fetch("GET", "/status.json");
                let s: serde_json::Value =
                    serde_json::from_str(reply.split_once("\r\n\r\n").unwrap().1).unwrap();
                if s["revision"] == revision && s["error"].is_string() == error {
                    break;
                }
                assert!(Instant::now() < deadline, "{s}");
                std::thread::sleep(Duration::from_millis(25));
            }
        };
        fs::write(&config, "theme='bogus'").unwrap();
        wait(1, true);
        assert!(fetch("GET", "/sky.svg").ends_with(&original));
        fs::write(&config, "theme='aurora'").unwrap();
        wait(2, false);
        fs::write(&input, "{").unwrap();
        wait(2, true);
        let next = root.join("next");
        fs::write(&next, snapshot.replace("juniper-lane", "juniper-lake")).unwrap();
        fs::rename(next, &input).unwrap();
        wait(3, false);
        assert!(fetch("GET", "/sky.svg?v=3").contains("juniper-lake"));
        assert!(Server::http(addr).is_err());
        drop(guard);
        worker.join().unwrap().unwrap();
    });
    fs::remove_dir_all(root).unwrap();
}
