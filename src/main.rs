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
use gtk::{
    gdk, Box, Button, CssProvider, Image, Label, ListBox, ListBoxRow, Orientation, SelectionMode,
    Stack, StackTransitionType,
};
use drive::DriveState;
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use views::{device_page, iso_create_page, simple_page};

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
    provider.load_from_string(
        "
@define-color accent_color #ff642e;
@define-color accent_bg_color #ff642e;
@define-color accent_fg_color #ffffff;
@define-color window_bg_color #18171a;
@define-color view_bg_color #18171a;
@define-color headerbar_bg_color #1f1e22;
@define-color card_bg_color #232126;

button {
    transition: all 180ms cubic-bezier(0.25, 0.46, 0.45, 0.94);
}
button:hover:not(:disabled) {
    transform: translateY(-1px);
}
button:active:not(:disabled) {
    transform: scale(0.97);
}
button.suggested-action {
    background-image: linear-gradient(135deg, #ff642e 0%, #ff8547 100%);
    color: #ffffff;
    font-weight: 700;
    box-shadow: 0 4px 14px rgba(255, 100, 46, 0.28);
}
button.suggested-action:disabled {
    background-image: none;
    background-color: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.35);
    box-shadow: none;
}
levelbar block.filled.low,
levelbar block.filled.high {
    background-color: #ff642e;
}
levelbar block.filled.full {
    background-color: #ff3b30;
}
.sidebar-section {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: rgba(255, 255, 255, 0.42);
    margin: 12px 16px 4px 16px;
}
@keyframes sidebar-icon-pulse {
    0%   { -gtk-icon-transform: scale(1.0); }
    50%  { -gtk-icon-transform: scale(1.15); }
    100% { -gtk-icon-transform: scale(1.0); }
}
.navigation-sidebar row {
    border-radius: 10px;
    margin: 2px 10px;
    padding: 2px 4px;
    transition: all 150ms ease;
}
.navigation-sidebar row:hover:not(:selected) {
    background-color: rgba(255, 255, 255, 0.05);
}
.navigation-sidebar row:selected {
    background-color: rgba(255, 100, 46, 0.14);
}
.nav-icon {
    color: rgba(255, 255, 255, 0.62);
    transition: color 150ms ease;
}
.navigation-sidebar row:selected .nav-icon {
    color: #ff642e;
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
.badge {
    background-color: rgba(255, 100, 46, 0.16);
    color: #ff8a5c;
    border: 1px solid rgba(255, 100, 46, 0.35);
    border-radius: 999px;
    padding: 2px 8px;
    font-size: 11px;
    font-weight: 700;
}
@keyframes spin {
    from { -gtk-icon-transform: rotate(0deg); }
    to   { -gtk-icon-transform: rotate(360deg); }
}
.hero-icon {
    color: #ff642e;
    opacity: 0.9;
}
preferencesgroup > box > list {
    border-radius: 14px;
    border: 1px solid rgba(255, 255, 255, 0.07);
}
button.destructive-action {
    background-image: linear-gradient(135deg, #e53935 0%, #ff5252 100%);
    color: #ffffff;
    font-weight: 700;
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
        ("badge-orange", "data", "data/Icons/data-project.png", "Daten-Projekt", simple_page(&toasts, &drive, None, "folder-open-symbolic", "Daten-Projekt", "Erstelle Daten-CDs, DVDs oder Blu-rays.", "Projekt jetzt brennen", "Daten-Projekt gebrannt!", false)),
        ("badge-purple", "audio", "data/Icons/audio-cd.png", "Audio-CD erstellen", simple_page(&toasts, &drive, Some(Rc::clone(&shared_tracks)), "audio-x-generic-symbolic", "Audio-CD erstellen", "Erstelle klassische Audio-CDs aus WAV, FLAC oder MP3.", "Audio-CD brennen", "Audio-CD gebrannt!", false)),
        ("badge-pink", "video", "data/Icons/video-dvd.png", "Video-DVD / SVCD", simple_page(&toasts, &drive, None, "camera-video-symbolic", "Video-DVD / SVCD", "Erstelle Video-Discs aus Videodateien.", "Video-Disc brennen", "Video-Disc gebrannt!", false)),
        ("badge-teal", "iso_burn", "data/Icons/iso-burn.png", "ISO / CUE / TOC brennen", simple_page(&toasts, &drive, None, "media-optical-symbolic", "ISO / CUE / TOC brennen", "Schreibe ein Abbild direkt auf eine Disc.", "Abbild brennen", "Abbild erfolgreich gebrannt!", true)),
        ("badge-blue", "rip", "audio-headphones-symbolic", "Audio-CD rippen", device_page(&toasts, &drive, "Audio-CD rippen", "Lies Audio-CDs verlustfrei als FLAC oder WAV aus.", Some("Zielformat"), &["FLAC (Verlustfrei)", "WAV (Unkomprimiert)"], "CD jetzt rippen", false, "Audio-CD erfolgreich gerippt!")),
        ("badge-amber", "copy", "edit-copy-symbolic", "Disc kopieren", device_page(&toasts, &drive, "Disc kopieren", "Erstelle eine 1:1-Kopie einer CD oder DVD.", Some("Kopiermodus"), &["Direktkopie", "Über Image-Datei"], "Disc kopieren", false, "Disc erfolgreich kopiert!")),
        ("badge-cyan", "iso_create", "data/Icons/iso-create.png", "ISO erstellen", iso_create_page(&toasts, &drive)),
        ("badge-red", "erase", "data/Icons/erase-disc.png", "Disc löschen (RW)", device_page(&toasts, &drive, "Disc löschen (RW)", "Lösche wiederbeschreibbare CD-RW oder DVD-RW Medien.", Some("Löschmethode"), &["Schnell löschen", "Vollständig löschen"], "Disc löschen", true, "Disc erfolgreich gelöscht!")),
        ("badge-violet", "cover", "applications-graphics-symbolic", "Cover-Designer", cover_editor::build_cover_editor(Rc::clone(&shared_tracks))),
    ];

    let sidebar_list = ListBox::builder()
        .selection_mode(SelectionMode::Single)
        .css_classes(["navigation-sidebar"])
        .vexpand(true)
        .build();

    for (_badge_cls, id, icon_name, label_text, widget) in &items {
        stack.add_named(widget, Some(id));
        let row_box = Box::builder().orientation(Orientation::Horizontal).spacing(12).margin_top(5).margin_bottom(5).margin_start(4).margin_end(6).build();
        let img: gtk::Widget = if icon_name.ends_with(".png") {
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
    let content_title = adw::WindowTitle::new("Daten-Projekt", "");
    content_header.set_title_widget(Some(&content_title));

    let stack_clone = stack.clone();
    let title_clone = content_title.clone();
    sidebar_list.connect_row_selected(move |_, row| {
        if let Some(row) = row {
            let name = row.widget_name();
            stack_clone.set_visible_child_name(&name);
            if let Some(hbox) = row.child().and_then(|c| c.downcast::<Box>().ok()) {
                if let Some(lbl) = hbox.last_child().and_then(|c| c.downcast::<Label>().ok()) {
                    title_clone.set_title(&lbl.text());
                }
            }
        }
    });

    if let Some(first_row) = sidebar_list.row_at_index(0) {
        sidebar_list.select_row(Some(&first_row));
    }

    let eject_content = adw::ButtonContent::builder().label("Disc auswerfen").icon_name("media-eject-symbolic").build();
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
            toasts_eject.add_toast(Toast::new("Kein optisches Laufwerk gefunden"));
        }
    });

    let sidebar_box = Box::builder().orientation(Orientation::Vertical).build();
    sidebar_box.append(&sidebar_list);
    sidebar_box.append(&eject_btn);

    let sidebar_header = HeaderBar::new();
    let brand_lbl = Label::builder().label("Neso").css_classes(["title-4"]).build();
    sidebar_header.set_title_widget(Some(&brand_lbl));

    let sidebar_toolbar = ToolbarView::new();
    sidebar_toolbar.add_top_bar(&sidebar_header);
    sidebar_toolbar.set_content(Some(&sidebar_box));

    let content_toolbar = ToolbarView::new();
    content_toolbar.add_top_bar(&content_header);
    content_toolbar.set_content(Some(&stack));

    let split_view = NavigationSplitView::builder()
        .sidebar(&NavigationPage::builder().title("Neso").child(&sidebar_toolbar).build())
        .content(&NavigationPage::builder().title("Daten-Projekt").child(&content_toolbar).build())
        .build();

    toasts.set_child(Some(&split_view));

    let window = ApplicationWindow::builder().application(app).title("Neso").default_width(1060).default_height(680).icon_name("org.neso.Neso").content(&toasts).build();
    window.present();
}
