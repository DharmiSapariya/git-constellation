//! A loopback preview that publishes a complete generation after successful rendering.
use crate::{
    Options, SkyError,
    config::{DEFAULT_CONFIG_FILE, Overrides, parse_config},
    export::render_svg,
    files,
};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Response, Server};

const INTERVAL: Duration = Duration::from_millis(300);
const PAGE: &str = r#"<!doctype html><html lang="en"><meta charset="utf-8"><title>Constellation preview</title><style>body{margin:0;background:#101322;color:white;font:16px system-ui}img{display:block;width:100%;height:auto}p{padding:0 1em}</style><img id="sky" src="/sky.svg" alt="Constellation sky"><p role="status" id="status"></p><script>
let revision;
async function refresh(){try{const r=await fetch('/status.json',{cache:'no-store'});const s=await r.json();document.getElementById('status').textContent=s.error||'';if(revision!==s.revision){document.getElementById('sky').src='/sky.svg?v='+s.revision;revision=s.revision}}catch(e){document.getElementById('status').textContent='Preview disconnected'}finally{setTimeout(refresh,400)}}refresh();
</script></html>"#;

type Contents = Result<String, String>;
#[derive(PartialEq)]
struct Inputs {
    activity: Contents,
    config: Result<Option<String>, String>,
}

pub struct Preview {
    file: PathBuf,
    overrides: Overrides,
    last: Option<Inputs>,
    pub svg: String,
    pub revision: u64,
    pub error: Option<String>,
}
impl Preview {
    pub fn open(file: &Path, overrides: Overrides) -> Result<Self, SkyError> {
        let mut state = Self {
            file: file.into(),
            overrides,
            last: None,
            svg: String::new(),
            revision: 0,
            error: None,
        };
        state.refresh();
        if let Some(e) = &state.error {
            return Err(SkyError::Render(e.clone()));
        }
        Ok(state)
    }
    pub fn refresh(&mut self) {
        let config = self
            .overrides
            .config
            .as_deref()
            .unwrap_or(Path::new(DEFAULT_CONFIG_FILE));
        let contents = Inputs {
            activity: fs::read_to_string(&self.file)
                .map_err(|e| format!("could not read {}: {e}", self.file.display())),
            config: match fs::read_to_string(config) {
                Ok(s) => Ok(Some(s)),
                Err(e) if e.kind() == ErrorKind::NotFound && self.overrides.config.is_none() => {
                    Ok(None)
                }
                Err(e) => Err(format!("could not read {}: {e}", config.display())),
            },
        };
        if self.last.as_ref() == Some(&contents) {
            return;
        }
        let result = (|| {
            let text = contents
                .activity
                .as_ref()
                .map_err(|e| SkyError::Render(e.clone()))?;
            let toml = contents
                .config
                .as_ref()
                .map_err(|e| SkyError::Render(e.clone()))?;
            let path = config.display().to_string();
            let parsed = toml
                .as_ref()
                .map(|s| parse_config(s, &path))
                .transpose()?
                .map(|v| (path, v));
            let options = Options::build(parsed, &self.overrides)?;
            render_svg(&files::parse(text, &self.file)?, &options, false)
        })();
        self.last = Some(contents);
        match result {
            Ok(svg) => {
                self.svg = svg;
                self.revision += 1;
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
}

pub fn serve(server: &Server, mut state: Preview, stop: &AtomicBool) -> std::io::Result<()> {
    let mut refreshed = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if refreshed.elapsed() >= INTERVAL {
            state.refresh();
            refreshed = Instant::now();
        }
        let Some(req) = server.recv_timeout(INTERVAL)? else {
            continue;
        };
        let route = req.url().split('?').next().unwrap_or("");
        let (code, mime, body) = if req.method() != &Method::Get {
            (405, "text/plain", "GET required".into())
        } else {
            match route {
                "/" => (200, "text/html; charset=utf-8", PAGE.into()),
                "/sky.svg" => (200, "image/svg+xml", state.svg.clone()),
                "/status.json" => (
                    200,
                    "application/json",
                    serde_json::json!({"revision":state.revision,"error":state.error}).to_string(),
                ),
                _ => (404, "text/plain", "Unknown preview resource".into()),
            }
        };
        let mut response = Response::from_string(body).with_status_code(code);
        for (key, value) in [("Content-Type", mime), ("Cache-Control", "no-store")] {
            if let Ok(h) = Header::from_bytes(key, value) {
                response.add_header(h);
            }
        }
        // A browser may cancel a superseded image request during live reload.
        let _ = req.respond(response);
    }
    Ok(())
}
pub fn run(file: &Path, overrides: Overrides, port: u16) -> Result<(), SkyError> {
    let state = Preview::open(file, overrides)?;
    let addr = ("127.0.0.1", port);
    let server = Server::http(addr)
        .map_err(|e| SkyError::Render(format!("cannot bind 127.0.0.1:{port}: {e}")))?;
    println!("http://{}/", server.server_addr());
    std::io::stdout()
        .flush()
        .map_err(|e| SkyError::Render(e.to_string()))?;
    serve(&server, state, &AtomicBool::new(false)).map_err(|e| SkyError::Render(e.to_string()))
}
