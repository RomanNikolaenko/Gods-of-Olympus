//! Екран «Вибір завантаження»: чотири слоти збережень.

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
    ui_widgets::Activate,
};

use super::{heroes as hero_screen, loading};
use crate::{
    GameState, adventures, game, heroes,
    saves::{self, AUTOSAVE, SLOTS, Save, Session, Slot},
    ui::{
        ButtonFace, ButtonLabel, Frame, Key, KeyButton, List, SelectedOnly, UiSet, cover_rect,
        dialog::{self, CloseButton, Dialog},
        footer, heading, laurel, list_row, spawn_confirm, spawn_screen, text, visible,
    },
};

/// Розмір мініатюри збереження.
const THUMBNAIL: Vec2 = Vec2::new(106.0, 62.0);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show_actions.in_set(UiSet::Show))
        .add_observer(on_activate);
}

#[derive(Component)]
struct SaveScreen {
    slots: Vec<Slot>,
    /// Вузол, у якому лежать рядки слотів.
    rows: Entity,
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Action {
    Load,
    Delete,
}

pub fn open(commands: &mut Commands, assets: &AssetServer, images: &mut Assets<Image>) {
    let (root, body) = spawn_screen(
        commands,
        assets,
        "ВИБІР ЗАВАНТАЖЕННЯ",
        "ЗБЕРЕЖЕНІ ІГРИ",
        Frame::Narrow,
    );
    let rows = commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            ..default()
        })
        .id();
    let footer = commands
        .spawn((
            footer(1),
            children![
                (CloseButton, KeyButton::new(Key::Esc, "НАЗАД").build(assets)),
                (
                    Action::Load,
                    KeyButton::new(Key::Enter, "ЗАВАНТАЖИТИ")
                        .primary()
                        .build(assets)
                ),
                (
                    Action::Delete,
                    KeyButton::new(Key::Delete, "ВИДАЛИТИ")
                        .danger()
                        .build(assets)
                ),
            ],
        ))
        .id();
    commands.entity(body).add_children(&[rows, footer]);

    let slots = spawn_slots(commands, assets, images, rows);
    commands
        .entity(root)
        .insert((SaveScreen { slots, rows }, List::new(SLOTS, 0)));
}

/// Читає збереження з диска й заповнює список.
fn spawn_slots(
    commands: &mut Commands,
    assets: &AssetServer,
    images: &mut Assets<Image>,
    list: Entity,
) -> Vec<Slot> {
    let slots: Vec<Slot> = (0..SLOTS).map(saves::read).collect();
    commands.entity(list).with_children(|list| {
        for (index, slot) in slots.iter().enumerate() {
            let (name, lines) = match slot {
                Slot::Empty => ("ПУСТИЙ", "Нове збереження доступне".into()),
                Slot::Damaged => ("ПОШКОДЖЕНИЙ", "Файл збереження не читається".into()),
                Slot::Saved(save) => (
                    if index == AUTOSAVE {
                        "АВТОЗБЕРЕЖЕННЯ"
                    } else {
                        "ЗБЕРЕЖЕННЯ"
                    },
                    format!(
                        "{}\nЧас у грі {} • {}",
                        place(save),
                        save.played(),
                        save.date()
                    ),
                ),
            };
            list.spawn((
                list_row(index, ButtonFace::default()),
                Node {
                    height: px(86),
                    padding: UiRect::axes(px(13), px(0)),
                    column_gap: px(16),
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|row| {
                let mut picture = row.spawn(Node {
                    width: px(THUMBNAIL.x),
                    height: px(THUMBNAIL.y),
                    ..default()
                });
                match thumbnail(index, slot, images) {
                    // Знімок обрізається до пропорцій рамки, а не сплющується.
                    Some((image, rect)) => picture.insert(ImageNode {
                        rect: Some(rect),
                        ..ImageNode::new(image)
                    }),
                    None => picture.insert(ButtonFace::default()),
                };
                row.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(3),
                        ..default()
                    },
                    children![
                        heading(assets, &format!("СЛОТ {} • {name}", index + 1), 18.0),
                        text(assets, &lines, 14.5),
                    ],
                ));
                row.spawn((SelectedOnly, laurel(assets, true, 62.0, px(16), px(12))));
            });
        }
    });
    slots
}

