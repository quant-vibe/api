//! WASM-safe URL validation and IP SSRF policy enforcement.
//!
//! By default ([`UrlPolicy::strict`]), only `https://` URLs targeting globally routable hosts are
//! accepted: embedded credentials, query strings, fragments, trailing-dot hosts, cloud metadata
//! domains, loopback, private (RFC 1918 / IPv6 ULA), link-local, CGNAT, unspecified, multicast,
//! broadcast, documentation, benchmarking, reserved, and IPv4-in-IPv6 transition addresses are
//! all rejected.

use crate::error::TransportError;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::{Host, Url};

/// Policy governing allowed schemes, hosts, and resolved IP addresses for plugin endpoints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UrlPolicy {
    /// Permit `http://` (and `https://`) targeting loopback hosts (`127.0.0.0/8`, `::1`,
    /// `localhost`, `*.localhost`) as well as DNS resolutions pointing to loopback IPs.
    pub allow_loopback_http: bool,
    /// Permit `https://` URLs targeting RFC 1918 / IPv6 ULA private addresses and DNS resolutions
    /// pointing to those ranges (for split-horizon / internal VPC deployments).
    ///
    /// Link-local, metadata, CGNAT, unspecified, multicast, broadcast, and reserved ranges remain
    /// blocked unless an exact address is listed in [`Self::allowed_ips`].
    pub allow_private_ips: bool,
    /// Explicit per-IP allowlist (for tests or pinned split-horizon endpoints).
    pub allowed_ips: Vec<IpAddr>,
}

impl UrlPolicy {
    /// Fail-closed default policy: `https://` only and globally routable unicast IPs only.
    #[must_use]
    pub fn strict() -> Self {
        Self::default()
    }

    /// Convenience preset allowing local loopback `http://` plugins while keeping all other SSRF
    /// protections fail-closed.
    #[must_use]
    pub fn allow_loopback_http() -> Self {
        Self {
            allow_loopback_http: true,
            ..Self::default()
        }
    }

    /// Enable or disable loopback `http://` and loopback IP resolutions.
    #[must_use]
    pub fn with_allow_loopback_http(mut self, allow: bool) -> Self {
        self.allow_loopback_http = allow;
        self
    }

    /// Enable or disable RFC 1918 / IPv6 ULA private IPs over `https://`.
    #[must_use]
    pub fn with_allow_private_ips(mut self, allow: bool) -> Self {
        self.allow_private_ips = allow;
        self
    }

    /// Explicitly allow a specific IP address regardless of its non-global classification.
    #[must_use]
    pub fn with_allowed_ip(mut self, ip: IpAddr) -> Self {
        if !self.allowed_ips.contains(&ip) {
            self.allowed_ips.push(ip);
        }
        self
    }

    /// Explicitly allow a collection of IP addresses.
    #[must_use]
    pub fn with_allowed_ips<I>(mut self, ips: I) -> Self
    where
        I: IntoIterator<Item = IpAddr>,
    {
        for ip in ips {
            self = self.with_allowed_ip(ip);
        }
        self
    }
}

/// Classification for IP addresses that are not globally routable unicast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonGlobalIpReason {
    Loopback,
    Private,
    LinkLocal,
    SharedAddressSpace,
    Unspecified,
    Broadcast,
    Multicast,
    Documentation,
    TransitionAddress,
    Reserved,
}

impl NonGlobalIpReason {
    /// Short static description for error diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Loopback => "loopback",
            Self::Private => "private",
            Self::LinkLocal => "link-local",
            Self::SharedAddressSpace => "cgnat/shared-address-space",
            Self::Unspecified => "unspecified",
            Self::Broadcast => "broadcast",
            Self::Multicast => "multicast",
            Self::Documentation => "documentation",
            Self::TransitionAddress => "ipv4-in-ipv6-transition",
            Self::Reserved => "reserved",
        }
    }
}

/// Classify a non-global IPv4 address, returning `None` when globally routable unicast.
#[must_use]
pub fn classify_non_global_ipv4(ip: Ipv4Addr) -> Option<NonGlobalIpReason> {
    let o = ip.octets();
    if ip.is_unspecified() || o[0] == 0 {
        Some(NonGlobalIpReason::Unspecified)
    } else if ip.is_loopback() {
        Some(NonGlobalIpReason::Loopback)
    } else if ip.is_link_local() {
        Some(NonGlobalIpReason::LinkLocal)
    } else if ip.is_private() {
        Some(NonGlobalIpReason::Private)
    } else if o[0] == 100 && (o[1] & 0b1100_0000) == 64 {
        Some(NonGlobalIpReason::SharedAddressSpace)
    } else if ip.is_broadcast() {
        Some(NonGlobalIpReason::Broadcast)
    } else if ip.is_multicast() {
        Some(NonGlobalIpReason::Multicast)
    } else if ip.is_documentation() {
        Some(NonGlobalIpReason::Documentation)
    } else if (o[0] == 192 && o[1] == 0 && o[2] == 0)
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
        || o[0] >= 240
    {
        Some(NonGlobalIpReason::Reserved)
    } else {
        None
    }
}

