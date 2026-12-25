use eframe::egui::{self, Color32, Painter, Pos2, Rect, Rounding, Stroke, Vec2};
use std::f32::consts::TAU;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([640.0, 440.0]),
        ..Default::default()
    };
    eframe::run_native(
        "CD Laser Burner",
        options,
        Box::new(|_cc| Ok(Box::new(CdBurnerApp::new()))),
    )
}

#[derive(Clone, Copy, PartialEq)]
enum BurnPhase {
    SlideIn,
    Burning,
    SlideOut,
}

struct FlyingFile {
    t: f32,
    lane_offset: f32,
}

struct CdBurnerApp {
    angle: f32,
    progress: f32,
    phase: BurnPhase,
    transition: f32,
    files: Vec<FlyingFile>,
    spawn_timer: f32,
    file_counter: usize,
}

impl CdBurnerApp {
    fn new() -> Self {
        Self {
            angle: 0.0,
            progress: 0.0,
            phase: BurnPhase::SlideIn,
            transition: 0.0,
            files: Vec::new(),
            spawn_timer: 0.0,
            file_counter: 0,
        }
    }
}

impl eframe::App for CdBurnerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint();
        self.angle = (self.angle + 0.07) % TAU;

        match self.phase {
            BurnPhase::SlideIn => {
                self.transition += 0.025;
                if self.transition >= 1.0 {
                    self.transition = 0.0;
                    self.progress = 0.0;
                    self.files.clear();
                    self.spawn_timer = 0.0;
                    self.phase = BurnPhase::Burning;
                }
            }
            BurnPhase::Burning => {
                self.progress += 0.0035;
                self.spawn_timer += 0.035;

                // Neue weiße Datei hintereinander spawnen (bis kurz vor Ende)
                if self.spawn_timer >= 1.0 && self.progress < 0.92 {
                    self.spawn_timer = 0.0;
                    self.file_counter += 1;
                    let offset = ((self.file_counter % 3) as f32 - 1.0) * 18.0;
                    self.files.push(FlyingFile {
                        t: 0.0,
                        lane_offset: offset,
                    });
                }

                for f in &mut self.files {
                    f.t += 0.022;
                }
                self.files.retain(|f| f.t < 1.0);

                if self.progress >= 1.0 && self.files.is_empty() {
                    self.progress = 1.0;
                    self.transition = 0.0;
                    self.phase = BurnPhase::SlideOut;
                }
            }
            BurnPhase::SlideOut => {
                self.transition += 0.025;
                if self.transition >= 1.0 {
                    self.transition = 0.0;
                    self.phase = BurnPhase::SlideIn;
                }
            }
        }

        let panel_frame = egui::Frame::none().fill(Color32::BLACK);

        egui::CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
            let rect = ui.max_rect();
            let painter = ui.painter();

            let outer_r = 155.0;
            // CD leicht links-mittig, damit rechts Platz für Einflug und Laser ist
            let center = Pos2::new(rect.center().x - 30.0, rect.center().y);
            let bottom_start = Pos2::new(center.x, rect.bottom() + outer_r + 20.0);
            let top_exit = Pos2::new(center.x, rect.top() - outer_r - 20.0);

            let ease = |t: f32| t * t * (3.0 - 2.0 * t);

            let (curr_pos, curr_burn) = match self.phase {
                BurnPhase::SlideIn => {
                    let t = ease(self.transition);
                    (bottom_start.lerp(center, t), 0.0)
                }
                BurnPhase::Burning => (center, self.progress.min(1.0)),
                BurnPhase::SlideOut => {
                    let t = ease(self.transition);
                    (center.lerp(top_exit, t), 1.0)
                }
            };

            draw_cd(painter, curr_pos, outer_r, self.angle, curr_burn);

            if self.phase == BurnPhase::Burning {
                let inner_r = outer_r * 0.14;
                let burn_radius =
                    inner_r + 18.0 + self.progress.min(1.0) * (outer_r - inner_r - 24.0);
                // Brennpunkt auf der rechten Seite der CD (damit nichts von links kommt)
                let hit_pos = curr_pos + egui::vec2(burn_radius, 0.0);

                // Kompakte Laser-Diode rechts oberhalb der CD
                let laser_origin = Pos2::new(center.x + outer_r + 45.0, center.y - 95.0);
                let head_rect = Rect::from_center_size(laser_origin, Vec2::new(26.0, 14.0));
                painter.rect_filled(head_rect, Rounding::same(3.0), Color32::from_rgb(55, 60, 70));
                painter.rect_stroke(
                    head_rect,
                    Rounding::same(3.0),
                    Stroke::new(1.2, Color32::from_rgb(130, 140, 150)),
                );

                // Fliegende weiße Dateien hintereinander zeichnen
                let spawn_base = Pos2::new(rect.right() - 45.0, center.y + 45.0);
                for file in &self.files {
                    let start = spawn_base + Vec2::new(0.0, file.lane_offset);
                    let p = start.lerp(hit_pos, file.t);
                    // Leichter Bogen nach unten, bevor die Datei in den Laserstrahl taucht
                    let arc_y = (file.t * std::f32::consts::PI).sin() * 28.0;
                    let pos = Pos2::new(p.x, p.y + arc_y);

                    // Schrumpft kurz vor dem Brennpunkt in die CD hinein
                    let scale = if file.t > 0.75 {
                        1.0 - (file.t - 0.75) / 0.25
                    } else {
                        1.0
                    };
                    let alpha = (scale * 255.0) as u8;
                    draw_white_file(painter, pos, scale, alpha);
                }

                // Laser-Glühen am Brennpunkt
                for step in (1..=8).rev() {
                    let r = step as f32 * 5.5;
                    let alpha = (28 - step * 3) as u8;
                    painter.circle_filled(
                        hit_pos,
                        r,
                        Color32::from_rgba_unmultiplied(255, 70, 50, alpha),
                    );
                }

                // Laserstrahl von rechts oben zum Brennpunkt
                painter.line_segment(
                    [laser_origin, hit_pos],
                    Stroke::new(5.5_f32, Color32::from_rgba_unmultiplied(255, 20, 20, 70)),
                );
                painter.line_segment(
                    [laser_origin, hit_pos],
                    Stroke::new(2.0_f32, Color32::from_rgb(255, 70, 70)),
                );
                painter.circle_filled(hit_pos, 3.5, Color32::from_rgb(255, 230, 220));
            }
        });
    }
}

