//! Екран налаштувань: вкладки, рядки з перемикачами та кнопки «Скинути» й «Застосувати».

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button},
    window::{Monitor, PrimaryMonitor},
};

use crate::{
    settings::{Level, Settings},
    ui::{
        BRONZE, ButtonFace, FooterFocus, Frame, Key, KeyButton, List, ListRow, SelectedOnly, UiSet,
        centered,
        dialog::{CloseButton, Dialog, TopDialog},
        footer, label_font, laurels, list_row, plate, spawn_screen, text,
    },
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, handle_keys.in_set(UiSet::Keys))
        .add_systems(Update, show_values.in_set(UiSet::Show))
        .add_observer(on_activate);
}

/// Один рядок налаштувань.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Resolution,
    ScreenMode,
    Quality,
    Vsync,
    FpsLimit,
    Textures,
    Shadows,
    Water,
    Volume,
    Music,
    Effects,
    CameraSpeed,
    SaveOnExit,
    CheckUpdates,
    /// Підказка: клавіша та її дія. Змінити її не можна.
    Key(&'static str, &'static str),
}

const TABS: [(&str, &[Field]); 4] = [
    (
        "ГРАФІКА",
        &[
            Field::Resolution,
            Field::ScreenMode,
            Field::Quality,
            Field::Vsync,
            Field::FpsLimit,
            Field::Textures,
            Field::Shadows,
            Field::Water,
        ],
    ),
    ("ЗВУК", &[Field::Volume, Field::Music, Field::Effects]),
    (
        "КЕРУВАННЯ",
        &[
            Field::Key("Вибір у меню", "↑  ↓  або миша"),
            Field::Key("Підтвердити", "ENTER"),
            Field::Key("Зберегти гру й вийти в меню", "ESC"),
            Field::Key("Видалити збереження", "DEL"),
            Field::Key("Змінити налаштування", "←  →"),
            Field::Key("Наступна вкладка", "TAB"),
            Field::Key("Попередня вкладка", "SHIFT + TAB"),
            Field::Key("Скинути налаштування", "R"),
        ],
    ),
    (
        "ГЕЙМПЛЕЙ",
        &[Field::CameraSpeed, Field::SaveOnExit, Field::CheckUpdates],
    ),
];

const RESOLUTIONS: [UVec2; 8] = [
    UVec2::new(1280, 720),
    UVec2::new(1366, 768),
    UVec2::new(1600, 900),
    UVec2::new(1920, 1080),
    UVec2::new(2560, 1440),
    UVec2::new(2560, 1080),
    UVec2::new(3440, 1440),
    UVec2::new(3840, 2160),
];
const FPS_LIMITS: [u32; 7] = [30, 60, 75, 120, 144, 240, 0];

