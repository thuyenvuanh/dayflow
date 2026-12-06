//! Helpers that keep secrets out of logs and error messages.

use url::Url;

/// Returns the URL as a string without `user:password@`, query and fragment.
///
/// Host and path are kept because they are what makes a log line useful.
pub fn redact_url(url: &Url) -> String {
    let mut clean = url.clone();
    // These setters only fail for cannot-be-a-base URLs, which have no userinfo anyway.
    let _ = clean.set_username("");
    let _ = clean.set_password(None);
    clean.set_query(None);
    clean.set_fragment(None);
    clean.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_userinfo_query_and_fragment() {
        let url =
            Url::parse("https://alice:hunter2@cal.example.com:8443/alice/?token=abc#frag").unwrap();
        let out = redact_url(&url);
        assert_eq!(out, "https://cal.example.com:8443/alice/");
        assert!(!out.contains("hunter2") && !out.contains("alice:"));
    }

    #[test]
    fn plain_url_is_unchanged() {
        let url = Url::parse("https://cal.example.com/alice/work/").unwrap();
        assert_eq!(redact_url(&url), "https://cal.example.com/alice/work/");
    }
}
