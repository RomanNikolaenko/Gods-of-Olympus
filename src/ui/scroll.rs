//! Спільна прокрутка: місце для довгого вмісту та смуга праворуч від нього.
//! Вигляд і поведінка задаються лише тут і однакові в усіх вікнах.

use bevy::{
    input::mouse::MouseScrollPixelsPerLine,
    prelude::*,
    ui::{ScrollPosition, UiSystems},
    ui_widgets::{ControlOrientation, Scrollbar, ScrollbarDragState, ScrollbarThumb},
};

use super::plate::plate;

const BAR_WIDTH: f32 = 8.0;
/// Відстань від вмісту до смуги.
const BAR_GAP: f32 = 8.0;
/// Повзунок не стає коротшим, хоч який довгий вміст.
const MIN_THUMB: f32 = 28.0;
/// Швидкість прокрутки стрілками, одиниць макета за секунду.
const KEY_SPEED: f32 = 260.0;
/// Як швидко вміст наздоганяє ціль: більше число — різкіша прокрутка.
const GLIDE_RATE: f32 = 12.0;
const TRACK: Color = Color::srgb(0.69, 0.63, 0.53);
const TRACK_EDGE: Color = Color::srgb(0.5, 0.43, 0.33);
const THUMB: Color = Color::srgb(0.9, 0.85, 0.76);
const THUMB_EDGE: Color = Color::srgb(0.56, 0.48, 0.37);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (scroll_with_keys, glide, show_bars).chain())
        .add_systems(PostUpdate, reveal.after(UiSystems::PostLayout))
        .add_observer(on_wheel);
}

/// Частини щойно створеної прокрутки.
pub struct Scroll {
    /// Займає все вільне місце в колонці, куди її додано.
    pub root: Entity,
    /// Сюди додається вміст: він складається згори вниз.
    pub content: Entity,
}

impl Scroll {
    /// Замість усього вільного місця займає стільки, скільки має вміст, і стискається,
    /// лише коли колонка нижча.
    pub fn fit_content(&self, commands: &mut Commands) {
        commands
            .entity(self.root)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.flex_grow = 0.0;
                node.flex_basis = auto();
            });
    }
}

/// Плавна прокрутка: вміст не стрибає до цілі, а під'їжджає до неї.
#[derive(Component, Default)]
struct Glide {
    target: f32,
    shown: f32,
    /// Вміст уже хоч раз показано на своєму місці.
    placed: bool,
}

/// Прокрутка слухає стрілки вгору та вниз.
#[derive(Component)]
struct WithKeys;

/// Просить прокрутити так, щоб цей вузол було видно цілим.
#[derive(Component)]
pub struct Reveal;

