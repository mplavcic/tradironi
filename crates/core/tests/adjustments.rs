use chrono::NaiveDate;
use rust_decimal::Decimal;
use tradironi_core::adjustments::{
    dividend_cash_events, ensure_same_series, split_adjust_bars, PriceSeriesKind,
};
use tradironi_core::domain::{CorporateAction, CorporateActionType, RawBar, Symbol};

fn d(s: &str) -> Decimal {
    s.parse().unwrap()
}
fn date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn bar(day: &str, close: &str) -> RawBar {
    RawBar {
        symbol: Symbol::new("AAPL"),
        date: date(day),
        session_close_utc: date(day).and_hms_opt(21,0,0).unwrap().and_utc(),
        open: d(close),
        high: d(close),
        low: d(close),
        close: d(close),
        volume: d("100"),
        currency: "USD".into(),
        provider: "alpaca".into(),
        provider_symbol: "AAPL".into(),
    }
}

#[test]
fn split_adjusts_prices_before_ex_date() {
    let bars = vec![bar("2024-01-01", "100"), bar("2024-01-02", "50")];
    let actions = vec![CorporateAction {
        symbol: Symbol::new("AAPL"),
        action_type: CorporateActionType::Split,
        ex_date: date("2024-01-02"),
        pay_date: None,
        split_ratio: Some(d("2")),
        cash_dividend: None,
        provider: "alpaca".into(),
        raw: None,
    }];

    let adjusted = split_adjust_bars(bars, &actions).unwrap();

    assert_eq!(adjusted[0].close, d("50")); // pre-split adjusted down
    assert_eq!(adjusted[0].volume, d("200"));
    assert_eq!(adjusted[1].close, d("50")); // ex-date onward unchanged by future split
}

#[test]
fn dividend_books_on_pay_date_when_available_else_ex_date() {
    let actions = vec![
        CorporateAction {
            symbol: Symbol::new("AAPL"),
            action_type: CorporateActionType::CashDividend,
            ex_date: date("2024-01-10"),
            pay_date: Some(date("2024-01-20")),
            split_ratio: None,
            cash_dividend: Some(d("0.24")),
            provider: "alpaca".into(),
            raw: None,
        },
        CorporateAction {
            symbol: Symbol::new("MSFT"),
            action_type: CorporateActionType::CashDividend,
            ex_date: date("2024-02-01"),
            pay_date: None,
            split_ratio: None,
            cash_dividend: Some(d("0.75")),
            provider: "alpaca".into(),
            raw: None,
        },
    ];

    let events = dividend_cash_events(&actions).unwrap();

    assert_eq!(events[0].symbol, "AAPL");
    assert_eq!(events[0].booking_date, date("2024-01-20"));
    assert_eq!(events[1].symbol, "MSFT");
    assert_eq!(events[1].booking_date, date("2024-02-01"));
}

#[test]
fn prevents_mixing_adjusted_and_raw_series() {
    let err = ensure_same_series(PriceSeriesKind::Raw, PriceSeriesKind::SplitAdjusted).unwrap_err();
    assert!(err.to_string().contains("mix"));
}
