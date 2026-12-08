use crate::model::{AppConfig, Connection};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn current_user() -> Result<Self> {
        let app_data = std::env::var_os("APPDATA").context("无法定位 APPDATA")?;
        Ok(Self::new(
            PathBuf::from(app_data)
                .join("rust-remote")
                .join("config.json"),
        ))
    }

    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<AppConfig> {
        match fs::read(&self.path) {
            Ok(data) => Ok(serde_json::from_slice(&data).context("配置文件格式无效")?),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let config = AppConfig::default();
                if atomic_create(&self.path, &serde_json::to_vec_pretty(&config)?)? {
                    Ok(config)
                } else {
                    Ok(serde_json::from_slice(&fs::read(&self.path)?)
                        .context("配置文件格式无效")?)
                }
            }
            Err(err) => Err(err.into()),
        }
    }

    pub fn save(&self, config: &AppConfig) -> Result<()> {
        atomic_write(&self.path, &serde_json::to_vec_pretty(config)?).context("无法保存配置")
    }

    pub fn change<T>(
        &self,
        config: &mut AppConfig,
        update: impl FnOnce(&mut AppConfig) -> Result<T>,
    ) -> Result<T> {
        let mut next = config.clone();
        let value = update(&mut next)?;
        self.save(&next)?;
        *config = next;
        Ok(value)
    }
}

pub(crate) fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    prepared_file(path, data)?.persist(path)?;
    Ok(())
}

pub(crate) fn atomic_create(path: &Path, data: &[u8]) -> Result<bool> {
    match prepared_file(path, data)?.persist_noclobber(path) {
        Ok(_) => Ok(true),
        Err(err) if err.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(err) => Err(err.into()),
    }
}

pub(crate) fn prepared_file(path: &Path, data: &[u8]) -> Result<tempfile::NamedTempFile> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::Builder::new()
        .prefix(path.file_name().context("无效文件路径")?)
        .suffix(".tmp")
        .tempfile_in(parent)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    Ok(file)
}

pub fn add_group(config: &mut AppConfig, name: &str) -> Result<()> {
    let name = name.trim();
    ensure!(!name.is_empty(), "请输入分组名称");
    ensure!(!config.groups.iter().any(|g| g == name), "分组已存在");
    config.groups.push(name.into());
    Ok(())
}

pub fn rename_group(config: &mut AppConfig, old: &str, new: &str) -> Result<()> {
    let new = new.trim();
    let index = config
        .groups
        .iter()
        .position(|g| g == old)
        .context("分组不存在")?;
    if old == new {
        return Ok(());
    }
    ensure!(!new.is_empty(), "请输入分组名称");
    ensure!(!config.groups.iter().any(|g| g == new), "分组已存在");
    config.groups[index] = new.into();
    for c in &mut config.connections {
        if c.group.as_deref() == Some(old) {
            c.group = Some(new.into());
        }
    }
    Ok(())
}

pub fn delete_group(config: &mut AppConfig, name: &str) {
    config.groups.retain(|g| g != name);
    for c in &mut config.connections {
        if c.group.as_deref() == Some(name) {
            c.group = None;
        }
    }
}

pub fn upsert(config: &mut AppConfig, mut connection: Connection) -> Result<()> {
    connection.validate()?;
    connection.group = connection
        .group
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned);
    if let Some(group) = &connection.group
        && !config.groups.contains(group)
    {
        add_group(config, group)?;
    }
    if let Some(existing) = config
        .connections
        .iter_mut()
        .find(|c| c.id == connection.id)
    {
        *existing = connection;
    } else {
        config.connections.push(connection);
    }
    Ok(())
}

pub fn delete(config: &mut AppConfig, id: &str) {
    config.connections.retain(|c| c.id != id);
}

pub fn toggle_pin(config: &mut AppConfig, id: &str) -> Result<()> {
    let entry = config
        .connections
        .iter_mut()
        .find(|c| c.id == id)
        .context("连接不存在")?;
    entry.pinned = !entry.pinned;
    Ok(())
}

pub fn visible<'a>(config: &'a AppConfig, group: Option<&str>, query: &str) -> Vec<&'a Connection> {
    let query = query.trim().to_lowercase();
    let mut results: Vec<_> = config
        .connections
        .iter()
        .filter(|c| {
            group.is_none_or(|g| c.group.as_deref() == Some(g))
                && [&c.name, &c.address, &c.username, &c.note]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
        })
        .collect();
    results.sort_by_key(|c| !c.pinned);
    results
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Insertion {
    Before,
    After,
}

