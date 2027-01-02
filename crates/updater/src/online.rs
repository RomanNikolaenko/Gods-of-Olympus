//! Пошук нової версії в релізах GitHub та її встановлення поверх поточної.

use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, AtomicU64, Ordering},
    time::Duration,
};

use semver::Version;
use serde::{Deserialize, Serialize};
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig, TlsProvider},
};

use crate::{REPOSITORY, Result, STAGING, VERSION, unpack, verify};

pub const MANIFEST: &str = "latest.json";

/// Опис останнього релізу: файл `latest.json` поруч з архівом.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Release {
    pub version: Version,
    /// Що нового.
    #[serde(default)]
    pub notes: String,
    pub url: String,
    pub signature: String,
}

/// Хід завантаження в байтах. Поки розмір невідомий, `total` — нуль.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
}

pub fn manifest_url() -> String {
    format!("{REPOSITORY}/releases/latest/download/{MANIFEST}")
}

pub fn current_version() -> Version {
    Version::parse(VERSION).expect("версія в Cargo.toml коректна")
}

fn agent(url: &str) -> Agent {
    Agent::config_builder()
        .https_only(url.starts_with("https://"))
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_recv_body(Some(Duration::from_secs(30 * 60)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

/// Повертає реліз, якщо він новіший за `current`.
pub fn find_update(url: &str, current: &Version) -> Result<Option<Release>> {
    let mut response = match agent(url).get(url).call() {
        // Жодного релізу ще не опубліковано.
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        response => response?,
    };
    let release: Release = response.body_mut().read_json()?;
    Ok((release.version > *current).then_some(release))
}

/// Завантажує реліз, перевіряє його підпис і замінює файли гри в теці `root`.
pub fn install(
    release: &Release,
    public_key: &str,
    root: &Path,
    exe: &Path,
    progress: &Progress,
) -> Result<()> {
    let staging = root.join(STAGING);
    fs::create_dir_all(&staging)?;
    let archive = staging.join("update.zip");
    download(&release.url, &archive, progress)?;
    verify(
        &archive,
        &release.version.to_string(),
        &release.signature,
        public_key,
    )?;
    unpack(File::open(&archive)?, root, exe, &AtomicU32::new(0))
}

fn download(url: &str, path: &Path, progress: &Progress) -> Result<()> {
    let mut response = agent(url).get(url).call()?;
    let total = response.body().content_length().unwrap_or(0);
    progress.total.store(total, Ordering::Relaxed);
    let mut reader = response.body_mut().as_reader();
    let mut file = File::create(path)?;
    let mut buffer = vec![0; 64 * 1024];
    let mut done = 0u64;
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count])?;
        done += count as u64;
        progress.done.store(done, Ordering::Relaxed);
    }
    file.sync_all()?;
    Ok(())
}

/// Файл гри та тека, у якій вона встановлена.
pub fn location() -> Result<(PathBuf, PathBuf)> {
    let exe = env::current_exe()?;
    let root = exe.parent().ok_or("невідома тека гри")?.to_owned();
    Ok((exe, root))
}

#[cfg(test)]
mod tests {
    use std::{io::Cursor, net::TcpListener, thread};

    use minisign::{KeyAlgorithm, KeyPair};
    use zip::write::SimpleFileOptions;

    use super::*;
    use crate::{ASSETS, EXECUTABLE, clean_up, signed_comment};

    const FILES: [(&str, &str); 2] = [(EXECUTABLE, "new exe"), ("assets/new.txt", "new")];

    fn keys() -> (KeyPair, String) {
        let keys = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        let public = keys.pk.to_box().unwrap().to_string();
        (keys, public)
    }

    fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// Локальний сервер з релізом `version`, підпис якого зроблено для версії `signed`.
    fn serve(
        version: &str,
        signed: &str,
        keys: &KeyPair,
        signed_zip: &[u8],
        sent: Vec<u8>,
    ) -> String {
        let signature = minisign::sign(
            None,
            &keys.sk,
            Cursor::new(signed_zip),
            Some(&signed_comment(signed)),
            None,
        )
        .unwrap()
        .into_string();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let manifest = serde_json::to_vec(&Release {
            version: version.parse().unwrap(),
            notes: "Нове".into(),
            url: format!("{url}/zip"),
            signature,
        })
        .unwrap();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = [0; 4096];
                let count = stream.read(&mut request).unwrap();
                let body = match request[..count].starts_with(b"GET /zip") {
                    true => &sent,
                    false => &manifest,
                };
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                stream.write_all(body).unwrap();
            }
        });
        url
    }

    /// Встановлена гра версії 0.1.0 у тимчасовій теці.
    fn installed_game(name: &str) -> (PathBuf, PathBuf) {
        let root = env::temp_dir().join(format!("gods-update-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(ASSETS)).unwrap();
        fs::write(root.join("assets/old.txt"), "old").unwrap();
        let exe = root.join(EXECUTABLE);
        fs::write(&exe, "old exe").unwrap();
        (root, exe)
    }

    fn find(url: &str) -> Option<Release> {
        find_update(url, &Version::new(0, 1, 0)).unwrap()
    }

    #[test]
    fn newer_release_replaces_the_game() {
        let (root, exe) = installed_game("ok");
        let (keys, public) = keys();
        let archive = zip(&FILES);
        let release = find(&serve("0.2.0", "0.2.0", &keys, &archive, archive.clone())).unwrap();
        assert_eq!(release.notes, "Нове");

        let progress = Progress::default();
        install(&release, &public, &root, &exe, &progress).unwrap();
        assert_eq!(progress.done.into_inner(), archive.len() as u64);
        assert_eq!(progress.total.into_inner(), archive.len() as u64);
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new exe");
        assert!(root.join("assets/new.txt").exists());
        assert!(!root.join("assets/old.txt").exists());

        clean_up(&root);
        assert!(!root.join(STAGING).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn same_or_older_release_is_ignored() {
        let (keys, _) = keys();
        for version in ["0.1.0", "0.0.9"] {
            assert!(find(&serve(version, version, &keys, b"", vec![])).is_none());
        }
    }

    #[test]
    fn untrusted_archive_leaves_the_game_untouched() {
        let (root, exe) = installed_game("bad");
        let (keys, public) = keys();
        let (other, _) = self::keys();
        let (good, incomplete) = (zip(&FILES), zip(&FILES[..1]));
        for (case, url) in [
            (
                "підмінений архів",
                serve("0.2.0", "0.2.0", &keys, &good, incomplete.clone()),
            ),
            (
                "чужий ключ",
                serve("0.2.0", "0.2.0", &other, &good, good.clone()),
            ),
            (
                "підпис старої версії",
                serve("0.2.0", "0.1.0", &keys, &good, good.clone()),
            ),
            (
                "неповний архів",
                serve("0.2.0", "0.2.0", &keys, &incomplete, incomplete.clone()),
            ),
        ] {
            let release = find(&url).unwrap();
            let result = install(&release, &public, &root, &exe, &Progress::default());
            assert!(result.is_err(), "{case}");
            assert_eq!(fs::read_to_string(&exe).unwrap(), "old exe", "{case}");
            assert!(root.join("assets/old.txt").exists(), "{case}");
        }
        fs::remove_dir_all(root).unwrap();
    }
}
