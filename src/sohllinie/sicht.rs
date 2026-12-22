use super::*;
use crate::{
    arbeit::Ergebnis,
    design::{AQUA, NAVY, RED, WHITE},
    raum::Modus,
};
use eframe::egui::*;

#[derive(Default)]
pub(crate) struct Sicht {
    index: usize,
    fall: String,
    punkt: usize,
    ort: usize,
    cache: Option<(String, R<Profilreihe>)>,
}
fn zahl(ui: &mut Ui, x: &mut f64) {
    ui.add(DragValue::new(x).speed(0.01).max_decimals(6));
}
fn lage(ui: &mut Ui, l: &mut Linie, e: &Ergebnis, ort: &mut usize) {
    let m = &e.m;
    let fl = koeffizienten(m, &l.platte);
    if fl.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Mit Klick auf die Platte setzen");
        ui.selectable_value(ort, 0, "Punkt A");
        ui.selectable_value(ort, 1, "Punkt B");
    });
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width().max(80.), 190.), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 5., NAVY);
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    let mut kanten = BTreeMap::new();
    for (q, _, id) in &m.schalen {
        if *id != l.platte {
            continue;
        }
        for (&i, &j) in q.iter().zip(q.iter().cycle().skip(1)) {
            *kanten.entry((i.min(j), i.max(j))).or_insert(0) += 1;
        }
    }
    for &i in fl.keys() {
        for j in 0..2 {
            lo[j] = lo[j].min(m.punkte[i][j]);
            hi[j] = hi[j].max(m.punkte[i][j]);
        }
    }
    let k = (((r.width() - 32.) as f64) / (hi[0] - lo[0]))
        .min((r.height() - 32.) as f64 / (hi[1] - lo[1]));
    if !k.is_finite() || k <= 0. {
        return;
    }
    let c = [(hi[0] + lo[0]) * 0.5, (hi[1] + lo[1]) * 0.5];
    let punkt =
        |x: [f64; 2]| r.center() + vec2(((x[0] - c[0]) * k) as f32, ((c[1] - x[1]) * k) as f32);
    let ort2 = |i: usize| punkt([m.punkte[i][0], m.punkte[i][1]]);
    for ((i, j), n) in kanten {
        if n == 1 || fl.len() < 1600 {
            p.line_segment(
                [ort2(i), ort2(j)],
                if n == 1 {
                    Stroke::new(1.6_f32, WHITE)
                } else {
                    Stroke::new(0.5_f32, Color32::from_rgb(63, 80, 98))
                },
            );
        }
    }
    if let Some(q) = response
        .interact_pointer_pos()
        .filter(|_| response.clicked())
    {
        let d = q - r.center();
        let mut a = [c[0] + d.x as f64 / k, c[1] - d.y as f64 / k];
        if let Some(i) = fl
            .keys()
            .copied()
            .min_by(|&i, &j| ort2(i).distance_sq(q).total_cmp(&ort2(j).distance_sq(q)))
            .filter(|&i| ort2(i).distance(q) < 5.)
        {
            a = [m.punkte[i][0], m.punkte[i][1]]
        }
        if *ort == 0 {
            l.a = a
        } else {
            l.b = a
        }
        *ort = 1 - *ort;
    }
    let farbe = if geometrie::schneiden(l, m).is_ok() {
        AQUA
    } else {
        Color32::LIGHT_RED
    };
    p.line_segment([punkt(l.a), punkt(l.b)], Stroke::new(2.0_f32, farbe));
    for (a, text) in [(l.a, "A"), (l.b, "B")] {
        p.circle_filled(punkt(a), 4., farbe);
        p.text(
            punkt(a) + vec2(4., -4.),
            Align2::LEFT_BOTTOM,
            text,
            FontId::proportional(13.),
            farbe,
        );
    }
    p.text(
        r.left_top() + vec2(7., 5.),
        Align2::LEFT_TOP,
        "+Y ↑",
        FontId::proportional(11.),
        WHITE,
    );
}
fn diagramm(ui: &mut Ui, q: &Profilreihe, f: &Fall, punkt: &mut usize) {
    let t = &q.stations;
    *punkt = (*punkt).min(t.len() - 1);
    let prof = &f.profile;
    let (r, resp) = ui.allocate_exact_size(
        vec2(ui.available_width().max(128.), 224.),
        Sense::click_and_drag(),
    );
    let p = ui.painter_at(r);
    p.rect_filled(r, 5., NAVY);
    let len = t.last().unwrap().distance_m;
    let x = |i: usize| r.left() + 10. + (r.width() - 20.) * (t[i].distance_m / len) as f32;
    if let Some(pt) = resp.interact_pointer_pos() {
        *punkt = (0..t.len())
            .min_by(|&a, &b| (x(a) - pt.x).abs().total_cmp(&(x(b) - pt.x).abs()))
            .unwrap();
    }
    for (j, a, titel) in [
        (0, &prof.settlement_mm, "Setzung ↓ mm · Sehne weiß"),
        (1, &prof.pressure_k_pa, "Druck ↑ kPa · interpoliert"),
    ] {
        let min = a.iter().copied().fold(f64::INFINITY, f64::min);
        let max = a.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let y0 = r.top() + 110. * j as f32;
        let y = |v: f64| {
            y0 + 67.
                + if j == 0 { 1. } else { -1. }
                    * 34.
                    * ((2. * v - max - min) / (max - min).max(1e-10)) as f32
        };
        p.text(
            pos2(r.left() + 8., y0 + 5.),
            Align2::LEFT_TOP,
            format!("{titel} · {min:.3} … {max:.3}"),
            FontId::proportional(12.),
            WHITE,
        );
        if j == 0 {
            p.line_segment(
                [
                    pos2(x(0), y(a[0])),
                    pos2(x(a.len() - 1), y(*a.last().unwrap())),
                ],
                Stroke::new(1.2_f32, WHITE),
            );
        }
        for i in 1..a.len() {
            p.line_segment(
                [pos2(x(i - 1), y(a[i - 1])), pos2(x(i), y(a[i]))],
                Stroke::new(2.0_f32, AQUA),
            );
        }
        p.circle_filled(pos2(x(*punkt), y(a[*punkt])), 3.6, WHITE);
    }
    p.vline(
        x(*punkt),
        r.y_range(),
        Stroke::new(1.0_f32, Color32::WHITE.gamma_multiply(0.5)),
    );
    ui.horizontal_wrapped(|ui| {
        ui.add(Slider::new(punkt, 0..=t.len() - 1).text("Station"));
        let i = *punkt;
        let a = &t[i];
        ui.label(format!(
            "{:.3} m ab A · X {:.3} / Y {:.3} m",
            a.distance_m, a.xy_m[0], a.xy_m[1]
        ));
        ui.label(format!(
            "s {:.4} mm · zur Sehne {:+.4} mm · p {:.3} kPa",
            prof.settlement_mm[i],
            prof.settlement_mm[i] - prof.chord_mm[i],
            prof.pressure_k_pa[i]
        ));
    });
}
fn eingabe(ui: &mut Ui, l: &mut Linie, s: &System, e: Option<&Ergebnis>, ort: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Bezeichnung");
        ui.add(TextEdit::singleline(&mut l.name).desired_width(165.));
        ComboBox::from_id_salt("platte")
            .selected_text(if l.platte.is_empty() {
                "Bodenplatte"
            } else {
                &l.platte
            })
            .show_ui(ui, |ui| {
                for t in s.teile.iter().filter(|t| t.bettung.is_some()) {
                    ui.selectable_value(&mut l.platte, t.id.clone(), &t.id);
                }
            });
    });
    if let Some(e) = e {
        lage(ui, l, e, ort)
    }
    ui.horizontal_wrapped(|ui| {
        for (v, t) in [(&mut l.a, "A"), (&mut l.b, "B")] {
            ui.label(format!("{t} · X / Y in m"));
            zahl(ui, &mut v[0]);
            zahl(ui, &mut v[1]);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Grenzwerte für");
        for (a, t) in GZG
            .into_iter()
            .zip(["charakteristisch", "häufig", "quasi-ständig"])
        {
            ui.selectable_value(&mut l.familie, a.to_owned(), t);
        }
    });
    for (x, t) in l.grenzen.iter_mut().zip(ZIELE) {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, x);
            ui.label(t);
        });
    }
    ui.label("Projektbeleg mit Gutachten, Ausgabe, Abschnitt und Geltung der Grenzwerte");
    ui.add(
        TextEdit::multiline(&mut l.beleg)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    ui.horizontal_wrapped(|ui| {
        ui.label("Bearbeitet von");
        ui.text_edit_singleline(&mut l.bearbeiter);
    });
    ui.collapsing(format!("Projektvergleich für lokalen Sohldruck · {} GEO-Fälle",l.druck.len()),|ui|{
        ui.label("Freie Kombinationen mit eigenen GEO-Faktoren unter Lasten anlegen. Nur zu G und Q passende Stellungen. Hier zählt der größte Knotendruck der ganzen Platte. Grundbruch getrennt untersuchen.");
        let mut del=None;
        for (i,d) in l.druck.iter_mut().enumerate(){ui.push_id(i,|ui|{
            ui.horizontal_wrapped(|ui|{
                ComboBox::from_id_salt("geo").selected_text(if d.kombination.is_empty(){"Kombination wählen"}else{&d.kombination}).show_ui(ui,|ui|{
                    for f in &s.kombinationen{ui.selectable_value(&mut d.kombination,f.name.clone(),&f.name);}
                });
                if ui.button("Entfernen").clicked(){del=Some(i);}
            });
            if let Some(q)=s.kombinationen.iter().find(|f|f.name==d.kombination){ui.label(format!("Faktoren · {:?}",q.faktoren));}
            ui.add(TextEdit::singleline(&mut d.situation).hint_text("Bemessungssituation"));
            ui.horizontal_wrapped(|ui|{ui.label("Lokaler Vergleichswert [kPa]");zahl(ui,&mut d.widerstand_kpa);});
            ui.add(TextEdit::multiline(&mut d.beleg).hint_text("Beleg zu GEO-Faktoren und Widerstand, Quelle und Abschnitt").desired_rows(2));
        });}
        if let Some(i)=del{l.druck.remove(i);}
        if ui.add_enabled(!s.kombinationen.is_empty(),Button::new("GEO-Fall zuordnen")).clicked(){l.druck.push(Druck::default());}
    });
}

