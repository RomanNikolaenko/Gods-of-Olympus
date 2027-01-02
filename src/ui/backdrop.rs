//! Тло гри: картинка в мармуровій рамці та масштаб макета під вікно.

use bevy::{prelude::*, ui::UiTransform};

use super::theme::{TEXTURE_SCALE, fullscreen};
use crate::GameState;

/// Найменший екран, на який розраховано макет.
const DESIGN_SIZE: Vec2 = Vec2::new(880.0, 756.0);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (fit_background, fit_layout));
}

#[derive(Component)]
struct Background;

/// Камера й фонова картинка в мармуровій рамці, які існують, доки триває `state`.
pub fn spawn_backdrop<'a>(
    commands: &'a mut Commands,
    assets: &AssetServer,
    state: GameState,
) -> EntityCommands<'a> {
    commands.spawn((Camera2d, DespawnOnExit(state)));
    let mut root = commands.spawn((
        DespawnOnExit(state),
        Background,
        ImageNode::new(assets.load("images/menu_background.webp"))
            .with_mode(NodeImageMode::Stretch),
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
    ));
    root.with_children(|root| spawn_frame(root, assets));
    root
}

/// Мармурова рамка екрана: половини з колонами й рельєфи посередині.
fn spawn_frame(root: &mut ChildSpawnerCommands, assets: &AssetServer) {
    frame_halves(root, assets);
    for (image, height, align_items) in [
        ("images/ui/relief_top.webp", 43.0, AlignItems::FlexStart),
        ("images/ui/relief_bottom.webp", 42.0, AlignItems::FlexEnd),
    ] {
        root.spawn((
            Node {
                justify_content: JustifyContent::Center,
                align_items,
                ..fullscreen()
            },
            children![(
                ImageNode::new(assets.load(image)),
                Node {
                    width: px(158),
                    height: px(height),
                    ..default()
                },
            )],
        ));
    }
}

/// Дві дзеркальні половини рамки з колонами.
fn frame_halves(root: &mut ChildSpawnerCommands, assets: &AssetServer) {
    // Кути й колони зберігають форму, а меандр і канелюри повторюються плиткою.
    let slices = NodeImageMode::Sliced(TextureSlicer {
        border: BorderRect {
            min_inset: Vec2::new(46.5, 91.5) * TEXTURE_SCALE,
            max_inset: Vec2::new(0.0, 70.5) * TEXTURE_SCALE,
        },
        sides_scale_mode: SliceScaleMode::Tile {
            stretch_value: 1.0 / TEXTURE_SCALE,
        },
        max_corner_scale: 1.0 / TEXTURE_SCALE,
        ..default()
    });

    for mirrored in [false, true] {
        // Відступ від свого краю: лівого або, для дзеркальної половини, правого.
        let at_edge = |node: Node| match mirrored {
            false => Node {
                left: px(0),
                ..node
            },
            true => Node {
                right: px(0),
                ..node
            },
        };
        root.spawn((
            ImageNode::new(assets.load("images/ui/frame.webp")).with_mode(slices.clone()),
            // `flip_x` не переставляє межі 9-slice, тому дзеркалимо весь вузол.
            UiTransform::from_scale(Vec2::new(if mirrored { -1.0 } else { 1.0 }, 1.0)),
            at_edge(Node {
                width: percent(50),
                height: percent(100),
                position_type: PositionType::Absolute,
                ..default()
            }),
        ));
    }
}

/// Найбільша центрована частина картинки з пропорціями вікна
/// (як `background-size: cover` у CSS).
pub fn cover_rect(image: Vec2, window: Vec2) -> Rect {
    let scale = (window / image).max_element();
    Rect::from_center_size(image / 2.0, window / scale)
}

fn fit_background(
    window: Single<&Window>,
    images: Res<Assets<Image>>,
    mut backgrounds: Query<&mut ImageNode, With<Background>>,
) {
    let size = window.size();
    // У згорнутого вікна нульовий розмір.
    if size.min_element() <= 0.0 {
        return;
    }
    for mut background in &mut backgrounds {
        let Some(image) = images.get(&background.image) else {
            continue;
        };
        let rect = Some(cover_rect(image.size_f32(), size));
        if background.rect != rect {
            background.rect = rect;
        }
    }
}

/// Масштабує макет під вікно.
fn fit_layout(window: Single<&Window>, mut ui_scale: ResMut<UiScale>) {
    let scale = (window.size() / DESIGN_SIZE).min_element();
    if scale > 0.0 && ui_scale.0 != scale {
        ui_scale.0 = scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_rect_crops_without_distortion() {
        let image = Vec2::new(2000.0, 1000.0);
        for window in [
            Vec2::new(1280.0, 720.0),
            Vec2::new(3440.0, 1440.0),
            Vec2::new(600.0, 900.0),
        ] {
            let rect = cover_rect(image, window);
            let ratio = |v: Vec2| v.x / v.y;
            assert!((ratio(rect.size()) - ratio(window)).abs() < 1e-3);
            assert!(rect.center().abs_diff_eq(image / 2.0, 1e-2));
            assert!(rect.min.min_element() >= -1e-2);
            assert!(rect.max.x <= image.x + 1e-2 && rect.max.y <= image.y + 1e-2);
        }
    }
}
