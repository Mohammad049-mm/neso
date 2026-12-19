mod burner;
mod drive;
mod ripper;
mod state;
mod cover_editor; // <-- NEU
mod views;

use adw::prelude::*;
use adw::{
    Application, ApplicationWindow, ColorScheme, HeaderBar, NavigationPage, NavigationSplitView,
    StyleManager, Toast, ToastOverlay, ToolbarView,
};
use drive::detect_optical_drive;
use gtk::{gdk, Box, Button, CssProvider, Label, ListBox, ListBoxRow, Orientation, SelectionMode, Stack, StackTransitionType};
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use views::{check_drive_or_warn, device_page, iso_create_page, simple_page};

const APP_ID: &str = "org.neso.Neso";

fn main() -> adw::glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| load_css());
    app.connect_activate(build_ui);
    app.run()
}

fn load_css() {
    StyleManager::default().set_color_scheme(ColorScheme::ForceDark);
    let provider = CssProvider::new();
    provider.load_from_string("
@define-color accent_color #ff5722;
@define-color accent_bg_color #ff5722;
@define-color accent_fg_color #ffffff;

button {
    transition: all 180ms cubic-bezier(0.25, 0.46, 0.45, 0.94);
}
button:hover {
    transform: translateY(-1px);
}
button:active {
    transform: scale(0.97);
}
button.suggested-action {
    background-image: linear-gradient(135deg, #ff5722 0%, #ff784e 100%);
    box-shadow: 0 4px 14px rgba(255, 87, 34, 0.32);
    border: none;
}
button.suggested-action:hover {
    box-shadow: 0 6px 18px rgba(255, 87, 34, 0.48);
}
.navigation-sidebar row {
    border-radius: 10px;
    margin: 2px 8px;
    transition: background-color 160ms ease, transform 140ms ease;
}
.navigation-sidebar row:selected {
    background-color: rgba(255, 87, 34, 0.18);
    color: #ff8a65;
    font-weight: 600;
}
window {
    background-color: #16161a;
}
preferencesgroup > box > box.boxed-list {
    border-radius: 14px;
    border: 1px solid rgba(255, 255, 255, 0.07);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.22);
}
row.entry:focus-within {
    box-shadow: inset 0 0 0 1.5px rgba(255, 87, 34, 0.75);
image.hero-icon, .hero-icon {
    background: radial-gradient(circle, rgba(255,87,34,0.24) 0%, rgba(255,87,34,0.06) 70%);
    border: 1px solid rgba(255, 87, 34, 0.35);
    border-radius: 999px;
    padding: 18px;
    color: #ff7043;
}
levelbar block.filled.low {
    background-color: #2ec27e;
}
levelbar block.filled.high {
    background-color: #ff7800;
}
levelbar block.filled.full {
    background-color: #e01b24;
}
.sidebar-section {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: rgba(255, 255, 255, 0.45);
    margin: 12px 16px 4px 16px;
}
@keyframes sidebar-icon-pulse {
    0%   { -gtk-icon-transform: scale(1.0); }
    50%  { -gtk-icon-transform: scale(1.18); }
    100% { -gtk-icon-transform: scale(1.0); }
}
.navigation-sidebar row:selected image {
    animation: sidebar-icon-pulse 1.8s ease-in-out infinite;
    color: #ff7043;
}
.neso-badge {
    background-color: rgba(255, 87, 34, 0.2);
    color: #ff8a65;
    border: 1px solid rgba(255, 87, 34, 0.45);
    border-radius: 999px;
    padding: 2px 8px;
    font-size: 11px;
    font-weight: 700;
}
to   { -gtk-icon-transform: rotate(360deg); }
}
.hero-icon {
    background: radial-gradient(circle, rgba(255,87,34,0.22) 0%, rgba(255,87,34,0.05) 70%);
    border: 1px solid rgba(255, 87, 34, 0.3);
    border-radius: 999px;
    padding: 18px;
    color: #ff7043;
}
");
    if let Some(display) = gdk::Display::default() {
        gtk::IconTheme::for_display(&display).add_search_path("data/icons");
    }
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("No display"),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn build_ui(app: &Application) {
    let toasts = ToastOverlay::new();
    let drive = Rc::new(RefCell::new(detect_optical_drive()));
    let stack = Stack::builder().transition_type(StackTransitionType::Crossfade).transition_duration(220).build();
    let shared_tracks: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    stack.add_named(&simple_page(&toasts, &drive, None, "folder-symbolic", "Daten-Projekt", "Erstelle Daten-CDs, DVDs oder Blu-rays.", "Dateien hinzufügen", "Dateiauswahl geöffnet", false), Some("data"));
    stack.add_named(&simple_page(&toasts, &drive, Some(shared_tracks.clone()), "audio-x-generic-symbolic", "Audio-CD erstellen", "Brenne Audio-CDs aus FLAC, MP3, OGG oder WAV.", "Musiktitel hinzufügen", "Audio-Tracks hinzufügen", false), Some("audio"));
    stack.add_named(&device_page(&toasts, &drive, "Audio-CD rippen", "Extrahiere Tracks mit Fehlerkorrektur.", Some("Ziel-Codec"), &["FLAC (Verlustfrei)", "MP3 (320 kbit/s)", "AAC / M4A", "OGG Vorbis", "WAV"], "CD-Ripping starten", false, "Starte CD-Ripping..."), Some("rip"));
    stack.add_named(&simple_page(&toasts, &drive, None, "video-x-generic-symbolic", "Video-Projekt", "Erstelle Video-DVDs oder SVCDs.", "Videodateien wählen", "Video-Projekt vorbereitet", false), Some("video"));
    stack.add_named(&device_page(&toasts, &drive, "Disc kopieren (1:1)", "Kopiere CD, DVD oder Blu-ray 1:1.", None, &[], "1:1 Kopie starten", false, "Starte 1:1 Kopie..."), Some("copy"));
    stack.add_named(&simple_page(&toasts, &drive, None, "media-optical-symbolic", "Abbild brennen", "Brenne ISO-, CUE- oder TOC-Images.", "Abbild-Datei wählen", "", true), Some("image"));
    stack.add_named(&iso_create_page(&toasts, &drive), Some("iso_create"));
    stack.add_named(&device_page(&toasts, &drive, "Disc löschen (RW)", "Lösche wiederbeschreibbare Medien.", Some("Löschmodus"), &["Schnell löschen", "Vollständig löschen"], "Disc jetzt löschen", true, "Lösche Disc..."), Some("erase"));
    stack.add_named(&cover_editor::build_cover_editor(shared_tracks.clone()), Some("cover"));

    let sidebar_list = ListBox::builder().selection_mode(SelectionMode::Single).css_classes(["navigation-sidebar"]).build();
    let items = [
        ("data", "Daten-Projekt", "folder-symbolic"),
        ("audio", "Audio-CD erstellen", "audio-x-generic-symbolic"),
        ("rip", "Audio-CD rippen", "media-optical-cd-audio-symbolic"),
        ("video", "Video-DVD / SVCD", "video-x-generic-symbolic"),
        ("copy", "Disc kopieren (1:1)", "media-optical-symbolic"),
        ("image", "ISO / CUE / TOC brennen", "media-optical-symbolic"),
        ("iso_create", "ISO erstellen", "document-save-symbolic"),
        ("erase", "Disc löschen (RW)", "media-optical-erase-symbolic"),
        ("cover", "Cover-Designer", "applications-graphics-symbolic"),
    ];

    for (id, title, icon) in items {
        let row_box = Box::new(Orientation::Horizontal, 12);
        row_box.set_margin_top(10);
        row_box.set_margin_bottom(10);
        row_box.set_margin_start(12);
        row_box.set_margin_end(12);
        let sb_img = gtk::Image::from_icon_name(icon);
        if id == "copy" {
            sb_img.add_css_class("sidebar-disc-icon");
        }
        row_box.append(&sb_img);
        row_box.append(&Label::new(Some(title)));
        let row = ListBoxRow::new();
        row.set_widget_name(id);
        row.set_child(Some(&row_box));
        sidebar_list.append(&row);
    }

    let content_bar = ToolbarView::new();
    content_bar.add_top_bar(&HeaderBar::new());
    content_bar.set_content(Some(&stack));
    let content_page = NavigationPage::builder().title("Daten-Projekt").child(&content_bar).build();

    let s_clone = stack.clone();
    let cp_clone = content_page.clone();
    sidebar_list.connect_row_selected(move |_, r| {
        if let Some(r) = r { if r.widget_name().is_empty() { return; }
            let name = r.widget_name();
            s_clone.set_visible_child_name(&name);
            let nice_title = match name.as_str() {
                "data" => "Daten-Projekt",
                "audio" => "Audio-CD erstellen",
                "rip" => "Audio-CD rippen",
                "video" => "Video-DVD / SVCD",
                "copy" => "Disc kopieren (1:1)",
                "image" => "ISO / CUE / TOC brennen",
                "iso_create" => "ISO erstellen & sichern",
                "erase" => "Disc löschen (RW)",
                "cover" => "Cover-Designer",
                _ => "Arbeitsbereich",
            };
            cp_clone.set_title(nice_title);
        }
    });
    if let Some(first) = sidebar_list.row_at_index(0) { sidebar_list.select_row(Some(&first)); }

    let eject_box = Box::new(Orientation::Horizontal, 8);
    eject_box.set_halign(gtk::Align::Center);
    eject_box.append(&gtk::Image::from_icon_name("media-eject-symbolic"));
    eject_box.append(&Label::new(Some("Disc auswerfen")));

    let eject_btn = Button::builder().child(&eject_box).margin_start(12).margin_end(12).margin_top(6).margin_bottom(12).build();
    let (t_ej, d_ej) = (toasts.clone(), drive.clone());
    eject_btn.connect_clicked(move |btn| {
        if !check_drive_or_warn(btn, &d_ej) {
            return;
        }
        if let Some(ref d) = *d_ej.borrow() {
            let _ = Command::new("eject").arg(&d.device).spawn();
            t_ej.add_toast(Toast::new(&format!("Werfe {} aus...", d.model)));
        }
    });

    let side_header = HeaderBar::new();
    let badge = Label::builder().label("v0.1").css_classes(["neso-badge"]).build();
    side_header.pack_start(&badge);
    let side_bar = ToolbarView::new();
    side_bar.add_top_bar(&side_header);
    side_bar.set_content(Some(&sidebar_list));
    side_bar.add_bottom_bar(&eject_btn);
    let side_page = NavigationPage::builder().title("Neso").child(&side_bar).build();


    let split = NavigationSplitView::builder().sidebar(&side_page).content(&content_page).min_sidebar_width(220.0).build();
    toasts.set_child(Some(&split));

    ApplicationWindow::builder().application(app).title("Neso").default_width(980).default_height(640).content(&toasts).build().present();
}
