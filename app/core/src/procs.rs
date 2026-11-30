//! Detect NI software that would fight us over the device's LEDs/display.
//! NIHardwareService itself does not (protocol.md 4.1c); the apps do.

const CONFLICTING: [(&str, &str); 4] = [
    ("maschine 2.exe", "Maschine 2"),
    ("maschine.exe", "Maschine"),
    ("controller editor.exe", "Controller Editor"),
    ("komplete kontrol.exe", "Komplete Kontrol"),
];

#[cfg(windows)]
pub fn conflicting_ni_apps() -> Vec<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut found = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let exe = String::from_utf16_lossy(&e.szExeFile[..len]).to_lowercase();
            if let Some((_, label)) = CONFLICTING.iter().find(|(x, _)| *x == exe) {
                if !found.iter().any(|f| f == label) {
                    found.push(label.to_string());
                }
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    found
}

#[cfg(not(windows))]
pub fn conflicting_ni_apps() -> Vec<String> {
    let _ = CONFLICTING;
    vec![]
}
