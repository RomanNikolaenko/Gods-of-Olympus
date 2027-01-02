//! Модальне вікно на мармуровій плиті: заголовок, текст і ряд кнопок-стрічок.

use std::sync::Arc;

use bevy::{
    camera::{ImageRenderTarget, RenderTarget},
    ecs::system::SystemParam,
    input_focus::{
        InputFocus,
        tab_navigation::{TabGroup, TabIndex},
    },
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat},
    text::LetterSpacing,
    ui::{UiSystems, VisualBox},
    ui_widgets::Activate,
};

use super::{
    ribbon::Highlight,
    screen::Screen,
    theme::{BRONZE, fullscreen, label_font},
};
use crate::GameState;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, close_with_escape)
        .add_systems(PostUpdate, fade.before(UiSystems::Prepare))
        .add_observer(add_backdrop)
        .add_observer(remove_backdrop)
        .add_observer(add_layer)
        .add_observer(remove_layer)
        .add_observer(on_open)
        .add_observer(on_close)
        .add_observer(on_close_button)
        .add_observer(on_backdrop_click);
}

const PANEL: &str = "images/ui/panel.webp";
/// Темність тла під вікном і під попапом.
pub const BACKDROP_ALPHA: f32 = 0.85;
pub const POPUP_BACKDROP_ALPHA: f32 = 0.6;
/// Вміст завжди вищий за своє тло, а попап над вікном — за обидва його шари.
pub const WINDOW_Z: i32 = 2;
pub const POPUP_Z: i32 = 4;
/// Тло й вміст з'являються одночасно і зникають теж разом.
const BACKDROP_SECS: f32 = 0.15;
const CONTENT_SECS: f32 = 0.2;
const CLOSE_SECS: f32 = 0.2;

/// Вікно зараз проявляється або зникає. Числа — від 0 (не видно) до 1.
#[derive(Component)]
pub struct Fade {
    content: f32,
    backdrop: f32,
    closing: bool,
}

/// Поки вікно анімується, воно цілим малюється в окрему картинку, а на екрані
/// прозорою є лише ця картинка: інакше частини вікна просвічували б одна крізь одну.
#[derive(Component)]
struct Layer {
    camera: Entity,
    /// Вузол на весь екран, що показує картинку.
    view: Entity,
    image: Handle<Image>,
}

/// Кореневий вузол вікна. Закриває вікно функція `close`.
#[derive(Component)]
pub struct Dialog;

/// Попап складається з двох шарів: напівпрозорого тла й вмісту над ним.
/// Це посилання вмісту на його тло.
#[derive(Component)]
struct Backdrop {
    entity: Entity,
    alpha: f32,
}

/// Напівпрозоре тло: не пропускає кліки до меню, а клік по ньому закриває вікно.
#[derive(Component)]
struct BackdropOf(Entity);

/// Екран, до якого повертає «Назад»: функція відкриває його знову.
#[derive(Component, Clone)]
pub struct Previous(Arc<dyn Fn(&mut Commands, &AssetServer) + Send + Sync>);

impl Previous {
    pub fn new(open: impl Fn(&mut Commands, &AssetServer) + Send + Sync + 'static) -> Self {
        Self(Arc::new(open))
    }
}

/// Вміст головного меню під вікнами: поки відкрите вікно, його кнопки не діють.
#[derive(Component)]
pub struct Underlay;

/// Клік по тлу не закриває вікна: лише «Назад» або Esc.
#[derive(Component)]
pub struct IgnoreBackdrop;

