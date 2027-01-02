//! Спільні деталі великих екранів: табличка з назвою, «храм» з колонами, плити, кнопки й смуга поступу.

use bevy::{
    ecs::system::SystemParam,
    picking::hover::Hovered,
    prelude::*,
    text::LetterSpacing,
    ui::{Pressed, UiSystems, UiTransform, VisualBox},
    ui_widgets::{Activate, Button},
};

use crate::{
    dialog::{self, BACKDROP_ALPHA, Dialog, WINDOW_Z},
    menu::{BRONZE, MainContent, label_font},
};

const PLATE: Color = Color::srgb(0.93, 0.93, 0.93);
/// Тривалість зміни вигляду кнопки.
const FACE_SECS: f32 = 0.12;
/// Скільки пікселів картинок припадає на одиницю макета.
const TEXTURE_SCALE: f32 = 2.0;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, animate_bars)
        .add_systems(PostUpdate, draw_faces.before(UiSystems::Prepare))
        .add_observer(on_screen_close);
}

/// Екран на місці головного меню: назва й кнопки меню під ним ховаються.
#[derive(Component)]
pub struct Screen;

fn on_screen_close(
    closed: On<Remove<Dialog>>,
    dialogs: Query<Entity, With<Dialog>>,
    mut content: Query<&mut Visibility, With<MainContent>>,
) {
    if dialogs.iter().any(|dialog| dialog != closed.entity) {
        return;
    }
    for mut visibility in &mut content {
        *visibility = Visibility::Inherited;
    }
}

/// Створює екран і повертає його корінь та місце для вмісту між колонами.
pub fn spawn_screen(
    commands: &mut Commands,
    assets: &AssetServer,
    title: &str,
    subtitle: &str,
) -> (Entity, Entity) {
    let mut body = Entity::PLACEHOLDER;
    let root = commands
        .spawn((dialog::root(BACKDROP_ALPHA, WINDOW_Z), Screen))
        .with_children(|root| {
            root.spawn((
                plate(assets),
                Node {
                    width: px(480),
                    height: px(84),
                    margin: UiRect::bottom(px(34)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    heading(assets, title, 28.0),
                    text(assets, subtitle, 16.0),
                    laurel(assets, false, 100.0, px(-32), px(-6)),
                    laurel(assets, true, 100.0, px(-32), px(-6)),
                ],
            ));
            root.spawn(Node {
                width: px(664),
                height: px(492),
                ..default()
            })
            .with_children(|temple| {
                temple.spawn((
                    ImageNode::new(assets.load("images/ui/temple.webp"))
                        .with_mode(NodeImageMode::Stretch),
                    Node {
                        position_type: PositionType::Absolute,
                        // Завитки над карнизом і тінь виходять за межі храму.
                        left: px(-8),
                        top: px(-18),
                        width: px(680),
                        height: px(520),
                        ..default()
                    },
                ));
                temple.spawn((
                    ImageNode::new(assets.load("images/ui/medallion.webp")),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px((664.0 - 53.0) / 2.0),
                        top: px(-16.5),
                        width: px(53),
                        height: px(53),
                        ..default()
                    },
                ));
                body = temple
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: px(62),
                        right: px(62),
                        top: px(47),
                        // Нижній ряд кнопок лежить у поясі між постаментами.
                        bottom: px(12),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    })
                    .id();
            });
        })
        .id();
    (root, body)
}

/// Мармурова плита, кути якої не розтягуються.
pub fn plate(assets: &AssetServer) -> ImageNode {
    ImageNode::new(assets.load("images/ui/plate.webp"))
        .with_mode(NodeImageMode::Sliced(TextureSlicer {
            border: BorderRect::all(16.0 * TEXTURE_SCALE),
            max_corner_scale: 1.0 / TEXTURE_SCALE,
            ..default()
        }))
        .with_visual_box(VisualBox::BorderBox)
        .with_color(PLATE)
}

pub fn heading(assets: &AssetServer, label: &str, size: f32) -> impl Bundle + use<> {
    (
        Text::new(label),
        label_font(assets, size, 800),
        LetterSpacing::Px(1.0),
        TextColor(BRONZE),
    )
}

pub fn text(assets: &AssetServer, label: &str, size: f32) -> impl Bundle + use<> {
    (
        Text::new(label),
        label_font(assets, size, 500),
        TextColor(BRONZE),
    )
}

/// Лаврова гілка біля лівого або, дзеркально, правого краю.
pub fn laurel(
    assets: &AssetServer,
    mirrored: bool,
    height: f32,
    side: Val,
    top: Val,
) -> impl Bundle + use<> {
    let (left, right) = match mirrored {
        false => (side, auto()),
        true => (auto(), side),
    };
    (
        ImageNode::new(assets.load("images/ui/laurel.webp")),
        UiTransform::from_scale(Vec2::new(if mirrored { -1.0 } else { 1.0 }, 1.0)),
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            left,
            right,
            top,
            width: px(height * 60.0 / 110.0),
            height: px(height),
            ..default()
        },
    )
}

