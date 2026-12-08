use std::time::Duration;

#[cfg(feature = "fetch")]
use reqwest::StatusCode;

#[derive(Debug, thiserror::Error)]
pub enum MarketError {
    #[cfg(feature = "fetch")]
    #[error("{server} answered {status}{}", json_detail(body))]
    Http {
        server: String,
        status: StatusCode,
        body: String,
    },
    #[error("Rate limited, next request in {} s", .0.as_secs())]
    RateLimited(Duration),
    #[error("Unauthorized")]
    Unauthorized,
    #[error(transparent)]
    Decode(#[from] serde_json::Error),
    #[cfg(feature = "fetch")]
    #[error("{}", transport_failure(.0))]
    Transport(#[from] reqwest::Error),
    #[cfg(feature = "fetch")]
    #[error("Websocket: {0}")]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),
    #[error("Login response without a JWT authorization header")]
    MissingJwt,
}

#[cfg(feature = "fetch")]
impl MarketError {
    pub fn brief(&self) -> String {
        match self {
            Self::Http { body, .. } => format!(
                "{self}, {} {}",
                body.len(),
                if body.len() == 1 { "byte" } else { "bytes" }
            ),
            error => error.to_string(),
        }
    }
}

/// Catch non-json proxy rejections (i.E. cloudflare challenges)
#[cfg(feature = "fetch")]
fn json_detail(body: &str) -> String {
    if serde_json::from_str::<serde_json::Value>(body).is_ok() {
        format!(": {body}")
    } else {
        String::new()
    }
}

#[cfg(feature = "fetch")]
fn transport_failure(error: &reqwest::Error) -> String {
    let mut cause: &dyn std::error::Error = error;
    while let Some(inner) = cause.source() {
        cause = inner;
    }

    match error.url() {
        Some(url) => format!("Request to {} failed: {cause}", url.authority()),
        None => format!("Request failed: {cause}"),
    }
}

pub type Result<T> = std::result::Result<T, MarketError>;

#[cfg(feature = "fetch")]
const ORDER_REJECTIONS: [(&str, &str); 5] = [
    (
        "app.order.error.exceededOrderLimitSameItem",
        "An order for this item already exists",
    ),
    (
        "app.order.error.exceededOrderLimitSamePrice",
        "An order for this item already exists",
    ),
    (
        "app.order.error.exceededOrderLimit",
        "The account has reached its order limit",
    ),
    ("app.form.field_required", "A required field was left empty"),
    ("app.form.invalid", "A value in the order was rejected"),
];

#[cfg(feature = "fetch")]
pub fn order_rejection(error: &MarketError) -> Option<&'static str> {
    let MarketError::Http { body, .. } = error else {
        return None;
    };
    ORDER_REJECTIONS
        .iter()
        .find(|(code, _)| body.contains(code))
        .map(|(_, cause)| *cause)
}

#[cfg(all(test, feature = "fetch"))]
mod tests {
    use super::*;

    fn answered(status: StatusCode, body: &str) -> MarketError {
        MarketError::Http {
            server: "api.warframe.market".to_owned(),
            status,
            body: body.to_owned(),
        }
    }

    #[test]
    fn order_rejection_reads_the_error_code() {
        let rejected = |body: &str| answered(StatusCode::BAD_REQUEST, body);
        assert_eq!(
            order_rejection(&rejected(
                r#"{"error":{"itemId":["app.order.error.exceededOrderLimitSameItem"]}}"#
            )),
            Some("An order for this item already exists")
        );
        assert_eq!(
            order_rejection(&rejected(
                r#"{"error":"app.order.error.exceededOrderLimit"}"#
            )),
            Some("The account has reached its order limit")
        );
        assert_eq!(
            order_rejection(&rejected(r#"{"error":"app.errors.banned"}"#)),
            None
        );
        assert_eq!(order_rejection(&MarketError::Unauthorized), None);
    }

    #[test]
    fn http_error_shows_only_a_json_body() {
        let page = answered(
            StatusCode::FORBIDDEN,
            "<!DOCTYPE html><html>Just a moment</html>",
        );
        assert_eq!(
            page.to_string(),
            "api.warframe.market answered 403 Forbidden"
        );
        assert_eq!(
            page.brief(),
            "api.warframe.market answered 403 Forbidden, 41 bytes"
        );

        let banned = answered(StatusCode::BAD_REQUEST, r#"{"error":"app.errors.banned"}"#);
        assert_eq!(
            banned.to_string(),
            r#"api.warframe.market answered 400 Bad Request: {"error":"app.errors.banned"}"#
        );
    }

    #[test]
    fn brief_error() {
        assert_eq!(
            answered(StatusCode::BAD_GATEWAY, "?").brief(),
            "api.warframe.market answered 502 Bad Gateway, 1 byte"
        );
        assert_eq!(
            answered(StatusCode::BAD_GATEWAY, "").brief(),
            "api.warframe.market answered 502 Bad Gateway, 0 bytes"
        );
        assert_eq!(MarketError::Unauthorized.brief(), "Unauthorized");
        assert_eq!(
            MarketError::RateLimited(Duration::from_secs(30)).brief(),
            "Rate limited, next request in 30 s"
        );
    }
}
