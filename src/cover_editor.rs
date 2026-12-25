use std::cell::RefCell;
use std::f64::consts::{FRAC_PI_2, PI};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::cairo;
use gtk::gdk;
use gtk::gdk_pixbuf::Pixbuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CoverTab {
    Booklet,
    Inlay,
    Disc,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectedItem {
    None,
    Title,
    Artist,
    Tracks,
    Image,
}

#[derive(Clone, Debug)]
pub struct CoverState {
    pub active_tab: CoverTab,
    pub selected: SelectedItem,
    pub title: String,
    pub artist: String,
    pub tracks: String,
    pub title_pos: (f64, f64),
    pub artist_pos: (f64, f64),
    pub tracks_pos: (f64, f64),
    pub img_pos: (f64, f64),
    pub img_scale: f64,
    pub title_size_mm: f64,
    pub curved_disc_text: bool,
    pub show_crop_marks: bool,
    pub bg_color: (f64, f64, f64),
    pub text_color: (f64, f64, f64),
    pub image_path: Option<PathBuf>,
}

impl Default for CoverState {
    fn default() -> Self {
        Self {
            active_tab: CoverTab::Booklet,
            selected: SelectedItem::Title,
            title: "Example".to_string(),
            artist: "Various Artists".to_string(),
            tracks: "01. Intro (01:42)\n02. Nachtfahrt (03:58)\n03. Horizont (04:15)\n04. Sommerregen (03:21)".to_string(),
            title_pos: (10.0, 14.0),
            artist_pos: (10.0, 28.0),
            tracks_pos: (14.0, 24.0),
            img_pos: (0.0, 0.0),
            img_scale: 1.0,
            title_size_mm: 6.0,
            curved_disc_text: true,
            show_crop_marks: true,
            bg_color: (0.11, 0.11, 0.13),
            text_color: (1.0, 1.0, 1.0),
            image_path: None,
        }
    }
}

pub fn build_cover_editor(shared_tracks: Rc<RefCell<Vec<String>>>) -> gtk::Widget {
    let state = Rc::new(RefCell::new(CoverState::default()));
    let drag_start = Rc::new(RefCell::new((0.0_f64, 0.0_f64)));
    let transform = Rc::new(RefCell::new((0.0_f64, 0.0_f64, 1.0_f64)));

    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);

    let left_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    left_box.set_hexpand(true);
    left_box.set_halign(gtk::Align::Center);
    left_box.set_vexpand(true);
    left_box.set_margin_top(14);
    left_box.set_margin_bottom(14);
    left_box.set_margin_start(16);
    left_box.set_margin_end(16);

    let top_bar = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    top_bar.set_halign(gtk::Align::Center);

    let tab_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    tab_bar.add_css_class("linked");

    let btn_booklet = gtk::ToggleButton::with_label("Booklet (120×120)");
    let btn_inlay = gtk::ToggleButton::with_label("Inlay + Rücken (150×118)");
    let btn_disc = gtk::ToggleButton::with_label("Disk-Label (Ø 116)");
    btn_inlay.set_group(Some(&btn_booklet));
    btn_disc.set_group(Some(&btn_booklet));
    btn_booklet.set_active(true);

    tab_bar.append(&btn_booklet);
    tab_bar.append(&btn_inlay);
    tab_bar.append(&btn_disc);
    top_bar.append(&tab_bar);

    let btn_reset = gtk::Button::from_icon_name("view-refresh-symbolic");
    btn_reset.set_tooltip_text(Some("Positionen zurücksetzen"));
    top_bar.append(&btn_reset);
    left_box.append(&top_bar);

    let hint = gtk::Label::new(Some("Tipp: Texte oder Bild direkt auf dem Cover anklicken & verschieben"));
    hint.add_css_class("dim-label");
    hint.add_css_class("caption");
    left_box.append(&hint);

    let drawing_area = gtk::DrawingArea::new();
    drawing_area.set_hexpand(true);
    drawing_area.set_vexpand(true);

    {
        let st = state.clone();
        let tf = transform.clone();
        drawing_area.set_draw_func(move |_area, cr, width, height| {
            let s = st.borrow();
            let (doc_w, doc_h) = dimensions_mm(s.active_tab);
            let pad = 36.0;
            let scale = ((width as f64 - pad * 2.0).max(50.0) / doc_w)
                .min((height as f64 - pad * 2.0).max(50.0) / doc_h);
            let ox = (width as f64 - doc_w * scale) / 2.0;
            let oy = (height as f64 - doc_h * scale) / 2.0;
            *tf.borrow_mut() = (ox, oy, scale);

            cr.set_source_rgba(0.0, 0.0, 0.0, 0.40);
            if s.active_tab == CoverTab::Disc {
                let r = (doc_w * scale) / 2.0;
                cr.arc(ox + r + 3.0, oy + r + 4.0, r, 0.0, 2.0 * PI);
            } else {
                cr.rectangle(ox + 4.0, oy + 4.0, doc_w * scale, doc_h * scale);
            }
            let _ = cr.fill();

            cr.translate(ox, oy);
            cr.scale(scale, scale);
            draw_cover_mm(cr, &s, true);
        });
    }

    {
        let click = gtk::GestureClick::new();
        let st = state.clone();
        let tf = transform.clone();
        let da = drawing_area.clone();
        click.connect_pressed(move |_, _, x, y| {
            let (ox, oy, scale) = *tf.borrow();
            let mut s = st.borrow_mut();
            s.selected = hit_test(&s, (x - ox) / scale, (y - oy) / scale);
            da.queue_draw();
        });
        drawing_area.add_controller(click);
    }

    {
        let drag = gtk::GestureDrag::new();
        let st = state.clone();
        let tf = transform.clone();
        let sp = drag_start.clone();
        let da = drawing_area.clone();
        drag.connect_drag_begin(move |_, x, y| {
            let (ox, oy, scale) = *tf.borrow();
            let mut s = st.borrow_mut();
            let hit = hit_test(&s, (x - ox) / scale, (y - oy) / scale);
            if hit != SelectedItem::None {
                s.selected = hit;
            }
            *sp.borrow_mut() = match s.selected {
                SelectedItem::Title => s.title_pos,
                SelectedItem::Artist => s.artist_pos,
                SelectedItem::Tracks => s.tracks_pos,
                SelectedItem::Image => s.img_pos,
                SelectedItem::None => (0.0, 0.0),
            };
            da.queue_draw();
        });

        let st2 = state.clone();
        let tf2 = transform.clone();
        let sp2 = drag_start.clone();
        let da2 = drawing_area.clone();
        drag.connect_drag_update(move |_, dx, dy| {
            let (_, _, scale) = *tf2.borrow();
            let (sx, sy) = *sp2.borrow();
            let (nx, ny) = (sx + dx / scale, sy + dy / scale);
            let mut s = st2.borrow_mut();
            match s.selected {
                SelectedItem::Title => s.title_pos = (nx, ny),
                SelectedItem::Artist => s.artist_pos = (nx, ny),
                SelectedItem::Tracks => s.tracks_pos = (nx, ny),
                SelectedItem::Image => s.img_pos = (nx, ny),
                SelectedItem::None => {}
            }
            da2.queue_draw();
        });
        drawing_area.add_controller(drag);
    }

    left_box.set_hexpand(true);
    left_box.set_halign(gtk::Align::Center);
    left_box.append(&drawing_area);
    root.append(&left_box);
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_width_request(330);
    scroll.set_hexpand(false);
    scroll.add_css_class("compact-inspector");
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_overlay_scrolling(false);

    let controls = gtk::Box::new(gtk::Orientation::Vertical, 6);
    controls.set_margin_top(8);
    controls.set_margin_bottom(10);
    controls.set_margin_start(6);
    controls.set_margin_end(8);

    let group_meta = adw::PreferencesGroup::new();
    group_meta.set_title("Texte &amp; Beschriftung");
    let entry_title = adw::EntryRow::new();
    entry_title.set_title("Album-Titel (auch Seitenrücken)");
    entry_title.set_text(&state.borrow().title);
    let entry_artist = adw::EntryRow::new();
    entry_artist.set_title("Interpret / Untertitel");
    entry_artist.set_text(&state.borrow().artist);
    group_meta.add(&entry_title);
    group_meta.add(&entry_artist);
    controls.append(&group_meta);

    let group_nero = adw::PreferencesGroup::new();
    group_nero.set_title("Studio-Werkzeuge");

    let row_size = adw::ActionRow::new();
    row_size.set_title("Titel-Schriftgröße (mm)");
    let spin_size = gtk::SpinButton::with_range(2.5, 16.0, 0.5);
    spin_size.set_value(state.borrow().title_size_mm);
    spin_size.set_valign(gtk::Align::Center);
    row_size.add_suffix(&spin_size);
    group_nero.add(&row_size);

    let row_curved = adw::SwitchRow::new();
    row_curved.set_title("Gebogener Text auf Disk");
    row_curved.set_subtitle("Titel entlang des CD-Rands krümmen");
    row_curved.set_active(state.borrow().curved_disc_text);
    group_nero.add(&row_curved);

    let row_crop = adw::SwitchRow::new();
    row_crop.set_title("Schnittmarken drucken");
    row_crop.set_subtitle("Hilfslinien für die Schere auf DIN A4");
    row_crop.set_active(state.borrow().show_crop_marks);
    group_nero.add(&row_crop);

    let row_all_a4 = adw::SwitchRow::new();
    row_all_a4.set_title("Komplett-Druck auf DIN A4");
    row_all_a4.set_subtitle("Booklet + Inlay zusammen auf 1 Blatt drucken");
    row_all_a4.set_active(true);
    group_nero.add(&row_all_a4);
    controls.append(&group_nero);

    let group_style = adw::PreferencesGroup::new();
    group_style.set_title("Design &amp; Hintergrund");

    let preset_row = adw::ComboRow::new();
    preset_row.set_title("Design-Vorlage");
    let presets = gtk::StringList::new(&[
        "Studio Dark (Standard)",
        "Nero Classic Rot",
        "Minimal Weiß (Druckersparend)",
        "Midnight Gold",
        "Orange",
    ]);
    preset_row.set_model(Some(&presets));
    group_style.add(&preset_row);

    let color_row = adw::ActionRow::new();
    color_row.set_title("Hintergrund- &amp; Textfarbe");
    let bg_btn = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()));
    bg_btn.set_rgba(&gdk::RGBA::new(0.11, 0.11, 0.13, 1.0));
    bg_btn.set_valign(gtk::Align::Center);
    let fg_btn = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()));
    fg_btn.set_rgba(&gdk::RGBA::new(1.0, 1.0, 1.0, 1.0));
    fg_btn.set_valign(gtk::Align::Center);
    let color_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    color_box.append(&bg_btn);
    color_box.append(&fg_btn);
    color_row.add_suffix(&color_box);
    group_style.add(&color_row);

    let img_row = adw::ActionRow::new();
    img_row.set_title("Cover-Grafik");
    let btn_pick_img = gtk::Button::with_label("Bild…");
    btn_pick_img.set_valign(gtk::Align::Center);
    let btn_clear_img = gtk::Button::from_icon_name("edit-delete-symbolic");
    btn_clear_img.set_valign(gtk::Align::Center);
    let img_btns = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    img_btns.append(&btn_pick_img);
    img_btns.append(&btn_clear_img);
    img_row.add_suffix(&img_btns);
    group_style.add(&img_row);

    let zoom_row = adw::ActionRow::new();
    zoom_row.set_title("Bild-Zoom (%)");
    let spin_zoom = gtk::SpinButton::with_range(20.0, 300.0, 10.0);
    spin_zoom.set_value(100.0);
    spin_zoom.set_valign(gtk::Align::Center);
    zoom_row.add_suffix(&spin_zoom);
    group_style.add(&zoom_row);
    controls.append(&group_style);

    let track_header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let lbl_tracks = gtk::Label::new(Some("Trackliste (Inlay)"));
    lbl_tracks.set_halign(gtk::Align::Start);
    lbl_tracks.set_hexpand(true);
    lbl_tracks.add_css_class("heading");
    let btn_import_tracks = gtk::Button::with_label("Aus Audio-CD");
    btn_import_tracks.set_icon_name("audio-x-generic-symbolic");
    btn_import_tracks.set_tooltip_text(Some("Aktuelle Musiktitel aus 'Audio-CD erstellen' übernehmen"));
    track_header.append(&lbl_tracks);
    track_header.append(&btn_import_tracks);
    lbl_tracks.set_halign(gtk::Align::Start);
    lbl_tracks.add_css_class("heading");
    controls.append(&track_header);

    let track_view = gtk::TextView::new();
    track_view.set_height_request(120);
    track_view.set_top_margin(8);
    track_view.set_bottom_margin(8);
    track_view.set_left_margin(8);
    track_view.set_right_margin(8);
    track_view.buffer().set_text(&state.borrow().tracks);

    let track_frame = gtk::Frame::new(None);
    track_frame.set_child(Some(&track_view));
    controls.append(&track_frame);

    {
        let st = state.clone();
        let da = drawing_area.clone();
        let tv = track_view.clone();
        let tracks_src = shared_tracks.clone();
        btn_import_tracks.connect_clicked(move |_| {
            let list = tracks_src.borrow();
            if !list.is_empty() {
                let joined = list.join("\n");
                tv.buffer().set_text(&joined);
                let mut s = st.borrow_mut();
                s.tracks = joined;
                s.active_tab = CoverTab::Inlay;
                da.queue_draw();
            }
        });
    }
    let btn_print = gtk::Button::with_label("Drucken / Als PDF speichern");
    btn_print.add_css_class("suggested-action");
    btn_print.add_css_class("pill");
    


    {
        let (st, da, bg_b, fg_b, sp_s) = (
            state.clone(),
            drawing_area.clone(),
            bg_btn.clone(),
            fg_btn.clone(),
            spin_size.clone(),
        );
        preset_row.connect_selected_notify(move |row| {
            let (bg, fg, size, title_p, artist_p) = match row.selected() {
                0 => ((0.11, 0.11, 0.13), (1.0, 1.0, 1.0), 6.0, (10.0, 14.0), (10.0, 28.0)),
                1 => ((0.52, 0.06, 0.08), (1.0, 0.96, 0.92), 6.5, (10.0, 15.0), (10.0, 30.0)),
                2 => ((0.98, 0.98, 0.98), (0.08, 0.08, 0.10), 5.5, (12.0, 16.0), (12.0, 28.0)),
                3 => ((0.06, 0.10, 0.22), (0.96, 0.80, 0.32), 6.5, (10.0, 16.0), (10.0, 31.0)),
                _ => ((0.07, 0.07, 0.08), (1.0, 0.34, 0.13), 7.5, (10.0, 14.0), (10.0, 32.0)),
            };
            {
                let mut s = st.borrow_mut();
                s.bg_color = bg;
                s.text_color = fg;
                s.title_size_mm = size;
                s.title_pos = title_p;
                s.artist_pos = artist_p;
            }
            bg_b.set_rgba(&gdk::RGBA::new(bg.0 as f32, bg.1 as f32, bg.2 as f32, 1.0));
            fg_b.set_rgba(&gdk::RGBA::new(fg.0 as f32, fg.1 as f32, fg.2 as f32, 1.0));
            sp_s.set_value(size);
            da.queue_draw();
        });
    }

    scroll.set_child(Some(&controls));
    let right_panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    right_panel.add_css_class("compact-inspector");
    scroll.remove_css_class("compact-inspector");
    scroll.set_vexpand(true);
    btn_print.set_margin_start(12);
    btn_print.set_margin_end(12);
    btn_print.set_margin_top(8);
    btn_print.set_margin_bottom(12);
    right_panel.append(&scroll);
    right_panel.append(&btn_print);
    root.append(&right_panel);

    {
        let (st, da) = (state.clone(), drawing_area.clone());
        btn_booklet.connect_toggled(move |b| if b.is_active() { st.borrow_mut().active_tab = CoverTab::Booklet; da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        btn_inlay.connect_toggled(move |b| if b.is_active() { st.borrow_mut().active_tab = CoverTab::Inlay; da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        btn_disc.connect_toggled(move |b| if b.is_active() { st.borrow_mut().active_tab = CoverTab::Disc; da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        btn_reset.connect_clicked(move |_| {
            let mut s = st.borrow_mut();
            s.title_pos = (10.0, 14.0);
            s.artist_pos = (10.0, 28.0);
            s.tracks_pos = (14.0, 24.0);
            s.img_pos = (0.0, 0.0);
            s.img_scale = 1.0;
            da.queue_draw();
        });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        entry_title.connect_changed(move |e| { st.borrow_mut().title = e.text().to_string(); da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        entry_artist.connect_changed(move |e| { st.borrow_mut().artist = e.text().to_string(); da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        spin_size.connect_value_changed(move |sp| { st.borrow_mut().title_size_mm = sp.value(); da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        row_curved.connect_active_notify(move |sw| { st.borrow_mut().curved_disc_text = sw.is_active(); da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        row_crop.connect_active_notify(move |sw| { st.borrow_mut().show_crop_marks = sw.is_active(); da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        bg_btn.connect_rgba_notify(move |b| { let c = b.rgba(); st.borrow_mut().bg_color = (c.red() as f64, c.green() as f64, c.blue() as f64); da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        fg_btn.connect_rgba_notify(move |b| { let c = b.rgba(); st.borrow_mut().text_color = (c.red() as f64, c.green() as f64, c.blue() as f64); da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        spin_zoom.connect_value_changed(move |sp| { st.borrow_mut().img_scale = sp.value() / 100.0; da.queue_draw(); });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        track_view.buffer().connect_changed(move |buf| {
            st.borrow_mut().tracks = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
            da.queue_draw();
        });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        btn_pick_img.connect_clicked(move |btn| {
            let dialog = gtk::FileDialog::new();
            dialog.set_title("Cover-Bild auswählen");
            let filter = gtk::FileFilter::new();
            filter.add_pixbuf_formats();
            filter.set_name(Some("Bilder"));
            let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            dialog.set_filters(Some(&filters));
            let (st_in, da_in) = (st.clone(), da.clone());
            let parent = btn.root().and_downcast::<gtk::Window>();
            dialog.open(parent.as_ref(), None::<&gtk::gio::Cancellable>, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        let mut s = st_in.borrow_mut();
                        s.image_path = Some(path);
                        s.selected = SelectedItem::Image;
                        da_in.queue_draw();
                    }
                }
            });
        });
    }
    {
        let (st, da) = (state.clone(), drawing_area.clone());
        btn_clear_img.connect_clicked(move |_| { st.borrow_mut().image_path = None; da.queue_draw(); });
    }
    {
        let st = state.clone();
        btn_print.connect_clicked(move |btn| {
            let snapshot = st.borrow().clone();
            let op = gtk::PrintOperation::new();
            op.set_n_pages(1);
            op.set_unit(gtk::Unit::Mm);
            let print_both = row_all_a4.is_active();
            op.connect_draw_page(move |_op, ctx, _page| {
                let cr = ctx.cairo_context();
                if print_both {
                    // 1. Oben: Front-Booklet (120 x 120 mm)
                    let mut front = snapshot.clone();
                    front.active_tab = CoverTab::Booklet;
                    let _ = cr.save();
                    cr.translate(30.0, 15.0);
                    draw_cover_mm(&cr, &front, false);
                    if front.show_crop_marks {
                        draw_crop_marks(&cr, 120.0, 120.0);
                    }
                    let _ = cr.restore();

                    // 2. Unten: Back-Inlay (150 x 118 mm)
                    let mut back = snapshot.clone();
                    back.active_tab = CoverTab::Inlay;
                    let _ = cr.save();
                    cr.translate(30.0, 152.0);
                    draw_cover_mm(&cr, &back, false);
                    if back.show_crop_marks {
                        draw_crop_marks(&cr, 150.0, 118.0);
                    }
                    let _ = cr.restore();
                } else {
                    cr.translate(25.0, 25.0);
                    draw_cover_mm(&cr, &snapshot, false);
                    if snapshot.show_crop_marks {
                        let (w, h) = dimensions_mm(snapshot.active_tab);
                        draw_crop_marks(&cr, w, h);
                    }
                }
            });
            let parent = btn.root().and_downcast::<gtk::Window>();
            let _ = op.run(gtk::PrintOperationAction::PrintDialog, parent.as_ref());
        });
    }

    let footer_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    footer_box.set_margin_top(10);
    footer_box.set_margin_bottom(12);
    footer_box.set_margin_start(14);
    footer_box.set_margin_end(14);
    btn_print.set_hexpand(true);
    btn_print.unparent();
    footer_box.append(&btn_print);
    if let Some(parent) = scroll.parent().and_then(|p| p.downcast::<gtk::Box>().ok()) {
        parent.append(&footer_box);
    }

    root.upcast()
}

fn dimensions_mm(tab: CoverTab) -> (f64, f64) {
    match tab {
        CoverTab::Booklet => (120.0, 120.0),
        CoverTab::Inlay => (150.0, 118.0),
        CoverTab::Disc => (116.0, 116.0),
    }
}

fn hit_test(st: &CoverState, mx: f64, my: f64) -> SelectedItem {
    let (tx, ty) = st.title_pos;
    if mx >= tx - 4.0 && mx <= tx + 95.0 && my >= ty - 4.0 && my <= ty + 16.0 {
        return SelectedItem::Title;
    }
    let (ax, ay) = st.artist_pos;
    if mx >= ax - 4.0 && mx <= ax + 95.0 && my >= ay - 4.0 && my <= ay + 14.0 {
        return SelectedItem::Artist;
    }
    if st.active_tab == CoverTab::Inlay {
        let (rx, ry) = st.tracks_pos;
        if mx >= rx - 4.0 && mx <= rx + 115.0 && my >= ry - 4.0 && my <= ry + 80.0 {
            return SelectedItem::Tracks;
        }
    }
    if st.image_path.is_some() {
        return SelectedItem::Image;
    }
    SelectedItem::None
}

fn draw_cover_mm(cr: &cairo::Context, st: &CoverState, interactive: bool) {
    let (w, h) = dimensions_mm(st.active_tab);
    let _ = cr.save();

    if st.active_tab == CoverTab::Disc {
        let c = 58.0;

        cr.new_sub_path();
        cr.arc(c, c, 58.0, 0.0, 2.0 * PI);
        cr.new_sub_path();
        cr.arc_negative(c, c, 7.5, 2.0 * PI, 0.0);
        cr.clip();
    }

    let (r, g, b) = st.bg_color;
    cr.set_source_rgb(r, g, b);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.fill();

    // Moderner Studio-Lichtverlauf (diagonaler Glanz)
    let grad = cairo::LinearGradient::new(0.0, 0.0, w, h);
    grad.add_color_stop_rgba(0.0, 0.22, 0.74, 0.97, 0.14);
    grad.add_color_stop_rgba(0.45, 1.0, 1.0, 1.0, 0.03);
    grad.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.28);
    let _ = cr.set_source(&grad);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.fill();

    if let Some(ref path) = st.image_path {
        if let Ok(pixbuf) = Pixbuf::from_file(path) {
            let pw = pixbuf.width() as f64;
            let ph = pixbuf.height() as f64;
            let base_scale = (w / pw).max(h / ph) * st.img_scale;
            let _ = cr.save();
            cr.translate(st.img_pos.0, st.img_pos.1);
            cr.scale(base_scale, base_scale);
            cr.set_source_pixbuf(&pixbuf, 0.0, 0.0);
            let _ = cr.paint_with_alpha(0.88);
            let _ = cr.restore();
        }
    }

    let (tr, tg, tb) = st.text_color;
    let title_font = format!("Sans Bold {:.1}", st.title_size_mm);

    match st.active_tab {
        CoverTab::Booklet => {
            // Moderner Studio-Innenrahmen
            cr.set_source_rgba(tr, tg, tb, 0.14);
            cr.set_line_width(0.25);
            cr.rectangle(5.0, 5.0, w - 10.0, h - 10.0);
            let _ = cr.stroke();

            // Feine Akzent-Linie links neben dem Titel
            cr.set_source_rgba(0.22, 0.74, 0.97, 0.9);
            cr.rectangle(st.title_pos.0, st.title_pos.1 - 3.5, 14.0, 0.7);
            let _ = cr.fill();

            cr.set_source_rgb(tr, tg, tb);
            draw_text_block(cr, &st.title, st.title_pos.0, st.title_pos.1, w - 18.0, &title_font);

            cr.set_source_rgba(tr, tg, tb, 0.75);
            draw_text_block(cr, &st.artist, st.artist_pos.0, st.artist_pos.1, w - 18.0, "Sans 3.6");

            // Dezentes Studio-Badge unten
            cr.set_source_rgba(tr, tg, tb, 0.42);
            draw_text_block(cr, "COMPACT DISC  •  STUDIO EDITION", 8.0, h - 11.0, w - 16.0, "Sans Bold 2.1");

            if interactive { draw_selection_box(cr, st); }
        }
        CoverTab::Inlay => {
            // Linker & Rechter Seitenrücken (Spines je 6 mm) plastisch absetzen
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.25);
            cr.rectangle(0.0, 0.0, 6.0, h);
            cr.rectangle(w - 6.0, 0.0, 6.0, h);
            let _ = cr.fill();

            // Feine Falz-Schattenlinien
            cr.set_source_rgba(0.22, 0.74, 0.97, 0.35);
            cr.set_line_width(0.25);
            cr.move_to(6.0, 0.0);
            cr.line_to(6.0, h);
            cr.move_to(w - 6.0, 0.0);
            cr.line_to(w - 6.0, h);
            let _ = cr.stroke();

            // Artist-Zeile oberhalb des Titels + Studio-Akzentlinie
            cr.set_source_rgba(0.22, 0.74, 0.97, 0.95);
            draw_text_block(cr, &st.artist.to_uppercase(), st.title_pos.0, (st.title_pos.1 - 4.5).max(6.0), w - 26.0, "Sans Bold 2.5");

            cr.set_source_rgb(tr, tg, tb);
            draw_text_block(cr, &st.title, st.title_pos.0, st.title_pos.1, w - 26.0, &title_font);

            // Horizontale Trennlinie unter dem Kopfbereich
            let line_y = st.tracks_pos.1 - 3.5;
            cr.set_source_rgba(tr, tg, tb, 0.16);
            cr.set_line_width(0.25);
            cr.move_to(st.tracks_pos.0, line_y);
            cr.line_to(w - 13.0, line_y);
            let _ = cr.stroke();

            // Trackliste
            cr.set_source_rgba(tr, tg, tb, 0.92);
            draw_tracklist_smart(cr, &st.tracks, st.tracks_pos.0, st.tracks_pos.1, w - 26.0);

            // Footer-Leiste: Studio Master Info + Moderner Barcode-Block unten rechts
            cr.set_source_rgba(tr, tg, tb, 0.45);
            draw_text_block(cr, "DIGITAL AUDIO  •  24-BIT STUDIO MASTER", 13.0, h - 10.5, 95.0, "Sans Bold 2.0");

            // Minimalistischer Barcode unten rechts
            let bx = w - 31.0;
            let by = h - 14.0;
            cr.set_source_rgba(tr, tg, tb, 0.85);
            cr.rectangle(bx, by, 18.0, 7.5);
            let _ = cr.fill();
            cr.set_source_rgb(r, g, b);
            for (offset, bw) in [(1.2, 0.5), (2.3, 0.9), (4.0, 0.4), (5.2, 1.1), (7.1, 0.5), (8.4, 0.8), (10.0, 0.4), (11.2, 1.0), (13.0, 0.6), (14.4, 0.9), (16.0, 0.5)] {
                cr.rectangle(bx + offset, by + 0.8, bw, 5.9);
            }
            let _ = cr.fill();

            // Linker Spine-Text
            cr.set_source_rgb(tr, tg, tb);
            let _ = cr.save();
            cr.translate(4.3, h - 6.0);
            cr.rotate(-FRAC_PI_2);
            draw_text_block(cr, &format!("{}  —  {}", st.artist, st.title), 0.0, 0.0, h - 14.0, "Sans Bold 2.5");
            let _ = cr.restore();

            // Rechter Spine-Text
            let _ = cr.save();
            cr.translate(w - 4.3, 6.0);
            cr.rotate(FRAC_PI_2);
            draw_text_block(cr, &format!("{}  —  {}", st.artist, st.title), 0.0, 0.0, h - 14.0, "Sans Bold 2.5");
            let _ = cr.restore();

            if interactive { draw_selection_box(cr, st); }
        }
        CoverTab::Disc => {
            // Realistischer Studio-Lichtkegel (CD-Glanz)
            let shine = cairo::LinearGradient::new(0.0, 116.0, 116.0, 0.0);
            shine.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.0);
            shine.add_color_stop_rgba(0.42, 0.22, 0.74, 0.97, 0.09);
            shine.add_color_stop_rgba(0.50, 1.0, 1.0, 1.0, 0.14);
            shine.add_color_stop_rgba(0.58, 0.56, 0.83, 0.98, 0.08);
            shine.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);
            let _ = cr.set_source(&shine);
            cr.arc(58.0, 58.0, 57.5, 0.0, 2.0 * PI);
            let _ = cr.fill();

            // Äußerer & innerer Studio-Akzentring
            cr.set_source_rgba(0.22, 0.74, 0.97, 0.45);
            cr.set_line_width(0.4);
            cr.arc(58.0, 58.0, 54.5, 0.0, 2.0 * PI);
            let _ = cr.stroke();

            cr.set_source_rgba(tr, tg, tb, 0.18);
            cr.set_line_width(0.25);
            cr.arc(58.0, 58.0, 19.5, 0.0, 2.0 * PI);
            let _ = cr.stroke();

            // Dezente Mastering-Infos links & rechts vom Zentrum
            cr.set_source_rgba(tr, tg, tb, 0.42);
            draw_centered_text(cr, "44.1 kHz", 33.5, 56.5, 22.0, "Sans Bold 1.8");
            draw_centered_text(cr, "STEREO", 82.5, 56.5, 22.0, "Sans Bold 1.8");

            cr.set_source_rgb(tr, tg, tb);
            if st.curved_disc_text {
                draw_curved_text(cr, 58.0, 58.0, 44.0, &st.title, st.title_size_mm * 0.8);
            } else {
                draw_centered_text(cr, &st.title, 58.0, 22.0, 80.0, &title_font);
            }
            cr.set_source_rgba(tr, tg, tb, 0.82);
            draw_centered_text(cr, &st.artist, 58.0, 83.0, 80.0, "Sans 3.2");
            cr.set_source_rgba(0.22, 0.74, 0.97, 0.88);
            draw_centered_text(cr, "COMPACT DISC  •  DIGITAL AUDIO", 58.0, 90.0, 75.0, "Sans Bold 1.9");
        }
    }

    if st.active_tab == CoverTab::Disc {
        // Feine Daten-Rillen-Optik
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.03);
        cr.set_line_width(0.2);
        for r in [24.0, 32.0, 40.0, 48.0, 54.0] {
            cr.arc(58.0, 58.0, r, 0.0, 2.0 * PI);
            let _ = cr.stroke();
        }
        // Echter CD-Regenbogen-Schimmer (Cyan -> Violett -> Gold -> Weiß)
        let pat = cairo::LinearGradient::new(0.0, 10.0, 116.0, 106.0);
        pat.add_color_stop_rgba(0.00, 1.0, 1.0, 1.0, 0.18);
        pat.add_color_stop_rgba(0.28, 0.2, 0.85, 1.0, 0.07);
        pat.add_color_stop_rgba(0.45, 0.75, 0.35, 1.0, 0.07);
        pat.add_color_stop_rgba(0.56, 1.0, 0.65, 0.2, 0.09);
        pat.add_color_stop_rgba(0.72, 1.0, 1.0, 1.0, 0.12);
        pat.add_color_stop_rgba(1.00, 1.0, 1.0, 1.0, 0.02);
        let _ = cr.set_source(&pat);
        cr.rectangle(0.0, 0.0, 116.0, 116.0);
        let _ = cr.fill();
    }

    let _ = cr.restore();

    cr.set_line_width(0.25);
    if st.active_tab == CoverTab::Disc {
        // Äußerer Disc-Rand
        cr.set_source_rgba(0.75, 0.75, 0.78, 0.8);
        cr.set_line_width(0.35);
        cr.arc(58.0, 58.0, 58.0, 0.0, 2.0 * PI);
        let _ = cr.stroke();

        // Typischer innerer Kunststoff-Spindelring (Ø 34 mm & Ø 22 mm)
        cr.set_source_rgba(0.65, 0.65, 0.70, 0.45);
        cr.set_line_width(0.25);
        cr.arc(58.0, 58.0, 17.0, 0.0, 2.0 * PI);
        let _ = cr.stroke();
        cr.arc(58.0, 58.0, 11.0, 0.0, 2.0 * PI);
        let _ = cr.stroke();

        // Mittelloch (Ø 15 mm)
        cr.set_source_rgba(0.8, 0.8, 0.82, 0.85);
        cr.set_line_width(0.35);
        cr.arc(58.0, 58.0, 7.5, 0.0, 2.0 * PI);
        let _ = cr.stroke();
    } else {
        cr.set_source_rgb(0.45, 0.45, 0.45);
        cr.rectangle(0.0, 0.0, w, h);
        let _ = cr.stroke();

        if st.active_tab == CoverTab::Inlay && interactive {
            cr.set_dash(&[2.0, 2.0], 0.0);
            cr.move_to(6.0, 0.0);
            cr.line_to(6.0, h);
            cr.move_to(w - 6.0, 0.0);
            cr.line_to(w - 6.0, h);
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
        }
    }
}

fn draw_selection_box(cr: &cairo::Context, st: &CoverState) {
    let rect = match st.selected {
        SelectedItem::Title => Some((st.title_pos.0 - 1.5, st.title_pos.1 - 1.5, 90.0, 12.0)),
        SelectedItem::Artist => Some((st.artist_pos.0 - 1.5, st.artist_pos.1 - 1.5, 90.0, 10.0)),
        SelectedItem::Tracks if st.active_tab == CoverTab::Inlay => {
            Some((st.tracks_pos.0 - 1.5, st.tracks_pos.1 - 1.5, 110.0, 70.0))
        }
        _ => None,
    };
    if let Some((x, y, rw, rh)) = rect {
        cr.set_source_rgba(0.22, 0.74, 0.97, 0.9);
        cr.set_line_width(0.35);
        cr.set_dash(&[1.5, 1.5], 0.0);
        cr.rectangle(x, y, rw, rh);
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);
    }
}

fn draw_curved_text(cr: &cairo::Context, cx: f64, cy: f64, radius: f64, text: &str, size_mm: f64) {
    cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
    cr.set_font_size(size_mm);

    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() { return; }

    let mut total_angle = 0.0;
    let mut widths = Vec::with_capacity(chars.len());
    for ch in &chars {
        let w = cr.text_extents(&ch.to_string()).map(|e| e.x_advance()).unwrap_or(2.5);
        widths.push(w);
        total_angle += w / radius;
    }

    let mut angle = -FRAC_PI_2 - total_angle / 2.0;
    for (ch, w) in chars.iter().zip(widths.iter()) {
        let half = (w / 2.0) / radius;
        angle += half;
        let x = cx + radius * angle.cos();
        let y = cy + radius * angle.sin();

        let _ = cr.save();
        cr.translate(x, y);
        cr.rotate(angle + FRAC_PI_2);
        cr.move_to(-w / 2.0, 0.0);
        let _ = cr.show_text(&ch.to_string());
        let _ = cr.restore();
        angle += half;
    }
}

fn draw_crop_marks(cr: &cairo::Context, w: f64, h: f64) {
    cr.set_source_rgb(0.0, 0.0, 0.0);
    cr.set_line_width(0.2);
    let len = 5.0;
    let gap = 1.5;
    for &(x, y, dx, dy) in &[(0.0, 0.0, -1.0, -1.0), (w, 0.0, 1.0, -1.0), (0.0, h, -1.0, 1.0), (w, h, 1.0, 1.0)] {
        cr.move_to(x + dx * gap, y);
        cr.line_to(x + dx * (gap + len), y);
        cr.move_to(x, y + dy * gap);
        cr.line_to(x, y + dy * (gap + len));
    }
    let _ = cr.stroke();
}

fn draw_text_block(cr: &cairo::Context, text: &str, x: f64, y: f64, width_mm: f64, font: &str) {
    let layout = pangocairo::functions::create_layout(cr);
    let desc = gtk::pango::FontDescription::from_string(font);
    layout.set_font_description(Some(&desc));
    layout.set_width(gtk::pango::units_from_double(width_mm));
    layout.set_text(text);
    cr.move_to(x, y);
    pangocairo::functions::show_layout(cr, &layout);
}

fn draw_centered_text(cr: &cairo::Context, text: &str, cx: f64, y: f64, width_mm: f64, font: &str) {
    let layout = pangocairo::functions::create_layout(cr);
    let desc = gtk::pango::FontDescription::from_string(font);
    layout.set_font_description(Some(&desc));
    layout.set_width(gtk::pango::units_from_double(width_mm));
    layout.set_alignment(gtk::pango::Alignment::Center);
    layout.set_text(text);
    cr.move_to(cx - width_mm / 2.0, y);
    pangocairo::functions::show_layout(cr, &layout);
}

fn draw_tracklist_smart(cr: &cairo::Context, tracks: &str, x: f64, y: f64, total_w: f64) {
    let lines: Vec<&str> = tracks.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 14 {
        draw_text_block(cr, tracks, x, y, total_w, "Sans 3.0");
        return;
    }

    let mid = (lines.len() + 1) / 2;
    let col1 = lines[..mid].join("\n");
    let col2 = lines[mid..].join("\n");
    let gap = 4.0;
    let col_w = (total_w - gap) / 2.0;
    let font = if lines.len() > 28 { "Sans 2.3" } else { "Sans 2.7" };

    draw_text_block(cr, &col1, x, y, col_w, font);
    draw_text_block(cr, &col2, x + col_w + gap, y, col_w, font);
}
