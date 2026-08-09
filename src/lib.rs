mod auth;
mod boc;
mod error;
mod telegram;

use serde_json::json;
use worker::{event, Context, Env, Method, Request, Response, ScheduleContext, ScheduledEvent};

use crate::error::{Error, Result};

const DEFAULT_CURRENCY: &str = "美元";
const BOT_TOKEN_BINDING: &str = "TELEGRAM_BOT_TOKEN";
const CHAT_ID_BINDING: &str = "TELEGRAM_CHAT_ID";
const MANUAL_RUN_TOKEN_BINDING: &str = "MANUAL_RUN_TOKEN";

#[event(fetch)]
async fn fetch(request: Request, env: Env, _context: Context) -> worker::Result<Response> {
    match route(request.method(), &request.path()) {
        Route::Health => Response::ok("daily-currency-worker-tg is running"),
        Route::ManualRun => manual_run(&request, &env).await,
        Route::MethodNotAllowed => Response::builder()
            .with_status(405)
            .with_header("allow", "POST")?
            .with_header("cache-control", "no-store")?
            .from_json(&json!({
                "ok": false,
                "error": "method_not_allowed",
            })),
        Route::NotFound => Response::builder()
            .with_status(404)
            .with_header("cache-control", "no-store")?
            .from_json(&json!({
                "ok": false,
                "error": "not_found",
            })),
    }
}

#[event(scheduled)]
async fn scheduled(_event: ScheduledEvent, env: Env, _context: ScheduleContext) {
    if let Err(error) = publish_exchange_rate(&env).await {
        worker::console_error!("scheduled currency update failed: {error}");
        panic!("scheduled currency update failed: {error}");
    }
}

async fn publish_exchange_rate(env: &Env) -> Result<()> {
    let bot_token = required_secret(env, BOT_TOKEN_BINDING)?;
    let chat_id = required_secret(env, CHAT_ID_BINDING)?;
    let currency = env
        .var("CURRENCY_NAME")
        .map(|value| value.to_string())
        .unwrap_or_else(|_| DEFAULT_CURRENCY.to_owned());

    let rate = boc::fetch_exchange_rate(&currency).await?;
    let message = telegram::format_exchange_rate(&rate);
    telegram::send_message(&bot_token, &chat_id, &message).await
}

async fn manual_run(request: &Request, env: &Env) -> worker::Result<Response> {
    let expected_token = match required_secret(env, MANUAL_RUN_TOKEN_BINDING) {
        Ok(token) => token,
        Err(error) => {
            worker::console_error!("manual currency update is not configured: {error}");
            return Response::builder()
                .with_status(500)
                .with_header("cache-control", "no-store")?
                .from_json(&json!({
                    "ok": false,
                    "error": "manual_run_not_configured",
                }));
        }
    };

    match auth::is_authorized(request, &expected_token).await {
        Ok(true) => {}
        Ok(false) => {
            return Response::builder()
                .with_status(401)
                .with_header("www-authenticate", "Bearer")?
                .with_header("cache-control", "no-store")?
                .from_json(&json!({
                    "ok": false,
                    "error": "unauthorized",
                }));
        }
        Err(error) => {
            worker::console_error!("manual currency update authorization failed: {error}");
            return Response::builder()
                .with_status(500)
                .with_header("cache-control", "no-store")?
                .from_json(&json!({
                    "ok": false,
                    "error": "authorization_failed",
                }));
        }
    }

    match publish_exchange_rate(env).await {
        Ok(()) => Response::builder()
            .with_header("cache-control", "no-store")?
            .from_json(&json!({ "ok": true })),
        Err(error) => {
            worker::console_error!("manual currency update failed: {error}");
            Response::builder()
                .with_status(502)
                .with_header("cache-control", "no-store")?
                .from_json(&json!({
                    "ok": false,
                    "error": "currency_update_failed",
                }))
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Route {
    Health,
    ManualRun,
    MethodNotAllowed,
    NotFound,
}

fn route(method: Method, path: &str) -> Route {
    match (method, path) {
        (Method::Get | Method::Head, "/") => Route::Health,
        (Method::Post, "/run") => Route::ManualRun,
        (_, "/run") => Route::MethodNotAllowed,
        _ => Route::NotFound,
    }
}

fn required_secret(env: &Env, name: &'static str) -> Result<String> {
    env.secret(name)
        .map(|secret| secret.to_string())
        .map_err(|error| Error::Binding {
            name,
            message: error.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::{route, Route};
    use worker::Method;

    #[test]
    fn routes_health_and_manual_requests() {
        assert_eq!(route(Method::Get, "/"), Route::Health);
        assert_eq!(route(Method::Head, "/"), Route::Health);
        assert_eq!(route(Method::Post, "/run"), Route::ManualRun);
    }

    #[test]
    fn rejects_other_manual_methods_and_unknown_paths() {
        assert_eq!(route(Method::Get, "/run"), Route::MethodNotAllowed);
        assert_eq!(route(Method::Post, "/unknown"), Route::NotFound);
    }
}
