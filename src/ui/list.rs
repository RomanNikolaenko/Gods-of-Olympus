//! Список, у якому вибирають один рядок мишею або стрілками.

use bevy::{
    input_focus::InputFocus,
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button},
};

use super::{
    UiSet,
    button::ButtonFace,
    footer::{Footer, FooterFocus},
    scroll::Reveal,
    theme::visible,
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show_rows.in_set(UiSet::Show))
        .add_systems(Update, show_marks.in_set(UiSet::Follow))
        .add_observer(on_row);
}

/// Стан списку. Додається до кореня вікна, по одному на вікно.
#[derive(Component)]
pub struct List {
    pub selected: Option<usize>,
    pub count: usize,
    /// Чи позначати вибраний рядок золотом, а не лише світінням.
    golden: bool,
}

impl List {
    pub fn new(count: usize, selected: usize) -> Self {
        Self {
            selected: Some(selected),
            count,
            golden: true,
        }
    }

    /// Вибраний рядок лише світиться: золото в ньому означає щось інше.
    /// Спершу нічого не вибрано.
    pub fn plain(count: usize) -> Self {
        Self {
            selected: None,
            count,
            golden: false,
        }
    }
}

/// Рядок списку з його номером.
#[derive(Component)]
pub struct ListRow(pub usize);

/// Прикраса, яку видно, лише коли вибрано кнопку, на якій вона лежить.
#[derive(Component)]
pub struct SelectedOnly;

/// Рядок-кнопка; вигляд і вміст задає той, хто його створює.
pub fn list_row(index: usize, face: ButtonFace) -> impl Bundle {
    (ListRow(index), Button, face, Hovered::default())
}

fn on_row(
    activate: On<Activate>,
    rows: Query<&ListRow>,
    parents: Query<&ChildOf>,
    mut lists: Query<&mut List>,
    mut footer: FooterFocus,
    mut focus: ResMut<InputFocus>,
) {
    let Ok(row) = rows.get(activate.entity) else {
        return;
    };
    let root = parents.root_ancestor(activate.entity);
    if let Ok(mut list) = lists.get_mut(root) {
        list.selected = Some(row.0);
        footer.set(root, false);
        // Поле для тексту теж втрачає фокус.
        focus.clear();
    }
}

fn show_rows(
    lists: Query<&List>,
    footers: Query<(Entity, &Footer)>,
    parents: Query<&ChildOf>,
    mut rows: Query<(Entity, &ListRow, &mut ButtonFace, Has<Button>)>,
    mut commands: Commands,
) {
    for (entity, row, mut face, is_button) in &mut rows {
        let root = parents.root_ancestor(entity);
        let Ok(list) = lists.get(root) else {
            continue;
        };
        let selected = list.selected == Some(row.0);
        let in_footer = footers
            .iter()
            .any(|(footer, state)| state.is_focused() && parents.root_ancestor(footer) == root);
        if list.golden {
            if selected && !face.selected {
                commands.entity(entity).insert(Reveal);
            }
            face.selected = selected;
        }
        face.focused = selected && is_button && !in_footer;
    }
}

fn show_marks(
    faces: Query<&ButtonFace>,
    mut marks: Query<(&ChildOf, &mut Visibility), With<SelectedOnly>>,
) {
    for (parent, mut visibility) in &mut marks {
        if let Ok(face) = faces.get(parent.parent()) {
            visibility.set_if_neq(visible(face.selected));
        }
    }
}
