use super::*;

const LOCAL: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const TABLE: &str = "https://table.example.org";

#[test]
fn configured_origins_must_be_exact_and_cannot_change_the_bind_address() {
    assert!(Network::parse("0.0.0.0", TABLE, "").is_err());
    assert!(Network::parse("", "", TABLE).is_err());
    assert!(Network::parse("", TABLE, "https://alias.example,").is_err());
    for origin in [
        "http://table.example.org",
        "https://Table.example.org",
        "https://table.example.org/",
        "https://user@table.example.org",
        "https://table.example.org:443",
        "https://table.example.org:05001",
        "https://table.example.org:65536",
        "https://127.1",
        "https://0x7f000001",
    ] {
        assert!(Network::parse("", origin, "").is_err(), "{origin}");
    }
}

#[test]
fn local_play_requires_a_single_loopback_authority_and_no_forwarding_headers() {
    let net = Network::parse("", "", "").unwrap();
    let mut headers = HeaderMap::new();
    headers.insert("host", "localhost:4310".parse().unwrap());
    assert_eq!(
        net.admit(&headers, LOCAL, 4310).unwrap().origin,
        "http://localhost:4310"
    );
    assert!(net.admit(&headers, LOCAL, 4311).is_none());
    assert!(
        net.admit(&headers, "127.0.0.2".parse().unwrap(), 4310)
            .is_none()
    );
    for key in [
        "forwarded",
        "x-real-ip",
        "x-forwarded-proto",
        "x-forwarded-host",
        "host",
    ] {
        let mut forged = headers.clone();
        forged.append(key, "localhost:4310".parse().unwrap());
        assert!(net.admit(&forged, LOCAL, 4310).is_none(), "{key}");
    }
    headers.insert("host", "[::1]".parse().unwrap());
    assert!(
        net.admit(&headers, IpAddr::V6(Ipv6Addr::LOCALHOST), 80)
            .is_some()
    );
}

#[test]
fn public_aliases_require_exact_origins_and_a_single_trusted_proxy_identity() {
    let net = Network::parse("::1", TABLE, " https://second.example:8123 ").unwrap();
    let mut headers = HeaderMap::new();
    headers.insert("host", "second.example:8123".parse().unwrap());
    headers.insert("x-forwarded-proto", "https".parse().unwrap());
    headers.insert("x-real-ip", "192.0.2.1".parse().unwrap());
    let admit = |h: &HeaderMap| net.admit(h, LOCAL, 4310);
    let origin = "https://second.example:8123";
    assert_eq!(net.public_origins(), [TABLE, origin]);
    assert!(
        Network::parse("", "", "")
            .unwrap()
            .public_origins()
            .is_empty()
    );
    assert_eq!(admit(&headers).unwrap().origin, origin);
    headers.insert("origin", origin.parse().unwrap());
    assert!(admit(&headers).is_some());
    for (key, value) in [
        ("host", "other.example"),
        ("origin", TABLE),
        ("x-forwarded-proto", "http"),
        ("x-real-ip", "fe80::1%eth0"),
        ("x-real-ip", "192.0.2.1,192.0.2.2"),
        ("x-real-ip", ""),
    ] {
        let mut forged = headers.clone();
        forged.insert(key, value.parse().unwrap());
        assert!(admit(&forged).is_none(), "{key}={value}");
        let mut duplicate = headers.clone();
        duplicate.append(key, headers[key].clone());
        assert!(admit(&duplicate).is_none(), "duplicate {key}");
    }
}

#[test]
fn network_buckets_match_previous_replicas_and_collapse_ipv4_mapped_addresses() {
    let keys = |ip: &str| proxy_keys(ip.parse().unwrap());
    let (address, network) = keys("2001:0DB8:0:0:0:0:0:1");
    assert_eq!(address, "[2001:db8::1]");
    assert_eq!(network, "2001:db8:0:0::/64");
    assert_eq!(keys("2001:db8:0:0:1:2:3:4").1, network);
    assert_ne!(keys("2001:db8:0:1::1").1, network);
    let (address, network) = keys("::ffff:192.0.2.1");
    assert_eq!(address, "[::ffff:c000:201]");
    assert_eq!(network, keys("192.0.2.1").1);
}
