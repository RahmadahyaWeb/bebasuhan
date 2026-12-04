use serde::{Deserialize, Serialize};

/// Subdomains a shop can never claim (PRD D1).
pub const RESERVED_SLUGS: &[&str] = &["app", "admin", "www", "api", "t", "r"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteKind {
    Landing,
    App,
    Admin,
    Shop,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Site {
    Landing,
    App,
    Admin,
    Shop { slug: String },
    None,
}

impl Site {
    pub fn kind(&self) -> Option<SiteKind> {
        match self {
            Self::Landing => Some(SiteKind::Landing),
            Self::App => Some(SiteKind::App),
            Self::Admin => Some(SiteKind::Admin),
            Self::Shop { .. } => Some(SiteKind::Shop),
            Self::None => None,
        }
    }

    pub fn shop_slug(&self) -> Option<&str> {
        match self {
            Self::Shop { slug } => Some(slug.as_str()),
            _ => None,
        }
    }
}

pub fn is_valid_slug(slug: &str) -> bool {
    let bytes = slug.as_bytes();
    if bytes.is_empty() || bytes.len() > 40 {
        return false;
    }

    let first_ok = bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit();
    let last_ok = bytes[bytes.len() - 1].is_ascii_lowercase() || bytes[bytes.len() - 1].is_ascii_digit();

    first_ok
        && last_ok
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

pub fn site_from_host(host: Option<&str>, root_domain: &str, dev_localhost_is_app: bool) -> Site {
    let hostname = host
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    if hostname.is_empty() {
        return Site::None;
    }

    if dev_localhost_is_app && hostname == "localhost" {
        return Site::App;
    }

    let Some(sub) = subdomain_of(&hostname, &root_domain.to_ascii_lowercase()) else {
        return Site::None;
    };

    match sub {
        None | Some("www") => Site::Landing,
        Some("app") => Site::App,
        Some("admin") => Site::Admin,
        Some(slug) => {
            if RESERVED_SLUGS.contains(&slug) || !is_valid_slug(slug) {
                Site::None
            } else {
                Site::Shop { slug: slug.to_owned() }
            }
        }
    }
}

/// Returns `Some(None)` for a bare root host, `Some(Some(sub))` for a valid subdomain,
/// or `None` when the hostname doesn't belong to `root_domain`, `localhost`, or `*.nip.io`.
fn subdomain_of<'a>(hostname: &'a str, root_domain: &str) -> Option<Option<&'a str>> {
    if hostname == root_domain || hostname == "localhost" {
        return Some(None);
    }

    if let Some(prefix) = hostname.strip_suffix(".localhost") {
        return (!prefix.is_empty()).then_some(Some(prefix));
    }

    if let Some(sub) = hostname
        .strip_suffix(root_domain)
        .and_then(|rest| rest.strip_suffix('.'))
    {
        return (!sub.is_empty()).then_some(Some(sub));
    }

    nip_io_subdomain(hostname)
}

/// Supports both `192-168-1-5.nip.io` / `soklenn.192-168-1-5.nip.io`
/// and `127.0.0.1.nip.io` / `soklenn.127.0.0.1.nip.io`.
fn nip_io_subdomain(hostname: &str) -> Option<Option<&str>> {
    let base = hostname.strip_suffix(".nip.io")?;
    if base.is_empty() {
        return None;
    }

    // Try dashed IPv4 tail: e.g. "soklenn.192-168-1-5" or "192-168-1-5"
    if let Some((prefix, ip_part)) = base.rsplit_once('.') {
        if is_ipv4_with_sep(ip_part, '-') {
            return (!prefix.is_empty()).then_some(Some(prefix));
        }
    } else if is_ipv4_with_sep(base, '-') {
        return Some(None);
    }

    // Try dotted IPv4 tail: the last 4 dot-separated segments are octets
    let parts: Vec<&str> = base.split('.').collect();
    if parts.len() >= 4 {
        let tail = &parts[parts.len() - 4..];
        if tail.iter().all(|p| is_octet(p)) {
            if parts.len() == 4 {
                return Some(None);
            }
            let prefix_len = base.len() - tail.iter().map(|p| p.len() + 1).sum::<usize>();
            let prefix = &base[..prefix_len];
            return (!prefix.is_empty()).then_some(Some(prefix));
        }
    }

    None
}

fn is_ipv4_with_sep(s: &str, sep: char) -> bool {
    let mut count = 0;
    for part in s.split(sep) {
        if !is_octet(part) {
            return false;
        }
        count += 1;
    }
    count == 4
}

fn is_octet(part: &str) -> bool {
    !part.is_empty() && part.len() <= 3 && part.parse::<u8>().is_ok()
}

fn split_origin(origin: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = origin.split_once("://")?;
    let authority = rest.split('/').next()?;
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, p),
        None => (authority, ""),
    };
    if host.is_empty() {
        return None;
    }
    Some((scheme, host, port))
}

/// Derive the base host family (`localhost`, `192-168-1-5.nip.io`, or `janjiyan.web.id`)
/// from the current request's origin so cross-subdomain links work in local dev and prod.
fn origin_with_subdomain(request_origin: &str, root_domain: &str, sub: Option<&str>) -> String {
    let Some((scheme, raw_host, port)) = split_origin(request_origin) else {
        return match sub {
            Some(s) => format!("https://{s}.{root_domain}"),
            None => format!("https://{root_domain}"),
        };
    };

    let host = raw_host.to_ascii_lowercase();
    let base = if host == "localhost" || host.ends_with(".localhost") {
        "localhost".to_owned()
    } else if host.ends_with(".nip.io") {
        match nip_io_subdomain(&host) {
            Some(Some(existing)) => host.strip_prefix(&format!("{existing}.")).unwrap_or(&host).to_owned(),
            _ => host,
        }
    } else {
        root_domain.to_ascii_lowercase()
    };

    let target_host = match sub {
        Some(s) => format!("{s}.{base}"),
        None => base,
    };

    if port.is_empty() {
        format!("{scheme}://{target_host}")
    } else {
        format!("{scheme}://{target_host}:{port}")
    }
}

pub fn landing_origin(request_origin: &str, root_domain: &str) -> String {
    let Some((_, raw_host, _)) = split_origin(request_origin) else {
        return format!("https://{root_domain}");
    };
    let host = raw_host.to_ascii_lowercase();
    let sub = (host == "localhost" || host.ends_with(".localhost")).then_some("www");
    origin_with_subdomain(request_origin, root_domain, sub)
}

pub fn app_origin(request_origin: &str, root_domain: &str) -> String {
    let Some((_, raw_host, _)) = split_origin(request_origin) else {
        return format!("https://app.{root_domain}");
    };
    let host = raw_host.to_ascii_lowercase();
    if host == "localhost" {
        return request_origin.trim_end_matches('/').to_owned();
    }
    origin_with_subdomain(request_origin, root_domain, Some("app"))
}

pub fn admin_origin(request_origin: &str, root_domain: &str) -> String {
    origin_with_subdomain(request_origin, root_domain, Some("admin"))
}

pub fn shop_origin(request_origin: &str, root_domain: &str, slug: &str) -> String {
    origin_with_subdomain(request_origin, root_domain, Some(slug))
}
