use global_hotkey::{GlobalHotKeyManager, hotkey::HotKey};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const DEFAULT: &str = if cfg!(target_os = "macos") {
    "Cmd+Shift+Space"
} else {
    "Ctrl+Shift+Space"
};

fn parse(input: &str) -> Option<HotKey> {
    let mut parts = input.split('+').collect::<Vec<_>>();
    let key = parts.pop()?;
    if key != "Space" && !(key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric()) {
        return None;
    }
    if !parts
        .iter()
        .any(|key| matches!(*key, "Ctrl" | "Alt" | "Cmd"))
        || parts.iter().enumerate().any(|(i, key)| {
            !matches!(*key, "Ctrl" | "Alt" | "Shift" | "Cmd") || parts[..i].contains(key)
        })
    {
        return None;
    }
    input.parse().ok()
}

pub struct Shortcut {
    manager: Option<GlobalHotKeyManager>,
    active: Option<HotKey>,
    display: String,
    file: PathBuf,
}

impl Shortcut {
    pub fn new(file: PathBuf) -> Self {
        let display = fs::read_to_string(&file)
            .ok()
            .filter(|value| parse(value).is_some())
            .unwrap_or_else(|| DEFAULT.to_owned());
        let manager = GlobalHotKeyManager::new().ok();
        let active = parse(&display)
            .filter(|key| manager.as_ref().is_some_and(|m| m.register(*key).is_ok()));
        Self {
            manager,
            active,
            display,
            file,
        }
    }

    pub fn matches(&self, id: u32) -> bool {
        self.active.is_some_and(|key| key.id() == id)
    }

    pub fn platform(&self, quick: bool) -> Value {
        json!({
            "os":std::env::consts::OS,
            "hotkey":self.display,
            "quick":quick,
            "hotkeyError":self.active.is_none()
        })
    }

    pub fn update(&mut self, value: &str) -> Result<(), String> {
        let manager = self
            .manager
            .as_ref()
            .ok_or("Сочетания клавиш недоступны.")?;
        let key = parse(value).ok_or("Проверьте сочетание клавиш.")?;
        if self.active == Some(key) {
            return Ok(());
        }
        manager
            .register(key)
            .map_err(|_| "Сочетание занято. Выберите другое.")?;
        if fs::write(&self.file, value).is_err() {
            let _ = manager.unregister(key);
            return Err("Не удалось сохранить сочетание.".into());
        }
        if let Some(old) = self.active.replace(key) {
            let _ = manager.unregister(old);
        }
        self.display = value.to_owned();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_grammar() {
        for value in [DEFAULT, "Cmd+Shift+Space", "Alt+7", "Ctrl+Alt+V"] {
            assert!(parse(value).is_some(), "{value}");
        }
        for value in [
            "V",
            "Shift+C",
            "Alt+Alt+V",
            "Ctrl+",
            "Ctrl+Enter",
            "Alt+F4",
            "Ctrl+V+A",
        ] {
            assert!(parse(value).is_none(), "{value}");
        }
    }
}
