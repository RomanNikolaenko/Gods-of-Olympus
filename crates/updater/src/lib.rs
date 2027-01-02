//! Файли гри на диску: що входить у реліз, як перевірити його підпис і поставити на місце.

#[cfg(feature = "online")]
pub mod online;

use std::{
    error::Error,
    fs::{self, File},
    io::{self, Read, Seek},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use minisign_verify::{PublicKey, Signature};

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPOSITORY: &str = "https://github.com/RomanNikolaenko/Gods-of-Olympus";
/// Архів гри в релізі.
pub const ARCHIVE: &str = "gods-of-olympus-windows-x64.zip";
pub const EXECUTABLE: &str = "gods-of-olympus.exe";
pub const ASSETS: &str = "assets";
/// Робоча тека оновлення поруч із грою.
pub const STAGING: &str = ".update";
/// Відкритий ключ, яким перевіряється підпис оновлень.
pub const PUBLIC_KEY: &str = include_str!("../update.pub");

/// Підписаний разом з архівом коментар. Він прив'язує підпис до версії,
/// щоб стару гру не можна було видати за нову.
pub fn signed_comment(version: &str) -> String {
    format!("gods-of-olympus {version}")
}

/// Перевіряє, що архів саме цієї версії підписано нашим ключем.
pub fn verify(archive: &Path, version: &str, signature: &str, public_key: &str) -> Result<()> {
    let key = PublicKey::decode(public_key)?;
    let signature = Signature::decode(signature)?;
    let mut verifier = key.verify_stream(&signature)?;
    let mut file = File::open(archive)?;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match file.read(&mut buffer)? {
            0 => break,
            count => verifier.update(&buffer[..count]),
        }
    }
    verifier.finalize()?;
    if signature.trusted_comment() != signed_comment(version) {
        return Err("підпис належить іншій версії гри".into());
    }
    Ok(())
}

/// Розпаковує архів і ставить гру в теку `root`, замінюючи попередню, якщо вона є.
/// `percent` показує хід розпакування.
pub fn unpack(
    archive: impl Read + Seek,
    root: &Path,
    exe: &Path,
    percent: &AtomicU32,
) -> Result<()> {
    let staging = root.join(STAGING);
    let (new, old) = (staging.join("new"), staging.join("old"));
    for dir in [&new, &old] {
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        fs::create_dir_all(dir)?;
    }

    let mut archive = zip::ZipArchive::new(archive)?;
    let count = archive.len();
    for index in 0..count {
        let mut entry = archive.by_index(index)?;
        let path = new.join(entry.enclosed_name().ok_or("недопустимий шлях в архіві")?);
        if entry.is_dir() {
            fs::create_dir_all(path)?;
        } else {
            fs::create_dir_all(path.parent().unwrap_or(&new))?;
            io::copy(&mut entry, &mut File::create(path)?)?;
        }
        percent.store(((index + 1) * 100 / count) as u32, Ordering::Relaxed);
    }

    let (new_exe, new_assets) = (new.join(EXECUTABLE), new.join(ASSETS));
    if !new_exe.is_file() || !new_assets.is_dir() {
        return Err("архів гри неповний".into());
    }
    swap(&[
        (root.join(ASSETS), new_assets, old.join(ASSETS)),
        // Windows дозволяє перейменувати файл запущеної програми.
        (exe.to_owned(), new_exe, old.join(EXECUTABLE)),
    ])
}

/// Ставить нові файли на місце поточних. Якщо щось не вдалося, повертає все назад.
fn swap(files: &[(PathBuf, PathBuf, PathBuf)]) -> Result<()> {
    let mut undo: Vec<(&Path, &Path)> = Vec::new();
    for (current, new, old) in files {
        let mut step = |from, to| {
            fs::rename(from, to)?;
            undo.push((to, from));
            Ok::<_, io::Error>(())
        };
        let result = if current.exists() {
            step(current, old).and_then(|()| step(new, current))
        } else {
            step(new, current)
        };
        if let Err(error) = result {
            for (from, to) in undo.into_iter().rev() {
                fs::rename(from, to)?;
            }
            return Err(error.into());
        }
    }
    Ok(())
}

/// Прибирає залишки попереднього оновлення.
pub fn clean_up(root: &Path) {
    let staging = root.join(STAGING);
    // Стара версія може ще кілька секунд закриватися й тримати свій файл.
    for _ in 0..10 {
        if !staging.exists() || fs::remove_dir_all(&staging).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_swap_is_rolled_back() {
        let root = std::env::temp_dir().join(format!("gods-swap-{}", std::process::id()));
        let (new, old) = (root.join("new"), root.join("old"));
        let exe = root.join(EXECUTABLE);
        for dir in [root.join(ASSETS), new.join(ASSETS), old.clone()] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(root.join("assets/old.txt"), "old").unwrap();
        fs::write(&exe, "old exe").unwrap();

        let result = swap(&[
            (root.join(ASSETS), new.join(ASSETS), old.join(ASSETS)),
            (exe.clone(), new.join("missing.exe"), old.join(EXECUTABLE)),
        ]);
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old exe");
        assert!(root.join("assets/old.txt").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
