//! Написи.

use bevy::{prelude::*, text::LetterSpacing};

use super::theme::{BRONZE, label_font};

pub fn text(assets: &AssetServer, label: &str, size: f32) -> impl Bundle + use<> {
    (
        Text::new(label),
        label_font(assets, size, 500),
        TextColor(BRONZE),
    )
}

/// Текст на кілька рядків, вирівняний посередині.
pub fn centered_text(assets: &AssetServer, label: &str, size: f32) -> impl Bundle + use<> {
    (
        text(assets, label, size),
        TextLayout::justify(Justify::Center),
    )
}

pub fn heading(assets: &AssetServer, label: &str, size: f32) -> impl Bundle + use<> {
    colored_heading(assets, label, size, BRONZE)
}

pub fn colored_heading(
    assets: &AssetServer,
    label: &str,
    size: f32,
    color: Color,
) -> impl Bundle + use<> {
    (
        Text::new(label),
        label_font(assets, size, 800),
        LetterSpacing::Px(1.0),
        TextColor(color),
    )
}
