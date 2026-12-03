//! Links to the official trade site. A search made by Path of Building's generator (see
//! pob-engine's `trade_query`) travels in the address itself, the way PoB's own links do, so
//! nothing is sent to the trade site until the player opens the link.

use base64::Engine;
use std::io::Write;

const SEARCH: &str = "https://www.pathofexile.com/trade2/search/poe2";

/// The trade site address that opens `query` (the search as JSON text) in `league`:
/// the league name percent-encoded, then the query gzipped and base64-encoded with the URL-safe
/// alphabet (PoB's `TradeQueryRequests:buildUrl` and `TradeHelpers.B64GzipEncode`).
pub fn search_url(league: &str, query: &str) -> Result<String, String> {
    let league = league.trim();
    if league.is_empty() {
        return Err("Choose a league first.".into());
    }
    if !serde_json::from_str::<serde_json::Value>(query).is_ok_and(|q| q.is_object()) {
        return Err("That isn't a trade search.".into());
    }
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(query.as_bytes()).map_err(|e| e.to_string())?;
    let bytes = enc.finish().map_err(|e| e.to_string())?;
    let code = base64::engine::general_purpose::STANDARD.encode(bytes).replace('+', "-").replace('/', "_");
    let mut name = String::new();
    for b in league.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            name.push(b as char);
        } else {
            name.push_str(&format!("%{b:02X}"));
        }
    }
    Ok(format!("{SEARCH}/{name}/{code}"))
}

/// Is `url` a trade site search of the kind `search_url` makes? The desktop app opens only these.
pub fn is_search_url(url: &str) -> bool {
    url.strip_prefix(SEARCH).is_some_and(|rest| rest.len() > 1 && rest.starts_with('/') && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-._~%=".contains(&b)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn the_search_can_be_read_back_from_the_link() {
        let query = r#"{"stats":[{"type":"weight","filters":[{"id":"explicit.stat_3299347043","value":{"weight":1.5}}]}],"status":{"option":"securable"}}"#;
        let url = search_url(" Rise of the Abyssal ", query).unwrap();
        assert!(is_search_url(&url), "{url}");
        let rest = url.strip_prefix("https://www.pathofexile.com/trade2/search/poe2/Rise%20of%20the%20Abyssal/").expect(&url);
        let bytes = base64::engine::general_purpose::STANDARD.decode(rest.replace('-', "+").replace('_', "/")).unwrap();
        let mut text = String::new();
        flate2::read::GzDecoder::new(&bytes[..]).read_to_string(&mut text).unwrap();
        assert_eq!(text, query);
    }

    #[test]
    fn only_trade_searches_are_links() {
        assert!(search_url("", "{}").is_err());
        assert!(search_url("Standard", "[1]").is_err());
        assert!(search_url("Standard", "not json").is_err());
        assert!(!is_search_url("https://www.pathofexile.com/trade2/search/poe2"));
        assert!(!is_search_url("https://www.pathofexile.com.evil.example/trade2/search/poe2/x"));
        assert!(!is_search_url("https://www.pathofexile.com/trade2/search/poe2/x\" & calc"));
    }
}
