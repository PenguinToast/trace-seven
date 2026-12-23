//! Standalone play and offline tools may connect only to the local machine.
//! A managed installation can also use its private PostgreSQL service. The
//! transport is still NoTls: never drop a request for TLS or send the login
//! to an unverified public destination.
use super::{Config, Host, IpAddr, SslMode, local};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    Local,
    Managed,
}

impl Scope {
    pub(crate) fn runtime(public: bool) -> Self {
        if public { Self::Managed } else { Self::Local }
    }
}

pub(crate) struct Endpoint {
    config: Config,
    lookup: Option<(String, u16)>,
}

fn private(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_private(),
        IpAddr::V6(ip) => ip.is_unique_local(),
    }
}

fn service_name(host: &str) -> bool {
    let name = host.strip_suffix('.').unwrap_or(host);
    name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}

// Validate the entire answer before accepting any address. Pair every
// host with a literal hostaddr so tokio-postgres never looks up the name
// again, including when it tries the next address in a dual-stack result.
fn pin(config: &mut Config, addresses: &[IpAddr]) -> bool {
    let [Host::Tcp(name)] = config.get_hosts() else {
        return false;
    };
    if !config.get_hostaddrs().is_empty()
        || addresses.is_empty()
        || !addresses.iter().copied().all(private)
    {
        return false;
    }
    let name = name.clone();
    for &ip in addresses {
        if config.get_hostaddrs().contains(&ip) {
            continue;
        }
        if !config.get_hostaddrs().is_empty() {
            config.host(&name);
        }
        config.hostaddr(ip);
    }
    true
}

impl Endpoint {
    pub(crate) fn new(mut config: Config, scope: Scope) -> Option<Self> {
        if config.get_ssl_mode() != SslMode::Disable || !config.get_hostaddrs().is_empty() {
            return None;
        }
        let [port] = config.get_ports() else {
            return None;
        };
        let lookup = match config.get_hosts() {
            [Host::Tcp(name)]
                if scope == Scope::Managed
                    && !name.eq_ignore_ascii_case("localhost")
                    && !name.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()) =>
            {
                if let Ok(ip) = name.parse::<IpAddr>() {
                    if !pin(&mut config, &[ip]) {
                        return None;
                    }
                    None
                } else {
                    if !service_name(name) {
                        return None;
                    }
                    Some((name.to_owned(), *port))
                }
            }
            _ => {
                config = local(config)?;
                None
            }
        };
        Some(Self { config, lookup })
    }

    /// A temporary resolver failure may retry within the existing startup
    /// deadline. Do not retry a mixed or out-of-policy address set.
    pub(crate) async fn resolve(&mut self) -> Result<Option<&Config>, &'static str> {
        if let Some((name, port)) = &self.lookup {
            let Ok(answers) = tokio::net::lookup_host((name.as_str(), *port)).await else {
                return Ok(None);
            };
            let ips: Vec<_> = answers.map(|a| a.ip()).collect();
            if !pin(&mut self.config, &ips) {
                return Err("Expected only private PostgreSQL service addresses.");
            }
            self.lookup = None;
        }
        Ok(Some(&self.config))
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn address(url: &str) -> Config {
        parse(url).unwrap()
    }

    #[test]
    fn private_service_is_exclusive_to_the_managed_runtime_and_owner() {
        for url in [
            "postgresql://game@game-db/game",
            "postgresql://player@postgres.trace7.svc.cluster.local:5432/game",
            "postgresql://player@10.42.1.10/game",
            "postgresql://player@[fd12::2]/game",
        ] {
            assert!(Endpoint::new(address(url), Scope::runtime(false)).is_none());
            assert!(Endpoint::new(address(url), Scope::runtime(true)).is_some());
        }
        for url in [
            "postgresql://game@192.0.2.1/game",
            "postgresql://game@localhost/game?host=169.254.169.254",
            "postgresql://game@[::ffff:192.0.2.1]/game",
            "postgresql://game@[2001:db8::2]/game",
            "postgresql://game@0.0.0.0/game",
        ] {
            assert!(Endpoint::new(address(url), Scope::Managed).is_none());
        }
        let mut tls = address("postgresql://game@game-db/game");
        tls.ssl_mode(SslMode::Require);
        assert!(Endpoint::new(tls, Scope::Managed).is_none());
    }

    #[test]
    fn dual_stack_resolution_pins_every_endpoint_or_rejects_the_whole_answer() {
        let mut config = address("postgresql://player@game-db/game");
        let v4 = "172.20.0.7".parse().unwrap();
        let v6 = "fd12:3456::1".parse().unwrap();
        for bad in ["198.51.100.4", "127.0.0.1", "fe80::3", "169.254.0.1"] {
            assert!(!pin(&mut config, &[v4, bad.parse().unwrap(), v6]));
            assert!(config.get_hostaddrs().is_empty());
        }
        assert!(pin(&mut config, &[v4, v4, v6]));
        assert_eq!(config.get_hostaddrs(), &[v4, v6]);
        assert_eq!(config.get_hosts().len(), 2);
        assert_eq!(config.get_ports(), &[5432]);
    }
}
