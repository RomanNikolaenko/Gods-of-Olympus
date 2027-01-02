//! Стандартні вікна Windows (Task Dialog).

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread::{self, JoinHandle},
};

use updater::Result;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::*,
            WindowsAndMessaging::{IDCANCEL, IDOK, SendMessageW},
        },
    },
    core::{HRESULT, HSTRING, PCWSTR},
};

use crate::setup::NAME;

/// Питання з кнопками дії та відмови. `None` — гравець відмовився,
/// інакше — чи позначено прапорець.
pub fn ask(
    title: &str,
    text: &str,
    [action, cancel]: [&str; 2],
    checkbox: Option<&str>,
) -> Option<bool> {
    let action = HSTRING::from(action);
    let cancel = HSTRING::from(cancel);
    let checkbox = HSTRING::from(checkbox.unwrap_or_default());
    let buttons = [(IDOK, &action), (IDCANCEL, &cancel)].map(|(id, label)| TASKDIALOG_BUTTON {
        nButtonID: id.0,
        pszButtonText: PCWSTR(label.as_ptr()),
    });
    let mut config = TASKDIALOGCONFIG {
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_VERIFICATION_FLAG_CHECKED,
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        ..Default::default()
    };
    if !checkbox.is_empty() {
        config.pszVerificationText = PCWSTR(checkbox.as_ptr());
    }
    let (button, checked) = show(config, title, text);
    (button == IDOK.0).then_some(checked)
}

pub fn info(title: &str, text: &str) {
    message(title, text, TD_INFORMATION_ICON);
}

pub fn error(title: &str, text: &str) {
    message(title, text, TD_ERROR_ICON);
}

fn message(title: &str, text: &str, icon: PCWSTR) {
    let mut config = TASKDIALOGCONFIG {
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        dwCommonButtons: TDCBF_CLOSE_BUTTON,
        ..Default::default()
    };
    config.Anonymous1.pszMainIcon = icon;
    show(config, title, text);
}

struct Work {
    percent: Arc<AtomicU32>,
    thread: Option<JoinHandle<Result<()>>>,
}

impl Work {
    fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

/// Показує хід роботи. Вікно закривається саме, щойно вона завершиться.
pub fn progress(
    title: &str,
    work: impl FnOnce(&AtomicU32) -> Result<()> + Send + 'static,
) -> Result<()> {
    let percent = Arc::new(AtomicU32::new(0));
    let shared = percent.clone();
    let mut work = Work {
        percent,
        thread: Some(thread::spawn(move || work(&shared))),
    };
    let config = TASKDIALOGCONFIG {
        dwFlags: TDF_SHOW_PROGRESS_BAR | TDF_CALLBACK_TIMER,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pfCallback: Some(on_progress),
        lpCallbackData: &raw const work as isize,
        ..Default::default()
    };
    show(config, title, "");
    let thread = work.thread.take().expect("робота ще не забрана");
    thread.join().map_err(|_| "внутрішня помилка")?
}

unsafe extern "system" fn on_progress(
    window: HWND,
    notification: TASKDIALOG_NOTIFICATIONS,
    _: WPARAM,
    _: LPARAM,
    data: isize,
) -> HRESULT {
    // SAFETY: `progress` тримає `Work`, доки вікно відкрите.
    let work = unsafe { &*(data as *const Work) };
    let send = |message: TASKDIALOG_MESSAGES, wide: usize, long: isize| unsafe {
        SendMessageW(
            window,
            message.0 as u32,
            Some(WPARAM(wide)),
            Some(LPARAM(long)),
        );
    };
    let button = IDCANCEL.0 as usize;
    match notification {
        // Перервати заміну файлів посередині не можна.
        TDN_CREATED => send(TDM_ENABLE_BUTTON, button, 0),
        TDN_BUTTON_CLICKED if !work.is_finished() => return S_FALSE,
        TDN_TIMER => {
            let percent = work.percent.load(Ordering::Relaxed);
            send(TDM_SET_PROGRESS_BAR_POS, percent as usize, 0);
            if work.is_finished() {
                send(TDM_ENABLE_BUTTON, button, 1);
                send(TDM_CLICK_BUTTON, button, 0);
            }
        }
        _ => {}
    }
    S_OK
}

/// Відкриває вікно й повертає натиснуту кнопку та стан прапорця.
fn show(mut config: TASKDIALOGCONFIG, title: &str, text: &str) -> (i32, bool) {
    let [name, title, text] = [NAME, title, text].map(HSTRING::from);
    config.cbSize = size_of::<TASKDIALOGCONFIG>() as u32;
    config.pszWindowTitle = PCWSTR(name.as_ptr());
    config.pszMainInstruction = PCWSTR(title.as_ptr());
    config.pszContent = PCWSTR(text.as_ptr());
    let (mut button, mut checked) = (0, Default::default());
    // SAFETY: рядки й кнопки живуть, доки вікно відкрите.
    unsafe {
        // Поле структури не вирівняне, тому спершу копіюємо його.
        let icon = config.Anonymous1.pszMainIcon;
        if icon.is_null() {
            // Іконка гри, вбудована під номером 1.
            config.hInstance = GetModuleHandleW(None).unwrap_or_default().into();
            config.Anonymous1.pszMainIcon = PCWSTR(1 as *const u16);
        }
        _ = TaskDialogIndirect(&config, Some(&mut button), None, Some(&mut checked));
    }
    (button, checked.as_bool())
}
