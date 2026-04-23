// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    Manager,
};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PortInfo {
    pub port: u16,
    pub pid: u32,
    pub process_name: String,
    pub address: String,
    pub state: String,
}

fn is_dev_port(port: u16) -> bool {
    matches!(port,
        3000 | 3001 | 3002 | 3003 | 3004 | 3005 |
        5173 | 5174 | 5175 | 5176 | 5177 | 5178 | 5179 |
        8000 | 8001 | 8008 | 8080 | 8081 | 8888 |
        4321 | 5000 | 5001 | 4200 | 7575 |
        9000 | 9001 | 9002 | 9090 |
        5432 | 5433 | 3306 | 27017 | 6379 |
        9200 | 9300 | 15672 | 8500 | 2375 | 2376 |
        1337 | 4000 | 4001 | 4002
    )
}

fn fetch_ports() -> Vec<PortInfo> {
    let mut ports = Vec::new();

    if let Ok(output) = std::process::Command::new("ss").arg("-tlnp").output() {
        for line in String::from_utf8_lossy(&output.stdout).lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                if let Some(addr) = parts.get(3) {
                    if let Some(col) = addr.rfind(':') {
                        if let Ok(port) = addr[col + 1..].parse::<u16>() {
                            if is_dev_port(port) {
                                let mut pid = 0u32;
                                let mut name = format!("Port {}", port);
                                
                                if let Some(last) = parts.last() {
                                    if last.starts_with("users:((") {
                                        let s = *last;
                                        if let Some(quote_start) = s.find('"') {
                                            if let Some(quote_end) = s[quote_start+1..].find('"') {
                                                let p_name = &s[quote_start+1..quote_start+1+quote_end];
                                                name = p_name.to_string();
                                                
                                                if name.starts_with("node") { name = "node".to_string(); }
                                                else if name.starts_with("python") { name = "python".to_string(); }
                                                else if name.starts_with("npm") { name = "npm".to_string(); }
                                                else if name.starts_with("java") { name = "java".to_string(); }
                                            }
                                        }
                                        
                                        if let Some(p) = s.find("pid=") {
                                            let pid_str = &s[p + 4..];
                                            if let Some(end) = pid_str.find(|c: char| !c.is_ascii_digit()) {
                                                pid = pid_str[..end].parse().unwrap_or(0);
                                            } else {
                                                pid = pid_str.parse().unwrap_or(0);
                                            }
                                        }
                                    }
                                }
                                
                                if !ports.iter().any(|x: &PortInfo| x.port == port) {
                                    ports.push(PortInfo {
                                        port,
                                        pid,
                                        process_name: name,
                                        address: addr.to_string(),
                                        state: parts[0].to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    ports.sort_by_key(|p| p.port);
    ports
}

#[tauri::command]
fn get_ports() -> Vec<PortInfo> {
    fetch_ports()
}

#[tauri::command]
fn kill_port(pid: u32) -> Result<String, String> {
    if pid == 0 { return Err("Invalid PID".to_string()); }
    std::process::Command::new("kill").arg("-9").arg(pid.to_string())
        .output().map_err(|e| e.to_string())?;
    Ok(format!("Killed {}", pid))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![get_ports, kill_port])
        .setup(|app| {
            // Ocultar ventana principal inmediatamente (no la usaremos)
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }

            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&quit])?;

            let _tray = TrayIconBuilder::with_id("main_tray")
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip("Port Kill")
                .on_menu_event(|app, event| {
                    match event.id.as_ref() {
                        "quit" => { app.exit(0); }
                        "kill_all" => {
                            let ports = fetch_ports();
                            for port in ports {
                                if port.pid > 0 {
                                    let _ = kill_port(port.pid);
                                }
                            }
                        }
                        id if id.starts_with("kill_") => {
                            if let Ok(pid) = id["kill_".len()..].parse::<u32>() {
                                let _ = kill_port(pid);
                            }
                        }
                        _ => {}
                    }
                })
                .build(app)?;

            let app_handle = app.handle().clone();
            
            // Hilo en segundo plano para actualizar el menú dinámicamente
            std::thread::spawn(move || {
                let mut last_ports: Vec<PortInfo> = Vec::new();
                let mut first_run = true;
                
                loop {
                    let ports = fetch_ports();
                    
                    // Actualizar si es la primera vez o si hay cambios
                    if first_run || ports != last_ports {
                        first_run = false;
                        last_ports = ports.clone();
                        
                        let mut items: Vec<Box<dyn tauri::menu::IsMenuItem<tauri::Wry>>> = Vec::new();
                        
                        if let Ok(kill_all) = MenuItem::with_id(&app_handle, "kill_all", "Kill All Processes", true, None::<&str>) {
                            items.push(Box::new(kill_all));
                        }
                        
                        if let Ok(sep) = PredefinedMenuItem::separator(&app_handle) {
                            items.push(Box::new(sep));
                        }
                        
                        let mut has_active = false;
                        for port in &ports {
                            if port.pid > 0 {
                                has_active = true;
                                let text = format!("Kill: Port {}: {} (PID: {})", port.port, port.process_name, port.pid);
                                let id = format!("kill_{}", port.pid);
                                if let Ok(item) = MenuItem::with_id(&app_handle, id, &text, true, None::<&str>) {
                                    items.push(Box::new(item));
                                }
                            }
                        }
                        
                        if !has_active {
                            if let Ok(empty) = MenuItem::with_id(&app_handle, "empty", "No active ports", false, None::<&str>) {
                                items.push(Box::new(empty));
                            }
                        }
                        
                        if let Ok(sep) = PredefinedMenuItem::separator(&app_handle) {
                            items.push(Box::new(sep));
                        }
                        
                        if let Ok(quit) = MenuItem::with_id(&app_handle, "quit", "Quit", true, None::<&str>) {
                            items.push(Box::new(quit));
                        }
                        
                        let items_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = items.iter().map(|b| b.as_ref()).collect();
                        
                        if let Ok(new_menu) = Menu::with_items(&app_handle, &items_refs) {
                            if let Some(tray) = app_handle.tray_by_id("main_tray") {
                                let _ = tray.set_menu(Some(new_menu));
                            }
                        }
                    }
                    
                    std::thread::sleep(Duration::from_secs(2));
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error running tauri");
}