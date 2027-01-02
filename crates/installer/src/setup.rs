//! Файли, ярлики та запис гри в «Програмах» Windows.

use std::{
    env,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::AtomicU32,
    thread,
    time::Duration,
};

use updater::{ASSETS, EXECUTABLE, Result, STAGING, clean_up, unpack};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, IPersistFile,
        },
        UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_UserProgramFiles, IShellLinkW,
            KF_FLAG_CREATE, SHGetKnownFolderPath, ShellLink,
        },
    },
    core::{GUID, HSTRING, Interface},
};
use windows_registry::CURRENT_USER;

pub const NAME: &str = "Gods of Olympus";
const UNINSTALLER: &str = "uninstall.exe";

/// Архів гри, дописаний до цієї програми.
pub struct Package {
    exe: PathBuf,
    /// Розмір самої програми без архіву.
    program_size: u64,
}

impl Package {
    pub fn open() -> Result<Self> {
        Self::from_file(env::current_exe()?)
    }

    fn from_file(exe: PathBuf) -> Result<Self> {
        let archive = zip::ZipArchive::new(File::open(&exe)?)
            .map_err(|_| "Файл інсталятора пошкоджено. Завантажте його ще раз.")?;
        let program_size = archive.offset();
        Ok(Self { exe, program_size })
    }
}

/// Куди встановлюється гра.
#[derive(Clone)]
pub struct Target {
    pub root: PathBuf,
    desktop: PathBuf,
    start_menu: PathBuf,
    /// Розділ реєстру поточного користувача.
    registry_key: String,
}

impl Target {
    /// Для поточного користувача, без прав адміністратора.
    pub fn for_user() -> Result<Self> {
        Ok(Self {
            root: known_folder(&FOLDERID_UserProgramFiles)?.join(NAME),
            desktop: known_folder(&FOLDERID_Desktop)?,
            start_menu: known_folder(&FOLDERID_Programs)?,
            registry_key: format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{NAME}"),
        })
    }

    fn shortcuts(&self) -> [PathBuf; 2] {
        [&self.start_menu, &self.desktop].map(|dir| dir.join(format!("{NAME}.lnk")))
    }

    pub fn install(
        &self,
        package: &Package,
        desktop_shortcut: bool,
        percent: &AtomicU32,
    ) -> Result<()> {
        fs::create_dir_all(&self.root)?;
        let exe = self.root.join(EXECUTABLE);
        unpack(File::open(&package.exe)?, &self.root, &exe, percent)?;
        clean_up(&self.root);

        let uninstaller = self.root.join(UNINSTALLER);
        let mut program = File::open(&package.exe)?.take(package.program_size);
        io::copy(&mut program, &mut File::create(&uninstaller)?)?;

        let [start_menu, desktop] = self.shortcuts();
        create_shortcut(&start_menu, &exe)?;
        if desktop_shortcut {
            create_shortcut(&desktop, &exe)?;
        }

        // Версії тут немає: гра оновлює себе сама, і запис застарів би.
        let key = CURRENT_USER.create(&self.registry_key)?;
        let quoted = format!("\"{}\"", uninstaller.display());
        key.set_string("DisplayName", NAME)?;
        key.set_string("Publisher", "Roman Nikolaenko")?;
        key.set_string("DisplayIcon", exe.display().to_string())?;
        key.set_string("InstallLocation", self.root.display().to_string())?;
        key.set_string("UninstallString", format!("{quoted} --uninstall"))?;
        key.set_string(
            "QuietUninstallString",
            format!("{quoted} --uninstall --silent"),
        )?;
        key.set_u32("NoModify", 1)?;
        key.set_u32("NoRepair", 1)?;
        Ok(())
    }

