// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
        5432 | 5433 |
        3306 |
        27017 |
        6379 |
        9200 | 9300 |
        15672 |
        8500 |
        2375 | 2376 |
        1337 |
        4000 | 4001 | 4002
    )
}

#[tauri::command]
fn get_ports() -> Vec<PortInfo> {
    let mut ports = Vec::new();

    let important_ports: HashMap<u16, &str> = [
        (3000, "React/Vite"),
        (3001, "React Alt"),
        (3002, "Port Kill Dashboard"),
        (5173, "Vite Dev"),
        (5174, "Vite Alt"),
        (5175, "Vite Alt 2"),
        (5176, "Vite Alt 3"),
        (5177, "Vite Alt 4"),
        (5178, "Vite Alt 5"),
        (5179, "Vite Alt 6"),
        (8000, "Python/Django"),
        (8001, "Python Alt"),
        (8080, "Java/Tomcat"),
        (8081, "Java Alt"),
        (4321, "Dev Server"),
        (5000, "Flask/React"),
        (5001, "Flask Alt"),
        (4200, "Angular"),
        (4201, "Angular Alt"),
        (9000, "Java Debug"),
        (9001, "Java Debug Alt"),
        (9090, "Prometheus"),
        (5432, "PostgreSQL"),
        (3306, "MySQL"),
        (27017, "MongoDB"),
        (6379, "Redis"),
        (9200, "Elasticsearch"),
        (15672, "RabbitMQ"),
        (8500, "Consul"),
        (2375, "Docker"),
        (1337, "Dev"),
        (4000, "Node"),
        (4001, "Node Alt"),
    ].into_iter().collect();

    if let Ok(content) = std::fs::read_to_string("/proc/net/tcp") {
        for line in content.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let local_addr = parts[1];
                let state_hex = parts[3];
                if let Ok(state_val) = u8::from_str_radix(state_hex, 16) {
                    if state_val == 0x0A || state_val == 0x01 {
                        if let Some(colon_pos) = local_addr.find(':') {
                            let hex_port = &local_addr[colon_pos + 1..];
                            if let Ok(port) = u16::from_str_radix(hex_port, 16) {
                                if port > 0 && is_dev_port(port) {
                                    let state_str = if state_val == 0x0A { "LISTENING" } else { "CONNECTED" };
                                    ports.push(PortInfo {
                                        port,
                                        pid: 0,
                                        process_name: important_ports.get(&port).unwrap_or(&"unknown").to_string(),
                                        address: format!("0.0.0.0:{}", port),
                                        state: state_str.to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if let Ok(content) = std::fs::read_to_string("/proc/net/tcp6") {
        for line in content.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let local_addr = parts[1];
                let state_hex = parts[3];
                if let Ok(state_val) = u8::from_str_radix(state_hex, 16) {
                    if state_val == 0x0A || state_val == 0x01 {
                        if let Some(colon_pos) = local_addr.find(':') {
                            let hex_port = &local_addr[colon_pos + 1..];
                            if let Ok(port) = u16::from_str_radix(hex_port, 16) {
                                if port > 0 && is_dev_port(port) {
                                    let state_str = if state_val == 0x0A { "LISTENING" } else { "CONNECTED" };
                                    ports.push(PortInfo {
                                        port,
                                        pid: 0,
                                        process_name: important_ports.get(&port).unwrap_or(&"unknown").to_string(),
                                        address: format!("[::]:{}", port),
                                        state: state_str.to_string(),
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
        let ss_output = String::from_utf8_lossy(&output.stdout);
        for line in ss_output.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 6 {
                if let Some(addr_part) = parts.get(3) {
                    if let Some(colon_pos) = addr_part.rfind(':') {
                        if let Ok(port) = addr_part[colon_pos + 1..].parse::<u16>() {
                            if is_dev_port(port) {
                                if let Some(last) = parts.last() {
                                    if last.contains("pid=") {
                                        if let Some(pid_start) = last.find("pid=") {
                                            let pid_str = &last[pid_start + 4..];
                                            if let Some(pid_end) = pid_str.find(|c: char| !c.is_ascii_digit()) {
                                                let pid: u32 = pid_str[..pid_end].parse().unwrap_or(0);
                                                let process_name = if last.contains("node") {
                                                    "node".to_string()
                                                } else if last.contains("python") {
                                                    "python".to_string()
                                                } else if last.contains("npm") {
                                                    "npm".to_string()
                                                } else if last.contains("java") {
                                                    "java".to_string()
                                                } else if last.contains("docker") {
                                                    "docker".to_string()
                                                } else {
                                                    "unknown".to_string()
                                                };

                                                if let Some(existing) = ports.iter_mut().find(|p| p.port == port) {
                                                    existing.pid = pid;
                                                    existing.process_name = process_name;
                                                }
                                            }
                                        }
                                    }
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
    ports.retain(|p| p.state == "LISTENING");

    ports
}

#[tauri::command]
fn kill_port(pid: u32) -> Result<String, String> {
    if pid == 0 {
        return Err("Invalid PID".to_string());
    }
    std::process::Command::new("kill")
        .arg("-9")
        .arg(pid.to_string())
        .output()
        .map_err(|e| e.to_string())?;
    Ok(format!("Process {} killed", pid))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![get_ports, kill_port])
        .setup(|_app| {
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}