impl Field {
    fn label(self) -> &'static str {
        match self {
            Self::Resolution => "Роздільна здатність",
            Self::ScreenMode => "Режим екрана",
            Self::Quality => "Якість графіки",
            Self::Vsync => "Вертикальна синхронізація",
            Self::FpsLimit => "Обмеження кадрів",
            Self::Textures => "Якість текстур",
            Self::Shadows => "Тіні та освітлення",
            Self::Water => "Ефекти води",
            Self::Volume => "Загальна гучність",
            Self::Music => "Музика",
            Self::Effects => "Звукові ефекти",
            Self::CameraSpeed => "Швидкість камери",
            Self::SaveOnExit => "Зберігати гру при виході",
            Self::CheckUpdates => "Перевіряти оновлення при вході",
            Self::Key(label, _) => label,
        }
    }

    /// Стан перемикача; `None` — рядок не є перемикачем.
    fn toggle(self, settings: &mut Settings) -> Option<&mut bool> {
        match self {
            Self::Vsync => Some(&mut settings.vsync),
            Self::SaveOnExit => Some(&mut settings.save_on_exit),
            Self::CheckUpdates => Some(&mut settings.check_updates),
            _ => None,
        }
    }

    fn value(self, settings: &Settings, monitor: UVec2) -> String {
        let level = |level| match level {
            Level::Low => "НИЗЬКА",
            Level::Medium => "СЕРЕДНЯ",
            Level::High => "ВИСОКА",
            Level::Ultra => "УЛЬТРА",
        };
        let on = |on| if on { "УВІМК." } else { "ВИМК." }.to_string();
        match self {
            // На весь екран гра завжди займає роздільну здатність монітора.
            Self::Resolution if settings.fullscreen => size_label(monitor),
            Self::Resolution => size_label(settings.resolution),
            Self::ScreenMode if settings.fullscreen => "Повний екран".into(),
            Self::ScreenMode => "У вікні".into(),
            Self::Quality if !settings.is_preset() => "ВЛАСНА".into(),
            Self::Quality => level(settings.quality).into(),
            Self::Vsync => on(settings.vsync),
            Self::FpsLimit if settings.fps_limit == 0 => "Без обмеження".into(),
            Self::FpsLimit => format!("{} FPS", settings.fps_limit),
            Self::Textures => level(settings.textures).into(),
            Self::Shadows => level(settings.shadows).into(),
            Self::Water => level(settings.water).into(),
            Self::Volume => format!("{}%", settings.volume),
            Self::Music => format!("{}%", settings.music),
            Self::Effects => format!("{}%", settings.effects),
            Self::CameraSpeed => format!("{}%", settings.camera_speed),
            Self::SaveOnExit => on(settings.save_on_exit),
            Self::CheckUpdates => on(settings.check_updates),
            Self::Key(_, key) => key.into(),
        }
    }

    /// Змінює значення на крок уперед або назад.
    fn step(self, settings: &mut Settings, forward: bool, monitor: UVec2) {
        if let Some(value) = self.toggle(settings) {
            *value = !*value;
            return;
        }
        let percent = |value: &mut u32, min: u32, max: u32, by: u32| {
            *value = match forward {
                true => (*value + by).min(max),
                false => value.saturating_sub(by).max(min),
            };
        };
        match self {
            Self::Resolution if !settings.fullscreen => {
                let sizes: Vec<UVec2> = RESOLUTIONS
                    .into_iter()
                    .filter(|size| size.cmple(monitor).all())
                    .collect();
                settings.resolution = next(&sizes, settings.resolution, forward);
            }
            Self::ScreenMode => settings.fullscreen = !settings.fullscreen,
            Self::Quality => settings.set_quality(next(&Level::ALL, settings.quality, forward)),
            Self::FpsLimit => {
                settings.fps_limit = next(&FPS_LIMITS, settings.fps_limit, forward);
            }
            Self::Textures => settings.textures = next(&Level::ALL, settings.textures, forward),
            Self::Shadows => settings.shadows = next(&Level::ALL, settings.shadows, forward),
            Self::Water => settings.water = next(&Level::ALL, settings.water, forward),
            Self::Volume => percent(&mut settings.volume, 0, 100, 10),
            Self::Music => percent(&mut settings.music, 0, 100, 10),
            Self::Effects => percent(&mut settings.effects, 0, 100, 10),
            Self::CameraSpeed => percent(&mut settings.camera_speed, 25, 300, 25),
            _ => {}
        }
    }
}

/// Сусіднє значення списку по колу.
fn next<T: Copy + PartialEq>(values: &[T], current: T, forward: bool) -> T {
    let count = values.len();
    match values.iter().position(|value| *value == current) {
        Some(index) if forward => values[(index + 1) % count],
        Some(index) => values[(index + count - 1) % count],
        None => values.first().copied().unwrap_or(current),
    }
}

fn size_label(size: UVec2) -> String {
    let ratio = size.x as f32 / size.y.max(1) as f32;
    let names = [
        (16.0 / 9.0, " (16:9)"),
        (16.0 / 10.0, " (16:10)"),
        (21.0 / 9.0, " (21:9)"),
        (4.0 / 3.0, " (4:3)"),
    ];
    let name = names
        .into_iter()
        .find(|(value, _)| (value - ratio).abs() < 0.07)
        .map_or("", |(_, name)| name);
    format!("{} x {}{name}", size.x, size.y)
}

#[derive(Component)]
struct SettingsScreen {
    /// Зміни, які ще не застосовано.
    draft: Settings,
    tab: usize,
    monitor: UVec2,
    /// Плита, на якій лежать рядки вкладки.
    sheet: Entity,
}

impl SettingsScreen {
    fn field(&self, row: usize) -> Field {
        TABS[self.tab].1[row]
    }

    /// Змінює на крок значення рядка.
    fn step(&mut self, row: usize, forward: bool) {
        self.field(row).step(&mut self.draft, forward, self.monitor);
    }
}

#[derive(Component)]
struct ValueText(usize);

#[derive(Component)]
enum Action {
    Tab(usize),
    /// Стрілка біля значення рядка.
    Step {
        row: usize,
        forward: bool,
    },
    Reset,
    Apply,
}

