//! Головне меню: назва гри та кнопки-стрічки.
//!
//! Розміри в `px` — це одиниці макета заввишки 756; під вікно їх масштабує `UiScale`.

use bevy::{
    input_focus::{InputFocus, tab_navigation::TabGroup},
    prelude::*,
    ui_widgets::Activate,
};

use super::{
    heroes, saves,
    settings::{self, CurrentMonitor},
};
use crate::{
    GameState,
    saves::AUTOSAVE,
    settings::Settings,
    ui::{dialog::Underlay, fullscreen, ribbon_button, spawn_backdrop},
};

const SHADE: Color = Color::srgba(0.03, 0.05, 0.08, 0.5);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameState::MainMenu), spawn_menu)
        .add_observer(on_activate);
}

#[derive(Component, Clone, Copy)]
enum MenuAction {
    NewGame,
    Load,
    Settings,
    Quit,
    /// Лише для розробки: у релізній збірці цієї кнопки немає.
    #[cfg(debug_assertions)]
    Restart,
}

fn spawn_menu(mut commands: Commands, assets: Res<AssetServer>, mut focus: ResMut<InputFocus>) {
    focus.clear();
    spawn_backdrop(&mut commands, &assets, GameState::MainMenu)
        .with_children(|root| spawn_content(root, &assets));
}

/// Назва гри та кнопки в отворі рамки.
fn spawn_content(root: &mut ChildSpawnerCommands, assets: &AssetServer) {
    root.spawn((
        Underlay,
        TabGroup::new(0),
        Node {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..fullscreen()
        },
        // М'яке затемнення, щоб напис не губився на тлі міста.
        BackgroundGradient::from(RadialGradient {
            shape: RadialGradientShape::Ellipse(px(340), px(270)),
            stops: vec![
                ColorStop::new(SHADE, percent(0)),
                ColorStop::new(SHADE.with_alpha(0.4), percent(50)),
                ColorStop::new(SHADE.with_alpha(0.0), percent(100)),
            ],
            ..default()
        }),
    ))
    .with_children(|content| {
        content.spawn((
            ImageNode::new(assets.load("images/ui/title.webp")),
            Node {
                width: px(300),
                height: px(141),
                margin: UiRect::bottom(px(8)),
                ..default()
            },
        ));

        for (label, action) in [
            ("НОВА ГРА", MenuAction::NewGame),
            ("ЗАВАНТАЖЕННЯ", MenuAction::Load),
            ("НАЛАШТУВАННЯ", MenuAction::Settings),
            ("ВИЙТИ", MenuAction::Quit),
            #[cfg(debug_assertions)]
            ("ПЕРЕЗАВАНТАЖИТИ", MenuAction::Restart),
        ] {
            content.spawn((action, ribbon_button(assets, label, 300.0)));
        }
    });
}

fn on_activate(
    activate: On<Activate>,
    actions: Query<&MenuAction>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    settings: Res<Settings>,
    monitor: CurrentMonitor,
    mut images: ResMut<Assets<Image>>,
    mut exit: MessageWriter<AppExit>,
) {
    match actions.get(activate.entity) {
        Ok(MenuAction::NewGame) => {
            heroes::open(&mut commands, &assets, AUTOSAVE, None);
        }
        Ok(MenuAction::Load) => {
            saves::open(&mut commands, &assets, &mut images);
        }
        Ok(MenuAction::Settings) => {
            settings::open(&mut commands, &assets, &settings, monitor.single().ok());
        }
        Ok(MenuAction::Quit) => {
            exit.write(AppExit::Success);
        }
        #[cfg(debug_assertions)]
        Ok(MenuAction::Restart) => {
            let started =
                std::env::current_exe().and_then(|game| std::process::Command::new(game).spawn());
            match started {
                Ok(_) => _ = exit.write(AppExit::Success),
                Err(error) => error!("не вдалося перезапустити гру: {error}"),
            }
        }
        Err(_) => {}
    }
}
