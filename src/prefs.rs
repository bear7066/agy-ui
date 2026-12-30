//! Local UI state only. Never persist prompts, clipboard bytes or login data.
use serde_json::{json, Value as V};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

pub struct Prefs {
    path: Option<PathBuf>,
    pub data: V,
}

fn read(path: &Path) -> io::Result<V> {
    let data: V = match fs::read(path) {
        Ok(b) => serde_json::from_slice(&b)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => json!({}),
        Err(e) => return Err(e),
    };
    if !data.is_object()
        || ["projects", "keys"]
            .iter()
            .any(|k| !data[*k].is_null() && !data[*k].is_object())
    {
        return Err(io::Error::other("設定格式錯誤"));
    }
    Ok(data)
}

pub fn config_path() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|d| d.join("agy-ui/config.json"))
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            path: None,
            data: json!({}),
        }
    }
}
impl Prefs {
    pub fn load(path: PathBuf) -> io::Result<Self> {
        Ok(Self {
            data: read(&path)?,
            path: Some(path),
        })
    }
    pub fn enabled(&self, key: &str, default: bool) -> bool {
        self.data[key].as_bool().unwrap_or(default)
    }
    pub fn last(&self, cwd: &Path) -> Option<String> {
        self.data["projects"][cwd.to_str()?]["last"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }
    pub fn meta(&self, cwd: &Path, id: &str) -> &V {
        &self.data["projects"][cwd.to_str().unwrap_or("")]["sessions"][id]
    }
    pub fn set(&mut self, keys: &[&str], value: V) -> io::Result<()> {
        let patch = |data: &mut V| -> io::Result<()> {
            let mut slot = data;
            for key in keys {
                if !slot.is_object() && !slot.is_null() {
                    return Err(io::Error::other("保留既有設定，欄位格式不符"));
                }
                slot = &mut slot[*key];
            }
            *slot = value;
            Ok(())
        };
        let Some(path) = &self.path else {
            return patch(&mut self.data);
        };
        fs::create_dir_all(path.parent().unwrap())?;
        if path.is_symlink() {
            return Err(io::Error::other("設定檔為符號連結"));
        }
        // A shared, exclusively-created staging file serializes writes from tmux panes.
        let tmp = path.with_extension("json.updating");
        let mut retries = 10;
        let mut file = loop {
            match fs::OpenOptions::new()
                .mode(0o600)
                .write(true)
                .create_new(true)
                .open(&tmp)
            {
                Ok(f) => break f,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && retries > 0 => {
                    retries -= 1;
                    thread::sleep(Duration::from_millis(10));
                }
                Err(e) => return Err(e),
            }
        };
        let result = (|| {
            let mut data = read(path)?;
            patch(&mut data)?;
            serde_json::to_writer_pretty(&mut file, &data)?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            fs::rename(&tmp, path)?;
            self.data = data;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