pub fn open(
    commands: &mut Commands,
    assets: &AssetServer,
    settings: &Settings,
    monitor: Option<&Monitor>,
) {
    let (root, body) = spawn_screen(
        commands,
        assets,
        "НАЛАШТУВАННЯ",
        "НАЛАШТУВАННЯ ГРИ ТА ГРАФІКИ",
        Frame::Narrow,
    );
    let tabs = commands
        .spawn(Node {
            column_gap: px(6),
            ..default()
        })
        .with_children(|tabs| {
            for (index, (name, _)) in TABS.iter().enumerate() {
                tabs.spawn((
                    Action::Tab(index),
                    Button,
                    ButtonFace::default(),
                    Hovered::default(),
                    Node {
                        height: px(40),
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        ..centered()
                    },
                    children![
                        (
                            Text::new(*name),
                            label_font(assets, 14.0, 750),
                            TextColor(BRONZE)
                        ),
                        (SelectedOnly, laurels(assets, 26.0, px(7), px(7))),
                    ],
                ));
            }
        })
        .id();
    let sheet = commands
        .spawn((
            plate(assets),
            Node {
                height: px(330),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(20), px(12)),
                ..default()
            },
        ))
        .id();
    let footer = commands
        .spawn((
            footer(2),
            children![
                (CloseButton, KeyButton::new(Key::Esc, "НАЗАД").build(assets)),
                (
                    Action::Reset,
                    KeyButton::new(Key::R, "СКИНУТИ").build(assets)
                ),
                (
                    Action::Apply,
                    KeyButton::new(Key::Enter, "ЗАСТОСУВАТИ")
                        .primary()
                        .build(assets)
                ),
            ],
        ))
        .id();
    commands.entity(body).add_children(&[tabs, sheet, footer]);
    spawn_rows(commands, assets, sheet, 0);
    commands.entity(root).insert((
        SettingsScreen {
            draft: settings.clone(),
            tab: 0,
            monitor: monitor.map_or(UVec2::new(1920, 1080), |monitor| {
                UVec2::new(monitor.physical_width, monitor.physical_height)
            }),
            sheet,
        },
        List::plain(TABS[0].1.len()),
    ));
}

fn spawn_rows(commands: &mut Commands, assets: &AssetServer, sheet: Entity, tab: usize) {
    commands.entity(sheet).with_children(|sheet| {
        for (index, field) in TABS[tab].1.iter().enumerate() {
            if index > 0 {
                sheet.spawn((
                    ImageNode::solid_color(Color::srgb(0.7, 0.61, 0.48))
                        .with_mode(NodeImageMode::Stretch),
                    Node {
                        width: percent(100),
                        height: px(1),
                        ..default()
                    },
                ));
            }
            sheet
                .spawn(Node {
                    height: px(37),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(text(assets, field.label(), 15.5));
                    spawn_control(row, assets, index, *field);
                });
        }
    });
}

fn spawn_control(row: &mut ChildSpawnerCommands, assets: &AssetServer, index: usize, field: Field) {
    let is_toggle = field.toggle(&mut Settings::default()).is_some();
    let is_key = matches!(field, Field::Key(..));
    let mut control = row.spawn(Node {
        width: px(if is_toggle { 96 } else { 196 }),
        height: px(31),
        ..centered()
    });
    // Підказку клавіші не натиснути, тож і на курсор вона не відгукується.
    match is_key {
        true => control.insert(ButtonFace::default()),
        false => control.insert(list_row(index, ButtonFace::default())),
    };
    control.with_children(|control| {
        control.spawn((ValueText(index), text(assets, "", 14.0)));
        if is_key || is_toggle {
            return;
        }
        for mirrored in [false, true] {
            let (left, right) = match mirrored {
                false => (px(2), auto()),
                true => (auto(), px(2)),
            };
            control.spawn((
                Action::Step {
                    row: index,
                    forward: mirrored,
                },
                Button,
                ButtonFace::bare(),
                Hovered::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left,
                    right,
                    top: px(2),
                    bottom: px(2),
                    width: px(28),
                    ..centered()
                },
                children![(
                    Text::new(if mirrored { "›" } else { "‹" }),
                    label_font(assets, 22.0, 700),
                    TextColor(BRONZE),
                )],
            ));
        }
    });
}

fn switch_tab(
    commands: &mut Commands,
    assets: &AssetServer,
    screen: &mut SettingsScreen,
    list: &mut List,
    tab: usize,
) {
    if tab != screen.tab {
        screen.tab = tab;
        *list = List::plain(TABS[tab].1.len());
        commands.entity(screen.sheet).despawn_children();
        spawn_rows(commands, assets, screen.sheet, tab);
    }
}

fn apply(screen: &SettingsScreen, settings: &mut ResMut<Settings>) {
    if !settings.set_if_neq(screen.draft.clone()) {
        return;
    }
    if let Err(error) = settings.write() {
        error!("не вдалося зберегти налаштування: {error}");
    }
}