/// Extract an IPv4 address carried inside an IPv6 transition literal:
/// IPv4-mapped (`::ffff:a.b.c.d`), IPv4-compatible (`::a.b.c.d`), SIIT (`::ffff:0:a.b.c.d`),
/// NAT64 (`64:ff9b::/96`, `64:ff9b:1::/48`), or 6to4 (`2002:AABB:CCDD::/48`).
fn embedded_ipv4(seg: [u16; 8]) -> Option<Ipv4Addr> {
    let from_pair = |hi: u16, lo: u16| {
        let [a, b] = hi.to_be_bytes();
        let [c, d] = lo.to_be_bytes();
        Ipv4Addr::new(a, b, c, d)
    };
    let is_mapped = seg[..6] == [0, 0, 0, 0, 0, 0xffff];
    let is_compatible = seg[..6] == [0, 0, 0, 0, 0, 0];
    let is_siit = seg[..6] == [0, 0, 0, 0, 0xffff, 0];
    let is_nat64 = seg[0] == 0x0064 && seg[1] == 0xff9b && (seg[2] == 0 || seg[2] == 1);
    if is_mapped || is_compatible || is_siit || is_nat64 {
        Some(from_pair(seg[6], seg[7]))
    } else if seg[0] == 0x2002 {
        Some(from_pair(seg[1], seg[2]))
    } else {
        None
    }
}

/// Classify a non-global IPv6 address, returning `None` when globally routable unicast.
#[must_use]
pub fn classify_non_global_ipv6(ip: Ipv6Addr) -> Option<NonGlobalIpReason> {
    if ip.is_unspecified() {
        return Some(NonGlobalIpReason::Unspecified);
    }
    if ip.is_loopback() {
        return Some(NonGlobalIpReason::Loopback);
    }
    if ip.is_multicast() {
        return Some(NonGlobalIpReason::Multicast);
    }
    let seg = ip.segments();
    if (seg[0] & 0xffc0) == 0xfe80 {
        return Some(NonGlobalIpReason::LinkLocal);
    }
    if (seg[0] & 0xfe00) == 0xfc00 {
        return Some(NonGlobalIpReason::Private);
    }
    if let Some(v4) = embedded_ipv4(seg) {
        return Some(classify_non_global_ipv4(v4).unwrap_or(NonGlobalIpReason::TransitionAddress));
    }
    // Documentation: 2001:db8::/32 and 3fff::/20
    if (seg[0] == 0x2001 && seg[1] == 0x0db8) || (seg[0] == 0x3fff && (seg[1] & 0xf000) == 0x0000) {
        return Some(NonGlobalIpReason::Documentation);
    }
    // Teredo (2001::/32), Benchmarking (2001:2::/48), ORCHID (2001:10::/28, 2001:20::/28),
    // Discard-Only (100::/64), or outside global unicast (2000::/3).
    if (seg[0] == 0x2001 && seg[1] == 0x0000)
        || (seg[0] == 0x2001 && seg[1] == 0x0002 && seg[2] == 0x0000)
        || (seg[0] == 0x2001 && ((seg[1] & 0xfff0) == 0x0010 || (seg[1] & 0xfff0) == 0x0020))
        || (seg[0] == 0x0100 && seg[1] == 0 && seg[2] == 0 && seg[3] == 0)
        || (seg[0] & 0xe000) != 0x2000
    {
        return Some(NonGlobalIpReason::Reserved);
    }
    None
}

/// Classify a non-global IP address, returning `None` when globally routable unicast.
#[must_use]
pub fn classify_non_global_ip(ip: IpAddr) -> Option<NonGlobalIpReason> {
    match ip {
        IpAddr::V4(v4) => classify_non_global_ipv4(v4),
        IpAddr::V6(v6) => classify_non_global_ipv6(v6),
    }
}

/// Return `true` when `ip` is not a globally routable unicast address.
#[must_use]
pub fn is_non_global_ip(ip: IpAddr) -> bool {
    classify_non_global_ip(ip).is_some()
}

/// Return `true` when `url` targets a loopback host (`127.0.0.0/8`, `::1`, `::ffff:127.x.x.x`,
/// `localhost`, or `*.localhost`).
#[must_use]
pub fn is_loopback_host(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => {
            ip.is_loopback() || ip.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback())
        }
        Some(Host::Domain(d)) => {
            let lower = d.trim_end_matches('.').to_ascii_lowercase();
            lower == "localhost"
                || lower.ends_with(".localhost")
                || lower == "ip6-localhost"
                || lower == "ip6-loopback"
        }
        None => false,
    }
}

