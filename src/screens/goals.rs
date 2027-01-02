//! Екран «Цілі та статус»: завдання першого епізоду й передісторія перед початком гри.

use bevy::{prelude::*, ui_widgets::Activate};

use super::{adventures, loading};
use crate::{
    GameState,
    adventures::{ALL, Goal},
    heroes,
    saves::Session,
    ui::{
        BRONZE, Frame, Key, KeyButton, LINE, banner,
        dialog::{CloseButton, Dialog, IgnoreBackdrop, Previous, TopDialog},
        footer, heading, key_cap, laurels, plate, scroll, spawn_screen, text,
    },
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, start_with_right_click)
        .add_observer(on_activate);
}

const TABLE_EDGE: Color = Color::srgb(0.76, 0.56, 0.2);
/// Ширина колонки з цілями; решта належить їхньому стану.
const GOAL_WIDTH: f32 = 380.0;
/// Вища таблиця не лишила б місця опису, тому далі її рядки прокручуються.
const TABLE_MAX_HEIGHT: f32 = 184.0;

#[derive(Component)]
struct GoalsScreen(Session);

#[derive(Component)]
struct StartButton;

/// `session` — гра, яка почнеться, `index` — номер вибраної пригоди.
pub fn open(commands: &mut Commands, assets: &AssetServer, mut session: Session, index: usize) {
    let adventure = &ALL[index];
    session.save.adventure = adventure.id.into();
    let (root, body) = spawn_screen(
        commands,
        assets,
        &adventure.title.to_uppercase(),
        &format!("ЕПІЗОД: {} • ПОЧАТОК", adventure.place.to_uppercase()),
        Frame::Wide,
    );
    let previous = session.clone();
    commands.entity(root).insert((
        GoalsScreen(session),
        IgnoreBackdrop,
        Previous::new(move |commands, assets| {
            adventures::open(commands, assets, previous.clone(), index);
        }),
    ));

    let scroll = scroll::spawn_plate(
        commands,
        assets,
        UiRect::new(px(18), px(16), px(13), px(13)),
        true,
    );
    commands.entity(scroll.content).with_children(|content| {
        for paragraph in adventure.story.lines() {
            content.spawn((
                // Абзац починається з відступу.
                text(assets, &format!("\u{2003}{paragraph}"), 15.0),
                Node {
                    margin: UiRect::bottom(px(6)),
                    ..default()
                },
            ));
        }
    });
    let content = commands
        .spawn(Node {
            height: px(384),
            flex_direction: FlexDirection::Column,
            row_gap: px(7),
            ..default()
        })
        .with_children(|content| {
            content.spawn(banner(assets, "ЦІЛІ ТА СТАТУС", true));
            spawn_goals(content, assets, adventure.goals);
            content.spawn(banner(assets, "ОПИС ТА ПЕРЕДІСТОРІЯ", false));
        })
        .add_child(scroll.root)
        .id();
    let footer = commands
        .spawn((
            footer(2),
            children![
                (
                    CloseButton,
                    KeyButton::new(Key::Esc, "НАЗАД").narrow().build(assets)
                ),
                (
                    Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    children![
                        text(assets, "ПРАВИЙ КЛІК АБО", 13.0),
                        key_cap(assets, Key::Enter),
                        text(assets, "ДЛЯ ПРОДОВЖЕННЯ", 13.0),
                    ],
                ),
                (
                    StartButton,
                    KeyButton::new(Key::Enter, "ПОЧАТИ ГРУ ›")
                        .primary()
                        .narrow()
                        .build(assets)
                ),
            ],
        ))
        .id();
    commands.entity(body).add_children(&[content, footer]);
}

