use crate::model::{CREDENTIAL_PREFIX, ParsedAddress, validate_credentials};
use anyhow::{Context, Result, ensure};
use windows::{
    Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE, CRED_TYPE_DOMAIN_PASSWORD, CRED_TYPE_GENERIC,
        CREDENTIALW, CredDeleteW, CredWriteW,
    },
    core::{PCWSTR, PWSTR},
};
use zeroize::Zeroizing;

fn wide(text: &str) -> Result<Vec<u16>> {
    ensure!(!text.contains('\0'), "凭据包含无效字符");
    Ok(text.encode_utf16().chain([0]).collect())
}

fn target_name(host: &str) -> Result<Vec<u16>> {
    ensure!(
        ParsedAddress::parse(host)?.host == host,
        "凭据目标必须为无端口的主机名"
    );
    wide(&format!("{CREDENTIAL_PREFIX}{host}"))
}

fn delete_type(target: &[u16], kind: CRED_TYPE) -> Result<()> {
    match unsafe { CredDeleteW(PCWSTR(target.as_ptr()), kind, None) } {
        Err(error) if error.code() == windows::Win32::Foundation::ERROR_NOT_FOUND.to_hresult() => {
            Ok(())
        }
        result => result.context("无法删除远程桌面凭据"),
    }
}

pub fn write(host: &str, username: &str, password: &str) -> Result<()> {
    validate_credentials(host, username, password)?;
    ensure!(!password.is_empty(), "无法写入空密码凭据");
    let target = target_name(host)?;
    let username = wide(username)?;
    // Remove any preexisting Domain Password entry so mstsc uses the generic credential we write.
    delete_type(&target, CRED_TYPE_DOMAIN_PASSWORD)?;
    let mut blob = Zeroizing::new(Vec::with_capacity(password.encode_utf16().count() * 2));
    blob.extend(password.encode_utf16().flat_map(u16::to_le_bytes));
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr().cast_mut()),
        UserName: PWSTR(username.as_ptr().cast_mut()),
        CredentialBlobSize: blob.len().try_into()?,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&credential, 0) }.context("无法写入远程桌面凭据")
}

pub fn delete(host: &str) -> Result<()> {
    let target = target_name(host)?;
    delete_type(&target, CRED_TYPE_GENERIC)?;
    delete_type(&target, CRED_TYPE_DOMAIN_PASSWORD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_target_is_host_only() {
        for (address, target) in [
            ("server:3390", "TERMSRV/server"),
            ("[::1]:3389", "TERMSRV/::1"),
        ] {
            let parsed = ParsedAddress::parse(address).unwrap();
            let encoded = target_name(&parsed.host).unwrap();
            assert_eq!(
                encoded,
                target.encode_utf16().chain([0]).collect::<Vec<_>>()
            );
        }
        assert!(target_name("server:3390").is_err());
    }
}
