//! Trusted proxy and loopback admission shared by HTTP and WebSocket requests.
mod budget;
#[cfg(test)]
mod tests;

pub use budget::Budget;
use http::HeaderMap;
use std::collections::HashMap;
use std::env;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub struct Network {
    host: IpAddr,
    origins: Vec<String>,
    by_authority: HashMap<String, usize>,
}

/// The socket budgets use the exact address. Account and guest quotas use
/// the network key, which must also match buckets written by older replicas.
#[derive(Debug, PartialEq, Eq)]
pub struct Client {
    pub origin: String,
    pub address: String,
    pub network: String,
}

fn setting(key: &str, invalid: &'static str) -> Result<String, &'static str> {
    match env::var(key) {
        Ok(value) => Ok(value),
        Err(env::VarError::NotPresent) => Ok(String::new()),
        Err(env::VarError::NotUnicode(_)) => Err(invalid),
    }
}

impl Network {
    pub fn from_env() -> Result<Self, &'static str> {
        let config = Self::parse(
            &setting("HOST", "Invalid HOST")?,
            &setting("PUBLIC_ORIGIN", "Invalid PUBLIC_ORIGIN")?,
            &setting("PUBLIC_ORIGIN_ALIASES", "Invalid PUBLIC_ORIGIN_ALIASES")?,
        )?;
        #[cfg(unix)]
        if config.public() && rustix::process::geteuid().is_root() {
            return Err("Run the public game under a dedicated unprivileged account.");
        }
        Ok(config)
    }

    /// Parse an explicit origin policy without reading process state.
    /// Listener startup uses `from_env` to also check process privileges.
    pub fn parse(host: &str, primary: &str, aliases: &str) -> Result<Self, &'static str> {
        let host = match host {
            "" | "127.0.0.1" => IpAddr::V4(Ipv4Addr::LOCALHOST),
            "::1" => IpAddr::V6(Ipv6Addr::LOCALHOST),
            _ => {
                return Err(
                    "Bind HOST to loopback. For remote play configure PUBLIC_ORIGIN and a local HTTPS proxy.",
                );
            }
        };
        let mut origins = Vec::new();
        let mut by_authority = HashMap::new();
        if primary.is_empty() {
            if !aliases.is_empty() {
                return Err("PUBLIC_ORIGIN_ALIASES requires PUBLIC_ORIGIN");
            }
        } else {
            let aliases = aliases
                .split(',')
                .filter(|_| !aliases.is_empty())
                .map(str::trim);
            for origin in std::iter::once(primary).chain(aliases) {
                let authority = public_authority(origin)
                    .ok_or("Public origins must be exact HTTPS origins with no trailing slash")?;
                by_authority.insert(authority.to_owned(), origins.len());
                origins.push(origin.to_owned());
            }
        }
        Ok(Self {
            host,
            origins,
            by_authority,
        })
    }

    pub fn host(&self) -> IpAddr {
        self.host
    }

    pub fn public(&self) -> bool {
        !self.origins.is_empty()
    }

    /// Lobby links may use any admitted origin. Keep the canonical site
    /// first and preserve configured alias order, independent of the Host
    /// the current browser used to reach this server.
    pub fn public_origins(&self) -> &[String] {
        &self.origins
    }

    /// HTTP may omit Origin. Upgrades must separately require its presence.
    pub fn admit(&self, headers: &HeaderMap, remote: IpAddr, port: u16) -> Option<Client> {
        match remote.to_canonical() {
            IpAddr::V4(Ipv4Addr::LOCALHOST) | IpAddr::V6(Ipv6Addr::LOCALHOST) => {}
            _ => return None,
        }
        let authority = single(headers, "host")?;
        let origin = if self.public() {
            if single(headers, "x-forwarded-proto")? != "https" {
                return None;
            }
            self.origins[*self.by_authority.get(authority)?].clone()
        } else {
            if headers.keys().any(|name| {
                matches!(name.as_str(), "forwarded" | "x-real-ip")
                    || name.as_str().starts_with("x-forwarded-")
            }) {
                return None;
            }
            let name = if port == 80 {
                authority
            } else {
                authority.strip_suffix(&format!(":{port}"))?
            };
            if !matches!(name, "localhost" | "127.0.0.1" | "[::1]") {
                return None;
            }
            format!("http://{authority}")
        };
        if headers.contains_key("origin") && single(headers, "origin")? != origin {
            return None;
        }
        let (address, network) = if self.public() {
            proxy_keys(single(headers, "x-real-ip")?.parse().ok()?)
        } else {
            let ip = remote.to_string();
            (ip.clone(), ip)
        };
        Some(Client {
            origin,
            address,
            network,
        })
    }
}

fn single<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

// Config is already in canonical form. Never normalize the Host or Origin
// sent by a peer, even for different names on the same proxy.
fn public_authority(origin: &str) -> Option<&str> {
    let authority = origin.strip_prefix("https://")?;
    let host = match authority.split_once(':') {
        Some((host, text)) => {
            let port = text.parse::<u16>().ok()?;
            if port == 443 || port.to_string() != text {
                return None;
            }
            host
        }
        None => authority,
    };
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.'))
    {
        return None;
    }
    // URL parsers interpret a numeric final label as IPv4, including
    // shortened, octal and hex forms. Only canonical dotted decimal is safe.
    let last = host.strip_suffix('.').unwrap_or(host).rsplit('.').next()?;
    if (!last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()))
        || last
            .strip_prefix("0x")
            .is_some_and(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        host.parse::<Ipv4Addr>().ok()?;
    }
    Some(authority)
}

fn proxy_keys(ip: IpAddr) -> (String, String) {
    match ip {
        IpAddr::V4(ip) => {
            let address = ip.to_string();
            (address.clone(), address)
        }
        IpAddr::V6(ip) => {
            let [a, b, c, d, _, _, g, h] = ip.segments();
            if let Some(mapped) = ip.to_ipv4_mapped() {
                // URL.hostname formats mapped addresses as hex, but the
                // persistent limit must cover both forms of the IPv4 address.
                (format!("[::ffff:{g:x}:{h:x}]"), mapped.to_string())
            } else {
                (format!("[{ip}]"), format!("{a:x}:{b:x}:{c:x}:{d:x}::/64"))
            }
        }
    }
}
