//! Головне меню: фонова картинка в мармуровій рамці, назва гри та кнопки.
//!
//! Розміри в `px` — це одиниці макета заввишки 756; під вікно їх масштабує `UiScale`.

use bevy::{
    input_focus::{
        FocusCause, InputFocus,
        tab_navigation::{NavAction, TabGroup, TabIndex, TabNavigation, TabNavigationPlugin},
    },
    picking::{PickingSystems, pointer::PointerLocation},
    prelude::*,
    text::LetterSpacing,
    ui::{UiTransform, VisualBox},
    ui_widgets::{Activate, Button},
};

use crate::{
    GameState, loading, save_screen,
    saves::{AUTOSAVE, Save, Session},
    settings::Settings,
    settings_screen::{self, CurrentMonitor},
};

pub const BRONZE: Color = Color::srgb(0.36, 0.21, 0.07);
const BRONZE_LIT: Color = Color::srgb(0.55, 0.27, 0.02);
const RIBBON: Color = Color::srgb(0.84, 0.83, 0.82);
const RIBBON_LIT: Color = Color::srgb(1.0, 0.93, 0.72);
const SHADE: Color = Color::srgba(0.03, 0.05, 0.08, 0.5);
/// Розмір картинки стрічки та її країв, які не розтягуються.
const RIBBON_TEXTURE: Vec2 = Vec2::new(294.0, 117.0);
const RIBBON_EDGE: f32 = 117.0;
const LABEL_SPACING: f32 = 2.0;
const HIGHLIGHT_SECS: f32 = 0.2;

/// Найменший екран, на який розраховано макет.
const DESIGN_SIZE: Vec2 = Vec2::new(880.0, 756.0);
/// Скільки пікселів текстури рамки припадає на одиницю макета.
const FRAME_TEXTURE_SCALE: f32 = 2.0;

pub fn plugin(app: &mut App) {
    app.add_plugins(TabNavigationPlugin)
        .add_systems(
            PreUpdate,
            shape_hit_area
                .after(PickingSystems::ProcessInput)
                .before(PickingSystems::Backend),
        )
        .add_systems(OnEnter(GameState::MainMenu), spawn_menu)
        .add_systems(
            Update,
            (
                (fit_background, fit_layout),
                (navigate_with_arrows, animate_highlight).run_if(in_state(GameState::MainMenu)),
            ),
        )
        .add_observer(focus_on_hover)
        .add_observer(unfocus_on_leave)
        .add_observer(on_activate);
}

#[derive(Component)]
struct Background;

/// Назва гри та кнопки меню.
#[derive(Component)]
pub struct MainContent;

/// Сила підсвітки кнопки: 0 — звичайна, 1 — повністю підсвічена.
#[derive(Component, Default)]
pub struct Highlight(f32);

#[derive(Component, Clone, Copy)]
pub enum MenuAction {
    NewGame,
    Load,
    Settings,
    Quit,
}

fn spawn_menu(mut commands: Commands, assets: Res<AssetServer>, mut focus: ResMut<InputFocus>) {
    focus.clear();
    spawn_backdrop(&mut commands, &assets, GameState::MainMenu)
        .with_children(|root| spawn_content(root, &assets));
}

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
    let absolute = Node {
        position_type: PositionType::Absolute,
        ..default()
    };
    for (image, height, align_items) in [
        ("images/ui/relief_top.webp", 43.0, AlignItems::FlexStart),
        ("images/ui/relief_bottom.webp", 42.0, AlignItems::FlexEnd),
    ] {
        root.spawn((
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items,
                ..absolute.clone()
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
            min_inset: Vec2::new(46.5, 91.5) * FRAME_TEXTURE_SCALE,
            max_inset: Vec2::new(0.0, 70.5) * FRAME_TEXTURE_SCALE,
        },
        sides_scale_mode: SliceScaleMode::Tile {
            stretch_value: 1.0 / FRAME_TEXTURE_SCALE,
        },
        max_corner_scale: 1.0 / FRAME_TEXTURE_SCALE,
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

pub fn label_font(assets: &AssetServer, size: f32, weight: u16) -> TextFont {
    TextFont {
        font: assets.load("fonts/inter/Inter.ttf").into(),
        font_size: FontSize::Px(size),
        weight: FontWeight(weight),
        ..default()
    }
}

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

/// Назва гри та кнопки в отворі рамки.
fn spawn_content(root: &mut ChildSpawnerCommands, assets: &AssetServer) {
    root.spawn((
        MainContent,
        TabGroup::new(0),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        // М'яке затемнення, щоб напис не губився на тлі міста.
        BackgroundGradient::from(RadialGradient {
            shape: RadialGradientShape::Ellipse(px(340), px(270)),
            stops: vec![
                ColorStop::new(SHADE, percent(0)),
                ColorStop::new(SHADE.with_alpha(0.4), percent(50)),
                ColorStop::new(SHADE.with_alpha(0.0), percent(100)),
            ],
            ..default()
        }),
    ))
    .with_children(|content| {
        content.spawn((
            ImageNode::new(assets.load("images/ui/title.webp")),
            Node {
                width: px(300),
                height: px(141),
                margin: UiRect::bottom(px(8)),
                ..default()
            },
        ));

        for (label, action) in [
            ("НОВА ГРА", MenuAction::NewGame),
            ("ЗАВАНТАЖЕННЯ", MenuAction::Load),
            ("НАЛАШТУВАННЯ", MenuAction::Settings),
            ("ВИЙТИ", MenuAction::Quit),
        ] {
            content.spawn((action, ribbon_button(assets, label, 300.0)));
        }
    });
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

fn on_activate(
    activate: On<Activate>,
    actions: Query<&MenuAction>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    settings: Res<Settings>,
    monitor: CurrentMonitor,
    mut images: ResMut<Assets<Image>>,
    mut exit: MessageWriter<AppExit>,
) {
    match actions.get(activate.entity) {
        Ok(MenuAction::NewGame) => {
            commands.insert_resource(Session {
                slot: AUTOSAVE,
                save: Save::default(),
            });
            loading::load(&mut commands, GameState::InGame);
        }
        Ok(MenuAction::Load) => {
            save_screen::open(&mut commands, &assets, &mut images);
        }
        Ok(MenuAction::Settings) => {
            settings_screen::open(&mut commands, &assets, &settings, monitor.single().ok());
        }
        Ok(MenuAction::Quit) => {
            exit.write(AppExit::Success);
        }
        Err(_) => {}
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
