use crate::burner::run_xorriso_opts;
use crate::burner::{copy_disc_1to1, run_xorriso};
use crate::drive::{detect_optical_drive, drive_subtitle, DriveState};
use crate::state::{FileItem, ProjectState, SortCriteria};
use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use adw::{ActionRow, AlertDialog, PreferencesGroup, PreferencesPage, Toast, ToastOverlay};
use gtk::{Box, Button, DropDown, FileDialog, Orientation, ProgressBar, StringList};


pub fn check_drive_or_warn(btn: &Button, drive: &DriveState) -> bool {
    *drive.borrow_mut() = detect_optical_drive();
    if drive.borrow().is_none() {
        let dialog = AlertDialog::builder()
            .heading("No drive found")
            .body("Please connect a CD, DVD, or Blu-ray drive to continue.")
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
    shared_tracks: Option<Rc<RefCell<Vec<String>>>>,
    icon: &str,
    title: &str,
    desc: &str,
    _btn_label: &str,
    msg: &str,
    with_file_dialog: bool,
) -> gtk::Widget {
    let is_audio_cd = title.contains("Audio");
    let is_video_disc = title.contains("Video");
    let progress = ProgressBar::builder().visible(false).opacity(0.0).can_target(false).build();
    let add_btn = Button::builder()
        .label("Add Files")
        .halign(gtk::Align::Center)
        .css_classes(["suggested-action", "pill"])
        .build();

    // "Abbild burn": Mit file-Vorschau, Geschwindigkeitswahl & Brenn-Status
    if with_file_dialog {
        let page = PreferencesPage::new();

        let header_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(16)
            .margin_top(6)
            .margin_bottom(14)
            .build();
        let png_path = match icon {
            "folder-open-symbolic" => "data/Icons/data-project.png",
            "audio-x-generic-symbolic" => "data/Icons/audio-cd.png",
            "camera-video-symbolic" => "data/Icons/video-dvd.png",
            "media-optical-symbolic" => "data/Icons/iso-burn.png",
            _ => "",
        };
        let hero_img = if !png_path.is_empty() {
            if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(png_path, 72, 72, true) {
                let tex = gtk::gdk::Texture::for_pixbuf(&pb);
                let img = gtk::Image::from_paintable(Some(&tex));
                img.set_pixel_size(72);
                img
            } else {
                gtk::Image::builder().icon_name(icon).pixel_size(52).css_classes(["hero-icon"]).build()
            }
        } else {
            gtk::Image::builder().icon_name(icon).pixel_size(52).css_classes(["hero-icon"]).build()
        };
        header_box.set_halign(gtk::Align::Center);
        header_box.append(&hero_img);
        let hero_group = PreferencesGroup::new();
        hero_group.add(&header_box);
        page.add(&hero_group);

        let select_group = PreferencesGroup::builder()
            .title("Einstellungen &amp; Medium")
            .build();

        let selected_path: Rc<RefCell<Option<std::path::PathBuf>>> = Rc::new(RefCell::new(None));

        let file_row = ActionRow::builder()
            .title("Selected Image")
            .subtitle("No ISO, CUE, or TOC file selected yet")
            .build();
        add_btn.set_valign(gtk::Align::Center);
        add_btn.set_label("Select File…");
        file_row.add_suffix(&add_btn);
        select_group.add(&file_row);

        let drive_row = ActionRow::builder()
            .title("Target Drive")
            .subtitle(&drive_subtitle(drive))
            .build();
        select_group.add(&drive_row);

        let speed_list = StringList::new(&["Automatic (Maximum)", "8x (Recommended)", "4x (Gentle)"]);
        let speed_dd = DropDown::builder().model(&speed_list).valign(gtk::Align::Center).build();
        let speed_row = ActionRow::builder()
            .title("Burn Speed")
            .subtitle("Lower speeds improve readability")
            .build();
        speed_row.add_suffix(&speed_dd);
        select_group.add(&speed_row);

        let eject_sw = adw::SwitchRow::builder()
            .title("Eject disc after burning")
            .active(true)
            .build();
        select_group.add(&eject_sw);

        let sim_sw = adw::SwitchRow::builder()
            .title("Burn Simulation (Test Mode)")
            .subtitle("Tests the burn process without a drive or with the laser turned off")
            .active(false)
            .build();

        let verify_sw = adw::SwitchRow::builder()
            .title("Verify written data after burning")
            .subtitle("Reads back written sectors to verify data integrity")
            .active(false)
            .build();
        select_group.add(&verify_sw);

        {
            let v_sw = verify_sw.clone();
            sim_sw.connect_active_notify(move |s| {
                if s.is_active() {
                    v_sw.set_active(false);
                    v_sw.set_sensitive(false);
                } else {
                    v_sw.set_sensitive(true);
                }
            });
        }

        let burn_img_btn = Button::builder()
            .label("Burn Image Now")
            .halign(gtk::Align::Center)
            .margin_top(16)
            .sensitive(false)
            .css_classes(["suggested-action", "pill"])
            .build();

        let (sp_sel, fr_sel, bb_sel, dr_sel, d_sel, t_sel) = (
            selected_path.clone(),
            file_row.clone(),
            burn_img_btn.clone(),
            drive_row.clone(),
            drive.clone(),
            toasts.clone(),
        );
        add_btn.connect_clicked(move |button| {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("Disc-Abbilder (ISO, CUE, TOC, BIN, IMG)"));
            for pat in ["*.iso", "*.ISO", "*.cue", "*.CUE", "*.toc", "*.TOC", "*.bin", "*.BIN", "*.img", "*.IMG"] {
                filter.add_pattern(pat);
            }
            let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);

            let dialog = FileDialog::builder()
                .title("Disc-Choose Image")
                .filters(&filters)
                .default_filter(&filter)
                .modal(true)
                .build();
            let root = button.root().and_downcast::<gtk::Window>();
            let root_err = root.clone();
            let (sp_in, fr_in, bb_in, dr_in, d_in, _t_in) = (
                sp_sel.clone(), fr_sel.clone(), bb_sel.clone(), dr_sel.clone(), d_sel.clone(), t_sel.clone(),
            );
            dialog.open(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                        if !["iso", "cue", "toc", "bin", "img"].contains(&ext.as_str()) {
                            let err = AlertDialog::builder()
                                .heading("Ungültiges fileformat")
                                .body("Bitte wähle ein gültiges Disc-Abbild (.iso, .cue, .toc, .bin oder .img).")
                                .build();
                            err.add_response("close", "Close");
                            err.present(root_err.as_ref());
                            return;
                        }
                        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                        let size_mb = std::fs::metadata(&path).map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);
                        let medium = if size_mb > 700.0 { "DVD / Blu-ray erforderlich" } else { "Passt auf CD-R (700 MB)" };
                        fr_in.set_title(&name);
                        fr_in.set_subtitle(&format!("{:.1} MB — {}", size_mb, medium));
                        *d_in.borrow_mut() = detect_optical_drive();
                        dr_in.set_subtitle(&drive_subtitle(&d_in));
                        *sp_in.borrow_mut() = Some(path);
                        bb_in.set_sensitive(true);
                    }
                }
            });
        });

        let (sp_b, d_b, p_b, t_b) = (selected_path.clone(), drive.clone(), progress.clone(), toasts.clone());
        burn_img_btn.connect_clicked(move |button| {
            let is_sim = sim_sw.is_active();
            if !is_sim && !check_drive_or_warn(button, &d_b) {
                return;
            }
            let Some(path) = sp_b.borrow().clone() else {
                return;
            };
            let device = d_b.borrow().as_ref().map(|d| d.device.clone()).unwrap_or_else(|| "virtual".into());
            let do_verify = !is_sim && verify_sw.is_active();
            let do_eject = eject_sw.is_active();

            let mut args = vec![
                "-as".into(), "cdrecord".into(), "-v".into(),
                format!("dev={}", device),
            ];
            if is_sim {
                args.push("-dummy".into());
            }
            match speed_dd.selected() {
                1 => args.push("speed=8".into()),
                2 => args.push("speed=4".into()),
                _ => {}
            }
            if do_eject && !do_verify {
                args.push("-eject".into());
            }
            args.push(path.to_string_lossy().to_string());

            let verify_dev = if do_verify { Some(device) } else { None };
            let done_txt = if is_sim {
                "Simulation abgeschlossen (kein Rohling beschrieben)!"
            } else if do_verify {
                "Abbild gebrannt & erfolgreich verifiziert!"
            } else {
                "Abbild erfolgreich gebrannt!"
            };
            run_xorriso_opts(args, p_b.clone(), button.clone(), t_b.clone(), done_txt, verify_dev, do_eject);
        });

        let action_grp = PreferencesGroup::new();
        action_grp.add(&burn_img_btn);
        action_grp.add(&progress);
        action_grp.add(&crate::burn_anim::create_burn_animation(&progress));

        page.add(&select_group);
        page.add(&action_grp);
        return page.upcast();
    }

    // Für Daten-, Audio- und Video-Projekte: Sichtbare fileliste + Speicherplatz-Balken + Brenn-Button
    let page = PreferencesPage::new();


    let add_file_content = adw::ButtonContent::builder()
        .label("Add Files")
        .icon_name("document-new-symbolic")
        .build();
    add_btn.set_child(Some(&add_file_content));
    add_btn.set_halign(gtk::Align::Fill);
    add_btn.set_hexpand(true);

    let fld_content = adw::ButtonContent::builder()
        .label("Add Folder")
        .icon_name("folder-new-symbolic")
        .build();
    let add_folder_btn = Button::builder()
        .child(&fld_content)
        .hexpand(true)
        .halign(gtk::Align::Fill)
        .css_classes(["pill"])
        .visible(title == "Data Project")
        .build();

    let add_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(12)
        .homogeneous(true)
        .margin_top(12)
        .build();
    add_row.append(&add_btn);
    add_row.append(&add_folder_btn);

    let vol_entry = adw::EntryRow::builder()
        .title("Disc Label (Volume ID)")
        .text("New Disc")
        .visible(title == "Data Project")
        .build();

    let header_group = PreferencesGroup::builder().title(title).description(desc).build();
    header_group.add(&add_row);
    if title == "Data Project" {
        header_group.add(&vol_entry);
    }

    let list_group = PreferencesGroup::builder()
        .title("Disc Capacity &amp; Files")
        .visible(true)
        .build();

    let size_label = gtk::Label::builder()
        .label(if is_video_disc { "Used: 0.00 GB / 4.7 GB" } else if is_audio_cd { "Used: 0 min / 80 min" } else { "Used: 0.0 MB / 700 MB (CD)" })
        .halign(gtk::Align::Start)
        .margin_top(12)
        .build();
    let level_bar = gtk::LevelBar::builder()
        .min_value(0.0)
        .max_value(700.0)
        .value(0.0)
        .margin_top(6)
        .build();
    level_bar.remove_offset_value(Some(gtk::LEVEL_BAR_OFFSET_LOW));
    level_bar.remove_offset_value(Some(gtk::LEVEL_BAR_OFFSET_HIGH));
    level_bar.remove_offset_value(Some(gtk::LEVEL_BAR_OFFSET_FULL));
    let lb_css = gtk::CssProvider::new();
    lb_css.load_from_string(
        "levelbar block.filled, levelbar block.low, levelbar block.high, levelbar block.full { background-image: linear-gradient(90deg, #0ea5e9, #38bdf8); background-color: #38bdf8; border-color: #38bdf8; border-radius: 99px; } levelbar block.empty { background-color: rgba(255,255,255,0.08); border-color: transparent; border-radius: 99px; }"
    );
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&display, &lb_css, gtk::STYLE_PROVIDER_PRIORITY_USER);
    }
    level_bar.set_max_value(4700.0);
    level_bar.add_offset_value("low", 630.0);
    level_bar.add_offset_value("high", 700.0);
    level_bar.add_offset_value("full", 4700.0);

    let burn_btn = Button::builder()
        .label("Burn")
        .sensitive(false)
        .hexpand(true)
        .halign(gtk::Align::Fill)
        .css_classes(["suggested-action", "pill"])
        .build();

    let sort_bar = Box::new(Orientation::Horizontal, 6);
    let sort_options = StringList::new(&[
        "Sort",
        "Name (A–Z)",
        "Name (Z–A)",
        "Size (Small → Large)",
        "Size (Large → Small)",
    ]);
    let sort_dropdown = DropDown::builder()
        .model(&sort_options)
        .selected(0)
        .tooltip_text("Choose sort order")
        .build();
    // Festes "Sort"-Label im Button anzeigen statt den gewählten Eintrag
    if let Some(btn) = sort_dropdown.first_child().and_downcast::<gtk::ToggleButton>() {
        let hbox = Box::new(Orientation::Horizontal, 6);
        hbox.append(&gtk::Label::new(Some("Sort")));
        hbox.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
        btn.set_child(Some(&hbox));
    }

    let make_svg_btn = |svg: &'static str, tip: &str| -> Button {
        let bytes = gtk::glib::Bytes::from_static(svg.as_bytes());
        let tex = gtk::gdk::Texture::from_bytes(&bytes).expect("SVG konnte nicht geladen werden");
        let img = gtk::Image::builder().paintable(&tex).pixel_size(20).build();
        Button::builder()
            .child(&img)
            .tooltip_text(tip)
            .css_classes(["flat"])
            .build()
    };

    let svg_import = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 16 16" fill="none" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M10 2H4.5A1.5 1.5 0 0 0 3 3.5v9A1.5 1.5 0 0 0 4.5 14h7a1.5 1.5 0 0 0 1.5-1.5V5L10 2z"/><path d="M8 6.5v5"/><path d="M5.8 9.3L8 11.5l2.2-2.2"/></svg>"##;
    let svg_export = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 16 16" fill="none" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M10 2H4.5A1.5 1.5 0 0 0 3 3.5v9A1.5 1.5 0 0 0 4.5 14h7a1.5 1.5 0 0 0 1.5-1.5V5L10 2z"/><path d="M8 11.5v-5"/><path d="M5.8 8.7L8 6.5l2.2 2.2"/></svg>"##;
    let svg_clear  = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3 4.5h10"/><path d="M6 4.5V3a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1v1.5"/><path d="M4.5 4.5l.6 8.5a1 1 0 0 0 1 .9h3.8a1 1 0 0 0 1-.9l.6-8.5"/></svg>"##;
    let svg_m3u    = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 4.5h7"/><path d="M2.5 8h7"/><path d="M2.5 11.5h4.5"/><path d="M12 11.5V5.5l2 1"/><circle cx="10.8" cy="11.5" r="1.2"/></svg>"##;

    let btn_clear_all  = make_svg_btn(svg_clear,  "Remove all files");
    let btn_save_pl    = make_svg_btn(svg_export, "Save / export project");
    let btn_load_pl    = make_svg_btn(svg_import, "Load / import project");
    let btn_export_m3u = make_svg_btn(svg_m3u,    "Export M3U playlist");

    sort_bar.append(&sort_dropdown);
    sort_bar.append(&btn_load_pl);
    sort_bar.append(&btn_save_pl);
    btn_export_m3u.set_visible(is_audio_cd);
    sort_bar.append(&btn_export_m3u);
    sort_bar.append(&btn_clear_all);
    list_group.set_header_suffix(Some(&sort_bar));


    let iso_btn = Button::builder()
        .label("Save ISO")
        .sensitive(false)
        .hexpand(true)
        .halign(gtk::Align::Fill)
        .tooltip_text("Projekt ISO-Abbilddatei auf der Festplatte sichern")
        .css_classes(["pill"])
        .visible(title == "Data Project")
        .build();

    let action_row_box = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(12)
        .halign(gtk::Align::End)
        .margin_top(14)
        .build();
    burn_btn.set_margin_top(0);
    action_row_box.append(&burn_btn);
    action_row_box.append(&iso_btn);
    list_group.add(&progress);
    list_group.add(&crate::burn_anim::create_burn_animation(&progress));

    let files_state = Rc::new(RefCell::new(ProjectState {
        files: Vec::new(),
        playing_process: None,
        playing_path: None,
        sort_by: SortCriteria::Manual,
        ascending: true,
    }));

    let rendered_rows: Rc<RefCell<Vec<ActionRow>>> = Rc::new(RefCell::new(Vec::new()));
    let refresh_holder: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));

    let selected_audio_fmt = Rc::new(std::cell::Cell::new(0u32));
    let fmt_sel_for_list = selected_audio_fmt.clone();
    let selected_video_fmt = Rc::new(std::cell::Cell::new(0u32));
    let vid_sel_for_list = selected_video_fmt.clone();
    let selected_tv_std = Rc::new(std::cell::Cell::new(0u32));
    let selected_sub_mode = Rc::new(std::cell::Cell::new(0u32));
    let burn_btn_for_list = burn_btn.clone();
    let refresh_ui: Rc<dyn Fn()> = {
        let fs = files_state.clone();
        let rows_ref = rendered_rows.clone();
        let lg = list_group.clone();
        let sl = size_label.clone();
        let lb = level_bar.clone();
        let rh = refresh_holder.clone();
        let bb = burn_btn.clone();
        let st_tracks = shared_tracks.clone();

        Rc::new(move || {
            for old_row in rows_ref.borrow_mut().drain(..) {
                lg.remove(&old_row);
            }
            let file_count = fs.borrow().files.len();
            if file_count > 0 {
                let unit = if file_count == 1 { "file" } else { "files" };
                if is_audio_cd {
                    let mb = fs.borrow().total_size_bytes() as f64 / 1_048_576.0;
                    let mins = (mb / 1.45).round() as u64;
                    let dur = if mins >= 60 {
                        format!("~{}h {:02}m", mins / 60, mins % 60)
                    } else {
                        format!("~{} min", mins)
                    };
                    lg.set_title(&format!("{} {}  •  {}", file_count, unit, dur));
                } else {
                    lg.set_title(&format!("{} {}", file_count, unit));
                }
            } else {
                lg.set_title("Disc Capacity &amp; Files");
            }

            let (files_snapshot, playing_path_snap, total_bytes_snap) = {
                let state = fs.borrow();
                (state.files.clone(), state.playing_path.clone(), state.total_size_bytes())
            };

            for (idx, item) in files_snapshot.iter().enumerate() {
                let row = ActionRow::builder()
                    .title(&format!("{}. {}", idx + 1, item.name))
                    .subtitle(&format!("{:.1} MB", item.size_bytes as f64 / 1_048_576.0))
                    .build();

                // Griff-Symbol links als visueller Hinweis zum Ziehen
                let drag_icon = gtk::Image::builder()
                    .icon_name("list-drag-handle-symbolic")
                    .opacity(0.6)
                    .build();
                row.add_prefix(&drag_icon);

                // DragSource: Zeile packen
                let drag_source = gtk::DragSource::builder()
                    .actions(gtk::gdk::DragAction::MOVE)
                    .build();
                let from_idx = idx as u32;
                drag_source.connect_prepare(move |_, _, _| {
                    Some(gtk::gdk::ContentProvider::for_value(&from_idx.to_value()))
                });
                row.add_controller(drag_source);

                // DropTarget: Zeile an dieser Position ablegen
                let drop_target = gtk::DropTarget::new(u32::static_type(), gtk::gdk::DragAction::MOVE);
                let (fs_drop, rh_drop) = (fs.clone(), rh.clone());
                let to_idx = idx;
                drop_target.connect_drop(move |_, value, _, _| {
                    if let Ok(from) = value.get::<u32>() {
                        { fs_drop.borrow_mut().move_item(from as usize, to_idx); }
                        if let Some(ref f) = *rh_drop.borrow() {
                            f();
                        }
                        return true;
                    }
                    false
                });
                row.add_controller(drop_target);

                // Lösch-Button rechts
                let del_btn = Button::builder()
                    .icon_name("user-trash-symbolic")
                    .valign(gtk::Align::Center)
                    .tooltip_text("Remove")
                    .css_classes(["flat"])
                    .build();
                let (fs_del, rh_del) = (fs.clone(), rh.clone());
                let path_to_remove = item.path.clone();
                del_btn.connect_clicked(move |_| {
                    if let Ok(mut st) = fs_del.try_borrow_mut() { st.files.retain(|f| f.path != path_to_remove); }
                    if let Some(ref f) = *rh_del.borrow() { f(); }
                });

                // Play / Stop Button für Audio-files
                let ext = item.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                if is_audio_cd || ["mp3", "flac", "ogg", "wav", "m4a", "aac", "wma", "opus"].contains(&ext.as_str()) {
                    let is_playing = playing_path_snap.as_ref() == Some(&item.path);
                    let play_btn = Button::builder()
                        .icon_name(if is_playing { "media-playback-stop-symbolic" } else { "media-playback-start-symbolic" })
                        .valign(gtk::Align::Center)
                        .tooltip_text(if is_playing { "Wiedergabe stoppen" } else { "Titel anhören" })
                        .css_classes(["flat"])
                        .build();
                    let (fs_play, rh_play) = (fs.clone(), rh.clone());
                    let path_to_play = item.path.clone();
                    play_btn.connect_clicked(move |_| {
                        if let Ok(mut st) = fs_play.try_borrow_mut() { st.toggle_play(&path_to_play); }
                        if let Some(ref f) = *rh_play.borrow() { f(); }
                    });
                    row.add_suffix(&play_btn);
                }

                row.set_activatable(true);
                row.set_tooltip_text(Some("Click to rename track"));
                let (fs_ren, rh_ren) = (fs.clone(), rh.clone());
                let cur_name = item.name.clone();
                row.connect_activated(move |r_widget| {
                    let stem_only = std::path::Path::new(&cur_name)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&cur_name)
                        .to_string();
                    let orig_ext = std::path::Path::new(&cur_name)
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.to_string());

                    let entry = gtk::Entry::builder()
                        .text(&stem_only)
                        .hexpand(true)
                        .activates_default(true)
                        .build();
                    let dlg = adw::AlertDialog::builder()
                        .heading("Rename Track")
                        .body("Enter the new title (press Enter to save):")
                        .extra_child(&entry)
                        .default_response("save")
                        .close_response("cancel")
                        .build();
                    dlg.add_response("cancel", "Cancel");
                    dlg.add_response("save", "Save");
                    dlg.set_response_appearance("save", adw::ResponseAppearance::Suggested);

                    let (fs_in, rh_in) = (fs_ren.clone(), rh_ren.clone());
                    dlg.choose(r_widget, gtk::gio::Cancellable::NONE, move |resp| {
                        if resp == "save" {
                            let raw = entry.text().trim().to_string();
                            if !raw.is_empty() {
                                let final_name = if let Some(ref ext) = orig_ext {
                                    if raw.to_lowercase().ends_with(&format!(".{}", ext.to_lowercase())) {
                                        raw
                                    } else {
                                        format!("{}.{}", raw, ext)
                                    }
                                } else {
                                    raw
                                };
                                if let Ok(mut st) = fs_in.try_borrow_mut() {
                                    if let Some(f) = st.files.get_mut(idx) {
                                        f.name = final_name;
                                    }
                                }
                                if let Some(ref f) = *rh_in.borrow() {
                                    f();
                                }
                            }
                        }
                    });
                });

                row.add_suffix(&del_btn);
                lg.add(&row);
                rows_ref.borrow_mut().push(row);
            }

            let total_mb = total_bytes_snap as f64 / 1_048_576.0;
            let fmt_idx = fmt_sel_for_list.get();
            let vid_idx = vid_sel_for_list.get();
            let is_over = if is_audio_cd {
                let est_mins = (total_mb / 1.45).round();
                match fmt_idx {
                    0 => est_mins > 80.0,
                    1 => (est_mins * 1.92) > 700.0,
                    2 | 3 => (est_mins * 0.96) > 700.0,
                    4 => (est_mins * 1.92) > 4700.0,
                    _ => (est_mins * 0.96) > 4700.0,
                }
            } else if is_video_disc {
                match vid_idx {
                    0 => total_mb > 4700.0,
                    1 => total_mb > 8500.0,
                    _ => total_mb > 700.0,
                }
            } else {
                total_mb > 25000.0
            };
            if is_video_disc {
                let (max_mb, lbl_txt) = match vid_idx {
                    0 => (4700.0, format!("Used: {:.2} GB / 4.7 GB", total_mb / 1024.0)),
                    1 => (8500.0, format!("Used: {:.2} GB / 8.5 GB", total_mb / 1024.0)),
                    _ => (700.0, format!("Used: {:.1} MB / 700 MB", total_mb)),
                };
                lb.set_min_value(0.0);
                lb.set_max_value(1.0);
                lb.set_value((total_mb / max_mb).min(1.0));
                sl.remove_css_class("warning");
                if is_over {
                    lb.add_css_class("error");
                    sl.add_css_class("error");
                } else {
                    lb.remove_css_class("error");
                    sl.remove_css_class("error");
                }
                sl.set_text(&lbl_txt);
            } else if is_audio_cd {
                let est_mins = (total_mb / 1.45).round();
                let (dyn_frac, status_txt) = match fmt_idx {
                    0 => ((est_mins / 80.0).min(1.0), format!("Used: {:.0} min / 80 min", est_mins)),
                    1 => {
                        let est_mb = est_mins * 1.92;
                        ((est_mb / 700.0).min(1.0), format!("Used: {:.1} MB / 700 MB", est_mb))
                    }
                    2 | 3 => {
                        let est_mb = est_mins * 0.96;
                        ((est_mb / 700.0).min(1.0), format!("Used: {:.1} MB / 700 MB", est_mb))
                    }
                    4 => {
                        let est_mb = est_mins * 1.92;
                        ((est_mb / 4700.0).min(1.0), format!("Used: {:.2} GB / 4.7 GB", est_mb / 1024.0))
                    }
                    _ => {
                        let est_mb = est_mins * 0.96;
                        ((est_mb / 4700.0).min(1.0), format!("Used: {:.2} GB / 4.7 GB", est_mb / 1024.0))
                    }
                };
                lb.set_min_value(0.0);
                lb.set_max_value(1.0);
                lb.set_value(dyn_frac);
                sl.remove_css_class("warning");
                if is_over {
                    lb.add_css_class("error");
                    sl.add_css_class("error");
                } else {
                    lb.remove_css_class("error");
                    sl.remove_css_class("error");
                }
                sl.set_text(&status_txt);
            } else if total_mb <= 630.0 {
                lb.set_max_value(700.0);
                lb.set_value(total_mb);
                sl.remove_css_class("warning");
                sl.remove_css_class("error");
                let (dyn_frac, status_txt) = if is_audio_cd {
                    let est_mins = (total_mb / 1.45).round();
                    match fmt_idx {
                        0 => ((est_mins / 80.0).min(1.0), format!("Used: {:.0} min / 80 min", est_mins)),
                        1 => {
                            let est_mb = est_mins * 1.92;
                            ((est_mb / 700.0).min(1.0), format!("Used: {:.1} MB / 700 MB", est_mb))
                        }
                        _ => {
                            let est_mb = est_mins * 0.96;
                            ((est_mb / 700.0).min(1.0), format!("Used: {:.1} MB / 700 MB", est_mb))
                        }
                    }
                } else {
                    ((total_mb / 700.0).min(1.0), format!("Used: {:.1} MB / 700 MB (CD-R)", total_mb))
                };
                lb.set_min_value(0.0);
                lb.set_max_value(1.0);
                lb.set_value(dyn_frac);
                burn_btn_for_list.set_sensitive(!is_over && file_count > 0);
                if is_over {
                    lb.add_css_class("error");
                    sl.add_css_class("error");
                    burn_btn_for_list.set_tooltip_text(Some("Disc capacity exceeded — remove files or switch to MP3/WMA CD"));
                } else {
                    lb.remove_css_class("error");
                    sl.remove_css_class("error");
                    burn_btn_for_list.set_tooltip_text(None);
                }
                sl.set_text(&status_txt);
            } else if total_mb <= 700.0 {
                lb.set_max_value(700.0);
                sl.remove_css_class("error");
                sl.add_css_class("warning");
                sl.set_text(&format!("Fast voll: {:.1} MB / 700 MB (CD-R)", total_mb));
            } else if st_tracks.is_some() {
                // Audio CD ist immer auf 700 MB (80 Min.) begrenzt
                lb.set_max_value(700.0);
                lb.set_value(700.0);
                sl.remove_css_class("warning");
                sl.add_css_class("error");
                sl.set_text(&format!(
                    "{:.1} MB — Exceeds Audio CD limit (700 MB / 80 min)!",
                    total_mb
                ));
            } else if total_mb <= 4700.0 {
                lb.set_max_value(4700.0);
                lb.set_value(total_mb);
                sl.remove_css_class("warning");
                sl.remove_css_class("error");
                sl.set_text(&format!("Used: {:.2} GB / 4.7 GB (DVD)", total_mb / 1024.0));
            } else if total_mb <= 8500.0 {
                lb.set_max_value(8500.0);
                lb.set_value(total_mb);
                sl.remove_css_class("warning");
                sl.remove_css_class("error");
                sl.set_text(&format!("Used: {:.2} GB / 8.5 GB (DVD-DL)", total_mb / 1024.0));
            } else if total_mb <= 25000.0 {
                lb.set_max_value(25000.0);
                lb.set_value(total_mb);
                sl.remove_css_class("warning");
                sl.remove_css_class("error");
                sl.set_text(&format!("Used: {:.2} GB / 25 GB (Blu-ray)", total_mb / 1024.0));
            } else {
                lb.set_max_value(25000.0);
                lb.set_value(25000.0);
                sl.remove_css_class("warning");
                sl.add_css_class("error");
                sl.set_text(&format!(
                    "{:.2} GB — Exceeds Blu-ray limit (25 GB)!",
                    total_mb / 1024.0
                ));
            }
            burn_btn_for_list.set_sensitive(!is_over && file_count > 0);
            bb.set_sensitive(!is_over && !files_snapshot.is_empty());
            if let Some(ref target) = st_tracks {
                let formatted: Vec<String> = files_snapshot
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        let stem = item.path.file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| item.name.clone());
                        format!("{:02}. {}", i + 1, stem)
                    })
                    .collect();
                *target.borrow_mut() = formatted;
            }
        })
    };

    *refresh_holder.borrow_mut() = Some(refresh_ui.clone());

    let (fs_dd, ref_dd) = (files_state.clone(), refresh_ui.clone());
    sort_dropdown.connect_selected_notify(move |dd| {
        let sel = dd.selected();
        if let Ok(mut st) = fs_dd.try_borrow_mut() {
            match sel {
            0 => st.set_sort(SortCriteria::Manual, true),
            1 => st.set_sort(SortCriteria::Name, true),
            2 => st.set_sort(SortCriteria::Name, false),
            3 => st.set_sort(SortCriteria::Size, true),
            4 => st.set_sort(SortCriteria::Size, false),
            _ => {}
        }
        }
        ref_dd();
    });

    let (fs_clr, ref_clr) = (files_state.clone(), refresh_ui.clone());
    btn_clear_all.connect_clicked(move |_| {
        if let Ok(mut st) = fs_clr.try_borrow_mut() { st.stop_audio(); st.files.clear(); }
        ref_clr();
    });


    // M3U exportieren (für CD / Autoradio mit relativen filenamen)
    let (fs_exp, t_exp) = (files_state.clone(), toasts.clone());
    btn_export_m3u.connect_clicked(move |button| {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("M3U Playlist (*.m3u)"));
        filter.add_pattern("*.m3u");
        filter.add_pattern("*.m3u8");
        let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);

        let dialog = FileDialog::builder()
            .title("Export M3U playlist")
            .initial_name("playlist.m3u")
            .filters(&filters)
            .modal(true)
            .build();
        let root = button.root().and_downcast::<gtk::Window>();
        let (fs_in, t_in) = (fs_exp.clone(), t_exp.clone());
        dialog.save(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(mut path) = file.path() {
                    if path.extension().is_none() {
                        path.set_extension("m3u");
                    }
                    if fs_in.borrow().export_m3u(&path).is_ok() {
                        t_in.add_toast(Toast::new("M3U-Playlist erfolgreich exportiert"));
                    }
                }
            }
        });
    });

    // Playlist speichern (.m3u)
    let (fs_save, t_save) = (files_state.clone(), toasts.clone());
    btn_save_pl.connect_clicked(move |button| {
        let dialog = FileDialog::builder()
            .title("Playlist speichern")
            .initial_name("neso_playlist.m3u")
            .modal(true)
            .build();
        let root = button.root().and_downcast::<gtk::Window>();
        let (fs_in, t_in) = (fs_save.clone(), t_save.clone());
        dialog.save(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(path) = file.path() {
                    if fs_in.borrow().save_m3u(&path).is_ok() {
                        t_in.add_toast(Toast::new("Playlist gespeichert (.m3u)"));
                    }
                }
            }
        });
    });

    // Playlist laden (.m3u)
    let (fs_load, ref_load, t_load) = (files_state.clone(), refresh_ui.clone(), toasts.clone());
    btn_load_pl.connect_clicked(move |button| {
        let dialog = FileDialog::builder()
            .title("Playlist laden (.m3u)")
            .modal(true)
            .build();
        let root = button.root().and_downcast::<gtk::Window>();
        let (fs_in, ref_in, t_in) = (fs_load.clone(), ref_load.clone(), t_load.clone());
        dialog.open(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(path) = file.path() {
                    let load_res = fs_in.borrow_mut().load_m3u(&path);
                    if let Ok(count) = load_res {
                        ref_in();
                        t_in.add_toast(Toast::new(&format!("{} Titel aus Playlist geladen", count)));
                    }
                }
            }
        });
    });

    let (t, toast_msg, fs_c, ref_c) = (
        toasts.clone(),
        msg.to_string(),
        files_state.clone(),
        refresh_ui.clone(),
    );

    add_btn.connect_clicked(move |button| {
        let dialog = FileDialog::builder().title(&toast_msg).modal(true).build();
        let root = button.root().and_downcast::<gtk::Window>();
        let (_t_in, fs_in, ref_in) = (t.clone(), fs_c.clone(), ref_c.clone());

        dialog.open_multiple(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            if let Ok(files) = res {
                let mut new_items = Vec::new();
                for i in 0..files.n_items() {
                    if let Some(file) = files.item(i).and_downcast::<gtk::gio::File>() {
                        if let Some(path) = file.path() {
                            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                            new_items.push(FileItem { name, path, size_bytes });
                        }
                    }
                }
                if !new_items.is_empty() {
                    { fs_in.borrow_mut().add_files(new_items); }
                    ref_in();
                }
            }
        });
    });

    {
        let (t_fld, fs_fld, ref_fld) = (toasts.clone(), files_state.clone(), refresh_ui.clone());
        add_folder_btn.connect_clicked(move |button| {
            let dialog = FileDialog::builder().title("Ordner zum Projekt hinzufügen").modal(true).build();
            let root = button.root().and_downcast::<gtk::Window>();
            let (t_in, fs_in, ref_in) = (t_fld.clone(), fs_fld.clone(), ref_fld.clone());
            dialog.select_folder(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
                if let Ok(folder) = res {
                    if let Some(path) = folder.path() {
                        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                        { fs_in.borrow_mut().add_files(vec![FileItem { name: name.clone(), path, size_bytes: 0 }]); }
                        ref_in();
                        t_in.add_toast(Toast::new(&format!("Ordner '{}' hinzugefügt", name)));
                    }
                }
            });
        });
    }

    let burn_opts_group = PreferencesGroup::builder().title("Burn Options").build();
    let proj_sim_sw = adw::SwitchRow::builder()
        .title("Burn Simulation (Test Mode)")
        .subtitle("Tests the burn process without a drive or with the laser turned off")
        .active(false)
        .build();

    let proj_verify_sw = adw::SwitchRow::builder()
        .title("Verify written data after burning")
        .subtitle("Checks the written disc immediately after burning")
        .active(false)
        .build();
    burn_opts_group.add(&proj_verify_sw);
    let audio_format_row = adw::ComboRow::builder()
        .title("Disc Format & Quality")
        .subtitle("CD (80 min / 700 MB) or MP3 DVD (4.7 GB / 1000+ songs)")
        .model(&gtk::StringList::new(&[
            "Audio CD • 1411 kbps",
            "MP3 CD • 256 kbps",
            "MP3 CD • 128 kbps",
            "WMA CD • 128 kbps",
            "MP3 DVD • 256 kbps",
            "MP3 DVD • 128 kbps",
        ]))
        .visible(is_audio_cd)
        .build();
    burn_opts_group.add(&audio_format_row);
    {
        let r = refresh_ui.clone();
        let sel = selected_audio_fmt.clone();
        audio_format_row.connect_selected_notify(move |row| {
            sel.set(row.selected());
            r();
        });
    }

    let video_format_row = adw::ComboRow::builder()
        .title("Video Disc Format")
        .subtitle("DVD (4.7 / 8.5 GB) or SVCD / VCD (700 MB)")
        .model(&gtk::StringList::new(&[
            "Video DVD • 4.7 GB",
            "Video DVD DL • 8.5 GB",
            "SVCD • 700 MB",
            "VCD • 700 MB",
        ]))
        .visible(is_video_disc)
        .build();
    burn_opts_group.add(&video_format_row);
    {
        let r = refresh_ui.clone();
        let sel = selected_video_fmt.clone();
        video_format_row.connect_selected_notify(move |row| {
            sel.set(row.selected());
            r();
        });
    }

    let tv_std_row = adw::ComboRow::builder()
        .title("TV Standard & Aspect")
        .subtitle("PAL for Europe; NTSC for North America & Japan")
        .model(&gtk::StringList::new(&[
            "PAL • 16:9",
            "PAL • 4:3",
            "NTSC • 16:9",
            "NTSC • 4:3",
        ]))
        .visible(is_video_disc)
        .build();
    burn_opts_group.add(&tv_std_row);
    {
        let sel = selected_tv_std.clone();
        tv_std_row.connect_selected_notify(move |row| {
            sel.set(row.selected());
        });
    }

    let sub_mode_row = adw::ComboRow::builder()
        .title("Subtitles (.srt)")
        .subtitle("Auto-loads matching .srt file next to your video")
        .model(&gtk::StringList::new(&[
            "None",
            "DVD Track",
            "Burn-in",
        ]))
        .visible(is_video_disc)
        .build();
    burn_opts_group.add(&sub_mode_row);
    {
        let sel = selected_sub_mode.clone();
        sub_mode_row.connect_selected_notify(move |row| {
            sel.set(row.selected());
        });
    }

    {
        let v_sw = proj_verify_sw.clone();
        proj_sim_sw.connect_active_notify(move |s| {
            if s.is_active() {
                v_sw.set_active(false);
                v_sw.set_sensitive(false);
            } else {
                v_sw.set_sensitive(true);
            }
        });
    }

    let (t_burn, d_burn, fs_burn, p_burn, vol_burn, sim_p, ver_p, fmt_burn, vid_burn, tv_burn, sub_burn) = (
        toasts.clone(), drive.clone(), files_state.clone(), progress.clone(),
        vol_entry.clone(), proj_sim_sw.clone(), proj_verify_sw.clone(),
        selected_audio_fmt.clone(), selected_video_fmt.clone(), selected_tv_std.clone(), selected_sub_mode.clone(),
    );
    burn_btn.connect_clicked(move |button| {
        if !button.is_sensitive() {
            return;
        }
        if is_audio_cd {
            let total_mb = fs_burn.borrow().total_size_bytes() as f64 / 1_048_576.0;
            let est_mins = (total_mb / 1.45).round();
            let fmt_idx = fmt_burn.get();
            let over_msg = match fmt_idx {
                0 if est_mins > 80.0 => Some(format!(
                    "Your tracks need ~{:.0} min, but an Audio CD holds max. 80 min. Remove tracks or switch to MP3 / WMA CD.",
                    est_mins
                )),
                1 if (est_mins * 1.92) > 700.0 => Some(format!(
                    "Estimated size (~{:.0} MB) exceeds 700 MB for MP3 256 kbps. Switch to 128 kbps or remove tracks.",
                    est_mins * 1.92
                )),
                2 | 3 if (est_mins * 0.96) > 700.0 => Some(format!(
                    "Estimated size (~{:.0} MB) exceeds 700 MB. Please remove some tracks.",
                    est_mins * 0.96
                )),
                _ => None,
            };
            if let Some(msg) = over_msg {
                let dlg = adw::AlertDialog::builder()
                    .heading("Disc capacity exceeded")
                    .body(&msg)
                    .build();
                dlg.add_response("ok", "OK");
                dlg.set_default_response(Some("ok"));
                dlg.present(Some(button));
                return;
            }
        }
        let is_sim = sim_p.is_active();
        if !is_sim && !check_drive_or_warn(button, &d_burn) {
            return;
        }
        let device = d_burn.borrow().as_ref().map(|d| d.device.clone()).unwrap_or_else(|| "virtual".into());
        let do_verify = !is_sim && ver_p.is_active();
        let fmt_choice = if is_audio_cd { fmt_burn.get() } else { 0 };
        let items: Vec<(std::path::PathBuf, String)> = fs_burn
            .borrow()
            .files
            .iter()
            .map(|f| (f.path.clone(), f.name.clone()))
            .collect();

        if items.is_empty() {
            return;
        }

        let mut args = vec![
            "-dev".into(),
            device.clone(),
            "-joliet".into(),
            "on".into(),
            "-rockridge".into(),
            "on".into(),
            "-volid".into(),
            vol_burn.text().to_string(),
        ];
        if is_sim {
            args.extend(["-dummy".into(), "on".into()]);
        }

        // Bei MP3 CD (256/128 kbps) oder WMA CD (128 kbps) vor dem Brennen per GStreamer transkodieren
        if fmt_choice > 0 {
            let tmp_dir = std::env::temp_dir().join("neso_transcode_burn");
            let _ = std::fs::remove_dir_all(&tmp_dir);
            let _ = std::fs::create_dir_all(&tmp_dir);

            let (ext_out, gst_enc) = match fmt_choice {
                1 | 4 => ("mp3", "lamemp3enc target=bitrate bitrate=256 cbr=true"),
                2 | 5 => ("mp3", "lamemp3enc target=bitrate bitrate=128 cbr=true"),
                _ => ("wma", "avenc_wmav2 bitrate=128000 ! asfmux"),
            };

            p_burn.set_visible(true);
            p_burn.set_fraction(0.05);
            p_burn.set_text(Some("Converting tracks…"));

            for (idx, (src_path, orig_name)) in items.iter().enumerate() {
                let stem = std::path::Path::new(orig_name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("track");
                let out_name = format!("{:02}_{}.{}", idx + 1, stem, ext_out);
                let dst_path = tmp_dir.join(&out_name);

                let pipeline = format!(
                    "filesrc location=\"{}\" ! decodebin ! audioconvert ! audioresample ! {} ! filesink location=\"{}\"",
                    src_path.to_string_lossy().replace('"', "\\\""),
                    gst_enc,
                    dst_path.to_string_lossy().replace('"', "\\\"")
                );
                let ok = std::process::Command::new("sh")
                    .args(["-c", &format!("gst-launch-1.0 -q {}", pipeline)])
                    .status()
                    .map(|s| s.success() && dst_path.exists())
                    .unwrap_or(false);

                let final_src = if ok { dst_path } else { src_path.clone() };
                let final_name = if ok { out_name } else { orig_name.clone() };
                args.push("-map".into());
                args.push(final_src.to_string_lossy().to_string());
                args.push(format!("/{}", final_name));
            }
        } else if is_video_disc {
            let vid_choice = vid_burn.get();
            let tv_choice = tv_burn.get();
            let sub_choice = sub_burn.get();
            let is_ntsc = tv_choice >= 2;
            let aspect = if tv_choice % 2 == 0 { "16:9" } else { "4:3" };
            let target_profile = match (vid_choice, is_ntsc) {
                (0 | 1, false) => "pal-dvd",
                (0 | 1, true) => "ntsc-dvd",
                (2, false) => "pal-svcd",
                (2, true) => "ntsc-svcd",
                (_, false) => "pal-vcd",
                (_, true) => "ntsc-vcd",
            };

            let tmp_vid = std::env::temp_dir().join("neso_video_disc");
            let _ = std::fs::remove_dir_all(&tmp_vid);
            let _ = std::fs::create_dir_all(&tmp_vid);

            p_burn.set_visible(true);
            p_burn.set_fraction(0.05);
            p_burn.set_text(Some("Authoring video disc (ffmpeg)…"));

            let mut mpg_files = Vec::new();
            for (idx, (src_path, _)) in items.iter().enumerate() {
                let dst_mpg = tmp_vid.join(format!("title_{:02}.mpg", idx + 1));
                let srt_path = src_path.with_extension("srt");
                let has_srt = sub_choice != 0 && srt_path.exists();

                let mut ff_args: Vec<String> = vec!["-y".into(), "-i".into(), src_path.to_string_lossy().to_string()];
                if has_srt && sub_choice == 1 && (vid_choice == 0 || vid_choice == 1) {
                    ff_args.extend(["-i".into(), srt_path.to_string_lossy().to_string()]);
                }
                ff_args.extend(["-target".into(), target_profile.into(), "-aspect".into(), aspect.into()]);
                if has_srt {
                    if sub_choice == 2 || (vid_choice != 0 && vid_choice != 1) {
                        let esc_srt = srt_path.to_string_lossy().replace(':', "\\:").replace('\'', "\\'");
                        ff_args.extend(["-vf".into(), format!("subtitles='{}'", esc_srt)]);
                    } else {
                        ff_args.extend(["-c:s".into(), "dvd_subtitle".into()]);
                    }
                }
                ff_args.push(dst_mpg.to_string_lossy().to_string());

                let ok = std::process::Command::new("ffmpeg")
                    .args(&ff_args)
                    .status()
                    .map(|s| s.success() && dst_mpg.exists())
                    .unwrap_or(false);
                if ok {
                    mpg_files.push(dst_mpg);
                }
            }

            if (vid_choice == 0 || vid_choice == 1) && !mpg_files.is_empty() {
                let dvd_root = tmp_vid.join("DVD_ROOT");
                let mut xml = String::from("<dvdauthor><vmgm /><titleset><titles><pgc>");
                for mpg in &mpg_files {
                    xml.push_str(&format!("<vob file=\"{}\" />", mpg.to_string_lossy()));
                }
                xml.push_str("</pgc></titles></titleset></dvdauthor>");
                let xml_path = tmp_vid.join("dvd.xml");
                let _ = std::fs::write(&xml_path, xml);

                let authored = std::process::Command::new("dvdauthor")
                    .args(["-o", &dvd_root.to_string_lossy(), "-x", &xml_path.to_string_lossy()])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                let _ = std::process::Command::new("dvdauthor")
                    .args(["-o", &dvd_root.to_string_lossy(), "-T"])
                    .status();

                if authored && dvd_root.join("VIDEO_TS").exists() {
                    args.push("-map".into());
                    args.push(dvd_root.to_string_lossy().to_string());
                    args.push("/".into());
                } else {
                    for mpg in &mpg_files {
                        let fname = mpg.file_name().unwrap().to_string_lossy().to_string();
                        args.push("-map".into());
                        args.push(mpg.to_string_lossy().to_string());
                        args.push(format!("/{}", fname));
                    }
                }
            } else if !mpg_files.is_empty() {
                for mpg in &mpg_files {
                    let fname = mpg.file_name().unwrap().to_string_lossy().to_string();
                    args.push("-map".into());
                    args.push(mpg.to_string_lossy().to_string());
                    args.push(format!("/{}", fname));
                }
            } else {
                for (src_path, orig_name) in &items {
                    args.push("-map".into());
                    args.push(src_path.to_string_lossy().to_string());
                    args.push(format!("/{}", orig_name));
                }
            }
        } else {
            for (src_path, orig_name) in &items {
                args.push("-map".into());
                args.push(src_path.to_string_lossy().to_string());
                args.push(format!("/{}", orig_name));
            }
        }

        if do_verify {
            args.push("-commit".into());
        } else {
            args.extend(["-commit".into(), "-eject".into(), "all".into()]);
        }

        let verify_dev = if do_verify { Some(device) } else { None };
        let done_txt = if is_sim {
            "Simulation completed (no disc written)!"
        } else if do_verify {
            "Disc burned & verified successfully!"
        } else {
            "Disc burned successfully!"
        };
        run_xorriso_opts(args, p_burn.clone(), button.clone(), t_burn.clone(), done_txt, verify_dev, true);
    });

    let (t_iso, fs_iso, p_iso, vol_iso) = (toasts.clone(), files_state.clone(), progress.clone(), vol_entry.clone());
    iso_btn.connect_clicked(move |button| {
        if fs_iso.borrow().files.is_empty() {
            return;
        }
        let dialog = FileDialog::builder()
            .title("Save ISO Image")
            .initial_name("Neso-Projekt.iso")
            .modal(true)
            .build();
        let root = button.root().and_downcast::<gtk::Window>();
        let (t_in, fs_in, p_in, b_in, v_in) = (t_iso.clone(), fs_iso.clone(), p_iso.clone(), button.clone(), vol_iso.clone());
        dialog.save(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(path) = file.path() {
                    let mut args = vec![
                        "-outdev".into(),
                        path.to_string_lossy().to_string(),
                        "-blank".into(),
                        "as_needed".into(),
                        "-joliet".into(),
                        "on".into(),
                        "-rockridge".into(),
                        "on".into(),
                        "-volid".into(),
                        v_in.text().to_string(),
                    ];
                    for item in &fs_in.borrow().files {
                        args.push("-map".into());
                        args.push(item.path.to_string_lossy().to_string());
                        args.push(format!("/{}", item.name));
                    }
                    args.push("-commit".into());
                    run_xorriso(args, p_in.clone(), b_in.clone(), t_in.clone(), "ISO image saved successfully!");
                }
            }
        });
    });

    page.add(&header_group);
    page.add(&burn_opts_group);
    page.add(&list_group);

    let bottom_bar = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(8)
        .margin_start(24)
        .margin_end(24)
        .margin_top(10)
        .margin_bottom(14)
        .build();
    bottom_bar.append(&size_label);
    bottom_bar.append(&level_bar);
    action_row_box.set_margin_top(6);
    bottom_bar.append(&action_row_box);

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.set_content(Some(&page));
    toolbar_view.add_bottom_bar(&bottom_bar);
    toolbar_view.upcast()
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

    let _hero_icon_name = if destructive {
        "media-optical-erase-symbolic"
    } else if title.contains("rippen") {
        "media-optical-cd-audio-symbolic"
    } else {
        "media-optical-symbolic"
    };
    let hero_group = PreferencesGroup::new();
    let _classes: &[&str] = if !destructive && !title.contains("rippen") {
        &["hero-icon"]
    } else {
        &["hero-icon"]
    };
    let png_path = if destructive {
        "data/Icons/CD Earse.png"
    } else if title.contains("rippen") {
        "data/Icons/Rip CD.png"
    } else {
        "data/Icons/Clone disc.png"
    };
    let hero_img = if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(png_path, 72, 72, true) {
        let tex = gtk::gdk::Texture::for_pixbuf(&pb);
        let img = gtk::Image::from_paintable(Some(&tex));
        img.set_pixel_size(72);
        img.set_halign(gtk::Align::Center);
        img
    } else {
        gtk::Image::builder()
            .icon_name(if destructive { "edit-clear-all-symbolic" } else { "media-optical-symbolic" })
            .pixel_size(52)
            .halign(gtk::Align::Center)
            .build()
    };
    hero_group.add(&hero_img);
    page.add(&hero_group);

    let group = PreferencesGroup::builder().title(title).description(desc).build();
    group.add(&ActionRow::builder().title("Drive").subtitle(&drive_subtitle(drive)).build());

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

    let progress = ProgressBar::builder().visible(false).opacity(0.0).build();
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
    action_group.add(&crate::burn_anim::create_burn_animation(&progress));
    page.add(&group);
    page.add(&action_group);
    page.upcast()
}


