use tauri::{tray::TrayIconBuilder, menu::IsMenuItem, Wry};
fn main() {
    let builder = TrayIconBuilder::<Wry>::with_id("main_tray");
}
