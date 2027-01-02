//! Екран «Вибір завантаження»: чотири слоти збережень.

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button},
};

use crate::{
    GameState,
    dialog::{self, CloseButton, Dialog, Fade},
    game, loading,
    saves::{self, AUTOSAVE, SLOTS, Save, Session, Slot},
    temple::{
        self, ButtonFace, Footer, FooterFocus, delete_button, heading, key_button, laurel, plate,
        text,
    },
};

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (handle_keys, confirm_with_enter, show_selection).chain(),
    )
    .add_observer(on_activate);
}

#[derive(Component)]
struct SaveScreen {
    selected: usize,
    slots: Vec<Slot>,
    list: Entity,
}

#[derive(Component)]
struct SlotRow(usize);

/// Прикраса, яку видно лише на вибраному слоті.
#[derive(Component)]
struct SlotLaurel(usize);

#[derive(Component)]
struct LoadButton;

#[derive(Component)]
struct DeleteButton;

#[derive(Component)]
struct LoadLabel;

/// Попап, що перепитує про видалення слота.
#[derive(Component)]
struct ConfirmDelete(usize);

#[derive(Component)]
struct ConfirmButton;

pub fn open(commands: &mut Commands, assets: &AssetServer, images: &mut Assets<Image>) {
    let (root, body) =
        temple::spawn_screen(commands, assets, "ВИБІР ЗАВАНТАЖЕННЯ", "ЗБЕРЕЖЕНІ ІГРИ");
    let list = commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            ..default()
        })
        .id();
    let footer = commands
        .spawn((
            Footer::new(1),
            Node {
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            children![
                (CloseButton, key_button(assets, "ESC", "НАЗАД", ())),
                (
                    LoadButton,
                    key_button(assets, "ENTER", "ЗАВАНТАЖИТИ", LoadLabel)
                ),
                (DeleteButton, delete_button(assets, "DEL")),
            ],
        ))
        .id();
    commands.entity(body).add_children(&[list, footer]);

    let slots = spawn_slots(commands, assets, images, list);
    commands.entity(root).insert(SaveScreen {
        selected: 0,
        slots,
        list,
    });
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
                        "{} • Час у грі {}\n{}",
                        game::PLACE,
                        save.played(),
                        save.date()
                    ),
                ),
            };
            list.spawn((
                SlotRow(index),
                Button,
                ButtonFace::default(),
                Hovered::default(),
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
                    width: px(106),
                    height: px(62),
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
                row.spawn((
                    SlotLaurel(index),
                    laurel(assets, true, 62.0, px(16), px(12)),
                ));
            });
        }
    });
    slots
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
    let rect = crate::menu::cover_rect(image.size_f32(), Vec2::new(106.0, 62.0));
    Some((images.add(image), rect))
}

fn on_activate(
    activate: On<Activate>,
    rows: Query<&SlotRow>,
    load: Query<(), With<LoadButton>>,
    delete: Query<(), With<DeleteButton>>,
    confirm: Query<(), With<ConfirmButton>>,
    popups: Query<(Entity, &ConfirmDelete), With<Dialog>>,
    mut screen: Query<&mut SaveScreen, With<Dialog>>,
    mut footer: FooterFocus,
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(mut screen) = screen.single_mut() else {
        return;
    };
    if let Ok(row) = rows.get(activate.entity) {
        footer.set(false);
        select(&mut screen, row.0);
    } else if load.contains(activate.entity) {
        start(&mut commands, &screen);
    } else if delete.contains(activate.entity) {
        ask_to_delete(&mut commands, &assets, &screen);
    } else if confirm.contains(activate.entity)
        && let Ok((popup, slot)) = popups.single()
    {
        dialog::close(&mut commands, popup);
        delete_slot(&mut commands, &assets, &mut images, &mut screen, slot.0);
    }
}

/// Enter у попапі натискає «Видалити».
fn confirm_with_enter(
    keys: Res<ButtonInput<KeyCode>>,
    popups: Query<(), (With<ConfirmDelete>, With<Dialog>, Without<Fade>)>,
    button: Query<Entity, With<ConfirmButton>>,
    mut commands: Commands,
) {
    if !popups.is_empty()
        && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
        && let Ok(entity) = button.single()
    {
        commands.trigger(Activate { entity });
    }
}

