use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadgeKind {
    Official,
    Custom,
    Installed,
}

#[derive(Clone, Debug)]
pub struct AndroidInstance {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub size_label: String,
    pub badge: Option<BadgeKind>,
    pub popular: bool,
    pub images_path: Option<PathBuf>,
    pub icon_color: u32,
    pub icon_accent: u32,
    pub icon_label: String,
    pub is_installed: bool,
    pub mounted_path: Option<PathBuf>,
    pub is_running: bool,
    pub is_custom: bool,
}

#[derive(Clone, Debug)]
pub struct WaydroidStatus {
    pub session: String,
    pub container: String,
    pub vendor_type: String,
    pub ip_address: Option<String>,
    pub images_path: Option<PathBuf>,
}

impl Default for WaydroidStatus {
    fn default() -> Self {
        Self {
            session: "UNKNOWN".into(),
            container: "UNKNOWN".into(),
            vendor_type: "UNKNOWN".into(),
            ip_address: None,
            images_path: None,
        }
    }
}

pub fn read_waydroid_cfg_images_path() -> Option<PathBuf> {
    let content = fs::read_to_string("/var/lib/waydroid/waydroid.cfg").ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("images_path") {
            let val = rest.trim_start().strip_prefix('=')?.trim();
            if !val.is_empty() {
                return Some(PathBuf::from(val));
            }
        }
    }
    None
}

pub fn query_waydroid_status() -> WaydroidStatus {
    let mut status = WaydroidStatus {
        images_path: read_waydroid_cfg_images_path(),
        ..Default::default()
    };

    if let Ok(output) = Command::new("waydroid").arg("status").output() {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("Session:") {
                status.session = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("Container:") {
                status.container = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("Vendor type:") {
                status.vendor_type = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("IP address:") {
                let ip = v.trim();
                if !ip.is_empty() {
                    status.ip_address = Some(ip.to_string());
                }
            }
        }
    }

    status
}

pub fn format_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    if bytes as f64 >= GB {
        format!("{:.1} GB", bytes as f64 / GB)
    } else {
        format!("{:.0} MB", (bytes as f64 / MB).max(1.0))
    }
}

pub fn dir_images_size(dir: &Path) -> Option<u64> {
    let sys = fs::metadata(dir.join("system.img")).ok()?.len();
    let vendor = fs::metadata(dir.join("vendor.img"))
        .map(|m| m.len())
        .unwrap_or(0);
    Some(sys + vendor)
}

pub fn discover_instances() -> Vec<AndroidInstance> {
    let cfg_path = read_waydroid_cfg_images_path();
    let mut installed_path = None;
    let mut installed_size = None;

    for candidate in [
        cfg_path.clone(),
        Some(PathBuf::from("/usr/share/waydroid-extra/images")),
        Some(PathBuf::from("/var/lib/waydroid/images")),
    ]
    .into_iter()
    .flatten()
    {
        if candidate.join("system.img").exists() {
            installed_size = dir_images_size(&candidate);
            installed_path = Some(candidate);
            break;
        }
    }

    let mut list = vec![
        AndroidInstance {
            id: "android-14-vanilla".into(),
            name: "Android 14 (Vanilla)".into(),
            description: "Stock Android 14, clean and fast.".into(),
            version: "14.0".into(),
            size_label: installed_size
                .map(format_bytes)
                .unwrap_or_else(|| "1.2 GB".into()),
            badge: Some(if installed_path.is_some() {
                BadgeKind::Official
            } else {
                BadgeKind::Official
            }),
            popular: true,
            images_path: installed_path.clone(),
            icon_color: 0x0f766e,
            icon_accent: 0xf97316,
            icon_label: "14".into(),
            is_installed: installed_path.is_some(),
            mounted_path: None,
            is_running: false,
            is_custom: false,
        },
        AndroidInstance {
            id: "android-13-go".into(),
            name: "Android 13 (Go Edition)".into(),
            description: "Lightweight Android for low resources.".into(),
            version: "13.0".into(),
            size_label: "680 MB".into(),
            badge: None,
            popular: true,
            images_path: installed_path.clone(),
            icon_color: 0x16a34a,
            icon_accent: 0x4ade80,
            icon_label: "13".into(),
            is_installed: false,
            mounted_path: None,
            is_running: false,
            is_custom: false,
        },
        AndroidInstance {
            id: "android-12".into(),
            name: "Android 12".into(),
            description: "A smooth and stable experience.".into(),
            version: "12.0".into(),
            size_label: "1.1 GB".into(),
            badge: Some(BadgeKind::Official),
            popular: false,
            images_path: installed_path.clone(),
            icon_color: 0x7c3aed,
            icon_accent: 0xa78bfa,
            icon_label: "12".into(),
            is_installed: false,
            mounted_path: None,
            is_running: false,
            is_custom: false,
        },
        AndroidInstance {
            id: "android-11".into(),
            name: "Android 11".into(),
            description: "Reliable and efficient.".into(),
            version: "11.0".into(),
            size_label: "1.0 GB".into(),
            badge: None,
            popular: false,
            images_path: installed_path,
            icon_color: 0xea580c,
            icon_accent: 0x38bdf8,
            icon_label: "11".into(),
            is_installed: false,
            mounted_path: None,
            is_running: false,
            is_custom: false,
        },
    ];

    // Also scan ~/NanoDroid/images/* for any extra user image directories.
    if let Some(home) = std::env::var_os("HOME") {
        let extra = PathBuf::from(home).join("NanoDroid/images");
        if let Ok(entries) = fs::read_dir(extra) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && path.join("system.img").exists() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    let size_label = dir_images_size(&path)
                        .map(format_bytes)
                        .unwrap_or_else(|| "Unknown".into());
                    list.push(AndroidInstance {
                        id: format!("custom-{name}"),
                        name: name.clone(),
                        description: format!("Custom image at {}", path.display()),
                        version: "Custom".into(),
                        size_label,
                        badge: Some(BadgeKind::Custom),
                        popular: false,
                        images_path: Some(path),
                        icon_color: 0x2563eb,
                        icon_accent: 0x60a5fa,
                        icon_label: "C".into(),
                        is_installed: true,
                        mounted_path: None,
                        is_running: false,
                        is_custom: true,
                    });
                }
            }
        }
    }

    list
}

