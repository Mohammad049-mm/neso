use crate::burner::{copy_disc_1to1, run_xorriso};
use crate::drive::{detect_optical_drive, drive_subtitle, DriveState};
use adw::prelude::*;
use adw::{ActionRow, AlertDialog, PreferencesGroup, PreferencesPage, StatusPage, Toast, ToastOverlay};
use gtk::{Box, Button, DropDown, FileDialog, Orientation, ProgressBar, StringList};

pub fn check_drive_or_warn(btn: &Button, drive: &DriveState) -> bool {
    *drive.borrow_mut() = detect_optical_drive();
    if drive.borrow().is_none() {
        let dialog = AlertDialog::builder()
            .heading("Kein Laufwerk gefunden")
            .body("Bitte schließe ein CD-, DVD- oder Blu-ray-Laufwerk an, um fortzufahren.")
            .build();
        dialog.add_response("ok", "OK");
        dialog.present(btn.root().and_downcast_ref::<gtk::Window>());
        return false;
    }
    true
}

pub fn simple_page(
    toasts: &ToastOverlay,
    drive: &DriveState,
    icon: &str,
    title: &str,
    desc: &str,
    btn_label: &str,
    msg: &str,
    with_file_dialog: bool,
) -> gtk::Widget {
    let progress = ProgressBar::builder().visible(false).margin_top(16).build();
    let add_btn = Button::builder()
        .label(btn_label)
        .halign(gtk::Align::Center)
        .css_classes(["suggested-action", "pill"])
        .build();

    // Bei "Abbild brennen" bleibt es bei der direkten ISO/CUE/TOC-Auswahl
    if with_file_dialog {
        let box_wrap = Box::new(Orientation::Vertical, 10);
        box_wrap.set_halign(gtk::Align::Center);
        box_wrap.append(&add_btn);
        box_wrap.append(&progress);
        let (t, d, p_clone) = (toasts.clone(), drive.clone(), progress.clone());
        add_btn.connect_clicked(move |button| {
            if !check_drive_or_warn(button, &d) {
                return;
            }
            let dialog = FileDialog::builder().title("Disc-Abbild wählen").modal(true).build();
            let root = button.root().and_downcast::<gtk::Window>();
            let (t_in, d_in, p_in, b_in) = (t.clone(), d.clone(), p_clone.clone(), button.clone());
            dialog.open(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
                if let (Ok(file), Some(drv)) = (res, d_in.borrow().clone()) {
                    if let Some(path) = file.path() {
                        let args = vec![
                            "-as".into(), "cdrecord".into(), "-v".into(),
                            format!("dev={}", drv.device),
                            path.to_string_lossy().to_string(),
                        ];
                        run_xorriso(args, p_in, b_in, t_in, "Abbild erfolgreich gebrannt!");
                    }
                }
            });
        });

        return StatusPage::builder()
            .icon_name(icon)
            .title(title)
            .description(desc)
            .child(&box_wrap)
            .build()
            .upcast();
    }

    // Für Daten-, Audio- und Video-Projekte: Sichtbare Dateiliste + Speicherplatz-Balken + Brenn-Button
    let page = PreferencesPage::new();
    let icon_group = PreferencesGroup::new();
    let img = gtk::Image::builder()
        .icon_name(icon)
        .pixel_size(64)
        .margin_bottom(12)
        .halign(gtk::Align::Center)
        .build();
    icon_group.add(&img);
    page.add(&icon_group);

    add_btn.set_margin_top(12);
    let header_group = PreferencesGroup::builder().title(title).description(desc).build();
    header_group.add(&add_btn);

    let list_group = PreferencesGroup::builder()
        .title("Ausgewählte Dateien / Tracks")
        .visible(false)
        .build();

    let size_label = gtk::Label::builder()
        .label("Belegt: 0 MB / 700 MB (CD)")
        .halign(gtk::Align::Start)
        .margin_top(12)
        .build();
    let level_bar = gtk::LevelBar::builder().min_value(0.0).max_value(700.0).value(0.0).build();

    let burn_btn = Button::builder()
        .label("Projekt jetzt brennen")
        .halign(gtk::Align::Center)
        .margin_top(14)
        .css_classes(["suggested-action", "pill"])
        .build();

    list_group.add(&size_label);
    list_group.add(&level_bar);
    list_group.add(&burn_btn);
    list_group.add(&progress);

    let files_state = std::rc::Rc::new(std::cell::RefCell::new(Vec::<std::path::PathBuf>::new()));

    let (t, toast_msg, lg_c, fs_c, sl_c, lb_c) = (
        toasts.clone(),
        msg.to_string(),
        list_group.clone(),
        files_state.clone(),
        size_label.clone(),
        level_bar.clone(),
    );

    add_btn.connect_clicked(move |button| {
        let dialog = FileDialog::builder().title(&toast_msg).modal(true).build();
        let root = button.root().and_downcast::<gtk::Window>();
        let (t_in, lg_in, fs_in, sl_in, lb_in) =
            (t.clone(), lg_c.clone(), fs_c.clone(), sl_c.clone(), lb_c.clone());

        dialog.open_multiple(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            if let Ok(files) = res {
                let mut added = 0;
                for i in 0..files.n_items() {
                    if let Some(file) = files.item(i).and_downcast::<gtk::gio::File>() {
                        if let Some(path) = file.path() {
                            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                            let mb = bytes as f64 / (1024.0 * 1024.0);

                            let row = ActionRow::builder()
                                .title(&name)
                                .subtitle(&format!("{:.1} MB", mb))
                                .build();
                            lg_in.add(&row);
                            fs_in.borrow_mut().push(path);
                            added += 1;
                        }
                    }
                }
                if added > 0 {
                    let total_mb: f64 = fs_in
                        .borrow()
                        .iter()
                        .map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0) as f64 / (1024.0 * 1024.0))
                        .sum();
                    lg_in.set_visible(true);
                    sl_in.set_text(&format!("Belegt: {:.1} MB / 700 MB (CD) bzw. 4.7 GB (DVD)", total_mb));
                    lb_in.set_value(total_mb.min(700.0));
                    t_in.add_toast(Toast::new(&format!("{} Datei(en) hinzugefügt", added)));
                }
            }
        });
    });

    // Erst beim Klick auf "Projekt jetzt brennen" prüfen, ob ein Laufwerk angeschlossen ist!
    let (t_burn, d_burn, fs_burn, p_burn) =
        (toasts.clone(), drive.clone(), files_state.clone(), progress.clone());
    burn_btn.connect_clicked(move |button| {
        if !check_drive_or_warn(button, &d_burn) {
            return;
        }
        if let Some(drv) = d_burn.borrow().clone() {
            let mut args = vec![
                "-dev".into(),
                drv.device,
                "-joliet".into(), "on".into(),
                "-rockridge".into(), "on".into(),
                "-map".into(),
            ];
            // Alle ausgewählten Dateien direkt auf die Disc mappen
            for p in fs_burn.borrow().iter() {
                if let Some(fname) = p.file_name() {
                    args.push(p.to_string_lossy().to_string());
                    args.push(format!("/{}", fname.to_string_lossy()));
                }
            }
            args.extend(["-commit".into(), "-eject".into(), "all".into()]);
            run_xorriso(args, p_burn.clone(), button.clone(), t_burn.clone(), "Disc erfolgreich gebrannt!");
        }
    });

    page.add(&header_group);
    page.add(&list_group);
    page.upcast()
}
pub fn device_page(
    toasts: &ToastOverlay,
    drive: &DriveState,
    title: &str,
    desc: &str,
    options_title: Option<&str>,
    options: &[&str],
    btn_label: &str,
    destructive: bool,
    toast_msg: &str,
) -> gtk::Widget {
    let page = PreferencesPage::new();
    let group = PreferencesGroup::builder().title(title).description(desc).build();
    group.add(&ActionRow::builder().title("Laufwerk").subtitle(&drive_subtitle(drive)).build());

    let dropdown = if let Some(opt_title) = options_title {
        let list = StringList::new(options);
        let dd = DropDown::builder().model(&list).valign(gtk::Align::Center).build();
        let row = ActionRow::builder().title(opt_title).build();
        row.add_suffix(&dd);
        group.add(&row);
        Some(dd)
    } else {
        None
    };

    let progress = ProgressBar::builder().visible(false).margin_top(14).build();
    let style = if destructive { "destructive-action" } else { "suggested-action" };
    let btn = Button::builder()
        .label(btn_label)
        .halign(gtk::Align::Center)
        .margin_top(18)
        .css_classes([style, "pill"])
        .build();

    let (t, d, page_title, p_clone) = (toasts.clone(), drive.clone(), title.to_string(), progress.clone());
    let _ = toast_msg;

    btn.connect_clicked(move |button| {
        if !check_drive_or_warn(button, &d) {
            return;
        }
        let Some(drv) = d.borrow().clone() else { return };

        if destructive {
            let mode = if dropdown.as_ref().map_or(0, |dd| dd.selected()) == 1 { "all" } else { "fast" };
            let args = vec![
                "-dev".into(), drv.device,
                "-blank".into(), mode.into(),
                "-eject".into(), "all".into(),
            ];
            run_xorriso(args, p_clone.clone(), button.clone(), t.clone(), "Disc erfolgreich gelöscht!");
        } else if page_title.contains("rippen") {
            let fmt_idx = dropdown.as_ref().map_or(0, |dd| dd.selected());
            crate::ripper::start_cd_rip(drv.device, fmt_idx, p_clone.clone(), button.clone(), t.clone());
        } else {
            copy_disc_1to1(drv.device, p_clone.clone(), button.clone(), t.clone());
        }
    });

    let action_group = PreferencesGroup::new();
    action_group.add(&btn);
    action_group.add(&progress);
    page.add(&group);
    page.add(&action_group);
    page.upcast()
}
