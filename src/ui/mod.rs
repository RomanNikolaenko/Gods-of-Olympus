//! Компоненти інтерфейсу. Екрани складаються лише з них, тому вигляд і поведінку
//! кнопок, списків, плит, прокрутки чи вікон досить змінити тут в одному місці.

mod backdrop;
mod bar;
mod button;
mod confirm;
pub mod dialog;
mod field;
mod footer;
mod keys;
mod list;
mod plate;
mod ribbon;
mod screen;
pub mod scroll;
mod text;
mod theme;

pub use self::{
    backdrop::{cover_rect, spawn_backdrop},
    bar::{BarFill, spawn_bar},
    button::{ButtonFace, ButtonLabel, Key, KeyButton, key_cap},
    confirm::spawn_confirm,
    field::{SubmitButton, TextField, text_field},
    footer::{Footer, FooterFocus, footer},
    keys::navigate,
    list::{List, ListRow, SelectedOnly, list_row},
    plate::{banner, laurel, laurels, plate, title_plate},
    ribbon::ribbon_button,
    screen::{Frame, spawn_screen},
    text::{centered_text, colored_heading, heading, text},
    theme::{BRONZE, GOLD, LINE, centered, fullscreen, label_font, visible},
};

use bevy::prelude::*;

/// Порядок роботи вікон у кадрі.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum UiSet {
    /// Клавіші змінюють стан вікна.
    Keys,
    /// Вікно показує свій стан.
    Show,
    /// Прикраси підлаштовуються під показане.
    Follow,
}

pub fn plugin(app: &mut App) {
    app.configure_sets(Update, (UiSet::Keys, UiSet::Show, UiSet::Follow).chain())
        .add_plugins((
            backdrop::plugin,
            bar::plugin,
            button::plugin,
            confirm::plugin,
            dialog::plugin,
            field::plugin,
            keys::plugin,
            list::plugin,
            ribbon::plugin,
            screen::plugin,
            scroll::plugin,
        ));
}
