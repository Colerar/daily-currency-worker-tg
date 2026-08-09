use frankenstein::{methods::SendMessageParams, types::LinkPreviewOptions, ParseMode};
use serde_json::Value;
use worker::{Fetch, Headers, Method, Request, RequestInit};

use crate::boc::{ExchangeRate, BOC_PRICE_URL};
use crate::error::{Error, Result};

pub(crate) fn format_exchange_rate(rate: &ExchangeRate) -> String {
    let code = currency_code(&rate.currency_name);
    let display_name = if code.is_empty() {
        rate.currency_name.clone()
    } else {
        format!("{} {code}", rate.currency_name)
    };

    format!(
        "<b>中国银行外汇牌价</b>\n\
         <a href=\"{BOC_PRICE_URL}\">{}</a> 现汇买入价：{} 现汇卖出价：{}",
        escape_html(&display_name),
        escape_html(display_rate(&rate.exchange_buying_rate)),
        escape_html(display_rate(&rate.exchange_selling_rate)),
    )
}

pub(crate) async fn send_message(token: &str, chat_id: &str, text: &str) -> Result<()> {
    let params = send_message_params(chat_id, text);
    let body =
        serde_json::to_string(&params).map_err(|source| Error::SerializeTelegram { source })?;

    let headers = Headers::new();
    headers
        .set("content-type", "application/json; charset=utf-8")
        .map_err(|error| Error::Worker {
            operation: "set Telegram request headers",
            message: error.to_string(),
        })?;

    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(body.into()));

    let url = format!("https://api.telegram.org/bot{token}/sendMessage");
    let request = Request::new_with_init(&url, &init).map_err(|error| Error::Worker {
        operation: "build the Telegram request",
        message: error.to_string(),
    })?;
    let mut response = Fetch::Request(request)
        .send()
        .await
        .map_err(|error| Error::Worker {
            operation: "send the Telegram request",
            message: error.to_string(),
        })?;

    let status = response.status_code();
    let response_body = response.text().await.map_err(|error| Error::Worker {
        operation: "read the Telegram response body",
        message: error.to_string(),
    })?;

    if !(200..300).contains(&status) {
        return Err(Error::TelegramHttp {
            status,
            body: truncate_for_error(&response_body),
        });
    }

    let accepted = serde_json::from_str::<Value>(&response_body)
        .ok()
        .and_then(|value| value.get("ok").and_then(Value::as_bool))
        .unwrap_or(false);
    if !accepted {
        return Err(Error::TelegramRejected {
            body: truncate_for_error(&response_body),
        });
    }

    Ok(())
}

fn send_message_params(chat_id: &str, text: &str) -> SendMessageParams {
    SendMessageParams::builder()
        .chat_id(chat_id.to_owned())
        .text(text)
        .parse_mode(ParseMode::Html)
        .link_preview_options(LinkPreviewOptions::DISABLED)
        .build()
}

fn display_rate(rate: &str) -> &str {
    if rate.is_empty() {
        "—"
    } else {
        rate
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn truncate_for_error(body: &str) -> String {
    body.chars().take(512).collect()
}

fn currency_code(currency: &str) -> &'static str {
    match currency {
        "阿联酋迪拉姆" => "AED",
        "澳大利亚元" => "AUD",
        "巴西里亚尔" | "巴西雷亚尔" => "BRL",
        "加拿大元" => "CAD",
        "瑞士法郎" => "CHF",
        "丹麦克朗" => "DKK",
        "欧元" => "EUR",
        "英镑" => "GBP",
        "港币" => "HKD",
        "印尼卢比" => "IDR",
        "印度卢比" => "INR",
        "日元" => "JPY",
        "韩国元" => "KRW",
        "澳门元" => "MOP",
        "林吉特" => "MYR",
        "挪威克朗" => "NOK",
        "新西兰元" => "NZD",
        "菲律宾比索" => "PHP",
        "卢布" => "RUB",
        "沙特里亚尔" => "SAR",
        "瑞典克朗" => "SEK",
        "新加坡元" => "SGD",
        "泰国铢" => "THB",
        "土耳其里拉" => "TRY",
        "新台币" => "TWD",
        "美元" => "USD",
        "南非兰特" => "ZAR",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_exchange_rate_for_telegram() {
        let message = format_exchange_rate(&ExchangeRate {
            currency_name: "美元".to_owned(),
            exchange_buying_rate: "673.72".to_owned(),
            cash_buying_rate: "673.72".to_owned(),
            exchange_selling_rate: "676.55".to_owned(),
            cash_selling_rate: "676.55".to_owned(),
            boc_conversion_rate: "679.04".to_owned(),
            published_date: "2026/08/10".to_owned(),
            published_time: "05:30:00".to_owned(),
        });

        assert_eq!(
            message,
            format!(
                "<b>中国银行外汇牌价</b>\n\
                 <a href=\"{BOC_PRICE_URL}\">美元 USD</a> 现汇买入价：673.72 现汇卖出价：676.55"
            )
        );
    }

    #[test]
    fn displays_missing_prices_as_an_em_dash() {
        assert_eq!(display_rate(""), "—");
    }

    #[test]
    fn escapes_dynamic_html_text() {
        assert_eq!(escape_html("A&B<C>"), "A&amp;B&lt;C&gt;");
    }

    #[test]
    fn enables_html_and_disables_link_previews() {
        let value = serde_json::to_value(send_message_params("@channel", "message"))
            .expect("Telegram parameters should serialize");

        assert_eq!(value["parse_mode"], "HTML");
        assert_eq!(value["link_preview_options"]["is_disabled"], true);
    }
}