/// Кольори кнопки: заливка згори й знизу, рамка, зовнішня лінія та тінь.
#[derive(Clone, Copy)]
struct Palette([Srgba; 5]);

const IDLE: Palette = Palette([
    Srgba::new(0.92, 0.89, 0.83, 1.0),
    Srgba::new(0.81, 0.77, 0.69, 1.0),
    Srgba::new(0.52, 0.39, 0.23, 1.0),
    Srgba::new(1.0, 0.98, 0.92, 0.55),
    Srgba::new(0.15, 0.09, 0.02, 0.4),
]);
/// Під курсором або у фокусі клавіатури.
const LIT: Palette = Palette([
    Srgba::new(1.0, 0.96, 0.82, 1.0),
    Srgba::new(0.95, 0.84, 0.58, 1.0),
    Srgba::new(0.66, 0.4, 0.05, 1.0),
    Srgba::new(1.0, 0.8, 0.3, 1.0),
    Srgba::new(1.0, 0.72, 0.15, 0.9),
]);
/// Увімкнено або вибрано.
const SELECTED: Palette = Palette([
    Srgba::new(0.98, 0.85, 0.48, 1.0),
    Srgba::new(0.84, 0.62, 0.22, 1.0),
    Srgba::new(0.48, 0.29, 0.05, 1.0),
    Srgba::new(1.0, 0.93, 0.7, 0.7),
    Srgba::new(0.15, 0.09, 0.02, 0.4),
]);
/// Кнопка, що видаляє.
const DANGER: Palette = Palette([
    Srgba::new(0.91, 0.67, 0.61, 1.0),
    Srgba::new(0.77, 0.47, 0.42, 1.0),
    Srgba::new(0.46, 0.2, 0.16, 1.0),
    Srgba::new(1.0, 0.87, 0.82, 0.55),
    Srgba::new(0.15, 0.04, 0.02, 0.4),
]);
const DANGER_LIT: Palette = Palette([
    Srgba::new(1.0, 0.77, 0.7, 1.0),
    Srgba::new(0.89, 0.5, 0.43, 1.0),
    Srgba::new(0.62, 0.12, 0.08, 1.0),
    Srgba::new(1.0, 0.6, 0.5, 1.0),
    Srgba::new(1.0, 0.25, 0.12, 0.9),
]);
const DANGER_TEXT: Color = Color::srgb(0.3, 0.07, 0.05);

impl Palette {
    fn mix(self, other: Self, amount: f32) -> Self {
        Self(std::array::from_fn(|i| self.0[i].mix(&other.0[i], amount)))
    }
}

/// Вигляд кнопки: рамка однакової товщини з усіх боків, а під курсором
/// та у фокусі — світіння. Кольорами й рамкою вузла керує `draw_faces`.
#[derive(Component)]
#[require(BackgroundGradient, BorderColor, BoxShadow, Outline)]
pub struct ButtonFace {
    pub selected: bool,
    pub focused: bool,
    /// Без курсора й фокуса кнопку не видно, лише її напис.
    bare: bool,
    /// Червона: кнопка щось видаляє.
    danger: bool,
    /// Поточна сила вибору, світіння та натискання.
    shown: Vec3,
    /// Те, що вже намальовано: сила й масштаб.
    drawn: Option<(Vec3, f32)>,
}

impl Default for ButtonFace {
    fn default() -> Self {
        Self {
            selected: false,
            focused: false,
            bare: false,
            danger: false,
            shown: Vec3::ZERO,
            drawn: None,
        }
    }
}

impl ButtonFace {
    pub fn bare() -> Self {
        Self {
            bare: true,
            ..default()
        }
    }
}

