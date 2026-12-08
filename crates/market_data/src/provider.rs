use chrono::NaiveDate;
use thiserror::Error;
use tradironi_core::domain::{CorporateAction, RawBar};

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("http error: {0}")]
    Http(String),
    #[error("rate limited: {0}")]
    RateLimited(String),
    #[error("missing data: {0}")]
    MissingData(String),
    #[error("unexpected response: {0}")]
    Unexpected(String),
}

pub trait MarketDataProvider {
    fn name(&self) -> &str;
    fn fetch_daily_bars(
        &self,
        symbol: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<RawBar>, ProviderError>;
    fn fetch_corporate_actions(
        &self,
        symbol: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<CorporateAction>, ProviderError>;
}
