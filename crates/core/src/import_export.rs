use crate::{
    crypto::encrypt_secret,
    model::{AppConfig, Connection, ParsedAddress, RdpOptions},
    store::{atomic_write, upsert},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Deserializer, Serialize, de};
use std::{
    collections::HashSet,
    fmt, fs, io,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

#[derive(Clone, Copy)]
pub enum Format {
    Json,
    Csv,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    #[serde(alias = "名称", alias = "编号", alias = "Name", alias = "编号/名称")]
    name: String,
    #[serde(alias = "地址", alias = "host", alias = "Address", alias = "Host")]
    address: String,
    #[serde(alias = "用户名", alias = "user", alias = "Username", alias = "User")]
    username: String,
    #[serde(
        alias = "密码",
        alias = "Password",
        skip_serializing_if = "Option::is_none"
    )]
    password: Option<String>,
    #[serde(alias = "备注", alias = "Note")]
    note: String,
    #[serde(alias = "分组", alias = "Group")]
    group: Option<String>,
    #[serde(deserialize_with = "deserialize_pinned")]
    pinned: bool,
    rdp_override: Option<RdpOptions>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum JsonImport {
    List(Vec<Record>),
    Document { connections: Vec<Record> },
}

fn deserialize_pinned<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    struct Pinned;

    impl de::Visitor<'_> for Pinned {
        type Value = bool;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a pinned value such as true, false, yes, no, 1, or 0")
        }

        fn visit_bool<E: de::Error>(self, value: bool) -> Result<bool, E> {
            Ok(value)
        }

        fn visit_u64<E: de::Error>(self, value: u64) -> Result<bool, E> {
            match value {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(E::invalid_value(de::Unexpected::Unsigned(value), &self)),
            }
        }

        fn visit_str<E: de::Error>(self, value: &str) -> Result<bool, E> {
            match value.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "是" => Ok(true),
                "" | "false" | "0" | "no" | "否" => Ok(false),
                _ => Err(E::invalid_value(de::Unexpected::Str(value), &self)),
            }
        }
    }

    deserializer.deserialize_any(Pinned)
}

fn identity(c: &Connection, address: Option<&ParsedAddress>) -> (String, String, String) {
    (
        c.name.clone(),
        address.map_or_else(
            || c.address.to_ascii_lowercase(),
            ParsedAddress::canonical_target,
        ),
        c.username.clone(),
    )
}

pub fn import(config: &mut AppConfig, path: &Path, format: Format) -> Result<usize> {
    let bytes = fs::read(path)?;
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
    let records = match format {
        Format::Json => match serde_json::from_slice(bytes)? {
            JsonImport::List(records)
            | JsonImport::Document {
                connections: records,
            } => records,
        },
        Format::Csv => {
            let mut reader = csv::ReaderBuilder::new()
                .trim(csv::Trim::Headers)
                .flexible(true)
                .from_reader(bytes);
            reader
                .deserialize()
                .collect::<std::result::Result<Vec<Record>, _>>()?
        }
    };
    let mut next = config.clone();
    let mut known: HashSet<_> = next
        .connections
        .iter()
        .map(|entry| identity(entry, ParsedAddress::parse(&entry.address).ok().as_ref()))
        .collect();
    let mut count = 0;
    for (index, record) in records.into_iter().enumerate() {
        let mut entry = Connection {
            name: record.name.trim().into(),
            address: record.address.trim().into(),
            username: record.username.trim().into(),
            note: record.note,
            group: record
                .group
                .as_deref()
                .map(str::trim)
                .filter(|g| !g.is_empty())
                .map(str::to_owned),
            pinned: record.pinned,
            rdp_override: record.rdp_override,
            ..Connection::default()
        };
        let password = Zeroizing::new(record.password.unwrap_or_default());
        let address = entry
            .validate_with_password(&password)
            .with_context(|| format!("第 {} 条连接无效", index + 1))?;
        if known.insert(identity(&entry, Some(&address))) {
            entry.password_enc = (!password.is_empty())
                .then(|| encrypt_secret(&password))
                .transpose()?;
            upsert(&mut next, entry)?;
            count += 1;
        }
    }
    *config = next;
    Ok(count)
}

fn normalized_path(path: &Path) -> io::Result<PathBuf> {
    match path.canonicalize() {
        Ok(resolved) => Ok(resolved),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let parent = path.parent().zip(path.file_name()).ok_or(error)?;
            let (directory, file) = parent;
            let directory = if directory.as_os_str().is_empty() {
                Path::new(".")
            } else {
                directory
            };
            Ok(normalized_path(directory)?.join(file))
        }
        Err(error) => Err(error),
    }
}

pub fn export_checked(
    config: &AppConfig,
    path: &Path,
    format: Format,
    plaintext: bool,
    managed_config: &Path,
) -> Result<()> {
    let target = normalized_path(path)?;
    let managed = normalized_path(managed_config)?;
    ensure!(
        !target.as_os_str().eq_ignore_ascii_case(managed.as_os_str()),
        "不能覆盖程序配置文件 config.json"
    );
    export(config, path, format, plaintext)
}

