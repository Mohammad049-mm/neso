use adw::prelude::*;
use gtk::cairo::{Context, FontSlant, FontWeight, LinearGradient, RadialGradient};
use gtk::glib;
use gtk::DrawingArea;
use std::cell::RefCell;
use std::f64::consts::TAU;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BurnPhase {
    Idle,
    SlideIn,
    SpinUp,
    Burning,
    SpinDown,
    SlideOut,
}

struct FlyingFile {
    t: f64,
    arc_offset: f64,
}

pub struct CleanBurnAnim {
    pub angle: f64,
    pub angular_vel: f64,
    pub progress: f64,
    pub phase: BurnPhase,
    pub transition: f64,
    pub time: f64,
    pub auto_loop: bool,
    files: Vec<FlyingFile>,
}

impl CleanBurnAnim {
    pub fn new() -> Self {
        Self {
            angle: 0.0,
            angular_vel: 0.0,
            progress: 0.0,
            phase: BurnPhase::Idle,
            transition: 0.0,
            time: 0.0,
            auto_loop: false,
            files: Vec::new(),
        }
    }

    pub fn update(&mut self, dt: f64) {
        if self.phase == BurnPhase::Idle && self.progress < 1.0 {
            return;
        }

        self.time += dt;

        let target_vel = match self.phase {
            BurnPhase::Idle | BurnPhase::SlideIn | BurnPhase::SlideOut | BurnPhase::SpinDown => 0.0,
            BurnPhase::SpinUp | BurnPhase::Burning => 16.0,
        };
        self.angular_vel += (target_vel - self.angular_vel) * (dt * 4.5);
        self.angle = (self.angle + self.angular_vel * dt) % TAU;

        match self.phase {
            BurnPhase::Idle => {}
            BurnPhase::SlideIn => {
                self.transition += dt * 1.5;
                if self.transition >= 1.0 {
                    self.transition = 0.0;
                    self.progress = 0.0;
                    self.phase = BurnPhase::SpinUp;
                }
            }
            BurnPhase::SpinUp => {
                self.transition += dt * 1.6;
                if self.transition >= 1.0 {
                    self.transition = 0.0;
                    self.phase = BurnPhase::Burning;
                }
            }
            BurnPhase::Burning => {
                if self.auto_loop {
                    self.progress += dt * 0.14;
                }

                if self.files.is_empty() && self.progress < 0.98 {
                    let arc = (self.time * 2.1).sin() * 14.0;
                    self.files.push(FlyingFile { t: 0.0, arc_offset: arc });
                }

                if self.auto_loop && self.progress >= 1.0 {
                    self.progress = 1.0;
                    self.transition = 0.0;
                    self.phase = BurnPhase::SpinDown;
                }
            }
            BurnPhase::SpinDown => {
                self.transition += dt * 1.8;
                if self.transition >= 1.0 {
                    self.transition = 0.0;
                    self.phase = BurnPhase::SlideOut;
                }
            }
            BurnPhase::SlideOut => {
                self.transition += dt * 1.5;
                if self.transition >= 1.0 {
                    self.transition = 0.0;
                    self.files.clear();
                    if self.auto_loop {
                        self.phase = BurnPhase::SlideIn;
                    } else {
                        self.phase = BurnPhase::Idle;
                    }
                }
            }
        }

        for f in &mut self.files {
            f.t += dt * 0.68;
        }
        self.files.retain(|f| f.t < 1.0);
    }

