//! URL 正規化(LI-003.F3):去重鍵的計算規則。
//!
//! 規則:trim、scheme 與 host 小寫、移除預設埠(http:80/https:443)、
//! 移除路徑尾斜線;query 保留(路徑尾斜線在 query 之前亦移除)。
//! 非 http(s) 或畸形字串原樣(trim 後)返回 — 防禦性,入庫路徑不會產
//! 生此類值,但不讓髒資料中斷正規化。

/// 正規化 URL 為去重鍵(規則見模組文件)。
pub fn normalize_url(url: &str) -> String {
    let trimmed = url.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return trimmed.to_string();
    };
    let scheme = scheme.to_ascii_lowercase();

    // authority 到第一個 '/'、'?' 或 '#' 為止。
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(auth_end);

    // 剝 userinfo(防禦性:電台 URL 極少見,但不可誤當 host 一部分)。
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);

    // host[:port] 拆分;IPv6 以 [ ] 包裹。
    let (host, port): (String, Option<String>) = if let Some(inner) = host_port.strip_prefix('[') {
        match inner.find(']') {
            Some(close) => {
                let h = format!("{}]", &inner[..close + 1]).to_ascii_lowercase();
                let rest = &inner[close + 1..];
                let p = rest.strip_prefix(':').filter(|s| !s.is_empty()).map(str::to_string);
                (h, p)
            }
            None => (host_port.to_ascii_lowercase(), None),
        }
    } else {
        match host_port.rsplit_once(':') {
            Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
                (h.to_ascii_lowercase(), Some(p.to_string()))
            }
            _ => (host_port.to_ascii_lowercase(), None),
        }
    };

    let mut out = format!("{scheme}://{host}");
    let default_port = (scheme == "http" && port.as_deref() == Some("80"))
        || (scheme == "https" && port.as_deref() == Some("443"));
    if let Some(p) = &port {
        if !default_port {
            out.push(':');
            out.push_str(p);
        }
    }

    // 路徑尾斜線移除(query/fragment 之前);query 原樣保留。
    let split = tail.find(['?', '#']).unwrap_or(tail.len());
    let (path, query_frag) = tail.split_at(split);
    out.push_str(path.trim_end_matches('/'));
    out.push_str(query_frag);
    out
}

// spec: LI-003.F3(正規化規則)
#[cfg(test)]
mod tests {
    use super::normalize_url;

    #[test]
    fn normalize_trim_and_lowercase_scheme_host() {
        // 只小寫 scheme 與 host;路徑大小寫保留(見 path_case_preserved)。
        assert_eq!(normalize_url("  HTTPS://WWW.Example.COM/Stream  "), "https://www.example.com/Stream");
    }

    #[test]
    fn normalize_default_port_removed() {
        assert_eq!(normalize_url("http://x.com:80/a"), "http://x.com/a");
        assert_eq!(normalize_url("https://x.com:443/a"), "https://x.com/a");
        // 非該 scheme 的預設埠:保留(80 for https / 443 for http 非預設)
        assert_eq!(normalize_url("https://x.com:80/a"), "https://x.com:80/a");
    }

    #[test]
    fn normalize_non_default_port_kept() {
        assert_eq!(normalize_url("http://x.com:8000/a"), "http://x.com:8000/a");
        assert_eq!(normalize_url("https://icecast.walmradio.com:8443/x"), "https://icecast.walmradio.com:8443/x");
    }

    #[test]
    fn normalize_trailing_slash_removed() {
        assert_eq!(normalize_url("https://x.com/a/"), "https://x.com/a");
        assert_eq!(normalize_url("https://x.com/"), "https://x.com");
        assert_eq!(normalize_url("https://x.com"), "https://x.com");
        // query 前的尾斜線亦移除
        assert_eq!(normalize_url("https://x.com/a/?b=1"), "https://x.com/a?b=1");
    }

    #[test]
    fn normalize_query_and_path_case_preserved() {
        // query 保留(query 異 = 不同鍵,F4 近重複偵測據此)
        assert_eq!(normalize_url("https://x.com/a?b=1&C=2"), "https://x.com/a?b=1&C=2");
        // 路徑大寫保留(host/scheme 才小寫)
        assert_eq!(normalize_url("https://x.com/Path/To.Stream"), "https://x.com/Path/To.Stream");
    }

    #[test]
    fn normalize_malformed_passthrough() {
        assert_eq!(normalize_url("not a url"), "not a url");
        assert_eq!(normalize_url(""), "");
        assert_eq!(normalize_url("  "), "");
    }
}
