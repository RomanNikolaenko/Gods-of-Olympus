//! Кнопки-плити: вигляд у всіх станах і підказка клавіші.

use std::f32::consts::TAU;

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::{InteractionDisabled, Pressed, UiSystems},
    ui_widgets::Button,
};

use super::theme::{BRONZE, centered, label_font};

/// Відступ напису від боків кнопки.
const WIDE_PADDING: f32 = 14.0;
/// Тривалість зміни вигляду кнопки.
const FACE_SECS: f32 = 0.12;

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, draw_faces.before(UiSystems::Prepare))
        .add_observer(on_disable)
        .add_observer(on_enable);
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
/// Головна дія вікна: жовта, дихає світінням, а під курсором нею біжить відблиск.
const PRIMARY: Palette = Palette([
    Srgba::new(1.0, 0.91, 0.5, 1.0),
    Srgba::new(0.95, 0.72, 0.2, 1.0),
    Srgba::new(0.58, 0.35, 0.03, 1.0),
    Srgba::new(1.0, 0.95, 0.7, 0.9),
    Srgba::new(1.0, 0.76, 0.15, 0.75),
]);
const PRIMARY_LIT: Palette = Palette([
    Srgba::new(1.0, 0.97, 0.68, 1.0),
    Srgba::new(1.0, 0.82, 0.3, 1.0),
    Srgba::new(0.72, 0.43, 0.02, 1.0),
    Srgba::new(1.0, 0.92, 0.5, 1.0),
    Srgba::new(1.0, 0.8, 0.2, 1.0),
]);
/// Один подих світіння головної кнопки.
const BREATH_SECS: f32 = 2.4;
/// Відблиск пробігає кнопкою й повертається після короткої паузи.
const SHEEN_SECS: f32 = 0.7;
const SHEEN_PAUSE_SECS: f32 = 0.6;
const DANGER_TEXT: Color = Color::srgb(0.3, 0.07, 0.05);

impl Palette {
    fn mix(self, other: Self, amount: f32) -> Self {
        Self(std::array::from_fn(|i| self.0[i].mix(&other.0[i], amount)))
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Tone {
    #[default]
    Plain,
    Primary,
    Danger,
}

impl Tone {
    fn text(self) -> TextColor {
        TextColor(match self {
            Self::Danger => DANGER_TEXT,
            _ => BRONZE,
        })
    }
}

/// Вигляд кнопки: рамка однакової товщини з усіх боків, а під курсором
/// та у фокусі — світіння. Кольорами й рамкою вузла керує `draw_faces`.
#[derive(Component)]
#[require(BackgroundGradient, BorderColor, BoxShadow, Outline)]
pub struct ButtonFace {
    pub selected: bool,
    pub focused: bool,
    /// Кнопка бліда й не відгукується; задає компонент `InteractionDisabled`.
    disabled: bool,
    /// Кнопку без курсора, фокуса й вибору не видно, лише її напис.
    bare: bool,
    tone: Tone,
    /// Скільки секунд триває відблиск головної кнопки.
    sheen: f32,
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
            disabled: false,
            bare: false,
            tone: Tone::Plain,
            sheen: 0.0,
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

/// Наскільки видно заблоковану кнопку та її напис.
const DISABLED_ALPHA: f32 = 0.45;

fn on_disable(
    disabled: On<Add<InteractionDisabled>>,
    children: Query<&Children>,
    mut parts: Query<(Option<&mut ButtonFace>, Option<&mut TextColor>)>,
) {
    set_disabled(disabled.entity, true, &children, &mut parts);
}

fn on_enable(
    enabled: On<Remove<InteractionDisabled>>,
    children: Query<&Children>,
    mut parts: Query<(Option<&mut ButtonFace>, Option<&mut TextColor>)>,
) {
    set_disabled(enabled.entity, false, &children, &mut parts);
}

fn set_disabled(
    button: Entity,
    disabled: bool,
    children: &Query<&Children>,
    parts: &mut Query<(Option<&mut ButtonFace>, Option<&mut TextColor>)>,
) {
    for entity in [button]
        .into_iter()
        .chain(children.iter_descendants(button))
    {
        let Ok((face, color)) = parts.get_mut(entity) else {
            continue;
        };
        if let Some(mut face) = face {
            face.disabled = disabled;
            // Кнопку треба перемалювати, навіть якщо курсор і фокус не змінилися.
            face.drawn = None;
        }
        if let Some(mut color) = color {
            color
                .0
                .set_alpha(if disabled { DISABLED_ALPHA } else { 1.0 });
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
        let lit = !face.disabled && (face.focused || hovered.is_some_and(|hovered| hovered.get()));
        let target = Vec3::new(
            face.selected as u8 as f32,
            lit as u8 as f32,
            pressed as u8 as f32,
        );
        let shown = face.shown + (target - face.shown).clamp(-step, step);
        let state = (shown, computed.inverse_scale_factor());
        // Напис клавіші всередині головної кнопки теж жовтий, але спокійний.
        let alive = face.tone == Tone::Primary && hovered.is_some() && !face.disabled;
        if !alive && face.drawn == Some(state) {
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
        let (idle, glowing) = match face.tone {
            _ if face.disabled => (IDLE, LIT),
            Tone::Plain => (IDLE, LIT),
            Tone::Primary => (PRIMARY, PRIMARY_LIT),
            Tone::Danger => (DANGER, DANGER_LIT),
        };
        let base = idle.mix(SELECTED, selected);
        let mut colors = base.mix(glowing, lit);
        for i in 0..2 {
            colors.0[i] = base.0[i].mix(&glowing.0[i], lit * (1.0 - 0.6 * selected));
        }
        let alpha = match face.disabled {
            true => DISABLED_ALPHA,
            false if face.bare => lit.max(selected),
            false => 1.0,
        };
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
        if alive {
            let breath = 0.5 - 0.5 * (time.elapsed_secs() * TAU / BREATH_SECS).cos();
            let size = (1.0 + 2.5 * breath).lerp(3.5, lit) * (1.0 - pressed);
            *shadow = BoxShadow::new(glow, px(0), px(0), px(size), px(7.0 + 5.0 * breath));

            face.sheen = match lit > 0.0 {
                true => (face.sheen + time.delta_secs()) % (SHEEN_SECS + SHEEN_PAUSE_SECS),
                false => 0.0,
            };
            // Смуга світла заходить з-за лівого краю й ховається за правим.
            let center = -25.0 + 150.0 * (face.sheen / SHEEN_SECS).min(1.0);
            let clear = Color::WHITE.with_alpha(0.0);
            fill.0.push(
                LinearGradient::new(
                    LinearGradient::TO_RIGHT + 0.35,
                    vec![
                        ColorStop::new(clear, percent(center - 18.0)),
                        ColorStop::new(Color::WHITE.with_alpha(0.75 * lit), percent(center)),
                        ColorStop::new(clear, percent(center + 18.0)),
                    ],
                )
                .into(),
            );
        }
    }
}

/// Клавіша, що натискає кнопку. Підписує її та працює, коли вікно з кнопкою найвище.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Key {
    Esc,
    Enter,
    Delete,
    N,
    R,
}

impl Key {
    fn label(self) -> &'static str {
        match self {
            Self::Esc => "ESC",
            Self::Enter => "ENTER",
            Self::Delete => "DEL",
            Self::N => "N",
            Self::R => "R",
        }
    }

    pub fn just_pressed(self, keys: &ButtonInput<KeyCode>) -> bool {
        match self {
            Self::Esc => keys.just_pressed(KeyCode::Escape),
            Self::Enter => keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]),
            Self::Delete => keys.just_pressed(KeyCode::Delete),
            Self::N => keys.just_pressed(KeyCode::KeyN),
            Self::R => keys.just_pressed(KeyCode::KeyR),
        }
    }
}

/// Напис кнопки з клавішею.
#[derive(Component)]
pub struct ButtonLabel;

/// Кнопка-плита з підказкою клавіші, яка її натискає.
pub struct KeyButton<'a> {
    key: Key,
    label: &'a str,
    tone: Tone,
    padding: f32,
}

