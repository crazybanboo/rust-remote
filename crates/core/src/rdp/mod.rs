pub mod credential;
pub mod default_rdp;

use crate::model::{AppConfig, Connection, DisplayMode, ParsedAddress, RdpOptions};
use anyhow::{Context, Result, ensure};
use std::{
    path::PathBuf,
    process::{Child, Command},
    sync::Mutex,
};
use zeroize::Zeroizing;

static LAUNCH: Mutex<()> = Mutex::new(());

pub fn arguments(address: &ParsedAddress, options: &RdpOptions) -> Result<Vec<String>> {
    let mut args = vec![format!("/v:{}", address.target)];
    match options.display_mode {
        DisplayMode::Fullscreen => args.push("/f".into()),
        DisplayMode::Windowed { width, height } => {
            ensure!(width > 0 && height > 0, "窗口宽高必须大于零");
            args.extend([format!("/w:{width}"), format!("/h:{height}")]);
        }
        DisplayMode::Multimon => args.push("/multimon".into()),
    }
    if options.admin_session {
        args.push("/admin".into());
    }
    Ok(args)
}

fn connection_arguments(
    address: &ParsedAddress,
    options: &RdpOptions,
    password: &str,
) -> Result<Vec<String>> {
    let mut args = arguments(address, options)?;
    if password.is_empty() {
        args.push("/prompt".into());
    }
    Ok(args)
}

pub fn launch(config: &AppConfig, connection: &Connection) -> Result<Child> {
    let password = Zeroizing::new(connection.password()?);
    let address = connection.validate_with_password(&password)?;
    let options = connection
        .rdp_override
        .as_ref()
        .unwrap_or(&config.rdp_defaults);
    let args = connection_arguments(&address, options, &password)?;
    let documents = directories::UserDirs::new()
        .and_then(|dirs| dirs.document_dir().map(PathBuf::from))
        .context("无法定位 Documents 文件夹")?;
    let system = PathBuf::from(std::env::var_os("SystemRoot").context("无法定位 Windows 文件夹")?);
    let _launch = LAUNCH
        .lock()
        .map_err(|_| anyhow::anyhow!("无法获取连接锁"))?;
    default_rdp::sync(&documents.join("Default.rdp"), options).context("无法同步 Default.rdp")?;
    if !password.is_empty() {
        credential::write(&address.host, &connection.username, &password)?;
    }
    Command::new(system.join("System32").join("mstsc.exe"))
        .args(args)
        .spawn()
        .context("无法启动远程桌面")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_display_modes() {
        let address = ParsedAddress::parse("server:5000").unwrap();
        for (display_mode, flags) in [
            (DisplayMode::Fullscreen, vec!["/f"]),
            (
                DisplayMode::Windowed {
                    width: 1280,
                    height: 720,
                },
                vec!["/w:1280", "/h:720"],
            ),
            (DisplayMode::Multimon, vec!["/multimon"]),
        ] {
            let options = RdpOptions {
                display_mode,
                admin_session: true,
                ..Default::default()
            };
            let mut expected = vec!["/v:server:5000"];
            expected.extend(flags);
            expected.push("/admin");
            assert_eq!(arguments(&address, &options).unwrap(), expected);
        }
    }

    #[test]
    fn only_empty_password_prompts() {
        let address = ParsedAddress::parse("server").unwrap();
        let options = RdpOptions::default();
        assert_eq!(
            connection_arguments(&address, &options, "").unwrap(),
            ["/v:server", "/f", "/prompt"]
        );
        assert_eq!(
            connection_arguments(&address, &options, "secret").unwrap(),
            ["/v:server", "/f"]
        );
    }
}
