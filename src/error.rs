use snafu::Snafu;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub(crate)))]
pub(crate) enum Error {
    #[snafu(display("missing Worker binding `{name}`: {message}"))]
    Binding { name: &'static str, message: String },

    #[snafu(display("failed to {operation}: {message}"))]
    Worker {
        operation: &'static str,
        message: String,
    },

    #[snafu(display("Bank of China returned HTTP {status}"))]
    BocHttp { status: u16 },

    #[snafu(display("invalid HTML selector `{selector}`: {message}"))]
    Selector {
        selector: &'static str,
        message: String,
    },

    #[snafu(display("currency `{currency}` was not found in the Bank of China price table"))]
    CurrencyNotFound { currency: String },

    #[snafu(display("failed to serialize Telegram request: {source}"))]
    SerializeTelegram { source: serde_json::Error },

    #[snafu(display("Telegram returned HTTP {status}: {body}"))]
    TelegramHttp { status: u16, body: String },

    #[snafu(display("Telegram returned an unsuccessful response: {body}"))]
    TelegramRejected { body: String },
}

pub(crate) type Result<T, E = Error> = std::result::Result<T, E>;
