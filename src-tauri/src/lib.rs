// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{TrayIconBuilder, TrayIconEvent, MouseButton, MouseButtonState},
    Manager,
};

#[derive(Serialize, Deserialize, Debug, Clone)]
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

#[tauri::command]
fn get_ports() -> Vec<PortInfo> {
    let mut ports = Vec::new();

    if let Ok(content) = std::fs::read_to_string("/proc/net/tcp") {
        for line in content.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                if let Ok(state_val) = u8::from_str_radix(parts[3], 16) {
                    if state_val == 0x0A {
                        if let Some(col) = parts[1].find(':') {
                            if let Ok(port) = u16::from_str_radix(&parts[1][col + 1..], 16) {
                                if port > 0 && is_dev_port(port) {
                                    ports.push(PortInfo {
                                        port,
                                        pid: 0,
                                        process_name: format!("Port {}", port),
                                        address: format!("0.0.0.0:{}", port),
                                        state: "LISTENING".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if let Ok(output) = std::process::Command::new("ss").arg("-tlnp").output() {
        for line in String::from_utf8_lossy(&output.stdout).lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 6 {
                if let Some(addr) = parts.get(3) {
                    if let Some(col) = addr.rfind(':') {
                        if let Ok(port) = addr[col + 1..].parse::<u16>() {
                            if is_dev_port(port) {
                                let mut pid = 0u32;
                                let mut name = format!("Port {}", port);
                                if let Some(last) = parts.last() {
                                    if let Some(p) = last.find("pid=") {
                                        let s = &last[p + 4..];
                                        if let Some(end) = s.find(|c: char| !c.is_ascii_digit()) {
                                            pid = s[..end].parse().unwrap_or(0);
                                        }
                                        name = if last.contains("node") { "node".to_string() }
                                            else if last.contains("python") { "python".to_string() }
                                            else if last.contains("npm") { "npm".to_string() }
                                            else if last.contains("java") { "java".to_string() }
                                            else { format!("Port {}", port) };
                                    }
                                }
                                if let Some(p) = ports.iter_mut().find(|x| x.port == port) {
                                    p.pid = pid;
                                    p.process_name = name;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    ports.sort_by_key(|p| p.port);
    ports.dedup_by(|a, b| a.port == b.port);
    ports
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
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let show = MenuItem::with_id(app, "show", "Show Window", true, None::<&str>)?;
            let sep = MenuItem::with_id(app, "sep", "─────────────", false, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &sep, &quit])?;

            // Configurar auto-ocultado al perder el foco
            if let Some(window) = app.get_webview_window("main") {
                let window_clone = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::Focused(focused) = event {
                        if !focused {
                            let _ = window_clone.hide();
                        }
                    }
                });
            }

            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip("Port Kill")
                .on_menu_event(|app, event| {
                    match event.id.as_ref() {
                        "quit" => { app.exit(0); }
                        "show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        if let Some(window) = tray.app_handle().get_webview_window("main") {
                            let is_visible = window.is_visible().unwrap_or(false);
                            
                            if is_visible {
                                let _ = window.hide();
                            } else {
                                // Posicionar en la esquina superior derecha
                                if let Ok(Some(monitor)) = window.current_monitor() {
                                    let monitor_size = monitor.size();
                                    let scale_factor = monitor.scale_factor();
                                    
                                    // Dimensiones lógicas: 400x500 (según tauri.conf.json)
                                    let width_physical = 400.0 * scale_factor;
                                    
                                    let margin_x = 20.0 * scale_factor;
                                    let margin_y = 10.0 * scale_factor; // Top panel in gnome is usually 27-32 logical px, so 10 margin is fine if we want it floating, or just under the bar
                                    
                                    // Alinear a la derecha
                                    let x = (monitor_size.width as f64 - width_physical - margin_x) as i32;
                                    // Alinear arriba, dejando espacio para la barra superior (ej: 40px * scale)
                                    let y = (40.0 * scale_factor + margin_y) as i32;
                                    
                                    let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(x, y)));
                                }
                                
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error running tauri");
}