fn spawn_goals(parent: &mut ChildSpawnerCommands, assets: &AssetServer, goals: &[Goal]) {
    let rows = scroll::spawn(parent.commands_mut(), false);
    rows.fit_content(parent.commands_mut());
    parent
        .commands_mut()
        .entity(rows.content)
        .with_children(|table| {
            for goal in goals {
                spawn_line(
                    table,
                    |cell| {
                        cell.spawn(check_box());
                        cell.spawn(text(assets, goal.label, 13.0));
                    },
                    |cell| {
                        cell.spawn(text(assets, &goal.status(), 13.0));
                    },
                    false,
                );
            }
        });
    parent
        .spawn((
            plate(assets),
            BorderColor::all(TABLE_EDGE),
            Node {
                padding: UiRect::new(px(19), px(19), px(9), px(13)),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(4)),
                max_height: px(TABLE_MAX_HEIGHT),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ))
        .with_children(|table| {
            spawn_line(
                table,
                |cell| {
                    cell.spawn((
                        Node {
                            flex_grow: 1.0,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        children![heading(assets, "ЦІЛЬ", 14.0)],
                    ));
                },
                |cell| {
                    cell.spawn(heading(assets, "СТАТУС ЦІЛІ", 14.0));
                },
                true,
            );
            let id = table.target_entity();
            table.commands_mut().entity(id).add_child(rows.root);
            // Гілочки стоять посередині таблиці, хоч скільки в ній рядків.
            table.spawn(laurels(assets, 84.0, px(-22), auto()));
        });
}

/// Рядок таблиці: ціль, вертикальна лінія та її стан.
fn spawn_line(
    table: &mut ChildSpawnerCommands,
    goal: impl FnOnce(&mut ChildSpawnerCommands),
    status: impl FnOnce(&mut ChildSpawnerCommands),
    is_header: bool,
) {
    let line = BorderColor::all(LINE);
    table
        .spawn((
            Node {
                min_height: px(25),
                flex_shrink: 0.0,
                margin: UiRect::bottom(px(if is_header { 4 } else { 0 })),
                border: UiRect::bottom(px(if is_header { 1 } else { 0 })),
                ..default()
            },
            line,
        ))
        .with_children(|row| {
            row.spawn(Node {
                width: px(GOAL_WIDTH),
                flex_shrink: 0.0,
                column_gap: px(8),
                padding: UiRect::new(px(8), px(8), px(4), px(4)),
                // Квадратик і стан стоять навпроти першого рядка довгої цілі.
                align_items: AlignItems::FlexStart,
                ..default()
            })
            .with_children(goal);
            row.spawn((
                Node {
                    flex_grow: 1.0,
                    padding: UiRect::new(px(10), px(0), px(4), px(4)),
                    border: UiRect::left(px(1)),
                    align_items: AlignItems::FlexStart,
                    justify_content: match is_header {
                        true => JustifyContent::Center,
                        false => JustifyContent::FlexStart,
                    },
                    ..default()
                },
                line,
            ))
            .with_children(status);
        });
}

/// Порожній квадратик цілі: на початку епізоду ще нічого не виконано.
fn check_box() -> impl Bundle {
    (
        Node {
            width: px(15),
            height: px(15),
            margin: UiRect::top(px(1)),
            flex_shrink: 0.0,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(2)),
            ..default()
        },
        BorderColor::all(BRONZE.with_alpha(0.7)),
        BackgroundColor(Color::srgb(0.86, 0.82, 0.74)),
    )
}

fn on_activate(
    activate: On<Activate>,
    buttons: Query<(), With<StartButton>>,
    screen: Query<&GoalsScreen, With<Dialog>>,
    mut commands: Commands,
) {
    if buttons.contains(activate.entity)
        && let Ok(screen) = screen.single()
    {
        start(&mut commands, screen);
    }
}

fn start_with_right_click(
    mouse: Res<ButtonInput<MouseButton>>,
    top: TopDialog,
    screens: Query<&GoalsScreen>,
    mut commands: Commands,
) {
    if mouse.just_pressed(MouseButton::Right)
        && let Some(screen) = top.ready().and_then(|root| screens.get(root).ok())
    {
        start(&mut commands, screen);
    }
}

fn start(commands: &mut Commands, screen: &GoalsScreen) {
    heroes::mark_played(&screen.0.save.hero);
    commands.insert_resource(screen.0.clone());
    loading::load(commands, GameState::InGame);
}
