use std::sync::Arc;

use axum::http::HeaderMap;

use crate::state::AppState;

pub fn token_matches(expected: &str, provided: Option<&str>) -> bool {
    let Some(provided) = provided else {
        return false;
    };
    let expected = expected.as_bytes();
    let provided = provided.as_bytes();
    let mut difference = expected.len() ^ provided.len();
    let maximum = expected.len().max(provided.len());
    for index in 0..maximum {
        let left = expected.get(index).copied().unwrap_or_default();
        let right = provided.get(index).copied().unwrap_or_default();
        difference |= usize::from(left ^ right);
    }
    difference == 0
}

pub fn authorize(state: &Arc<AppState>, token: Option<&str>) -> bool {
    token_matches(&state.token(), token)
}

pub fn origin_allowed(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get("origin").and_then(|value| value.to_str().ok()) else {
        return true;
    };
    origin == "tauri://localhost"
        || origin == "http://tauri.localhost"
        || origin.starts_with("http://127.0.0.1:")
        || origin.starts_with("http://localhost:")
}

pub fn preview_origin_allowed(state: &Arc<AppState>, headers: &HeaderMap) -> bool {
    headers
        .get("origin")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|origin| origin == format!("http://127.0.0.1:{}", state.port()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn token_comparison_rejects_missing_and_different_values() {
        assert!(token_matches("abc", Some("abc")));
        assert!(!token_matches("abc", Some("abd")));
        assert!(!token_matches("abc", Some("ab")));
        assert!(!token_matches("abc", None));
    }

    #[test]
    fn origin_allows_local_and_tauri_only() {
        let mut headers = HeaderMap::new();
        assert!(origin_allowed(&headers));
        headers.insert("origin", "http://127.0.0.1:8787".parse().expect("origin"));
        assert!(origin_allowed(&headers));
        headers.insert("origin", "https://evil.test".parse().expect("origin"));
        assert!(!origin_allowed(&headers));
    }

    #[test]
    fn preview_websocket_requires_the_exact_local_origin() {
        let state = AppState::new(Config::default(), 8787);
        let mut headers = HeaderMap::new();
        assert!(!preview_origin_allowed(&state, &headers));
        headers.insert("origin", "http://127.0.0.1:8787".parse().expect("origin"));
        assert!(preview_origin_allowed(&state, &headers));
        headers.insert("origin", "http://127.0.0.1:8788".parse().expect("origin"));
        assert!(!preview_origin_allowed(&state, &headers));
        headers.insert("origin", "https://evil.test".parse().expect("origin"));
        assert!(!preview_origin_allowed(&state, &headers));
    }
}
