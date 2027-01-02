//! Автооновлення: одна перевірка під час запуску гри, попап із пропозицією та екран встановлення.

use std::{
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::Ordering,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Instant,
};

use bevy::{
    prelude::*,
    ui::UiTransform,
    ui_widgets::{Activate, ControlOrientation, ScrollArea, Scrollbar, ScrollbarThumb},
};

use crate::{
    GameState,
    dialog::{self, CloseButton, Dialog, Locked},
    menu::ribbon_button,
    settings::Settings,
    temple::{self, BarFill, ButtonFace, heading, key_button, laurel, plate, spawn_bar, text},
};
use updater::{
    PUBLIC_KEY, clean_up,
    online::{self, Progress, Release},
};

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, check_for_update)
        .add_systems(
            Update,
            (
                receive_events,
                open_popup.run_if(in_state(GameState::MainMenu).and_then(resource_exists::<Offer>)),
                show_progress,
            )
                .chain(),
        )
        .add_systems(Update, (scroll_notes_with_keys, show_scrollbar, spin))
        .add_observer(on_accept)
        .add_observer(on_popup_closed);
}

/// Повідомлення з фонових потоків: мережа не повинна гальмувати гру.
enum Event {
    Found(Release),
    Installed,
    Failed(String),
}

#[derive(Resource)]
struct Updater {
    sender: Sender<Event>,
    receiver: Mutex<Receiver<Event>>,
    progress: Arc<Progress>,
}

/// Нова версія, про яку гравець ще не вирішив.
#[derive(Resource)]
struct Offer(Release);

/// Попап із пропозицією оновитися.
#[derive(Component)]
struct Popup;

#[derive(Component)]
struct AcceptButton;

/// Екран встановлення та його частини, що змінюються.
#[derive(Component)]
struct UpdateScreen {
    started: Instant,
    status: Entity,
    footer: Entity,
}

/// Список змін, який прокручується.
#[derive(Component)]
struct Notes;

#[derive(Component)]
struct NotesScrollbar;

#[derive(Component)]
struct Spinner;

fn check_for_update(mut commands: Commands, settings: Res<Settings>) {
    let enabled = settings.check_updates;
    let (sender, receiver) = channel();
    commands.insert_resource(Updater {
        sender: sender.clone(),
        receiver: Mutex::new(receiver),
        progress: default(),
    });
    thread::spawn(move || {
        if let Ok((_, root)) = online::location() {
            clean_up(&root);
        }
        if !enabled {
            return;
        }
        match online::find_update(&online::manifest_url(), &online::current_version()) {
            Ok(Some(release)) => _ = sender.send(Event::Found(release)),
            Ok(None) => {}
            // Без інтернету гра має просто запуститися.
            Err(error) => warn!("не вдалося перевірити оновлення: {error}"),
        }
    });
}

fn receive_events(
    mut commands: Commands,
    updater: Res<Updater>,
    assets: Res<AssetServer>,
    screens: Query<(Entity, &UpdateScreen)>,
    mut texts: Query<&mut Text>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(event) = updater.receiver.lock().unwrap().try_recv() else {
        return;
    };
    let failure = match event {
        Event::Found(release) => {
            commands.insert_resource(Offer(release));
            return;
        }
        Event::Installed => match restart() {
            Ok(()) => {
                exit.write(AppExit::Success);
                return;
            }
            Err(error) => error.to_string(),
        },
        Event::Failed(error) => error,
    };

    error!("не вдалося оновити гру: {failure}");
    for (root, screen) in &screens {
        commands.entity(root).remove::<Locked>();
        if let Ok(mut text) = texts.get_mut(screen.status) {
            text.0 = "Не вдалося оновити гру.\nСпробуйте ще раз під час наступного запуску.".into();
        }
        commands
            .entity(screen.footer)
            .despawn_children()
            .with_child((CloseButton, key_button(&assets, "ESC", "ЗАКРИТИ", ())));
    }
}

fn restart() -> std::io::Result<()> {
    let (exe, root) = online::location().map_err(std::io::Error::other)?;
    // Після заміни файлів `current_exe` може вказувати на стару копію.
    let exe = root.join(exe.file_name().unwrap_or_default());
    Command::new(exe).current_dir(root).spawn().map(drop)
}

fn open_popup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    offer: Res<Offer>,
    dialogs: Query<(), With<Dialog>>,
) {
    // Інше вікно не перериваємо: попап з'явиться, щойно його закриють.
    if !dialogs.is_empty() {
        return;
    }
    let mut message = format!(
        "Вийшла версія {}. У вас встановлено {}.",
        offer.0.version,
        online::current_version(),
    );
    let notes = short_notes(&offer.0.notes);
    if !notes.is_empty() {
        message += &format!("\nЩо нового: {notes}");
    }
    let parts = dialog::spawn(&mut commands, &assets, "ДОСТУПНЕ ОНОВЛЕННЯ", &message);
    commands.entity(parts.root).insert(Popup);
    commands.entity(parts.buttons).with_children(|row| {
        row.spawn((AcceptButton, ribbon_button(&assets, "ОНОВИТИ", 230.0)));
        row.spawn((CloseButton, ribbon_button(&assets, "ВІДХИЛИТИ", 230.0)));
    });
}

