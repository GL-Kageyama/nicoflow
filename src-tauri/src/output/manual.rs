pub fn url(overlay_url: &str) -> String {
    overlay_url.to_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn manual_output_returns_the_overlay_url_unchanged() {
        let url = "http://127.0.0.1:8787/overlay?token=test";
        assert_eq!(super::url(url), url);
    }
}
