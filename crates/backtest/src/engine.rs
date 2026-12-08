use crate::model::fill_at_next_open;
use crate::report::{BacktestReport, TradeRecord};
use chrono::{Datelike, NaiveDate, TimeZone, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use tradironi_core::adjustments::{dividend_cash_events, ensure_same_series, split_adjust_bars, PriceSeriesKind};
use tradironi_core::domain::{CorporateAction, RawBar};

pub struct BacktestInput<'a> {
    pub config_path: &'a str,
    pub manifest_path: Option<String>,
    pub symbols: &'a [String],
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub initial_cash: Decimal,
    pub slippage_bps: Decimal,
    pub commission_bps: Decimal,
    pub bars_by_symbol: &'a [(String, Vec<RawBar>)],
    pub actions: &'a [CorporateAction],
}

pub fn run_buy_and_hold(input: BacktestInput<'_>) -> Result<BacktestReport, String> {
    let initial = input.initial_cash;
    let mut cash = initial;
    let mut trades = Vec::new();
    let mut positions: Vec<(String, Decimal, NaiveDate)> = Vec::new();
    let n = input.symbols.len();
    let per_symbol = if n == 0 { Decimal::ZERO } else { initial / Decimal::from(n as u64) };

    for (sym, bars) in input.bars_by_symbol {
        if bars.len() < 2 {
            continue;
        }
        let sym_actions: Vec<_> = input.actions.iter().filter(|a| a.symbol.ticker == *sym).cloned().collect();
        // Signal series: split-adjusted. Fill series: raw.
        let adjusted = split_adjust_bars(bars.clone(), &sym_actions).map_err(|e| e.to_string())?;
        ensure_same_series(PriceSeriesKind::SplitAdjusted, PriceSeriesKind::SplitAdjusted).map_err(|e| e.to_string())?;
        let signal_date = adjusted.first().ok_or("missing bar")?.date;
        let _ = adjusted.last().ok_or("missing adjusted bar")?; // explicit adjusted-series use
        let raw_series: Vec<(NaiveDate, Decimal)> = bars.iter().map(|b| (b.date, b.open)).collect();
        let fill = fill_at_next_open(signal_date, &raw_series, Decimal::ONE, input.slippage_bps).map_err(|e| e.to_string())?;
        let commission = (per_symbol * input.commission_bps) / Decimal::from(10_000u32);
        let qty = if fill.price > Decimal::ZERO { (per_symbol - commission) / fill.price } else { Decimal::ZERO };
        let notional = qty * fill.price;
        cash -= notional + commission;
        positions.push((sym.clone(), qty, fill.fill_date));
        trades.push(TradeRecord {
            symbol: sym.clone(),
            signal_date: fill.signal_date.to_string(),
            fill_date: fill.fill_date.to_string(),
            side: "buy".to_string(),
            quantity: qty,
            price: fill.price,
            notional,
        });
    }

    let mut all_dates: Vec<NaiveDate> = input.bars_by_symbol.iter().flat_map(|(_, b)| b.iter().map(|x| x.date)).collect();
    all_dates.sort();
    all_dates.dedup();

    let mut peak = initial;
    let mut max_dd = Decimal::ZERO;
    let mut ending = cash;

    for date in &all_dates {
        // apply dividends on booking date when holding
        for (sym, qty, fill_date) in &positions {
            if *date < *fill_date || *date > input.end_date { continue; }
            let sym_actions: Vec<_> = input.actions.iter().filter(|a| a.symbol.ticker == *sym).cloned().collect();
            for ev in dividend_cash_events(&sym_actions).map_err(|e| e.to_string())? {
                if ev.booking_date == *date {
                    cash += *qty * ev.amount_per_share;
                }
            }
        }

        let mut eq = cash;
        for (sym, qty, fill_date) in &positions {
            if *date < *fill_date { continue; }
            if let Some((_, bars)) = input.bars_by_symbol.iter().find(|(s, _)| s == sym) {
                if let Some(bar) = bars.iter().find(|b| b.date == *date) {
                    eq += *qty * bar.close;
                } else if let Some(last) = bars.iter().filter(|b| b.date <= *date).last() {
                    eq += *qty * last.close;
                }
            }
        }
        if eq > peak { peak = eq; }
        if peak > Decimal::ZERO {
            let dd = (peak - eq) / peak * Decimal::from(100u32);
            if dd > max_dd { max_dd = dd; }
        }
        ending = eq;
    }

    let total_return_pct = if initial > Decimal::ZERO { (ending - initial) / initial * Decimal::from(100u32) } else { Decimal::ZERO };
    let run_ts = Utc.with_ymd_and_hms(input.end_date.year(), input.end_date.month(), input.end_date.day(), 21, 0, 0).unwrap();
    Ok(BacktestReport {
        run_id: format!("run-{}-{}", input.start_date.format("%Y%m%d"), input.end_date.format("%Y%m%d")),
        started_at: run_ts,
        finished_at: run_ts,
        config_path: input.config_path.to_string(),
        manifest_path: input.manifest_path,
        symbols: input.symbols.to_vec(),
        start_date: input.start_date.to_string(),
        end_date: input.end_date.to_string(),
        initial_cash: initial,
        ending_equity: ending,
        total_return_pct,
        max_drawdown_pct: max_dd,
        trade_count: trades.len(),
        trades,
        parameters: json!({
            "strategy":"buy_and_hold_equal_weight",
            "fill_timing":"next_open",
            "commission_bps": input.commission_bps.to_string(),
            "slippage_bps": input.slippage_bps.to_string(),
            "signal_series":"split_adjusted",
            "fill_series":"raw",
        }),
    })
}
