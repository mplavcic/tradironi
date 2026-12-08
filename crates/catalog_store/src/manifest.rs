use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use tradironi_core::domain::IngestManifest;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("io error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("serde error at {path}: {source}")]
    Serde {
        path: String,
        #[source]
        source: serde_json::Error,
    },
}

pub fn write_manifest(dir: &Path, manifest: &IngestManifest) -> Result<PathBuf, StoreError> {
    fs::create_dir_all(dir).map_err(|source| StoreError::Io {
        path: dir.display().to_string(),
        source,
    })?;
    let name = format!(
        "manifest-{}-{}.json",
        manifest.provider,
        manifest.fetched_at.format("%Y%m%dT%H%M%SZ")
    );
    let path = dir.join(name);
    let body = serde_json::to_vec_pretty(manifest).map_err(|source| StoreError::Serde {
        path: path.display().to_string(),
        source,
    })?;
    fs::write(&path, body).map_err(|source| StoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(path)
}

pub fn read_manifest(path: &Path) -> Result<IngestManifest, StoreError> {
    let body = fs::read(path).map_err(|source| StoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    serde_json::from_slice(&body).map_err(|source| StoreError::Serde {
        path: path.display().to_string(),
        source,
    })
}

pub fn latest_manifest(dir: &Path) -> Result<Option<PathBuf>, StoreError> {
    if !dir.exists() {
        return Ok(None);
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|source| StoreError::Io {
            path: dir.display().to_string(),
            source,
        })?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    entries.sort();
    Ok(entries.pop())
}
