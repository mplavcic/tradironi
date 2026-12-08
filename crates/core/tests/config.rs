use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn tmp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("tradironi-{name}-{nanos}"))
}

fn write(path: &PathBuf, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn base_config() -> String {
    r#"
[data]
provider = "alpaca"
watchlist = ["SPY", "QQQ", "AAPL", "MSFT", "NVDA", "AMZN", "GOOGL", "META", "TSLA", "JPM"]
start_date = "2024-01-01"
end_date = "2024-01-31"

[storage]
data_dir = "data"
catalog_dir = "data/catalog"
actions_path = "data/corporate_actions.parquet"
manifests_dir = "data/manifests"
reports_dir = "data/reports"

[backtest]
initial_cash = "100000"
commission_bps = "0"
slippage_bps = "5"
fill_timing = "next_open"
"#
    .to_string()
}

#[test]
fn loads_valid_config_with_defaults() {
    let dir = tmp_dir("cfg-valid");
    let path = dir.join("config.toml");
    write(&path, &base_config());

    let cfg = tradironi_core::Config::load(&path).unwrap();

    assert_eq!(cfg.data.provider, "alpaca");
    assert_eq!(
        cfg.data.watchlist,
        tradironi_core::config::Config::default_watchlist()
    );
    assert_eq!(cfg.backtest.slippage_bps.to_string(), "5");
}

#[test]
fn rejects_missing_watchlist() {
    let dir = tmp_dir("cfg-empty");
    let path = dir.join("config.toml");
    write(
        &path,
        &base_config().replace(
            "watchlist = [\"SPY\", \"QQQ\", \"AAPL\", \"MSFT\", \"NVDA\", \"AMZN\", \"GOOGL\", \"META\", \"TSLA\", \"JPM\"]",
            "watchlist = []",
        ),
    );

    let err = tradironi_core::Config::load(&path).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("watchlist"), "{msg}");
}

#[test]
fn rejects_invalid_date_range() {
    let dir = tmp_dir("cfg-dates");
    let path = dir.join("config.toml");
    write(
        &path,
        &base_config().replace("end_date = \"2024-01-31\"", "end_date = \"2023-12-31\""),
    );

    let err = tradironi_core::Config::load(&path).unwrap_err();
    assert!(err.to_string().contains("end_date"), "{}", err);
}

#[test]
fn loads_secrets_from_dotenv_and_allows_env_override() {
    let _guard = env_lock().lock().unwrap();
    std::env::remove_var("ALPACA_API_KEY_ID");
    std::env::remove_var("ALPACA_API_SECRET_KEY");

    let dir = tmp_dir("dotenv");
    let env_path = dir.join(".env");
    write(
        &env_path,
        "ALPACA_API_KEY_ID=from_file\nALPACA_API_SECRET_KEY=secret_file\n",
    );

    tradironi_core::load_dotenv(&env_path);
    let secrets = tradironi_core::load_secrets().unwrap();
    assert_eq!(secrets.alpaca_api_key_id, "from_file");
    assert_eq!(secrets.alpaca_api_secret_key, "secret_file");

    std::env::set_var("ALPACA_API_KEY_ID", "from_env");
    let secrets = tradironi_core::load_secrets().unwrap();
    assert_eq!(secrets.alpaca_api_key_id, "from_env");

    std::env::remove_var("ALPACA_API_KEY_ID");
    std::env::remove_var("ALPACA_API_SECRET_KEY");
}

#[test]
fn missing_secret_fails_clearly() {
    let _guard = env_lock().lock().unwrap();
    std::env::remove_var("ALPACA_API_KEY_ID");
    std::env::remove_var("ALPACA_API_SECRET_KEY");

    let err = tradironi_core::load_secrets().unwrap_err();
    assert!(err.to_string().contains("ALPACA_API_KEY_ID"), "{}", err);
}
