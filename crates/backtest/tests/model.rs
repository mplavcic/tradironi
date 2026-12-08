use chrono::NaiveDate;
use rust_decimal::Decimal;
use tradironi_backtest::model::{apply_slippage, fill_at_next_open};

fn d(s: &str) -> Decimal {
    s.parse().unwrap()
}
fn date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn fills_at_next_open_not_same_day() {
    let bars = vec![
        (date("2024-01-01"), d("100")),
        (date("2024-01-02"), d("110")),
        (date("2024-01-03"), d("120")),
    ];

    let fill = fill_at_next_open(date("2024-01-01"), &bars, d("10"), d("5")).unwrap();

    assert_eq!(fill.signal_date, date("2024-01-01"));
    assert_eq!(fill.fill_date, date("2024-01-02"));
    assert_eq!(fill.price, d("110.055")); // 110 * 1.0005
}

#[test]
fn slippage_applies_bps_to_buy_and_sell() {
    assert_eq!(apply_slippage(d("100"), d("5"), true), d("100.05"));
    assert_eq!(
        apply_slippage(d("100"), d("5"), false),
        Decimal::from(10000u32) / Decimal::from(10005u32) * d("100")
    );
}
