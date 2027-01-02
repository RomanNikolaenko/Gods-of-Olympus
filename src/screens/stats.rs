//! Показники гри в лівому верхньому куті: процесор, відеокарта, пам'ять і кадри.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};

use bevy::{
    diagnostic::{
        DiagnosticPath, DiagnosticsStore, FrameTimeDiagnosticsPlugin,
        SystemInformationDiagnosticsPlugin as SystemInfo,
    },
    prelude::*,
    time::common_conditions::on_real_timer,
    ui::UiSystems,
};

use crate::{
    game::Leaving,
    ui::{label_font, visible},
};

const REFRESH: Duration = Duration::from_millis(500);

pub fn plugin(app: &mut App) {
    app.add_plugins((FrameTimeDiagnosticsPlugin::default(), SystemInfo))
        .insert_resource(GpuUsage::watch())
        .add_systems(Startup, spawn)
        .add_systems(Update, refresh.run_if(on_real_timer(REFRESH)))
        .add_systems(PostUpdate, hide_from_thumbnail.before(UiSystems::Prepare));
}

#[derive(Component)]
struct Stats;

fn spawn(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        Stats,
        Text::default(),
        label_font(&assets, 12.0, 600),
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            left: px(6),
            top: px(6),
            padding: UiRect::axes(px(8), px(4)),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        BackgroundColor(Color::BLACK.with_alpha(0.65)),
        // Поверх усіх вікон.
        GlobalZIndex(100),
        Pickable::IGNORE,
    ));
}

fn refresh(
    diagnostics: Res<DiagnosticsStore>,
    gpu: Res<GpuUsage>,
    mut text: Single<&mut Text, With<Stats>>,
) {
    let value = |path: &DiagnosticPath| diagnostics.get(path).and_then(|d| d.smoothed());
    let show = |value: Option<f64>, unit: &str| match value {
        Some(value) => format!("{value:.0}{unit}"),
        None => "—".into(),
    };
    text.0 = format!(
        "CPU {}\nGPU {}\nRAM {}\nFPS {}",
        show(value(&SystemInfo::PROCESS_CPU_USAGE), "%"),
        show(gpu.percent(), "%"),
        show(
            value(&SystemInfo::PROCESS_MEM_USAGE).map(|gib| gib * 1024.0),
            " МБ"
        ),
        show(value(&FrameTimeDiagnosticsPlugin::FPS), ""),
    );
}

/// На мініатюрі збереження показників бути не повинно.
fn hide_from_thumbnail(
    leaving: Query<(), With<Leaving>>,
    mut stats: Single<&mut Visibility, With<Stats>>,
) {
    stats.set_if_neq(visible(leaving.is_empty()));
}

/// Завантаженість відеокарти грою. Опитування повільне, тому живе в окремому потоці.
#[derive(Resource)]
struct GpuUsage(Arc<AtomicU32>);

impl GpuUsage {
    fn watch() -> Self {
        let shared = Arc::new(AtomicU32::new(f32::NAN.to_bits()));
        #[cfg(windows)]
        {
            let shared = shared.clone();
            std::thread::spawn(move || {
                // Гра закрилася — потік зникає разом із нею.
                if let Some(counter) = gpu::Counter::open() {
                    loop {
                        let usage = counter.read().unwrap_or(f32::NAN);
                        shared.store(usage.to_bits(), Relaxed);
                        std::thread::sleep(REFRESH);
                    }
                }
            });
        }
        Self(shared)
    }

    fn percent(&self) -> Option<f64> {
        let value = f32::from_bits(self.0.load(Relaxed));
        value.is_finite().then_some(value.into())
    }
}

/// Лічильники продуктивності Windows — ті самі, що в диспетчері завдань.
#[cfg(windows)]
mod gpu {
    use std::{ffi::c_void, ptr};

    const FORMAT_DOUBLE: u32 = 0x200;
    const MORE_DATA: u32 = 0x8000_07D2;

    /// `PDH_FMT_COUNTERVALUE_ITEM_W` для дробових значень.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Item {
        name: *const u16,
        status: u32,
        value: f64,
    }

    #[link(name = "pdh")]
    unsafe extern "system" {
        fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut *mut c_void) -> u32;
        fn PdhAddEnglishCounterW(
            query: *mut c_void,
            path: *const u16,
            user: usize,
            counter: *mut *mut c_void,
        ) -> u32;
        fn PdhCollectQueryData(query: *mut c_void) -> u32;
        fn PdhGetFormattedCounterArrayW(
            counter: *mut c_void,
            format: u32,
            size: *mut u32,
            count: *mut u32,
            items: *mut Item,
        ) -> u32;
    }

    pub struct Counter {
        query: *mut c_void,
        counter: *mut c_void,
    }

    impl Counter {
        pub fn open() -> Option<Self> {
            let path = format!(
                "\\GPU Engine(pid_{}_*engtype_3D)\\Utilization Percentage\0",
                std::process::id()
            );
            let path: Vec<u16> = path.encode_utf16().collect();
            let (mut query, mut counter) = (ptr::null_mut(), ptr::null_mut());
            // SAFETY: шлях закінчується нулем, обидва вказівники ведуть на живі змінні.
            unsafe {
                (PdhOpenQueryW(ptr::null(), 0, &mut query) == 0
                    && PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) == 0)
                    .then_some(Self { query, counter })
            }
        }

        /// Відсотки від попереднього виклику; перший завжди повертає `None`.
        pub fn read(&self) -> Option<f32> {
            let (mut size, mut count) = (0, 0);
            // SAFETY: запит і лічильник відкриті в `open` і ніколи не закриваються;
            // буфер не менший за розмір, який назвала сама Windows.
            unsafe {
                if PdhCollectQueryData(self.query) != 0
                    || PdhGetFormattedCounterArrayW(
                        self.counter,
                        FORMAT_DOUBLE,
                        &mut size,
                        &mut count,
                        ptr::null_mut(),
                    ) != MORE_DATA
                {
                    return None;
                }
                // Після записів Windows кладе в той самий буфер їхні назви.
                let empty = Item {
                    name: ptr::null(),
                    status: 0,
                    value: 0.0,
                };
                let mut items = vec![empty; (size as usize).div_ceil(size_of::<Item>())];
                if PdhGetFormattedCounterArrayW(
                    self.counter,
                    FORMAT_DOUBLE,
                    &mut size,
                    &mut count,
                    items.as_mut_ptr(),
                ) != 0
                {
                    return None;
                }
                let valid = items[..count as usize].iter().filter(|i| i.status <= 1);
                Some(valid.map(|item| item.value as f32).sum::<f32>().min(100.0))
            }
        }
    }
}
