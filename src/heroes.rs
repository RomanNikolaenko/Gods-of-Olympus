//! Герої гравця: ім'я та час останньої гри кожного.

use std::{
    fs, io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use bevy::prelude::*;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::saves::{data_dir, write_json};

pub const NAME_LENGTH: usize = 14;
const FILE: &str = "heroes.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hero {
    pub name: String,
    /// Коли ним грали востаннє, у секундах Unix.
    pub played_at: Option<i64>,
}

impl Hero {
    pub fn last_played(&self) -> String {
        self.played_at
            .and_then(|secs| DateTime::from_timestamp(secs, 0))
            .map(|time| time.with_timezone(&Local).format("%d.%m.%Y"))
            .map_or("Новий герой".into(), |date| {
                format!("Останній запуск: {date}")
            })
    }
}

/// Герої в порядку створення.
#[derive(Clone, Debug, PartialEq)]
pub struct Heroes(pub Vec<Hero>);

impl Heroes {
    pub fn read() -> Self {
        Self::read_from(&data_dir())
    }

    fn read_from(dir: &Path) -> Self {
        let path = dir.join(FILE);
        // Колись героїв було рівно чотири слоти, і порожні записувалися як `null`.
        let heroes: Vec<Option<Hero>> = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                // Наступний запис не повинен знищити файл, який ще можна врятувати.
                error!("не вдалося прочитати героїв: {error}");
                _ = fs::rename(&path, dir.join("heroes.damaged.json"));
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        Self(heroes.into_iter().flatten().collect())
    }

    pub fn write(&self) {
        if let Err(error) = self.write_to(&data_dir()) {
            error!("не вдалося зберегти героїв: {error}");
        }
    }

    fn write_to(&self, dir: &Path) -> io::Result<()> {
        write_json(dir, FILE, &self.0)
    }

    /// Додає героя в кінець списку й повертає його номер.
    pub fn create(&mut self, name: &str) -> Result<usize, &'static str> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            return Err("Спершу введіть ім'я");
        }
        let lower = name.to_lowercase();
        if self.0.iter().any(|hero| hero.name.to_lowercase() == lower) {
            return Err("Такий герой уже є");
        }
        self.0.push(Hero {
            name,
            played_at: None,
        });
        Ok(self.0.len() - 1)
    }

    /// Номер героя, яким грали останнім, а без таких — першого в списку.
    pub fn latest(&self) -> usize {
        (0..self.0.len())
            .rev()
            .max_by_key(|index| self.0[*index].played_at)
            .unwrap_or(0)
    }
}

/// Запам'ятовує, що героєм `name` щойно почали грати.
pub fn mark_played(name: &str) {
    let mut heroes = Heroes::read();
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    if let Some(hero) = heroes.0.iter_mut().find(|hero| hero.name == name) {
        hero.played_at = now.ok().map(|time| time.as_secs() as i64);
        heroes.write();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heroes_are_listed_in_order_and_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("gods-heroes-{}", std::process::id()));
        let mut heroes = Heroes::read_from(&dir);
        assert!(heroes.0.is_empty());
        assert_eq!(heroes.latest(), 0);

        assert_eq!(heroes.create("  Ахіллес "), Ok(0));
        assert_eq!(heroes.create("Аталанта"), Ok(1));
        assert!(heroes.create("ахіллес").is_err());
        assert!(heroes.create("   ").is_err());
        assert_eq!(heroes.latest(), 0);
        heroes.0[1].played_at = Some(1_800_000_000);
        assert_eq!(heroes.latest(), 1);

        heroes.write_to(&dir).unwrap();
        assert_eq!(Heroes::read_from(&dir), heroes);

        // Файл колишнього вигляду, з порожніми слотами.
        let old = r#"[null, {"name": "Персей", "played_at": null}, null, null]"#;
        fs::write(dir.join(FILE), old).unwrap();
        let heroes = Heroes::read_from(&dir);
        assert_eq!(heroes.0.len(), 1);
        assert_eq!(heroes.0[0].name, "Персей");

        fs::write(dir.join(FILE), "{").unwrap();
        assert!(Heroes::read_from(&dir).0.is_empty());
        assert!(dir.join("heroes.damaged.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
