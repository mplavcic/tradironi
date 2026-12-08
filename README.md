# tradironi

Local-first Rust/Nautilus research & backtest platform (v1, prices-only).

## Smoke (config)

```bash
cp .env.example .env
# set ALPACA_API_KEY_ID / ALPACA_API_SECRET_KEY in .env
cargo run -p tradironi-cli -- validate-config --config config.toml
```

## Smoke (end-to-end, tiny range)

```bash
cargo run -p tradironi-cli -- ingest --config config.toml
cargo run -p tradironi-cli -- backtest --config config.toml
```

Report is written under `data/reports/`.
