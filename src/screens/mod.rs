//! Екрани гри. Кожен складається з компонентів `ui` і додає лише власний вміст та дії.

mod adventures;
mod goals;
mod heroes;
mod loading;
mod menu;
mod saves;
mod settings;
mod stats;
mod update;

use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        loading::plugin,
        menu::plugin,
        settings::plugin,
        saves::plugin,
        heroes::plugin,
        adventures::plugin,
        goals::plugin,
        update::plugin,
        stats::plugin,
    ));
}
