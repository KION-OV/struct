//! Fachzeichen der Bereichsleiste. Vektoren im gleichen Raster wie die Werkzeuge.
use eframe::egui::*;

pub(super) fn zeichnen(id: &str, p: &Painter, c: Pos2, f: Color32) {
    let st = Stroke::new(1.6_f32, f);
    let ort = |[x, y]: [f32; 2]| c + vec2(x, y);
    let zug = |punkte: &[[f32; 2]]| {
        p.add(Shape::line(punkte.iter().copied().map(ort).collect(), st));
    };
    let kasten = |x, y, w, h| {
        p.rect_stroke(
            Rect::from_center_size(c + vec2(x, y), vec2(w, h)),
            2,
            st,
            StrokeKind::Middle,
        );
    };
    match id {
        "tragwerk" => {
            zug(&[[-9., 6.], [-9., -5.], [0., -8.], [9., -5.], [9., 6.]]);
            zug(&[[-8., -5.], [8., -5.]]);
            zug(&[[-9., -5.], [0., 5.], [9., -5.]]);
            for x in [-9., 0., 9.] {
                zug(&[[x - 1.6, 7.], [x + 1.6, 7.]]);
            }
        }
        "massivbau" => {
            zug(&[
                [-8., -5.],
                [3., -8.],
                [9., -4.],
                [9., 5.],
                [-2., 8.],
                [-8., 4.],
                [-8., -5.],
                [-2., -1.],
                [9., -4.],
            ]);
            zug(&[[-2., -1.], [-2., 8.]]);
            for a in [[1.5, 2.], [5.5, 3.8], [5.8, -0.6]] {
                p.circle_filled(ort(a), 0.94, f);
            }
        }
        "bewehrung" => {
            kasten(0., 0., 16., 17.);
            for x in [-4.6, 4.6] {
                for y in [-5., 5.] {
                    p.circle_filled(ort([x, y]), 1.5, f);
                }
            }
            zug(&[[-8., -5.], [-3., 0.]]);
            zug(&[[-4.5, -8.], [0.5, -3.]]);
        }
        "holzbau" => {
            kasten(0., 0., 17., 17.);
            for (r, breite) in [(2.25, 1.4_f32), (5.45, 1.4_f32)] {
                p.circle_stroke(c + vec2(-0.5, 0.5), r, Stroke::new(breite, f));
            }
            zug(&[[3.6, -3.1], [8., -7.5]]);
        }
        "stahlbau" => {
            zug(&[
                [-7., -8.],
                [7., -8.],
                [7., -5.],
                [1.6, -5.],
                [1.6, 5.],
                [7., 5.],
                [7., 8.],
                [-7., 8.],
                [-7., 5.],
                [-1.6, 5.],
                [-1.6, -5.],
                [-7., -5.],
                [-7., -8.],
            ]);
        }
        "geotechnik" => {
            zug(&[
                [-3., -9.],
                [-3., -5.],
                [-7., -5.],
                [-7., -1.],
                [7., -1.],
                [7., -5.],
                [3., -5.],
                [3., -9.],
            ]);
            for y in [2., 6.] {
                zug(&[[-9., y + 0.9], [-4., y], [3., y + 1.5], [9., y - 0.3]]);
            }
        }
        "ausfuehrung" => {
            zug(&[[-9., 3.], [3., -9.], [9., -3.], [-3., 9.], [-9., 3.]]);
            for a in [-6., -3., 0.] {
                zug(&[[a, -a - 6.], [a + 2.3, -a - 3.7]]);
            }
        }
        _ => {
            zug(&[
                [-7., -9.],
                [2., -9.],
                [7., -4.],
                [7., 9.],
                [-7., 9.],
                [-7., -9.],
            ]);
            zug(&[[2., -9.], [2., -4.], [7., -4.]]);
            for y in [0., 4.] {
                zug(&[[-3.5, y], [3.5, y]]);
            }
        }
    }
}