    pub fn draw(&self, cr: &Context, width: f64, height: f64) {
        cr.set_source_rgb(0.086, 0.094, 0.122);
        cr.rectangle(0.0, 0.0, width, height);
        let _ = cr.fill();


        if self.phase == BurnPhase::Idle && self.progress < 1.0 {
            return;
        }

        let outer_r = (width.min(height) * 0.34).min(150.0);
        let cx = width * 0.58;
        let cy = height * 0.48;

        let ease = |t: f64| t * t * (3.0 - 2.0 * t);
        let offset_y = match self.phase {
            BurnPhase::SlideIn => (1.0 - ease(self.transition)) * (height * 0.7),
            BurnPhase::SlideOut => -ease(self.transition) * (height * 0.7),
            _ => 0.0,
        };
        let disc_y = cy + offset_y;

        let shadow = RadialGradient::new(cx, disc_y + 14.0, outer_r * 0.2, cx, disc_y + 14.0, outer_r * 1.15);
        shadow.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.55);
        shadow.add_color_stop_rgba(0.8, 0.0, 0.0, 0.0, 0.30);
        shadow.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.0);
        let _ = cr.set_source(&shadow);
        cr.arc(cx, disc_y + 14.0, outer_r * 1.15, 0.0, TAU);
        let _ = cr.fill();

        let burn_val = match self.phase {
            BurnPhase::Idle | BurnPhase::SlideIn | BurnPhase::SpinUp => 0.0,
            BurnPhase::Burning => self.progress,
            BurnPhase::SpinDown | BurnPhase::SlideOut => 1.0,
        };
        self.draw_glossy_cd(cr, cx, disc_y, outer_r, burn_val);
        self.draw_flying_files(cr, width, cx, disc_y, outer_r);
        self.draw_clean_hud(cr, width, height);
    }

    fn draw_flying_files(&self, cr: &Context, width: f64, disc_cx: f64, disc_cy: f64, outer_r: f64) {
        let inner_r = outer_r * 0.15;
        let start_r = inner_r + outer_r * 0.13;
        let burn_r = start_r + self.progress * (outer_r - start_r - 5.0);

        let start_x = width * 0.13;
        let start_y = disc_cy - 10.0;
        let target_x = disc_cx - burn_r * 0.75;
        let target_y = disc_cy;

        let base_scale = (outer_r / 150.0).max(0.55);

        for file in &self.files {
            let t = file.t;
            let ease_t = t * t * (3.0 - 2.0 * t);

            let x = start_x + (target_x - start_x) * ease_t;
            let arc = (t * std::f64::consts::PI).sin() * (-36.0 + file.arc_offset) * base_scale;
            let y = start_y + (target_y - start_y) * ease_t + arc;

            let scale = (1.0 - 0.78 * t.powf(2.2)) * base_scale;
            let w = 88.0 * scale;
            let h = 112.0 * scale;
            let fold = 18.0 * scale;

            let alpha = if t < 0.22 {
                t / 0.22
            } else if t > 0.72 {
                (1.0 - t) / 0.28
            } else {
                1.0
            };

            if cr.save().is_ok() {
                cr.translate(x, y);
                cr.rotate(-0.08 * (1.0 - ease_t));

                let left = -w * 0.5;
                let top = -h * 0.5;

                cr.set_source_rgba(0.0, 0.0, 0.0, 0.32 * alpha);
                cr.rectangle(left + 4.0 * scale, top + 5.0 * scale, w, h);
                let _ = cr.fill();

                cr.set_source_rgba(0.97, 0.98, 1.0, 0.96 * alpha);
                cr.move_to(left, top);
                cr.line_to(left + w - fold, top);
                cr.line_to(left + w, top + fold);
                cr.line_to(left + w, top + h);
                cr.line_to(left, top + h);
                cr.close_path();
                let _ = cr.fill();

                cr.set_source_rgba(0.75, 0.82, 0.92, 0.95 * alpha);
                cr.move_to(left + w - fold, top);
                cr.line_to(left + w - fold, top + fold);
                cr.line_to(left + w, top + fold);
                cr.close_path();
                let _ = cr.fill();

                cr.set_source_rgba(0.22, 0.74, 0.97, 0.85 * alpha);
                cr.set_line_width((2.8 * scale).max(1.0));
                for row in 0..4 {
                    let ly = top + (26.0 + row as f64 * 12.0) * scale;
                    let line_len = if row == 3 { w * 0.45 } else { w * 0.68 };
                    cr.move_to(left + 10.0 * scale, ly);
                    cr.line_to(left + 10.0 * scale + line_len, ly);
                }
                let _ = cr.stroke();

                let _ = cr.restore();
            }
        }
    }

    fn draw_glossy_cd(&self, cr: &Context, cx: f64, cy: f64, outer_r: f64, burn_progress: f64) {
        let inner_r = outer_r * 0.15;

        let base = LinearGradient::new(cx - outer_r, cy - outer_r, cx + outer_r, cy + outer_r);
        base.add_color_stop_rgb(0.0, 0.68, 0.73, 0.80);
        base.add_color_stop_rgb(0.45, 0.92, 0.95, 0.98);
        base.add_color_stop_rgb(0.55, 0.82, 0.86, 0.92);
        base.add_color_stop_rgb(1.0, 0.62, 0.68, 0.76);
        let _ = cr.set_source(&base);
        cr.arc(cx, cy, outer_r, 0.0, TAU);
        let _ = cr.fill();

        let shimmer = (self.angle * 0.25).sin() * 0.14 + (self.time * 1.5).sin() * 0.05;
        for lobe in 0..2 {
            let base_angle = (lobe as f64) * std::f64::consts::PI - 0.75 + shimmer;
            for step in -24_i32..=24 {
                let spread = (step as f64) * 0.018;
                let a1 = base_angle + spread;
                let a2 = a1 + 0.020;
                let norm = (step as f64 + 24.0) / 48.0;
                let intensity = (1.0 - (step.abs() as f64 / 25.0)).powf(1.3);

                let r = (0.3 + 0.7 * (norm * std::f64::consts::PI).sin()).min(1.0);
                let g = (0.85 - 0.4 * (norm - 0.5).abs()).max(0.0);
                let b = (1.0 - 0.5 * norm).max(0.2);

                cr.set_source_rgba(r, g, b, 0.36 * intensity);
                cr.move_to(cx + a1.cos() * inner_r, cy + a1.sin() * inner_r);
                cr.line_to(cx + a1.cos() * (outer_r - 1.5), cy + a1.sin() * (outer_r - 1.5));
                cr.line_to(cx + a2.cos() * (outer_r - 1.5), cy + a2.sin() * (outer_r - 1.5));
                cr.line_to(cx + a2.cos() * inner_r, cy + a2.sin() * inner_r);
                cr.close_path();
                let _ = cr.fill();
            }
        }

        if burn_progress > 0.0 {
            let start_r = inner_r + outer_r * 0.13;
            let burn_r = start_r + burn_progress * (outer_r - start_r - 5.0);
            cr.set_source_rgba(0.16, 0.24, 0.52, 0.38);
            cr.set_line_width((burn_r - start_r).max(1.0));
            cr.arc(cx, cy, (start_r + burn_r) * 0.5, 0.0, TAU);
            let _ = cr.stroke();

            if self.phase == BurnPhase::Burning {
                let pulse = 0.75 + 0.25 * (self.time * 12.0).sin();
                cr.set_source_rgba(0.22, 0.74, 0.97, 0.42 * pulse);
                cr.set_line_width(6.0);
                cr.arc(cx, cy, burn_r, 0.0, TAU);
                let _ = cr.stroke();

                cr.set_source_rgba(0.45, 0.86, 1.0, 0.95);
                cr.set_line_width(1.6);
                cr.arc(cx, cy, burn_r, 0.0, TAU);
                let _ = cr.stroke();
            } else {
                cr.set_source_rgba(0.22, 0.74, 0.97, 0.85);
                cr.set_line_width(1.2);
                cr.arc(cx, cy, burn_r, 0.0, TAU);
                let _ = cr.stroke();
            }
        }

        let ring_r = inner_r + outer_r * 0.11;
        cr.set_source_rgba(0.88, 0.91, 0.95, 0.45);
        cr.arc(cx, cy, ring_r, 0.0, TAU);
        let _ = cr.fill();

        cr.set_source_rgba(0.45, 0.50, 0.58, 0.7);
        cr.set_line_width(1.0);
        cr.arc(cx, cy, ring_r, 0.0, TAU);
        let _ = cr.stroke();

        cr.set_source_rgb(0.11, 0.12, 0.15);
        cr.arc(cx, cy, inner_r, 0.0, TAU);
        let _ = cr.fill();

        cr.set_source_rgba(1.0, 1.0, 1.0, 0.75);
        cr.set_line_width(1.2);
        cr.arc(cx, cy, inner_r + 1.0, 0.0, TAU);
        let _ = cr.stroke();

        cr.set_source_rgba(1.0, 1.0, 1.0, 0.85);
        cr.set_line_width(1.5);
        cr.arc(cx, cy, outer_r, 0.0, TAU);
        let _ = cr.stroke();
    }

    fn draw_clean_hud(&self, cr: &Context, width: f64, height: f64) {
        let _status = match self.phase {
            BurnPhase::Idle => "",
            BurnPhase::SlideIn => "Disc wird eingelegt…",
            BurnPhase::SpinUp => "Brennen wird vorbereitet…",
            BurnPhase::Burning => "Disc wird gebrannt…",
            BurnPhase::SpinDown => "Disc wird abgeschlossen…",
            BurnPhase::SlideOut => "Brennvorgang fertig",
        };

        cr.select_font_face("Sans", FontSlant::Normal, FontWeight::Bold);
        cr.set_font_size(14.0);
        cr.set_source_rgb(0.92, 0.94, 0.97);
        cr.move_to(24.0, 28.0);
        // Status steht im Footer

        let pct = (self.progress * 100.0).clamp(0.0, 100.0) as u32;
        let pct_text = format!("{}%", pct);
        cr.set_source_rgb(0.22, 0.74, 0.97);
        cr.move_to(width - 62.0, 28.0);
        let _ = cr.show_text(&pct_text);

        let bar_x = 24.0;
        let bar_y = height - 20.0;
        let bar_w = width - 48.0;
        let bar_h = 8.0;

        cr.set_source_rgba(1.0, 1.0, 1.0, 0.10);
        cr.rectangle(bar_x, bar_y, bar_w, bar_h);
        let _ = cr.fill();

        let fill_w = bar_w * self.progress.clamp(0.0, 1.0);
        if fill_w > 0.0 {
            let grad = LinearGradient::new(bar_x, 0.0, bar_x + bar_w, 0.0);
            grad.add_color_stop_rgb(0.0, 0.22, 0.55, 0.95);
            grad.add_color_stop_rgb(1.0, 0.35, 0.80, 1.0);
            let _ = cr.set_source(&grad);
            cr.rectangle(bar_x, bar_y, fill_w, bar_h);
            let _ = cr.fill();
        }
    }
}

