//! Збереження гри на диску: чотири слоти, у кожному — стан гри та мініатюра.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use bevy::prelude::*;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

pub const SLOTS: usize = 4;
/// Сюди зберігається «Нова гра» з головного меню.
pub const AUTOSAVE: usize = 0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Save {
    /// Ім'я героя; у найперших збереженнях його не було.
    #[serde(default)]
    pub hero: String,
    /// Яку пригоду він проходить: `Adventure::id`.
    #[serde(default)]
    pub adventure: String,
    /// Коли збережено, у секундах Unix.
    pub saved_at: i64,
    /// Час у грі.
    pub played_secs: f64,
    /// Кут камери навколо храму.
    pub camera_angle: f32,
}

impl Save {
    pub fn played(&self) -> String {
        let secs = self.played_secs as u64;
        format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    }

    pub fn date(&self) -> String {
        DateTime::from_timestamp(self.saved_at, 0)
            .map(|time| time.with_timezone(&Local).format("%d.%m.%Y, %H:%M"))
            .map(|time| time.to_string())
            .unwrap_or_default()
    }
}

/// Гра, що триває зараз, і слот, у який вона збережеться.
#[derive(Resource, Clone)]
pub struct Session {
    pub slot: usize,
    pub save: Save,
}

pub enum Slot {
    Empty,
    Saved(Save),
    /// Файл є, але прочитати його не вдалося.
    Damaged,
}

/// Тека для збережень і налаштувань гравця.
pub fn data_dir() -> PathBuf {
    let base = env::var_os("APPDATA").map(PathBuf::from).or_else(|| {
        let home = env::home_dir()?;
        Some(home.join(".local/share"))
    });
    base.unwrap_or_default().join("Gods of Olympus")
}

fn dir() -> PathBuf {
    data_dir().join("saves")
}

fn state_path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("slot{}.json", slot + 1))
}

fn thumbnail_path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("slot{}.webp", slot + 1))
}

pub fn read(slot: usize) -> Slot {
    read_from(&dir(), slot)
}

fn read_from(dir: &Path, slot: usize) -> Slot {
    match fs::read(state_path(dir, slot)) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(save) => Slot::Saved(save),
            Err(_) => Slot::Damaged,
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Slot::Empty,
        Err(_) => Slot::Damaged,
    }
}

pub fn read_thumbnail(slot: usize) -> Option<Vec<u8>> {
    fs::read(thumbnail_path(&dir(), slot)).ok()
}

/// Записує поточну гру в її слот разом зі знімком екрана.
pub fn write(session: &Session, screenshot: Image) -> Result<(), BevyError> {
    let mut save = session.save.clone();
    save.saved_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let dir = dir();
    write_to(&dir, session.slot, &save)?;
    screenshot
        .try_into_dynamic()?
        .thumbnail(320, 200)
        .to_rgb8()
        .save(thumbnail_path(&dir, session.slot))?;
    Ok(())
}

fn write_to(dir: &Path, slot: usize, save: &Save) -> io::Result<()> {
    write_json(dir, &format!("slot{}.json", slot + 1), save)
}

/// Записує файл цілком або ніяк: збій під час запису не зіпсує попередній.
pub fn write_json(dir: &Path, name: &str, value: &impl Serialize) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let new = dir.join("new.json");
    fs::write(&new, serde_json::to_vec_pretty(value)?)?;
    fs::rename(new, dir.join(name))
}

pub fn delete(slot: usize) -> io::Result<()> {
    delete_from(&dir(), slot)
}

/// Слоти, у яких збережено ігри героя `hero`.
pub fn slots_of(hero: &str) -> Vec<usize> {
    slots_in(&dir(), hero)
}

fn slots_in(dir: &Path, hero: &str) -> Vec<usize> {
    (0..SLOTS)
        .filter(|slot| matches!(read_from(dir, *slot), Slot::Saved(save) if save.hero == hero))
        .collect()
}

fn delete_from(dir: &Path, slot: usize) -> io::Result<()> {
    fs::remove_file(state_path(dir, slot))?;
    // Мініатюри може й не бути.
    _ = fs::remove_file(thumbnail_path(dir, slot));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_written_read_and_deleted_independently() {
        let dir = env::temp_dir().join(format!("gods-saves-{}", std::process::id()));
        let save = Save {
            hero: "Ахіллес".into(),
            adventure: "trojan_war".into(),
            saved_at: 1_800_000_000,
            played_secs: 45_932.7,
            camera_angle: 1.5,
        };
        assert!(matches!(read_from(&dir, 1), Slot::Empty));
        write_to(&dir, 0, &Save::default()).unwrap();
        write_to(&dir, 1, &Save::default()).unwrap();
        write_to(&dir, 1, &save).unwrap();
        assert!(matches!(read_from(&dir, 1), Slot::Saved(read) if read == save));
        assert_eq!(save.played(), "12:45:32");

        fs::write(state_path(&dir, 2), "{").unwrap();
        assert_eq!(slots_in(&dir, "Ахіллес"), [1]);
        assert!(slots_in(&dir, "Персей").is_empty());
        assert!(matches!(read_from(&dir, 2), Slot::Damaged));

        delete_from(&dir, 1).unwrap();
        assert!(matches!(read_from(&dir, 1), Slot::Empty));
        assert!(matches!(read_from(&dir, 0), Slot::Saved(_)));
        fs::remove_dir_all(dir).unwrap();
    }
}
