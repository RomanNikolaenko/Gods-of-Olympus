//! Поле для тексту та кнопка, що надсилає введене.

use bevy::{
    input_focus::{InputFocus, tab_navigation::TabIndex},
    prelude::*,
    text::{EditableText, EditableTextFilter, TextCursorStyle},
    ui::InteractionDisabled,
    ui_widgets::TextInput,
};

use super::{
    UiSet,
    theme::{BRONZE, label_font},
};

const FIELD: Color = Color::srgb(0.98, 0.96, 0.91);
const FOCUSED_EDGE: Color = Color::srgb(0.86, 0.58, 0.1);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (show_focus, block_submit).in_set(UiSet::Show));
}

#[derive(Component)]
pub struct TextField;

/// Кнопка надсилає введене в поле цього ж вікна: її натискає й Enter у полі,
/// а поки поле порожнє, вона заблокована.
#[derive(Component)]
pub struct SubmitButton;

/// `allowed` — які символи можна ввести.
pub fn text_field(
    assets: &AssetServer,
    max_length: usize,
    allowed: impl Fn(char) -> bool + Send + Sync + 'static,
) -> impl Bundle {
    (
        TextField,
        TextInput,
        // Клік ставить фокус лише на вузол із `TabIndex`.
        TabIndex(0),
        EditableText {
            max_characters: Some(max_length),
            cursor_width: 0.1,
            ..default()
        },
        EditableTextFilter::new(allowed),
        label_font(assets, 16.0, 600),
        TextColor(BRONZE),
        TextCursorStyle {
            color: BRONZE,
            selection_color: Color::srgb(0.98, 0.82, 0.42),
            unfocused_selection_color: Color::NONE,
            ..default()
        },
        BackgroundColor(FIELD),
        BorderColor::all(BRONZE),
        Node {
            padding: UiRect::axes(px(10), px(7)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
    )
}

fn show_focus(
    focus: Res<InputFocus>,
    mut fields: Query<(Entity, &mut BorderColor), With<TextField>>,
) {
    for (field, mut border) in &mut fields {
        border.set_if_neq(BorderColor::all(match focus.get() == Some(field) {
            true => FOCUSED_EDGE,
            false => BRONZE,
        }));
    }
}

fn block_submit(
    fields: Query<(Entity, &EditableText), With<TextField>>,
    buttons: Query<(Entity, Has<InteractionDisabled>), With<SubmitButton>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    for (button, disabled) in &buttons {
        let root = parents.root_ancestor(button);
        let empty = fields
            .iter()
            .filter(|(field, _)| parents.root_ancestor(*field) == root)
            .all(|(_, text)| text.value().to_string().trim().is_empty());
        match (empty, disabled) {
            (true, false) => _ = commands.entity(button).insert(InteractionDisabled),
            (false, true) => _ = commands.entity(button).remove::<InteractionDisabled>(),
            _ => {}
        }
    }
}
