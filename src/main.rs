#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adventures;
mod game;
mod heroes;
#[cfg(windows)]
mod icon;
mod saves;
mod screens;
mod settings;
mod ui;

use bevy::{prelude::*, render::RenderPlugin};

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum GameState {
    #[default]
    Loading,
    MainMenu,
    InGame,
}

fn main() {
    let settings = settings::Settings::read();
    let mut app = App::new();
    // Шейдери готуються до показу кадру, інакше перші екрани були б порожніми.
    let render = RenderPlugin {
        synchronous_pipeline_compilation: true,
        ..default()
    };
    app.add_plugins(DefaultPlugins.set(render).set(WindowPlugin {
        primary_window: Some(Window {
            title: "Gods of Olympus".into(),
            mode: settings.window_mode(),
            present_mode: settings.present_mode(),
            // Вікно покаже екран завантаження, коли той буде повністю намальований.
            visible: false,
            ..default()
        }),
        ..default()
    }))
    .insert_resource(settings)
    .init_state::<GameState>()
    .add_plugins((game::plugin, settings::plugin, ui::plugin, screens::plugin));

    #[cfg(windows)]
    app.add_systems(Startup, icon::set_window_icon);

    app.run();
}
