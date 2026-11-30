//! Shared snapshot input and completed-file publication.
use crate::{Activity, SkyError};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);

pub fn load(path: &Path) -> Result<Activity, SkyError> {
    let data = fs::read_to_string(path)
        .map_err(|e| SkyError::Export(format!("could not read {}: {e}", path.display())))?;
    parse(&data, path)
}
pub(crate) fn parse(data: &str, path: &Path) -> Result<Activity, SkyError> {
    Activity::from_json(data)
        .map_err(|e| SkyError::InvalidActivity(format!("{}: {e}", path.display())))
}

pub fn write(path: &Path, data: &[u8]) -> Result<PathBuf, SkyError> {
    let result = (|| -> std::io::Result<()> {
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let tmp = path.with_file_name(format!(".constel-{}-{id}.tmp", std::process::id()));
            if tmp == path {
                continue;
            }
            let mut f = match fs::File::create_new(&tmp) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                other => other?,
            };
            let result = f.write_all(data).and_then(|()| f.sync_all());
            drop(f);
            let result = result.and_then(|()| fs::rename(&tmp, path));
            if result.is_err() {
                let _ = fs::remove_file(tmp);
            }
            return result;
        }
    })();
    result.map_err(|e| SkyError::Export(format!("could not write {}: {e}", path.display())))?;
    Ok(path.into())
}