/// Найвище вікно, якому належить клавіатура.
#[derive(SystemParam)]
pub struct TopDialog<'w, 's> {
    dialogs: Query<'w, 's, (Entity, &'static GlobalZIndex, Has<Fade>), With<Dialog>>,
}

impl TopDialog<'_, '_> {
    /// Поки вікно проявляється, клавіші ще належать тому, що його відкрило.
    pub fn ready(&self) -> Option<Entity> {
        let (dialog, _, fading) = self.dialogs.iter().max_by_key(|(_, index, _)| index.0)?;
        (!fading).then_some(dialog)
    }
}

/// Вікно, яке гравець зараз не може закрити.
#[derive(Component)]
pub struct Locked;

/// Кнопка, що закриває вікно.
#[derive(Component)]
pub struct CloseButton;

/// Частини щойно створеного вікна.
pub struct DialogParts {
    pub root: Entity,
    /// Сюди додаються кнопки.
    pub buttons: Entity,
}

pub fn spawn(
    commands: &mut Commands,
    assets: &AssetServer,
    title: &str,
    message: &str,
) -> DialogParts {
    let title = commands
        .spawn((
            Text::new(title),
            label_font(assets, 27.0, 800),
            LetterSpacing::Px(1.5),
            TextColor(BRONZE),
        ))
        .id();
    let text = commands
        .spawn((
            Text::new(message),
            label_font(assets, 19.0, 500),
            TextLayout::justify(Justify::Center),
            Node {
                max_width: px(470),
                ..default()
            },
            TextColor(BRONZE),
        ))
        .id();
    let buttons = commands
        .spawn((
            TabGroup::new(1),
            Node {
                min_height: px(52),
                column_gap: px(8),
                ..default()
            },
        ))
        .id();
    let panel = commands
        .spawn((
            ImageNode::new(assets.load(PANEL)).with_visual_box(VisualBox::BorderBox),
            Node {
                width: px(580),
                height: px(324),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(22),
                padding: UiRect::bottom(px(8)),
                ..default()
            },
        ))
        .add_children(&[title, text, buttons])
        .id();
    let root = commands
        .spawn(root(BACKDROP_ALPHA, WINDOW_Z))
        .add_child(panel)
        .id();
    DialogParts { root, buttons }
}

/// Вміст вікна на весь екран. Тло під ним з'являється саме, `backdrop` — його темність,
/// `z` — `WINDOW_Z` або `POPUP_Z`.
pub fn root(backdrop: f32, z: i32) -> impl Bundle {
    (
        DespawnOnExit(GameState::MainMenu),
        Dialog,
        Backdrop {
            entity: Entity::PLACEHOLDER,
            alpha: backdrop,
        },
        Fade {
            content: 0.0,
            backdrop: 0.0,
            closing: false,
        },
        GlobalZIndex(z),
        // Повз плиту клік потрапляє на тло.
        Pickable::IGNORE,
        Node {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..fullscreen()
        },
    )
}

fn add_backdrop(
    added: On<Add<Backdrop>>,
    mut dialogs: Query<(&mut Backdrop, &GlobalZIndex)>,
    mut commands: Commands,
) {
    if let Ok((mut backdrop, index)) = dialogs.get_mut(added.entity) {
        backdrop.entity = commands
            .spawn((
                BackdropOf(added.entity),
                fullscreen(),
                BackgroundColor(Color::NONE),
                GlobalZIndex(index.0 - 1),
            ))
            .id();
    }
}

fn remove_backdrop(
    removed: On<Remove<Backdrop>>,
    dialogs: Query<&Backdrop>,
    mut commands: Commands,
) {
    if let Ok(backdrop) = dialogs.get(removed.entity) {
        commands.entity(backdrop.entity).try_despawn();
    }
}

/// Камера, що малює інтерфейс у прозору картинку завбільшки з вікно гри.
pub fn layer_camera(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    window: &Window,
) -> (Entity, Handle<Image>) {
    let size = window.physical_size().max(UVec2::ONE);
    let image = images.add(Image::new_target_texture(
        size.x,
        size.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let camera = commands
        .spawn((
            Camera2d,
            Camera {
                // Раніше за камеру, що показує картинку.
                order: -1,
                clear_color: Color::NONE.into(),
                ..default()
            },
            RenderTarget::Image(ImageRenderTarget {
                handle: image.clone(),
                scale_factor: window.scale_factor(),
            }),
        ))
        .id();
    (camera, image)
}

fn add_layer(
    added: On<Add<Fade>>,
    dialogs: Query<&GlobalZIndex, With<Fade>>,
    window: Single<&Window>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let Ok(index) = dialogs.get(added.entity) else {
        return;
    };
    let (camera, image) = layer_camera(&mut commands, &mut images, &window);
    let view = commands
        .spawn((
            fullscreen(),
            ImageNode {
                image: image.clone(),
                color: Color::NONE,
                ..default()
            }
            .with_mode(NodeImageMode::Stretch),
            *index,
            Pickable::IGNORE,
        ))
        .id();
    commands.entity(added.entity).insert((
        UiTargetCamera(camera),
        Layer {
            camera,
            view,
            image,
        },
    ));
}

/// Анімація скінчилася або вікно зникло: далі воно малюється просто на екран.
fn remove_layer(removed: On<Remove<Fade>>, layers: Query<&Layer>, mut commands: Commands) {
    let Ok(layer) = layers.get(removed.entity) else {
        return;
    };
    commands.entity(layer.camera).try_despawn();
    commands.entity(layer.view).try_despawn();
    commands
        .entity(removed.entity)
        .try_remove::<(UiTargetCamera, Layer)>();
}

/// Плавно прибирає вікно. Меню під ним оживає відразу, не чекаючи кінця анімації.
pub fn close(commands: &mut Commands, dialog: Entity) {
    let mut dialog = commands.entity(dialog);
    dialog.remove::<Dialog>();
    dialog
        .entry::<Fade>()
        .or_insert(Fade {
            content: 1.0,
            backdrop: 1.0,
            closing: true,
        })
        .and_modify(|mut fade| {
            fade.closing = true;
        });
}

/// Закриває `old`, на місці якого щойно відкрився інший екран. Темне тло переходить
/// до нього відразу, щоб під час заміни картина позаду не блимала.
pub fn switch(commands: &mut Commands, old: Entity) {
    commands.queue(move |world: &mut World| {
        let mut opened = world.query_filtered::<(Entity, &mut Fade), With<Dialog>>();
        for (entity, mut fade) in opened.iter_mut(world) {
            if entity != old {
                fade.backdrop = 1.0;
            }
        }
        close(&mut world.commands(), old);
        world.flush();
        if let Some(mut fade) = world.get_mut::<Fade>(old) {
            fade.backdrop = 0.0;
        }
    });
}

/// «Назад»: повертає до попереднього екрана, а якщо його немає, просто закриває вікно.
fn back(commands: &mut Commands, dialog: Entity) {
    commands.queue(move |world: &mut World| {
        let Some(previous) = world.get::<Previous>(dialog).cloned() else {
            close(&mut world.commands(), dialog);
            return;
        };
        let assets = world.resource::<AssetServer>().clone();
        let mut commands = world.commands();
        previous.0(&mut commands, &assets);
        switch(&mut commands, dialog);
    });
}

/// Поки вікно відкрите, клавіатура не дістається до кнопок меню під ним.
fn on_open(
    _: On<Add<Dialog>>,
    mut commands: Commands,
    menu: Query<Entity, With<Underlay>>,
    children: Query<&Children>,
    ribbons: Query<(), With<Highlight>>,
    mut focus: ResMut<InputFocus>,
) {
    for button in menu
        .iter()
        .flat_map(|menu| children.iter_descendants(menu))
        .filter(|entity| ribbons.contains(*entity))
    {
        commands.entity(button).remove::<TabIndex>();
    }
    focus.clear();
}

fn on_close(
    closed: On<Remove<Dialog>>,
    dialogs: Query<Entity, With<Dialog>>,
    backdrops: Query<&Backdrop>,
    mut commands: Commands,
    menu: Query<Entity, With<Underlay>>,
    children: Query<&Children>,
    ribbons: Query<(), With<Highlight>>,
    mut focus: ResMut<InputFocus>,
) {
    // Тло, що зникає, вже не заважає меню.
    if let Ok(backdrop) = backdrops.get(closed.entity) {
        commands
            .entity(backdrop.entity)
            .try_insert(Pickable::IGNORE);
    }
    // Під попапом могло лишитися інше вікно.
    if dialogs.iter().any(|dialog| dialog != closed.entity) {
        return;
    }
    for button in menu
        .iter()
        .flat_map(|menu| children.iter_descendants(menu))
        .filter(|entity| ribbons.contains(*entity))
    {
        // Меню могло зникнути разом із вікном.
        commands.entity(button).try_insert(TabIndex(0));
    }
    focus.clear();
}

fn on_close_button(
    activate: On<Activate>,
    buttons: Query<(), With<CloseButton>>,
    parents: Query<&ChildOf>,
    dialogs: Query<(), With<Dialog>>,
    mut commands: Commands,
) {
    if buttons.contains(activate.entity)
        && let Some(dialog) = parents
            .iter_ancestors(activate.entity)
            .find(|entity| dialogs.contains(*entity))
    {
        back(&mut commands, dialog);
    }
}

/// Клік по тлу за межами плити закриває вікно, якщо воно це дозволяє.
fn on_backdrop_click(
    click: On<PointerClick>,
    backdrops: Query<&BackdropOf>,
    dialogs: Query<(), (With<Dialog>, Without<Locked>, Without<IgnoreBackdrop>)>,
    mut commands: Commands,
) {
    if let Ok(backdrop) = backdrops.get(click.entity)
        && dialogs.contains(backdrop.0)
    {
        back(&mut commands, backdrop.0);
    }
}

/// Плавно проявляє або прибирає вікно.
fn fade(
    mut commands: Commands,
    time: Res<Time>,
    window: Single<&Window>,
    mut dialogs: Query<(Entity, &mut Fade, &Backdrop, &Layer, Has<Screen>)>,
    mut views: Query<&mut ImageNode>,
    mut backdrops: Query<&mut BackgroundColor, With<BackdropOf>>,
    mut menu: Query<&mut Visibility, With<Underlay>>,
    mut images: ResMut<Assets<Image>>,
) {
    let frame = time.delta_secs();
    let size = window.physical_size().max(UVec2::ONE);
    for (root, mut fade, backdrop, layer, is_screen) in &mut dialogs {
        if images.get(&layer.image).is_some_and(|i| i.size() != size)
            && let Some(mut image) = images.get_mut(&layer.image)
        {
            image.resize(Extent3d {
                width: size.x,
                height: size.y,
                ..default()
            });
        }
        // Довгий кадр не повинен з'їсти анімацію.
        let delta = frame.min(1.0 / 30.0);
        let (content, dark) = match fade.closing {
            true => (-delta / CLOSE_SECS, -delta / CLOSE_SECS),
            // `max`: тривалість може бути й нульовою.
            false => (
                delta / CONTENT_SECS,
                delta.max(f32::EPSILON) / BACKDROP_SECS,
            ),
        };
        fade.content = (fade.content + content).clamp(0.0, 1.0);
        fade.backdrop = (fade.backdrop + dark).clamp(0.0, 1.0);

        if let Ok(mut image) = views.get_mut(layer.view) {
            image.color = Color::WHITE.with_alpha(fade.content);
        }
        if let Ok(mut color) = backdrops.get_mut(backdrop.entity) {
            color.0 = Color::BLACK.with_alpha(backdrop.alpha * fade.backdrop);
        }
        // Екран стає на місце меню, тож вони не повинні просвічувати одне крізь одне.
        if is_screen && !fade.closing {
            for mut visibility in &mut menu {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
        if !fade.closing && fade.content >= 1.0 && fade.backdrop >= 1.0 {
            commands.entity(root).remove::<Fade>();
        } else if fade.closing && fade.content <= 0.0 && fade.backdrop <= 0.0 {
            commands.entity(root).despawn();
        }
    }
}

/// Esc закриває лише найвище вікно.
fn close_with_escape(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    dialogs: Query<(Entity, &GlobalZIndex, Has<Locked>), With<Dialog>>,
) {
    if keys.just_pressed(KeyCode::Escape)
        && let Some((dialog, _, false)) = dialogs.iter().max_by_key(|(_, index, _)| index.0)
    {
        back(&mut commands, dialog);
    }
}
