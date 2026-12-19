mod burner;
mod drive;
mod ripper;
mod state;
mod cover_editor; // <-- NEU
mod views;

use adw::prelude::*;
use adw::{
    Application, ApplicationWindow, ColorScheme, HeaderBar, NavigationPage, NavigationSplitView,
    StyleManager, Toast, ToastOverlay, ToolbarView, ViewStack,
};
use drive::detect_optical_drive;
use gtk::{gdk, Box, Button, CssProvider, Label, ListBox, ListBoxRow, Orientation, SelectionMode};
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
    provider.load_from_string("@define-color accent_color #ff5722; @define-color accent_bg_color #ff5722; @define-color accent_fg_color #ffffff;");
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("No display"),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn build_ui(app: &Application) {
    let toasts = ToastOverlay::new();
    let drive = Rc::new(RefCell::new(detect_optical_drive()));
    let stack = ViewStack::new();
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
        ("erase", "Disc löschen (RW)", "edit-clear-all-symbolic"),
        ("cover", "Cover-Designer", "applications-graphics-symbolic"),
    ];

    for (id, title, icon) in items {
        let row_box = Box::new(Orientation::Horizontal, 12);
        row_box.set_margin_top(10);
        row_box.set_margin_bottom(10);
        row_box.set_margin_start(12);
        row_box.set_margin_end(12);
        row_box.append(&gtk::Image::from_icon_name(icon));
        row_box.append(&Label::new(Some(title)));
        let row = ListBoxRow::new();
        row.set_widget_name(id);
        row.set_child(Some(&row_box));
        sidebar_list.append(&row);
    }

    let s_clone = stack.clone();
    sidebar_list.connect_row_selected(move |_, r| {
        if let Some(r) = r { s_clone.set_visible_child_name(&r.widget_name()); }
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

    let side_bar = ToolbarView::new();
    side_bar.add_top_bar(&HeaderBar::new());
    side_bar.set_content(Some(&sidebar_list));
    side_bar.add_bottom_bar(&eject_btn);
    let side_page = NavigationPage::builder().title("Neso").child(&side_bar).build();

    let content_bar = ToolbarView::new();
    content_bar.add_top_bar(&HeaderBar::new());
    content_bar.set_content(Some(&stack));
    let content_page = NavigationPage::builder().title("Arbeitsbereich").child(&content_bar).build();

    let split = NavigationSplitView::builder().sidebar(&side_page).content(&content_page).min_sidebar_width(220.0).build();
    toasts.set_child(Some(&split));

    ApplicationWindow::builder().application(app).title("Neso").default_width(840).default_height(560).content(&toasts).build().present();
}