fn on_activate(
    activate: On<Activate>,
    actions: Query<&Action>,
    rows: Query<&ListRow>,
    mut screen: Query<(Entity, &mut SettingsScreen, &mut List), With<Dialog>>,
    mut footer: FooterFocus,
    mut settings: ResMut<Settings>,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let Ok((root, mut screen, mut list)) = screen.single_mut() else {
        return;
    };
    let screen = &mut *screen;
    // Клік по самому значенню перемикає лише «увімкнено — вимкнено».
    if let Ok(row) = rows.get(activate.entity)
        && let Some(value) = screen.field(row.0).toggle(&mut screen.draft)
    {
        *value = !*value;
    }
    match actions.get(activate.entity) {
        Ok(Action::Tab(tab)) => {
            footer.set(root, false);
            switch_tab(&mut commands, &assets, screen, &mut list, *tab);
        }
        Ok(Action::Step { row, forward }) => {
            footer.set(root, false);
            list.selected = Some(*row);
            screen.step(*row, *forward);
        }
        Ok(Action::Reset) => screen.draft = Settings::default(),
        Ok(Action::Apply) => apply(screen, &mut settings),
        Err(_) => {}
    }
}

/// Стрілки ліворуч і праворуч змінюють значення, Tab — вкладку.
fn handle_keys(
    keys: Res<ButtonInput<KeyCode>>,
    top: TopDialog,
    mut screens: Query<(&mut SettingsScreen, &mut List)>,
    mut footer: FooterFocus,
    mut commands: Commands,
    assets: Res<AssetServer>,
) {
    let Some(root) = top.ready() else {
        return;
    };
    let Ok((mut screen, mut list)) = screens.get_mut(root) else {
        return;
    };
    if keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::ArrowRight]) {
        if let Some(row) = list.selected
            && !footer.is_focused(root)
        {
            screen.step(row, keys.just_pressed(KeyCode::ArrowRight));
        }
    } else if keys.just_pressed(KeyCode::Tab) {
        let back = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        let step = if back { TABS.len() - 1 } else { 1 };
        let tab = (screen.tab + step) % TABS.len();
        footer.set(root, false);
        switch_tab(&mut commands, &assets, &mut screen, &mut list, tab);
    }
}

/// Показує поточні значення, вибрану вкладку та чи є що застосувати.
fn show_values(
    screen: Query<&SettingsScreen>,
    settings: Res<Settings>,
    mut values: Query<(&ValueText, &mut Text)>,
    mut faces: Query<(&mut ButtonFace, Option<&Action>, Option<&ListRow>)>,
) {
    let Ok(screen) = screen.single() else {
        return;
    };
    let fields = TABS[screen.tab].1;
    for (value, mut text) in &mut values {
        // Рядки попередньої вкладки можуть існувати ще мить.
        if let Some(field) = fields.get(value.0) {
            text.set_if_neq(Text(field.value(&screen.draft, screen.monitor)));
        }
    }
    let mut draft = screen.draft.clone();
    for (mut face, action, row) in &mut faces {
        match action {
            Some(Action::Tab(tab)) => face.selected = *tab == screen.tab,
            Some(Action::Apply) => face.selected = screen.draft != *settings,
            _ => {}
        }
        if let Some(field) = row.and_then(|row| fields.get(row.0)) {
            face.selected = field.toggle(&mut draft).is_some_and(|value| *value);
        }
    }
}

/// Монітор, на якому запущено гру.
pub type CurrentMonitor<'w, 's> = Query<'w, 's, &'static Monitor, With<PrimaryMonitor>>;

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: UVec2 = UVec2::new(1920, 1080);

    #[test]
    fn resolution_fits_the_monitor_and_is_fixed_in_fullscreen() {
        let mut settings = Settings::default();
        let mut seen = Vec::new();
        for _ in 0..4 {
            Field::Resolution.step(&mut settings, true, FULL_HD);
            seen.push(settings.resolution);
        }
        assert!(seen.iter().all(|size| size.cmple(FULL_HD).all()));
        assert_eq!(settings.resolution, UVec2::new(1600, 900), "повне коло");

        settings.fullscreen = true;
        Field::Resolution.step(&mut settings, true, FULL_HD);
        assert_eq!(settings.resolution, UVec2::new(1600, 900));
        assert_eq!(
            Field::Resolution.value(&settings, FULL_HD),
            "1920 x 1080 (16:9)"
        );
    }

    #[test]
    fn quality_sets_its_parts_and_shows_custom_mix() {
        let mut settings = Settings::default();
        Field::Quality.step(&mut settings, true, FULL_HD);
        assert_eq!(settings.shadows, Level::Ultra);
        Field::Shadows.step(&mut settings, false, FULL_HD);
        assert_eq!(Field::Quality.value(&settings, FULL_HD), "ВЛАСНА");
    }

    #[test]
    fn percents_stay_in_range() {
        let mut settings = Settings::default();
        Field::Volume.step(&mut settings, true, FULL_HD);
        assert_eq!(settings.volume, 100);
        for _ in 0..20 {
            Field::Volume.step(&mut settings, false, FULL_HD);
            Field::CameraSpeed.step(&mut settings, false, FULL_HD);
        }
        assert_eq!((settings.volume, settings.camera_speed), (0, 25));
    }
}