pub fn create_burn_animation(progress_bar: &gtk::ProgressBar) -> gtk::Box {
    let placeholder = gtk::Box::new(gtk::Orientation::Vertical, 0);
    placeholder.set_visible(false);

    let state = Rc::new(RefCell::new(CleanBurnAnim::new()));
    let win_ref: Rc<RefCell<Option<adw::Window>>> = Rc::new(RefCell::new(None));
    let area_ref: Rc<RefCell<Option<DrawingArea>>> = Rc::new(RefCell::new(None));
    let btn_close_ref: Rc<RefCell<Option<gtk::Button>>> = Rc::new(RefCell::new(None));
    let status_lbl_ref: Rc<RefCell<Option<gtk::Label>>> = Rc::new(RefCell::new(None));
    let finished_flag = Rc::new(RefCell::new(false));

    let ph_weak = placeholder.downgrade();
    let pb_weak = progress_bar.downgrade();
    let state_tick = Rc::clone(&state);

    glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
        let (Some(ph), Some(pb)) = (ph_weak.upgrade(), pb_weak.upgrade()) else {
            return glib::ControlFlow::Break;
        };

        let frac = pb.fraction();
        let pb_active = pb.is_visible() && frac > 0.0 && frac < 1.0;

        let mut s = state_tick.borrow_mut();

        if pb_active {
            if win_ref.borrow().is_none() {
                s.progress = 0.0;
                s.transition = 0.0;
                s.angle = 0.0;
                s.angular_vel = 0.0;
                s.files.clear();
                s.phase = BurnPhase::SlideIn;
                *finished_flag.borrow_mut() = false;

                let root_box = gtk::Box::new(gtk::Orientation::Vertical, 0);

                let header = adw::HeaderBar::builder()
                    .show_end_title_buttons(false)
                    .show_start_title_buttons(false)
                    .title_widget(&adw::WindowTitle::new("Neso Brenn-Studio", ""))
                    .build();
                root_box.append(&header);

                let anim_area = DrawingArea::builder()
                    .content_width(540)
                    .content_height(310)
                    .hexpand(true)
                    .vexpand(true)
                    .build();

                let st_draw = Rc::clone(&state_tick);
                anim_area.set_draw_func(move |_a, cr, w, h| {
                    if let Ok(st) = st_draw.try_borrow() { st.draw(cr, w as f64, h as f64); }
                });
                root_box.append(&anim_area);

                let footer = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                footer.set_margin_start(20);
                footer.set_margin_end(20);
                footer.set_margin_top(12);
                footer.set_margin_bottom(16);

                let status_lbl = gtk::Label::builder()
                    .label("Disc wird eingelegt...")
                    .xalign(0.0)
                    .hexpand(true)
                    .css_classes(["heading"])
                    .build();

                let close_btn = gtk::Button::builder()
                    .label("Schließen")
                    .sensitive(false)
                    .css_classes(["suggested-action", "pill"])
                    .build();

                footer.append(&status_lbl);
                footer.append(&close_btn);
                root_box.append(&footer);

                let burn_win = adw::Window::builder()
                    .default_width(560)
                    .default_height(400)
                    .resizable(false)
                    .modal(true)
                    .build();
                burn_win.set_content(Some(&root_box));

                if let Some(parent) = ph.root().and_downcast::<gtk::Window>() {
                    burn_win.set_transient_for(Some(&parent));
                }

                let win_c = burn_win.clone();
                let win_store_c = Rc::clone(&win_ref);
                let area_store_c = Rc::clone(&area_ref);
                let st_reset = Rc::clone(&state_tick);
                close_btn.connect_clicked(move |_| {
                    if let Ok(mut st) = st_reset.try_borrow_mut() {
                        st.phase = BurnPhase::Idle;
                        st.progress = 0.0;
                    }
                    if let Ok(mut w) = win_store_c.try_borrow_mut() { *w = None; }
                    if let Ok(mut a) = area_store_c.try_borrow_mut() { *a = None; }
                    win_c.destroy();
                });

                let win_store_close = Rc::clone(&win_ref);
                let area_store_close = Rc::clone(&area_ref);
                let st_close_req = Rc::clone(&state_tick);
                burn_win.connect_close_request(move |_| {
                    if let Ok(mut st) = st_close_req.try_borrow_mut() {
                        st.phase = BurnPhase::Idle;
                        st.progress = 0.0;
                    }
                    if let Ok(mut w) = win_store_close.try_borrow_mut() { *w = None; }
                    if let Ok(mut a) = area_store_close.try_borrow_mut() { *a = None; }
                    glib::Propagation::Proceed
                });

                burn_win.present();

                *win_ref.borrow_mut() = Some(burn_win);
                *area_ref.borrow_mut() = Some(anim_area);
                *btn_close_ref.borrow_mut() = Some(close_btn);
                *status_lbl_ref.borrow_mut() = Some(status_lbl);
            }

            if s.phase == BurnPhase::Burning {
                // Realistisches DVD-Brenntempo (ca. 7-8 Sekunden von 0% auf 100%)
                let target = frac.max(s.progress);
                let step = (target - s.progress).min(0.0022);
                s.progress = (s.progress + step).min(0.99);
            }
        } else if win_ref.borrow().is_some() && !*finished_flag.borrow() {
            // Wenn xorriso bereits fertig ist: alle Phasen sauber bis 100% durchlaufen lassen
            if s.phase == BurnPhase::Burning {
                s.progress += 0.0024;
                if s.progress >= 1.0 {
                    s.progress = 1.0;
                    s.transition = 0.0;
                    s.phase = BurnPhase::SpinDown;
                }
            }
        }

        // Physik & Phasen-Übergänge jeden Frame (16ms) aktualisieren
        s.update(0.016);

        // Status-Label synchronisieren
        if let Some(lbl) = status_lbl_ref.borrow().as_ref() {
            let txt = match s.phase {
                BurnPhase::SlideIn => "Disc wird eingelegt...",
                BurnPhase::SpinUp => "Laufwerk dreht hoch...",
                BurnPhase::Burning => "DVD wird gebrannt...",
                BurnPhase::SpinDown => "Disc wird abgeschlossen...",
                BurnPhase::SlideOut | BurnPhase::Idle => "✓ Brennvorgang erfolgreich abgeschlossen",
            };
            lbl.set_label(txt);
        }

        // Wenn SpinDown fertig ist: Disc stehen lassen & Schließen-Button aktivieren
        if s.progress >= 1.0 && (s.phase == BurnPhase::SlideOut || s.phase == BurnPhase::Idle) && !*finished_flag.borrow() {
            *finished_flag.borrow_mut() = true;
            s.phase = BurnPhase::Idle;
            s.angular_vel = 0.0;
            if let Some(btn) = btn_close_ref.borrow().as_ref() {
                btn.set_sensitive(true);
            }
        }

        if let Some(a) = area_ref.borrow().as_ref() {
            a.queue_draw();
        }

        glib::ControlFlow::Continue
    });

    placeholder
}
