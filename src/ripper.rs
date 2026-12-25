use adw::prelude::*;
use adw::glib;
use adw::ToastOverlay;
use flacenc::bitsink::ByteSink;
use flacenc::component::BitRepr;
use flacenc::error::Verify;
use gtk::{Button, ProgressBar};
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

pub fn start_cd_rip(
    device: String,
    format_idx: u32,
    progress: ProgressBar,
    btn: Button,
    _toasts: ToastOverlay,
) {
    progress.set_visible(true);
    btn.set_sensitive(false);

    let p_anim = progress.clone();
    let timer = glib::timeout_add_local(Duration::from_millis(120), move || {
        p_anim.pulse();
        glib::ControlFlow::Continue
    });

    let output_dir = glib::user_special_dir(glib::UserDirectory::Music)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Neso-Rips");

    let (tx, rx) = mpsc::channel::<Result<usize, String>>();

    thread::spawn(move || {
        let tmp_dir = std::env::temp_dir().join("neso_rip_tmp");
        let _ = fs::remove_dir_all(&tmp_dir);
        let _ = fs::create_dir_all(&tmp_dir);
        let _ = fs::create_dir_all(&output_dir);

        let status = Command::new("cdparanoia")
            .args(["-d", &device, "-B"])
            .current_dir(&tmp_dir)
            .status();

        match status {
            Ok(s) if s.success() => {}
            Ok(_) => {
                let _ = tx.send(Err("Keine Audio-CD im Laufwerk oder Lesefehler.".into()));
                return;
            }
            Err(e) => {
                let _ = tx.send(Err(format!("cdparanoia fehlt: {}", e)));
                return;
            }
        }

        let mut wav_files: Vec<PathBuf> = fs::read_dir(&tmp_dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "wav"))
            .collect();
        wav_files.sort();

        if wav_files.is_empty() {
            let _ = tx.send(Err("Keine Audio-Tracks gefunden.".into()));
            return;
        }

        let count = wav_files.len();
        let results: Vec<Result<(), String>> = wav_files
            .par_iter()
            .enumerate()
            .map(|(idx, wav_path)| {
                let track = format!("Track_{:02}", idx + 1);
                if format_idx == 0 {
                    encode_wav_to_flac(wav_path, &output_dir.join(format!("{}.flac", track)))
                } else {
                    fs::copy(wav_path, output_dir.join(format!("{}.wav", track)))
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            })
            .collect();

        let _ = fs::remove_dir_all(&tmp_dir);

        if let Some(Err(e)) = results.into_iter().find(|r| r.is_err()) {
            let _ = tx.send(Err(e));
        } else {
            let _ = tx.send(Ok(count));
        }
    });

    glib::MainContext::default().spawn_local(async move {
        loop {
            glib::timeout_future(Duration::from_millis(120)).await;
            if let Ok(res) = rx.try_recv() {
                timer.remove();
                progress.set_visible(false);
                btn.set_sensitive(true);
                match res {
                    Ok(n) => {
                        let dlg = adw::AlertDialog::builder()
                            .heading("Audio-CD erfolgreich gerippt")
                            .body(&format!("{} Tracks nach ~/Musik/Neso-Rips gespeichert!", n))
                            .build();
                        dlg.add_response("close", "Schließen");
                        dlg.present(btn.root().and_downcast_ref::<gtk::Window>());
                    }
                    Err(e) => {
                        let dlg = adw::AlertDialog::builder()
                            .heading("Audio-CD Hinweis")
                            .body(&e)
                            .build();
                        dlg.add_response("close", "Schließen");
                        dlg.present(btn.root().and_downcast_ref::<gtk::Window>());
                    }
                }
                break;
            }
        }
    });
}

fn encode_wav_to_flac(wav_path: &Path, flac_path: &Path) -> Result<(), String> {
    let raw = fs::read(wav_path).map_err(|e| e.to_string())?;
    if raw.len() <= 44 {
        return Err("Ungültige WAV-Datei".into());
    }
    let samples: Vec<i32> = raw[44..]
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as i32)
        .collect();

    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|e| format!("{:?}", e))?;
    let source = flacenc::source::MemSource::from_samples(&samples, 2, 16, 44100);
    let flac_stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|e| format!("{:?}", e))?;

    let mut sink = ByteSink::new();
    flac_stream.write(&mut sink).map_err(|e| format!("{:?}", e))?;
    fs::write(flac_path, sink.as_slice()).map_err(|e| e.to_string())
}
