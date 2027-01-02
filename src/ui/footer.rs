//! Нижній ряд кнопок екрана та фокус клавіатури в ньому.

use bevy::{ecs::system::SystemParam, prelude::*, ui_widgets::Activate};

use super::button::{ButtonFace, Key};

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

/// Нижній ряд: кнопки розходяться до країв. `main` — номер кнопки головної дії.
pub fn footer(main: usize) -> impl Bundle {
    (
        Footer::new(main),
        Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
    )
}

/// Перехід стрілками між вмістом екрана та нижнім рядом кнопок.
/// `root` усюди — корінь вікна, якому належить ряд.
#[derive(SystemParam)]
pub struct FooterFocus<'w, 's> {
    footers: Query<'w, 's, (Entity, &'static mut Footer, &'static Children)>,
    parents: Query<'w, 's, &'static ChildOf>,
    faces: Query<'w, 's, (&'static mut ButtonFace, &'static Visibility)>,
    commands: Commands<'w, 's>,
}

impl FooterFocus<'_, '_> {
    pub fn is_focused(&self, root: Entity) -> bool {
        self.footers.iter().any(|(entity, footer, _)| {
            footer.is_focused() && self.parents.root_ancestor(entity) == root
        })
    }

    /// Ставить у фокус кнопку головної дії або знімає фокус.
    pub fn set(&mut self, root: Entity, focused: bool) {
        for (entity, mut footer, buttons) in &mut self.footers {
            if self.parents.root_ancestor(entity) != root {
                continue;
            }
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
    pub fn handle(&mut self, root: Entity, keys: &ButtonInput<KeyCode>) -> bool {
        for (entity, mut footer, buttons) in &mut self.footers {
            if self.parents.root_ancestor(entity) != root {
                continue;
            }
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
            } else if Key::Enter.just_pressed(keys) {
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
        root: Entity,
        keys: &ButtonInput<KeyCode>,
        row: Option<usize>,
        count: usize,
    ) -> Option<usize> {
        let down = keys.just_pressed(KeyCode::ArrowDown);
        if !down && !keys.just_pressed(KeyCode::ArrowUp) {
            return None;
        }
        let in_footer = self.is_focused(root);
        let last = count.saturating_sub(1);
        let next = match (down, in_footer) {
            (true, true) => 0,
            (false, true) => last,
            (true, false) if row != Some(last) => row.map_or(0, |row| row + 1),
            (false, false) if row.is_some_and(|row| row > 0) => row? - 1,
            _ => {
                self.set(root, true);
                return row;
            }
        };
        self.set(root, false);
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
