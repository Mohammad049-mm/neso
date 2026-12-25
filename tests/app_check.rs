use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn test_system_tools_available() {
    for tool in ["xorriso", "cdparanoia", "gst-launch-1.0", "lsblk"] {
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

    assert!(out.status.success(), "ISO-Erstellung fehlgeschlagen");
    assert!(iso_path.exists() && fs::metadata(&iso_path).unwrap().len() > 0);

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

    assert!(ext.status.success());
    assert_eq!(fs::read_to_string(extract_dir.join("hello.txt")).unwrap(), "Neso Testinhalt");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_gstreamer_audio_cd_pipeline() {
    let wav_path = std::env::temp_dir().join("neso_audio_test.wav");
    let _ = fs::remove_file(&wav_path);

    let out = Command::new("gst-launch-1.0")
        .args([
            "-q",
            "audiotestsrc", "num-buffers=10",
            "!", "audioconvert",
            "!", "audioresample",
            "!", "audio/x-raw,rate=44100,channels=2,format=S16LE",
            "!", "wavenc",
            "!", "filesink", &format!("location={}", wav_path.display()),
        ])
        .output()
        .expect("gst-launch-1.0 konnte nicht gestartet werden");

    assert!(out.status.success(), "GStreamer Audio-CD-Pipeline fehlgeschlagen");
    assert!(wav_path.exists() && fs::metadata(&wav_path).unwrap().len() > 44);
    let _ = fs::remove_file(&wav_path);
}

#[test]
fn test_m3u_playlist_roundtrip() {
    let m3u_path = std::env::temp_dir().join("neso_test.m3u");
    let content = "#EXTM3U\n/music/track01.flac\n/music/track02.mp3\n";
    fs::write(&m3u_path, content).unwrap();

    let loaded = fs::read_to_string(&m3u_path).unwrap();
    let tracks: Vec<&str> = loaded.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).collect();
    assert_eq!(tracks, vec!["/music/track01.flac", "/music/track02.mp3"]);
    let _ = fs::remove_file(&m3u_path);
}

#[test]
fn test_assets_and_metadata_exist() {
    let required = [
        "data/Icons/data-project.png",
        "data/Icons/audio-cd.png",
        "data/Icons/video-dvd.png",
        "data/Icons/iso-create.png",
        "data/Icons/iso-burn.png",
        "data/org.neso.Neso.desktop",
        "data/org.neso.Neso.metainfo.xml",
        "LICENSE",
    ];
    for path in required {
        assert!(Path::new(path).exists(), "Pflichtdatei fehlt: {}", path);
    }

    let desktop = fs::read_to_string("data/org.neso.Neso.desktop").unwrap();
    assert!(desktop.contains("[Desktop Entry]") && desktop.contains("Exec=neso"));

    let metainfo = fs::read_to_string("data/org.neso.Neso.metainfo.xml").unwrap();
    assert!(metainfo.contains("<component") && metainfo.contains("org.neso.Neso"));
}

#[test]
fn test_cairo_cover_surface_rendering() {
    let mut surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 600, 600)
        .expect("ImageSurface fehlgeschlagen");
    {
        let ctx = gtk::cairo::Context::new(&surface).expect("Cairo Context fehlgeschlagen");
        ctx.set_source_rgb(0.1, 0.1, 0.1);
        ctx.paint().unwrap();
    }
    let data = surface.data().expect("Surface-Daten nicht lesbar");
    assert_eq!(data.len(), 600 * 600 * 4);
    assert!(data[0] > 0 || data[3] == 255, "Surface wurde nicht gezeichnet");
}