/// Хто грає і де.
fn place(save: &Save) -> String {
    let place = adventures::find(&save.adventure).map_or(game::PLACE, |found| found.title);
    match save.hero.as_str() {
        "" => place.into(),
        hero => format!("{hero} • {place}"),
    }
}

fn thumbnail(
    index: usize,
    slot: &Slot,
    images: &mut Assets<Image>,
) -> Option<(Handle<Image>, Rect)> {
    let Slot::Saved(_) = slot else {
        return None;
    };
    let image = Image::from_buffer(
        &saves::read_thumbnail(index)?,
        ImageType::Extension("webp"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::RENDER_WORLD,
    )
    .ok()?;
    let rect = cover_rect(image.size_f32(), THUMBNAIL);
    Some((images.add(image), rect))
}

fn on_activate(
    activate: On<Activate>,
    actions: Query<&Action>,
    screen: Query<(Entity, &SaveScreen, &List), With<Dialog>>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let Ok((root, screen, list)) = screen.single() else {
        return;
    };
    let index = list.selected.unwrap_or_default();
    let slot = &screen.slots[index];
    match actions.get(activate.entity) {
        Ok(Action::Load) => start(&mut commands, &assets, root, index, slot),
        Ok(Action::Delete) => ask_to_delete(&mut commands, &assets, index, slot),
        Err(_) => {}
    }
}

/// Продовжує збережену гру, а для порожнього слота спершу пропонує вибрати героя.
fn start(commands: &mut Commands, assets: &AssetServer, root: Entity, index: usize, slot: &Slot) {
    match slot {
        Slot::Saved(save) => {
            heroes::mark_played(&save.hero);
            commands.insert_resource(Session {
                slot: index,
                save: save.clone(),
            });
            loading::load(commands, GameState::InGame);
        }
        Slot::Empty => {
            hero_screen::open(commands, assets, index, None);
            dialog::switch(commands, root);
        }
        Slot::Damaged => {}
    }
}

fn ask_to_delete(commands: &mut Commands, assets: &AssetServer, index: usize, slot: &Slot) {
    let number = index + 1;
    let details = match slot {
        Slot::Empty => return,
        Slot::Damaged => format!("Слот {number} • Пошкоджене збереження"),
        Slot::Saved(save) => format!(
            "{}\nСлот {number} • Час у грі {}",
            place(save),
            save.played()
        ),
    };
    spawn_confirm(
        commands,
        assets,
        "ВИДАЛИТИ ЗБЕРЕЖЕННЯ?",
        &details,
        "Повернути його буде неможливо.",
        move |commands| commands.run_system_cached_with(delete_slot, index),
    );
}

fn delete_slot(
    In(index): In<usize>,
    mut screen: Single<&mut SaveScreen, With<Dialog>>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    if let Err(error) = saves::delete(index) {
        error!("не вдалося видалити збереження: {error}");
    }
    commands.entity(screen.rows).despawn_children();
    screen.slots = spawn_slots(&mut commands, &assets, &mut images, screen.rows);
}

/// Лишає кнопки, які підходять вибраному слоту.
fn show_actions(
    screen: Query<(&SaveScreen, &List)>,
    mut buttons: Query<(&Action, &Children, &mut Visibility)>,
    mut labels: Query<&mut Text, With<ButtonLabel>>,
) {
    let Ok((screen, list)) = screen.single() else {
        return;
    };
    let slot = &screen.slots[list.selected.unwrap_or_default()];
    for (action, parts, mut visibility) in &mut buttons {
        let usable = match slot {
            Slot::Empty => *action == Action::Load,
            Slot::Damaged => *action == Action::Delete,
            Slot::Saved(_) => true,
        };
        visibility.set_if_neq(visible(usable));
        if *action == Action::Load {
            let label = match slot {
                Slot::Empty => "НОВА ГРА",
                _ => "ЗАВАНТАЖИТИ",
            };
            for &part in parts {
                if let Ok(mut text) = labels.get_mut(part) {
                    text.set_if_neq(Text::new(label));
                }
            }
        }
    }
}
