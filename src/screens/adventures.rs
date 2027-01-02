//! Екран «Пригоди»: вибір сценарію після вибору героя.

use bevy::{prelude::*, ui_widgets::Activate};

use super::{goals, heroes};
use crate::{
    adventures::{ALL, Adventure},
    saves::Session,
    ui::{
        BRONZE, ButtonFace, Footer, Frame, GOLD, Key, KeyButton, LINE, List, SelectedOnly, UiSet,
        centered, centered_text, colored_heading, cover_rect,
        dialog::{self, CloseButton, Dialog, IgnoreBackdrop, Previous},
        laurels, list_row, plate, scroll, spawn_screen, text, title_plate,
    },
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show.in_set(UiSet::Show))
        .add_observer(on_activate);
}

/// Розмір ілюстрації всередині рамки.
const PICTURE: Vec2 = Vec2::new(330.0, 205.0);
/// Права половина «храму»: ілюстрація над описом.
const RIGHT: f32 = 404.0;
const RIGHT_WIDTH: f32 = 348.0;

#[derive(Component)]
struct AdventureScreen(Session);

#[derive(Component)]
struct StartButton;

#[derive(Component)]
struct Picture;

#[derive(Component)]
enum Detail {
    Title,
    Summary,
    Facts,
}

impl Detail {
    fn of(&self, adventure: &Adventure) -> String {
        match self {
            Self::Title => adventure.title.to_uppercase(),
            Self::Summary => adventure.summary.into(),
            Self::Facts => adventure.facts(),
        }
    }
}

/// `session` — гра, яка почнеться: герой уже вибраний, пригода ще ні.
pub fn open(commands: &mut Commands, assets: &AssetServer, session: Session, selected: usize) {
    let (root, body) = spawn_screen(
        commands,
        assets,
        "ПРИГОДИ",
        "ВИБІР СЦЕНАРІЮ ТА КАМПАНІЇ",
        Frame::Adventure,
    );
    let previous = session.clone();
    commands.entity(root).insert((
        AdventureScreen(session),
        List::new(ALL.len(), selected),
        IgnoreBackdrop,
        Previous::new(move |commands, assets| {
            heroes::open(commands, assets, previous.slot, Some(&previous.save.hero));
        }),
    ));

    let scroll = scroll::spawn_plate(commands, assets, UiRect::axes(px(10), px(9)), false);
    commands.entity(scroll.content).with_children(|list| {
        for (index, adventure) in ALL.iter().enumerate() {
            spawn_row(list, assets, index, adventure, index + 1 == ALL.len());
        }
    });
    let column = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(58),
                top: px(47),
                width: px(272),
                height: px(385),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            },
            children![title_plate(assets, "ВИБРАТИ СЦЕНАРІЙ", px(32), 0.0)],
        ))
        .add_child(scroll.root)
        .id();
    commands
        .entity(body)
        .add_child(column)
        .with_children(|body| {
            body.spawn((
                Footer::new(1),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(58),
                    width: px(272),
                    bottom: px(12),
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                children![
                    (
                        CloseButton,
                        KeyButton::new(Key::Esc, "НАЗАД").narrow().build(assets)
                    ),
                    (
                        StartButton,
                        KeyButton::new(Key::Enter, "ПОЧАТИ")
                            .primary()
                            .narrow()
                            .build(assets)
                    ),
                ],
            ));
            spawn_picture(body, assets);
            spawn_details(body, assets);
        });
}

fn spawn_row(
    list: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    index: usize,
    adventure: &Adventure,
    is_last: bool,
) {
    // Лінія між рядками належить обгортці: рамкою самого рядка керує `ButtonFace`.
    list.spawn((
        Node {
            height: px(32),
            flex_shrink: 0.0,
            padding: UiRect::axes(px(6), px(1)),
            border: UiRect::bottom(px(if is_last { 0 } else { 1 })),
            ..default()
        },
        BorderColor::all(BRONZE.with_alpha(0.25)),
    ))
    .with_children(|line| {
        line.spawn((
            list_row(index, ButtonFace::bare()),
            Node {
                flex_grow: 1.0,
                padding: UiRect::axes(px(16), px(0)),
                align_items: AlignItems::Center,
                ..default()
            },
            children![
                text(assets, &adventure.title.to_uppercase(), 15.0),
                (SelectedOnly, laurels(assets, 34.0, px(-8), px(-4))),
            ],
        ));
    });
}

