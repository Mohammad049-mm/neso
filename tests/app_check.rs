use std::fs;
use std::process::Command;

#[test]
fn test_system_tools_available() {
    for tool in ["xorriso", "cdparanoia", "gst-launch-1.0"] {
        let status = Command::new("which").arg(tool).output().expect("which failed");
        assert!(status.status.success(), "Benötigtes System-Tool fehlt: {}", tool);
    }
}

#[test]
fn test_iso_creation_and_extraction() {
    let tmp = std::env::temp_dir().join("neso_auto_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let src_file = tmp.join("hello.txt");
    fs::write(&src_file, "Neso Testinhalt").unwrap();

    let iso_path = tmp.join("test_output.iso");
    let out = Command::new("xorriso")
        .args([
            "-outdev", iso_path.to_str().unwrap(),
            "-volid", "NESO_UNIT",
            "-joliet", "on",
            "-rockridge", "on",
            "-map", src_file.to_str().unwrap(), "/hello.txt",
            "-commit",
        ])
        .output()
        .expect("xorriso konnte nicht gestartet werden");

    assert!(out.status.success(), "ISO-Erstellung fehlgeschlagen: {}", String::from_utf8_lossy(&out.stderr));
    assert!(iso_path.exists() && fs::metadata(&iso_path).unwrap().len() > 0, "ISO-Datei ist leer");

    let extract_dir = tmp.join("extracted");
    fs::create_dir_all(&extract_dir).unwrap();
    let ext = Command::new("xorriso")
        .args([
            "-osirrox", "on",
            "-indev", iso_path.to_str().unwrap(),
            "-extract", "/", extract_dir.to_str().unwrap(),
        ])
        .output()
        .expect("xorriso extract fehlgeschlagen");

    assert!(ext.status.success(), "ISO-Extraktion fehlgeschlagen");
    let read_back = fs::read_to_string(extract_dir.join("hello.txt")).unwrap();
    assert_eq!(read_back, "Neso Testinhalt");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_assets_and_icons_exist() {
    let required = [
        "data/Icons/data-project.png",
        "data/Icons/audio-cd.png",
        "data/Icons/video-dvd.png",
        "data/Icons/iso-create.png",
        "data/Icons/iso-burn.png",
    ];
    for path in required {
        assert!(std::path::Path::new(path).exists(), "Asset fehlt: {}", path);
    }
}