fn handle_keys(
    keys: Res<ButtonInput<KeyCode>>,
    // Поки екран проявляється, Enter ще належить кнопці меню, яка його відкрила.
    mut screen: Query<&mut SaveScreen, (With<Dialog>, Without<Fade>)>,
    popups: Query<(), With<ConfirmDelete>>,
    mut footer: FooterFocus,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let (Ok(mut screen), true) = (screen.single_mut(), popups.is_empty()) else {
        return;
    };
    if footer.handle(&keys) {
        return;
    }
    if let Some(slot) = footer.step_rows(&keys, Some(screen.selected), SLOTS) {
        // Перехід до кнопок унизу не змінює вибраного слота.
        if slot != screen.selected {
            select(&mut screen, slot);
        }
    } else if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        start(&mut commands, &screen);
    } else if keys.just_pressed(KeyCode::Delete) {
        ask_to_delete(&mut commands, &assets, &screen);
    }
}

fn select(screen: &mut SaveScreen, slot: usize) {
    screen.selected = slot;
}

/// Продовжує збережену гру або починає нову в порожньому слоті.
fn start(commands: &mut Commands, screen: &SaveScreen) {
    let save = match &screen.slots[screen.selected] {
        Slot::Saved(save) => save.clone(),
        Slot::Empty => Save::default(),
        Slot::Damaged => return,
    };
    commands.insert_resource(Session {
        slot: screen.selected,
        save,
    });
    loading::load(commands, GameState::InGame);
}

/// Видалене збереження не повернути, тому спершу перепитуємо.
fn ask_to_delete(commands: &mut Commands, assets: &AssetServer, screen: &SaveScreen) {
    let number = screen.selected + 1;
    let details = match &screen.slots[screen.selected] {
        Slot::Empty => return,
        Slot::Damaged => format!("Слот {number} • Пошкоджене збереження"),
        Slot::Saved(save) => format!(
            "Слот {number} • {} • Час у грі {}",
            game::PLACE,
            save.played()
        ),
    };
    commands
        .spawn((
            dialog::root(0.6, dialog::POPUP_Z),
            ConfirmDelete(screen.selected),
        ))
        .with_children(|root| {
            root.spawn((
                plate(assets),
                Node {
                    width: px(480),
                    padding: UiRect::axes(px(24), px(22)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(4),
                    ..default()
                },
            ))
            .with_children(|panel| {
                panel.spawn(heading(assets, "ВИДАЛИТИ ЗБЕРЕЖЕННЯ?", 26.0));
                panel.spawn(text(assets, &details, 16.0));
                panel.spawn(text(assets, "Повернути його буде неможливо.", 16.0));
                panel.spawn((
                    Node {
                        margin: UiRect::top(px(16)),
                        column_gap: px(16),
                        ..default()
                    },
                    children![
                        (CloseButton, key_button(assets, "ESC", "СКАСУВАТИ", ())),
                        (ConfirmButton, delete_button(assets, "ENTER")),
                    ],
                ));
            });
        });
}

fn delete_slot(
    commands: &mut Commands,
    assets: &AssetServer,
    images: &mut Assets<Image>,
    screen: &mut SaveScreen,
    slot: usize,
) {
    if let Err(error) = saves::delete(slot) {
        error!("не вдалося видалити збереження: {error}");
    }
    commands.entity(screen.list).despawn_children();
    screen.slots = spawn_slots(commands, assets, images, screen.list);
}

/// Показує вибраний слот і підписує кнопки відповідно до нього.
fn show_selection(
    screen: Query<&SaveScreen>,
    footers: Query<&Footer>,
    mut rows: Query<(&SlotRow, &mut ButtonFace)>,
    mut laurels: Query<(&SlotLaurel, &mut Visibility)>,
    mut load: Query<&mut Text, With<LoadLabel>>,
    mut buttons: Query<
        (&mut Visibility, Has<DeleteButton>),
        (
            Or<(With<LoadButton>, With<DeleteButton>)>,
            Without<SlotLaurel>,
        ),
    >,
) {
    let Ok(screen) = screen.single() else {
        return;
    };
    let visible = |yes| match yes {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    };
    let in_footer = footers.iter().any(Footer::is_focused);
    for (row, mut face) in &mut rows {
        face.selected = row.0 == screen.selected;
        face.focused = face.selected && !in_footer;
    }
    for (laurel, mut visibility) in &mut laurels {
        visibility.set_if_neq(visible(laurel.0 == screen.selected));
    }
    let slot = &screen.slots[screen.selected];
    let label = match slot {
        Slot::Empty => "НОВА ГРА",
        _ => "ЗАВАНТАЖИТИ",
    };
    for mut text in &mut load {
        if text.0 != label {
            text.0 = label.into();
        }
    }
    for (mut visibility, is_delete) in &mut buttons {
        let usable = match slot {
            Slot::Empty => !is_delete,
            Slot::Damaged => is_delete,
            Slot::Saved(_) => true,
        };
        visibility.set_if_neq(visible(usable));
    }
}
