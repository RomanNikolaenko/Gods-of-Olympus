//! Великі екрани: табличка з назвою та «храм» із колонами навколо вмісту.

use bevy::prelude::*;

use super::{
    dialog::{self, BACKDROP_ALPHA, Dialog, Underlay, WINDOW_Z},
    plate::{laurels, plate},
    text::{heading, text},
};

pub fn plugin(app: &mut App) {
    app.add_observer(on_screen_close);
}

/// Екран на місці головного меню: назва й кнопки меню під ним ховаються.
#[derive(Component)]
pub struct Screen;

fn on_screen_close(
    closed: On<Remove<Dialog>>,
    dialogs: Query<Entity, With<Dialog>>,
    mut content: Query<&mut Visibility, With<Underlay>>,
) {
    if dialogs.iter().any(|dialog| dialog != closed.entity) {
        return;
    }
    for mut visibility in &mut content {
        *visibility = Visibility::Inherited;
    }
}

/// Мармуровий «храм» навколо вмісту екрана.
#[derive(Clone, Copy, PartialEq)]
pub enum Frame {
    Narrow,
    Wide,
    /// Ліворуч місце для списку між колонами, праворуч — для ілюстрації та опису.
    /// Вміст розставляється від лівого верхнього кута всього храму.
    Adventure,
}

impl Frame {
    fn image(self) -> &'static str {
        match self {
            Self::Narrow => "images/ui/temple.webp",
            Self::Wide => "images/ui/temple_wide.webp",
            Self::Adventure => "images/ui/adventure.webp",
        }
    }

    fn width(self) -> f32 {
        match self {
            Self::Narrow => 664.0,
            Self::Wide | Self::Adventure => 772.0,
        }
    }
}

/// Створює екран і повертає його корінь та місце для вмісту між колонами.
pub fn spawn_screen(
    commands: &mut Commands,
    assets: &AssetServer,
    title: &str,
    subtitle: &str,
    frame: Frame,
) -> (Entity, Entity) {
    let width = frame.width();
    let (sides, top, bottom) = match frame {
        Frame::Adventure => (0.0, 0.0, 0.0),
        // Нижній ряд кнопок лежить у поясі між постаментами.
        _ => (62.0, 47.0, 12.0),
    };
    let mut body = Entity::PLACEHOLDER;
    let root = commands
        .spawn((dialog::root(BACKDROP_ALPHA, WINDOW_Z), Screen))
        .with_children(|root| {
            root.spawn((
                plate(assets),
                Node {
                    width: px(480),
                    height: px(84),
                    margin: UiRect::bottom(px(34)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    heading(assets, title, 28.0),
                    text(assets, subtitle, 16.0),
                    laurels(assets, 100.0, px(-32), px(-6)),
                ],
            ));
            root.spawn(Node {
                width: px(width),
                height: px(492),
                ..default()
            })
            .with_children(|temple| {
                temple.spawn((
                    ImageNode::new(assets.load(frame.image())).with_mode(NodeImageMode::Stretch),
                    Node {
                        position_type: PositionType::Absolute,
                        // Завитки над карнизом і тінь виходять за межі храму.
                        left: px(-8),
                        top: px(-18),
                        width: px(width + 16.0),
                        height: px(520),
                        ..default()
                    },
                ));
                temple.spawn((
                    ImageNode::new(assets.load("images/ui/medallion.webp")),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px((width - 53.0) / 2.0),
                        top: px(-16.5),
                        width: px(53),
                        height: px(53),
                        ..default()
                    },
                ));
                body = temple
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: px(sides),
                        right: px(sides),
                        top: px(top),
                        bottom: px(bottom),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    })
                    .id();
            });
        })
        .id();
    (root, body)
}
