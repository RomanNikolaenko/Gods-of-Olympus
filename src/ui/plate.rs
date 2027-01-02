//! Мармурові плити, таблички та лаврові гілки.

use bevy::{
    prelude::*,
    ui::{UiTransform, VisualBox},
};

use super::{
    text::heading,
    theme::{TEXTURE_SCALE, centered},
};

const PLATE: Color = Color::srgb(0.93, 0.93, 0.93);
const GOLDEN_TINT: Color = Color::srgb(1.0, 0.84, 0.52);

/// Мармурова плита, кути якої не розтягуються.
pub fn plate(assets: &AssetServer) -> ImageNode {
    ImageNode::new(assets.load("images/ui/plate.webp"))
        .with_mode(NodeImageMode::Sliced(TextureSlicer {
            border: BorderRect::all(16.0 * TEXTURE_SCALE),
            max_corner_scale: 1.0 / TEXTURE_SCALE,
            ..default()
        }))
        .with_visual_box(VisualBox::BorderBox)
        .with_color(PLATE)
}

/// Табличка з назвою. `padding` — відступ напису від боків.
pub fn title_plate(
    assets: &AssetServer,
    label: &str,
    height: Val,
    padding: f32,
) -> impl Bundle + use<> {
    (
        plate(assets),
        Node {
            height,
            flex_shrink: 0.0,
            padding: UiRect::axes(px(padding), px(0)),
            ..centered()
        },
        children![heading(assets, label, 14.0)],
    )
}

/// Табличка посеред смуги з меандром, на всю ширину екрана `Frame::Wide`.
pub fn banner(assets: &AssetServer, label: &str, golden: bool) -> impl Bundle + use<> {
    (
        Node {
            height: px(30),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![
            (
                ImageNode::new(assets.load("images/ui/meander.webp"))
                    .with_mode(NodeImageMode::Stretch)
                    .with_color(if golden { GOLDEN_TINT } else { Color::WHITE }),
                // Разом із тінню, що виходить за межі самої смуги.
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-8.2),
                    top: px(-16),
                    width: px(664.4),
                    height: px(54),
                    ..default()
                },
            ),
            title_plate(assets, label, auto(), 28.0),
        ],
    )
}

/// Лаврова гілка біля лівого або, дзеркально, правого краю.
pub fn laurel(
    assets: &AssetServer,
    mirrored: bool,
    height: f32,
    side: Val,
    top: Val,
) -> impl Bundle + use<> {
    let (left, right) = match mirrored {
        false => (side, auto()),
        true => (auto(), side),
    };
    (
        ImageNode::new(assets.load("images/ui/laurel.webp")),
        UiTransform::from_scale(Vec2::new(if mirrored { -1.0 } else { 1.0 }, 1.0)),
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            left,
            right,
            top,
            width: px(height * 60.0 / 110.0),
            height: px(height),
            ..default()
        },
    )
}

/// Пара гілок обабіч вузла. Якщо `top` — `auto()`, вони стоять посередині його висоти.
pub fn laurels(assets: &AssetServer, height: f32, side: Val, top: Val) -> impl Bundle + use<> {
    (
        // Гілки лежать над вмістом вузла, але коліщатко й кліки належать йому.
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            laurel(assets, false, height, side, top),
            laurel(assets, true, height, side, top),
        ],
    )
}
