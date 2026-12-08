use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
use zeroize::Zeroize;

#[derive(Default)]
struct DpapiOutput(CRYPT_INTEGER_BLOB);

impl DpapiOutput {
    fn bytes(&self) -> &[u8] {
        if self.0.cbData == 0 {
            return &[];
        }
        // DPAPI allocates the output and keeps it valid until LocalFree.
        unsafe { std::slice::from_raw_parts(self.0.pbData, self.0.cbData as usize) }
    }
}

impl Drop for DpapiOutput {
    fn drop(&mut self) {
        if !self.0.pbData.is_null() {
            unsafe {
                std::slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize).zeroize();
                let _ = LocalFree(Some(HLOCAL(self.0.pbData.cast())));
            }
        }
    }
}

fn input(bytes: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
    Ok(CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into()?,
        pbData: bytes.as_ptr().cast_mut(),
    })
}

pub fn encrypt_secret(secret: &str) -> Result<String> {
    let mut out = DpapiOutput::default();
    // DPAPI requires a non-null input pointer, even for a zero-length blob.
    unsafe {
        CryptProtectData(
            &input(secret.as_bytes())?,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out.0,
        )
    }
    .context("无法加密密码")?;
    Ok(format!("dpapi:{}", STANDARD.encode(out.bytes())))
}

pub fn decrypt_secret(secret: &str) -> Result<String> {
    if secret.is_empty() {
        return Ok(String::new());
    }
    let encoded = secret
        .strip_prefix("dpapi:")
        .context("无效的密码密文格式")?;
    let bytes = STANDARD.decode(encoded).context("无效的密码密文编码")?;
    let mut out = DpapiOutput::default();
    unsafe {
        CryptUnprotectData(
            &input(&bytes)?,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out.0,
        )
    }
    .context("无法解密密码")?;
    Ok(std::str::from_utf8(out.bytes())?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        for secret in ["秘密🔑", "", "password"] {
            let encrypted = encrypt_secret(secret).unwrap();
            assert!(encrypted.starts_with("dpapi:"));
            assert_eq!(decrypt_secret(&encrypted).unwrap(), secret);
        }
        assert_eq!(decrypt_secret("").unwrap(), "");
        assert!(decrypt_secret("plaintext").is_err());
    }
}
