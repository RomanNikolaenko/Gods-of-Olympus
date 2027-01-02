//! Екран «Вибір та створення героя»: звідси починається нова гра.

use bevy::{
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    text::EditableText,
    ui_widgets::Activate,
};

use super::adventures;
use crate::{
    heroes::{Hero, Heroes, NAME_LENGTH},
    saves::{self, Save, Session},
    ui::{
        BRONZE, ButtonFace, FooterFocus, Frame, Key, KeyButton, LINE, List, SubmitButton,
        TextField, UiSet, centered, centered_text,
        dialog::{self, CloseButton, Dialog, IgnoreBackdrop, TopDialog},
        footer, heading, list_row, navigate, plate, scroll, spawn_confirm, spawn_screen, text,
        text_field, title_plate, visible,
    },
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, focus_field.in_set(UiSet::Keys).before(navigate))
        .add_systems(Update, show.in_set(UiSet::Show))
        .add_observer(on_activate);
}

const LIST_WIDTH: f32 = 262.0;
const PANEL_WIDTH: f32 = 266.0;
const ROW_HEIGHT: f32 = 42.0;
const PROMPT: &str = "Введіть ім'я:";
const ERROR: Color = Color::srgb(0.66, 0.1, 0.05);

#[derive(Component)]
struct HeroScreen {
    heroes: Heroes,
    /// Куди збережеться нова гра.
    save_slot: usize,
    /// Вузол, у якому лежать рядки героїв.
    rows: Entity,
    /// Чому героя не створено та ім'я, якого це стосується.
    error: Option<(&'static str, String)>,
}

impl HeroScreen {
    fn hero(&self, list: &List) -> Option<&Hero> {
        self.heroes.0.get(list.selected?)
    }
}

/// Підказка над полем; на її місці з'являється й помилка.
#[derive(Component)]
struct Prompt;

#[derive(Component)]
struct Chosen;

#[derive(Component, Clone, Copy, PartialEq)]
enum Action {
    Create,
    Delete,
    Play,
}

/// `save_slot` — куди збережеться гра, яку почне вибраний герой, `hero` — кого вибрати відразу.
pub fn open(commands: &mut Commands, assets: &AssetServer, save_slot: usize, hero: Option<&str>) {
    let (root, body) = spawn_screen(
        commands,
        assets,
        "ВИБІР ТА СТВОРЕННЯ ГЕРОЯ",
        "ОБЕРІТЬ СВОГО ГЕРОЯ АБО СТВОРІТЬ НОВОГО",
        Frame::Narrow,
    );
    let heroes = Heroes::read();
    let column = |width: f32| Node {
        width: px(width),
        flex_direction: FlexDirection::Column,
        row_gap: px(7),
        ..default()
    };
    let scroll = scroll::spawn(commands, false);
    let columns = commands
        .spawn(Node {
            height: px(385),
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|columns| {
            columns
                .spawn((
                    column(LIST_WIDTH),
                    children![title_plate(assets, "СПИСОК ГЕРОЇВ", px(32), 0.0)],
                ))
                .add_child(scroll.root);
            columns.spawn(column(PANEL_WIDTH)).with_children(|right| {
                right.spawn(title_plate(assets, "КЕРУВАННЯ ГЕРОЄМ", px(32), 0.0));
                spawn_creation(right, assets);
                spawn_deletion(right, assets);
            });
        })
        .id();
    spawn_rows(commands, assets, scroll.content, &heroes);
    let footer = commands
        .spawn((
            footer(1),
            children![
                (CloseButton, KeyButton::new(Key::Esc, "НАЗАД").build(assets)),
                (
                    Action::Play,
                    KeyButton::new(Key::Enter, "ВИБРАТИ ГЕРОЯ ТА ЙТИ ДАЛІ")
                        .primary()
                        .build(assets)
                ),
            ],
        ))
        .id();
    commands.entity(body).add_children(&[columns, footer]);
    let selected = hero.and_then(|name| heroes.0.iter().position(|hero| hero.name == name));
    commands.entity(root).insert((
        List::new(heroes.0.len(), selected.unwrap_or(heroes.latest())),
        HeroScreen {
            heroes,
            save_slot,
            rows: scroll.content,
            error: None,
        },
        IgnoreBackdrop,
    ));
}

/// Мармурова плита із заголовком над тонкою лінією, на половину висоти колонки.
fn panel(assets: &AssetServer, title: &str) -> impl Bundle {
    (
        plate(assets),
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            padding: UiRect::axes(px(14), px(13)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        children![(
            Node {
                padding: UiRect::bottom(px(7)),
                border: UiRect::bottom(px(1)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(LINE),
            children![heading(assets, title, 14.0)],
        )],
    )
}

fn spawn_creation(parent: &mut ChildSpawnerCommands, assets: &AssetServer) {
    parent
        .spawn(panel(assets, "СТВОРЕННЯ НОВОГО ГЕРОЯ"))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                })
                .with_children(|group| {
                    group.spawn((centered(), children![(Prompt, text(assets, PROMPT, 14.0))]));
                    group.spawn(text_field(assets, NAME_LENGTH, |c| {
                        c.is_alphanumeric() || " '’-".contains(c)
                    }));
                });
            panel.spawn((
                Action::Create,
                SubmitButton,
                KeyButton::new(Key::N, "СТВОРИТИ ГЕРОЯ")
                    .primary()
                    .build(assets),
            ));
        });
}

fn spawn_deletion(parent: &mut ChildSpawnerCommands, assets: &AssetServer) {
    parent
        .spawn(panel(assets, "ВИДАЛЕННЯ ГЕРОЯ"))
        .with_children(|panel| {
            panel.spawn((
                Node {
                    margin: UiRect::axes(px(0), auto()),
                    ..centered()
                },
                children![(Chosen, centered_text(assets, "", 14.0))],
            ));
            panel.spawn((
                Action::Delete,
                KeyButton::new(Key::Delete, "ВИДАЛИТИ ГЕРОЯ")
                    .danger()
                    .build(assets),
            ));
        });
}

fn spawn_rows(commands: &mut Commands, assets: &AssetServer, rows: Entity, heroes: &Heroes) {
    commands.entity(rows).with_children(|list| {
        if heroes.0.is_empty() {
            list.spawn((
                Node {
                    margin: UiRect::top(px(24)),
                    ..centered()
                },
                children![centered_text(
                    assets,
                    "Героїв ще немає.\nСтворіть першого праворуч.",
                    14.0
                )],
            ));
        }
        for (index, hero) in heroes.0.iter().enumerate() {
            list.spawn((
                list_row(index, ButtonFace::default()),
                Node {
                    height: px(ROW_HEIGHT),
                    flex_shrink: 0.0,
                    // Інакше край списку обрізав би світіння рядка.
                    margin: UiRect::new(px(3), px(3), px(2), px(4)),
                    flex_direction: FlexDirection::Column,
                    ..centered()
                },
                children![
                    heading(assets, &hero.name.to_uppercase(), 15.0),
                    text(assets, &hero.last_played(), 13.0)
                ],
            ));
        }
    });
}

fn on_activate(
    activate: On<Activate>,
    actions: Query<&Action>,
    mut screen: Query<(Entity, &mut HeroScreen, &mut List), With<Dialog>>,
    mut field: Single<(Entity, &mut EditableText), With<TextField>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let (Ok((root, mut screen, mut list)), Ok(action)) =
        (screen.single_mut(), actions.get(activate.entity))
    else {
        return;
    };
    match action {
        Action::Create => {
            let name = field.1.value().to_string();
            match screen.heroes.create(&name) {
                Ok(index) => {
                    screen.heroes.write();
                    field.1.clear();
                    focus.clear();
                    refresh(&mut commands, &assets, &screen, &mut list, index);
                }
                Err(error) => {
                    screen.error = Some((error, name));
                    focus.set(field.0, FocusCause::Navigated);
                }
            }
        }
        Action::Delete => ask_to_delete(&mut commands, &assets, &screen, &list),
        // Герой вибраний, далі — вибір пригоди.
        Action::Play => {
            if let Some(hero) = screen.hero(&list) {
                let session = Session {
                    slot: screen.save_slot,
                    save: Save {
                        hero: hero.name.clone(),
                        ..default()
                    },
                };
                adventures::open(&mut commands, &assets, session, 0);
                dialog::switch(&mut commands, root);
            }
        }
    }
}

/// Перебудовує список після змін і вибирає в ньому героя з номером `selected`.
fn refresh(
    commands: &mut Commands,
    assets: &AssetServer,
    screen: &HeroScreen,
    list: &mut List,
    selected: usize,
) {
    *list = List::new(screen.heroes.0.len(), selected);
    commands.entity(screen.rows).despawn_children();
    spawn_rows(commands, assets, screen.rows, &screen.heroes);
}

/// Tab, а також N і Enter, коли їхні кнопки ще не діють, ведуть до поля з ім'ям.
fn focus_field(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    top: TopDialog,
    screens: Query<(&HeroScreen, &List)>,
    field: Query<(Entity, &EditableText), With<TextField>>,
    mut focus: ResMut<InputFocus>,
    mut footer: FooterFocus,
) {
    let (Some(root), Ok((field, name))) = (top.ready(), field.single()) else {
        return;
    };
    let Ok((screen, list)) = screens.get(root) else {
        return;
    };
    if focus.get() == Some(field) {
        return;
    }
    let no_name = name.value().to_string().trim().is_empty();
    let no_hero = screen.hero(list).is_none() && !footer.is_focused(root);
    for (key, leads) in [
        (KeyCode::Tab, true),
        (KeyCode::KeyN, no_name),
        (KeyCode::Enter, no_hero),
        (KeyCode::NumpadEnter, no_hero),
    ] {
        // Клавішу вже використано: далі вона нічого не натискає.
        if leads && keys.clear_just_pressed(key) {
            footer.set(root, false);
            focus.set(field, FocusCause::Navigated);
        }
    }
}

fn ask_to_delete(commands: &mut Commands, assets: &AssetServer, screen: &HeroScreen, list: &List) {
    let (Some(hero), Some(index)) = (screen.hero(list), list.selected) else {
        return;
    };
    let note = match saves::slots_of(&hero.name).len() {
        0 => "Збережених ігор у нього немає.".into(),
        count => format!("Разом із ним зникнуть його збережені ігри: {count}."),
    };
    spawn_confirm(
        commands,
        assets,
        "ВИДАЛИТИ ГЕРОЯ?",
        &format!("{} • {}", hero.name.to_uppercase(), hero.last_played()),
        &note,
        move |commands| commands.run_system_cached_with(delete_hero, index),
    );
}

/// Видаляє героя разом з усіма його іграми.
fn delete_hero(
    In(index): In<usize>,
    screen: Single<(&mut HeroScreen, &mut List), With<Dialog>>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let (mut screen, mut list) = screen.into_inner();
    if index >= screen.heroes.0.len() {
        return;
    }
    let hero = screen.heroes.0.remove(index);
    for slot in saves::slots_of(&hero.name) {
        if let Err(error) = saves::delete(slot) {
            error!("не вдалося видалити збереження: {error}");
        }
    }
    screen.heroes.write();
    let selected = index.min(screen.heroes.0.len().saturating_sub(1));
    refresh(&mut commands, &assets, &screen, &mut list, selected);
}

/// Показує вибраного героя, помилку та доступні дії.
fn show(
    screen: Query<(&HeroScreen, &List)>,
    field: Query<&EditableText, With<TextField>>,
    mut prompt: Query<(&mut Text, &mut TextColor), With<Prompt>>,
    mut chosen: Query<&mut Text, (With<Chosen>, Without<Prompt>)>,
    mut buttons: Query<(&Action, &mut Visibility, &mut Node)>,
) {
    let Ok((screen, list)) = screen.single() else {
        return;
    };
    // Помилка зникає, щойно ім'я змінили.
    let error = screen
        .error
        .as_ref()
        .filter(|(_, bad)| field.iter().any(|name| name.value() == bad.as_str()));
    for (mut text, mut color) in &mut prompt {
        text.set_if_neq(Text::new(error.map_or(PROMPT, |(message, _)| message)));
        color.set_if_neq(TextColor(if error.is_some() { ERROR } else { BRONZE }));
    }
    let hero = screen.hero(list);
    for mut text in &mut chosen {
        text.set_if_neq(Text(hero.map_or(
            "Героя не обрано.\nВиберіть його у списку.".into(),
            |hero| {
                format!(
                    "Обрано: {}\nЗбережені ігри теж зникнуть",
                    hero.name.to_uppercase()
                )
            },
        )));
    }
    for (action, mut visibility, mut node) in &mut buttons {
        match action {
            Action::Create => {}
            Action::Play => _ = visibility.set_if_neq(visible(hero.is_some())),
            Action::Delete => {
                let display = match hero {
                    Some(_) => Display::Flex,
                    None => Display::None,
                };
                if node.display != display {
                    node.display = display;
                }
            }
        }
    }
}