/// Return `true` when `domain` matches a well-known cloud metadata or `.internal` hostname.
#[must_use]
pub fn is_metadata_domain(domain: &str) -> bool {
    let lower = domain.trim_end_matches('.').to_ascii_lowercase();
    lower == "metadata"
        || lower == "metadata.internal"
        || lower == "instance-data"
        || lower == "internal"
        || lower.ends_with(".internal")
}

/// Return `true` when `domain` is a non-public, cluster-local, mDNS, or single-label hostname.
fn is_internal_or_single_label_domain(domain: &str) -> bool {
    let lower = domain.trim_end_matches('.').to_ascii_lowercase();
    if !lower.contains('.') {
        return true;
    }
    const INTERNAL_SUFFIXES: &[&str] = &[
        ".local",
        ".localdomain",
        ".home.arpa",
        ".lan",
        ".corp",
        ".intranet",
        ".svc",
        ".cluster.local",
        ".default.svc",
    ];
    lower == "kubernetes.default"
        || INTERNAL_SUFFIXES
            .iter()
            .any(|suffix| lower.ends_with(suffix))
}

/// Validate a single IP address against `policy`.
///
/// Returns `Err(reason)` when the IP is disallowed.
pub fn validate_ip_against_policy(ip: IpAddr, policy: &UrlPolicy) -> Result<(), &'static str> {
    if policy.allowed_ips.contains(&ip) {
        return Ok(());
    }
    match classify_non_global_ip(ip) {
        None => Ok(()),
        Some(NonGlobalIpReason::Loopback) if policy.allow_loopback_http => Ok(()),
        Some(NonGlobalIpReason::Private) if policy.allow_private_ips => Ok(()),
        Some(reason) => Err(reason.as_str()),
    }
}

