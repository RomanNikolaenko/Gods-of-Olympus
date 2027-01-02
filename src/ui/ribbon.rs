//! Кнопки-стрічки: головне меню та попап оновлення.

use bevy::{
    input_focus::{
        FocusCause, InputFocus,
        tab_navigation::{NavAction, TabIndex, TabNavigation, TabNavigationPlugin},
    },
    picking::{PickingSystems, pointer::PointerLocation},
    prelude::*,
    text::LetterSpacing,
    ui::{UiTransform, VisualBox},
    ui_widgets::Button,
};

use super::theme::{BRONZE, label_font};

const BRONZE_LIT: Color = Color::srgb(0.55, 0.27, 0.02);
const RIBBON: Color = Color::srgb(0.84, 0.83, 0.82);
const RIBBON_LIT: Color = Color::srgb(1.0, 0.93, 0.72);
/// Розмір картинки стрічки та її країв, які не розтягуються.
const RIBBON_TEXTURE: Vec2 = Vec2::new(294.0, 117.0);
const RIBBON_EDGE: f32 = 117.0;
const LABEL_SPACING: f32 = 2.0;
const HIGHLIGHT_SECS: f32 = 0.2;

pub fn plugin(app: &mut App) {
    app.add_plugins(TabNavigationPlugin)
        .add_systems(
            PreUpdate,
            shape_hit_area
                .after(PickingSystems::ProcessInput)
                .before(PickingSystems::Backend),
        )
        .add_systems(Update, (navigate_with_arrows, animate_highlight))
        .add_observer(focus_on_hover)
        .add_observer(unfocus_on_leave);
}

/// Сила підсвітки кнопки: 0 — звичайна, 1 — повністю підсвічена.
#[derive(Component, Default)]
pub struct Highlight(f32);

/// Кнопка-стрічка. Розтягується лише посередині, загнуті краї зберігають форму.
pub fn ribbon_button(assets: &AssetServer, label: &str, width: f32) -> impl Bundle + use<> {
    (
        Button,
        Highlight::default(),
        Pickable::default(),
        TabIndex(0),
        ImageNode::new(assets.load("images/ui/ribbon.webp"))
            .with_mode(NodeImageMode::Sliced(TextureSlicer {
                border: BorderRect::axes(RIBBON_EDGE, 0.0),
                ..default()
            }))
            // Інакше відступ кнопки сплющив би й саму стрічку.
            .with_visual_box(VisualBox::BorderBox)
            .with_color(RIBBON),
        Node {
            width: px(width),
            height: px(52),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            padding: UiRect {
                // Врівноважує проміжок, який LetterSpacing додає після останньої літери.
                left: px(LABEL_SPACING),
                // Центр полотна стрічки вищий за центр картинки через хвости й тінь.
                bottom: px(7.6),
                ..default()
            },
            ..default()
        },
        children![(
            Text::new(label),
            label_font(assets, 18.0, 750),
            LetterSpacing::Px(LABEL_SPACING),
            TextColor(BRONZE),
        )],
    )
}

fn navigate_with_arrows(
    keys: Res<ButtonInput<KeyCode>>,
    navigation: TabNavigation,
    mut focus: ResMut<InputFocus>,
) {
    let action = if keys.just_pressed(KeyCode::ArrowDown) {
        NavAction::Next
    } else if keys.just_pressed(KeyCode::ArrowUp) {
        NavAction::Previous
    } else {
        return;
    };
    if let Ok(next) = navigation.navigate(&focus, action) {
        focus.set(next, FocusCause::Navigated);
    }
}

/// Точка картинки стрічки під точкою кнопки з урахуванням 9-slice.
/// `point` — частка розміру кнопки від лівого верхнього кута.
fn ribbon_texel(point: Vec2, button: Vec2) -> Vec2 {
    // Кнопка заввишки з картинку, тому краї мають той самий масштаб.
    let scale = RIBBON_TEXTURE.y / button.y;
    let (left, width) = (point.x * button.x * scale, button.x * scale);
    let right = width - left;
    let x = if left < RIBBON_EDGE {
        left
    } else if right < RIBBON_EDGE {
        RIBBON_TEXTURE.x - right
    } else {
        RIBBON_TEXTURE.x / 2.0
    };
    Vec2::new(x, point.y * RIBBON_TEXTURE.y)
}

