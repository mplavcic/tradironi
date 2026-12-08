use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillTiming {
    NextOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signal {
    pub date: NaiveDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fill {
    pub signal_date: NaiveDate,
    pub fill_date: NaiveDate,
    pub price: Decimal,
    pub quantity: Decimal,
}

#[derive(Debug, Error)]
pub enum BacktestError {
    #[error("no next open available for signal on {0}")]
    NoNextOpen(NaiveDate),
    #[error("invalid quantity")]
    InvalidQuantity,
}

pub fn apply_slippage(price: Decimal, slippage_bps: Decimal, is_buy: bool) -> Decimal {
    let factor = Decimal::ONE + (slippage_bps / Decimal::from(10_000u32));
    if is_buy {
        price * factor
    } else {
        price / factor
    }
}

pub fn fill_at_next_open(
    signal_date: NaiveDate,
    bars: &[(NaiveDate, Decimal)],
    quantity: Decimal,
    slippage_bps: Decimal,
) -> Result<Fill, BacktestError> {
    if quantity <= Decimal::ZERO {
        return Err(BacktestError::InvalidQuantity);
    }
    let next = bars
        .iter()
        .find(|(d, _)| *d > signal_date)
        .ok_or(BacktestError::NoNextOpen(signal_date))?;
    let price = apply_slippage(next.1, slippage_bps, true);
    Ok(Fill {
        signal_date,
        fill_date: next.0,
        price,
        quantity,
    })
}
