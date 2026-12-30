use crate::platform;
use serde_json::Value;
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    window::Window,
};

pub const START: LogicalSize<u32> = LogicalSize::new(438, 450);
const NORMAL: LogicalSize<u32> = LogicalSize::new(920, 640);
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

pub struct Layout {
    current: Option<Mode>,
    main_size: LogicalSize<u32>,
    auth_height: u32,
    main_maximized: bool,
}

impl Layout {
    pub fn new(window: &Window) -> Self {
        let mut layout = Self {
            current: None,
            main_size: NORMAL,
            auth_height: START.height,
            main_maximized: false,
        };
        layout.locked(window);
        layout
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
        if self.current == Some(Mode::Main) {
            self.main_maximized = window.is_maximized();
            if !self.main_maximized {
                self.main_size = window.inner_size().to_logical(window.scale_factor());
            }
        }
        self.current = Some(mode);
        if window.is_maximized() {
            window.set_maximized(false);
        }
        let desired = match mode {
            Mode::Main => self.main_size,
            Mode::Quick => QUICK,
            Mode::Auth(height) => LogicalSize::new(START.width, height),
        };
        let Some(monitor) = window
            .current_monitor()
            .or_else(|| window.primary_monitor())
        else {
            window.set_inner_size(desired);
            return;
        };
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
        if mode == Mode::Main && self.main_maximized {
            window.set_maximized(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
