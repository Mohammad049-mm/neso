use adw::gtk;
use gtk::prelude::*;
use gtk::glib;
use std::cell::RefCell;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;
use std::time::Duration;

struct AnimState {
    angle: f64,
    progress: f64,
    files: Vec<(f64, String)>,
    sparks: Vec<(f64, f64, f64)>,
    spawn_timer: f64,
    file_index: usize,
}

pub fn create_burn_animation(progress_bar: &gtk::ProgressBar) -> gtk::DrawingArea {
    let state = Rc::new(RefCell::new(AnimState {
        angle: 0.0,
        progress: 0.0,
        files: Vec::new(),
        sparks: Vec::new(),
        spawn_timer: 0.85,
        file_index: 0,
    }));

    let area = gtk::DrawingArea::builder()
        .content_width(530)
        .content_height(245)
        .margin_top(14)
        .halign(gtk::Align::Center)
        .visible(false)
        .build();

    let st_draw = state.clone();
    area.set_draw_func(move |_area, cr, width, height| {
        let s = st_draw.borrow();
        let w = width as f64;
        let h = height as f64;

        // 1. Laufwerksgehäuse im Neso-Dark-Look
        draw_rounded_rect(cr, 0.5, 0.5, w - 1.0, h - 1.0, 12.0);
        cr.set_source_rgb(0.11, 0.115, 0.13);
        let _ = cr.fill_preserve();
        cr.set_line_width(1.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
        let _ = cr.stroke();

        let outer_r = 96.0;
        let cx = 136.0;
        let cy = h * 0.5;
        let inner_r = outer_r * 0.16;

        // Laufwerksmulde
        cr.arc(cx, cy, outer_r + 7.0, 0.0, TAU);
        cr.set_source_rgb(0.07, 0.075, 0.085);
        let _ = cr.fill();

        // 2. CD-Silberschicht + Regenbogen-Schimmer
        cr.arc(cx, cy, outer_r, 0.0, TAU);
        cr.set_source_rgb(0.73, 0.76, 0.80);
        let _ = cr.fill();

        let segments = 120;
        for i in 0..segments {
            let a1 = (i as f64 / segments as f64) * TAU + s.angle;
            let a2 = ((i + 1) as f64 / segments as f64) * TAU + s.angle;
            let wave = (a1 * 2.0).sin();

let alpha = 0.09 + 0.18 * wave.abs();
let r_col = 0.65 + 0.25 * (a1 * 2.0).sin();
let g_col = 0.72 + 0.20 * (a1 * 2.0 + 2.1).sin();
let b_col = 0.85 + 0.15 * (a1 * 2.0 + 4.2).sin();
cr.move_to(cx + a1.cos() * inner_r, cy + a1.sin() * inner_r);
cr.line_to(cx + a1.cos() * (outer_r - 1.5), cy + a1.sin() * (outer_r - 1.5));
cr.line_to(cx + a2.cos() * (outer_r - 1.5), cy + a2.sin() * (outer_r - 1.5));
cr.line_to(cx + a2.cos() * inner_r, cy + a2.sin() * inner_r);
cr.close_path();
cr.set_source_rgba(r_col, g_col, b_col, alpha);
let _ = cr.fill();
}
// 3. Gebrannte Datenschicht & Rillen
let prog = s.progress.clamp(0.0, 1.0);
let start_r = inner_r + outer_r * 0.13;
let max_burn_r = outer_r - 4.0;
let burn_r = start_r + prog * (max_burn_r - start_r);
if prog > 0.002 {
let mid_r = (start_r + burn_r) * 0.5;
cr.arc(cx, cy, mid_r, 0.0, TAU);
cr.set_line_width((burn_r - start_r).max(1.0));
cr.set_source_rgba(0.15, 0.19, 0.31, 0.50);
let _ = cr.stroke();
let mut r = start_r + 2.0;
while r < burn_r {
cr.arc(cx, cy, r, 0.0, TAU);
cr.set_line_width(0.6);
cr.set_source_rgba(0.45, 0.68, 0.98, 0.24);
let _ = cr.stroke();
r += 4.2;
}
}
// Glühende Nachleucht-Pits
for &(pit_angle, pit_r, alpha) in &s.sparks {
let px = cx + pit_angle.cos() * pit_r;
let py = cy + pit_angle.sin() * pit_r;
cr.arc(px, py, 1.7, 0.0, TAU);
cr.set_source_rgba(1.0, 0.55, 0.25, alpha);
let _ = cr.fill();
}
// 4. Polycarbonat-Innenring & Spindelmotor
let clamp_r = inner_r + outer_r * 0.11;
cr.arc(cx, cy, clamp_r, 0.0, TAU);
cr.set_source_rgba(0.45, 0.48, 0.53, 0.88);
let _ = cr.fill();
cr.arc(cx, cy, inner_r + 1.5, 0.0, TAU);
cr.set_source_rgb(0.17, 0.18, 0.21);
let _ = cr.fill();
for k in 0..3 {
let ma = s.angle + (k as f64) * (TAU / 3.0);
cr.move_to(cx + ma.cos() * 4.0, cy + ma.sin() * 4.0);
cr.line_to(cx + ma.cos() * (inner_r - 1.0), cy + ma.sin() * (inner_r - 1.0));
cr.set_line_width(2.0);
cr.set_source_rgb(0.68, 0.71, 0.75);
let _ = cr.stroke();
}
cr.arc(cx, cy, outer_r, 0.0, TAU);
cr.set_line_width(1.2);
cr.set_source_rgba(0.88, 0.91, 0.95, 0.85);
let _ = cr.stroke();
// 5. Führungsschienen, Laser-Schlitten & Laser-Lichtkegel
let sled_x = cx + burn_r;
let rail_x_start = cx + start_r - 6.0;
let rail_x_end = cx + max_burn_r + 16.0;
for offset_y in [13.0, 22.0] {
cr.move_to(rail_x_start, cy + offset_y);
cr.line_to(rail_x_end, cy + offset_y);
cr.set_line_width(2.2);
cr.set_source_rgba(0.55, 0.58, 0.64, 0.55);
let _ = cr.stroke();
}
draw_rounded_rect(cr, sled_x - 11.0, cy - 8.0, 22.0, 34.0, 4.0);
cr.set_source_rgba(0.20, 0.22, 0.26, 0.94);
let _ = cr.fill_preserve();
cr.set_line_width(1.0);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.24);
let _ = cr.stroke();
cr.arc(sled_x, cy, 6.5, 0.0, TAU);
cr.set_source_rgba(0.11, 0.13, 0.17, 0.95);
let _ = cr.fill_preserve();
cr.set_line_width(1.2);
cr.set_source_rgba(0.45, 0.72, 1.0, 0.70);
let _ = cr.stroke();
// Laser-Lichtkegel
cr.move_to(sled_x, cy + 16.0);
cr.line_to(sled_x - 4.5, cy);
cr.line_to(sled_x + 4.5, cy);
cr.close_path();
cr.set_source_rgba(0.96, 0.38, 0.16, 0.35);
let _ = cr.fill();
for step in (1..=6).rev() {
let r = step as f64 * 2.6;
let alpha = (0.38 - step as f64 * 0.05).max(0.03);
cr.arc(sled_x, cy, r, 0.0, TAU);
cr.set_source_rgba(0.96, 0.36, 0.14, alpha);
let _ = cr.fill();
}
cr.arc(sled_x, cy, 2.4, 0.0, TAU);
cr.set_source_rgb(1.0, 0.92, 0.85);
let _ = cr.fill();
// 6. Status-Panel rechts
let panel_x = 304.0;
let panel_w = w - panel_x - 18.0;
draw_rounded_rect(cr, panel_x, 24.0, panel_w, h - 48.0, 8.0);
cr.set_source_rgb(0.145, 0.15, 0.175);
let _ = cr.fill_preserve();
cr.set_line_width(1.0);
cr.set_source_rgba(1.0, 1.0, 1.0, 0.06);
let _ = cr.stroke();
cr.select_font_face("Sans", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold);
cr.set_font_size(12.0);
cr.set_source_rgba(0.95, 0.96, 0.98, 0.92);
cr.move_to(panel_x + 14.0, 46.0);
let _ = cr.show_text("Laser-Schreibvorgang");
cr.set_font_size(22.0);
cr.set_source_rgb(0.95, 0.40, 0.18);
cr.move_to(panel_x + 14.0, 76.0);
let _ = cr.show_text(&format!("{:.0} %", prog * 100.0));
let current_track = (prog * 79.0) as usize + 1;
cr.select_font_face("Sans", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Normal);
cr.set_font_size(11.0);
cr.set_source_rgba(0.75, 0.78, 0.84, 0.75);
cr.move_to(panel_x + 14.0, 96.0);
let _ = cr.show_text(&format!("Spur {:02} / 80 · CAV/CLV", current_track));
// FIFO-Datenpuffer
let bar_x = panel_x + 14.0;
let bar_w = panel_w - 28.0;
cr.move_to(bar_x, 126.0);
let _ = cr.show_text("Datenpuffer (FIFO)");
draw_rounded_rect(cr, bar_x, 134.0, bar_w, 8.0, 4.0);
cr.set_source_rgb(0.09, 0.10, 0.12);
let _ = cr.fill();
let buffer_fill = (0.88 + 0.08 * (s.angle * 1.5).sin()).clamp(0.0, 1.0);
draw_rounded_rect(cr, bar_x, 134.0, bar_w * buffer_fill, 8.0, 4.0);
cr.set_source_rgb(0.91, 0.36, 0.16);
let _ = cr.fill();
// Disc-Fortschritt
cr.set_source_rgba(0.75, 0.78, 0.84, 0.75);
cr.move_to(bar_x, 164.0);
let _ = cr.show_text("Disc-Fortschritt");
draw_rounded_rect(cr, bar_x, 172.0, bar_w, 8.0, 4.0);
cr.set_source_rgb(0.09, 0.10, 0.12);
let _ = cr.fill();
draw_rounded_rect(cr, bar_x, 172.0, bar_w * prog, 8.0, 4.0);
cr.set_source_rgb(0.32, 0.76, 0.48);
let _ = cr.fill();
// 7. Weiße Dateien fliegen in den Laser-Brennpunkt
let start_x = panel_x;
let start_y = cy;
cr.set_dash(&[4.0, 4.0], -s.angle * 8.0);
cr.move_to(start_x, start_y);
cr.line_to(sled_x + 12.0, cy);
cr.set_line_width(1.2);
cr.set_source_rgba(0.95, 0.45, 0.24, 0.28);
let _ = cr.stroke();
cr.set_dash(&[], 0.0);
for (t, ext) in &s.files {
let ease_t = t * t * (3.0 - 2.0 * t);
let px = start_x + (sled_x - start_x) * ease_t;
let py = start_y - (t * PI).sin() * 16.0;
let scale = if *t > 0.72 {
1.0 - (*t - 0.72) / 0.28
} else {
1.0
};
if scale > 0.05 {
draw_document_icon(cr, px, py, scale, scale, ext);
}
}
});
// 60-FPS-Animations-Timer (startet automatisch sobald progress_bar sichtbar ist)
let st_tick = state.clone();
let ar_tick = area.clone();
let pb_tick = progress_bar.clone();
glib::timeout_add_local(Duration::from_millis(16), move || {
let mut s = st_tick.borrow_mut();
let burning_real = pb_tick.is_visible();
if !burning_real {
if ar_tick.is_visible() {
ar_tick.set_visible(false);
s.progress = 0.0;
s.files.clear();
s.sparks.clear();
}
return glib::ControlFlow::Continue;
}
if !ar_tick.is_visible() {
ar_tick.set_visible(true);
}
s.angle = (s.angle + 0.16) % TAU;
let frac = pb_tick.fraction();
if frac > 0.005 {
s.progress = frac;
} else {
s.progress = (s.progress + 0.0008).min(0.95);
}
let exts = ["ISO", "DAT", "BIN", "TOC"];
s.spawn_timer += 0.020;
if s.spawn_timer >= 1.0 && s.progress < 0.96 {
s.spawn_timer = 0.0;
let ext = exts[s.file_index % exts.len()].to_string();
s.file_index += 1;
s.files.push((0.0, ext));
}
for (t, _) in &mut s.files {
*t += 0.011;
}
s.files.retain(|(t, _)| *t < 1.0);
let outer_r = 96.0;
let inner_r = outer_r * 0.16;
let start_r = inner_r + outer_r * 0.13;
let max_burn_r = outer_r - 4.0;
let curr_r = start_r + s.progress.clamp(0.0, 1.0) * (max_burn_r - start_r);
s.sparks.push((0.0, curr_r, 0.95));
for spark in &mut s.sparks {
spark.0 = (spark.0 + 0.16) % TAU;
spark.2 -= 0.032;
}
s.sparks.retain(|spark| spark.2 > 0.02);
ar_tick.queue_draw();
glib::ControlFlow::Continue
});
area
}
fn draw_document_icon(cr: &gtk::cairo::Context, cx: f64, cy: f64, scale: f64, alpha: f64, ext: &str) {
let w = 24.0 * scale;
let h = 30.0 * scale;
let fold = 6.5 * scale;
let x = cx - w * 0.5;
let y = cy - h * 0.5;
cr.new_sub_path();
cr.move_to(x, y);
cr.line_to(x + w - fold, y);
cr.line_to(x + w, y + fold);
cr.line_to(x + w, y + h);
cr.line_to(x, y + h);
cr.close_path();
cr.set_source_rgba(0.96, 0.97, 1.0, alpha);
let _ = cr.fill_preserve();
cr.set_line_width(1.0 * scale);
cr.set_source_rgba(0.70, 0.75, 0.85, alpha);
let _ = cr.stroke();
cr.new_sub_path();
cr.move_to(x + w - fold, y);
cr.line_to(x + w - fold, y + fold);
cr.line_to(x + w, y + fold);
cr.close_path();
cr.set_source_rgba(0.80, 0.84, 0.92, alpha);
let _ = cr.fill();
draw_rounded_rect(cr, x + 3.0 * scale, y + 6.0 * scale, w - 6.0 * scale, 7.5 * scale, 1.5 * scale);
cr.set_source_rgba(0.91, 0.36, 0.16, alpha);
let _ = cr.fill();
if scale > 0.45 {
cr.select_font_face("Sans", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold);
cr.set_font_size(5.8 * scale);
cr.set_source_rgba(1.0, 1.0, 1.0, alpha);
cr.move_to(x + 5.2 * scale, y + 11.8 * scale);
let _ = cr.show_text(ext);
}
cr.set_line_width(1.1 * scale);
cr.set_source_rgba(0.32, 0.38, 0.48, alpha);
for i in 0..3 {
let ly = y + (17.5 + i as f64 * 3.8) * scale;
let end_x = if i == 2 { x + w - 8.5 * scale } else { x + w - 4.0 * scale };
cr.move_to(x + 4.0 * scale, ly);
cr.line_to(end_x, ly);
let _ = cr.stroke();
}
}
fn draw_rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
cr.new_sub_path();
cr.arc(x + w - r, y + r, r, -PI * 0.5, 0.0);
cr.arc(x + w - r, y + h - r, r, 0.0, PI * 0.5);
cr.arc(x + r, y + h - r, r, PI * 0.5, PI);
cr.arc(x + r, y + r, r, PI, PI * 1.5);
cr.close_path();
}