fn draw_white_file(painter: &Painter, center: Pos2, scale: f32, alpha: u8) {
    if scale <= 0.05 {
        return;
    }
    let w = 22.0 * scale;
    let h = 28.0 * scale;
    let rect = Rect::from_center_size(center, Vec2::new(w, h));

    // Weißes Blatt
    painter.rect_filled(
        rect,
        Rounding::same(2.5 * scale),
        Color32::from_rgba_unmultiplied(245, 248, 255, alpha),
    );
    painter.rect_stroke(
        rect,
        Rounding::same(2.5 * scale),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(180, 190, 210, alpha)),
    );

    // Angedeutete Textzeilen auf der Datei
    let line_color = Color32::from_rgba_unmultiplied(90, 105, 130, alpha);
    for i in 0..3 {
        let y = rect.top() + (7.0 + i as f32 * 6.0) * scale;
        let x1 = rect.left() + 4.0 * scale;
        let x2 = rect.right() - if i == 2 { 8.0 } else { 4.0 } * scale;
        painter.line_segment([Pos2::new(x1, y), Pos2::new(x2, y)], Stroke::new(1.3 * scale, line_color));
    }
}

fn draw_cd(
    painter: &Painter,
    center: Pos2,
    outer_r: f32,
    angle: f32,
    burn_progress: f32,
) {
    let inner_r = outer_r * 0.14;

    painter.circle_filled(center, outer_r, Color32::from_rgb(175, 180, 185));

    let segments = 120;
    for i in 0..segments {
        let a1 = (i as f32 / segments as f32) * TAU + angle;
        let a2 = ((i + 1) as f32 / segments as f32) * TAU + angle;

        let wave = (a1 * 2.0).sin();
        let r = (170.0 + 75.0 * (a1 * 2.0).sin()) as u8;
        let g = (175.0 + 70.0 * (a1 * 2.0 + 2.1).sin()) as u8;
        let b = (185.0 + 70.0 * (a1 * 2.0 + 4.2).sin()) as u8;
        let alpha = (35.0 + 45.0 * wave.abs()) as u8;

        let p1 = center + egui::vec2(a1.cos(), a1.sin()) * inner_r;
        let p2 = center + egui::vec2(a1.cos(), a1.sin()) * (outer_r - 2.0);
        let p3 = center + egui::vec2(a2.cos(), a2.sin()) * (outer_r - 2.0);
        let p4 = center + egui::vec2(a2.cos(), a2.sin()) * inner_r;

        painter.add(egui::Shape::convex_polygon(
            vec![p1, p2, p3, p4],
            Color32::from_rgba_unmultiplied(r, g, b, alpha),
            Stroke::NONE,
        ));
    }

    if burn_progress > 0.0 {
        let start_r = inner_r + outer_r * 0.11;
        let burn_r = start_r + burn_progress * (outer_r - start_r - 4.0);

        // Gebrannter Bereich
        painter.circle_stroke(
            center,
            (start_r + burn_r) * 0.5,
            Stroke::new(
                (burn_r - start_r).max(1.0),
                Color32::from_rgba_unmultiplied(35, 40, 50, 75),
            ),
        );

        // Sichtbare weiße Daten-Blöcke, die sich auf der CD mitdrehen
        let ring_count = (burn_progress * 10.0) as usize;
        for r_idx in 0..ring_count {
            let track_r = start_r + (r_idx as f32 + 0.5) * ((outer_r - start_r - 4.0) / 10.0);
            let block_angle = angle + r_idx as f32 * 0.9;
            let p_start = center + Vec2::new(block_angle.cos(), block_angle.sin()) * track_r;
let p_end = center + Vec2::new((block_angle + 0.45).cos(), (block_angle + 0.45).sin()) * track_r;
painter.line_segment(
[p_start, p_end],
Stroke::new(2.2, Color32::from_rgba_unmultiplied(255, 255, 255, 110)),
);
}
}
let ring_r = inner_r + outer_r * 0.1;
painter.circle_filled(center, ring_r, Color32::from_rgb(120, 125, 130));
painter.circle_stroke(center, ring_r, Stroke::new(1.2_f32, Color32::from_rgb(80, 85, 90)));
painter.circle_filled(center, inner_r, Color32::BLACK);
painter.circle_stroke(center, inner_r + 3.0, Stroke::new(1.5_f32, Color32::from_rgb(200, 205, 210)));
painter.circle_stroke(center, outer_r, Stroke::new(1.5_f32, Color32::from_rgb(210, 215, 220)));
}