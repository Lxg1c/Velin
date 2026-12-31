use crate::platform;
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufReader, Read},
    path::{Path, PathBuf},
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    window::Window,
};

pub const START: LogicalSize<u32> = LogicalSize::new(438, 450);
const NORMAL: LogicalSize<u32> = LogicalSize::new(920, 720);
const QUICK: LogicalSize<u32> = LogicalSize::new(460, 480);
pub const MINIMUM: LogicalSize<u32> = LogicalSize::new(300, 280);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Auth(u32),
    Main,
    Quick,
}

impl Mode {
    pub fn from_request(request: &Value) -> Result<Self, String> {
        match request["mode"].as_str() {
            Some("auth") => {
                let height = request["height"]
                    .as_f64()
                    .ok_or("Не указана высота окна.")?;
                Ok(Self::Auth((height.ceil() as u32).max(MINIMUM.height)))
            }
            Some("main") => Ok(Self::Main),
            Some("quick") => Ok(Self::Quick),
            _ => Err("Неизвестный режим окна.".into()),
        }
    }
}

pub struct WorkArea {
    pub origin: PhysicalPosition<i32>,
    pub size: PhysicalSize<u32>,
}

impl WorkArea {
    fn fit(
        &self,
        desired: LogicalSize<u32>,
        scale: f64,
        border: PhysicalSize<u32>,
    ) -> (PhysicalSize<u32>, PhysicalPosition<i32>) {
        let wanted = desired.to_physical::<u32>(scale);
        let available = subtract(self.size, border);
        let inner = PhysicalSize::new(
            wanted.width.min(available.width),
            wanted.height.min(available.height),
        );
        let origin = PhysicalPosition::new(
            self.origin.x + ((available.width - inner.width) / 2) as i32,
            self.origin.y + ((available.height - inner.height) / 2) as i32,
        );
        (inner, origin)
    }
}

