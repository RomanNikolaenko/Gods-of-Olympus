//! Попап-запитання перед видаленням.

use bevy::{prelude::*, ui_widgets::Activate};

use super::{
    button::{Key, KeyButton},
    dialog::{self, CloseButton, POPUP_BACKDROP_ALPHA, POPUP_Z},
    plate::plate,
    text::{centered_text, heading, text},
};

pub fn plugin(app: &mut App) {
    app.add_observer(on_confirm);
}

/// Кнопка «Видалити».
#[derive(Component)]
struct ConfirmButton;

/// Що зробити, коли гравець погодився.
#[derive(Component)]
struct OnConfirm(Box<dyn Fn(&mut Commands) + Send + Sync>);

/// Видалене не повернути, тому спершу перепитуємо. Попап закривається сам,
/// а `action` виконується, лише якщо натиснуто «Видалити».
pub fn spawn_confirm(
    commands: &mut Commands,
    assets: &AssetServer,
    title: &str,
    details: &str,
    note: &str,
    action: impl Fn(&mut Commands) + Send + Sync + 'static,
) {
    commands.spawn((
        dialog::root(POPUP_BACKDROP_ALPHA, POPUP_Z),
        OnConfirm(Box::new(action)),
        children![(
            plate(assets),
            Node {
                width: px(480),
                padding: UiRect::axes(px(24), px(22)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(4),
                ..default()
            },
            children![
                heading(assets, title, 26.0),
                centered_text(assets, details, 16.0),
                text(assets, note, 16.0),
                (
                    Node {
                        margin: UiRect::top(px(16)),
                        column_gap: px(16),
                        ..default()
                    },
                    children![
                        (
                            CloseButton,
                            KeyButton::new(Key::Esc, "СКАСУВАТИ").build(assets)
                        ),
                        (
                            ConfirmButton,
                            KeyButton::new(Key::Enter, "ВИДАЛИТИ")
                                .danger()
                                .build(assets)
                        ),
                    ],
                ),
            ],
        )],
    ));
}

fn on_confirm(
    activate: On<Activate>,
    buttons: Query<(), With<ConfirmButton>>,
    parents: Query<&ChildOf>,
    popups: Query<&OnConfirm>,
    mut commands: Commands,
) {
    if !buttons.contains(activate.entity) {
        return;
    }
    let popup = parents.root_ancestor(activate.entity);
    if let Ok(action) = popups.get(popup) {
        dialog::close(&mut commands, popup);
        action.0(&mut commands);
    }
}
