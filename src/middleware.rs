use axum::{
    body::Body,
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::Response,
};

pub async fn require_api_key(req: Request<Body>, next: Next) -> Result<Response, StatusCode> {
    let expected = std::env::var("API_KEY").unwrap_or_default();

    let header_key = req
        .headers()
        .get("x-api-key")
        .and_then(|v| v.to_str().ok());

    let query_key = req
        .uri()
        .query()
        .and_then(|q| {
            q.split('&')
                .find(|p| p.starts_with("api_key="))
                .and_then(|p| p.split('=').nth(1))
        });

    let bearer_key = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.starts_with("Bearer "))
        .map(|v| &v[7..]);

    let key = header_key.or(query_key).or(bearer_key);

    match key {
        Some(k) if k == expected => Ok(next.run(req).await),
        _ => Err(StatusCode::UNAUTHORIZED),
    }
}
