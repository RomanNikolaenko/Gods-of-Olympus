//! Клавіатура у вікнах: рядки списку, нижній ряд кнопок і клавіші самих кнопок.
//! Окремому екрану лишаються тільки клавіші, яких немає в інших.

use bevy::{
    input_focus::InputFocus, prelude::*, text::EditableText, ui::InteractionDisabled,
    ui_widgets::Activate,
};

use super::{
    UiSet, button::Key, dialog::TopDialog, field::SubmitButton, footer::FooterFocus, list::List,
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, navigate.in_set(UiSet::Keys));
}

pub fn navigate(
    keys: Res<ButtonInput<KeyCode>>,
    top: TopDialog,
    fields: Query<(), With<EditableText>>,
    mut lists: Query<&mut List>,
    buttons: Query<(
        Entity,
        &Key,
        &Visibility,
        Has<InteractionDisabled>,
        Has<SubmitButton>,
    )>,
    parents: Query<&ChildOf>,
    mut focus: ResMut<InputFocus>,
    mut footer: FooterFocus,
    mut commands: Commands,
) {
    let Some(root) = top.ready() else {
        return;
    };
    // Поки гравець друкує, клавіші належать полю, а Enter надсилає введене.
    let typing = focus.get().is_some_and(|focused| fields.contains(focused));
    if typing && keys.just_pressed(KeyCode::Tab) {
        focus.clear();
        return;
    }
    if !typing {
        if footer.handle(root, &keys) {
            return;
        }
        if let Ok(mut list) = lists.get_mut(root) {
            if let Some(row) = footer.step_rows(root, &keys, list.selected, list.count) {
                list.selected = Some(row);
                return;
            }
        } else if keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::ArrowRight]) {
            footer.set(root, true);
            return;
        }
    }
    let pressed = buttons
        .iter()
        .find(|(entity, key, visibility, disabled, submits)| {
            let hit = match typing {
                true => *submits && Key::Enter.just_pressed(&keys),
                // Esc закриває вікно й там, де такої кнопки немає: це робить `dialog`.
                false => **key != Key::Esc && key.just_pressed(&keys),
            };
            hit && !disabled
                && **visibility != Visibility::Hidden
                && parents.root_ancestor(*entity) == root
        });
    if let Some((entity, ..)) = pressed {
        commands.trigger(Activate { entity });
    }
}
