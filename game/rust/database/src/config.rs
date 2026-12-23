pub(super) mod endpoint;

use std::env;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;
use tokio_postgres::Config;
use tokio_postgres::config::{Host, SslMode, TargetSessionAttrs};

pub fn settings() -> Option<Config> {
    // Leave TLS and non-standard DSNs to the application's configured driver.
    // In particular, never silently change an encrypted connection to plaintext.
    if env::var_os("PGSSLNEGOTIATION").is_some()
        || env::var_os("PGSSLMODE").is_some_and(|s| s != "disable")
    {
        return None;
    }
    let mut config = parse(&env::var("DATABASE_URL").ok()?)?;
    // node-postgres uses PGPORT for an unspecified port. tokio-postgres
    // fills in 5432 even when the environment selected another endpoint.
    if config.get_ports() == [5432] && env::var_os("PGPORT").is_some_and(|s| s != "5432") {
        return None;
    }
    if config.get_password().is_none()
        && let Ok(password) = env::var("PGPASSWORD")
    {
        config.password(password);
    }
    if config.get_options().is_none()
        && let Ok(options) = env::var("PGOPTIONS")
    {
        config.options(options);
    }
    Some(config)
}

/// The standalone native server uses NoTls. Check the effective endpoint
/// after applying the URL's socket override. Pin localhost to literal
/// addresses so name resolution cannot redirect this session off-device.
pub(super) fn local(mut config: Config) -> Option<Config> {
    if !config.get_hostaddrs().is_empty() {
        return None;
    }
    match config.get_hosts() {
        #[cfg(unix)]
        [Host::Unix(path)] if path.is_absolute() => {}
        [Host::Tcp(host)] if host.eq_ignore_ascii_case("localhost") => {
            config
                .host("localhost")
                .hostaddr(Ipv4Addr::LOCALHOST.into())
                .hostaddr(Ipv6Addr::LOCALHOST.into());
        }
        [Host::Tcp(host)] => {
            let ip = host.parse::<IpAddr>().ok()?;
            if !ip.is_loopback() {
                return None;
            }
            config.hostaddr(ip);
        }
        _ => return None,
    }
    Some(config)
}

fn parse(url: &str) -> Option<Config> {
    let (base, params) = url.split_once('?').unwrap_or((url, ""));
    if !(base.starts_with("postgresql://") || base.starts_with("postgres://"))
        || url.contains('#')
        || base.contains(',')
    {
        return None;
    }
    for param in params.split('&') {
        if !(param.is_empty()
            || param.starts_with("host=")
            || param.starts_with("options=")
            || param.starts_with("application_name=")
            || param == "sslmode=disable")
        {
            return None;
        }
    }

    // node-postgres treats ?host=/private/socket as a replacement for
    // localhost. tokio-postgres appends it as a failover target. Copy only
    // the effective endpoint, preserving the URL's port and schema options.
    let parsed: Config = format!("{base}?{}", params.replace('+', "%20"))
        .parse()
        .ok()?;
    let mut config = Config::new();
    config
        .user(parsed.get_user()?)
        .dbname(parsed.get_dbname()?)
        .port(*parsed.get_ports().first()?)
        .application_name("trace7-reader")
        .ssl_mode(SslMode::Disable)
        .target_session_attrs(TargetSessionAttrs::ReadWrite)
        .connect_timeout(Duration::from_secs(3));
    match parsed.get_hosts().last()? {
        Host::Tcp(host) if !host.is_empty() => config.host(host),
        #[cfg(unix)]
        Host::Unix(path) => config.host_path(path),
        _ => return None,
    };
    if let Some(password) = parsed.get_password() {
        config.password(password);
    }
    if let Some(options) = parsed.get_options() {
        config.options(options);
    }
    Some(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn private_socket_replaces_tcp_even_when_the_url_says_localhost() {
        let config = parse("postgresql://player@localhost:55431/game?host=%2Ftmp%2Ft7&options=-csearch_path%3Dtest").unwrap();
        assert_eq!(config.get_hosts(), &[Host::Unix("/tmp/t7".into())]);
        assert_eq!(config.get_ports(), &[55431]);
        assert_eq!(config.get_options(), Some("-csearch_path=test"));
        assert!(local(config).is_some());
    }

    #[test]
    fn native_connections_pin_loopback_and_reject_remote_overrides() {
        let address = |host: &str| parse(&format!("postgresql://player@{host}/game")).unwrap();
        let config = local(address("localhost:5432")).unwrap();
        assert_eq!(
            config.get_hostaddrs(),
            &[
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                IpAddr::V6(Ipv6Addr::LOCALHOST)
            ]
        );
        assert_eq!(config.get_hosts().len(), config.get_hostaddrs().len());
        for host in ["127.0.0.1", "[::1]"] {
            assert!(local(address(host)).is_some());
        }
        for host in [
            "db.example",
            "localhost.example",
            "192.0.2.5",
            "[2001:db8::1]",
        ] {
            // The hybrid driver still accepts its existing endpoint.
            assert!(local(address(host)).is_none());
        }
        let remote = parse("postgresql://player@localhost/game?host=192.0.2.5").unwrap();
        assert!(local(remote).is_none());
    }

    #[test]
    fn unsupported_options_cannot_redirect_or_weaken_the_database_connection() {
        for option in [
            "sslmode=prefer",
            "sslmode=require",
            "ssl=true",
            "sslcert=file",
            "hostaddr=127.0.0.2",
            "user=another",
        ] {
            assert!(parse(&format!("postgresql://player@db/game?{option}")).is_none());
        }
    }
}
