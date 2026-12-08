use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, Ipv6Addr};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    pub theme: ThemeMode,
    pub rdp_defaults: RdpOptions,
    pub groups: Vec<String>,
    pub connections: Vec<Connection>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            theme: ThemeMode::System,
            rdp_defaults: RdpOptions::default(),
            groups: Vec::new(),
            connections: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Connection {
    pub id: String,
    pub name: String,
    pub address: String,
    pub username: String,
    pub password_enc: Option<String>,
    pub group: Option<String>,
    pub note: String,
    pub pinned: bool,
    pub rdp_override: Option<RdpOptions>,
}

impl Default for Connection {
    fn default() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: String::new(),
            address: String::new(),
            username: String::new(),
            password_enc: None,
            group: None,
            note: String::new(),
            pinned: false,
            rdp_override: None,
        }
    }
}

impl Connection {
    pub fn validate(&self) -> Result<ParsedAddress> {
        ensure!(!self.name.trim().is_empty(), "请输入名称");
        ensure!(!self.username.contains('\0'), "用户名包含无效字符");
        ParsedAddress::parse(&self.address)
    }

    pub fn password(&self) -> Result<String> {
        self.password_enc
            .as_deref()
            .map(crate::crypto::decrypt_secret)
            .transpose()
            .map(Option::unwrap_or_default)
    }

    pub fn validate_with_password(&self, password: &str) -> Result<ParsedAddress> {
        let address = self.validate()?;
        validate_credentials(&address.host, &self.username, password)?;
        Ok(address)
    }
}

pub(crate) const CREDENTIAL_PREFIX: &str = "TERMSRV/";

pub(crate) fn validate_credentials(host: &str, username: &str, password: &str) -> Result<()> {
    ensure!(
        password.is_empty() || !username.trim().is_empty(),
        "填写密码时必须同时填写用户名"
    );
    ensure!(!username.contains('\0'), "用户名包含无效字符");
    ensure!(
        CREDENTIAL_PREFIX.len() + host.encode_utf16().count() <= 32767,
        "凭据目标不能超过 32767 个 UTF-16 代码单元"
    );
    ensure!(
        username.encode_utf16().count() <= 513,
        "用户名不能超过 513 个 UTF-16 代码单元"
    );
    ensure!(
        password.encode_utf16().count() <= 256,
        "密码不能超过 512 字节（UTF-16 LE）"
    );
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayMode {
    #[default]
    Fullscreen,
    Windowed {
        width: u32,
        height: u32,
    },
    Multimon,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RdpOptions {
    pub display_mode: DisplayMode,
    pub admin_session: bool,
    pub redirect_clipboard: bool,
    pub redirect_printers: bool,
    pub redirect_drives: bool,
    pub redirect_smartcards: bool,
    pub skip_cert_warning: bool,
    pub audio_mode: u8,
    pub dynamic_resolution: bool,
}

impl Default for RdpOptions {
    fn default() -> Self {
        Self {
            display_mode: DisplayMode::Fullscreen,
            admin_session: false,
            redirect_clipboard: true,
            redirect_printers: false,
            redirect_drives: false,
            redirect_smartcards: false,
            skip_cert_warning: true,
            audio_mode: 0,
            dynamic_resolution: true,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParsedAddress {
    pub host: String,
    pub target: String,
    pub port: u16,
}

impl ParsedAddress {
    pub fn parse(input: &str) -> Result<Self> {
        let input = input.trim();
        let (host, port, ipv6) = if let Some(rest) = input.strip_prefix('[') {
            let (host, suffix) = rest
                .split_once(']')
                .ok_or_else(|| anyhow::anyhow!("IPv6 地址缺少右括号"))?;
            let port = if suffix.is_empty() {
                None
            } else {
                Some(
                    suffix
                        .strip_prefix(':')
                        .ok_or_else(|| anyhow::anyhow!("无效端口"))?,
                )
            };
            ensure!(host.parse::<Ipv6Addr>().is_ok(), "无效 IPv6 地址");
            (host, port, true)
        } else if input.parse::<Ipv6Addr>().is_ok() {
            (input, None, true)
        } else {
            let (host, port) = input
                .split_once(':')
                .map_or((input, None), |(host, port)| (host, Some(port)));
            let dns = host.strip_suffix('.').unwrap_or(host);
            ensure!(!dns.is_empty() && dns.len() <= 253, "无效主机地址");
            ensure!(
                dns.split('.').all(|label| {
                    !label.is_empty()
                        && label.len() <= 63
                        && !label.starts_with('-')
                        && !label.ends_with('-')
                        && label
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                }),
                "无效主机地址"
            );
            if dns.contains('.') && dns.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
                ensure!(dns.parse::<Ipv4Addr>().is_ok(), "无效 IPv4 地址");
            }
            (host, port, false)
        };
        if let Some(port) = port {
            ensure!(
                !port.is_empty()
                    && port.bytes().all(|c| c.is_ascii_digit())
                    && port.parse::<u16>().is_ok_and(|p| p != 0),
                "无效端口"
            );
        }
        let mut target = if ipv6 {
            format!("[{host}]")
        } else {
            host.to_owned()
        };
        if let Some(port) = port {
            target.push(':');
            target.push_str(port);
        }
        Ok(Self {
            host: host.to_owned(),
            target,
            port: port.and_then(|value| value.parse().ok()).unwrap_or(3389),
        })
    }

    pub(crate) fn canonical_target(&self) -> String {
        let host = self
            .host
            .parse::<Ipv6Addr>()
            .map_or_else(|_| self.host.to_ascii_lowercase(), |ip| format!("[{ip}]"));
        format!("{host}:{}", self.port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses() {
        for (input, host, target) in [
            ("192.168.1.5", "192.168.1.5", "192.168.1.5"),
            ("rdp-host", "rdp-host", "rdp-host"),
            ("example.com:50123", "example.com", "example.com:50123"),
            ("[::1]:3389", "::1", "[::1]:3389"),
            ("::1", "::1", "[::1]"),
        ] {
            assert_eq!(
                ParsedAddress::parse(input).unwrap(),
                ParsedAddress {
                    host: host.into(),
                    target: target.into(),
                    port: if host == "example.com" { 50123 } else { 3389 },
                }
            );
        }
        for input in [
            "",
            " ",
            "foo:",
            "foo:0",
            "foo:65536",
            "foo:+1",
            "[::1",
            "[foo]",
            "1.2.3.999",
            "foo/bar",
            "a b",
            "-host",
            "a..b",
        ] {
            assert!(ParsedAddress::parse(input).is_err(), "{input}");
        }
    }

    #[test]
    fn credential_limits_count_utf16_code_units() {
        let wrong = validate_credentials("pc", "  ", "secret").unwrap_err();
        assert_eq!(wrong.to_string(), "填写密码时必须同时填写用户名");
        assert!(validate_credentials("pc", "", "").is_ok());
        assert!(validate_credentials("pc", "me", &"🔑".repeat(128)).is_ok());
        assert!(validate_credentials("pc", "me", &"🔑".repeat(129)).is_err());
        assert!(validate_credentials("pc", &("🔑".repeat(256) + "x"), "").is_ok());
        assert!(validate_credentials("pc", &"🔑".repeat(257), "").is_err());
        assert!(
            validate_credentials(&"x".repeat(32767 - CREDENTIAL_PREFIX.len()), "me", "pw").is_ok()
        );
        assert!(
            validate_credentials(&"x".repeat(32768 - CREDENTIAL_PREFIX.len()), "me", "pw").is_err()
        );
    }
}
