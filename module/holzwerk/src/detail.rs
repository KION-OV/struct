use crate::{anschluss::*, anzeige::band, design::*, fach::Fach, plan::Plan};
use eframe::egui::*;

#[derive(Default, PartialEq, Clone, Copy)]
enum Sicht {
    Einbau,
    #[default]
    Explosion,
    Schnitt,
}
#[derive(Default)]
pub struct Detail {
    sicht: Sicht,
    wahl: usize,
    name: String,
    geprueft: Option<String>,
    fehler: String,
}
impl Detail {
    pub fn schnitt(&mut self) {
        self.sicht = Sicht::Schnitt;
    }
    pub fn waehlen(&mut self, i: usize) {
        self.wahl = i;
        self.schnitt();
    }

    fn versatz(&self, i: usize) -> Punkt {
        if self.sicht == Sicht::Explosion {
            [[0, 0, 0], [268, 0, 0], [35, 0, 0], [268, -165, 0]][i]
        } else {
            [0; 3]
        }
    }
    fn zeichnen(&mut self, ui: &mut Ui, m: &Modell) {
        ui.horizontal_wrapped(|ui| {
            for (v, t) in [
                (Sicht::Einbau, "Einbaulage"),
                (Sicht::Explosion, "Explosion"),
                (Sicht::Schnitt, "Schnitt XZ"),
            ] {
                ui.selectable_value(&mut self.sicht, v, t);
            }
        });
        let w = ui.available_width();
        let h = (w * 0.55).clamp(210., 350.);
        let (r, response) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let p = ui.painter_at(r);
        p.rect_filled(r, 9, PAPER);
        let schnitt = self.sicht == Sicht::Schnitt;
        let (cx, k) = match self.sicht {
            Sicht::Schnitt => (92., ((w - 52.) / 205.).min((h - 48.) / 160.)),
            Sicht::Explosion => (255., ((w - 30.) / 935.).min((h - 52.) / 570.)),
            Sicht::Einbau => (120., ((w - 30.) / 670.).min((h - 52.) / 520.)),
        };
        let proj = |[x, y, z]: Punkt| {
            let (x, y, z) = (x as f32 - cx, y as f32, z as f32);
            r.center()
                + k * if schnitt {
                    vec2(x, -z)
                } else {
                    vec2(x + y * 0.46, -z + x * 0.14 - y * 0.32)
                }
        };
        let mut mark = vec![];
        let offen = m.offen();
        for index in [0, 1, 2] {
            if schnitt && index != 2 {
                continue;
            }
            let t = &m.teile[index];
            let off = self.versatz(index);
            let at = |q| proj(plus(t.ort(q), off));
            let [a, b, c] = t.mass;
            let corners = [
                [0, 0, 0],
                [a, 0, 0],
                [a, b, 0],
                [0, b, 0],
                [0, 0, c],
                [a, 0, c],
                [a, b, c],
                [0, b, c],
            ]
            .map(at);
            let farben = if index == 2 {
                [[115, 139, 160], [186, 203, 218], [152, 175, 195]]
            } else {
                [[191, 144, 99], [246, 218, 180], [228, 186, 141]]
            };
            for (j, face) in (if index == 0 {
                [[0, 1, 2, 3], [1, 2, 6, 5], [0, 1, 5, 4]]
            } else {
                [[1, 2, 6, 5], [4, 5, 6, 7], [0, 1, 5, 4]]
            })
            .iter()
            .enumerate()
            {
                if schnitt && j != 2 {
                    continue;
                }
                let [red, g, b] = farben[j];
                let alpha = if self.sicht == Sicht::Einbau && index == 2 {
                    100
                } else {
                    255
                };
                p.add(Shape::convex_polygon(
                    face.iter().map(|&i| corners[i]).collect(),
                    Color32::from_rgba_unmultiplied(red, g, b, alpha),
                    Stroke::new(0.8_f32, Color32::from_black_alpha(65)),
                ));
            }
            if let Some(axis) = t.faser {
                let start = at([a / 2, 0, c / 2]);
                p.arrow(
                    start,
                    at(plus([a / 2, 0, c / 2], axis.map(|x| x * 64))) - start,
                    Stroke::new(1.6_f32, SUB),
                );
            }
            if index == 0 {
                continue;
            }
            for (i, s) in m.stifte.iter().enumerate() {
                let mut xyz = s.start;
                xyz[1] = t.ursprung[1];
                let center = proj(plus(xyz, off));
                let radius = (k * s.durchmesser as f32 / 2.).max(4.);
                let color = if index == 2 && offen.contains(&i) {
                    RED
                } else {
                    GUT
                };
                if let Some(l) = if index == 2 {
                    m.blech.bohrungen[i]
                } else {
                    m.holz[i]
                } {
                    let pos = at(l.start);
                    p.circle_filled(pos, (k * l.durchmesser as f32 / 2.).max(3.), WHITE);
                    p.circle_stroke(
                        pos,
                        (k * l.durchmesser as f32 / 2.).max(3.),
                        Stroke::new(1.5_f32, color),
                    );
                    if l.richtung != s.richtung {
                        p.line_segment(
                            [pos - vec2(12., 0.), pos + vec2(12., 0.)],
                            Stroke::new(3_f32, RED),
                        );
                    }
                }
                if index == 2 {
                    mark.push((center, i));
                    p.circle_stroke(
                        center,
                        radius + 3.,
                        Stroke::new(if self.wahl == i { 3_f32 } else { 1_f32 }, color),
                    );
                    p.text(
                        center + vec2(0., -radius - 5.),
                        Align2::CENTER_BOTTOM,
                        format!("{:02}", i + 1),
                        FontId::proportional(12.),
                        INK,
                    );
                }
                if !schnitt && index == 1 {
                    let d = self.versatz(3);
                    let start = proj(plus(s.start, d));
                    let end = proj(plus(plus(s.start, d), s.richtung.map(|v| v * s.tiefe)));
                    p.line_segment([start, end], Stroke::new(radius * 1.6, SUB));
                    p.circle_filled(start, radius, if self.wahl == i { TEAL } else { NAVY });
                    mark.push((start, i));
                }
            }
        }
        if let Some(pos) = response.interact_pointer_pos() {
            for (q, i) in mark {
                if q.distance(pos) < 16. {
                    self.wahl = i
                }
            }
        }
        p.text(
            r.left_top() + vec2(12., 10.),
            Align2::LEFT_TOP,
            format!("H-08   /   B-08   R{}    ·    Beispiel", m.blech.revision),
            FontId::proportional(13.),
            INK,
        );
        p.text(
            r.left_bottom() + vec2(12., -8.),
            Align2::LEFT_BOTTOM,
            if schnitt {
                "Ring = Sollachse    ·    Weiß = Bohrung"
            } else {
                "S-03    /    B-08    /    T-08       ·       Pfeil = Faser"
            },
            FontId::proportional(12.),
            SUB,
        );
    }
    pub fn zeigen(&mut self, ui: &mut Ui, f: &mut Fach, plan: &Plan) {
        if let Err(e) = crate::fach::auftrag(plan) {
            ui.colored_label(RED, e);
            return;
        }
        let m = &mut f.modell;
        self.zeichnen(ui, m);
        if f.korrektur.is_some() {
            ui.label(txt("Die Ansicht zeigt die eingebaute Revision. Der Vergleich unten zeigt die vorgeschlagene Änderung."));
        }
        ui.horizontal_wrapped(|ui| {
            for i in 0..4 {
                ui.selectable_value(&mut self.wahl, i, format!("ST-{:02}", i + 1));
            }
            ui.label("Toleranz ±");
            if ui
                .add(DragValue::new(&mut m.toleranz).range(0..=10).suffix(" mm"))
                .changed()
            {
                f.frage.clear();
                f.entwurf = None;
                self.geprueft = None;
            }
        });
        let n = self.wahl;
        let s = m.stifte[n];
        ui.label(txt(format!(
            "Achse {:?} mm · Richtung {:?} · Ø {} × {} mm",
            s.start, s.richtung, s.durchmesser, s.tiefe
        )));
        for b in &m.pruefen()[2 * n..2 * n + 2] {
            let delta = b
                .abstand_quadrat
                .map(|d| format!(" · Δ {:.2} mm", (d as f64).sqrt()))
                .unwrap_or_default();
            ui.colored_label(
                if b.status == "Passt" { GUT } else { WARNUNG },
                format!("{}   {}{}", b.bohrung, b.status, delta),
            );
        }
        ui.collapsing("Einbaulage und Herkunft", |ui| {
            for t in &m.teile {
                ui.label(format!(
                    "{} · {} · {:?} mm · Ursprung {:?} · Basis {:?} · Faser {:?}",
                    t.id,
                    t.quelle,
                    t.mass,
                    t.ursprung,
                    t.basis,
                    t.faser.map(|a| t.richtung(a))
                ));
            }
            ui.add(Label::new(txt(format!("SHA-256 · {}", m.transformation()))).wrap());
        });
        ui.separator();
        band(ui, "Blech vergleichen");
        if f.korrektur.is_none()
            && ui
                .add_enabled(
                    f.vorher.len() < 32,
                    Button::new("Neue Blechrevision vorbereiten"),
                )
                .clicked()
        {
            f.korrektur = Some(Bild {
                revision: m.blech.revision + 1,
                ..m.blech.clone()
            });
            self.geprueft = None;
        }
        let mut apply = false;
        if let Some(b) = &mut f.korrektur {
            ui.label(format!(
                "R{} → R{} · Beispielwerte in mm",
                m.blech.revision, b.revision
            ));
            ui.horizontal_wrapped(|ui| {
                for (count, label) in [(0, "Ohne Daten"), (3, "Drei Treffer"), (4, "Alle vier")] {
                    if ui.button(label).clicked() {
                        b.bohrungen = std::array::from_fn(|i| (i < count).then(|| m.soll(i)));
                    }
                }
            });
            let mut has = b.bohrungen[n].is_some();
            if ui
                .checkbox(&mut has, format!("Bohrung {:02} erfasst", n + 1))
                .changed()
            {
                b.bohrungen[n] = has.then(|| m.soll(n));
            }
            if let Some(l) = &mut b.bohrungen[n] {
                ui.horizontal_wrapped(|ui| {
                    for (name, v, max, min) in [
                        ("X", &mut l.start[0], 185, 0),
                        ("Tiefe", &mut l.tiefe, 50, 1),
                        ("Ø", &mut l.durchmesser, 40, 1),
                    ] {
                        ui.label(name);
                        ui.add(DragValue::new(v).range(min..=max));
                    }
                    ui.label("Z");
                    ui.add(DragValue::new(&mut l.start[2]).range(0..=160));
                    ui.selectable_value(&mut l.richtung, [0, 1, 0], "Achse Y");
                    ui.selectable_value(&mut l.richtung, [1, 0, 0], "Achse X");
                });
            }
            let neu = m.mit_blech(b.clone());
            vergleich(ui, m, &neu);
            let mut cancel = false;
            ui.horizontal_wrapped(|ui| {
                apply = primary(ui, "Revision übernehmen").clicked();
                cancel = ui.button("Abbrechen").clicked();
            });
            if cancel {
                f.korrektur = None
            }
        }
        if apply {
            f.uebernehmen();
            self.sicht = Sicht::Schnitt;
            self.wahl = f.modell.offen().first().copied().unwrap_or(n);
            return;
        }
        for old in f.vorher.iter().rev() {
            ui.collapsing(
                format!("R{} mit aktuellem Blech vergleichen", old.blech.revision),
                |ui| vergleich(ui, old, &f.modell),
            );
        }
        ui.separator();
        band(ui, "Stückliste · Werkstatt gesperrt");
        liste(ui, &f.modell);
        if f.modell.offen().is_empty() && f.korrektur.is_none() {
            ui.label(txt(
                "Nur Rollentest Werkplanung. Keine bestätigten Rechte oder Fertigungsfreigabe.",
            ));
            ui.add(
                TextEdit::singleline(&mut self.name)
                    .hint_text("Prüfperson im Beispiel")
                    .char_limit(80),
            );
            let key = hash(&(&f.modell, &self.name));
            let mut ok = self.geprueft.as_ref() == Some(&key);
            if ui
                .checkbox(&mut ok, "Zuordnung und Stückliste geprüft")
                .changed()
            {
                self.geprueft = ok.then_some(key)
            }
            if ui
                .add_enabled(
                    ok && !self.name.trim().is_empty()
                        && f.ausgaben.len() < 32
                        && !f.ausgaben.iter().any(|a| a.stand == f.modell),
                    Button::new("Beispielstand festschreiben"),
                )
                .clicked()
            {
                f.ausgeben(&self.name, ok);
                self.geprueft = None;
            }
        } else {
            ui.label(txt(
                "Vor einer Ausgabe alle Achsen und die laufende Korrektur klären.",
            ));
        }
        for a in &f.ausgaben {
            ui.collapsing(
                format!(
                    "Testauszug R{} · {} · {}",
                    a.stand.blech.revision,
                    a.name,
                    &a.pruefwert[..10]
                ),
                |ui| liste(ui, &a.stand),
            );
        }
        ui.separator();
        band(ui, "Rückgabe an PLAN · lokaler Entwurf");
        if f.frage.is_empty() {
            ui.label(txt(
                "Der KI-Agent kann den Prüftext vorbereiten. Es wird nichts versendet.",
            ));
        } else {
            if ui
                .add(
                    TextEdit::multiline(&mut f.frage)
                        .desired_width(f32::INFINITY)
                        .char_limit(1000),
                )
                .changed()
            {
                f.entwurf = None;
            }
            if ui
                .add_enabled(
                    f.entwurf.is_none() && f.korrektur.is_none(),
                    Button::new("Prüftext in timber.check übernehmen"),
                )
                .clicked()
            {
                match f.rueckgabe(plan) {
                    Ok(v) => {
                        f.entwurf = Some(v);
                        self.fehler.clear()
                    }
                    Err(e) => self.fehler = e,
                }
            }
        }
        if !self.fehler.is_empty() {
            ui.colored_label(RED, &self.fehler);
        }
        if f.korrektur.is_none() {
            if let Some(v) = &f.entwurf {
                ui.label(txt("P27 · timber-test-01 · Beispiel · keine Übertragung"));
                let json = serde_json::to_string_pretty(v).unwrap();
                ui.collapsing("Auftrag und Ergebnis ansehen", |ui| {
                    ScrollArea::vertical()
                        .max_height(225.)
                        .show(ui, |ui| ui.monospace(&json));
                });
                if ui.button("JSON in die Zwischenablage").clicked() {
                    match f.kopie(plan) {
                        Ok(t) => {
                            ui.ctx().copy_text(t);
                            self.fehler.clear()
                        }
                        Err(e) => self.fehler = e,
                    }
                }
                if ui.button("Rückgabe zurücknehmen").clicked() {
                    f.entwurf = None
                }
            }
        }
    }
}
fn vergleich(ui: &mut Ui, a: &Modell, b: &Modell) {
    let alt = a.pruefen();
    let neu = b.pruefen();
    for i in (1..8).step_by(2) {
        ui.label(format!(
            "{}    {} → {}",
            alt[i].stift, alt[i].status, neu[i].status
        ));
    }
}
fn liste(ui: &mut Ui, m: &Modell) {
    for (id, rev, l, n) in m.liste() {
        ui.label(format!("{n} ×  {id}   ·   R{rev}   ·   {l} mm"));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wechsel_erhaelt_einbaulage() {
        let p = Plan::beispiel();
        let mut f = Fach::default().vorschlag();
        let c = Context::default();
        style(&c);
        let mut d = Detail::default();
        let vorher = f.rueckgabe(&p).unwrap();
        for sicht in [
            Sicht::Einbau,
            Sicht::Explosion,
            Sicht::Schnitt,
            Sicht::Einbau,
        ] {
            d.sicht = sicht;
            let _ = c.run(Default::default(), |c| {
                CentralPanel::default().show(c, |ui| d.zeigen(ui, &mut f, &p));
            });
            assert_eq!(d.versatz(1) != [0; 3], sicht == Sicht::Explosion);
            assert_eq!(f.rueckgabe(&p).unwrap(), vorher);
        }
        let t = &f.modell.teile[0];
        assert_eq!(t.richtung(t.faser.unwrap()), [0, 0, 1]);
        assert_eq!(t.lokal(t.ort([10, 22, 32])), [10, 22, 32]);
    }
}