fn on_accept(
    activate: On<Activate>,
    accept: Query<(), With<AcceptButton>>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    updater: Res<Updater>,
    offer: Option<Res<Offer>>,
    popups: Query<Entity, (With<Popup>, With<Dialog>)>,
) {
    let (true, Some(offer)) = (accept.contains(activate.entity), offer) else {
        return;
    };
    if popups.is_empty() {
        return;
    }
    for popup in &popups {
        dialog::close(&mut commands, popup);
    }
    open_screen(&mut commands, &assets, &offer.0);
    start_install(&updater, offer.0.clone());
}

/// Екран встановлення: хід завантаження зверху, список змін під ним.
fn open_screen(commands: &mut Commands, assets: &AssetServer, release: &Release) {
    let (root, body) = temple::spawn_screen(
        commands,
        assets,
        "АВТООНОВЛЕННЯ ГРИ",
        "ПЕРЕВІРКА ТА ВСТАНОВЛЕННЯ ОНОВЛЕНЬ",
    );
    let section = |height: f32| {
        (
            plate(assets),
            Node {
                height: px(height),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(px(12)),
                ..default()
            },
        )
    };
    let status = commands
        .spawn((text(assets, "", 16.0), TextLayout::justify(Justify::Center)))
        .id();
    let progress = commands
        .spawn(section(168.0))
        .with_children(|section| {
            section.spawn((
                ButtonFace::default(),
                Node {
                    height: px(38),
                    padding: UiRect::axes(px(22), px(0)),
                    margin: UiRect::bottom(px(9)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![heading(
                    assets,
                    &format!("ВСТАНОВЛЕННЯ ОНОВЛЕННЯ • ВЕРСІЯ {}", release.version),
                    16.0
                )],
            ));
        })
        .add_child(status)
        .with_children(|section| {
            section
                .spawn(Node {
                    margin: UiRect::top(px(9)),
                    ..default()
                })
                .with_children(|row| {
                    spawn_bar(row, assets, 400.0, ());
                    row.spawn(laurel(assets, false, 58.0, px(-34), px(-11)));
                    row.spawn(laurel(assets, true, 58.0, px(-34), px(-11)));
                });
        })
        .id();

    let notes = commands
        .spawn((
            Notes,
            ScrollArea,
            Node {
                flex_grow: 1.0,
                // Інакше довгий текст розтягнув би список замість прокрутки.
                flex_basis: px(0),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            children![(
                text(assets, &notes_list(&release.notes), 15.0),
                Node {
                    width: percent(100),
                    // Прокрутка працює для вмісту, який не стискається.
                    flex_shrink: 0.0,
                    ..default()
                },
            )],
        ))
        .id();
    let scrollbar = commands
        .spawn((
            NotesScrollbar,
            Scrollbar::new(notes, ControlOrientation::Vertical, 24.0),
            Visibility::Hidden,
            Node {
                width: px(8),
                height: percent(100),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.3, 0.22, 0.12, 0.3)),
            children![(
                ScrollbarThumb {
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.69, 0.47, 0.16)),
            )],
        ))
        .id();
    let list = commands
        .spawn(Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            column_gap: px(10),
            padding: UiRect::axes(px(8), px(4)),
            ..default()
        })
        .add_children(&[notes, scrollbar])
        .id();
    let patch = commands
        .spawn(section(204.0))
        .with_child((
            ButtonFace::default(),
            Node {
                padding: UiRect::axes(px(26), px(6)),
                margin: UiRect::bottom(px(4)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            children![
                heading(assets, "ПРИМІТКИ ДО ПАТЧУ", 15.0),
                text(assets, "ЩО НОВОГО", 12.0),
            ],
        ))
        .add_child(list)
        .id();

    let footer = commands
        .spawn((
            Node {
                height: px(34),
                column_gap: px(10),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            children![
                (
                    Spinner,
                    ImageNode::new(assets.load("images/ui/medallion.webp")),
                    Node {
                        width: px(26),
                        height: px(26),
                        ..default()
                    },
                ),
                text(
                    assets,
                    "Будь ласка, не закривайте гру під час оновлення…",
                    15.0
                ),
            ],
        ))
        .id();
    commands
        .entity(body)
        .add_children(&[progress, patch, footer]);
    commands.entity(root).insert((
        Locked,
        UpdateScreen {
            started: Instant::now(),
            status,
            footer,
        },
    ));
}

/// Опис змін для списку: пункти, позначені «-» або «*», отримують крапку.
fn notes_list(notes: &str) -> String {
    let lines: Vec<String> = notes
        .trim()
        .lines()
        .map(|line| {
            let line = line.trim();
            match line.strip_prefix("- ").or(line.strip_prefix("* ")) {
                Some(item) => format!("• {item}"),
                None => line.into(),
            }
        })
        .collect();
    match lines.is_empty() {
        true => "Опису змін немає.".into(),
        false => lines.join("\n"),
    }
}

/// Опис змін одним рядком, який вміщується в попап.
fn short_notes(notes: &str) -> String {
    const LIMIT: usize = 120;
    let line = notes.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= LIMIT {
        return line;
    }
    let cut: String = line.chars().take(LIMIT).collect();
    format!("{}…", cut.trim_end())
}

/// Відмова діє до наступного запуску гри.
fn on_popup_closed(_: On<Remove<Popup>>, mut commands: Commands) {
    commands.remove_resource::<Offer>();
}

fn start_install(updater: &Updater, release: Release) {
    let sender = updater.sender.clone();
    let progress = updater.progress.clone();
    thread::spawn(move || {
        let result = online::location()
            .and_then(|(exe, root)| online::install(&release, PUBLIC_KEY, &root, &exe, &progress));
        _ = sender.send(match result {
            Ok(()) => Event::Installed,
            Err(error) => Event::Failed(error.to_string()),
        });
    });
}

fn show_progress(
    updater: Res<Updater>,
    screens: Query<&UpdateScreen, With<Locked>>,
    mut bars: Query<&mut BarFill>,
    mut texts: Query<&mut Text>,
) {
    for screen in &screens {
        let done = updater.progress.done.load(Ordering::Relaxed);
        let total = updater.progress.total.load(Ordering::Relaxed);
        let message = progress_text(done, total, screen.started.elapsed().as_secs_f64());
        if let Ok(mut text) = texts.get_mut(screen.status)
            && text.0 != message
        {
            text.0 = message;
        }
        if total > 0 {
            for mut bar in &mut bars {
                bar.target = (done as f64 / total as f64) as f32;
            }
        }
    }
}

/// Скільки завантажено, з якою швидкістю та скільки лишилося.
fn progress_text(done: u64, total: u64, secs: f64) -> String {
    if done == 0 {
        return "Підключення до сервера…\n".into();
    }
    let speed = done as f64 / secs.max(0.1);
    if total == 0 {
        return format!(
            "Завантажено: {}\nШвидкість: {}/с",
            size(done),
            size(speed as u64)
        );
    }
    if done >= total {
        return "Перевірка підпису та встановлення файлів…\nГра перезапуститься сама.".into();
    }
    let left = ((total - done) as f64 / speed).ceil() as u64;
    let left = match left {
        0..60 => format!("{left} с"),
        _ => format!("{} хв {} с", left / 60, left % 60),
    };
    format!(
        "Завантажено: {} з {} ({}%)\nШвидкість: {}/с • Залишилось: ~{left}",
        size(done),
        size(total),
        done * 100 / total,
        size(speed as u64),
    )
}

fn size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = bytes as f64 / MB;
    let text = if mb < 1024.0 {
        format!("{mb:.1} МБ")
    } else {
        format!("{:.2} ГБ", mb / 1024.0)
    };
    text.replace('.', ",")
}

/// Стрілки прокручують список змін так само, як коліщатко миші.
fn scroll_notes_with_keys(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut notes: Query<(&ComputedNode, &mut ScrollPosition), With<Notes>>,
) {
    let direction = keys.pressed(KeyCode::ArrowDown) as i8 - keys.pressed(KeyCode::ArrowUp) as i8;
    if direction == 0 {
        return;
    }
    for (node, mut position) in &mut notes {
        let range = (node.content_size().y - node.size().y) * node.inverse_scale_factor();
        position.y =
            (position.y + direction as f32 * 260.0 * time.delta_secs()).clamp(0.0, range.max(0.0));
    }
}

/// Смуга прокрутки потрібна, лише коли список не вміщується.
fn show_scrollbar(
    notes: Query<&ComputedNode, With<Notes>>,
    mut scrollbars: Query<&mut Visibility, With<NotesScrollbar>>,
) {
    let overflows = notes
        .iter()
        .any(|node| node.content_size().y > node.size().y + 1.0);
    for mut visibility in &mut scrollbars {
        visibility.set_if_neq(match overflows {
            true => Visibility::Inherited,
            false => Visibility::Hidden,
        });
    }
}

fn spin(time: Res<Time>, mut spinners: Query<&mut UiTransform, With<Spinner>>) {
    for mut transform in &mut spinners {
        transform.rotation = Rot2::radians(time.elapsed_secs_wrapped() * 2.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_shows_amount_speed_and_time_left() {
        const MB: u64 = 1024 * 1024;
        assert_eq!(
            progress_text(50 * MB, 200 * MB, 5.0),
            "Завантажено: 50,0 МБ з 200,0 МБ (25%)\nШвидкість: 10,0 МБ/с • Залишилось: ~15 с"
        );
        assert!(progress_text(MB, 200 * MB, 1.0).ends_with("~3 хв 19 с"));
        assert!(progress_text(200 * MB, 200 * MB, 5.0).contains("встановлення"));
    }

    #[test]
    fn notes_become_a_list() {
        assert_eq!(notes_list("Дари\n- один\n* два\n"), "Дари\n• один\n• два");
        assert_eq!(notes_list(" "), "Опису змін немає.");
    }
}