pub fn find_wdroid_bin(configured: &str) -> Option<PathBuf> {
    let cfg = PathBuf::from(configured.trim());
    if !configured.trim().is_empty() && cfg.exists() {
        return Some(cfg);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("wdroid");
            if sibling.exists() {
                return Some(sibling);
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let local = PathBuf::from(home).join(".local/bin/wdroid");
        if local.exists() {
            return Some(local);
        }
    }
    which("wdroid")
}

pub fn find_adb_bin(configured: &str) -> Option<PathBuf> {
    let cfg = PathBuf::from(configured.trim());
    if !configured.trim().is_empty() && cfg.exists() {
        return Some(cfg);
    }
    if let Some(path) = which("adb") {
        return Some(path);
    }
    if let Some(home) = std::env::var_os("HOME") {
        let sdk = PathBuf::from(home).join("Android/Sdk/platform-tools/adb");
        if sdk.exists() {
            return Some(sdk);
        }
    }
    None
}

fn which(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let full = dir.join(bin);
        if full.is_file() {
            return Some(full);
        }
    }
    None
}

pub fn launch_with_wdroid(
    instance: &AndroidInstance,
    wdroid_cfg: &str,
    window_size: &str,
) -> Result<(u32, String), String> {
    let bin = find_wdroid_bin(wdroid_cfg)
        .ok_or_else(|| "wdroid binary not found (check Settings or ~/.local/bin/wdroid)".to_string())?;

    let mut cmd = Command::new(&bin);
    let sz = window_size.trim();
    if !sz.is_empty() {
        cmd.arg("--size").arg(sz);
    }

    // Hint the image path to any launcher scripts via env var.
    if let Some(images_path) = &instance.images_path {
        cmd.env("NANODROID_IMAGES_PATH", images_path);
    }
    cmd.env("NANODROID_INSTANCE", &instance.name);

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start {}: {e}", bin.display()))?;
    let pid = child.id();

    let msg = format!(
        "Launched {} via {} (PID {pid})",
        instance.name,
        bin.display()
    );
    Ok((pid, msg))
}

