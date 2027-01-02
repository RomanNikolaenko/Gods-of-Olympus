//! Екран завантаження: перед головним меню та перед грою.

use bevy::{
    asset::{LoadState, UntypedAssetId},
    prelude::*,
    text::LetterSpacing,
};

use crate::{
    GameState,
    dialog::layer_camera,
    menu::{label_font, spawn_backdrop},
    temple::{BarFill, key_button, plate, spawn_bar},
};

/// Картинки самого екрана завантаження: доки їх немає, показувати нічого.
const OWN_IMAGES: [&str; 8] = [
    "menu_background",
    "icon",
    "ui/frame",
    "ui/relief_top",
    "ui/relief_bottom",
    "ui/bar",
    "ui/bar_fill",
    "ui/spark",
];
/// Решта картинок меню.
const OTHER_IMAGES: [&str; 7] = [
    "ui/temple",
    "ui/title",
    "ui/ribbon",
    "ui/panel",
    "ui/plate",
    "ui/medallion",
    "ui/laurel",
];
const CAPS: &str = "АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯ0123456789 •…?.,:×()%’—";
const SMALL: &str = "абвгґдеєжзиіїйклмнопрстуфхцчшщьюя";
const KEYS: &str = "ABCDEFGHILNORSTW";
/// Розмір, товщина й літери написів у вікнах. Літеру нового розміру рушій малює
/// помітно довго, тому тут, а не в мить, коли вікно відкривається.
const LETTERS: [(f32, u16, &[&str]); 14] = [
    (28.0, 800, &[CAPS]),
    (27.0, 800, &[CAPS]),
    (26.0, 800, &[CAPS]),
    (18.0, 800, &[CAPS]),
    (15.0, 750, &[CAPS]),
    (14.0, 750, &[CAPS]),
    (11.0, 700, &[KEYS]),
    (22.0, 700, &["‹›"]),
    (19.0, 500, &[CAPS, SMALL]),
    (16.0, 500, &[CAPS, SMALL]),
    (15.5, 500, &[CAPS, SMALL]),
    (15.0, 500, &[CAPS, SMALL]),
    (14.5, 500, &[CAPS, SMALL]),
    (14.0, 500, &[CAPS, SMALL, KEYS]),
];
/// Коротше екран лише блимнув би.
const MIN_SECS: f32 = 1.2;

pub fn plugin(app: &mut App) {
    app.insert_resource(Destination(GameState::MainMenu))
        .add_systems(Startup, preload)
        .add_systems(OnEnter(GameState::Loading), spawn)
        .add_systems(Update, advance.run_if(in_state(GameState::Loading)));
}

/// Куди гра перейде після завантаження.
#[derive(Resource)]
struct Destination(GameState);

/// Тримає картинки в пам'яті, щоб екрани з'являлися відразу цілими.
#[derive(Resource)]
struct Preloaded {
    own: Vec<UntypedHandle>,
    other: Vec<UntypedHandle>,
}

#[derive(Component)]
struct LoadingScreen;

/// Переходить у `state` через екран завантаження.
pub fn load(commands: &mut Commands, state: GameState) {
    commands.insert_resource(Destination(state));
    commands.set_state(GameState::Loading);
}

fn preload(mut commands: Commands, assets: Res<AssetServer>) {
    let load = |names: &[&str]| -> Vec<UntypedHandle> {
        names
            .iter()
            .map(|name| {
                assets
                    .load::<Image>(format!("images/{name}.webp"))
                    .untyped()
            })
            .collect()
    };
    let mut own = load(&OWN_IMAGES);
    own.push(assets.load::<Font>("fonts/inter/Inter.ttf").untyped());
    commands.insert_resource(Preloaded {
        own,
        other: load(&OTHER_IMAGES),
    });
}

fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    window: Single<&Window>,
    mut images: ResMut<Assets<Image>>,
) {
    // Невидимий шар, як у вікон: відеокарта готує все потрібне для нього тут,
    // а не під час відкриття першого вікна.
    let (camera, _) = layer_camera(&mut commands, &mut images, &window);
    commands
        .entity(camera)
        .insert(DespawnOnExit(GameState::Loading));
    commands.spawn((
        DespawnOnExit(GameState::Loading),
        UiTargetCamera(camera),
        plate(&assets),
        Node {
            width: px(200),
            height: px(100),
            ..default()
        },
        children![key_button(&assets, "ESC", "НАЗАД", ())],
    ));

    spawn_backdrop(&mut commands, &assets, GameState::Loading)
        .insert((LoadingScreen, Visibility::Hidden))
        .with_children(|root| {
            // Емблема — посередині екрана, смуга — біля нижнього краю.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    ImageNode::new(assets.load("images/icon.webp")),
                    Node {
                        width: px(172),
                        height: px(172),
                        ..default()
                    },
                ),],
            ));
            root.spawn(Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                bottom: px(70),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(6),
                ..default()
            })
            .with_children(|bottom| {
                bottom.spawn((
                    Text::new("ЗАВАНТАЖЕННЯ…"),
                    label_font(&assets, 24.0, 750),
                    LetterSpacing::Px(1.5),
                    TextColor(Color::srgb(1.0, 0.94, 0.8)),
                    TextShadow {
                        offset: Vec2::splat(2.0),
                        color: Color::BLACK.with_alpha(0.85),
                    },
                ));
                spawn_bar(bottom, &assets, 430.0, ());
            });
        });
}

fn advance(
    time: Res<Time>,
    assets: Res<AssetServer>,
    preloaded: Res<Preloaded>,
    destination: Res<Destination>,
    mut commands: Commands,
    mut elapsed: Local<f32>,
    mut drawn: Local<usize>,
    mut screen: Single<(Entity, &mut Visibility), With<LoadingScreen>>,
    mut bar: Single<&mut BarFill>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    // Файл, який не вдалося прочитати, не повинен зупинити гру.
    let is_done = |id: UntypedAssetId| {
        matches!(
            assets.load_state(id),
            LoadState::Loaded | LoadState::Failed(_)
        )
    };
    let count = |handles: &[UntypedHandle]| handles.iter().filter(|h| is_done(h.id())).count();
    let own = count(&preloaded.own);
    if own < preloaded.own.len() {
        *elapsed = 0.0;
        return;
    }
    screen.1.set_if_neq(Visibility::Inherited);

    // По одному розміру за кадр, щоб смуга не завмирала.
    if let Some(&(size, weight, letters)) = LETTERS.get(*drawn) {
        commands.entity(screen.0).with_child((
            Text::new(letters.concat()),
            label_font(&assets, size, weight),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
        ));
        *drawn += 1;
    }

    let total = preloaded.own.len() + preloaded.other.len() + LETTERS.len();
    let loaded = (own + count(&preloaded.other) + *drawn) as f32 / total as f32;
    *elapsed += time.delta_secs().min(1.0 / 30.0);
    bar.target = loaded.min(*elapsed / MIN_SECS);
    if bar.shown >= 1.0 {
        *elapsed = 0.0;
        *drawn = 0;
        next_state.set(destination.0);
    }
}