impl<'a> KeyButton<'a> {
    pub fn new(key: Key, label: &'a str) -> Self {
        Self {
            key,
            label,
            tone: Tone::Plain,
            padding: WIDE_PADDING,
        }
    }

    /// Жовта кнопка головної дії вікна.
    pub fn primary(self) -> Self {
        Self {
            tone: Tone::Primary,
            ..self
        }
    }

    /// Червона кнопка, що видаляє.
    pub fn danger(self) -> Self {
        Self {
            tone: Tone::Danger,
            ..self
        }
    }

    /// Менші відступи, для вузького місця.
    pub fn narrow(self) -> Self {
        Self {
            padding: 8.0,
            ..self
        }
    }

    pub fn build(self, assets: &AssetServer) -> impl Bundle + use<> {
        let Self {
            key,
            label,
            tone,
            padding,
        } = self;
        (
            key,
            Button,
            ButtonFace { tone, ..default() },
            Hovered::default(),
            Node {
                height: px(34),
                padding: UiRect::axes(px(padding), px(0)),
                column_gap: px(if padding < WIDE_PADDING { 6 } else { 8 }),
                ..centered()
            },
            children![
                toned_key_cap(assets, key, tone, padding / 2.0),
                (
                    ButtonLabel,
                    Text::new(label),
                    label_font(assets, 15.0, 750),
                    tone.text(),
                    // Оптичний центр великих літер трохи вищий за центр рядка.
                    Node {
                        top: px(0.6),
                        ..default()
                    },
                ),
            ],
        )
    }
}

/// Клавіша з підписом, як на кнопках.
pub fn key_cap(assets: &AssetServer, key: Key) -> impl Bundle + use<> {
    toned_key_cap(assets, key, Tone::Plain, WIDE_PADDING / 2.0)
}

fn toned_key_cap(assets: &AssetServer, key: Key, tone: Tone, padding: f32) -> impl Bundle + use<> {
    (
        ButtonFace { tone, ..default() },
        Node {
            height: px(20),
            top: px(0.6),
            padding: UiRect::axes(px(padding), px(0)),
            align_items: AlignItems::Center,
            ..default()
        },
        children![(
            Text::new(key.label()),
            label_font(assets, 11.0, 700),
            tone.text(),
            // Проміжок після останньої літери зсуває напис ліворуч.
            Node {
                left: px(0.5),
                ..default()
            },
        )],
    )
}
