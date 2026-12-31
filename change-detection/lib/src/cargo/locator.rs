//! Cargo source locators reduced to what a report may show.

use biscuit_file::url::Url;

/// Cargo's source-kind wrappers around a URL, kept in the sanitized text.
const WRAPPERS: [&str; 3] = ["git+", "registry+", "sparse+"];

/// `raw` without URL userinfo, query, or fragment. `None` when `raw` is not
/// a URL (scp-like Git spellings included), is a `file:` URL, or cannot
/// carry a host; the caller then omits the locator with a diagnostic and
/// never repeats `raw`.
pub(super) fn sanitize(raw: &str) -> Option<String> {
    let (wrapper, rest) = WRAPPERS
        .iter()
        .find_map(|wrapper| raw.strip_prefix(wrapper).map(|rest| (*wrapper, rest)))
        .unwrap_or(("", raw));
    let mut url = Url::parse(rest).ok()?;
    if url.scheme() == "file" || url.cannot_be_a_base() {
        return None;
    }
    url.set_username("").ok()?;
    url.set_password(None).ok()?;
    url.set_query(None);
    url.set_fragment(None);
    Some(format!("{wrapper}{url}"))
}

#[cfg(test)]
mod tests {
    use super::sanitize;

    #[test]
    fn cargo_locator_strips_userinfo_query_and_fragment() {
        assert_eq!(
            sanitize("https://user:tok@example.com/r.git?x=tok#tok").as_deref(),
            Some("https://example.com/r.git")
        );
        assert_eq!(
            sanitize("git+https://example.com/r?branch=main#abc").as_deref(),
            Some("git+https://example.com/r")
        );
        assert_eq!(
            sanitize("sparse+https://index.example.com/").as_deref(),
            Some("sparse+https://index.example.com/")
        );
        assert_eq!(
            sanitize("registry+https://github.com/rust-lang/crates.io-index").as_deref(),
            Some("registry+https://github.com/rust-lang/crates.io-index")
        );
    }

    #[test]
    fn cargo_locator_omits_file_and_unparseable_sources() {
        assert_eq!(sanitize("file:///home/me/registry"), None);
        assert_eq!(sanitize("git+file:///srv/repo"), None);
        assert_eq!(sanitize("git@example.com:org/repo.git"), None);
        assert_eq!(sanitize("not a url"), None);
        assert_eq!(sanitize("mailto:x@example.com"), None);
    }
}
