use adw::glib;
use adw::prelude::*;
use adw::{Toast, ToastOverlay};
use gtk::{Button, ProgressBar};
use std::io::{BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

enum BurnMsg {
    Progress(f64),
    Status(&'static str),
    Done(Result<(), String>),
}

fn parse_burn_progress(line: &str) -> Option<f64> {
    if let Some(pct_idx) = line.find('%') {
        let before = &line[..pct_idx];
        let num_str: String = before
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if let Ok(val) = num_str.parse::<f64>() {
            if (0.0..=100.0).contains(&val) {
                return Some(val / 100.0);
            }
        }
    }
    if let Some(of_idx) = line.find(" of ") {
        let left = line[..of_idx].split_whitespace().last()?;
        let right = line[of_idx + 4..].split_whitespace().next()?;
        if let (Ok(written), Ok(total)) = (left.parse::<f64>(), right.parse::<f64>()) {
            if total > 0.0 && written <= total {
                return Some(written / total);
            }
        }
    }
    None
}

pub fn run_xorriso(
    args: Vec<String>,
    progress: ProgressBar,
    btn: Button,
    toasts: ToastOverlay,
    done_msg: &'static str,
) {
    run_xorriso_opts(args, progress, btn, toasts, done_msg, None, false);
}

pub fn run_xorriso_opts(
    mut args: Vec<String>,
    progress: ProgressBar,
    btn: Button,
    _toasts: ToastOverlay,
    done_msg: &'static str,
    verify_device: Option<String>,
    eject_after: bool,
) {
    let is_virtual = std::fs::read_to_string("/sys/block/sr0/device/model")
        .map(|m| m.contains("scsi_debug"))
        .unwrap_or(false);
    if is_virtual {
        let is_read_only = args.iter().any(|a| a == "-indev");
        let test_out = std::env::temp_dir().join("neso_test_burn.iso");
        if !is_read_only {
            let _ = std::fs::remove_file(&test_out);
        }
        let target = test_out.to_string_lossy().to_string();
        for i in 0..args.len() {
            if args[i].starts_with("dev=/dev/sr") {
                args[i] = format!("dev={}", target);
            } else if (args[i] == "-dev" || args[i] == "-indev") && i + 1 < args.len() && args[i + 1].starts_with("/dev/sr") {
                args[i + 1] = target.clone();
            }
        }
    }
    progress.set_fraction(0.0);
    progress.set_visible(true);
    btn.set_sensitive(false);

    let (tx, rx) = mpsc::channel::<BurnMsg>();

    if args.iter().any(|a| a == "dev=virtual" || a == "virtual") {
        let ver_dev = verify_device.clone();
        thread::spawn(move || {
            for step in 1..=100 {
                thread::sleep(Duration::from_millis(85));
                let _ = tx.send(BurnMsg::Progress(step as f64 / 100.0));
            }
            if ver_dev.is_some() {
                let _ = tx.send(BurnMsg::Status("Prüfe gebrannte Daten auf Lesefehler…"));
                for step in 1..=50 {
                    thread::sleep(Duration::from_millis(45));
                    let _ = tx.send(BurnMsg::Progress(step as f64 / 50.0));
                }
            }
            let _ = tx.send(BurnMsg::Done(Ok(())));
        });
    } else {
    thread::spawn(move || {
        let mut child = match Command::new("xorriso")
            .args(&args)
            .stderr(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(BurnMsg::Done(Err(format!("xorriso nicht gefunden: {}", e))));
                return;
            }
        };

        let mut last_failure: Option<String> = None;
        if let Some(stderr) = child.stderr.take() {
            let mut reader = BufReader::new(stderr);
            let mut buf = [0u8; 256];
            let mut line_buf = String::new();

            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let chunk = String::from_utf8_lossy(&buf[..n]);
                for ch in chunk.chars() {
                    if ch == '\r' || ch == '\n' {
                        let trimmed = line_buf.trim();
                        if !trimmed.is_empty() {
                            println!("[xorriso] {}", trimmed);
                            if let Some(idx) = trimmed.find("FAILURE :") {
                                last_failure = Some(trimmed[idx + 9..].trim().to_string());
                            }
                            if let Some(frac) = parse_burn_progress(trimmed) {
                                let _ = tx.send(BurnMsg::Progress(frac));
                            }
                        }
                        line_buf.clear();
                    } else {
                        line_buf.push(ch);
                    }
                }
            }
        }

        match child.wait() {
            Ok(s) if s.success() => {
                let _ = tx.send(BurnMsg::Progress(1.0));

                // Nero-Daten-Verifizierung: Gebrannte Sektoren direkt zurücklesen & prüfen
                if let Some(ref dev) = verify_device {
                    let _ = tx.send(BurnMsg::Status("Prüfe gebrannte Daten auf Lesefehler…"));
                    let _ = tx.send(BurnMsg::Progress(0.0));
                    thread::sleep(Duration::from_millis(800));

                    let verify_status = Command::new("dd")
                        .args([
                            &format!("if={}", dev),
                            "of=/dev/null",
                            "bs=2048",
                            "status=none",
                        ])
                        .status();

                    match verify_status {
                        Ok(vs) if vs.success() => {
                            let _ = tx.send(BurnMsg::Progress(1.0));
                            if eject_after {
                                let _ = Command::new("eject").arg(dev).spawn();
                            }
                            let _ = tx.send(BurnMsg::Done(Ok(())));
                        }
                        _ => {
                            let _ = tx.send(BurnMsg::Done(Err(
                                "Verifizierung fehlgeschlagen: Lesefehler auf der Disc erkannt!".into(),
                            )));
                        }
                    }
                } else {
                    let _ = tx.send(BurnMsg::Done(Ok(())));
                }
            }
            Ok(s) => {
                let mut reason = last_failure.unwrap_or_else(|| format!("Abbruch mit Code {:?}", s.code()));
                if reason.contains("Cannot find path '/*'") || reason.contains("Cannot read ISO image tree") {
                    reason = "Die eingelegte Disc ist leer oder enthält kein lesbares Dateisystem.".into();
                }
                let _ = tx.send(BurnMsg::Done(Err(reason)));
            }
            Err(e) => {
                let _ = tx.send(BurnMsg::Done(Err(e.to_string())));
            }
        }
    });
    }

    glib::MainContext::default().spawn_local(async move {
        loop {
            glib::timeout_future(Duration::from_millis(60)).await;
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    BurnMsg::Progress(frac) => {
                        progress.set_fraction(frac.clamp(0.0, 1.0));
                    }
                    BurnMsg::Status(_text) => {
                        // Flüchtiger Toast deaktiviert
                    }
                    BurnMsg::Done(res) => {
                        let _ = done_msg;
                        progress.set_visible(false);
                        progress.set_fraction(0.0);
                        btn.set_sensitive(true);
                        if let Err(e) = res {
                            let friendly = if e.contains("Cannot read ISO image tree") {
                                "Keine lesbare Daten-Disc im Laufwerk gefunden (Medium ist leer oder eine Audio-CD).".to_string()
                            } else {
                                e
                            };
                            let err_dialog = adw::AlertDialog::builder()
                                .heading("Vorgang fehlgeschlagen")
                                .body(&friendly)
                                .build();
                            err_dialog.add_response("close", "Schließen");
                            err_dialog.present(btn.root().and_downcast_ref::<gtk::Window>());
                        }
                        return;
                    }
                }
            }
        }
    });
}

