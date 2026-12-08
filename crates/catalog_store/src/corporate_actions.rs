use crate::manifest::StoreError;
use std::fs;
use std::path::Path;
use tradironi_core::domain::CorporateAction;

pub fn actions_path(path: &Path) -> &Path {
    path
}

pub fn write_actions(path: &Path, actions: &[CorporateAction]) -> Result<usize, StoreError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| StoreError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    // idempotent merge by key
    let mut existing = if path.exists() {
        read_actions(path)?
    } else {
        Vec::new()
    };
    existing.extend(actions.iter().cloned());
    existing.sort_by(|a, b| {
        a.symbol
            .ticker
            .cmp(&b.symbol.ticker)
            .then(a.ex_date.cmp(&b.ex_date))
            .then(format!("{:?}", a.action_type).cmp(&format!("{:?}", b.action_type)))
            .then(a.cash_dividend.cmp(&b.cash_dividend))
            .then(a.split_ratio.cmp(&b.split_ratio))
    });
    existing.dedup_by(|a, b| {
        a.symbol.ticker == b.symbol.ticker
            && a.ex_date == b.ex_date
            && a.action_type == b.action_type
            && a.pay_date == b.pay_date
            && a.split_ratio == b.split_ratio
            && a.cash_dividend == b.cash_dividend
    });
    let body = serde_json::to_vec_pretty(&existing).map_err(|source| StoreError::Serde {
        path: path.display().to_string(),
        source,
    })?;
    fs::write(path, body).map_err(|source| StoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(existing.len())
}

pub fn read_actions(path: &Path) -> Result<Vec<CorporateAction>, StoreError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let body = fs::read(path).map_err(|source| StoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    serde_json::from_slice(&body).map_err(|source| StoreError::Serde {
        path: path.display().to_string(),
        source,
    })
}