pub fn export(config: &AppConfig, path: &Path, format: Format, plaintext: bool) -> Result<()> {
    let records: Vec<_> = config
        .connections
        .iter()
        .map(|c| -> Result<Record> {
            Ok(Record {
                name: c.name.clone(),
                address: c.address.clone(),
                username: c.username.clone(),
                password: if plaintext { Some(c.password()?) } else { None },
                note: c.note.clone(),
                group: c.group.clone(),
                pinned: c.pinned,
                rdp_override: c.rdp_override.clone(),
            })
        })
        .collect::<Result<_>>()?;
    let bytes = match format {
        Format::Json => serde_json::to_vec_pretty(&records)?,
        Format::Csv => {
            let mut writer = csv::Writer::from_writer(vec![0xef, 0xbb, 0xbf]);
            let fields = ["name", "address", "username", "note", "group", "pinned"];
            writer.write_record(fields.into_iter().chain(plaintext.then_some("password")))?;
            for record in records {
                writer.write_record(
                    [
                        record.name,
                        record.address,
                        record.username,
                        record.note,
                        record.group.unwrap_or_default(),
                        record.pinned.to_string(),
                    ]
                    .into_iter()
                    .chain(record.password),
                )?;
            }
            writer.into_inner()?
        }
    };
    atomic_write(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ConfigStore;

    #[test]
    fn export_rejects_config_path_and_preserves_contents() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path().join("config.json"));
        let config = store.load().unwrap();
        let original = fs::read(store.path()).unwrap();
        for target in [
            store.path().to_owned(),
            dir.path().join(".").join("CONFIG.JSON"),
        ] {
            let error =
                export_checked(&config, &target, Format::Json, true, store.path()).unwrap_err();
            assert_eq!(error.to_string(), "不能覆盖程序配置文件 config.json");
            assert_eq!(fs::read(store.path()).unwrap(), original);
        }
        fs::remove_file(store.path()).unwrap();
        assert!(
            export_checked(
                &config,
                &dir.path().join("CONFIG.JSON"),
                Format::Csv,
                false,
                store.path()
            )
            .is_err()
        );
        assert!(!store.path().exists());
    }

    #[test]
    fn canonical_addresses_deduplicate_and_csv_pins_are_tolerant() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("connections.csv");
        fs::write(&input, concat!(
            "name,address,username,pinned\n",
            "PC,192.168.1.5,me,\nPC,192.168.1.5:3389,me,yes\n",
            "IPv6,::1,me,是\nIPv6,[0:0:0:0:0:0:0:1]:3389,me,false\nIPv6,[::1],me,0\n",
            "Host,EXAMPLE.com,me,1\nHost,example.com:03389,me,no\nHost,example.com:3390,me,true\n",
        )).unwrap();
        let mut config = AppConfig::default();
        assert_eq!(import(&mut config, &input, Format::Csv).unwrap(), 4);
        let entries: Vec<_> = config
            .connections
            .iter()
            .map(|c| (c.address.as_str(), c.pinned))
            .collect();
        assert_eq!(
            entries,
            [
                ("192.168.1.5", false),
                ("::1", true),
                ("EXAMPLE.com", true),
                ("example.com:3390", true)
            ]
        );
        assert_eq!(import(&mut config, &input, Format::Csv).unwrap(), 0);
    }

    #[test]
    fn invalid_import_credentials_leave_configuration_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("connections.csv");
        fs::write(
            &input,
            "name,address,username,password\nValid,pc,me,\nInvalid,other,,secret\n",
        )
        .unwrap();
        let mut config = AppConfig::default();
        let error = import(&mut config, &input, Format::Csv).unwrap_err();
        assert_eq!(
            error.root_cause().to_string(),
            "填写密码时必须同时填写用户名"
        );
        assert!(config.connections.is_empty());
    }

    #[test]
    fn bilingual_import_dedup_and_exports() {
        let dir = tempfile::tempdir().unwrap();
        for (format, data) in [
            (
                Format::Csv,
                "编号,host,用户名,password,备注,group\nPC,pc:3390,me,secret,n,Office\n",
            ),
            (
                Format::Json,
                r#"[{"name":"PC","地址":"pc:3390","username":"me","密码":"secret","note":"n","分组":"Office"}]"#,
            ),
        ] {
            let input = dir.path().join("input");
            fs::write(&input, data).unwrap();
            let mut config = AppConfig::default();
            assert_eq!(import(&mut config, &input, format).unwrap(), 1);
            assert_eq!(import(&mut config, &input, format).unwrap(), 0);
            assert_eq!(config.groups, ["Office"]);
            assert_eq!(config.connections[0].password().unwrap(), "secret");
            let output = dir.path().join("output");
            export(&config, &output, format, false).unwrap();
            let redacted = fs::read_to_string(&output).unwrap();
            assert!(
                !redacted.contains("password")
                    && !redacted.contains("secret")
                    && !redacted.contains("dpapi:")
            );
            export(&config, &output, format, true).unwrap();
            assert!(fs::read_to_string(&output).unwrap().contains("secret"));
            let mut restored = AppConfig::default();
            import(&mut restored, &output, format).unwrap();
            assert_eq!(restored.connections[0].password().unwrap(), "secret");
        }
    }
}
