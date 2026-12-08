use crate::domain::{CorporateAction, CorporateActionType, RawBar};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceSeriesKind {
    Raw,
    SplitAdjusted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesBar {
    pub kind: PriceSeriesKind,
    pub bar: RawBar,
}

#[derive(Debug, Error)]
pub enum AdjustmentError {
    #[error("cannot mix adjusted and raw series")]
    MixedSeries,
    #[error("invalid corporate action: {0}")]
    InvalidAction(String),
}

pub fn split_adjust_bars(
    mut bars: Vec<RawBar>,
    actions: &[CorporateAction],
) -> Result<Vec<RawBar>, AdjustmentError> {
    bars.sort_by_key(|b| b.date);
    let mut factors: BTreeMap<NaiveDate, Decimal> = BTreeMap::new();
    for action in actions {
        if action.action_type != CorporateActionType::Split {
            continue;
        }
        let ratio = action
            .split_ratio
            .ok_or_else(|| AdjustmentError::InvalidAction("split missing split_ratio".into()))?;
        if ratio <= Decimal::ZERO {
            return Err(AdjustmentError::InvalidAction(
                "split_ratio must be > 0".into(),
            ));
        }
        *factors.entry(action.ex_date).or_insert(Decimal::ONE) *= ratio;
    }

    let mut adjusted = Vec::with_capacity(bars.len());
    let mut cumulative = Decimal::ONE;
    // Walk from newest to oldest so past bars are adjusted for future splits.
    let mut rev = bars.clone();
    rev.sort_by(|a, b| b.date.cmp(&a.date));
    let mut out_rev = Vec::with_capacity(rev.len());
    for bar in rev {
        let factor = factors.get(&bar.date).copied().unwrap_or(Decimal::ONE);
        // factor applies to bars before ex_date; when we are at ex_date going backwards,
        // future bars already consumed it, so multiply cumulative for prior bars.
        let adjusted_bar = RawBar {
            open: bar.open / cumulative,
            high: bar.high / cumulative,
            low: bar.low / cumulative,
            close: bar.close / cumulative,
            volume: bar.volume * cumulative,
            ..bar.clone()
        };
        out_rev.push(adjusted_bar);
        cumulative *= factor;
    }
    out_rev.reverse();
    adjusted.extend(out_rev);
    Ok(adjusted)
}

pub fn ensure_same_series(
    lhs: PriceSeriesKind,
    rhs: PriceSeriesKind,
) -> Result<(), AdjustmentError> {
    if lhs != rhs {
        return Err(AdjustmentError::MixedSeries);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DividendCashEvent {
    pub symbol: String,
    pub booking_date: NaiveDate,
    pub amount_per_share: Decimal,
}

pub fn dividend_cash_events(
    actions: &[CorporateAction],
) -> Result<Vec<DividendCashEvent>, AdjustmentError> {
    let mut out = Vec::new();
    for action in actions {
        if action.action_type != CorporateActionType::CashDividend {
            continue;
        }
        let amount = action
            .cash_dividend
            .ok_or_else(|| AdjustmentError::InvalidAction("cash dividend missing amount".into()))?;
        if amount < Decimal::ZERO {
            return Err(AdjustmentError::InvalidAction(
                "cash dividend must be >= 0".into(),
            ));
        }
        let booking_date = action.pay_date.unwrap_or(action.ex_date);
        out.push(DividendCashEvent {
            symbol: action.symbol.ticker.clone(),
            booking_date,
            amount_per_share: amount,
        });
    }
    out.sort_by(|a, b| {
        a.booking_date
            .cmp(&b.booking_date)
            .then(a.symbol.cmp(&b.symbol))
    });
    Ok(out)
}