pub fn mount_instance_fs(instance: &AndroidInstance) -> Result<(PathBuf, String), String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME environment variable is not set".to_string())?;

    // If we have a real system.img on disk, mount it read-only via pkexec + loop mount.
    if let Some(images_path) = &instance.images_path {
        let sys_img = images_path.join("system.img");
        if sys_img.exists() {
            let mount_root = home.join("NanoDroid/mounts").join(&instance.id);
            let sys_mount = mount_root.join("system");
            fs::create_dir_all(&sys_mount)
                .map_err(|e| format!("Failed to create {}: {e}", sys_mount.display()))?;

            let output = Command::new("pkexec")
                .args([
                    "mount",
                    "-o",
                    "loop,ro",
                    &sys_img.to_string_lossy(),
                    &sys_mount.to_string_lossy(),
                ])
                .output()
                .map_err(|e| format!("Failed to run pkexec mount: {e}"))?;

            if output.status.success() {
                let _ = Command::new("xdg-open").arg(&mount_root).spawn();
                return Ok((
                    sys_mount,
                    format!("Mounted {} at {}", sys_img.display(), mount_root.display()),
                ));
            }

            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if err.is_empty() {
                format!(
                    "Mount cancelled or failed for {} (exit {:?})",
                    sys_img.display(),
                    output.status.code()
                )
            } else {
                format!("Mount failed: {err}")
            });
        }
    }

    // Fallback: open Waydroid userdata directory directly.
    let data_dir = home.join(".local/share/waydroid/data");
    if data_dir.exists() {
        let _ = Command::new("xdg-open").arg(&data_dir).spawn();
        return Ok((
            data_dir.clone(),
            format!("Opened Waydroid data directory at {}", data_dir.display()),
        ));
    }

    Err(format!(
        "No image file found for {} — download or configure images_path first",
        instance.name
    ))
}

pub fn unmount_instance_fs(mount_path: &Path) -> Result<String, String> {
    let output = Command::new("pkexec")
        .args(["umount", &mount_path.to_string_lossy()])
        .output()
        .map_err(|e| format!("Failed to run pkexec umount: {e}"))?;

    if output.status.success() {
        Ok(format!("Unmounted {}", mount_path.display()))
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("Failed to unmount {}", mount_path.display())
        } else {
            format!("Unmount failed: {err}")
        })
    }
}

pub fn connect_adb(adb_cfg: &str, custom_serial: Option<&str>) -> Result<String, String> {
    let adb = find_adb_bin(adb_cfg)
        .ok_or_else(|| "adb not found (install Android SDK platform-tools or set path in Settings)".to_string())?;

    let serial = match custom_serial.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => s.to_string(),
        None => {
            let status = query_waydroid_status();
            let ip = status
                .ip_address
                .unwrap_or_else(|| "192.168.240.112".to_string());
            if ip.contains(':') {
                ip
            } else {
                format!("{ip}:5555")
            }
        }
    };

    let output = Command::new(&adb)
        .args(["connect", &serial])
        .output()
        .map_err(|e| format!("Failed to run adb connect: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = if !stdout.is_empty() { stdout } else { stderr };

    if output.status.success() && !combined.to_lowercase().contains("failed") && !combined.to_lowercase().contains("cannot connect") {
        Ok(format!("ADB: {combined}"))
    } else if combined.is_empty() {
        Err(format!("adb connect {serial} failed"))
    } else {
        Err(format!("ADB ({serial}): {combined}"))
    }
}

pub fn list_adb_devices(adb_cfg: &str) -> Result<Vec<String>, String> {
    let adb = find_adb_bin(adb_cfg)
        .ok_or_else(|| "adb binary not found".to_string())?;
    let output = Command::new(&adb)
        .arg("devices")
        .output()
        .map_err(|e| format!("Failed to run adb devices: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let devices = text
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToString::to_string)
        .collect();
    Ok(devices)
}

pub fn stop_waydroid_session() -> Result<String, String> {
    let output = Command::new("waydroid")
        .args(["session", "stop"])
        .output()
        .map_err(|e| format!("Failed to run waydroid session stop: {e}"))?;
    if output.status.success() {
        Ok("Waydroid session stopped".into())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}
