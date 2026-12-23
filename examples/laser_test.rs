use eframe::egui::{self, Color32, Painter, Pos2, Stroke};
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

struct CdBurnerApp {
    angle: f32,
    progress: f32,
    phase: BurnPhase,
    transition: f32,
}

impl CdBurnerApp {
    fn new() -> Self {
        Self {
            angle: 0.0,
            progress: 0.0,
            phase: BurnPhase::SlideIn,
            transition: 0.0,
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
                    self.phase = BurnPhase::Burning;
                }
            }
            BurnPhase::Burning => {
                self.progress += 0.004;
                if self.progress >= 1.0 {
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
            let center = Pos2::new(rect.center().x + 30.0, rect.center().y);
            let bottom_start = Pos2::new(center.x, rect.bottom() + outer_r + 20.0);
            let top_exit = Pos2::new(center.x, rect.top() - outer_r - 20.0);

            let ease = |t: f32| t * t * (3.0 - 2.0 * t);

            let (curr_pos, curr_burn) = match self.phase {
                BurnPhase::SlideIn => {
                    let t = ease(self.transition);
                    (bottom_start.lerp(center, t), 0.0)
                }
                BurnPhase::Burning => (center, self.progress),
                BurnPhase::SlideOut => {
                    let t = ease(self.transition);
                    (center.lerp(top_exit, t), 1.0)
                }
            };

            draw_cd(painter, curr_pos, outer_r, self.angle, curr_burn);

            if self.phase == BurnPhase::Burning {
                let inner_r = outer_r * 0.14;
                let burn_radius = inner_r + 18.0 + self.progress * (outer_r - inner_r - 24.0);
                let hit_pos = curr_pos + egui::vec2(-burn_radius, 0.0);
                let laser_origin = Pos2::new(rect.left(), hit_pos.y - 35.0);

                for step in (1..=8).rev() {
                    let r = step as f32 * 6.5;
                    let alpha = (28 - step * 3) as u8;
                    painter.circle_filled(
                        hit_pos + egui::vec2(-4.0, -8.0),
                        r,
                        Color32::from_rgba_unmultiplied(255, 70, 50, alpha),
                    );
                }

                painter.line_segment(
                    [laser_origin, hit_pos],
                    Stroke::new(6.0_f32, Color32::from_rgba_unmultiplied(255, 20, 20, 70)),
                );
                painter.line_segment(
                    [laser_origin, hit_pos],
                    Stroke::new(2.2_f32, Color32::from_rgb(255, 60, 60)),
                );
                painter.circle_filled(hit_pos, 3.5, Color32::from_rgb(255, 210, 200));
            }
        });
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
        painter.circle_stroke(
            center,
            (start_r + burn_r) * 0.5,
            Stroke::new(
                (burn_r - start_r).max(1.0),
                Color32::from_rgba_unmultiplied(35, 40, 50, 60),
            ),
        );
    }

    let ring_r = inner_r + outer_r * 0.1;
    painter.circle_filled(center, ring_r, Color32::from_rgb(120, 125, 130));
    painter.circle_stroke(center, ring_r, Stroke::new(1.2_f32, Color32::from_rgb(80, 85, 90)));
    painter.circle_filled(center, inner_r, Color32::BLACK);
    painter.circle_stroke(center, inner_r + 3.0, Stroke::new(1.5_f32, Color32::from_rgb(200, 205, 210)));
    painter.circle_stroke(center, outer_r, Stroke::new(1.5_f32, Color32::from_rgb(210, 215, 220)));
}
