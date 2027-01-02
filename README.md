# Gods-of-Olympus
Gods of Olympus

3D-гра, повністю написана на Rust (рушій [Bevy](https://bevy.org)).

## Запуск

Потрібен [Rust](https://rustup.rs). Перша збірка триває кілька хвилин.

```sh
cargo run
```

## Керування

- Меню: миша або стрілки й Enter
- У грі: Esc повертає в меню

## Встановлення

`Gods-of-Olympus-setup.exe` з останнього [релізу](https://github.com/RomanNikolaenko/Gods-of-Olympus/releases/latest)
ставить гру для поточного користувача, без прав адміністратора. Видалити її можна в «Параметрах» Windows → «Програми».

## Оновлення

Під час запуску гра читає `latest.json` з останнього релізу. Якщо він новіший, вона пропонує оновитися:
можна прийняти (гра завантажить архів, перевірить його підпис і перезапуститься) або відхилити.

### Ключ підпису

Гра приймає лише оновлення, підписані приватним ключем `%USERPROFILE%\.gods-of-olympus\update.key`
(його відкрита частина — `crates/updater/update.pub`). Збережіть копію: без цього ключа встановлені
ігри вже не оновляться. У git його не додавайте.

Один раз додайте ключ у GitHub → Settings → Secrets and variables → Actions → New repository secret
з назвою `UPDATE_SIGNING_KEY`. Скопіювати його в буфер обміну (PowerShell):

```powershell
Get-Content "$env:USERPROFILE\.gods-of-olympus\update.key" -Raw | Set-Clipboard
```

### Випуск версії

Змініть `version` у `Cargo.toml`, закомітьте й відправте тег з описом змін:

```sh
git tag -a v0.2.0 -m "Що нового"
git push origin v0.2.0
```

Далі GitHub Actions сам збере, підпише й опублікує гру та інсталятор.

## Тести

```sh
cargo test
cargo test -p updater -p installer -p release
```
