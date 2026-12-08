use chrono::{Datelike, NaiveDate, Weekday};

pub fn is_weekend(date: NaiveDate) -> bool {
    matches!(date.weekday(), Weekday::Sat | Weekday::Sun)
}

/// Minimal NYSE calendar guard: rejects weekends. (Holiday calendar can be extended.)
pub fn is_trading_day(date: NaiveDate) -> bool {
    !is_weekend(date)
}

pub fn validate_trading_day(date: NaiveDate) -> Result<(), String> {
    if !is_trading_day(date) {
        return Err(format!("{date} is not a NYSE trading day"));
    }
    Ok(())
}