/// Кнопка реагує на курсор лише там, де намальована стрічка, а не в усьому прямокутнику.
fn shape_hit_area(
    pointers: Query<&PointerLocation>,
    window: Single<&Window>,
    images: Res<Assets<Image>>,
    mut buttons: Query<
        (&ComputedNode, &UiGlobalTransform, &ImageNode, &mut Pickable),
        With<Highlight>,
    >,
) {
    for (node, transform, ribbon, mut pickable) in &mut buttons {
        let Some(image) = images.get(&ribbon.image) else {
            continue;
        };
        let opaque = pointers
            .iter()
            .filter_map(|pointer| pointer.location.as_ref())
            .filter_map(|location| {
                node.normalize_point(*transform, location.position * window.scale_factor())
            })
            .map(|point| point + 0.5)
            .filter(|point| point.min_element() >= 0.0 && point.max_element() < 1.0)
            .any(|point| {
                let texel = ribbon_texel(point, node.size()).as_uvec2();
                // Поріг відсікає напівпрозору тінь.
                image
                    .get_color_at(texel.x, texel.y)
                    .is_ok_and(|color| color.alpha() > 0.95)
            });
        let hit = if opaque {
            Pickable::default()
        } else {
            Pickable::IGNORE
        };
        pickable.set_if_neq(hit);
    }
}

/// Миша й клавіатура керують одним і тим самим виділенням.
fn focus_on_hover(
    enter: On<PointerEnter>,
    buttons: Query<(), With<Highlight>>,
    mut focus: ResMut<InputFocus>,
) {
    if buttons.contains(enter.entity) {
        focus.set(enter.entity, FocusCause::Navigated);
    }
}

fn unfocus_on_leave(
    leave: On<PointerLeave>,
    buttons: Query<(), With<Highlight>>,
    mut focus: ResMut<InputFocus>,
) {
    if buttons.contains(leave.entity) && focus.get() == Some(leave.entity) {
        focus.clear();
    }
}

fn animate_highlight(
    time: Res<Time>,
    focus: Res<InputFocus>,
    mut buttons: Query<(
        Entity,
        &mut Highlight,
        &mut ImageNode,
        &mut UiTransform,
        &Children,
    )>,
    mut labels: Query<&mut TextColor>,
) {
    let step = time.delta_secs() / HIGHLIGHT_SECS;
    for (button, mut highlight, mut ribbon, mut transform, children) in &mut buttons {
        let target = if focus.get() == Some(button) {
            1.0
        } else {
            0.0
        };
        if highlight.0 == target {
            continue;
        }
        highlight.0 += (target - highlight.0).clamp(-step, step);
        // М'який початок і кінець переходу.
        let amount = highlight.0 * highlight.0 * (3.0 - 2.0 * highlight.0);
        ribbon.color = RIBBON.mix(&RIBBON_LIT, amount);
        transform.scale = Vec2::splat(1.0 + 0.05 * amount);
        for &child in children {
            if let Ok(mut color) = labels.get_mut(child) {
                color.0 = BRONZE.mix(&BRONZE_LIT, amount);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ribbon_texel_keeps_edges_and_stretches_middle() {
        // Кнопка 300×52: на одиницю припадає 2,25 пікселя, краї по 52 одиниці.
        let button = Vec2::new(300.0, 52.0);
        let texel = |x: f32, y: f32| ribbon_texel(Vec2::new(x, y) / button, button);
        let close = |a: Vec2, b: Vec2| assert!(a.abs_diff_eq(b, 0.01), "{a} != {b}");
        close(texel(10.0, 26.0), Vec2::new(22.5, 58.5));
        close(texel(150.0, 0.0), Vec2::new(147.0, 0.0));
        close(texel(290.0, 26.0), Vec2::new(271.5, 58.5));
    }
}
