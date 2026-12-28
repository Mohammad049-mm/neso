fn read_audio_tags(path: &std::path::Path) -> (String, String, String, String) {
    let out = std::process::Command::new("ffprobe")
        .args(["-v", "quiet", "-show_entries", "format_tags=title,artist,album,track", "-of", "default=noprint_wrappers=1"])
        .arg(path)
        .output();
    let (mut title, mut artist, mut album, mut track) = (String::new(), String::new(), String::new(), String::new());
    if let Ok(o) = out {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim().to_lowercase().as_str() {
                    "title" => title = v.trim().to_string(),
                    "artist" => artist = v.trim().to_string(),
                    "album" => album = v.trim().to_string(),
                    "track" => track = v.trim().to_string(),
                    _ => {}
                }
            }
        }
    }
    (title, artist, album, track)
}

fn is_audio_ext(ext: &str) -> bool {
    matches!(
        ext.to_lowercase().as_str(),
        "mp3" | "flac" | "wav" | "ogg" | "m4a" | "aac" | "wma" | "opus"
    )
}

fn is_iso_ext(ext: &str) -> bool {
    matches!(
        ext.to_lowercase().as_str(),
        "iso" | "cue" | "toc" | "img" | "bin" | "nrg"
    )
}

fn is_video_ext(ext: &str) -> bool {
    matches!(
        ext.to_lowercase().as_str(),
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "mpg" | "mpeg" | "vob"
    )
}

thread_local! {
    static PENDING_TRANSFER: RefCell<Option<(String, Vec<FileItem>)>> = const { RefCell::new(None) };
}

fn smart_check_added_files(
    anchor: &impl gtk::prelude::IsA<gtk::Widget>,
    current_title: &str,
    items: &[FileItem],
    src_state: &Rc<RefCell<ProjectState>>,
    src_refresh: &Rc<dyn Fn()>,
) {
    if items.is_empty() { return; }
    let mut iso_count = 0;
    let mut audio_count = 0;
    let mut video_count = 0;
    let mut other_count = 0;

    for it in items {
        if it.path.is_dir() {
            other_count += 1;
            continue;
        }
        let ext = it.path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if is_iso_ext(ext) {
            iso_count += 1;
        } else if is_audio_ext(ext) {
            audio_count += 1;
        } else if is_video_ext(ext) {
            video_count += 1;
        } else {
            other_count += 1;
        }
    }

    let is_data_page = current_title == "Data Project";
    let is_audio_page = current_title.contains("Audio");
    let is_video_page = current_title.contains("Video");

    let suggestion: Option<(&str, &str, &str, &str)> = if iso_count > 0 && audio_count == 0 && video_count == 0 && other_count == 0 {
        Some((
            "iso_burn",
            "Disc Image Detected (.iso / .cue)",
            "You added a disc image file. Would you like to switch to 'ISO / CUE / TOC burn' to write it directly to a disc?",
            "Switch to ISO Burn",
        ))
    } else if is_data_page && audio_count > 0 && video_count == 0 && other_count == 0 {
        Some((
            "audio",
            "Audio Files Detected (.mp3 / .flac / .wav)",
            "You added music files. Do you want to create a playable Audio CD / MP3 Disc instead of a plain Data Disc?",
            "Switch to Audio CD",
        ))
    } else if is_data_page && video_count > 0 && audio_count == 0 && other_count == 0 {
        Some((
            "video",
            "Video Files Detected (.mp4 / .mkv / .avi)",
            "You added video files. Would you like to author a playable Video DVD / SVCD for TV & DVD players?",
            "Switch to Video DVD",
        ))
    } else if (is_audio_page || is_video_page) && other_count > 0 && audio_count == 0 && video_count == 0 {
        Some((
            "data",
            "Data Files / Folders Detected",
            "These files are not media tracks. Would you like to switch to 'Data Project' to burn them as data?",
            "Switch to Data Project",
        ))
    } else {
        None
    };

    if let Some((target_stack_name, heading, body, switch_label)) = suggestion {
        if let Some(stack) = anchor.ancestor(gtk::Stack::static_type()).and_downcast::<gtk::Stack>() {
            let dlg = adw::AlertDialog::builder()
                .heading(heading)
                .body(body)
                .default_response("switch")
                .close_response("keep")
                .build();
            dlg.add_response("keep", "Keep Here");
            dlg.add_response("switch", switch_label);
            dlg.set_response_appearance("switch", adw::ResponseAppearance::Suggested);

            let target = target_stack_name.to_string();
            let fs_move = src_state.clone();
            let ref_move = src_refresh.clone();
            dlg.choose(anchor, gtk::gio::Cancellable::NONE, move |resp| {
                if resp == "switch" {
                    let moved_files: Vec<FileItem> = fs_move.borrow_mut().files.drain(..).collect();
                    ref_move();
                    PENDING_TRANSFER.with(|pt| {
                        *pt.borrow_mut() = Some((target.clone(), moved_files));
                    });
                    stack.set_visible_child_name(&target);
                }
            });
        }
    }
}

