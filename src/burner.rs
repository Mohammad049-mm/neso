use adw::glib;
use adw::prelude::*;
use adw::{Toast, ToastOverlay};
use gtk::{Button, ProgressBar};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

pub fn run_xorriso(
    args: Vec<String>,
    progress: ProgressBar,
    btn: Button,
    toasts: ToastOverlay,
    done_msg: &'static str,
) {
    progress.set_visible(true);
    let p_anim = progress.clone();
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
        if !p_anim.is_visible() {
            return gtk::glib::ControlFlow::Break;
        }
        p_anim.pulse();
        gtk::glib::ControlFlow::Continue
    });
    btn.set_sensitive(false);

    // Fortschrittsbalken sanft pulsieren lassen, solange xorriso arbeitet
    let p_anim = progress.clone();
    let timer = glib::timeout_add_local(Duration::from_millis(120), move || {
        p_anim.pulse();
        glib::ControlFlow::Continue
    });

    let (tx, rx) = mpsc::channel::<Result<(), String>>();

    thread::spawn(move || {
        let mut child = match Command::new("xorriso")
            .args(&args)
            .stderr(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(Err(format!("xorriso nicht gefunden: {}", e)));
                return;
            }
        };

        if let Some(stderr) = child.stderr.take() {
            for line in BufReader::new(stderr).lines().flatten() {
                println!("[xorriso] {}", line);
            }
        }

        match child.wait() {
            Ok(s) if s.success() => {
                let _ = tx.send(Ok(()));
            }
            Ok(s) => {
                let _ = tx.send(Err(format!("Abbruch mit Code {:?}", s.code())));
            }
            Err(e) => {
                let _ = tx.send(Err(e.to_string()));
            }
        }
    });

    glib::MainContext::default().spawn_local(async move {
        loop {
            glib::timeout_future(Duration::from_millis(100)).await;
            if let Ok(res) = rx.try_recv() {
                timer.remove();
                progress.set_visible(false);
                btn.set_sensitive(true);
                match res {
                    Ok(()) => toasts.add_toast(Toast::new(done_msg)),
                    Err(e) => toasts.add_toast(Toast::new(&format!("Fehler: {}", e))),
                }
                break;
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
    progress.set_visible(true);
    btn.set_sensitive(false);
    toasts.add_toast(Toast::new("Schritt 1/2: Lese Quell-Disc aus..."));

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
                                run_xorriso(args, p_b, b_b, t_b, "1:1 Disc-Kopie abgeschlossen!");
                            } else {
                                let _ = std::fs::remove_file(&tmp_iso);
                                t_b.add_toast(Toast::new("1:1 Kopie abgebrochen."));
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
