use anyhow::{Context, Result};
use chrono::Utc;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tradironi_catalog_store::{catalog, corporate_actions, manifest};
use tradironi_core::{config::load_dotenv, load_secrets, Config};
use tradironi_market_data::{alpaca::AlpacaProvider, provider::MarketDataProvider};

#[derive(Parser)]
#[command(name = "tradironi")]
struct Cli {
    #[arg(long, global = true, default_value = "config.toml")]
    config: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    ValidateConfig,
    Ingest,
    Actions,
    Backtest,
    Smoke,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let cli = Cli::parse();
    load_dotenv(".env");
    let cfg =
        Config::load(&cli.config).with_context(|| format!("loading {}", cli.config.display()))?;

    match cli.command {
        Command::ValidateConfig => {
            // secrets required for real runs, but validate-config also checks presence clearly
            let secrets = load_secrets();
            match secrets {
                Ok(_) => println!(
                    "config ok: provider={} symbols={} range={}..{} (secrets present)",
                    cfg.data.provider,
                    cfg.data.watchlist.len(),
                    cfg.data.start_date,
                    cfg.data.end_date
                ),
                Err(e) => {
                    println!(
                        "config ok (secrets missing: {e}) provider={} symbols={} range={}..{}",
                        cfg.data.provider,
                        cfg.data.watchlist.len(),
                        cfg.data.start_date,
                        cfg.data.end_date
                    );
                }
            }
        }
        Command::Ingest => {
            let secrets = load_secrets().context("loading secrets")?;
            let provider =
                AlpacaProvider::new(secrets.alpaca_api_key_id, secrets.alpaca_api_secret_key)?;
            let mut total = 0usize;
            for sym in &cfg.data.watchlist {
                let bars = provider
                    .fetch_daily_bars(sym, cfg.data.start_date, cfg.data.end_date)
                    .with_context(|| format!("fetching bars for {sym}"))?;
                total += catalog::write_bars(&cfg.storage.catalog_dir, &bars)?;
                println!("ingested {sym}: {} bars", bars.len());
            }
            let manifest = tradironi_core::domain::IngestManifest {
                provider: provider.name().to_string(),
                symbols: cfg.data.watchlist.clone(),
                start_date: cfg.data.start_date,
                end_date: cfg.data.end_date,
                fetched_at: Utc::now(),
                schema_version: 1,
                row_count: total,
            };
            let path = manifest::write_manifest(&cfg.storage.manifests_dir, &manifest)?;
            println!("manifest: {}", path.display());
        }
        Command::Actions => {
            let secrets = load_secrets().context("loading secrets")?;
            let provider =
                AlpacaProvider::new(secrets.alpaca_api_key_id, secrets.alpaca_api_secret_key)?;
            let mut all = Vec::new();
            for sym in &cfg.data.watchlist {
                let actions = provider
                    .fetch_corporate_actions(sym, cfg.data.start_date, cfg.data.end_date)
                    .with_context(|| format!("fetching actions for {sym}"))?;
                println!("actions {sym}: {}", actions.len());
                all.extend(actions);
            }
            let count = corporate_actions::write_actions(&cfg.storage.actions_path, &all)?;
            println!("corporate actions stored: {count} (total rows)");
        }
        Command::Backtest => {
            let manifest_path = manifest::latest_manifest(&cfg.storage.manifests_dir)?;
            let actions = corporate_actions::read_actions(&cfg.storage.actions_path)?;
            let mut bars_by_symbol = Vec::new();
            for sym in &cfg.data.watchlist {
                let bars = catalog::read_bars(&cfg.storage.catalog_dir, sym)?;
                if bars.is_empty() {
                    return Err(anyhow::anyhow!(
                        "no bars in catalog for {sym}; run ingest first"
                    ));
                }
                bars_by_symbol.push((sym.clone(), bars));
            }
            tracing::info!(symbols = bars_by_symbol.len(), "running backtest");
            let report = tradironi_backtest::engine::run_buy_and_hold(
                tradironi_backtest::engine::BacktestInput {
                    config_path: &cli.config.display().to_string(),
                    manifest_path: manifest_path.map(|p| p.display().to_string()),
                    symbols: &cfg.data.watchlist,
                    start_date: cfg.data.start_date,
                    end_date: cfg.data.end_date,
                    initial_cash: cfg.backtest.initial_cash,
                    slippage_bps: cfg.backtest.slippage_bps,
                    commission_bps: cfg.backtest.commission_bps,
                    bars_by_symbol: &bars_by_symbol,
                    actions: &actions,
                },
            )
            .map_err(anyhow::Error::msg)?;
            std::fs::create_dir_all(&cfg.storage.reports_dir)?;
            let out = cfg
                .storage
                .reports_dir
                .join(format!("{}.json", report.run_id));
            std::fs::write(&out, serde_json::to_vec_pretty(&report)?)?;
            println!("report: {}", out.display());
            println!(
                "total_return_pct={} max_drawdown_pct={} trades={}",
                report.total_return_pct, report.max_drawdown_pct, report.trade_count
            );
        }
        Command::Smoke => {
            println!("smoke: validate-config -> (requires network+secrets) ingest -> actions -> backtest");
            println!(
                "run: tradironi validate-config --config {}",
                cli.config.display()
            );
            println!("then: tradironi ingest --config {} && tradironi actions --config {} && tradironi backtest --config {}", cli.config.display(), cli.config.display(), cli.config.display());
        }
    }
    Ok(())
}
