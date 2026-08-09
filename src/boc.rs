use scraper::{Html, Selector};
use worker::{Fetch, Url};

use crate::error::{Error, Result};

pub(crate) const BOC_PRICE_URL: &str = "https://www.boc.cn/sourcedb/whpj/";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ExchangeRate {
    pub(crate) currency_name: String,
    pub(crate) cash_buying_rate: String,
    pub(crate) cash_selling_rate: String,
    pub(crate) exchange_buying_rate: String,
    pub(crate) exchange_selling_rate: String,
    pub(crate) boc_conversion_rate: String,
    pub(crate) published_date: String,
    pub(crate) published_time: String,
}

pub(crate) async fn fetch_exchange_rate(currency: &str) -> Result<ExchangeRate> {
    let url = BOC_PRICE_URL
        .parse::<Url>()
        .map_err(|error| Error::Worker {
            operation: "parse the Bank of China URL",
            message: error.to_string(),
        })?;

    let mut response = Fetch::Url(url)
        .send()
        .await
        .map_err(|error| Error::Worker {
            operation: "fetch the Bank of China price table",
            message: error.to_string(),
        })?;

    let status = response.status_code();
    if !(200..300).contains(&status) {
        return Err(Error::BocHttp { status });
    }

    let html = response.text().await.map_err(|error| Error::Worker {
        operation: "read the Bank of China response body",
        message: error.to_string(),
    })?;

    parse_exchange_rate(&html, currency)
}

pub(crate) fn parse_exchange_rate(html: &str, currency: &str) -> Result<ExchangeRate> {
    const ROW_SELECTOR: &str = "div.publish table tbody tr";
    const CELL_SELECTOR: &str = "td";

    let document = Html::parse_document(html);
    let row_selector = Selector::parse(ROW_SELECTOR).map_err(|error| Error::Selector {
        selector: ROW_SELECTOR,
        message: error.to_string(),
    })?;
    let cell_selector = Selector::parse(CELL_SELECTOR).map_err(|error| Error::Selector {
        selector: CELL_SELECTOR,
        message: error.to_string(),
    })?;

    for row in document.select(&row_selector) {
        let cells = row
            .select(&cell_selector)
            .map(|cell| cell.text().collect::<String>().trim().to_owned())
            .collect::<Vec<_>>();

        if cells.len() < 8 || cells[0] != currency {
            continue;
        }

        return Ok(ExchangeRate {
            currency_name: cells[0].clone(),
            exchange_buying_rate: cells[1].clone(),
            cash_buying_rate: cells[2].clone(),
            exchange_selling_rate: cells[3].clone(),
            cash_selling_rate: cells[4].clone(),
            boc_conversion_rate: cells[5].clone(),
            published_date: cells[6].clone(),
            published_time: cells[7].clone(),
        });
    }

    Err(Error::CurrencyNotFound {
        currency: currency.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/boc_whpj.html");

    #[test]
    fn parses_usd_row_from_boc_table() {
        let rate = parse_exchange_rate(FIXTURE, "美元").expect("fixture should contain USD");

        assert_eq!(
            rate,
            ExchangeRate {
                currency_name: "美元".to_owned(),
                exchange_buying_rate: "673.72".to_owned(),
                cash_buying_rate: "673.72".to_owned(),
                exchange_selling_rate: "676.55".to_owned(),
                cash_selling_rate: "676.55".to_owned(),
                boc_conversion_rate: "679.04".to_owned(),
                published_date: "2026/08/10".to_owned(),
                published_time: "05:30:00".to_owned(),
            }
        );
    }

    #[test]
    fn reports_a_missing_currency() {
        let error = parse_exchange_rate(FIXTURE, "不存在币种")
            .expect_err("unknown currency should be rejected");

        assert!(error.to_string().contains("不存在币种"));
    }
}
