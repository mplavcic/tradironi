use crate::error::CoreError;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::str::FromStr;

pub const DEFAULT_WATCHLIST: &[&str] = &[
    "SPY", "QQQ", "AAPL", "MSFT", "NVDA", "AMZN", "GOOGL", "META", "TSLA", "JPM",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub data: DataConfig,
    pub storage: StorageConfig,
    pub backtest: BacktestConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataConfig {
    pub provider: String,
    pub watchlist: Vec<String>,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    pub data_dir: PathBuf,
    pub catalog_dir: PathBuf,
    pub actions_path: PathBuf,
    pub manifests_dir: PathBuf,
    pub reports_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestConfig {
    pub initial_cash: Decimal,
    pub commission_bps: Decimal,
    pub slippage_bps: Decimal,
    pub fill_timing: FillTiming,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FillTiming {
    NextOpen,
}

#[derive(Debug, Clone)]
pub struct Secrets {
    pub alpaca_api_key_id: String,
    pub alpaca_api_secret_key: String,
}

impl Config {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, CoreError> {
        let path = path.as_ref();
        let raw = std::fs::read_to_string(path).map_err(|source| CoreError::ConfigRead {
            path: path.display().to_string(),
            source,
        })?;
        let cfg: Config = toml::from_str(&raw).map_err(|source| CoreError::ConfigParse {
            path: path.display().to_string(),
            source,
        })?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        if self.data.provider.trim().is_empty() {
            return Err(CoreError::InvalidConfig(
                "data.provider must not be empty".into(),
            ));
        }
        if self.data.watchlist.is_empty() {
            return Err(CoreError::InvalidConfig(
                "data.watchlist must not be empty".into(),
            ));
        }
        for sym in &self.data.watchlist {
            let t = sym.trim();
            if t.is_empty()
                || t.chars()
                    .any(|c| !c.is_ascii_alphanumeric() && c != '.' && c != '-')
            {
                return Err(CoreError::InvalidConfig(format!("invalid symbol '{sym}'")));
            }
        }
        if self.data.end_date < self.data.start_date {
            return Err(CoreError::InvalidConfig(
                "data.end_date must be >= data.start_date".into(),
            ));
        }
        if self.backtest.initial_cash <= Decimal::ZERO {
            return Err(CoreError::InvalidConfig(
                "backtest.initial_cash must be > 0".into(),
            ));
        }
        if self.backtest.commission_bps < Decimal::ZERO
            || self.backtest.slippage_bps < Decimal::ZERO
        {
            return Err(CoreError::InvalidConfig("bps values must be >= 0".into()));
        }
        if self.backtest.fill_timing != FillTiming::NextOpen {
            return Err(CoreError::InvalidConfig("unsupported fill_timing".into()));
        }
        Ok(())
    }

    pub fn default_watchlist() -> Vec<String> {
        DEFAULT_WATCHLIST.iter().map(|s| s.to_string()).collect()
    }
}

pub fn load_dotenv(path: impl AsRef<Path>) {
    let _ = dotenvy::from_filename(path.as_ref());
}

pub fn load_secrets() -> Result<Secrets, CoreError> {
    let key = std::env::var("ALPACA_API_KEY_ID")
        .map_err(|_| CoreError::MissingSecret("ALPACA_API_KEY_ID"))?;
    let secret = std::env::var("ALPACA_API_SECRET_KEY")
        .map_err(|_| CoreError::MissingSecret("ALPACA_API_SECRET_KEY"))?;
    if key.trim().is_empty() {
        return Err(CoreError::MissingSecret("ALPACA_API_KEY_ID"));
    }
    if secret.trim().is_empty() {
        return Err(CoreError::MissingSecret("ALPACA_API_SECRET_KEY"));
    }
    Ok(Secrets {
        alpaca_api_key_id: key,
        alpaca_api_secret_key: secret,
    })
}

pub fn parse_decimal(s: &str, field: &str) -> Result<Decimal, CoreError> {
    Decimal::from_str(s)
        .map_err(|_| CoreError::InvalidConfig(format!("invalid decimal for {field}: {s}")))
}
