use crate::{
    model::RdpOptions,
    store::{atomic_create, atomic_write, prepared_file},
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::Path,
};
use windows::{
    Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, SetFileAttributesW},
    core::PCWSTR,
};

fn decode(bytes: &[u8]) -> Result<String> {
    let Some(utf16) = bytes.strip_prefix(&[0xff, 0xfe]) else {
        let utf8 = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
        return Ok(std::str::from_utf8(utf8)
            .context("Default.rdp 编码无效")?
            .to_owned());
    };
    let bytes = utf16;
    ensure!(bytes.len() % 2 == 0, "Default.rdp UTF-16 数据不完整");
    let words: Vec<_> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    Ok(String::from_utf16(&words)?)
}

fn encode(text: &str) -> Vec<u8> {
    [0xff, 0xfe]
        .into_iter()
        .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
        .collect()
}

pub fn sync(path: &Path, options: &RdpOptions) -> Result<()> {
    use std::io::Read;

    let original = match fs::File::open(path) {
        Ok(mut file) => {
            let hidden = (file.metadata()?.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0) != 0;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            Some((bytes, hidden))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => return Err(err.into()),
    };
    let contents = decode(original.as_ref().map_or(&[], |(bytes, _)| bytes.as_slice()))?;
    let hidden = original.as_ref().is_none_or(|(_, hidden)| *hidden);
    if let Some((bytes, _)) = original {
        let backup = path.with_extension("rdp.bak");
        if !backup.try_exists()? {
            atomic_create(&backup, &bytes)?;
        }
    }
    let values = [
        (
            "redirectclipboard",
            format!("i:{}", u8::from(options.redirect_clipboard)),
        ),
        (
            "redirectprinters",
            format!("i:{}", u8::from(options.redirect_printers)),
        ),
        (
            "redirectsmartcards",
            format!("i:{}", u8::from(options.redirect_smartcards)),
        ),
        (
            "drivestoredirect",
            if options.redirect_drives { "s:*" } else { "s:" }.into(),
        ),
        ("audiomode", format!("i:{}", options.audio_mode.min(2))),
        (
            "dynamic resolution",
            format!("i:{}", u8::from(options.dynamic_resolution)),
        ),
        (
            "authentication level",
            format!("i:{}", if options.skip_cert_warning { 0 } else { 2 }),
        ),
        ("prompt for credentials", "i:0".into()),
    ];
    let mut seen = [false; 8];
    let mut updated = String::new();
    for line in contents.lines() {
        let key = line.split_once(':').map(|(key, _)| key);
        if let Some(i) = values
            .iter()
            .position(|(name, _)| key.is_some_and(|k| k.eq_ignore_ascii_case(name)))
        {
            if !seen[i] {
                updated.push_str(&format!("{}:{}\r\n", values[i].0, values[i].1));
                seen[i] = true;
            }
        } else {
            updated.push_str(line);
            updated.push_str("\r\n");
        }
    }
    for ((key, value), present) in values.iter().zip(seen) {
        if !present {
            updated.push_str(&format!("{key}:{value}\r\n"));
        }
    }
    let bytes = encode(&updated);
    if !hidden {
        return atomic_write(path, &bytes);
    }
    // Set the attribute on the staged file so the replacement is hidden from the moment it appears.
    let file = prepared_file(path, &bytes)?;
    let staged = file.path().canonicalize()?;
    let wide: Vec<_> = staged.as_os_str().encode_wide().chain([0]).collect();
    unsafe { SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_ATTRIBUTE_HIDDEN) }?;
    fs::rename(&staged, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sync_keeps_original_backup_and_unrelated_keys() {
        use std::{io::Write, os::windows::fs::OpenOptionsExt};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Default.rdp");
        let original = encode(
            "full address:s:主机\r\nredirectclipboard:i:0\r\nprompt for credentials:i:1\r\n",
        );
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .attributes(0x2) // FILE_ATTRIBUTE_HIDDEN, as used by mstsc.
            .open(&path)
            .unwrap()
            .write_all(&original)
            .unwrap();
        let mut options = RdpOptions::default();
        sync(&path, &options).unwrap();
        assert_ne!(
            fs::metadata(&path).unwrap().file_attributes() & FILE_ATTRIBUTE_HIDDEN.0,
            0
        );
        let updated = fs::read(&path).unwrap();
        assert!(updated.starts_with(&[0xff, 0xfe]));
        let text = decode(&updated).unwrap();
        assert!(text.contains("full address:s:主机\r\nredirectclipboard:i:1\r\n"));
        assert!(text.contains("prompt for credentials:i:0\r\n"));
        assert!(!text.contains("prompt for credentials:i:1"));
        options.skip_cert_warning = false;
        sync(&path, &options).unwrap();
        assert!(
            decode(&fs::read(&path).unwrap())
                .unwrap()
                .contains("authentication level:i:2")
        );
        assert_eq!(fs::read(path.with_extension("rdp.bak")).unwrap(), original);
    }

    #[test]
    fn utf8_with_or_without_bom_keeps_exact_backup() {
        for prefix in [&[][..], &[0xef, 0xbb, 0xbf]] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("Default.rdp");
            let original = [
                prefix,
                "full address:s:主机\nredirectclipboard:i:0\n".as_bytes(),
            ]
            .concat();
            fs::write(&path, &original).unwrap();
            sync(&path, &RdpOptions::default()).unwrap();
            let updated = fs::read(&path).unwrap();
            assert!(updated.starts_with(&[0xff, 0xfe]));
            assert!(
                decode(&updated)
                    .unwrap()
                    .starts_with("full address:s:主机\r\nredirectclipboard:i:1\r\n")
            );
            assert_eq!(fs::read(path.with_extension("rdp.bak")).unwrap(), original);
            assert_eq!(
                fs::metadata(&path).unwrap().file_attributes() & FILE_ATTRIBUTE_HIDDEN.0,
                0
            );
        }
    }

    #[test]
    fn new_default_rdp_is_hidden() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Default.rdp");
        sync(&path, &RdpOptions::default()).unwrap();
        assert_ne!(
            fs::metadata(&path).unwrap().file_attributes() & FILE_ATTRIBUTE_HIDDEN.0,
            0
        );
        assert!(!path.with_extension("rdp.bak").exists());
    }
}
