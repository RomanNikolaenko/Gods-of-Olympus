//! Готує реліз: `keygen` один раз створює ключ підпису, `pack` складає архів, інсталятор і latest.json.

use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use minisign::{KeyAlgorithm, KeyPair, SecretKeyBox};
use updater::{
    ARCHIVE, ASSETS, EXECUTABLE, PUBLIC_KEY, REPOSITORY, Result, VERSION,
    online::{MANIFEST, Release, current_version},
    signed_comment, verify,
};
use zip::{ZipWriter, write::SimpleFileOptions};

const KEY_VARIABLE: &str = "UPDATE_SIGNING_KEY";
const SETUP: &str = "Gods-of-Olympus-setup.exe";

fn main() -> Result<()> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    match env::args().nth(1).as_deref() {
        Some("keygen") => keygen(&project),
        Some("pack") => pack(&project),
        _ => Err("використання: release keygen | release pack".into()),
    }
}

fn key_path() -> Result<PathBuf> {
    let home = env::home_dir().ok_or("невідома тека користувача")?;
    Ok(home.join(".gods-of-olympus/update.key"))
}

fn keygen(project: &Path) -> Result<()> {
    let path = key_path()?;
    fs::create_dir_all(path.parent().unwrap())?;
    let keys = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519)?;
    // Втрачений ключ не відновити, тому наявний ніколи не перезаписуємо.
    File::create_new(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .write_all(keys.sk.to_box(None)?.into_string().as_bytes())?;
    fs::write(
        project.join("crates/updater/update.pub"),
        keys.pk.to_box()?.into_string(),
    )?;
    println!("Приватний ключ: {}", path.display());
    Ok(())
}

fn pack(project: &Path) -> Result<()> {
    let build = project.join("target/release");
    let out = build.join("dist");
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    fs::create_dir_all(&out)?;

    let archive = out.join(ARCHIVE);
    let mut zip = ZipWriter::new(File::create(&archive)?);
    add(&mut zip, &build.join(EXECUTABLE), EXECUTABLE)?;
    add(&mut zip, &project.join(ASSETS), ASSETS)?;
    zip.finish()?.sync_all()?;

    // Без ключа зі змінної (GitHub) береться файл на комп'ютері розробника.
    let key = match env::var(KEY_VARIABLE) {
        Ok(key) => key,
        Err(_) => fs::read_to_string(key_path()?)
            .map_err(|error| format!("немає ключа підпису ({KEY_VARIABLE}): {error}"))?,
    };
    let key = SecretKeyBox::from_string(key.trim())?.into_unencrypted_secret_key()?;
    let comment = signed_comment(VERSION);
    let signature =
        minisign::sign(None, &key, File::open(&archive)?, Some(&comment), None)?.into_string();
    // Інакше встановлені ігри відхилили б цей реліз.
    verify(&archive, VERSION, &signature, PUBLIC_KEY)
        .map_err(|error| format!("ключ не відповідає crates/updater/update.pub: {error}"))?;

    let release = Release {
        version: current_version(),
        notes: env::var("RELEASE_NOTES").unwrap_or_default().trim().into(),
        url: format!("{REPOSITORY}/releases/download/v{VERSION}/{ARCHIVE}"),
        signature,
    };
    fs::write(out.join(MANIFEST), serde_json::to_vec_pretty(&release)?)?;

    // Інсталятор — це програма, до якої дописано архів гри.
    let mut setup = File::create(out.join(SETUP))?;
    for part in [build.join("installer.exe"), archive] {
        io::copy(&mut File::open(part)?, &mut setup)?;
    }
    println!("Реліз {VERSION}: {}", out.display());
    Ok(())
}

/// Додає файл або теку з усім вмістом.
fn add(zip: &mut ZipWriter<File>, path: &Path, name: &str) -> Result<()> {
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let child = format!("{name}/{}", entry.file_name().to_string_lossy());
            add(zip, &entry.path(), &child)?;
        }
    } else {
        zip.start_file(name, SimpleFileOptions::default())?;
        io::copy(&mut File::open(path)?, zip)?;
    }
    Ok(())
}
