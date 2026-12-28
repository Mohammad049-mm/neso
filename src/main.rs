mod burn_anim;
mod burner;
mod cover_editor;
mod drive;
mod ripper;
mod state;
mod views;

use adw::prelude::*;
use adw::{
    Application, ApplicationWindow, ColorScheme, HeaderBar, NavigationPage, NavigationSplitView,
    StyleManager, Toast, ToastOverlay, ToolbarView,
};
use drive::detect_optical_drive;
use drive::DriveState;
use gtk::{
    gdk, Box, Button, CssProvider, Image, Label, ListBox, ListBoxRow, Orientation, SelectionMode,
    Stack, StackTransitionType,
};
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use views::{device_page, iso_create_page, simple_page};

const APP_ID: &str = "org.neso.Neso";

fn main() -> adw::glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--preview-video" {
        let vid_path = std::path::PathBuf::from(&args[2]);
        let prev_app = Application::builder()
            .application_id("org.neso.Neso.Preview")
            .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        prev_app.connect_startup(|_| load_css());
        prev_app.connect_activate(move |a| {
            views::open_standalone_video_preview(a, &vid_path);
        });
        return prev_app.run_with_args::<&str>(&[]);
    }

    let app = Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| load_css());
    app.connect_activate(build_ui);
    app.run()
}

fn load_css() {
    StyleManager::default().set_color_scheme(ColorScheme::ForceDark);
    let provider = CssProvider::new();
    provider.load_from_string(
        "
@define-color accent_color #38bdf8;
@define-color accent_bg_color #38bdf8;
@define-color accent_fg_color #ffffff;

/* Transparenz für echtes OS-Background-Blur */
@define-color window_bg_color rgba(18, 19, 24, 0.97);
@define-color view_bg_color rgba(18, 18, 22, 0.0);
@define-color headerbar_bg_color rgba(24, 24, 29, 0.45);
@define-color headerbar_backdrop_color rgba(20, 20, 24, 0.35);
@define-color card_bg_color rgba(32, 34, 42, 0.96);
@define-color card_fg_color #ffffff;
@define-color sidebar_bg_color rgba(13, 14, 18, 0.96);
@define-color sidebar_backdrop_color rgba(13, 14, 18, 0.96);
@define-color secondary_sidebar_bg_color rgba(13, 14, 18, 0.96);

window.background {
    background-color: @window_bg_color;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 14px;
}

headerbar {
    background-color: transparent;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    box-shadow: none;
}

.glass-sidebar,
.glass-sidebar > box,
.glass-sidebar viewport,
.glass-sidebar list {
    background-color: transparent;
    background-image: none;
}

navigation-split-view > widget:first-child {
    background-color: rgba(13, 14, 18, 0.96);
    border-right: 1px solid rgba(255, 255, 255, 0.10);
}

.navigation-sidebar {
    background-color: transparent;
}

.navigation-sidebar row {
    border-radius: 10px;
    margin: 3px 10px;
    padding: 3px 6px;
    border: 1px solid transparent;
    transition: all 180ms cubic-bezier(0.25, 0.46, 0.45, 0.94);
}

.navigation-sidebar row:hover:not(:selected) {
    background-color: rgba(255, 255, 255, 0.06);
    border-color: rgba(255, 255, 255, 0.08);
}

.navigation-sidebar row:selected {
    background-image: linear-gradient(135deg, rgba(56, 189, 248, 0.22) 0%, rgba(56, 189, 248, 0.08) 100%);
    border: 1px solid rgba(56, 189, 248, 0.42);
    box-shadow: 0 4px 14px rgba(56, 189, 248, 0.18), inset 0 1px 0 rgba(255, 255, 255, 0.15);
}

.nav-icon {
    color: rgba(255, 255, 255, 0.65);
    transition: color 150ms ease;
}

.navigation-sidebar row:selected .nav-icon {
    color: #7dd3fc;
}

.nav-label {
    font-weight: 500;
    font-size: 13.5px;
    color: rgba(255, 255, 255, 0.78);
}

.navigation-sidebar row:selected .nav-label {
    font-weight: 600;
    color: #ffffff;
}

preferencesgroup > box > list,
.card {
    background-color: rgba(32, 34, 42, 0.96);
    border-radius: 14px;
    border: 1px solid rgba(255, 255, 255, 0.10);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.08);
}

entry, button:not(.suggested-action):not(.burn-orange):not(.destructive-action):not(.circular) {
    background-color: rgba(255, 255, 255, 0.055);
    border: 1px solid rgba(255, 255, 255, 0.11);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.07);
    transition: all 180ms cubic-bezier(0.25, 0.46, 0.45, 0.94);
}

button:hover:not(:disabled) {
    background-color: rgba(255, 255, 255, 0.09);
    border-color: rgba(255, 255, 255, 0.18);
    transform: translateY(-1px);
}

button:active:not(:disabled) {
    transform: scale(0.97);
}

button.suggested-action {
    background-image: linear-gradient(135deg, #2563eb 0%, #38bdf8 100%);
    border: 1px solid rgba(255, 255, 255, 0.28);
    color: #ffffff;
    font-weight: 700;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.35);
}

