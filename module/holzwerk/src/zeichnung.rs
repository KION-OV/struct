use crate::{design::*, werk::*};
use eframe::egui::*;
#[derive(Default)]
pub struct Kamera {
    sicht: usize,
    winkel: f64,
    zoom: f32,
    abstand: f64,
    pub stift: usize,
}
impl Kamera {
    pub fn bild(&mut self, ui: &mut Ui, g: &Gruppe, befunde: &[crate::werkzeug::Befund]) {
        if self.zoom == 0. {
            self.zoom = 1.;
            self.winkel = 28.;
            self.abstand = 1.
        }
        ui.horizontal_wrapped(|ui| {
            for (i, s) in ["Einbaulage", "Explosion", "Schnitt"].iter().enumerate() {
                ui.selectable_value(&mut self.sicht, i, *s);
            }
            if self.sicht != 2 {
                ui.add(DragValue::new(&mut self.winkel).suffix("°"));
            }
            if self.sicht == 1 {
                ui.add(
                    DragValue::new(&mut self.abstand)
                        .speed(0.01)
                        .range(0.1..=4.)
                        .prefix("Abstand × "),
                );
            }
            ui.add(
                DragValue::new(&mut self.zoom)
                    .speed(0.01)
                    .range(0.2..=10.)
                    .prefix("Zoom × "),
            );
            if ui.button("Einpassen").clicked() {
                self.zoom = 1.;
            }
        });
        self.stift = self.stift.min(g.stifte.len().saturating_sub(1));
        if !g.stifte.is_empty() {
            ComboBox::from_id_salt("achse")
                .selected_text(format!("Stift {}", g.stifte[self.stift].id))
                .show_ui(ui, |ui| {
                    for (i, s) in g.stifte.iter().enumerate() {
                        ui.selectable_value(&mut self.stift, i, &s.id);
                    }
                });
        }
        let schnitt = self.sicht == 2;
        let (s, c) = self.winkel.to_radians().sin_cos();
        let n = if schnitt {
            let Some(n) = g
                .stifte
                .get(self.stift)
                .and_then(|s| unit(s.achse.richtung))
            else {
                ui.label("Für den Schnitt eine Stiftachse angeben.");
                return;
            };
            n
        } else {
            [s, -c, 0.52]
        };
        let x = unit(cross([0., 0., 1.], n)).unwrap_or([1., 0., 0.]);
        let y = unit(cross(n, x)).unwrap();
        let mut punkte = vec![];
        let mut linien: Vec<(V, V, Color32, f32)> = vec![];
        let mut namen = vec![];
        let mut kreise = vec![];
        let size = g
            .teile
            .iter()
            .filter(|t| t.geometrie())
            .map(|t| norm(t.mass))
            .fold(1., f64::max);
        let funde = g.funde();
        for (i, t) in g.teile.iter().enumerate().filter(|(_, t)| t.geometrie()) {
            let off = if self.sicht == 1 {
                mul(
                    x,
                    (i as f64 - (g.teile.len() - 1) as f64 * 0.5) * size * self.abstand,
                )
            } else {
                [0.; 3]
            };
            let ort = |p| add(t.ort(p), off);
            for f in befunde
                .iter()
                .filter(|f| f.gruppe == g.id && f.teil == t.id)
            {
                for stelle in &f.maschine.stellen {
                    let p = add(stelle.projekt, off);
                    kreise.push((p, 5., RED));
                    namen.push((p, stelle.grund.clone()));
                }
                if let Some(s) = f
                    .werkzeug
                    .as_ref()
                    .and_then(|w| w.schritt.as_ref())
                    .and_then(|a| t.aufspannungen.iter().find(|s| s.id == a.aufspannung))
                {
                    for x in &f.maschine.fahrten {
                        linien.push((
                            add(s.projekt(t, x.von), off),
                            add(s.projekt(t, x.bis), off),
                            if f.offen.is_empty() { GUT } else { RED },
                            1.,
                        ));
                    }
                    for z in &s.zonen {
                        let e = z.ecken(s, t).map(|p| add(p, off));
                        for k in 0..8 {
                            for bit in [1, 2, 4] {
                                if k & bit == 0 {
                                    linien.push((e[k], e[k | bit], SUB, 1.));
                                }
                            }
                        }
                        namen.push((e[0], z.id.clone()));
                    }
                }
                let farbe = if f.offen.is_empty() { GUT } else { RED };
                if let Some((a, b)) = f.weg {
                    linien.push((add(a, off), add(b, off), farbe, 2.5));
                    namen.push((add(a, off), f.vorgang.clone()));
                }
                if !f.offen.is_empty() {
                    kreise.push((add(f.ort, off), 4., RED));
                }
            }
            let col = if t.holz {
                Color32::from_rgb(161, 110, 57)
            } else {
                SUB
            };
            let profil = t.profil();
            for (i, q) in profil.iter().enumerate() {
                let [a, b] = t.stirn(*q).map(ort);
                let [u, v] = t.stirn(profil[(i + 1) % profil.len()]).map(ort);
                linien.extend([(a, b, col, 1.3), (a, u, col, 1.3), (b, v, col, 1.3)]);
            }
            namen.push((ort(t.stirn(profil[0])[0]), t.id.clone()));
            for r in &t.form.abtrag {
                let ecken: [V; 8] = std::array::from_fn(|k| {
                    ort(add(
                        r.start,
                        std::array::from_fn(|j| if k & (1 << j) == 0 { 0. } else { r.mass[j] }),
                    ))
                });
                for (k, a) in ecken.iter().enumerate() {
                    for bit in [1, 2, 4] {
                        if k & bit == 0 {
                            linien.push((*a, ecken[k | bit], WARNUNG, 1.8));
                        }
                    }
                }
                namen.push((ecken[0], r.id.clone()));
            }
            if t.holz {
                if let Some(d) = unit(t.faser) {
                    let center = mul(t.mass, 0.5);
                    let end = ort(add(center, mul(d, norm(t.mass) * 0.18)));
                    linien.push((ort(center), end, col, 2.));
                    namen.push((end, "Faser".into()));
                }
            }
            for b in &t.bohrungen {
                if b.achse.ok() {
                    let a = ort(b.achse.start);
                    let z = ort(b.achse.ende());
                    linien.push((a, z, TEAL, 2.));
                    if b.sack {
                        namen.push((z, format!("{} · Sack {:.1}", b.id, b.achse.laenge)));
                        kreise.push((z, 2., WARNUNG));
                    }
                    kreise.push((a, b.achse.durchmesser / 2., TEAL));
                }
            }
        }
        for (i, s) in g.stifte.iter().enumerate().filter(|(_, s)| s.achse.ok()) {
            let col = if funde.iter().any(|f| f.stift == s.id && f.status != "Passt")
                || s.teile.len() < 2
            {
                RED
            } else {
                GUT
            };
            let a = s.achse.start;
            linien.push((
                a,
                s.achse.ende(),
                col,
                if i == self.stift { 4. } else { 2. },
            ));
            kreise.push((a, s.achse.durchmesser / 2., col));
            namen.push((a, s.id.clone()));
        }
        let proj = |v: V| pos2(dot(v, x) as f32, -dot(v, y) as f32);
        for (a, b, _, _) in &linien {
            punkte.push(proj(*a));
            punkte.push(proj(*b));
        }
        if punkte.is_empty() {
            ui.label(txt("Maße und Lage bestätigen, um die Geometrie zu sehen."));
            return;
        }
        let bounds = Rect::from_points(&punkte);
        let w = ui.available_width();
        let h = (w * 0.45).clamp(215., 390.);
        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let p = ui.painter_at(r);
        p.rect_filled(r, 8, PAPER);
        if resp.dragged() && !schnitt {
            self.winkel += resp.drag_delta().x as f64 * 0.35;
        }
        let scale = ((w - 90.).max(20.) / bounds.width().max(1.))
            .min((h - 58.) / bounds.height().max(1.))
            * self.zoom;
        let at = |q| r.center() + (proj(q) - bounds.center()) * scale;
        for (a, b, c, l) in linien {
            p.line_segment([at(a), at(b)], Stroke::new(l, c));
        }
        for (a, r, c) in kreise {
            p.circle_stroke(
                at(a),
                (r as f32 * scale).clamp(4., 1000.),
                Stroke::new(1.7_f32, c),
            );
        }
        for (q, id) in namen {
            p.text(
                at(q) + vec2(4., -4.),
                Align2::LEFT_BOTTOM,
                id,
                FontId::proportional(12.),
                INK,
            );
        }
        if let Some(pos) = resp.interact_pointer_pos() {
            for (i, s) in g.stifte.iter().enumerate() {
                if s.achse.ok() && at(s.achse.start).distance(pos) < 14. {
                    self.stift = i;
                }
            }
        }
        ui.label(txt(if schnitt {
            "Bohrbild normal zur gewählten Stiftachse · Türkis = Bohrung"
        } else {
            "Ziehen dreht die Ansicht · Türkis = Bohrung · Rot = Zuordnung offen"
        }));
    }
}
