use crate::provider::{MarketDataProvider, ProviderError};
use chrono::{DateTime, NaiveDate, Utc};
use reqwest::blocking::Client;
use rust_decimal::Decimal;
use serde::Deserialize;
use std::time::Duration;
use tradironi_core::domain::{CorporateAction, CorporateActionType, RawBar, Symbol};

pub struct AlpacaProvider {
    client: Client,
    data_base: String,
    key: String,
    secret: String,
}

impl AlpacaProvider {
    pub fn new(key: String, secret: String) -> Result<Self, ProviderError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| ProviderError::Http(e.to_string()))?;
        Ok(Self {
            client,
            data_base: "https://data.alpaca.markets".to_string(),
            key,
            secret,
        })
    }

    fn get<T: for<'de> Deserialize<'de>>(&self, url: &str) -> Result<T, ProviderError> {
        let resp = self
            .client
            .get(url)
            .header("APCA-API-KEY-ID", &self.key)
            .header("APCA-API-SECRET-KEY", &self.secret)
            .send()
            .map_err(|e| ProviderError::Http(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .map_err(|e| ProviderError::Http(e.to_string()))?;
        if status.as_u16() == 429 {
            return Err(ProviderError::RateLimited(text));
        }
        if !status.is_success() {
            return Err(ProviderError::Http(format!("status {status}: {text}")));
        }
        serde_json::from_str(&text).map_err(|e| ProviderError::Unexpected(format!("{e}: {text}")))
    }
}

#[derive(Debug, Deserialize)]
struct BarsResponse {
    bars: Option<Vec<ApiBar>>,
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiBar {
    t: String,
    o: Decimal,
    h: Decimal,
    l: Decimal,
    c: Decimal,
    v: Decimal,
}

#[derive(Debug, Deserialize)]
struct ActionsResponse {
    corporate_actions: Option<ApiActions>,
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiActions {
    #[serde(default)]
    cash_dividends: Vec<ApiDividend>,
    #[serde(default)]
    forward_splits: Vec<ApiSplit>,
    #[serde(default)]
    reverse_splits: Vec<ApiSplit>,
}

#[derive(Debug, Deserialize)]
struct ApiDividend {
    ex_date: String,
    pay_date: Option<String>,
    rate: Decimal,
}

#[derive(Debug, Deserialize)]
struct ApiSplit {
    ex_date: String,
    new_rate: Decimal,
    old_rate: Decimal,
}

fn parse_date(s: &str) -> Result<NaiveDate, ProviderError> {
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Ok(d);
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Ok(dt.with_timezone(&Utc).date_naive());
    }
    Err(ProviderError::Unexpected(format!("invalid date: {s}")))
}

impl MarketDataProvider for AlpacaProvider {
    fn name(&self) -> &str {
        "alpaca"
    }

    fn fetch_daily_bars(
        &self,
        symbol: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<RawBar>, ProviderError> {
        let mut out = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let mut url = format!("{}/v2/stocks/{}/bars?timeframe=1Day&start={}&end={}&limit=10000&adjustment=raw&feed=iex&sort=asc",
                self.data_base, symbol, start, end);
            if let Some(tok) = &page {
                url.push_str("&page_token=");
                url.push_str(tok);
            }
            let resp: BarsResponse = self.get(&url)?;
            if let Some(bars) = resp.bars {
                for b in bars {
                    let date = parse_date(&b.t)?;
                    tradironi_core::calendar::validate_trading_day(date)
                        .map_err(ProviderError::Unexpected)?;
                    let session_close_utc = date.and_hms_opt(21, 0, 0).unwrap().and_utc();
                    out.push(RawBar {
                        symbol: Symbol::new(symbol),
                        date,
                        session_close_utc,
                        open: b.o,
                        high: b.h,
                        low: b.l,
                        close: b.c,
                        volume: b.v,
                        currency: "USD".to_string(),
                        provider: "alpaca".to_string(),
                        provider_symbol: symbol.to_uppercase(),
                    });
                }
            }
            page = resp.next_page_token;
            if page.is_none() {
                break;
            }
        }
        if out.is_empty() {
            return Err(ProviderError::MissingData(format!(
                "no bars for {symbol} {start}..{end}"
            )));
        }
        out.sort_by_key(|b| b.date);
        Ok(out)
    }

    fn fetch_corporate_actions(
        &self,
        symbol: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<CorporateAction>, ProviderError> {
        let mut out = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let mut url = format!("{}/v1/corporate-actions?symbols={}&types=cash_dividend,forward_split,reverse_split&start={}&end={}&limit=1000",
                self.data_base, symbol, start, end);
            if let Some(tok) = &page {
                url.push_str("&page_token=");
                url.push_str(tok);
            }
            let resp: ActionsResponse = self.get(&url)?;
            if let Some(actions) = resp.corporate_actions {
                for d in actions.cash_dividends {
                    out.push(CorporateAction {
                        symbol: Symbol::new(symbol),
                        action_type: CorporateActionType::CashDividend,
                        ex_date: parse_date(&d.ex_date)?,
                        pay_date: d.pay_date.as_deref().map(parse_date).transpose()?,
                        split_ratio: None,
                        cash_dividend: Some(d.rate),
                        provider: "alpaca".into(),
                        raw: None,
                    });
                }
                for s in actions
                    .forward_splits
                    .iter()
                    .chain(actions.reverse_splits.iter())
                {
                    if s.old_rate == Decimal::ZERO {
                        return Err(ProviderError::Unexpected("split old_rate is zero".into()));
                    }
                    out.push(CorporateAction {
                        symbol: Symbol::new(symbol),
                        action_type: CorporateActionType::Split,
                        ex_date: parse_date(&s.ex_date)?,
                        pay_date: None,
                        split_ratio: Some(s.new_rate / s.old_rate),
                        cash_dividend: None,
                        provider: "alpaca".into(),
                        raw: Some(format!("{}:{}", s.new_rate, s.old_rate)),
                    });
                }
            }
            page = resp.next_page_token;
            if page.is_none() {
                break;
            }
        }
        Ok(out)
    }
}