/// `with_keys` — чи прокручують стрілки; спискам із вибором вони потрібні для іншого.
pub fn spawn(commands: &mut Commands, with_keys: bool) -> Scroll {
    let content = commands
        .spawn(Node {
            width: percent(100),
            // Прокрутка працює для вмісту, який не стискається.
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .id();
    let area = commands
        .spawn((
            Glide::default(),
            Node {
                flex_grow: 1.0,
                // Інакше довгий вміст розтягнув би вікно замість прокрутки.
                flex_basis: px(0),
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                ..default()
            },
        ))
        .add_child(content)
        .id();
    if with_keys {
        commands.entity(area).insert(WithKeys);
    }
    let bar = commands
        .spawn((
            Scrollbar::new(area, ControlOrientation::Vertical, MIN_THUMB),
            Node {
                display: Display::None,
                width: px(BAR_WIDTH),
                margin: UiRect::left(px(BAR_GAP)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(TRACK),
            Outline::new(px(1), px(0), TRACK_EDGE),
            children![(
                ScrollbarThumb {
                    border_radius: BorderRadius::MAX,
                    border: UiRect::all(px(1)),
                },
                BackgroundColor(THUMB),
                BorderColor::all(THUMB_EDGE),
            )],
        ))
        .id();
    let root = commands
        .spawn(Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            ..default()
        })
        .add_children(&[area, bar])
        .id();
    Scroll { root, content }
}

/// Прокрутка на мармуровій плиті, що займає все вільне місце в колонці.
pub fn spawn_plate(
    commands: &mut Commands,
    assets: &AssetServer,
    padding: UiRect,
    with_keys: bool,
) -> Scroll {
    let Scroll { root, content } = spawn(commands, with_keys);
    let root = commands
        .spawn((
            plate(assets),
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_height: px(0),
                padding,
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ))
        .add_child(root)
        .id();
    Scroll { root, content }
}

/// Наскільки далеко можна прокрутити.
fn range(node: &ComputedNode) -> f32 {
    ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.0)
}

/// Коліщатко лише пересуває ціль: сам вміст під'їжджає до неї в `glide`.
fn on_wheel(
    mut wheel: On<PointerScroll>,
    mut areas: Query<&mut Glide>,
    pixels_per_line: Res<MouseScrollPixelsPerLine>,
) {
    if let Ok(mut glide) = areas.get_mut(wheel.entity) {
        wheel.propagate(false);
        glide.target -= wheel.to_pixels(&pixels_per_line).y;
    }
}

fn scroll_with_keys(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut areas: Query<&mut Glide, With<WithKeys>>,
) {
    let direction = keys.pressed(KeyCode::ArrowDown) as i8 - keys.pressed(KeyCode::ArrowUp) as i8;
    if direction != 0 {
        for mut glide in &mut areas {
            glide.target += direction as f32 * KEY_SPEED * time.delta_secs();
        }
    }
}

fn glide(
    time: Res<Time>,
    bars: Query<(&Scrollbar, &Children)>,
    thumbs: Query<&ScrollbarDragState>,
    mut areas: Query<(Entity, &ComputedNode, &mut ScrollPosition, &mut Glide)>,
) {
    for (area, node, mut position, mut glide) in &mut areas {
        // Повзунок тримають мишею: вміст іде за нею без запізнення.
        let dragged = bars
            .iter()
            .filter(|(bar, _)| bar.target == area)
            .flat_map(|(_, parts)| parts.iter())
            .any(|thumb| thumbs.get(thumb).is_ok_and(|state| state.dragging));
        if position.y != glide.shown {
            // Вміст пересунула смуга: клік по ній або перетягування.
            glide.target = position.y;
        }
        // Вміст міг стати коротшим.
        glide.target = glide.target.clamp(0.0, range(node));
        glide.shown = match dragged {
            true => glide.target,
            false => approach(glide.shown, glide.target, time.delta_secs()),
        };
        glide.placed |= node.size().y > 0.0;
        if position.y != glide.shown {
            position.y = glide.shown;
        }
    }
}

/// Швидко рушає й м'яко зупиняється, однаково за будь-якої частоти кадрів.
fn approach(shown: f32, target: f32, secs: f32) -> f32 {
    match (target - shown).abs() < 0.3 {
        true => target,
        false => target + (shown - target) * (-GLIDE_RATE * secs).exp(),
    }
}

/// Смуга є, лише коли вміст не вміщується; без неї вміст займає всю ширину.
fn show_bars(mut bars: Query<(&Scrollbar, &mut Node)>, areas: Query<&ComputedNode, With<Glide>>) {
    for (bar, mut node) in &mut bars {
        let Ok(area) = areas.get(bar.target) else {
            continue;
        };
        let display = match range(area) > 1.0 {
            true => Display::Flex,
            false => Display::None,
        };
        if node.display != display {
            node.display = display;
        }
    }
}

/// Прокручує рівно настільки, щоб рядок було видно цілим.
fn reveal(
    rows: Query<(Entity, &ComputedNode, &UiGlobalTransform), With<Reveal>>,
    parents: Query<&ChildOf>,
    mut areas: Query<(
        &ComputedNode,
        &UiGlobalTransform,
        &mut ScrollPosition,
        &mut Glide,
    )>,
    mut commands: Commands,
) {
    for (row, node, place) in &rows {
        // Щойно створений вузол ще не має свого місця.
        if node.size().y <= 0.0 {
            continue;
        }
        commands.entity(row).remove::<Reveal>();
        let Some(area) = parents.iter_ancestors(row).find(|e| areas.contains(*e)) else {
            continue;
        };
        let Ok((view, view_place, mut position, mut glide)) = areas.get_mut(area) else {
            continue;
        };
        let scale = view.inverse_scale_factor();
        let height = node.size().y * scale;
        let view_height = view.size().y * scale;
        let center = (place.translation.y - view_place.translation.y) * scale;
        let top = center + (view_height - height) / 2.0 + position.y;
        glide.target = glide
            .target
            .min(top)
            .max(top + height - view_height)
            .clamp(0.0, range(view));
        // Вікно щойно відкрилося: вибраний рядок має бути на місці відразу.
        if !glide.placed {
            glide.shown = glide.target;
            position.y = glide.target;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glide_is_smooth_and_does_not_depend_on_frame_rate() {
        let after = |frames: u32, secs: f32| {
            (0..frames).fold(0.0, |shown, _| approach(shown, 100.0, secs / frames as f32))
        };
        assert!((after(3, 0.1) - after(12, 0.1)).abs() < 0.01);
        assert!((20.0..90.0).contains(&after(6, 0.1)), "посеред шляху");
        assert_eq!(after(60, 1.0), 100.0, "доїжджає рівно до цілі");
    }
}
