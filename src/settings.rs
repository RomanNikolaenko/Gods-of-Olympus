//! Налаштування гри: збереження на диску та застосування.

use std::{
    fs, io, thread,
    time::{Duration, Instant},
};

use bevy::{
    audio::{GlobalVolume, Volume},
    light::DirectionalLightShadowMap,
    prelude::*,
    window::{Monitor, MonitorSelection, PresentMode, PrimaryMonitor, WindowMode, WindowResized},
};
use serde::{Deserialize, Serialize};

use crate::saves::{data_dir, write_json};

const FILE: &str = "settings.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Low,
    Medium,
    High,
    Ultra,
}

impl Level {
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];
}

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Розмір вікна у пікселях екрана.
    pub resolution: UVec2,
    pub fullscreen: bool,
    pub quality: Level,
    pub vsync: bool,
    /// Найбільша кількість кадрів за секунду; 0 — без обмеження.
    pub fps_limit: u32,
    /// Для майбутніх текстур: у нинішній сцені їх ще немає.
    pub textures: Level,
    pub shadows: Level,
    /// Для майбутньої води: у нинішній сцені її ще немає.
    pub water: Level,
    /// Гучність у відсотках.
    pub volume: u32,
    pub music: u32,
    pub effects: u32,
    /// Швидкість камери у відсотках.
    pub camera_speed: u32,
    pub save_on_exit: bool,
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            resolution: UVec2::new(1600, 900),
            fullscreen: false,
            quality: Level::High,
            vsync: true,
            fps_limit: 0,
            textures: Level::High,
            shadows: Level::High,
            water: Level::High,
            volume: 100,
            music: 80,
            effects: 100,
            camera_speed: 100,
            save_on_exit: true,
            check_updates: true,
        }
    }
}

impl Settings {
    /// Читає налаштування. Відсутній або пошкоджений файл замінюють типові значення.
    pub fn read() -> Self {
        match fs::read(data_dir().join(FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn write(&self) -> io::Result<()> {
        write_json(&data_dir(), FILE, self)
    }

    pub fn set_quality(&mut self, level: Level) {
        self.quality = level;
        self.textures = level;
        self.shadows = level;
        self.water = level;
    }

    /// Чи всі складові відповідають загальній якості.
    pub fn is_preset(&self) -> bool {
        [self.textures, self.shadows, self.water] == [self.quality; 3]
    }

    pub fn window_mode(&self) -> WindowMode {
        match self.fullscreen {
            true => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            false => WindowMode::Windowed,
        }
    }

    pub fn present_mode(&self) -> PresentMode {
        match self.vsync {
            true => PresentMode::AutoVsync,
            false => PresentMode::AutoNoVsync,
        }
    }

    pub fn msaa(&self) -> Msaa {
        match self.quality {
            Level::Low => Msaa::Off,
            _ => Msaa::Sample4,
        }
    }

    fn shadow_map_size(&self) -> usize {
        match self.shadows {
            Level::Low | Level::Medium => 1024,
            Level::High => 2048,
            Level::Ultra => 4096,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (apply_size.run_if(on_first_resize), apply_changes)
            .chain()
            .run_if(resource_exists::<Settings>),
    )
    .add_systems(Last, limit_fps);
}

/// Вікно щойно створене: лише тепер відомий масштаб екрана.
fn on_first_resize(mut done: Local<bool>, resized: MessageReader<WindowResized>) -> bool {
    let first = !*done && !resized.is_empty();
    *done |= first;
    first
}

fn apply_size(
    settings: Res<Settings>,
    monitor: Query<&Monitor, With<PrimaryMonitor>>,
    mut window: Single<&mut Window>,
) {
    if settings.fullscreen {
        return;
    }
    let mut size = settings.resolution;
    if let Ok(monitor) = monitor.single() {
        size = size.min(UVec2::new(monitor.physical_width, monitor.physical_height));
    }
    if window.physical_size() != size {
        window.resolution.set_physical_resolution(size.x, size.y);
    }
}

fn apply_changes(
    settings: Res<Settings>,
    mut previous: Local<Option<Settings>>,
    mut commands: Commands,
    mut window: Single<&mut Window>,
) {
    if !settings.is_changed() {
        return;
    }
    if window.mode != settings.window_mode() {
        window.mode = settings.window_mode();
    }
    if window.present_mode != settings.present_mode() {
        window.present_mode = settings.present_mode();
    }
    commands.insert_resource(GlobalVolume::new(Volume::Linear(
        settings.volume as f32 / 100.0,
    )));
    commands.insert_resource(DirectionalLightShadowMap {
        size: settings.shadow_map_size(),
    });
    // Розмір, який гравець сам надав вікну, змінюємо лише на його прохання.
    let window_changed = previous.as_ref().is_some_and(|old| {
        old.resolution != settings.resolution || old.fullscreen != settings.fullscreen
    });
    if window_changed {
        commands.run_system_cached(apply_size);
    }
    *previous = Some(settings.clone());
}

fn limit_fps(settings: Res<Settings>, mut last: Local<Option<Instant>>) {
    if settings.fps_limit > 0
        && let Some(last) = *last
    {
        let frame = Duration::from_secs_f64(1.0 / settings.fps_limit as f64);
        thread::sleep(frame.saturating_sub(last.elapsed()));
    }
    *last = Some(Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_keep_their_defaults() {
        let read: Settings = serde_json::from_str(r#"{"vsync": false, "old_field": 1}"#).unwrap();
        let expected = Settings {
            vsync: false,
            ..default()
        };
        assert_eq!(read, expected);
        let json = serde_json::to_string(&expected).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), expected);
    }
}