fn subtract(a: PhysicalSize<u32>, b: PhysicalSize<u32>) -> PhysicalSize<u32> {
    PhysicalSize::new(
        a.width.saturating_sub(b.width),
        a.height.saturating_sub(b.height),
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct MainWindow {
    size: LogicalSize<u32>,
    maximized: bool,
}

impl MainWindow {
    fn read(file: &Path) -> Option<Self> {
        let reader = fs::File::open(file).ok()?.take(512);
        let value: Value = serde_json::from_reader(BufReader::new(reader)).ok()?;
        let width = u16::try_from(value["width"].as_u64()?).ok()?;
        let height = u16::try_from(value["height"].as_u64()?).ok()?;
        let size = LogicalSize::new(u32::from(width), u32::from(height));
        if size.width < MINIMUM.width || size.height < MINIMUM.height {
            return None;
        }
        Some(Self {
            size,
            maximized: value["maximized"].as_bool()?,
        })
    }

    fn write(self, file: &Path) {
        let value = json!({
            "width": self.size.width,
            "height": self.size.height,
            "maximized": self.maximized,
        });
        // A read-only settings directory must not prevent use of the vault.
        let _ = fs::write(file, value.to_string());
    }
}

pub struct Layout {
    current: Option<Mode>,
    main: MainWindow,
    file: PathBuf,
    last_size: LogicalSize<u32>,
    auth_height: u32,
}

impl Layout {
    fn load(file: PathBuf) -> Self {
        let main = MainWindow::read(&file).unwrap_or(MainWindow {
            size: NORMAL,
            maximized: false,
        });
        Self {
            current: None,
            main,
            file,
            last_size: main.size,
            auth_height: START.height,
        }
    }

    pub fn new(window: &Window, file: PathBuf) -> Self {
        let mut layout = Self::load(file);
        layout.locked(window);
        layout
    }

    pub fn save_main(&mut self, window: &Window) {
        if self.current == Some(Mode::Main)
            && window.is_visible()
            && !window.is_minimized()
            && window.fullscreen().is_none()
        {
            self.remember(
                window.inner_size().to_logical(window.scale_factor()),
                window.is_maximized(),
            );
        }
    }

    fn remember(&mut self, size: LogicalSize<u32>, maximized: bool) {
        let previous = self.main;
        self.main.maximized = maximized;
        if !maximized && size.width >= MINIMUM.width && size.height >= MINIMUM.height {
            // A smaller monitor may have constrained one or both dimensions.
            // Keep each preferred dimension until the user actually changes it.
            if size.width != self.last_size.width {
                self.main.size.width = size.width;
            }
            if size.height != self.last_size.height {
                self.main.size.height = size.height;
            }
            self.last_size = size;
        }
        if self.main != previous {
            self.main.write(&self.file);
        }
    }

    pub fn locked(&mut self, window: &Window) {
        self.apply(window, Mode::Auth(self.auth_height));
    }

    pub fn apply(&mut self, window: &Window, mode: Mode) {
        if let Mode::Auth(height) = mode {
            self.auth_height = height;
        }
        if window.is_minimized() || window.fullscreen().is_some() {
            return;
        }
        if self.current == Some(mode) {
            // A re-render or sync must not undo the user's move or resize.
            return;
        }
        self.save_main(window);
        self.current = Some(mode);
        if window.is_maximized() {
            window.set_maximized(false);
        }
        let desired = match mode {
            Mode::Main => self.main.size,
            Mode::Quick => QUICK,
            Mode::Auth(height) => LogicalSize::new(START.width, height),
        };
        if let Some(monitor) = window
            .current_monitor()
            .or_else(|| window.primary_monitor())
        {
            let area = platform::work_area(&monitor).unwrap_or_else(|| WorkArea {
                origin: monitor.position(),
                size: monitor.size(),
            });
            let border = subtract(window.outer_size(), window.inner_size());
            let (size, origin) = area.fit(desired, window.scale_factor(), border);
            if window.inner_size() != size {
                window.set_inner_size(size);
            }
            window.set_outer_position(origin);
        } else {
            window.set_inner_size(desired);
        }
        if mode == Mode::Main {
            self.last_size = window.inner_size().to_logical(window.scale_factor());
            if self.main.maximized {
                window.set_maximized(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_size_survives_restart_maximization_and_a_smaller_monitor() {
        let dir = std::env::temp_dir().join(format!("velin-layout-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("window.json");
        let mut layout = Layout::load(path.clone());
        assert_eq!(layout.main.size, LogicalSize::new(920, 720));
        layout.remember(NORMAL, false);
        assert!(!path.exists());

        let preferred = LogicalSize::new(1130, 860);
        layout.remember(preferred, false);
        layout.remember(PhysicalSize::new(2560, 1440).to_logical(1.5), true);
        let mut restored = Layout::load(path.clone());
        assert!(restored.main.maximized);
        assert_eq!(restored.main.size, preferred);

        let small = WorkArea {
            origin: PhysicalPosition::new(0, 0),
            size: PhysicalSize::new(1440, 970),
        };
        let (fitted, _) = small.fit(preferred, 1.5, PhysicalSize::new(24, 60));
        restored.last_size = fitted.to_logical(1.5);
        restored.remember(restored.last_size, false);
        assert_eq!(Layout::load(path.clone()).main.size, preferred);
        restored.remember(LogicalSize::new(830, restored.last_size.height), false);
        let loaded = Layout::load(path.clone());
        assert_eq!(loaded.main.size, LogicalSize::new(830, 860));
        assert!(!loaded.main.maximized);

        for invalid in [
            "{",
            r#"{"width":920,"height":0,"maximized":true}"#,
            r#"{"width":4294967297,"height":650,"maximized":true}"#,
            r#"{"width":600,"height":650,"maximized":"true"}"#,
        ] {
            fs::write(&path, invalid).unwrap();
            let fallback = Layout::load(path.clone());
            assert_eq!(fallback.main.size, NORMAL);
            assert!(!fallback.main.maximized);
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn compact_height_is_bounded_and_only_modes_are_exposed() {
        assert_eq!(
            Mode::from_request(&json!({"mode":"auth","height":-1})),
            Ok(Mode::Auth(280))
        );
        assert_eq!(
            Mode::from_request(&json!({"mode":"auth","height":433.5})),
            Ok(Mode::Auth(434))
        );
        assert_eq!(
            Mode::from_request(&json!({"mode":"quick","width":9001,"x":1})),
            Ok(Mode::Quick)
        );
        assert!(Mode::from_request(&json!({"mode":"move"})).is_err());
    }

    #[test]
    fn visible_area_includes_the_native_frame_and_negative_monitor_origins() {
        let area = WorkArea {
            origin: PhysicalPosition::new(-1440, 30),
            size: PhysicalSize::new(1440, 970),
        };
        let frame = PhysicalSize::new(24, 60);
        let (size, origin) = area.fit(START, 1.5, frame);
        assert_eq!(size, PhysicalSize::new(657, 675));
        assert_eq!(origin, PhysicalPosition::new(-1061, 147));
        let (size, origin) = area.fit(LogicalSize::new(438, u32::MAX), 1.5, frame);
        assert_eq!(size.height, 910);
        assert_eq!(origin.y, 30);
    }
}