/// Validate a plugin endpoint URL against `policy` and return the parsed [`Url`].
///
/// Security invariants:
/// * Never echoes the raw input URL in error messages (prevents leaking embedded credentials).
/// * Rejects embedded credentials, query strings, fragments, and trailing-dot hosts.
/// * Rejects cloud metadata / `.internal` hostnames and disallowed literal IP addresses
///   (including decimal/octal IPv4 and IPv4-in-IPv6 encodings).
/// * Only permits `https://`, or `http://` when `policy.allow_loopback_http` is enabled and the
///   host is strictly loopback.
pub fn validate_plugin_url(raw: &str, policy: &UrlPolicy) -> Result<Url, TransportError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(TransportError::InvalidUrl("URL is empty".to_string()));
    }
    let parsed = Url::parse(trimmed)
        .map_err(|e| TransportError::InvalidUrl(format!("malformed URL: {e}")))?;

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(TransportError::InvalidUrl(
            "URL must not contain embedded userinfo credentials".to_string(),
        ));
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err(TransportError::InvalidUrl(
            "URL must not contain a query string or fragment".to_string(),
        ));
    }

    let host_str = parsed
        .host_str()
        .ok_or_else(|| TransportError::InvalidUrl("URL missing host".to_string()))?;

    match parsed.host() {
        Some(Host::Domain(d)) => {
            if is_metadata_domain(d) {
                return Err(TransportError::DisallowedHost(
                    "refusing cloud metadata or .internal host".to_string(),
                ));
            }
            if host_str.ends_with('.') {
                return Err(TransportError::InvalidUrl(
                    "host must not end with a trailing dot".to_string(),
                ));
            }
            if is_loopback_host(&parsed) {
                if !policy.allow_loopback_http {
                    return Err(TransportError::DisallowedHost(
                        "refusing loopback host unless allow_loopback_http is enabled".to_string(),
                    ));
                }
            } else if !policy.allow_private_ips && is_internal_or_single_label_domain(d) {
                return Err(TransportError::DisallowedHost(
                    "refusing non-public or single-label internal host".to_string(),
                ));
            }
        }
        Some(Host::Ipv4(ip)) => {
            validate_ip_against_policy(IpAddr::V4(ip), policy).map_err(|reason| {
                TransportError::DisallowedHost(format!("refusing {reason} IPv4 host"))
            })?;
        }
        Some(Host::Ipv6(ip)) => {
            validate_ip_against_policy(IpAddr::V6(ip), policy).map_err(|reason| {
                TransportError::DisallowedHost(format!("refusing {reason} IPv6 host"))
            })?;
        }
        None => {
            return Err(TransportError::InvalidUrl("URL missing host".to_string()));
        }
    }

    match parsed.scheme() {
        "https" => Ok(parsed),
        "http" if policy.allow_loopback_http && is_loopback_host(&parsed) => Ok(parsed),
        "http" => Err(TransportError::InvalidUrl(
            "plaintext http:// is only allowed for loopback hosts when allow_loopback_http is enabled"
                .to_string(),
        )),
        other => Err(TransportError::InvalidUrl(format!(
            "disallowed URL scheme {other:?}; expected https"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_policy_blocks_ssrf_and_metadata_targets() {
        let strict = UrlPolicy::strict();
        for blocked in [
            "https://169.254.169.254/latest/meta-data",
            "https://2852039166/",
            "https://[fe80::1]/rpc",
            "https://[::ffff:169.254.169.254]/rpc",
            "https://[::169.254.169.254]/rpc",
            "https://[::ffff:0:169.254.169.254]/rpc",
            "https://[64:ff9b::a9fe:a9fe]/rpc",
            "https://[64:ff9b:1::a9fe:a9fe]/rpc",
            "https://[2002:a9fe:a9fe::1]/rpc",
            "https://[2001:db8::1]/rpc",
            "https://[fc00::1]/rpc",
            "https://[fd12:3456::1]/rpc",
            "https://10.0.0.5:8443/rpc",
            "https://172.16.0.1/rpc",
            "https://192.168.1.1/rpc",
            "https://100.64.0.1/rpc",
            "https://0.0.0.0/rpc",
            "https://[::]/rpc",
            "https://224.0.0.1/rpc",
            "https://255.255.255.255/rpc",
            "https://127.0.0.1:9100/rpc",
            "http://127.0.0.1:9100/rpc",
            "https://[::1]:9100/rpc",
            "https://localhost:9100/rpc",
            "https://sub.localhost/rpc",
            "https://metadata/computeMetadata/v1",
            "https://metadata.google.internal/computeMetadata/v1",
            "https://METADATA.GOOGLE.INTERNAL./computeMetadata/v1",
            "https://instance-data/latest",
            "https://plugin.example.com./rpc",
            "https://plugin.example.com/base?token=abc",
            "https://plugin.example.com/base#frag",
            "https://user:pass@plugin.example.com/base",
            "http://plugin.example.com/base",
            "ftp://plugin.example.com/base",
        ] {
            assert!(
                validate_plugin_url(blocked, &strict).is_err(),
                "strict policy must reject {blocked}"
            );
        }

        for allowed in [
            "https://plugin.example.com",
            "https://plugin.example.com/rpc",
            "https://1.1.1.1/rpc",
            "https://[2606:4700:4700::1111]/rpc",
        ] {
            assert!(
                validate_plugin_url(allowed, &strict).is_ok(),
                "strict policy must accept {allowed}"
            );
        }
    }

    #[test]
    fn loopback_and_private_policies_opt_in_cleanly() {
        let loopback = UrlPolicy::allow_loopback_http();
        assert!(validate_plugin_url("http://127.0.0.1:9100", &loopback).is_ok());
        assert!(validate_plugin_url("http://localhost:9100/rpc", &loopback).is_ok());
        assert!(validate_plugin_url("http://[::1]:9100/rpc", &loopback).is_ok());
        // Still rejects remote plaintext HTTP, private IPs, and metadata
        assert!(validate_plugin_url("http://plugin.example.com/rpc", &loopback).is_err());
        assert!(validate_plugin_url("https://10.0.0.5:8443/rpc", &loopback).is_err());
        assert!(validate_plugin_url("https://169.254.169.254/", &loopback).is_err());

        let private = UrlPolicy::strict().with_allow_private_ips(true);
        assert!(validate_plugin_url("https://10.0.0.5:8443/rpc", &private).is_ok());
        assert!(validate_plugin_url("https://[fd00::1]:8443/rpc", &private).is_ok());
        assert!(validate_plugin_url("http://10.0.0.5:8443/rpc", &private).is_err());
        assert!(validate_plugin_url("https://169.254.169.254/", &private).is_err());

        let pinned_ip =
            UrlPolicy::strict().with_allowed_ip(IpAddr::V4(Ipv4Addr::new(100, 64, 0, 9)));
        assert!(validate_plugin_url("https://100.64.0.9/rpc", &pinned_ip).is_ok());
        assert!(validate_plugin_url("https://100.64.0.10/rpc", &pinned_ip).is_err());
    }

    #[test]
    fn url_validation_errors_never_echo_embedded_credentials() {
        let err = validate_plugin_url(
            "https://svc:hunter2-canary-secret@plugin example.com/",
            &UrlPolicy::strict(),
        )
        .expect_err("malformed URL must fail");
        assert!(
            !err.to_string().contains("hunter2-canary-secret"),
            "credential leaked into error: {err}"
        );
    }
}