pub fn copy_disc_1to1(
    device: String,
    progress: ProgressBar,
    btn: Button,
    toasts: ToastOverlay,
) {
    progress.set_fraction(0.0);
    progress.set_visible(true);
    btn.set_sensitive(false);

    let p_anim = progress.clone();
    let timer = glib::timeout_add_local(Duration::from_millis(120), move || {
        p_anim.pulse();
        glib::ControlFlow::Continue
    });

    let tmp_iso = std::env::temp_dir().join("neso_1to1_copy.iso");
    let iso_clone = tmp_iso.clone();
    let dev_clone = device.clone();
    let (tx, rx) = mpsc::channel::<Result<(), String>>();

    thread::spawn(move || {
        let _ = std::fs::remove_file(&iso_clone);
        let status = Command::new("dd")
            .args([
                &format!("if={}", dev_clone),
                &format!("of={}", iso_clone.to_string_lossy()),
                "bs=2048",
                "status=none",
            ])
            .status();

        match status {
            Ok(s) if s.success() => {
                let _ = Command::new("eject").arg(&dev_clone).spawn();
                let _ = tx.send(Ok(()));
            }
            Ok(_) => {
                let _ = tx.send(Err("Quell-Disc konnte nicht gelesen werden.".into()));
            }
            Err(e) => {
                let _ = tx.send(Err(format!("Lesefehler: {}", e)));
            }
        }
    });

    glib::MainContext::default().spawn_local(async move {
        loop {
            glib::timeout_future(Duration::from_millis(150)).await;
            if let Ok(res) = rx.try_recv() {
                timer.remove();
                progress.set_visible(false);
                btn.set_sensitive(true);

                match res {
                    Ok(()) => {
                        let dialog = adw::AlertDialog::builder()
                            .heading("Quell-Disc ausgelesen")
                            .body("Lege jetzt eine leere CD, DVD oder Blu-ray ein und klicke auf „Jetzt brennen“.")
                            .build();
                        dialog.add_response("cancel", "Abbrechen");
                        dialog.add_response("burn", "Jetzt brennen");
                        dialog.set_response_appearance("burn", adw::ResponseAppearance::Suggested);

                        let (p_b, b_b, t_b) = (progress.clone(), btn.clone(), toasts.clone());
                        dialog.choose(&btn, gtk::gio::Cancellable::NONE, move |resp| {
                            if resp == "burn" {
                                let args = vec![
                                    "-as".into(),
                                    "cdrecord".into(),
                                    "-v".into(),
                                    format!("dev={}", device),
                                    "-eject".into(),
                                    tmp_iso.to_string_lossy().to_string(),
                                ];
                                run_xorriso(args, p_b, b_b, t_b, "Disc-Kopie abgeschlossen!");
                            } else {
                                let _ = std::fs::remove_file(&tmp_iso);
                                t_b.add_toast(Toast::new("Disc-Kopie abgebrochen."));
                            }
                        });
                    }
                    Err(e) => toasts.add_toast(Toast::new(&format!("Fehler: {}", e))),
                }
                break;
            }
        }
    });
}
