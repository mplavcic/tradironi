use crate::manifest::StoreError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tradironi_core::domain::RawBar;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BarRecord {
    pub symbol: String,
    pub date: String,
    pub session_close_utc: String,
    pub open: String,
    pub high: String,
    pub low: String,
    pub close: String,
    pub volume: String,
    pub currency: String,
    pub provider: String,
    pub provider_symbol: String,
}

impl From<&RawBar> for BarRecord {
    fn from(b: &RawBar) -> Self {
        Self {
            symbol: b.symbol.ticker.clone(),
            date: b.date.to_string(),
            session_close_utc: b.session_close_utc.to_rfc3339(),
            open: b.open.to_string(),
            high: b.high.to_string(),
            low: b.low.to_string(),
            close: b.close.to_string(),
            volume: b.volume.to_string(),
            currency: b.currency.clone(),
            provider: b.provider.clone(),
            provider_symbol: b.provider_symbol.clone(),
        }
    }
}

pub fn bars_path(catalog_dir: &Path, symbol: &str) -> PathBuf {
    catalog_dir.join(format!("bars_{}.jsonl", symbol.to_lowercase()))
}

pub fn write_bars(catalog_dir: &Path, bars: &[RawBar]) -> Result<usize, StoreError> {
    fs::create_dir_all(catalog_dir).map_err(|source| StoreError::Io {
        path: catalog_dir.display().to_string(),
        source,
    })?;
    use std::collections::BTreeMap;
    let mut by_symbol: BTreeMap<String, BTreeMap<String, BarRecord>> = BTreeMap::new();
    for bar in bars {
        let _ = by_symbol.entry(bar.symbol.ticker.clone()).or_default();
    }
    for sym in by_symbol.keys().cloned().collect::<Vec<_>>() {
        let path = bars_path(catalog_dir, &sym);
        if path.exists() {
            let existing = read_bars_file(&path)?;
            let map = by_symbol.entry(sym.clone()).or_default();
            for rec in existing {
                map.insert(rec.date.clone(), rec);
            }
        }
    }
    for bar in bars {
        let map = by_symbol.entry(bar.symbol.ticker.clone()).or_default();
        let rec = BarRecord::from(bar);
        map.insert(rec.date.clone(), rec);
    }
    let mut count = 0usize;
    for (sym, map) in &by_symbol {
        let path = bars_path(catalog_dir, sym);
        let mut out = String::new();
        for rec in map.values() {
            out.push_str(&serde_json::to_string(rec).map_err(|source| StoreError::Serde {
                path: path.display().to_string(),
                source,
            })?);
            out.push('\n');
            count += 1;
        }
        fs::write(&path, out).map_err(|source| StoreError::Io {
            path: path.display().to_string(),
            source,
        })?;
    }
    Ok(count)
}

fn read_bars_file(path: &Path) -> Result<Vec<BarRecord>, StoreError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let body = fs::read_to_string(path).map_err(|source| StoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut out = Vec::new();
    for line in body.lines().filter(|l| !l.trim().is_empty()) {
        out.push(serde_json::from_str(line).map_err(|source| StoreError::Serde {
            path: path.display().to_string(),
            source,
        })?);
    }
    Ok(out)
}

pub fn read_bars(catalog_dir: &Path, symbol: &str) -> Result<Vec<RawBar>, StoreError> {
    let path = bars_path(catalog_dir, symbol);
    let records = read_bars_file(&path)?;
    let mut bars = Vec::new();
    for r in records {
        let session_close_utc = chrono::DateTime::parse_from_rfc3339(&r.session_close_utc)
            .map_err(|e| StoreError::Io {
                path: path.display().to_string(),
                source: std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()),
            })?
            .with_timezone(&chrono::Utc);
        let parse_dec = |s: &str| {
            s.parse::<rust_decimal::Decimal>().map_err(|e: rust_decimal::Error| StoreError::Io {
                path: path.display().to_string(),
                source: std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()),
            })
        };
        bars.push(RawBar {
            symbol: tradironi_core::domain::Symbol::new(&r.symbol),
            date: chrono::NaiveDate::parse_from_str(&r.date, "%Y-%m-%d").map_err(|e| {
                StoreError::Io {
                    path: path.display().to_string(),
                    source: std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()),
                }
            })?,
            session_close_utc,
            open: parse_dec(&r.open)?,
            high: parse_dec(&r.high)?,
            low: parse_dec(&r.low)?,
            close: parse_dec(&r.close)?,
            volume: parse_dec(&r.volume)?,
            currency: r.currency,
            provider: r.provider,
            provider_symbol: r.provider_symbol,
        });
    }
    bars.sort_by_key(|b| b.date);
    Ok(bars)
}
