use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct OpticalDrive {
    pub device: String,
    pub model: String,
}

pub type DriveState = Rc<RefCell<Option<OpticalDrive>>>;

pub fn detect_optical_drive() -> Option<OpticalDrive> {
    let entries = fs::read_dir("/sys/class/block").ok()?;
    let mut sr_devices: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.starts_with("sr"))
        .collect();
    sr_devices.sort();

    for sr in sr_devices {
        let dev_path = format!("/dev/{}", sr);
        if Path::new(&dev_path).exists() {
            let vendor = fs::read_to_string(format!("/sys/class/block/{}/device/vendor", sr))
                .map_or_else(|_| String::new(), |s| s.trim().to_string());
            let model = fs::read_to_string(format!("/sys/class/block/{}/device/model", sr))
                .map_or_else(|_| "Optisches Laufwerk".to_string(), |s| s.trim().to_string());
            let name = format!("{} {}", vendor, model).trim().to_string();
            return Some(OpticalDrive {
                device: dev_path,
                model: if name.is_empty() { "Optisches Laufwerk".to_string() } else { name },
            });
        }
    }
    None
}

pub fn drive_subtitle(drive: &DriveState) -> String {
    match *drive.borrow() {
        Some(ref d) => format!("{} ({})", d.model, d.device),
        None => "Kein Laufwerk gefunden".to_string(),
    }
}
