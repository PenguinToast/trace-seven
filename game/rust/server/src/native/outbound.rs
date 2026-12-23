//! Public services use fixed HTTPS endpoints. An explicitly configured
//! proxy tunnels TLS to those endpoints. Local mail capture and local
//! development must never inherit a workstation's proxy or credentials.
use reqwest::{Client, ClientBuilder, Proxy};
use std::{env, io, time::Duration};
use url::Url;

/// A configured but undecodable secret must not silently disable a
/// provider or turn test delivery into a real send. Report the name only.
pub(super) fn setting(name: &str) -> io::Result<Option<String>> {
    match env::var(name) {
        Ok(raw) => Ok(Some(raw)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(io::Error::other(format!("Invalid {name}."))),
    }
}

fn tunnel(text: &str) -> io::Result<Proxy> {
    let invalid = || io::Error::other("Expected an HTTP(S) proxy origin for HTTPS_PROXY.");
    let url = Url::parse(text).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host().is_none()
        || url.port() == Some(0)
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || text.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(invalid());
    }
    Proxy::https(url).map_err(|_| invalid())
}

fn builder(timeout: Duration) -> ClientBuilder {
    Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(timeout)
}

pub(super) fn https(timeout: Duration) -> io::Result<Client> {
    let mut client = builder(timeout).https_only(true);
    if super::hosted() {
        // Do not fall back to direct requests after a malformed proxy or
        // use an ambient HTTP_PROXY, ALL_PROXY or NO_PROXY override.
        for name in ["HTTPS_PROXY", "https_proxy"] {
            if let Some(proxy) = setting(name)?.filter(|s| !s.is_empty()) {
                client = client.proxy(tunnel(&proxy)?);
                break;
            }
        }
    }
    client
        .build()
        .map_err(|_| io::Error::other("Cannot initialize HTTPS transport."))
}

pub(super) fn local_capture(timeout: Duration) -> io::Result<Client> {
    builder(timeout)
        .build()
        .map_err(|_| io::Error::other("Cannot initialize test delivery."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outbound_proxy_is_an_explicit_tunnel_without_embedded_credentials() {
        for url in ["http://egress:3128", "https://egress.example:8443/"] {
            assert!(tunnel(url).is_ok());
        }
        for bad in [
            "file:///tmp",
            "socks5://egress",
            "http://egress:0",
            "https://egress/forward",
            "https://egress/?key=test-secret",
            "https://user:test-secret@egress",
            "https://egress\n",
        ] {
            assert!(!tunnel(bad).unwrap_err().to_string().contains("test-secret"));
        }
    }
}