fn draw_faces(
    time: Res<Time>,
    mut faces: Query<(
        &mut ButtonFace,
        &ComputedNode,
        &mut Node,
        &mut BackgroundGradient,
        &mut BorderColor,
        &mut BoxShadow,
        &mut Outline,
        Option<&Hovered>,
        Has<Pressed>,
    )>,
) {
    let step = Vec3::splat(time.delta_secs() / FACE_SECS);
    for (
        mut face,
        computed,
        mut node,
        mut fill,
        mut border,
        mut shadow,
        mut outline,
        hovered,
        pressed,
    ) in &mut faces
    {
        let lit = face.focused || hovered.is_some_and(|hovered| hovered.get());
        let target = Vec3::new(
            face.selected as u8 as f32,
            lit as u8 as f32,
            pressed as u8 as f32,
        );
        let shown = face.shown + (target - face.shown).clamp(-step, step);
        let state = (shown, computed.inverse_scale_factor());
        if face.drawn == Some(state) {
            continue;
        }
        face.shown = shown;
        face.drawn = Some(state);

        // Ціла кількість пікселів екрана: інакше боки рамки округлилися б по-різному.
        let pixel = computed.inverse_scale_factor();
        let line = |width: f32| px((width / pixel).round().max(1.0) * pixel);
        node.border = UiRect::all(line(1.5));
        node.border_radius = BorderRadius::all(px(4));

        // Вибрана кнопка світиться теж, але лишається золотою.
        let Vec3 {
            x: selected,
            y: lit,
            z: pressed,
        } = shown;
        let (idle, glowing) = match face.danger {
            true => (DANGER, DANGER_LIT),
            false => (IDLE, LIT),
        };
        let base = idle.mix(SELECTED, selected);
        let mut colors = base.mix(glowing, lit);
        for i in 0..2 {
            colors.0[i] = base.0[i].mix(&glowing.0[i], lit * (1.0 - 0.6 * selected));
        }
        let alpha = if face.bare { lit } else { 1.0 };
        let [top, bottom, edge, outer, glow] = colors.0.map(|color| {
            let dark = Srgba::BLACK.with_alpha(color.alpha);
            let color = color.mix(&dark, 0.14 * pressed);
            Color::from(color.with_alpha(color.alpha * alpha))
        });
        *fill = LinearGradient::to_bottom(vec![top.into(), bottom.into()]).into();
        *border = BorderColor::all(edge);
        *outline = Outline::new(line(1.0), px(0), outer);
        *shadow = BoxShadow::new(
            glow,
            px(0),
            px(2.0 * (1.0 - lit)),
            px(2.0 * lit * (1.0 - pressed)),
            px(4.0 + 7.0 * lit),
        );
    }
}

/// Нижній ряд кнопок екрана.
#[derive(Component)]
pub struct Footer {
    /// Кнопка головної дії: на неї фокус потрапляє спершу.
    main: usize,
    /// Кнопка у фокусі клавіатури.
    focused: Option<usize>,
}

impl Footer {
    pub fn new(main: usize) -> Self {
        Self {
            main,
            focused: None,
        }
    }

    pub fn is_focused(&self) -> bool {
        self.focused.is_some()
    }
}

/// Перехід стрілками між вмістом екрана та нижнім рядом кнопок.
#[derive(SystemParam)]
pub struct FooterFocus<'w, 's> {
    footers: Query<'w, 's, (&'static mut Footer, &'static Children)>,
    faces: Query<'w, 's, (&'static mut ButtonFace, &'static Visibility)>,
    commands: Commands<'w, 's>,
}

impl FooterFocus<'_, '_> {
    /// Ставить у фокус кнопку головної дії або знімає фокус.
    pub fn set(&mut self, focused: bool) {
        for (mut footer, buttons) in &mut self.footers {
            let is_visible = |index: &usize| {
                self.faces
                    .get(buttons[*index])
                    .is_ok_and(|(_, visibility)| *visibility != Visibility::Hidden)
            };
            // Головну дію може бути сховано: тоді фокус отримує перша видима кнопка.
            let mut order = [footer.main].into_iter().chain(0..buttons.len());
            footer.focused = order.find(is_visible).filter(|_| focused);
            Self::show(&footer, buttons, &mut self.faces);
        }
    }

    /// Обробляє клавіші, коли фокус унизу. `false` — вони належать вмісту екрана.
    pub fn handle(&mut self, keys: &ButtonInput<KeyCode>) -> bool {
        for (mut footer, buttons) in &mut self.footers {
            let Some(current) = footer.focused else {
                continue;
            };
            let is_visible = |index: &usize| {
                self.faces
                    .get(buttons[*index])
                    .is_ok_and(|(_, visibility)| *visibility != Visibility::Hidden)
            };
            if !is_visible(&current) {
                footer.focused = None;
            } else if keys.just_pressed(KeyCode::ArrowLeft) {
                footer.focused = (0..current).rev().find(is_visible).or(footer.focused);
            } else if keys.just_pressed(KeyCode::ArrowRight) {
                footer.focused = (current + 1..buttons.len())
                    .find(is_visible)
                    .or(footer.focused);
            } else if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
                self.commands.trigger(Activate {
                    entity: buttons[current],
                });
            } else {
                return false;
            }
            Self::show(&footer, buttons, &mut self.faces);
            return true;
        }
        false
    }

    /// Рядок, на який переходить фокус стрілками вгору та вниз. За крайнім рядком
    /// фокус потрапляє до кнопок унизу, а з них — на протилежний край списку.
    pub fn step_rows(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        row: Option<usize>,
        count: usize,
    ) -> Option<usize> {
        let down = keys.just_pressed(KeyCode::ArrowDown);
        if !down && !keys.just_pressed(KeyCode::ArrowUp) {
            return None;
        }
        let in_footer = self.footers.iter().any(|(footer, _)| footer.is_focused());
        let last = count - 1;
        let next = match (down, in_footer) {
            (true, true) => 0,
            (false, true) => last,
            (true, false) if row != Some(last) => row.map_or(0, |row| row + 1),
            (false, false) if row.is_some_and(|row| row > 0) => row? - 1,
            _ => {
                self.set(true);
                return row;
            }
        };
        self.set(false);
        Some(next)
    }

    fn show(
        footer: &Footer,
        buttons: &Children,
        faces: &mut Query<(&'static mut ButtonFace, &'static Visibility)>,
    ) {
        for (index, button) in buttons.iter().enumerate() {
            if let Ok((mut face, _)) = faces.get_mut(button) {
                face.focused = footer.focused == Some(index);
            }
        }
    }
}

