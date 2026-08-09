# Daily Currency Worker

A Rust Cloudflare Worker that posts the Bank of China exchange rate to a Telegram channel every hour.

## Setup

Requirements: Rust, Node.js, a Cloudflare account, and a Telegram bot with permission to post in the target channel.

```sh
rustup target add wasm32-unknown-unknown
npm install
cp .dev.vars.example .dev.vars
```

Add your local credentials to `.dev.vars`:

```dotenv
TELEGRAM_BOT_TOKEN=your-bot-token
TELEGRAM_CHAT_ID=@your_channel
MANUAL_RUN_TOKEN=your-random-token
```

Run locally:

```sh
npm run dev
```

## Deploy

```sh
npx wrangler login
npx wrangler secret put TELEGRAM_BOT_TOKEN
npx wrangler secret put TELEGRAM_CHAT_ID
npx wrangler secret put MANUAL_RUN_TOKEN
npm run deploy
```

The Worker runs every hour. Change `CURRENCY_NAME` in `wrangler.toml` to use another currency.

## Manual Run

```sh
curl --request POST \
  --header "Authorization: Bearer <MANUAL_RUN_TOKEN>" \
  https://<your-worker-domain>/run
```

## Check

```sh
cargo fmt --all -- --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo check --target wasm32-unknown-unknown
```

# License

Licensed under

- [CC0 1.0 Universal](LICENSE-CC0)
- [MIT License](LICENSE-MIT)

at your option.
