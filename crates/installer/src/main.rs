//! Інсталятор гри для Windows. До цієї програми дописано архів гри (`release pack`).
//! Її копія без архіву лежить поруч із грою і видаляє її: `uninstall.exe --uninstall`.
//!
//! Ключ `--silent` встановлює або видаляє без вікон.

#![windows_subsystem = "windows"]
#![cfg(windows)]

mod setup;
mod ui;

use std::{env, path::PathBuf, process::Command};

use setup::{NAME, Target};
use updater::{EXECUTABLE, Result};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|arg| arg == name);
    let silent = has("--silent");

    let result = if has("--uninstall") {
        uninstall(&args, silent)
    } else {
        install(silent)
    };
    if let Err(error) = result {
        if !silent {
            ui::error("Не вдалося завершити", &error.to_string());
        }
        std::process::exit(1);
    }
}

fn install(silent: bool) -> Result<()> {
    let package = setup::Package::open()?;
    let target = Target::for_user()?;
    if silent {
        return target.install(&package, true, &Default::default());
    }

    let place = format!("Тека: {}", target.root.display());
    let Some(desktop_shortcut) = ui::ask(
        &format!("Встановити {NAME}?"),
        &place,
        ["Встановити", "Скасувати"],
        Some("Створити ярлик на робочому столі"),
    ) else {
        return Ok(());
    };
    let work_target = target.clone();
    ui::progress("Встановлення гри…", move |percent| {
        work_target.install(&package, desktop_shortcut, percent)
    })?;
    if ui::ask(
        "Гру встановлено",
        "Запустити її зараз?",
        ["Запустити", "Закрити"],
        None,
    )
    .is_some()
    {
        Command::new(target.root.join(EXECUTABLE))
            .current_dir(&target.root)
            .spawn()?;
    }
    Ok(())
}

fn uninstall(args: &[String], silent: bool) -> Result<()> {
    let mut target = Target::for_user()?;
    let Some(index) = args.iter().position(|arg| arg == "--from") else {
        // Запущену програму не видалити, тому далі працює її копія в тимчасовій теці.
        let exe = env::current_exe()?;
        let copy = env::temp_dir().join("gods-of-olympus-uninstall.exe");
        std::fs::copy(&exe, &copy)?;
        let root = exe.parent().ok_or("невідома тека гри")?;
        Command::new(copy)
            .args(args)
            .arg("--from")
            .arg(root)
            .current_dir(env::temp_dir())
            .spawn()?;
        return Ok(());
    };
    target.root = PathBuf::from(args.get(index + 1).ok_or("не вказано теку гри")?);

    if silent {
        return target.uninstall();
    }
    let place = format!("Тека: {}", target.root.display());
    if ui::ask(
        &format!("Видалити {NAME}?"),
        &place,
        ["Видалити", "Скасувати"],
        None,
    )
    .is_some()
    {
        target.uninstall()?;
        ui::info("Гру видалено", "");
    }
    Ok(())
}