pub fn iso_create_page(toasts: &ToastOverlay, drive: &DriveState) -> gtk::Widget {
    let page = PreferencesPage::new();

    // Bereich 1: Aus files & Ordnern ein Create ISO
    let files_group = PreferencesGroup::builder()
        .title("ISO aus files &amp; Ordnern erstellen")
        .description("Combine files or entire folders into an ISO-9660/Joliet image.")
        .build();

    let vol_entry = adw::EntryRow::builder()
        .title("Disc Label (Volume ID)")
        .text("New ISO")
        .build();
    files_group.add(&vol_entry);

    let info_row = ActionRow::builder()
        .title("Selected Items")
        .subtitle("No files or folders selected yet")
        .build();
    files_group.add(&info_row);

    let items: Rc<RefCell<Vec<(String, std::path::PathBuf)>>> = Rc::new(RefCell::new(Vec::new()));
    let progress = ProgressBar::builder().visible(false).opacity(0.0).can_target(false).build();

    let btn_add_files = Button::builder().label("Select Files").css_classes(["pill"]).build();
    let btn_add_folder = Button::builder().label("Select Folder").css_classes(["pill"]).build();
    let btn_clear = Button::builder().icon_name("edit-clear-all-symbolic").css_classes(["flat"]).tooltip_text("Liste leeren").build();
    let btn_save_iso = Button::builder()
        .label("Create ISO File")
        .css_classes(["suggested-action", "pill"])
        .sensitive(false)
        .build();

    let btn_box = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .halign(gtk::Align::Center)
        .margin_top(14)
        .build();
    btn_box.append(&btn_add_files);
    btn_box.append(&btn_add_folder);
    btn_box.append(&btn_save_iso);

    {
        let (it, ir, bs, t) = (items.clone(), info_row.clone(), btn_save_iso.clone(), toasts.clone());
        btn_add_files.connect_clicked(move |btn| {
            let dialog = FileDialog::builder().title("files für ISO wählen").modal(true).build();
            let root = btn.root().and_downcast::<gtk::Window>();
            let (it_in, ir_in, bs_in, t_in) = (it.clone(), ir.clone(), bs.clone(), t.clone());
            dialog.open_multiple(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
                if let Ok(files) = res {
                    let mut list = it_in.borrow_mut();
                    for i in 0..files.n_items() {
                        if let Some(f) = files.item(i).and_downcast::<gtk::gio::File>() {
                            if let Some(p) = f.path() {
                                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                                list.push((name, p));
                            }
                        }
                    }
                    ir_in.set_subtitle(&format!("{} Element(e) bereit für ISO", list.len()));
                    bs_in.set_sensitive(!list.is_empty());
                    t_in.add_toast(Toast::new("files zur ISO-Liste hinzugefügt"));
                }
            });
        });
    }

    {
        let (it, ir, bs, t) = (items.clone(), info_row.clone(), btn_save_iso.clone(), toasts.clone());
        btn_add_folder.connect_clicked(move |btn| {
            let dialog = FileDialog::builder().title("Ordner für ISO wählen").modal(true).build();
            let root = btn.root().and_downcast::<gtk::Window>();
            let (it_in, ir_in, bs_in, t_in) = (it.clone(), ir.clone(), bs.clone(), t.clone());
            dialog.select_folder(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
                if let Ok(folder) = res {
                    if let Some(p) = folder.path() {
                        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                        let mut list = it_in.borrow_mut();
                        list.push((name.clone(), p));
                        ir_in.set_subtitle(&format!("{} Element(e) bereit für ISO", list.len()));
                        bs_in.set_sensitive(true);
                        t_in.add_toast(Toast::new(&format!("Ordner '{}' hinzugefügt", name)));
                    }
                }
            });
        });
    }

    {
        let (it, ir, bs) = (items.clone(), info_row.clone(), btn_save_iso.clone());
        btn_clear.connect_clicked(move |_| {
            it.borrow_mut().clear();
            ir.set_subtitle("No files or folders selected yet");
            bs.set_sensitive(false);
        });
    }

    {
        let (it, vol, pr, t) = (items.clone(), vol_entry.clone(), progress.clone(), toasts.clone());
        btn_save_iso.connect_clicked(move |btn| {
            let dialog = FileDialog::builder()
                .title("Save ISO Image")
                .initial_name("Neso-Image.iso")
                .modal(true)
                .build();
            let root = btn.root().and_downcast::<gtk::Window>();
            let (it_in, vol_in, pr_in, t_in, b_in) = (it.clone(), vol.clone(), pr.clone(), t.clone(), btn.clone());
            dialog.save(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(out_path) = file.path() {
                        let mut args = vec![
                            "-outdev".into(),
                            out_path.to_string_lossy().to_string(),
                            "-blank".into(),
                            "as_needed".into(),
                            "-joliet".into(),
                            "on".into(),
                            "-rockridge".into(),
                            "on".into(),
                            "-volid".into(),
                            vol_in.text().to_string(),
                        ];
                        for (name, src) in it_in.borrow().iter() {
                            args.push("-map".into());
                            args.push(src.to_string_lossy().to_string());
                            args.push(format!("/{}", name));
                        }
                        args.push("-commit".into());
                        run_xorriso(args, pr_in.clone(), b_in.clone(), t_in.clone(), "ISO-Abbild erfolgreich erstellt!");
                    }
                }
            });
        });
    }

    files_group.add(&btn_box);
    files_group.add(&progress);
    files_group.add(&crate::burn_anim::create_burn_animation(&progress));
    page.add(&files_group);

    // Bereich 2: Save Inserted Disc as ISO
    let disc_group = PreferencesGroup::builder()
        .title("Save Inserted Disc as ISO")
        .description("Reads an inserted CD, DVD, or Blu-ray into an ISO file.")
        .build();
    disc_group.add(&ActionRow::builder().title("Drive").subtitle(&drive_subtitle(drive)).build());

    let btn_dump_disc = Button::builder()
        .label("Save Disc as ISO")
        .halign(gtk::Align::Center)
        .margin_top(14)
        .css_classes(["suggested-action", "pill"])
        .build();

    let (t_d, d_d, pr_d) = (toasts.clone(), drive.clone(), progress.clone());
    btn_dump_disc.connect_clicked(move |btn| {
        if !check_drive_or_warn(btn, &d_d) { return; }
        let Some(drv) = d_d.borrow().clone() else { return };
        let dialog = FileDialog::builder()
            .title("New als Save ISO")
            .initial_name("New.iso")
            .modal(true)
            .build();
        let root = btn.root().and_downcast::<gtk::Window>();
        let (t_in, pr_in, b_in) = (t_d.clone(), pr_d.clone(), btn.clone());
        dialog.save(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(out_path) = file.path() {
                    let _ = std::fs::remove_file(&out_path);
                    let args = vec![
                        "-indev".into(), drv.device.clone(),
                        "-outdev".into(), out_path.to_string_lossy().to_string(),
                        "-blank".into(), "as_needed".into(),
                        "-joliet".into(), "on".into(),
                        "-rockridge".into(), "on".into(),
                        "-clone".into(), "/*".into(), "/".into(),
                        "-commit".into(),
                    ];
                    run_xorriso(args, pr_in.clone(), b_in.clone(), t_in.clone(), "Disc erfolgreich als ISO gesichert!");
                }
            }
        });
    });

    disc_group.add(&btn_dump_disc);
    page.add(&disc_group);
    page.upcast()
}
