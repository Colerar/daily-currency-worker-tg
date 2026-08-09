use worker::js_sys::{self, Promise, Reflect, Uint8Array};
use worker::wasm_bindgen::{prelude::wasm_bindgen, JsCast, JsValue};
use worker::wasm_bindgen_futures::JsFuture;
use worker::Request;

use crate::error::{Error, Result};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(extends = js_sys::Object)]
    type Crypto;

    #[wasm_bindgen(method, getter)]
    fn subtle(this: &Crypto) -> SubtleCrypto;

    #[wasm_bindgen(extends = js_sys::Object)]
    type SubtleCrypto;

    #[wasm_bindgen(catch, method, js_name = digest)]
    fn digest(
        this: &SubtleCrypto,
        algorithm: &str,
        data: &Uint8Array,
    ) -> std::result::Result<Promise, JsValue>;

    #[wasm_bindgen(method, js_name = timingSafeEqual)]
    fn timing_safe_equal(this: &SubtleCrypto, left: &Uint8Array, right: &Uint8Array) -> bool;
}

pub(crate) async fn is_authorized(request: &Request, expected_token: &str) -> Result<bool> {
    let authorization = request
        .headers()
        .get("authorization")
        .map_err(|error| Error::Worker {
            operation: "read the manual-run authorization header",
            message: error.to_string(),
        })?;

    let Some(provided_token) = bearer_token(authorization.as_deref()) else {
        return Ok(false);
    };

    secure_token_eq(provided_token, expected_token).await
}

fn bearer_token(authorization: Option<&str>) -> Option<&str> {
    let (scheme, token) = authorization?.split_once(' ')?;

    if !scheme.eq_ignore_ascii_case("bearer")
        || token.is_empty()
        || token.chars().any(char::is_whitespace)
    {
        return None;
    }

    Some(token)
}

async fn secure_token_eq(provided: &str, expected: &str) -> Result<bool> {
    let crypto =
        Reflect::get(&js_sys::global(), &JsValue::from_str("crypto")).map_err(|error| {
            Error::Worker {
                operation: "access the Web Crypto API",
                message: js_error_message(error),
            }
        })?;
    let crypto = crypto.dyn_into::<Crypto>().map_err(|error| Error::Worker {
        operation: "access the Web Crypto API",
        message: js_error_message(error),
    })?;
    let subtle = crypto.subtle();

    let provided_hash = sha256(&subtle, provided).await?;
    let expected_hash = sha256(&subtle, expected).await?;

    Ok(subtle.timing_safe_equal(&provided_hash, &expected_hash))
}

async fn sha256(subtle: &SubtleCrypto, value: &str) -> Result<Uint8Array> {
    let bytes = Uint8Array::from(value.as_bytes());
    let promise = subtle
        .digest("SHA-256", &bytes)
        .map_err(|error| Error::Worker {
            operation: "hash a manual-run authorization token",
            message: js_error_message(error),
        })?;
    let digest = JsFuture::from(promise)
        .await
        .map_err(|error| Error::Worker {
            operation: "hash a manual-run authorization token",
            message: js_error_message(error),
        })?;

    Ok(Uint8Array::new(&digest))
}

fn js_error_message(error: JsValue) -> String {
    error
        .as_string()
        .unwrap_or_else(|| "JavaScript operation failed".to_owned())
}

#[cfg(test)]
mod tests {
    use super::bearer_token;

    #[test]
    fn extracts_a_bearer_token() {
        assert_eq!(
            bearer_token(Some("Bearer secret-token")),
            Some("secret-token")
        );
        assert_eq!(
            bearer_token(Some("bearer secret-token")),
            Some("secret-token")
        );
    }

    #[test]
    fn rejects_malformed_authorization_headers() {
        assert_eq!(bearer_token(None), None);
        assert_eq!(bearer_token(Some("secret-token")), None);
        assert_eq!(bearer_token(Some("Basic secret-token")), None);
        assert_eq!(bearer_token(Some("Bearer")), None);
        assert_eq!(bearer_token(Some("Bearer ")), None);
        assert_eq!(bearer_token(Some("Bearer two tokens")), None);
    }
}