/// Табличка з назвою посеред поясу з меандром.
fn spawn_label(body: &mut ChildSpawnerCommands, assets: &AssetServer, label: &str, top: f32) {
    body.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(RIGHT),
            width: px(RIGHT_WIDTH),
            top: px(top),
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![title_plate(assets, label, px(27), 24.0)],
    ));
}

fn spawn_picture(body: &mut ChildSpawnerCommands, assets: &AssetServer) {
    spawn_label(body, assets, "ІЛЮСТРАЦІЯ", 9.0);
    body.spawn((
        plate(assets),
        Node {
            position_type: PositionType::Absolute,
            left: px(RIGHT),
            top: px(46),
            width: px(RIGHT_WIDTH),
            height: px(PICTURE.y + 18.0),
            ..centered()
        },
        children![(
            Node {
                border: UiRect::all(px(1.5)),
                ..default()
            },
            BorderColor::all(BRONZE),
            children![(
                Picture,
                ImageNode::default().with_mode(NodeImageMode::Stretch),
                Node {
                    width: px(PICTURE.x - 3.0),
                    height: px(PICTURE.y - 3.0),
                    ..default()
                },
            )],
        )],
    ));
}

fn spawn_details(body: &mut ChildSpawnerCommands, assets: &AssetServer) {
    spawn_label(body, assets, "ОПИС ПРИГОДИ", 299.0);
    body.spawn((
        plate(assets),
        Node {
            position_type: PositionType::Absolute,
            left: px(RIGHT),
            top: px(332),
            width: px(RIGHT_WIDTH),
            height: px(147),
            padding: UiRect::axes(px(12), px(11)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            (Detail::Title, colored_heading(assets, "", 18.0, GOLD)),
            (Detail::Summary, centered_text(assets, "", 14.0)),
            (
                Node {
                    width: percent(100),
                    padding: UiRect::top(px(7)),
                    border: UiRect::top(px(1)),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BorderColor::all(LINE),
                children![(Detail::Facts, text(assets, "", 12.0))],
            ),
        ],
    ));
}

fn on_activate(
    activate: On<Activate>,
    buttons: Query<(), With<StartButton>>,
    screen: Query<(Entity, &AdventureScreen, &List), With<Dialog>>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    if buttons.contains(activate.entity)
        && let Ok((root, screen, list)) = screen.single()
        && let Some(index) = list.selected
    {
        goals::open(&mut commands, &assets, screen.0.clone(), index);
        dialog::switch(&mut commands, root);
    }
}

/// Показує ілюстрацію та опис вибраної пригоди.
fn show(
    list: Query<&List, (With<AdventureScreen>, With<Dialog>)>,
    images: Res<Assets<Image>>,
    assets: Res<AssetServer>,
    mut picture: Query<&mut ImageNode, With<Picture>>,
    mut details: Query<(&Detail, &mut Text)>,
) {
    let Some(index) = list.single().ok().and_then(|list| list.selected) else {
        return;
    };
    let adventure = &ALL[index];
    for (detail, mut text) in &mut details {
        text.set_if_neq(Text(detail.of(adventure)));
    }
    let (name, part) = adventure.picture;
    let image = assets.load(format!("images/{name}.webp"));
    let size = images.get(&image).map(|image| image.size_f32());
    let rect = size.map(|size| match part {
        None => cover_rect(size, PICTURE),
        Some((center, width)) => {
            Rect::from_center_size(center, Vec2::new(width, width * PICTURE.y / PICTURE.x))
        }
    });
    for mut node in &mut picture {
        if node.image != image || node.rect != rect {
            node.image = image.clone();
            node.rect = rect;
        }
    }
}
