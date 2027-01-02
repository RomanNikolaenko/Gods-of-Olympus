//! Спільні кольори, шрифт і дрібні вузли.

use bevy::prelude::*;

pub const BRONZE: Color = Color::srgb(0.36, 0.21, 0.07);
pub const GOLD: Color = Color::srgb(0.62, 0.4, 0.06);
/// Тонкі лінії на мармурі.
pub const LINE: Color = Color::srgba(0.36, 0.21, 0.07, 0.35);
/// Скільки пікселів картинок припадає на одиницю макета.
pub const TEXTURE_SCALE: f32 = 2.0;

pub fn label_font(assets: &AssetServer, size: f32, weight: u16) -> TextFont {
    TextFont {
        font: assets.load("fonts/inter/Inter.ttf").into(),
        font_size: FontSize::Px(size),
        weight: FontWeight(weight),
        ..default()
    }
}

/// Вузол, що накриває весь батьківський.
pub fn fullscreen() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

/// Ряд, вміст якого стоїть посередині.
pub fn centered() -> Node {
    Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

pub fn visible(yes: bool) -> Visibility {
    match yes {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    }
}