fn calc_path_size(path: &std::path::Path) -> u64 {
    if path.is_file() { return std::fs::metadata(path).map(|m| m.len()).unwrap_or(0); }
    std::fs::read_dir(path).into_iter().flatten().flatten().map(|e| calc_path_size(&e.path())).sum()
}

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
            .css_classes(["burn-orange", "pill"])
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
        .visible(false)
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
        .css_classes(["burn-orange", "pill"])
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
    let btn_studio_ed = Button::builder().label("Track Editor").icon_name("document-edit-symbolic").tooltip_text("Audio Track & Tag Editor öffnen").visible(is_audio_cd).build();
    sort_bar.append(&btn_studio_ed);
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
        .visible(false)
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
    let selected_media_cap = Rc::new(std::cell::Cell::new(0u32));
    let media_sel_for_list = selected_media_cap.clone();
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
                let row_title = if is_audio_cd {
                    format!("{}. {}", idx + 1, item.name)
                } else {
                    item.name.clone()
                };
                let row_sub = if item.path.is_dir() {
                    format!("Folder • {:.1} MB", item.size_bytes as f64 / 1_048_576.0)
                } else {
                    format!("{:.1} MB", item.size_bytes as f64 / 1_048_576.0)
                };
                let row = ActionRow::builder()
                    .title(&row_title)
                    .subtitle(&row_sub)
                    .activatable(true)
                    .tooltip_text("Klicken zum Bearbeiten")
                    .build();
                if item.path.is_dir() {
                    row.add_prefix(&gtk::Image::from_icon_name("folder-symbolic"));
                }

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

                // Play / Stop Button nur für echte Audio-Dateien
                let ext = item.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                let is_audio_file = is_audio_ext(&ext);
                let is_iso_file = is_iso_ext(&ext);
                if is_audio_file {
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

                let open_editor = {
                    let (fs_ren, rh_ren, cur_name, f_path, f_size) = (
                        fs.clone(),
                        rh.clone(),
                        item.name.clone(),
                        item.path.clone(),
                        format!("{:.2} MB", item.size_bytes as f64 / 1_048_576.0),
                    );
                    move || {
                        let stem_only = std::path::Path::new(&cur_name)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&cur_name)
                            .to_string();
                        let orig_ext = std::path::Path::new(&cur_name)
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.to_string());

                        let dialog_title = if is_audio_file {
                            format!("MP3 / Audio bearbeiten — {}", cur_name)
                        } else if is_iso_file {
                            format!("Disc-Abbild — {}", cur_name)
                        } else {
                            format!("Datei bearbeiten — {}", cur_name)
                        };
                        let win = adw::Window::builder()
                            .title(&dialog_title)
                            .default_width(540)
                            .default_height(if is_audio_file { 620 } else { 340 })
                            .resizable(true)
                            .build();
                        if let Some(app) = gtk::gio::Application::default().and_downcast::<gtk::Application>() {
                            win.set_application(Some(&app));
                        }

                        let hb = adw::HeaderBar::new();
                        let c_btn = Button::with_label("Schließen");
                        let s_btn = Button::with_label("Speichern");
                        s_btn.add_css_class("suggested-action");
                        hb.pack_start(&c_btn);
                        hb.pack_end(&s_btn);
                        let tv = adw::ToolbarView::new();
                        tv.add_top_bar(&hb);

                        let content = Box::builder()
                            .orientation(Orientation::Vertical)
                            .spacing(16)
                            .margin_top(18)
                            .margin_bottom(20)
                            .margin_start(18)
                            .margin_end(18)
                            .build();

                        let g_name = adw::PreferencesGroup::builder()
                            .title("Dateiname auf der Disc")
                            .build();
                        let name_row = adw::EntryRow::builder()
                            .title("Name (ohne Endung)")
                            .text(&stem_only)
                            .build();
                        g_name.add(&name_row);
                        content.append(&g_name);

                        let (t_title, t_artist, t_album, t_track) = if is_audio_file {
                            read_audio_tags(&f_path)
                        } else {
                            (String::new(), String::new(), String::new(), String::new())
                        };

                        let tag_title_row = adw::EntryRow::builder().title("Titel (ID3)").text(&t_title).build();
                        let tag_artist_row = adw::EntryRow::builder().title("Interpret / Künstler").text(&t_artist).build();
                        let tag_album_row = adw::EntryRow::builder().title("Album").text(&t_album).build();
                        let tag_track_row = adw::EntryRow::builder().title("Track-Nummer").text(&t_track).build();

                        let trim_start_row = adw::EntryRow::builder().title("Startzeit schneiden (z. B. 00:15, leer = Anfang)").build();
                        let trim_end_row = adw::EntryRow::builder().title("Endzeit schneiden (z. B. 03:40, leer = Ende)").build();

                        if is_audio_file {
                            let g_tags = adw::PreferencesGroup::builder()
                                .title("Audio-Metadaten (MP3 / ID3-Tags)")
                                .description("Werden beim Speichern direkt in die Audio-Datei geschrieben.")
                                .build();
                            g_tags.add(&tag_title_row);
                            g_tags.add(&tag_artist_row);
                            g_tags.add(&tag_album_row);
                            g_tags.add(&tag_track_row);
                            content.append(&g_tags);

                            let g_trim = adw::PreferencesGroup::builder()
                                .title("Audio schneiden (Optional)")
                                .description("Schneidet die Datei verlustfrei per FFmpeg zu.")
                                .build();
                            g_trim.add(&trim_start_row);
                            g_trim.add(&trim_end_row);
                            content.append(&g_trim);
                        }

                        let g_info = adw::PreferencesGroup::builder().title("Datei-Info").build();
                        g_info.add(&adw::ActionRow::builder().title("Größe").subtitle(&f_size).build());
                        g_info.add(&adw::ActionRow::builder().title("Pfad").subtitle(&f_path.display().to_string()).subtitle_lines(2).build());
                        content.append(&g_info);

                        let scroll = gtk::ScrolledWindow::builder().vexpand(true).child(&content).build();
                        tv.set_content(Some(&scroll));
                        win.set_content(Some(&tv));

                        let wc = win.clone();
                        c_btn.connect_clicked(move |_| { wc.close(); });

                        let (fs_i, rh_i, ws, path_save) = (fs_ren.clone(), rh_ren.clone(), win.clone(), f_path.clone());
                        let (nr, tr, ar, alr, tkr, sr, er) = (name_row, tag_title_row, tag_artist_row, tag_album_row, tag_track_row, trim_start_row, trim_end_row);

                        s_btn.connect_clicked(move |_| {
                            let raw = nr.text().trim().to_string();
                            if !raw.is_empty() {
                                let fname = match &orig_ext {
                                    Some(ext) if !raw.to_lowercase().ends_with(&format!(".{}", ext.to_lowercase())) => format!("{}.{}", raw, ext),
                                    _ => raw,
                                };
                                if let Ok(mut st) = fs_i.try_borrow_mut() {
                                    if let Some(f) = st.files.get_mut(idx) { f.name = fname; }
                                }
                            }

                            if is_audio_file {
                                let tmp_out = path_save.with_extension(format!("neso_tmp.{}", orig_ext.as_deref().unwrap_or("mp3")));
                                let mut cmd = std::process::Command::new("ffmpeg");
                                cmd.arg("-y");
                                let s_txt = sr.text().trim().to_string();
                                let e_txt = er.text().trim().to_string();
                                if !s_txt.is_empty() { cmd.args(["-ss", &s_txt]); }
                                cmd.arg("-i").arg(&path_save);
                                if !e_txt.is_empty() { cmd.args(["-to", &e_txt]); }
                                cmd.args(["-c", "copy"]);
                                cmd.args(["-metadata", &format!("title={}", tr.text().trim())]);
                                cmd.args(["-metadata", &format!("artist={}", ar.text().trim())]);
                                cmd.args(["-metadata", &format!("album={}", alr.text().trim())]);
                                cmd.args(["-metadata", &format!("track={}", tkr.text().trim())]);
                                cmd.arg(&tmp_out);

                                if let Ok(status) = cmd.status() {
                                    if status.success() && tmp_out.exists() {
                                        let _ = std::fs::rename(&tmp_out, &path_save);
                                        let new_sz = calc_path_size(&path_save);
                                        if let Ok(mut st) = fs_i.try_borrow_mut() {
                                            if let Some(f) = st.files.get_mut(idx) { f.size_bytes = new_sz; }
                                        }
                                    }
                                }
                            }

                            if let Some(ref f) = *rh_i.borrow() { f(); }
                            ws.close();
                        });

                        win.present();
                    }
                };

                let is_video_file = is_video_ext(&ext);
                let edit_icon = "document-edit-symbolic";
                let edit_tip = if is_video_file {
                    "Edit Video & DVD Chapter"
                } else if is_audio_file {
                    "Edit Audio Track & Tags"
                } else {
                    "Edit File Name"
                };
                let edit_btn = Button::builder()
                    .icon_name(edit_icon)
                    .valign(gtk::Align::Center)
                    .tooltip_text(edit_tip)
                    .css_classes(["flat"])
                    .build();
                let (fs_re, rh_re, open_ed_file) = (fs.clone(), rh.clone(), open_editor.clone());
                edit_btn.connect_clicked(move |_| {
                    if is_video_file {
                        open_video_editor_window(fs_re.clone(), rh_re.clone(), idx);
                    } else if is_audio_file {
                        open_studio_track_editor(fs_re.clone(), rh_re.clone(), idx, true);
                    } else {
                        open_ed_file();
                    }
                });

                let (fs_ra, rh_ra) = (fs.clone(), rh.clone());
                row.set_activatable(true);
                row.connect_activated(move |_| {
                    if is_video_file {
                        open_video_editor_window(fs_ra.clone(), rh_ra.clone(), idx);
                    } else if is_audio_file {
                        open_studio_track_editor(fs_ra.clone(), rh_ra.clone(), idx, true);
                    } else {
                        open_editor();
                    }
                });

                row.add_suffix(&edit_btn);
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
                match media_sel_for_list.get() {
                    0 => total_mb > 700.0,
                    1 => total_mb > 4700.0,
                    2 => total_mb > 8500.0,
                    _ => total_mb > 25000.0,
                }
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
            } else if !is_audio_cd && !is_video_disc {
                let (max_mb, lbl_txt) = match media_sel_for_list.get() {
                    0 => (700.0, format!("Used: {:.1} MB / 700 MB (CD)", total_mb)),
                    1 => (4700.0, format!("Used: {:.2} GB / 4.7 GB (DVD)", total_mb / 1024.0)),
                    2 => (8500.0, format!("Used: {:.2} GB / 8.5 GB (DVD-DL)", total_mb / 1024.0)),
                    _ => (25000.0, format!("Used: {:.2} GB / 25 GB (Blu-ray)", total_mb / 1024.0)),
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
    { let (fs_st, rh_st) = (files_state.clone(), refresh_holder.clone()); btn_studio_ed.connect_clicked(move |_| { open_studio_track_editor(fs_st.clone(), rh_st.clone(), 0, false); }); }
    let ext_drop = gtk::DropTarget::new(gtk::gdk::FileList::static_type(), gtk::gdk::DragAction::COPY);
    {
        let (fs_d, ref_d, lg_drop, title_drop) = (files_state.clone(), refresh_ui.clone(), list_group.clone(), title.to_string());
        ext_drop.connect_drop(move |_, val, _, _| {
            if let Ok(fl) = val.get::<gtk::gdk::FileList>() {
                let items: Vec<FileItem> = fl.files().into_iter().filter_map(|f| f.path()).map(|p| {
                    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let size_bytes = calc_path_size(&p);
                    FileItem { name, path: p, size_bytes }
                }).collect();
                if !items.is_empty() {
                    let check_copy = items.clone();
                    fs_d.borrow_mut().add_files(items);
                    ref_d();
                    smart_check_added_files(&lg_drop, &title_drop, &check_copy, &fs_d, &ref_d);
                    return true;
                }
            }
            false
        });
    }
    list_group.add_controller(ext_drop);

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

    let title_smart = title.to_string();
    let (t, _toast_msg, fs_c, ref_c) = (
        toasts.clone(),
        msg.to_string(),
        files_state.clone(),
        refresh_ui.clone(),
    );

    add_btn.connect_clicked(move |button| {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Alle Dateien & Programme (*)"));
        filter.add_pattern("*");
        let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);

        let dialog = FileDialog::builder()
            .title("Add Files")
            .filters(&filters)
            .default_filter(&filter)
            .modal(true)
            .build();
        let root = button.root().and_downcast::<gtk::Window>();
        let (_t_in, fs_in, ref_in, btn_for_smart, title_for_smart) = (t.clone(), fs_c.clone(), ref_c.clone(), button.clone(), title_smart.clone());

        dialog.open_multiple(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            if let Ok(files) = res {
                let mut new_items = Vec::new();
                for i in 0..files.n_items() {
                    if let Some(file) = files.item(i).and_downcast::<gtk::gio::File>() {
                        if let Some(path) = file.path() {
                            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            let size_bytes = calc_path_size(&path);
                            new_items.push(FileItem { name, path, size_bytes });
                        }
                    }
                }
                if !new_items.is_empty() {
                    let check_copy = new_items.clone();
                    fs_in.borrow_mut().add_files(new_items);
                    ref_in();
                    smart_check_added_files(&btn_for_smart, &title_for_smart, &check_copy, &fs_in, &ref_in);
                }
            }
        });
    });

    {
        let (t_fld, fs_fld, ref_fld) = (toasts.clone(), files_state.clone(), refresh_ui.clone());
        add_folder_btn.connect_clicked(move |button| {
            let dialog = FileDialog::builder().title("Ordner zum Projekt hinzufügen").modal(true).build();
            let root = button.root().and_downcast::<gtk::Window>();
            let (_t_in, fs_in, ref_in) = (t_fld.clone(), fs_fld.clone(), ref_fld.clone());
            dialog.select_folder(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
                if let Ok(folder) = res {
                    if let Some(path) = folder.path() {
                        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                        { fs_in.borrow_mut().add_files(vec![FileItem { name: name.clone(), size_bytes: calc_path_size(&path), path }]); }
                        ref_in();
                        // deaktiviert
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
    let cap_row = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .margin_top(10)
        .build();
    size_label.set_margin_top(0);
    size_label.set_hexpand(true);
    cap_row.append(&size_label);

    if title == "Data Project" {
        let media_opts = StringList::new(&[
            "CD (700 MB)",
            "DVD (4.7 GB)",
            "DVD-DL (8.5 GB)",
            "Blu-ray (25 GB)",
        ]);
        let media_dd = DropDown::builder()
            .model(&media_opts)
            .selected(0)
            .tooltip_text("Disc-Typ auswählen")
            .build();
        let (ms_dd, ref_dd) = (selected_media_cap.clone(), refresh_ui.clone());
        media_dd.connect_selected_notify(move |dd| {
            ms_dd.set(dd.selected());
            ref_dd();
        });
        cap_row.append(&media_dd);
    }
    bottom_bar.append(&cap_row);
    bottom_bar.append(&level_bar);
    action_row_box.set_margin_top(6);
    bottom_bar.append(&action_row_box);

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.set_content(Some(&page));
    toolbar_view.add_bottom_bar(&bottom_bar);

    let my_stack_key = if is_audio_cd {
        "audio"
    } else if is_video_disc {
        "video"
    } else {
        "data"
    };
    let (fs_recv, ref_recv) = (files_state.clone(), refresh_ui.clone());
    toolbar_view.connect_map(move |_| {
        let incoming = PENDING_TRANSFER.with(|pt| {
            let mut borrow = pt.borrow_mut();
            if let Some((ref target_key, _)) = *borrow {
                if target_key == my_stack_key {
                    return borrow.take().map(|(_, files)| files);
                }
            }
            None
        });
        if let Some(files) = incoming {
            if !files.is_empty() {
                fs_recv.borrow_mut().add_files(files);
                ref_recv();
            }
        }
    });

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
    } else if title.contains("Rip") {
        "media-optical-cd-audio-symbolic"
    } else {
        "media-optical-symbolic"
    };
    let hero_group = PreferencesGroup::new();
    let _classes: &[&str] = if !destructive && !title.contains("Rip") {
        &["hero-icon"]
    } else {
        &["hero-icon"]
    };
    let png_path = if destructive {
        "data/Icons/CD Earse.png"
    } else if title.contains("Rip") {
        "data/Icons/Rip CD.svg"
    } else {
        "data/Icons/Clone disc.svg"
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
    let style = if destructive { "burn-orange" } else { "suggested-action" };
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
        } else if page_title.contains("Rip") {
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
            let (it_in, ir_in, bs_in, _t_in) = (it.clone(), ir.clone(), bs.clone(), t.clone());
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
                    // deaktiviert
                }
            });
        });
    }

    {
        let (it, ir, bs, t) = (items.clone(), info_row.clone(), btn_save_iso.clone(), toasts.clone());
        btn_add_folder.connect_clicked(move |btn| {
            let dialog = FileDialog::builder().title("Ordner für ISO wählen").modal(true).build();
            let root = btn.root().and_downcast::<gtk::Window>();
            let (it_in, ir_in, bs_in, _t_in) = (it.clone(), ir.clone(), bs.clone(), t.clone());
            dialog.select_folder(root.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
                if let Ok(folder) = res {
                    if let Some(p) = folder.path() {
                        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                        let mut list = it_in.borrow_mut();
                        list.push((name.clone(), p));
                        ir_in.set_subtitle(&format!("{} Element(e) bereit für ISO", list.len()));
                        bs_in.set_sensitive(true);
                        // deaktiviert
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


fn probe_track_full(path: &std::path::Path) -> (String, String, String, String, String, String, String) {
    let out = std::process::Command::new("ffprobe")
        .args(["-v", "quiet", "-show_format", "-show_streams", "-of", "default=noprint_wrappers=1"])
        .arg(path)
        .output();
    let (mut title, mut artist, mut album, mut a_artist, mut year, mut genre, mut dur) = (
        String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::from("00:00"),
    );
    if let Ok(o) = out {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some((raw_k, raw_v)) = line.split_once('=') {
                let k = raw_k.trim().to_lowercase();
                let key = k.strip_prefix("tag:").unwrap_or(&k);
                let val = raw_v.trim().to_string();
                if val.is_empty() || val == "N/A" { continue; }
                match key {
                    "title" if title.is_empty() => title = val,
                    "artist" if artist.is_empty() => artist = val,
                    "album" if album.is_empty() => album = val,
                    "album_artist" | "albumartist" if a_artist.is_empty() => a_artist = val,
                    "date" | "year" | "tyer" | "tdrc" if year.is_empty() => year = val,
                    "genre" | "tcon" if genre.is_empty() => genre = val,
                    "duration" if dur == "00:00" => {
                        if let Ok(secs) = val.parse::<f64>() {
                            let s = secs.round() as u64;
                            dur = format!("{:02}:{:02}", s / 60, s % 60);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if title.is_empty() { title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string(); }
    (title, artist, album, a_artist, year, genre, dur)
}

fn open_studio_track_editor(fs_state: Rc<RefCell<ProjectState>>, refresh_cb: Rc<RefCell<Option<Rc<dyn Fn()>>>>, initial_idx: usize, single_track_only: bool) {
    let all_files = fs_state.borrow().files.clone();
    if all_files.is_empty() || initial_idx >= all_files.len() { return; }
    let (files, index_offset) = if single_track_only {
        (vec![all_files[initial_idx].clone()], initial_idx)
    } else {
        (all_files, 0)
    };

    let win_title = if single_track_only {
        format!("Track bearbeiten — {}", files[0].name)
    } else {
        "Audio Track & Tag Editor".to_string()
    };
    let win_width = if single_track_only { 540 } else { 1060 };
    let win = adw::Window::builder().title(&win_title).default_width(win_width).default_height(780).resizable(true).build();
    if let Some(app) = gtk::gio::Application::default().and_downcast::<gtk::Application>() { win.set_application(Some(&app)); }

    let hb = adw::HeaderBar::new();
    let close_top = Button::with_label("Schließen");
    let save_top = Button::with_label("Änderungen speichern");
    save_top.add_css_class("suggested-action");
    hb.pack_start(&close_top); hb.pack_end(&save_top);

    let main_split = Box::builder().orientation(Orientation::Horizontal).spacing(16).margin_top(14).margin_bottom(14).margin_start(16).margin_end(16).vexpand(true).build();
    let left_box = Box::builder().orientation(Orientation::Vertical).spacing(8).hexpand(true).build();

    let tbl_header = Box::builder().orientation(Orientation::Horizontal).spacing(10).margin_start(12).margin_end(12).build();
    tbl_header.append(&gtk::Label::builder().label("#").width_request(28).xalign(0.0).css_classes(["dim-label"]).build());
    tbl_header.append(&gtk::Label::builder().label("Title").hexpand(true).xalign(0.0).css_classes(["dim-label"]).build());
    tbl_header.append(&gtk::Label::builder().label("Artist").width_request(150).xalign(0.0).css_classes(["dim-label"]).build());
    tbl_header.append(&gtk::Label::builder().label("Length").width_request(55).xalign(1.0).css_classes(["dim-label"]).build());
    left_box.append(&tbl_header);

    let track_list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).css_classes(["boxed-list"]).build();
    let left_scroll = gtk::ScrolledWindow::builder().vexpand(true).hexpand(true).child(&track_list).build();
    left_box.append(&left_scroll);

    let right_box = Box::builder().orientation(Orientation::Vertical).spacing(12).width_request(390).margin_end(12).build();

    let cover_path: Rc<RefCell<Option<std::path::PathBuf>>> = Rc::new(RefCell::new(None));
    let cover_img = gtk::Image::builder()
        .icon_name("audio-x-generic-symbolic")
        .pixel_size(64)
        .margin_top(4)
        .margin_bottom(4)
        .build();
    let cover_row = adw::ActionRow::builder().title("Album Cover").subtitle("Kein Cover eingebettet").build();
    cover_row.add_prefix(&cover_img);
    let cover_btn = Button::builder().icon_name("document-edit-symbolic").tooltip_text("Cover-Bild ändern oder hinzufügen").valign(gtk::Align::Center).css_classes(["flat"]).build();
    cover_row.add_suffix(&cover_btn);
    let g_cov = adw::PreferencesGroup::builder().title("Cover-Bild").build();
    g_cov.add(&cover_row);
    right_box.append(&g_cov);

    let g_meta = adw::PreferencesGroup::builder().title("Track &amp; Album Tags").build();
    let e_title = adw::EntryRow::builder().title("Title").build();
    let e_artist = adw::EntryRow::builder().title("Artist").build();
    let e_album = adw::EntryRow::builder().title("Album").build();
    let e_aartist = adw::EntryRow::builder().title("Album Artist").build();
    let e_year = adw::EntryRow::builder().title("Year").build();
    let e_genre = adw::EntryRow::builder().title("Genre").build();
    g_meta.add(&e_title); g_meta.add(&e_artist); g_meta.add(&e_album); g_meta.add(&e_aartist); g_meta.add(&e_year); g_meta.add(&e_genre);
    let apply_all_btn = Button::builder()
        .label("Apply Artist & Album to All Tracks")
        .icon_name("edit-copy-symbolic")
        .margin_top(8)
        .tooltip_text("Copy Artist, Album, Album Artist, Year, and Genre to all tracks")
        .build();
    if !single_track_only {
        g_meta.add(&apply_all_btn);
    }
    right_box.append(&g_meta);

    let g_cut = adw::PreferencesGroup::builder()
        .title("Trim / Schneiden (Optional)")
        .build();

    let trim_hdr_box = Box::builder().orientation(Orientation::Horizontal).spacing(4).build();
    let play_trim_btn = Button::builder()
        .icon_name("media-playback-start-symbolic")
        .tooltip_text("Ausgewählten Abschnitt anhören")
        .css_classes(["flat"])
        .build();
    let reset_trim_btn = Button::builder()
        .icon_name("edit-undo-symbolic")
        .tooltip_text("Schnitt zurücksetzen")
        .css_classes(["flat"])
        .build();
    trim_hdr_box.append(&play_trim_btn);
    trim_hdr_box.append(&reset_trim_btn);
    g_cut.set_header_suffix(Some(&trim_hdr_box));

    let e_start = gtk::Entry::builder()
        .placeholder_text("00:00")
        .width_chars(5)
        .max_width_chars(7)
        .xalign(0.5)
        .valign(gtk::Align::Center)
        .css_classes(["numeric"])
        .build();
    let e_end = gtk::Entry::builder()
        .placeholder_text("Ende")
        .width_chars(5)
        .max_width_chars(7)
        .xalign(0.5)
        .valign(gtk::Align::Center)
        .css_classes(["numeric"])
        .build();

    let trim_total = Rc::new(std::cell::Cell::new(300.0_f64));
    let trim_start = Rc::new(std::cell::Cell::new(0.0_f64));
    let trim_end = Rc::new(std::cell::Cell::new(300.0_f64));
    let active_thumb = Rc::new(std::cell::Cell::new(0_u8));
    let drag_start_x = Rc::new(std::cell::Cell::new(0.0_f64));

    let range_area = gtk::DrawingArea::builder()
        .hexpand(true)
        .height_request(34)
        .valign(gtk::Align::Center)
        .build();

    {
        let (tt, ts, te) = (trim_total.clone(), trim_start.clone(), trim_end.clone());
        range_area.set_draw_func(move |_, cr, w, h| {
            let pad = 10.0;
            let track_w = (w as f64 - 2.0 * pad).max(1.0);
            let cy = h as f64 / 2.0;
            let total = tt.get().max(1.0);
            let x1 = pad + (ts.get() / total).clamp(0.0, 1.0) * track_w;
            let x2 = pad + (te.get() / total).clamp(0.0, 1.0) * track_w;

            cr.set_source_rgba(1.0, 1.0, 1.0, 0.18);
            cr.set_line_width(4.0);
            cr.set_line_cap(gtk::cairo::LineCap::Round);
            cr.move_to(pad, cy);
            cr.line_to(pad + track_w, cy);
            let _ = cr.stroke();

            cr.set_source_rgba(0.21, 0.52, 0.89, 1.0);
            cr.set_line_width(5.0);
            cr.move_to(x1, cy);
            cr.line_to(x2, cy);
            let _ = cr.stroke();

            for x in [x1, x2] {
                cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
                cr.arc(x, cy, 7.5, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
                cr.set_source_rgba(0.21, 0.52, 0.89, 1.0);
                cr.set_line_width(2.5);
                cr.arc(x, cy, 7.5, 0.0, std::f64::consts::TAU);
                let _ = cr.stroke();
            }
        });
    }

    let drag = gtk::GestureDrag::new();
    {
        let (ra, tt, ts, te, at, dsx) = (
            range_area.clone(), trim_total.clone(), trim_start.clone(), trim_end.clone(), active_thumb.clone(), drag_start_x.clone(),
        );
        drag.connect_drag_begin(move |_, x, _| {
            dsx.set(x);
            let pad = 10.0;
            let track_w = (ra.width() as f64 - 2.0 * pad).max(1.0);
            let total = tt.get().max(1.0);
            let x1 = pad + (ts.get() / total).clamp(0.0, 1.0) * track_w;
            let x2 = pad + (te.get() / total).clamp(0.0, 1.0) * track_w;
            at.set(if (x - x1).abs() <= (x - x2).abs() { 1 } else { 2 });
        });
    }
    {
        let (ra, tt, ts, te, at, dsx, es, ee) = (
            range_area.clone(), trim_total.clone(), trim_start.clone(), trim_end.clone(), active_thumb.clone(), drag_start_x.clone(),
            e_start.clone(), e_end.clone(),
        );
        drag.connect_drag_update(move |_, offset_x, _| {
            let pad = 10.0;
            let track_w = (ra.width() as f64 - 2.0 * pad).max(1.0);
            let total = tt.get().max(1.0);
            let frac = ((dsx.get() + offset_x - pad) / track_w).clamp(0.0, 1.0);
            let sec = (frac * total).round();

            if at.get() == 1 {
                let c = sec.min(te.get());
                ts.set(c);
                let v = c as u64;
                let s = if v == 0 { String::new() } else { format!("{:02}:{:02}", v / 60, v % 60) };
                es.set_text(&s);
            } else if at.get() == 2 {
                let c = sec.max(ts.get());
                te.set(c);
                let v = c as u64;
                let s = if (c - total).abs() < 0.5 { String::new() } else { format!("{:02}:{:02}", v / 60, v % 60) };
                ee.set_text(&s);
            }
            ra.queue_draw();
        });
    }
    range_area.add_controller(drag);

    let trim_row_box = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .margin_top(8).margin_bottom(8).margin_start(12).margin_end(12)
        .build();
    trim_row_box.append(&e_start);
    trim_row_box.append(&range_area);
    trim_row_box.append(&e_end);
    let trim_list_row = gtk::ListBoxRow::builder().selectable(false).activatable(false).child(&trim_row_box).build();
    g_cut.add(&trim_list_row);
    right_box.append(&g_cut);

    let trim_proc: Rc<RefCell<Option<std::process::Child>>> = Rc::new(RefCell::new(None));
    let trim_paths: Rc<Vec<std::path::PathBuf>> = Rc::new(files.iter().map(|f| f.path.clone()).collect());
    {
        let (es, ee, paths_pt, tl_pt, tp_pt, btn_pt, ts_pt, te_pt) = (
            e_start.clone(), e_end.clone(), trim_paths.clone(), track_list.clone(),
            trim_proc.clone(), play_trim_btn.clone(), trim_start.clone(), trim_end.clone(),
        );
        play_trim_btn.connect_clicked(move |_| {
            if let Some(mut child) = tp_pt.borrow_mut().take() {
                let _ = child.kill();
                let _ = child.wait();
                btn_pt.set_icon_name("media-playback-start-symbolic");
                return;
            }
            let idx = tl_pt.selected_row().map(|r| r.index() as usize).unwrap_or(0);
            if let Some(path) = paths_pt.get(idx) {
                let parse_sec = |s: &str| -> Option<f64> {
                    let p: Vec<f64> = s.split(':').filter_map(|x| x.trim().parse().ok()).collect();
                    match p.len() {
                        1 => Some(p[0]),
                        2 => Some(p[0] * 60.0 + p[1]),
                        3 => Some(p[0] * 3600.0 + p[1] * 60.0 + p[2]),
                        _ => None,
                    }
                };
                let st_sec = parse_sec(es.text().trim()).unwrap_or_else(|| ts_pt.get());
                let en_sec = parse_sec(ee.text().trim()).unwrap_or_else(|| te_pt.get());
                let dur_sec = (en_sec - st_sec).max(0.5);

                let mut cmd = std::process::Command::new("ffplay");
                cmd.args([
                    "-nodisp",
                    "-autoexit",
                    "-loglevel", "quiet",
                    "-ss", &format!("{:.2}", st_sec),
                    "-t", &format!("{:.2}", dur_sec),
                ]);
                cmd.arg(path);
                if let Ok(child) = cmd.spawn() {
                    *tp_pt.borrow_mut() = Some(child);
                    btn_pt.set_icon_name("media-playback-stop-symbolic");
                }
            }
        });
    }
    {
        let (es, ee, tt, ts, te, ra, tp_rst) = (e_start.clone(), e_end.clone(), trim_total.clone(), trim_start.clone(), trim_end.clone(), range_area.clone(), trim_proc.clone());
        reset_trim_btn.connect_clicked(move |_| {
            if let Some(mut child) = tp_rst.borrow_mut().take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            es.set_text("");
            ee.set_text("");
            ts.set(0.0);
            te.set(tt.get());
            ra.queue_draw();
        });
    }

    let right_scroll = gtk::ScrolledWindow::builder().vexpand(true).overlay_scrolling(false).hscrollbar_policy(gtk::PolicyType::Never).child(&right_box).build();
    if !single_track_only {
        main_split.append(&left_box);
    }
    main_split.append(&right_scroll);

    let player_bar = Box::builder().orientation(Orientation::Horizontal).spacing(10).margin_top(8).margin_bottom(12).margin_start(16).margin_end(16).build();
    let btn_prev = Button::builder().icon_name("media-skip-backward-symbolic").tooltip_text("Zurück").build();
    let btn_play = Button::builder().icon_name("media-playback-start-symbolic").tooltip_text("Abspielen").css_classes(["suggested-action"]).build();
    let btn_stop = Button::builder().icon_name("media-playback-stop-symbolic").tooltip_text("Stopp").build();
    let btn_next = Button::builder().icon_name("media-skip-forward-symbolic").tooltip_text("Vor").build();
    let now_playing_lbl = gtk::Label::builder().label("Bereit").hexpand(true).xalign(0.0).margin_start(8).build();
    let dur_lbl = gtk::Label::builder().label("00:00").css_classes(["numeric"]).build();
    player_bar.append(&btn_prev); player_bar.append(&btn_play); player_bar.append(&btn_stop); player_bar.append(&btn_next); player_bar.append(&now_playing_lbl); player_bar.append(&dur_lbl);

    let outer = Box::new(Orientation::Vertical, 0);
    outer.append(&main_split); outer.append(&gtk::Separator::new(Orientation::Horizontal)); outer.append(&player_bar);
    let tv = adw::ToolbarView::new(); tv.add_top_bar(&hb); tv.set_content(Some(&outer)); win.set_content(Some(&tv));

    use rayon::prelude::*;
    let meta_list: Rc<RefCell<Vec<(String, String, String, String, String, String, String)>>> = Rc::new(RefCell::new(files.par_iter().map(|f| probe_track_full(&f.path)).collect()));
    let selected_idx = Rc::new(std::cell::Cell::new(initial_idx.min(files.len().saturating_sub(1))));
    let title_labels: Rc<RefCell<Vec<gtk::Label>>> = Rc::new(RefCell::new(Vec::new()));
    let artist_labels: Rc<RefCell<Vec<gtk::Label>>> = Rc::new(RefCell::new(Vec::new()));

    for (i, _) in files.iter().enumerate() {
        let (t, a, _, _, _, _, d) = &meta_list.borrow()[i];
        let rbox = Box::builder().orientation(Orientation::Horizontal).spacing(10).margin_top(8).margin_bottom(8).margin_start(10).margin_end(10).build();
        let l_num = gtk::Label::builder().label(&format!("{}", i + 1)).width_request(28).xalign(0.0).build();
        let l_tit = gtk::Label::builder().label(t).hexpand(true).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
        let l_art = gtk::Label::builder().label(a).width_request(150).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["dim-label"]).build();
        let l_dur = gtk::Label::builder().label(d).width_request(55).xalign(1.0).css_classes(["numeric"]).build();
        rbox.append(&l_num); rbox.append(&l_tit); rbox.append(&l_art); rbox.append(&l_dur);
        title_labels.borrow_mut().push(l_tit); artist_labels.borrow_mut().push(l_art);
        track_list.append(&gtk::ListBoxRow::builder().child(&rbox).build());
    }

    let load_fields = {
        let files_lf: Rc<Vec<std::path::PathBuf>> = Rc::new(files.iter().map(|f| f.path.clone()).collect());
        let (ml, cp_lf, ci_lf, cr_lf, et, ea, eal, eaa, ey, eg, dl, npl, es_lf, ee_lf, tt_lf, ts_lf, te_lf, ra_lf) = (
            meta_list.clone(), cover_path.clone(), cover_img.clone(), cover_row.clone(),
            e_title.clone(), e_artist.clone(), e_album.clone(), e_aartist.clone(), e_year.clone(), e_genre.clone(), dur_lbl.clone(), now_playing_lbl.clone(),
            e_start.clone(), e_end.clone(), trim_total.clone(), trim_start.clone(), trim_end.clone(), range_area.clone(),
        );
        move |idx: usize| {
            let item_opt = ml.borrow().get(idx).cloned();
            if let Some((t, a, al, aa, y, g, d)) = item_opt {
                et.set_text(&t); ea.set_text(&a); eal.set_text(&al); eaa.set_text(&aa); ey.set_text(&y); eg.set_text(&g); dl.set_text(&d);
                npl.set_text(&format!("Track {}: {}", idx + 1, t));
                let parts: Vec<u64> = d.split(':').filter_map(|p| p.parse().ok()).collect();
                let total_secs = match parts.len() {
                    2 => parts[0] * 60 + parts[1],
                    3 => parts[0] * 3600 + parts[1] * 60 + parts[2],
                    _ => 300,
                }.max(1) as f64;
                tt_lf.set(total_secs);
                ts_lf.set(0.0);
                te_lf.set(total_secs);
                es_lf.set_text("");
                ee_lf.set_text("");
                ra_lf.queue_draw();
            }
            if cp_lf.borrow().is_none() {
                let p_opt = files_lf.get(idx).cloned();
                if let Some(track_p) = p_opt {
                    let prev_jpg = std::env::temp_dir().join("neso_embedded_cover.jpg");
                    let _ = std::fs::remove_file(&prev_jpg);
                    let st = std::process::Command::new("ffmpeg")
                        .args(["-y", "-v", "quiet", "-i"])
                        .arg(&track_p)
                        .args(["-an", "-vcodec", "mjpeg", "-frames:v", "1"])
                        .arg(&prev_jpg)
                        .status();
                    if st.map(|s| s.success()).unwrap_or(false) && prev_jpg.exists() {
                        if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&prev_jpg, 64, 64, true) {
                            let tex = gtk::gdk::Texture::for_pixbuf(&pb);
                            ci_lf.set_paintable(Some(&tex));
                            cr_lf.set_subtitle("Eingebettetes Cover geladen");
                        }
                    } else {
                        ci_lf.set_icon_name(Some("audio-x-generic-symbolic"));
                        cr_lf.set_subtitle("Kein Cover eingebettet");
                    }
                }
            }
        }
    };
    load_fields(selected_idx.get());
    if let Some(row) = track_list.row_at_index(selected_idx.get() as i32) { track_list.select_row(Some(&row)); }

    { let (si, lf) = (selected_idx.clone(), load_fields.clone()); track_list.connect_row_selected(move |_, r| { if let Some(r) = r { let i = r.index() as usize; si.set(i); lf(i); } }); }
    { let (si, ml, tl) = (selected_idx.clone(), meta_list.clone(), title_labels.clone()); e_title.connect_changed(move |e| { let i = si.get(); let t = e.text().to_string(); if let Some(x) = ml.borrow_mut().get_mut(i) { x.0 = t.clone(); } if let Some(l) = tl.borrow().get(i) { l.set_text(&t); } }); }
    { let (si, ml, al) = (selected_idx.clone(), meta_list.clone(), artist_labels.clone()); e_artist.connect_changed(move |e| { let i = si.get(); let t = e.text().to_string(); if let Some(x) = ml.borrow_mut().get_mut(i) { x.1 = t.clone(); } if let Some(l) = al.borrow().get(i) { l.set_text(&t); } }); }
    { let (si, ml) = (selected_idx.clone(), meta_list.clone()); e_album.connect_changed(move |e| { if let Some(x) = ml.borrow_mut().get_mut(si.get()) { x.2 = e.text().to_string(); } }); }
    { let (si, ml) = (selected_idx.clone(), meta_list.clone()); e_aartist.connect_changed(move |e| { if let Some(x) = ml.borrow_mut().get_mut(si.get()) { x.3 = e.text().to_string(); } }); }
    { let (si, ml) = (selected_idx.clone(), meta_list.clone()); e_year.connect_changed(move |e| { if let Some(x) = ml.borrow_mut().get_mut(si.get()) { x.4 = e.text().to_string(); } }); }
    { let (si, ml) = (selected_idx.clone(), meta_list.clone()); e_genre.connect_changed(move |e| { if let Some(x) = ml.borrow_mut().get_mut(si.get()) { x.5 = e.text().to_string(); } }); }
    {
        let (ml, al, ea, eal, eaa, ey, eg) = (
            meta_list.clone(), artist_labels.clone(),
            e_artist.clone(), e_album.clone(), e_aartist.clone(), e_year.clone(), e_genre.clone(),
        );
        apply_all_btn.connect_clicked(move |_| {
            let art = ea.text().to_string();
            let alb = eal.text().to_string();
            let aart = eaa.text().to_string();
            let yr = ey.text().to_string();
            let genre_val = eg.text().to_string();
            for item in ml.borrow_mut().iter_mut() {
                item.1 = art.clone();
                item.2 = alb.clone();
                item.3 = aart.clone();
                item.4 = yr.clone();
                item.5 = genre_val.clone();
            }
            for lbl in al.borrow().iter() {
                lbl.set_text(&art);
            }
        });
    }

    {
        let (cp, cr, ci, wc) = (cover_path.clone(), cover_row.clone(), cover_img.clone(), win.clone());
        cover_btn.connect_clicked(move |_| {
            let flt = gtk::FileFilter::new(); flt.set_name(Some("Bilder (JPG, PNG)")); flt.add_pattern("*.jpg"); flt.add_pattern("*.jpeg"); flt.add_pattern("*.png");
            let flts = gtk::gio::ListStore::new::<gtk::FileFilter>(); flts.append(&flt);
            let dlg = FileDialog::builder().title("Album Cover auswählen").filters(&flts).modal(true).build();
            let (cpi, cri, cii) = (cp.clone(), cr.clone(), ci.clone());
            dlg.open(Some(&wc), gtk::gio::Cancellable::NONE, move |res| {
                if let Ok(f) = res {
                    if let Some(p) = f.path() {
                        cri.set_subtitle(&p.file_name().unwrap_or_default().to_string_lossy());
                        if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(&p, 64, 64, true) {
                            cii.set_paintable(Some(&gtk::gdk::Texture::for_pixbuf(&pb)));
                        }
                        *cpi.borrow_mut() = Some(p);
                    }
                }
            });
        });
    }
    { let (fsp, sip, npl) = (fs_state.clone(), selected_idx.clone(), now_playing_lbl.clone()); btn_play.connect_clicked(move |_| { let opt = fsp.borrow().files.get(sip.get()).map(|f| (f.path.clone(), f.name.clone())); if let Some((p, n)) = opt { fsp.borrow_mut().stop_audio(); fsp.borrow_mut().toggle_play(&p); npl.set_text(&format!("▶ Spielt: {}", n)); } }); }
    { let (fss, npl) = (fs_state.clone(), now_playing_lbl.clone()); btn_stop.connect_clicked(move |_| { fss.borrow_mut().stop_audio(); npl.set_text("Gestoppt"); }); }
    {
        let (tl, si, cnt, fsp, npl) = (track_list.clone(), selected_idx.clone(), files.len(), fs_state.clone(), now_playing_lbl.clone());
        btn_prev.connect_clicked(move |_| {
            let c = si.get();
            if cnt > 0 {
                let n = if c > 0 { c - 1 } else { cnt - 1 };
                if let Some(r) = tl.row_at_index(n as i32) {
                    tl.select_row(Some(&r));
                    let opt = fsp.borrow().files.get(n).map(|f| (f.path.clone(), f.name.clone()));
                    if let Some((p, name)) = opt {
                        fsp.borrow_mut().stop_audio();
                        fsp.borrow_mut().toggle_play(&p);
                        npl.set_text(&format!("▶ Spielt: {}", name));
                    }
                }
            }
        });
    }
    {
        let (tl, si, cnt, fsp, npl) = (track_list.clone(), selected_idx.clone(), files.len(), fs_state.clone(), now_playing_lbl.clone());
        btn_next.connect_clicked(move |_| {
            let c = si.get();
            if cnt > 0 {
                let n = if c + 1 < cnt { c + 1 } else { 0 };
                if let Some(r) = tl.row_at_index(n as i32) {
                    tl.select_row(Some(&r));
                    let opt = fsp.borrow().files.get(n).map(|f| (f.path.clone(), f.name.clone()));
                    if let Some((p, name)) = opt {
                        fsp.borrow_mut().stop_audio();
                        fsp.borrow_mut().toggle_play(&p);
                        npl.set_text(&format!("▶ Spielt: {}", name));
                    }
                }
            }
        });
    }
    {
        let (fss, mls, cps, ess, ees, rhs, ws) = (fs_state.clone(), meta_list.clone(), cover_path.clone(), e_start.clone(), e_end.clone(), refresh_cb.clone(), win.clone());
        save_top.connect_clicked(move |_| {
            fss.borrow_mut().stop_audio();
            let metas = mls.borrow().clone(); let cov = cps.borrow().clone();
            let st_t = ess.text().trim().to_string(); let en_t = ees.text().trim().to_string();
            let mut st = fss.borrow_mut();
            for (i, (t, a, al, aa, y, g, _)) in metas.iter().enumerate() {
                if let Some(item) = st.files.get_mut(i + index_offset) {
                    let ext = item.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
                    if !is_audio_ext(&ext) { continue; }
                    let tmp = item.path.with_extension(format!("neso_edit.{}", ext));
                    let mut cmd = std::process::Command::new("ffmpeg"); cmd.arg("-y");
                    if !st_t.is_empty() { cmd.args(["-ss", &st_t]); }
                    cmd.arg("-i").arg(&item.path);
                    if !en_t.is_empty() { cmd.args(["-to", &en_t]); }
                    if let Some(ref cp) = cov { cmd.arg("-i").arg(cp); cmd.args(["-map", "0:a", "-map", "1:v", "-c", "copy", "-id3v2_version", "3"]); } else { cmd.args(["-c", "copy"]); }
                    cmd.args(["-metadata", &format!("title={}", t), "-metadata", &format!("artist={}", a), "-metadata", &format!("album={}", al), "-metadata", &format!("album_artist={}", aa), "-metadata", &format!("date={}", y), "-metadata", &format!("genre={}", g)]).arg(&tmp);
                    if let Ok(s) = cmd.status() { if s.success() && tmp.exists() { let _ = std::fs::rename(&tmp, &item.path); item.size_bytes = calc_path_size(&item.path); } }
                    if !t.is_empty() { item.name = format!("{}.{}", t, ext); }
                }
            }
            drop(st);
            if let Some(ref f) = *rhs.borrow() { f(); }
            ws.close();
        });
    }
    { let (fsc, wc) = (fs_state.clone(), win.clone()); close_top.connect_clicked(move |_| { fsc.borrow_mut().stop_audio(); wc.close(); }); }
    { let fsc = fs_state.clone(); win.connect_close_request(move |_| { fsc.borrow_mut().stop_audio(); gtk::glib::Propagation::Proceed }); }
    win.present();
}

fn probe_video_info(path: &std::path::Path) -> (String, String, String) {
    let out = std::process::Command::new("ffprobe")
        .args([
            "-v", "error",
            "-select_streams", "v:0",
            "-show_entries", "stream=codec_name,width,height:format=duration",
            "-of", "default=noprint_wrappers=1",
        ])
        .arg(path)
        .output();
    let (mut codec, mut res, mut dur) = (String::from("Unknown"), String::from("Unknown"), String::from("00:00"));
    if let Ok(o) = out {
        let (mut w, mut h) = (String::new(), String::new());
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "codec_name" => codec = v.trim().to_uppercase(),
                    "width" => w = v.trim().to_string(),
                    "height" => h = v.trim().to_string(),
                    "duration" => {
                        if let Ok(secs) = v.trim().parse::<f64>() {
                            let s = secs.round() as u64;
                            dur = format!("{:02}:{:02}", s / 60, s % 60);
                        }
                    }
                    _ => {}
                }
            }
        }
        if !w.is_empty() && !h.is_empty() {
            res = format!("{} × {}", w, h);
        }
    }
    (codec, res, dur)
}

fn open_video_editor_window(
    fs_state: Rc<RefCell<ProjectState>>,
    refresh_cb: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    idx: usize,
) {
    let item_opt = fs_state.borrow().files.get(idx).cloned();
    let Some(item) = item_opt else { return; };

    let stem_only = std::path::Path::new(&item.name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&item.name)
        .to_string();
    let orig_ext = std::path::Path::new(&item.name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4")
        .to_string();

    let (codec, res, dur) = probe_video_info(&item.path);
    let size_mb = format!("{:.1} MB", item.size_bytes as f64 / 1_048_576.0);

    let win = adw::Window::builder()
        .title(format!("Video & DVD Chapter Editor — {}", item.name))
        .default_width(540)
        .default_height(520)
        .resizable(true)
        .build();
    if let Some(app) = gtk::gio::Application::default().and_downcast::<gtk::Application>() {
        win.set_application(Some(&app));
    }

    let hb = adw::HeaderBar::new();
    let close_btn = Button::with_label("Close");
    let save_btn = Button::with_label("Save Changes");
    save_btn.add_css_class("suggested-action");
    hb.pack_start(&close_btn);
    hb.pack_end(&save_btn);

    let content = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(16)
        .margin_top(18).margin_bottom(20).margin_start(18).margin_end(18)
        .build();

    let g_chap = adw::PreferencesGroup::builder()
        .title("DVD Chapter &amp; Video Title")
        .description("Set the title shown in the DVD menu and track list.")
        .build();
    let title_row = adw::EntryRow::builder()
        .title("Chapter / Video Title")
        .text(&stem_only)
        .build();
    g_chap.add(&title_row);
    content.append(&g_chap);

    let g_trim = adw::PreferencesGroup::builder()
        .title("Trim Video (Lossless Cut)")
        .description("Cut start or end time via FFmpeg without re-encoding.")
        .build();
    let start_row = adw::EntryRow::builder().title("Start Time (e.g. 00:00:10)").build();
    let end_row = adw::EntryRow::builder().title("End Time (e.g. 00:04:30)").build();
    g_trim.add(&start_row);
    g_trim.add(&end_row);
    content.append(&g_trim);

    let g_info = adw::PreferencesGroup::builder().title("Video Stream Details").build();
    g_info.add(&adw::ActionRow::builder().title("Resolution &amp; Codec").subtitle(&format!("{}  •  {}", res, codec)).build());
    g_info.add(&adw::ActionRow::builder().title("Duration &amp; Size").subtitle(&format!("{}  •  {}", dur, size_mb)).build());

    let preview_row = adw::ActionRow::builder()
        .title("Video Preview")
        .subtitle("Open video player window to inspect frames &amp; audio")
        .build();
    let preview_btn = Button::builder()
        .label("Preview Video")
        .icon_name("media-playback-start-symbolic")
        .valign(gtk::Align::Center)
        .build();
    preview_row.add_suffix(&preview_btn);
    g_info.add(&preview_row);
    content.append(&g_info);

    let scroll = gtk::ScrolledWindow::builder().vexpand(true).child(&content).build();
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&hb);
    tv.set_content(Some(&scroll));
    win.set_content(Some(&tv));

    {
        let p_prev = item.path.clone();
        preview_btn.connect_clicked(move |_| {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe)
                    .arg("--preview-video")
                    .arg(&p_prev)
                    .spawn();
            }
        });
    }

    {
        let (fs_s, rh_s, w_s, p_orig) = (fs_state.clone(), refresh_cb.clone(), win.clone(), item.path.clone());
        save_btn.connect_clicked(move |_| {
            let new_stem = title_row.text().trim().to_string();
            let s_txt = start_row.text().trim().to_string();
            let e_txt = end_row.text().trim().to_string();

            if !s_txt.is_empty() || !e_txt.is_empty() {
                let tmp_vid = p_orig.with_extension(format!("neso_cut.{}", orig_ext));
                let mut cmd = std::process::Command::new("ffmpeg");
                cmd.arg("-y");
                if !s_txt.is_empty() { cmd.args(["-ss", &s_txt]); }
                cmd.arg("-i").arg(&p_orig);
                if !e_txt.is_empty() { cmd.args(["-to", &e_txt]); }
                cmd.args(["-c", "copy"]).arg(&tmp_vid);

                if let Ok(st) = cmd.status() {
                    if st.success() && tmp_vid.exists() {
                        let _ = std::fs::rename(&tmp_vid, &p_orig);
                    }
                }
            }

            let new_sz = calc_path_size(&p_orig);
            if let Ok(mut st) = fs_s.try_borrow_mut() {
                if let Some(f) = st.files.get_mut(idx) {
                    f.size_bytes = new_sz;
                    if !new_stem.is_empty() {
                        f.name = if new_stem.to_lowercase().ends_with(&format!(".{}", orig_ext.to_lowercase())) {
                            new_stem
                        } else {
                            format!("{}.{}", new_stem, orig_ext)
                        };
                    }
                }
            }
            if let Some(ref f) = *rh_s.borrow() { f(); }
            w_s.close();
        });
    }

    { let wc = win.clone(); close_btn.connect_clicked(move |_| { wc.close(); }); }
    win.present();
}


pub fn open_standalone_video_preview(app: &adw::Application, p_prev: &std::path::Path) {
    let prev_win = adw::Window::builder()
        .application(app)
        .title(format!("Neso Video Preview — {}", p_prev.file_name().and_then(|n| n.to_str()).unwrap_or("")))
        .default_width(960)
        .default_height(540)
        .resizable(true)
        .build();

    let p_hb = adw::HeaderBar::new();
    let full_btn = Button::builder()
        .icon_name("view-fullscreen-symbolic")
        .tooltip_text("Vollbild umschalten")
        .build();
    p_hb.pack_end(&full_btn);

    let video_widget = gtk::Video::for_filename(Some(p_prev));
    video_widget.set_autoplay(true);
    video_widget.set_vexpand(true);
    video_widget.set_hexpand(true);

    let p_tv = adw::ToolbarView::new();
    p_tv.add_top_bar(&p_hb);
    p_tv.set_content(Some(&video_widget));
    prev_win.set_content(Some(&p_tv));

    let pw_fs = prev_win.clone();
    let tv_fs = p_tv.clone();
    let fb_icon = full_btn.clone();
    prev_win.connect_fullscreened_notify(move |w| {
        let is_fs = w.is_fullscreen();
        tv_fs.set_reveal_top_bars(!is_fs);
        fb_icon.set_icon_name(if is_fs { "view-restore-symbolic" } else { "view-fullscreen-symbolic" });
    });

    full_btn.connect_clicked(move |_| {
        if pw_fs.is_fullscreen() {
            pw_fs.unfullscreen();
        } else {
            pw_fs.fullscreen();
        }
    });

    let dbl_click = gtk::GestureClick::new();
    let pw_dbl = prev_win.clone();
    dbl_click.connect_released(move |_, n_press, _, _| {
        if n_press == 2 {
            if pw_dbl.is_fullscreen() {
                pw_dbl.unfullscreen();
            } else {
                pw_dbl.fullscreen();
            }
        }
    });
    video_widget.add_controller(dbl_click);

    let key_ctrl = gtk::EventControllerKey::new();
    let pw_key = prev_win.clone();
    key_ctrl.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape && pw_key.is_fullscreen() {
            pw_key.unfullscreen();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    prev_win.add_controller(key_ctrl);

    prev_win.connect_close_request(move |_| {
        if let Some(ms) = video_widget.media_stream() {
            ms.pause();
        }
        video_widget.set_file(gtk::gio::File::NONE);
        gtk::glib::Propagation::Proceed
    });

    prev_win.present();
}
