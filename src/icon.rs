//! Іконка вікна й панелі задач. Саме зображення вбудовує у файл гри `build.rs`.

use bevy::{ecs::system::NonSendMarker, prelude::*, window::PrimaryWindow, winit::WINIT_WINDOWS};
use winit::{
    dpi::PhysicalSize,
    platform::windows::{IconExtWindows, WindowExtWindows},
    window::Icon,
};

/// Номер ресурсу, під яким `build.rs` вбудовує іконку.
const ICON_ID: u16 = 1;

pub fn set_window_icon(
    window: Single<Entity, With<PrimaryWindow>>,
    // Вікна winit доступні лише в головному потоці.
    _main_thread: NonSendMarker,
) {
    let icon = |size| Icon::from_resource(ICON_ID, Some(PhysicalSize::new(size, size)));
    let (small, large) = match (icon(32), icon(256)) {
        (Ok(small), Ok(large)) => (small, large),
        (Err(error), _) | (_, Err(error)) => {
            warn!("не вдалося завантажити іконку вікна: {error}");
            return;
        }
    };
    WINIT_WINDOWS.with_borrow(|windows| {
        if let Some(window) = windows.get_window(*window) {
            window.set_window_icon(Some(small));
            window.set_taskbar_icon(Some(large));
        }
    });
}