/// Кнопка-плита з підказкою клавіші. `label` — додаткові компоненти напису.
pub fn key_button(
    assets: &AssetServer,
    key: &str,
    label: &str,
    marker: impl Bundle,
) -> impl Bundle {
    labelled_button(assets, key, label, marker, false)
}

/// Червона кнопка «Видалити».
pub fn delete_button(assets: &AssetServer, key: &str) -> impl Bundle {
    labelled_button(assets, key, "ВИДАЛИТИ", (), true)
}

fn labelled_button(
    assets: &AssetServer,
    key: &str,
    label: &str,
    marker: impl Bundle,
    danger: bool,
) -> impl Bundle {
    let face = || ButtonFace {
        danger,
        ..default()
    };
    let color = TextColor(if danger { DANGER_TEXT } else { BRONZE });
    (
        Button,
        face(),
        Hovered::default(),
        Node {
            height: px(34),
            padding: UiRect::axes(px(14), px(0)),
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            (
                face(),
                Node {
                    height: px(20),
                    padding: UiRect::axes(px(7), px(0)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(Text::new(key), label_font(assets, 11.0, 700), color)],
            ),
            (
                Text::new(label),
                label_font(assets, 15.0, 750),
                color,
                // Оптичний центр великих літер трохи вищий за центр рядка.
                Node {
                    top: px(0.6),
                    ..default()
                },
                marker,
            ),
        ],
    )
}

/// Золоте заповнення смуги поступу; плавно наздоганяє `target` (від 0 до 1).
#[derive(Component, Default)]
pub struct BarFill {
    pub target: f32,
    pub shown: f32,
}

/// Смуга поступу. `marker` додається до її заповнення поруч із `BarFill`.
pub fn spawn_bar(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    width: f32,
    marker: impl Bundle,
) {
    parent
        .spawn((
            ImageNode::new(assets.load("images/ui/bar.webp")).with_mode(NodeImageMode::Sliced(
                TextureSlicer {
                    border: BorderRect::axes(44.0 * TEXTURE_SCALE, 0.0),
                    ..default()
                },
            )),
            Node {
                width: px(width),
                height: px(36),
                ..default()
            },
        ))
        .with_children(|bar| {
            bar.spawn(Node {
                position_type: PositionType::Absolute,
                left: px(24),
                right: px(24),
                top: px(11),
                bottom: px(11),
                ..default()
            })
            .with_children(|slot| {
                slot.spawn((
                    marker,
                    BarFill::default(),
                    ImageNode::new(assets.load("images/ui/bar_fill.webp")).with_mode(
                        NodeImageMode::Sliced(TextureSlicer {
                            border: BorderRect::axes(7.0 * TEXTURE_SCALE, 0.0),
                            ..default()
                        }),
                    ),
                    Node {
                        width: percent(0),
                        height: percent(100),
                        ..default()
                    },
                    children![(
                        ImageNode::new(assets.load("images/ui/spark.webp")),
                        Node {
                            position_type: PositionType::Absolute,
                            right: px(-24),
                            top: px(-25),
                            width: px(48),
                            height: px(64),
                            ..default()
                        },
                    )],
                ));
            });
        });
}

fn animate_bars(time: Res<Time>, mut bars: Query<(&mut BarFill, &mut Node)>) {
    for (mut bar, mut node) in &mut bars {
        if bar.shown == bar.target {
            continue;
        }
        let rest = bar.target - bar.shown;
        bar.shown = if rest.abs() < 0.002 {
            bar.target
        } else {
            bar.shown + rest * (1.0 - (-12.0 * time.delta_secs()).exp())
        };
        node.width = percent(bar.shown * 100.0);
    }
}