    /// Видаляє лише те, що встановила гра. Інші файли в її теці лишаються.
    pub fn uninstall(&self) -> Result<()> {
        // Першим іде файл гри: якщо вона запущена, усе інше лишиться на місці.
        remove_file(&self.root.join(EXECUTABLE))
            .map_err(|error| format!("Закрийте гру й спробуйте ще раз. ({error})"))?;
        for dir in [ASSETS, STAGING] {
            match fs::remove_dir_all(self.root.join(dir)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
                _ => {}
            }
        }
        remove_file(&self.root.join(UNINSTALLER))?;
        for shortcut in self.shortcuts() {
            remove_file(&shortcut)?;
        }
        // Тека лишається, якщо в ній є чужі файли.
        _ = fs::remove_dir(&self.root);
        _ = CURRENT_USER.remove_tree(&self.registry_key);
        Ok(())
    }
}

/// Видаляє файл. Програма, яка щойно закрилася, може ще мить тримати свій.
fn remove_file(path: &Path) -> io::Result<()> {
    let mut attempt = 0;
    loop {
        match fs::remove_file(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) if attempt < 10 => attempt += 1,
            result => return result,
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn known_folder(id: &GUID) -> Result<PathBuf> {
    // SAFETY: рядок, який виділила Windows, звільняємо після копіювання.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_CREATE, None)?;
        let result = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(result?.into())
    }
}

fn create_shortcut(path: &Path, exe: &Path) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("невідома тека ярлика")?)?;
    // SAFETY: звичайні виклики COM; повторна ініціалізація в тому самому потоці безпечна.
    unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe))?;
        link.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(path), true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use zip::write::SimpleFileOptions;

    use super::*;

    #[test]
    fn installs_over_old_version_and_uninstalls_only_own_files() {
        let dir = env::temp_dir().join(format!("gods-setup-{}", std::process::id()));
        let target = Target {
            root: dir.join("game"),
            desktop: dir.join("desktop"),
            start_menu: dir.join("menu"),
            registry_key: format!(r"Software\GodsOfOlympusTest{}", std::process::id()),
        };
        fs::create_dir_all(&dir).unwrap();

        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in [EXECUTABLE, "assets/images/a.webp"] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(b"new").unwrap();
        }
        let setup = dir.join("setup.exe");
        let archive = zip.finish().unwrap().into_inner();
        fs::write(&setup, [b"program".as_slice(), &archive].concat()).unwrap();
        let package = Package::from_file(setup).unwrap();

        // Удруге — поверх уже встановленої гри.
        for _ in 0..2 {
            fs::create_dir_all(target.root.join(ASSETS)).unwrap();
            fs::write(target.root.join("assets/old.txt"), "old").unwrap();
            target.install(&package, true, &AtomicU32::new(0)).unwrap();
        }
        let read = |name: &str| fs::read(target.root.join(name)).unwrap();
        assert_eq!(read(EXECUTABLE), b"new");
        assert_eq!(read("assets/images/a.webp"), b"new");
        assert_eq!(read(UNINSTALLER), b"program");
        assert!(!target.root.join("assets/old.txt").exists());
        assert!(!target.root.join(STAGING).exists());
        assert!(target.shortcuts().iter().all(|path| path.exists()));
        let key = CURRENT_USER.open(&target.registry_key).unwrap();
        assert_eq!(key.get_string("DisplayName").unwrap(), NAME);

        fs::write(target.root.join("save.dat"), "mine").unwrap();
        target.uninstall().unwrap();
        let left: Vec<_> = fs::read_dir(&target.root).unwrap().collect();
        assert_eq!(left.len(), 1, "лишився тільки файл гравця");
        assert!(target.shortcuts().iter().all(|path| !path.exists()));
        assert!(CURRENT_USER.open(&target.registry_key).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn damaged_installer_is_reported() {
        let path = env::temp_dir().join(format!("gods-damaged-{}", std::process::id()));
        fs::write(&path, "program without archive").unwrap();
        assert!(Package::from_file(path.clone()).is_err());
        fs::remove_file(path).unwrap();
    }
}
