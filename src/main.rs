#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dialog;
mod game;
#[cfg(windows)]
mod icon;
mod loading;
mod menu;
mod save_screen;
mod saves;
mod settings;
mod settings_screen;
mod temple;
mod update;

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
            ..default()
        }),
        ..default()
    }))
    .insert_resource(settings)
    .init_state::<GameState>()
    .add_plugins((
        loading::plugin,
        menu::plugin,
        game::plugin,
        dialog::plugin,
        settings::plugin,
        settings_screen::plugin,
        temple::plugin,
        save_screen::plugin,
        update::plugin,
    ));

    #[cfg(windows)]
    app.add_systems(Startup, icon::set_window_icon);

    app.run();
}