button.suggested-action:hover:not(:disabled) {
    filter: brightness(1.08);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.45);
}

button.suggested-action:disabled {
    background-image: none;
    background-color: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.30);
    box-shadow: none;
}

button.burn-orange {
    background-image: linear-gradient(135deg, #dc2626 0%, #f87171 100%);
    border: 1px solid rgba(255, 255, 255, 0.28);
    color: #ffffff;
    font-weight: 700;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.35);
}

button.burn-orange:hover:not(:disabled) {
    filter: brightness(1.08);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.45);
}

button.burn-orange:disabled {
    background-image: none;
    background-color: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.30);
    box-shadow: none;
}


button.destructive-action {
    background-image: linear-gradient(135deg, #e53935 0%, #ff5252 100%);
    border: 1px solid rgba(255, 255, 255, 0.22);
    color: #ffffff;
    font-weight: 700;
    box-shadow: 0 6px 18px rgba(229, 57, 53, 0.35);
}

levelbar trough {
    background-color: rgba(0, 0, 0, 0.35);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 6px;
    padding: 2px;
}

levelbar block.filled.low,
levelbar block.filled.high {
    background-image: linear-gradient(90deg, #38bdf8 0%, #60a5fa 100%);
    border-radius: 4px;
    box-shadow: 0 0 10px rgba(56, 189, 248, 0.45);
}

levelbar block.filled.full {
    background-color: #ff3b30;
}

.badge {
    background-color: rgba(56, 189, 248, 0.16);
    color: #7dd3fc;
    border: 1px solid rgba(56, 189, 248, 0.35);
    border-radius: 999px;
    padding: 2px 8px;
    font-size: 11px;
    font-weight: 700;
}


.compact-inspector {
    background-color: rgba(12, 13, 17, 0.55);
    border-left: 1px solid rgba(255, 255, 255, 0.08);
}
.compact-inspector preferencesgroup > box > box {
    margin-bottom: 4px;
}
.compact-inspector preferencesgroup title {
    font-size: 11.5px;
    opacity: 0.78;
}
.compact-inspector row {
    min-height: 36px;
    padding-top: 2px;
    padding-bottom: 2px;
}
.compact-inspector row .title {
    font-size: 12.5px;
}
.compact-inspector row .subtitle {
    font-size: 10.5px;
}


.compact-inspector scrollbar.vertical {
    margin-left: 8px;
    margin-right: 4px;
}

.hero-icon {
    color: #38bdf8;
    opacity: 0.95;
}
",
    );
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_ui(app: &Application) {
    let toasts = ToastOverlay::new();
    let drive: DriveState = Rc::new(RefCell::new(detect_optical_drive()));
    let shared_tracks: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    let stack = Stack::builder()
        .transition_type(StackTransitionType::Crossfade)
        .transition_duration(200)
        .build();

    let items: Vec<(&str, &str, &str, &str, gtk::Widget)> = vec![
        ("badge-orange", "data", "data/Icons/data-project.png", "Data Project", simple_page(&toasts, &drive, None, "folder-open-symbolic", "Data Project", "Create data CDs, DVDs, or Blu-rays.", "Burn", "Data Project gebrannt!", false)),
        ("badge-purple", "audio", "data/Icons/audio-cd.png", "Create Audio CD / DVD", simple_page(&toasts, &drive, Some(Rc::clone(&shared_tracks)), "audio-x-generic-symbolic", "Create Audio CD / DVD", "Create classic audio CDs from WAV, FLAC, or MP3.", "Audio CD burn", "Audio CD gebrannt!", false)),
        ("badge-pink", "video", "data/Icons/video-dvd.png", "Video DVD / SVCD", simple_page(&toasts, &drive, None, "camera-video-symbolic", "Video DVD / SVCD", "Create video discs from video files.", "Video-Disc burn", "Video disc burned!", false)),
        ("badge-teal", "iso_burn", "data/Icons/iso-burn.png", "ISO / CUE / TOC burn", simple_page(&toasts, &drive, None, "media-optical-symbolic", "ISO / CUE / TOC burn", "Schreibe ein Abbild direkt auf eine Disc.", "Abbild burn", "Abbild erfolgreich gebrannt!", true)),
        ("badge-blue", "rip", "data/Icons/Rip CD.svg", "Audio Rip CD", device_page(&toasts, &drive, "Audio Rip CD", "Extract audio CD tracks losslessly as FLAC or WAV.", Some("Target Format"), &["FLAC (Lossless)", "WAV (Uncompressed)"], "Rip CD Now", false, "Audio CD erfolgreich gerippt!")),
        ("badge-amber", "copy", "data/Icons/Clone disc.svg", "Copy Disc", device_page(&toasts, &drive, "Copy Disc", "Create a copy of a CD or DVD.", Some("Copy Mode"), &["Direct Copy", "Über Image-Datei"], "Copy Disc", false, "Disc erfolgreich kopiert!")),
        ("badge-cyan", "iso_create", "data/Icons/iso-create.svg", "Create ISO", iso_create_page(&toasts, &drive)),
        ("badge-red", "erase", "data/Icons/CD Earse.png", "Erase Disc (RW)", device_page(&toasts, &drive, "Erase Disc (RW)", "Erase rewritable CD-RW or DVD-RW media.", Some("Erase Method"), &["Fast Erase", "Full Erase"], "Erase Disc", true, "Disc erfolgreich gelöscht!")),
        ("badge-violet", "cover", "data/Icons/Disc Cover.svg", "Cover Designer", cover_editor::build_cover_editor(Rc::clone(&shared_tracks))),
    ];

    let sidebar_list = ListBox::builder()
        .selection_mode(SelectionMode::Single)
        .css_classes(["navigation-sidebar"])
        .vexpand(true)
        .build();

    for (_badge_cls, id, icon_name, label_text, widget) in &items {
        stack.add_named(widget, Some(id));
        let row_box = Box::builder().orientation(Orientation::Horizontal).spacing(12).margin_top(5).margin_bottom(5).margin_start(4).margin_end(6).build();
        let img: gtk::Widget = if icon_name.ends_with(".png") || icon_name.ends_with(".svg") {
            if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(*icon_name, 45, 45, true) {
                let tex = gdk::Texture::for_pixbuf(&pb);
                let img_w = Image::from_paintable(Some(&tex));
                img_w.set_pixel_size(45);
                img_w.upcast()
            } else {
                Image::builder().icon_name("folder-open-symbolic").pixel_size(20).css_classes(["nav-icon"]).build().upcast()
            }
        } else {
            Image::builder()
                .icon_name(*icon_name)
                .pixel_size(20)
                .width_request(45)
                .css_classes(["nav-icon"])
                .build()
                .upcast()
        };
        let lbl = Label::builder().label(*label_text).xalign(0.0).css_classes(["nav-label"]).build();
        row_box.append(&img);
        row_box.append(&lbl);
        let row = ListBoxRow::builder().child(&row_box).build();
        row.set_widget_name(id);
        sidebar_list.append(&row);
    }

    let content_header = HeaderBar::new();
    let content_title = adw::WindowTitle::new("Neso", "");
    content_header.set_title_widget(Some(&content_title));

    let stack_clone = stack.clone();
    sidebar_list.connect_row_selected(move |_, row| {
        if let Some(row) = row {
            let name = row.widget_name();
            stack_clone.set_visible_child_name(&name);
            if let Some(hbox) = row.child().and_then(|c| c.downcast::<Box>().ok()) {
                if let Some(_lbl) = hbox.last_child().and_then(|c| c.downcast::<Label>().ok()) {
                    // title_clone.set_title(&lbl.text());
                }
            }
        }
    });

    let sb_sync = sidebar_list.clone();
    stack.connect_visible_child_name_notify(move |st| {
        if let Some(name) = st.visible_child_name() {
            let mut idx = 0;
            while let Some(row) = sb_sync.row_at_index(idx) {
                if row.widget_name() == name {
                    if sb_sync.selected_row().as_ref() != Some(&row) {
                        sb_sync.select_row(Some(&row));
                    }
                    break;
                }
                idx += 1;
            }
        }
    });

    if let Some(first_row) = sidebar_list.row_at_index(0) {
        sidebar_list.select_row(Some(&first_row));
    }

    let eject_content = adw::ButtonContent::builder().label("Eject Disc").icon_name("media-eject-symbolic").build();
    let eject_btn = Button::builder()
        .child(&eject_content)
        .sensitive(drive.borrow().is_some())
        .margin_start(12)
        .margin_end(12)
        .margin_top(8)
        .margin_bottom(12)
        .build();
    let drive_eject = Rc::clone(&drive);
    let toasts_eject = toasts.clone();
    eject_btn.connect_clicked(move |_| {
        if let Some(d) = drive_eject.borrow().as_ref() {
            let _ = Command::new("eject").arg(&d.device).spawn();
            toasts_eject.add_toast(Toast::new("Disc wird ausgeworfen..."));
        } else {
            toasts_eject.add_toast(Toast::new("Kein optisches Drive gefunden"));
        }
    });

    let sidebar_box = Box::builder().orientation(Orientation::Vertical).build();
    sidebar_box.append(&sidebar_list);
    sidebar_box.append(&eject_btn);

    sidebar_list.set_margin_top(12);

    let sidebar_toolbar = ToolbarView::new();
    sidebar_toolbar.add_css_class("glass-sidebar");
    sidebar_toolbar.set_content(Some(&sidebar_box));

    let content_toolbar = ToolbarView::new();
    content_toolbar.add_top_bar(&content_header);
    content_toolbar.set_content(Some(&stack));

    let split_view = NavigationSplitView::builder()
        .sidebar(&NavigationPage::builder().title("Neso").child(&sidebar_toolbar).build())
        .content(&NavigationPage::builder().title("Data Project").child(&content_toolbar).build())
        .build();

    toasts.set_child(Some(&split_view));

    let window = ApplicationWindow::builder().application(app).title("Neso").default_width(1060).default_height(680).icon_name("org.neso.Neso").content(&toasts).build();
    window.present();
}