pub fn reorder(
    config: &mut AppConfig,
    shown: &[String],
    from: &str,
    to: &str,
    insertion: Insertion,
) -> Result<()> {
    let source = config
        .connections
        .iter()
        .find(|c| c.id == from)
        .context("连接不存在")?;
    let slots: Vec<_> = config
        .connections
        .iter()
        .enumerate()
        .filter_map(|(index, c)| {
            (c.pinned == source.pinned && shown.contains(&c.id)).then_some(index)
        })
        .collect();
    let mut entries: Vec<_> = slots
        .iter()
        .map(|&i| config.connections[i].clone())
        .collect();
    let source_index = entries
        .iter()
        .position(|c| c.id == from)
        .context("连接不在当前筛选范围")?;
    ensure!(entries.iter().any(|c| c.id == to), "只能在同一区段内排序");
    if from == to {
        return Ok(());
    }
    let source = entries.remove(source_index);
    let target_index = entries
        .iter()
        .position(|c| c.id == to)
        .context("排序目标不存在")?;
    entries.insert(
        target_index + usize::from(matches!(insertion, Insertion::After)),
        source,
    );
    for (slot, entry) in slots.into_iter().zip(entries) {
        config.connections[slot] = entry;
    }
    Ok(())
}

pub fn move_one(config: &mut AppConfig, shown: &[String], id: &str, down: bool) -> Result<()> {
    let Some(index) = shown.iter().position(|s| s == id) else {
        return Ok(());
    };
    let target = if down {
        shown.get(index + 1)
    } else {
        index.checked_sub(1).and_then(|i| shown.get(i))
    };
    if let Some(target) = target {
        let find = |id: &str| {
            config
                .connections
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.pinned)
        };
        if find(id) == find(target) {
            reorder(
                config,
                shown,
                id,
                target,
                if down {
                    Insertion::After
                } else {
                    Insertion::Before
                },
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_save_leaves_live_configuration_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path().join("config.json"));
        let mut current = store.load().unwrap();
        let original = fs::read(&store.path).unwrap();
        let locked_file = std::os::windows::fs::OpenOptionsExt::share_mode(
            fs::OpenOptions::new().read(true),
            1, // FILE_SHARE_READ, without FILE_SHARE_DELETE
        )
        .open(&store.path)
        .unwrap();
        assert!(
            store
                .change(&mut current, |config| add_group(config, "Work"))
                .is_err()
        );
        assert!(current.groups.is_empty());
        assert_eq!(fs::read(&store.path).unwrap(), original);
        drop(locked_file);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn persistence_and_filtered_order() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path().join("config.json"));
        let mut config = store.load().unwrap();
        store
            .change(&mut config, |config| {
                for (id, group) in [("a", "work"), ("b", "home"), ("c", "work"), ("d", "work")] {
                    upsert(
                        config,
                        Connection {
                            id: id.into(),
                            name: id.into(),
                            address: "server".into(),
                            group: Some(group.into()),
                            ..Connection::default()
                        },
                    )?;
                }
                toggle_pin(config, "d")?;
                let shown: Vec<_> = visible(config, Some("work"), "")
                    .iter()
                    .map(|c| c.id.clone())
                    .collect();
                assert_eq!(shown, ["d", "a", "c"]);
                assert!(reorder(config, &shown, "a", "d", Insertion::Before).is_err());
                move_one(config, &shown, "a", false)?;
                move_one(config, &shown, "a", true)?;
                assert_eq!(
                    config
                        .connections
                        .iter()
                        .map(|c| c.id.as_str())
                        .collect::<Vec<_>>(),
                    ["c", "b", "a", "d"]
                );
                reorder(config, &shown, "a", "c", Insertion::Before)?;
                let mut edited = config.connections[0].clone();
                edited.note = "edited".into();
                upsert(config, edited)?;
                toggle_pin(config, "d")?;
                assert_eq!(visible(config, None, "edited")[0].id, "a");
                rename_group(config, "work", "office")?;
                delete(config, "d");
                delete_group(config, "home");
                Ok(())
            })
            .unwrap();
        let config = store.load().unwrap();
        assert_eq!(config.groups, ["office"]);
        assert_eq!(
            visible(&config, Some("office"), "")
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert!(config.connections[1].group.is_none());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