impl Sicht {
    pub(crate) fn waehlen(&mut self, i: usize) {
        self.index = i;
    }
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Vec<Linie>,
        wahl: &mut Option<String>,
        run: &str,
        e: Option<&Ergebnis>,
    ) -> Option<(usize, Modus)> {
        ui.heading("Setzungslinien");
        ui.label("Die Linie folgt den Verschiebungen der Platte. Alle Werte einer Kurve stammen aus derselben Kombination. Der Boden außerhalb des lokalen Federmodells bleibt gesondert zu prüfen.");
        let platte = s
            .teile
            .iter()
            .filter(|t| t.bettung.is_some())
            .min_by_key(|t| Some(&t.id) != wahl.as_ref())
            .map(|t| t.id.clone());
        if platte.is_none() {
            ui.label("Im System an einer horizontalen Platte die Flächenbettung mit Gutachten eintragen.");
        }
        let mut del = false;
        self.index = self.index.min(v.len().saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            if !v.is_empty() {
                ComboBox::from_id_salt("linien")
                    .selected_text(&v[self.index].name)
                    .show_ui(ui, |ui| {
                        for (i, t) in v.iter().enumerate() {
                            ui.selectable_value(
                                &mut self.index,
                                i,
                                format!("{} · {}", t.name, t.platte),
                            );
                        }
                    });
                if ui.button("Entfernen").clicked() {
                    del = true
                }
            }
            if ui
                .add_enabled(
                    platte.is_some() && v.len() < 128,
                    Button::new("Linie anlegen"),
                )
                .clicked()
            {
                self.index = v.len();
                let name = (1..)
                    .map(|i| format!("S{i:02}"))
                    .find(|n| !v.iter().any(|q| q.name == *n))
                    .unwrap();
                v.push(Linie {
                    name,
                    platte: platte.unwrap(),
                    ..Default::default()
                });
                self.ort = 0;
            }
        });
        if del {
            v.remove(self.index);
            self.cache = None;
            return None;
        }
        let l = v.get_mut(self.index)?;
        let alt = l.schluessel(run);
        ui.push_id(self.index, |ui| eingabe(ui, l, s, e, &mut self.ort));
        let key = l.schluessel(run);
        if alt != key {
            l.neu_bewerten();
        }
        let name = l.name.trim().to_owned();
        if v.iter().filter(|t| t.name.trim() == name).count() != 1 {
            ui.colored_label(RED, "Eindeutige Linienbezeichnung wählen.");
            return None;
        }
        let l = &mut v[self.index];
        let Some(e) = e else {
            ui.label("Nach der Gesamtberechnung die Messpunkte im Grundriss setzen.");
            return None;
        };
        if self.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            self.cache = Some((key.clone(), rechnen(l, s, run, &e.m, &e.l)));
            self.fall.clear();
            self.punkt = 0;
        }
        let q = match &self.cache.as_ref()?.1 {
            Err(x) => {
                ui.colored_label(RED, x);
                return None;
            }
            Ok(q) => q,
        };
        if let Some(v) = q
            .cases
            .iter()
            .find(|f| f.case == q.controlling_case)
            .and_then(|f| f.vergleich(l))
        {
            let titel = if q.exceeded {
                "Grenze überschritten"
            } else {
                "Maßgebender Vergleich"
            };
            let hinweis = format!("{titel} · {} · {}", q.controlling_case, v.detail);
            if q.exceeded {
                ui.colored_label(RED, hinweis);
            } else {
                ui.strong(hinweis);
            }
        }
        for t in &q.warnings {
            ui.colored_label(RED, t);
        }
        if !q.cases.iter().any(|f| f.case == self.fall) {
            self.fall = q.controlling_case.clone()
        }
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("lastfall")
                .selected_text(&self.fall)
                .show_ui(ui, |ui| {
                    for t in &q.cases {
                        ui.selectable_value(
                            &mut self.fall,
                            t.case.clone(),
                            format!(
                                "{} · {}{}",
                                t.case,
                                t.family,
                                if t.exceeded { " · überschritten" } else { "" }
                            ),
                        );
                    }
                });
            if ui.button("Maßgebende Kombination").clicked() {
                self.fall = q.controlling_case.clone();
            }
        });
        let f = q.cases.iter().find(|f| f.case == self.fall)?;
        ui.label(format!(
            "{} · {} · {}",
            f.family,
            f.case,
            f.factors
                .iter()
                .map(|(k, v)| format!("{v} × {k}"))
                .collect::<Vec<_>>()
                .join(" + ")
        ));
        diagramm(ui, q, f, &mut self.punkt);
        let x = &f.profile;
        for (i, k) in [x.delta_mm, x.tilt_mrad, x.sag_mm, x.critical_slope_mrad]
            .into_iter()
            .enumerate()
        {
            let quote = f
                .ratios
                .map(|v| format!(" · {:.1} %", 100. * v[i]))
                .unwrap_or_default();
            let text = format!("{} · {k:+.4}{quote}", ZIELE[i]);
            if f.ratios.is_some_and(|v| v[i] > 1.) {
                ui.colored_label(RED, text);
            } else {
                ui.label(text);
            }
        }
        let j = x.critical_segment;
        ui.label(format!("Größter Sehnenabstand bei {:.3} m · größte relative Neigung zwischen {:.3} und {:.3} m",q.stations[x.sag_at].distance_m,q.stations[j].distance_m,q.stations[j+1].distance_m));
        ui.label(format!(
            "Platte · {:.3} m² · höchste Pressung {:.2} kPa an K{} · Σ Rz {:.2} kN",
            q.area_m2, f.max_pressure, f.node, f.reaction
        ));
        if let Some(v) = f.vergleich(l).filter(|_| f.pressure_ratio.is_some()) {
            let t = format!("GEO-Projektvergleich · {}", v.detail);
            if v.anteil > 1. {
                ui.colored_label(RED, t);
            } else {
                ui.label(t);
            }
        }
        if f.pressure_ratio.is_none() && f.ratios.is_none() {
            ui.label("Diese GZG-Familie dient nur zur Information.");
        }
        let mut ziel = None;
        ui.horizontal_wrapped(|ui| {
            for (typ, t) in [
                (Modus::Setzung, "Setzung in 3D"),
                (Modus::Sohldruck, "Druck in 3D"),
            ] {
                if ui.button(t).clicked() {
                    *wahl = Some(l.platte.clone());
                    ziel = Some((f.index, typ));
                }
            }
        });
        if l.bestaetigt == key {
            ui.label("Eingabe für den aktuellen Lauf bestätigt. Keine Bemessungsfreigabe.");
            if ui.button("Bestätigung zurücknehmen").clicked() {
                l.neu_bewerten();
            }
        } else if ui
            .button("Messstrecke und Projektvorgaben für diesen Lauf bestätigen")
            .clicked()
        {
            l.bestaetigt = key;
        }
        ziel
    }
}
