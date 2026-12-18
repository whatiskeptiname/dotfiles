//! Hardware sensors under /sys, found by name: hwmon numbers change
//! between boots.

use std::fs;
use std::path::{Path, PathBuf};

/// The hwmon directory under `sys` (normally /sys) whose `name` is `name`.
pub fn hwmon(sys: &Path, name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(sys.join("class/hwmon")).ok()?
        .filter_map(|e| e.ok().map(|e| e.path())).collect();
    dirs.sort();
    dirs.into_iter().find(|d| read_trimmed(&d.join("name")).as_deref() == Some(name))
}

/// A sysfs file's contents without the trailing newline.
pub fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

/// A sysfs file holding one number.
pub fn read_number(path: &Path) -> Option<u64> {
    read_trimmed(path)?.parse().ok()
}

/// The fan line shared by the CPU and GPU tooltips: "Fans: 2300 · 2200 RPM",
/// or "Fans: off" when none spin; None without a sensor. The sensor is
/// lenovo_wmi_other (yogafan also exists but always reads 0). The firmware
/// runs both fans as a pair over shared heat pipes, so both tooltips show both.
pub fn fans(sys: &Path) -> Option<String> {
    let dir = hwmon(sys, "lenovo_wmi_other")?;
    let mut inputs: Vec<PathBuf> = fs::read_dir(&dir).ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("fan") && n.ends_with("_input")))
        .collect();
    inputs.sort();
    let rpms: Vec<u64> = inputs.iter().filter_map(|p| read_number(p)).collect();
    if rpms.is_empty() {
        return None;
    }
    if rpms.iter().all(|&r| r == 0) {
        return Some("Fans: off".into());
    }
    let list: Vec<String> = rpms.iter().map(u64::to_string).collect();
    Some(format!("Fans: {} RPM", list.join(" · ")))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A throwaway /sys: `files` are (path under it, contents).
    pub fn fake_sys(tag: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("desk-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (path, text) in files {
            let p = root.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        root
    }

    #[test]
    fn finds_a_sensor_by_name() {
        let sys = fake_sys("hwmon", &[("class/hwmon/hwmon0/name", "acpitz\n"),
                                       ("class/hwmon/hwmon3/name", "k10temp\n")]);
        assert_eq!(hwmon(&sys, "k10temp"), Some(sys.join("class/hwmon/hwmon3")));
        assert_eq!(hwmon(&sys, "nvme"), None);
    }

    #[test]
    fn lists_spinning_fans() {
        let sys = fake_sys("fans", &[("class/hwmon/hwmon5/name", "lenovo_wmi_other\n"),
                                     ("class/hwmon/hwmon5/fan1_input", "2300\n"),
                                     ("class/hwmon/hwmon5/fan2_input", "2200\n")]);
        assert_eq!(fans(&sys).as_deref(), Some("Fans: 2300 · 2200 RPM"));
    }

    #[test]
    fn says_off_when_no_fan_spins() {
        let sys = fake_sys("fans-off", &[("class/hwmon/hwmon5/name", "lenovo_wmi_other\n"),
                                         ("class/hwmon/hwmon5/fan1_input", "0\n"),
                                         ("class/hwmon/hwmon5/fan2_input", "0\n")]);
        assert_eq!(fans(&sys).as_deref(), Some("Fans: off"));
    }

    #[test]
    fn says_nothing_without_a_sensor() {
        let sys = fake_sys("fans-none", &[("class/hwmon/hwmon0/name", "acpitz\n")]);
        assert_eq!(fans(&sys), None);
    }
}
