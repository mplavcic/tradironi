use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tradironi_catalog_store::{catalog, corporate_actions, manifest};
use tradironi_core::domain::{CorporateAction, CorporateActionType, IngestManifest, RawBar, Symbol};

fn d(s: &str) -> Decimal { s.parse().unwrap() }
fn date(s: &str) -> NaiveDate { NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap() }
fn tmp(name: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("tradironi-{name}-{nanos}"))
}

fn bar(day: &str, close: &str) -> RawBar {
    let dt = date(day).and_hms_opt(21,0,0).unwrap().and_utc();
    RawBar { symbol: Symbol::new("AAPL"), date: date(day), session_close_utc: dt, open: d(close), high: d(close), low: d(close), close: d(close), volume: d("100"), currency: "USD".into(), provider: "alpaca".into(), provider_symbol: "AAPL".into() }
}

#[test]
fn bar_write_is_idempotent_by_symbol_date() {
    let dir = tmp("bars");
    catalog::write_bars(&dir, &[bar("2024-01-01", "100"), bar("2024-01-02", "101")]).unwrap();
    catalog::write_bars(&dir, &[bar("2024-01-02", "999"), bar("2024-01-03", "102")]).unwrap();
    let bars = catalog::read_bars(&dir, "AAPL").unwrap();
    assert_eq!(bars.len(), 3);
    assert_eq!(bars[1].close, d("999")); // updated
}

#[test]
fn manifest_roundtrip() {
    let dir = tmp("manifest");
    let m = IngestManifest { provider: "alpaca".into(), symbols: vec!["AAPL".into()], start_date: date("2024-01-01"), end_date: date("2024-01-31"), fetched_at: Utc::now(), schema_version: 1, row_count: 2 };
    let path = manifest::write_manifest(&dir, &m).unwrap();
    let read = manifest::read_manifest(&path).unwrap();
    assert_eq!(read.provider, "alpaca");
    assert_eq!(read.row_count, 2);
}

#[test]
fn actions_dedupe_on_write() {
    let path = tmp("actions").join("actions.json");
    let action = CorporateAction { symbol: Symbol::new("AAPL"), action_type: CorporateActionType::CashDividend, ex_date: date("2024-01-10"), pay_date: Some(date("2024-01-20")), split_ratio: None, cash_dividend: Some(d("0.24")), provider: "alpaca".into(), raw: None };
    corporate_actions::write_actions(&path, &[action.clone()]).unwrap();
    corporate_actions::write_actions(&path, &[action]).unwrap();
    let read = corporate_actions::read_actions(&path).unwrap();
    assert_eq!(read.len(), 1);
}
