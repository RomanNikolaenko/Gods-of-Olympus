//! Вбудовує іконку у Windows-версію гри та її інсталятор.
//! Windows приймає лише .ico, тому він створюється з WebP під час збірки.

use std::{env, fs, path::Path};

use image::{RgbaImage, imageops::FilterType};

const ICON: &str = "assets/images/icon.webp";
/// Інсталятор працює без прав адміністратора й малює сучасні вікна Windows.
const INSTALLER_MANIFEST: &str = r#"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
  </windowsSettings></application>
</assembly>"#;

fn main() {
    let is_installer = env::var("CARGO_PKG_NAME").as_deref() == Ok("installer");
    let icon = if is_installer {
        format!("../../{ICON}")
    } else {
        ICON.into()
    };
    println!("cargo:rerun-if-changed={icon}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let icon = image::open(icon).expect("не вдалося прочитати іконку");
    let frames = [16, 20, 24, 32, 40, 48, 64, 128, 256]
        .map(|size| icon.resize(size, size, FilterType::Lanczos3).to_rgba8());

    let path = Path::new(&env::var("OUT_DIR").unwrap()).join("icon.ico");
    fs::write(&path, ico(&frames)).unwrap();
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon_with_id(path.to_str().unwrap(), "1");
    if is_installer {
        resource.set_manifest(INSTALLER_MANIFEST);
    }
    resource.compile().expect("не вдалося вбудувати іконку");
}

/// Складає кадри у файл ICO як 32-бітні BMP.
fn ico(frames: &[RgbaImage]) -> Vec<u8> {
    let mut directory = [0u16, 1, frames.len() as u16]
        .map(u16::to_le_bytes)
        .concat();
    let mut data = Vec::new();
    for frame in frames {
        let size = frame.width();
        let start = data.len();

        // BITMAPINFOHEADER; висота подвоєна, бо за кольорами йде маска прозорості.
        for field in [40, size, size * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            data.extend(u32::to_le_bytes(field));
        }
        for row in frame.rows().rev() {
            for pixel in row {
                let [r, g, b, a] = pixel.0;
                data.extend([b, g, r, a]);
            }
        }
        // Маска порожня: прозорість уже є в альфа-каналі.
        data.resize(data.len() + (size.div_ceil(32) * 4 * size) as usize, 0);

        // 256 записується як 0.
        directory.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        directory.extend(u32::to_le_bytes((data.len() - start) as u32));
        directory.extend(u32::to_le_bytes((6 + 16 * frames.len() + start) as u32));
    }
    directory.extend(data);
    directory
}
