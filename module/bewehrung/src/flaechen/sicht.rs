use super::*;
use eframe::egui::{
    self, Color32, ComboBox, DragValue, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub struct Sicht {
    gebaeude: super::gebaeude::Sicht,
    lagenwahl: super::lagenwahl::Sicht,
    aktiv: usize,
    seite: usize,
    lage: usize,
    filter: String,
    nummer: usize,
    loeschen: bool,
    pfad: String,
    ausgabe: String,
    info: String,
    fehler: bool,
    uebernahme: Option<import::Bericht>,
    auswahl: Vec<bool>,
    arbeit: Option<(String, Receiver<R<Ergebnis>>)>,
    result: Option<Ergebnis>,
    darstellung: usize,
    varianten: super::varianten::Sicht,
    deckungsgeometrie: Option<(String, R<crate::betondeckung::Geometrie>)>,
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64) {
    ui.label(name);
    ui.add(DragValue::new(x).speed(0.5).max_decimals(4));
}
fn eingabe(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(egui::TextEdit::singleline(v).desired_width(ui.available_width()));
}
fn optional(ui: &mut Ui, name: &str, v: &mut Option<f64>) {
    let mut aktiv = v.is_some();
    if ui.checkbox(&mut aktiv, name).changed() {
        *v = aktiv.then_some(0.)
    }
    if let Some(q) = v {
        ui.add(DragValue::new(q).suffix(" mm").speed(1.));
    }
}
fn grundlage(ui: &mut Ui, f: &mut Feld, p: &Plan) {
    if let Some(h) = &f.herkunft {
        ui.strong(format!(
            "{} · {} · {} · {}",
            gebaeude::titel(f, p),
            h.land,
            h.region,
            h.stoff
        ));
        ui.label(&h.regel);
        if h.probe {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Synthetische Einwirkungen aus STRUCT. Keine Projektfreigabe.",
            );
        }
        if !h.geprueft {
            ui.label("Der STRUCT-Bericht ist noch ungeprüft.");
        }
        ui.collapsing("Herkunft und Kombinationsfaktoren", |ui| {
            ui.label(format!("{} · {}", h.modell, h.quelle));
            ui.label(format!("Lauf {}", h.lauf));
            ui.label(format!("PLAN {}", h.snapshot));
            ui.label(format!("Bericht {}", h.bericht));
            for (fall, faktoren) in &h.kombinationen {
                ui.label(format!(
                    "{fall} · {}",
                    faktoren
                        .iter()
                        .map(|(k, f)| format!("{f} × {k}"))
                        .collect::<Vec<_>>()
                        .join(" + ")
                ));
            }
        });
    } else {
        eingabe(ui, "Flächenkennung", &mut f.id);
        ui.horizontal_wrapped(|ui| {
            ui.label("Eurocode · Generation 1");
            ui.selectable_value(&mut f.land, "DE".to_owned(), "Deutschland");
            ui.selectable_value(&mut f.land, "AT".to_owned(), "Österreich");
        });
        eingabe(ui, "Bundesland", &mut f.region);
        eingabe(
            ui,
            "Baurechtsstand und Ausgaben der Grundnormen und nationalen Ergänzungen",
            &mut f.grundlage,
        );
    }
    eingabe(ui, "Quelle und Abgrenzung der Einwirkungen", &mut f.quelle);
    eingabe(ui, "Bearbeitung und Eingabeprüfung", &mut f.betrachter);
    ui.horizontal_wrapped(|ui| {
        ui.label("Stahlbezeichnung");
        ui.add(egui::TextEdit::singleline(&mut f.stahl).desired_width(140.));
        zahl(ui, "Dichte · kg/m³", &mut f.dichte);
        optional(ui, "Lieferlänge", &mut f.lagerlaenge_mm);
    });
    ui.label(
        "Rand- und Zusatzstäbe, Stöße, Anschlussdetails und Freigabe sind gesondert zu behandeln.",
    );
}
fn geometrie_eingabe(ui: &mut Ui, f: &mut Feld) {
    let lokal = f.herkunft.is_none();
    if lokal {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Dicke · mm", &mut f.dicke_mm);
            if ui
                .checkbox(&mut f.eingabe.wand, "Senkrechte Wand")
                .changed()
            {
                f.achsen = if f.eingabe.wand {
                    [[1., 0., 0.], [0., 0., 1.], [0., -1., 0.]]
                } else {
                    [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
                };
                f.winkel_grad = 0.;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Ursprung · m");
            for i in 0..3 {
                zahl(ui, ["X", "Y", "Z"][i], &mut f.nullpunkt_m[i])
            }
        });
    } else {
        ui.label(format!(
            "t = {:.2} mm · {} Dreiecke · {} Öffnungen",
            f.dicke_mm,
            f.netz.len(),
            f.ringe_mm.len().saturating_sub(1)
        ));
        ui.label("Das Tragwerk liefert die Geometrie. Geometrieänderungen in PLAN nachführen und den neuen STRUCT-Lauf übernehmen.");
    }
    ui.collapsing("Lokale Achsen im Gebäudemodell", |ui| {
        ui.label(format!("Ursprung {:.5?} m", f.nullpunkt_m));
        for (i, v) in f.achsen.iter().enumerate() {
            ui.label(format!("{} = {:.6?}", ["X", "Y", "Z"][i], v));
        }
    });
    if !f.eingabe.wand {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Verlegedrehung ab lokal X · °", &mut f.winkel_grad);
        });
    }
    ui.label(
        "Ecken in mm in den lokalen Bauteilachsen. Der letzte Punkt wird mit dem ersten verbunden.",
    );
    let mut weg = None;
    for (i, r) in f.ringe_mm.iter_mut().enumerate() {
        let text = if i == 0 {
            "Außenrand".into()
        } else {
            format!("Öffnung {i}")
        };
        egui::CollapsingHeader::new(format!("{text} · {} Ecken", r.len()))
            .id_salt(("rand", i))
            .default_open(lokal && i == 0)
            .show(ui, |ui| {
                let mut aenderung = None;
                for (j, p) in r.iter_mut().enumerate() {
                    ui.push_id(j, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{}", j + 1));
                            if lokal {
                                zahl(ui, "X", &mut p[0]);
                                zahl(ui, "Y", &mut p[1]);
                                if ui.small_button("Danach einfügen").clicked() {
                                    aenderung = Some((j, true));
                                }
                                if ui.small_button("Entfernen").clicked() {
                                    aenderung = Some((j, false));
                                }
                            } else {
                                ui.label(format!("X {:.2} · Y {:.2}", p[0], p[1]));
                            }
                        })
                    });
                }
                if let Some((j, add)) = aenderung {
                    if add {
                        let p = std::array::from_fn(|k| (r[j][k] + r[(j + 1) % r.len()][k]) / 2.);
                        r.insert(j + 1, p)
                    } else if r.len() > 3 {
                        r.remove(j);
                    }
                }
                if lokal && i > 0 && ui.button("Öffnung entfernen").clicked() {
                    weg = Some(i)
                }
            });
    }
    if let Some(i) = weg {
        f.ringe_mm.remove(i);
    }
    if lokal
        && ui
            .button("Öffnung mit vier Eckpunkten hinzufügen")
            .clicked()
    {
        f.ringe_mm.push(vec![[0.; 2]; 4]);
    }
    match geometrie::pruefen(&f.ringe_mm) {
        Ok(a) => {
            ui.label(format!(
                "Nettofläche {:.4} m² · Volumen {:.4} m³",
                a * 1e-6,
                a * f.dicke_mm * 1e-9
            ));
            zeichnen(ui, f, None, 0, 0);
        }
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
    }
}
fn lastwerte(ui: &mut Ui, f: &mut Feld, filter: &mut String, nr: &mut usize) {
    let lokal = f.herkunft.is_none();
    ui.label("N und Q in kN/m · M in kNm/m · Zug positiv · positives Moment zieht an der Seite −Z. Alle Werte beziehen sich auf die angezeigten lokalen Bauteilachsen vor der Verlegedrehung.");
    if lokal {
        ui.label("Je Zeile alle acht gleichzeitigen, bereits gewichteten Werte angeben. Der Satz gilt für die gesamte Fläche.");
        if ui.button("Kombination anlegen").clicked() {
            f.lasten.push(Last {
                feld: None,
                fall: String::new(),
                art: String::new(),
                element: 0,
                werte: [0.; 8],
            });
            *nr = f.lasten.len() - 1;
            filter.clear();
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{} Sätze", f.lasten.len()));
        if ui
            .add(
                egui::TextEdit::singleline(filter)
                    .hint_text("Element oder Kombination")
                    .desired_width(200.),
            )
            .changed()
        {
            *nr = 0;
        }
    });
    let treffer: Vec<_> = f
        .lasten
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            filter.is_empty()
                || l.fall.to_lowercase().contains(&filter.to_lowercase())
                || l.element.to_string() == *filter
        })
        .map(|(i, _)| i)
        .collect();
    if treffer.is_empty() {
        ui.label("Keine passenden Sätze.");
        return;
    }
    *nr = (*nr).min(treffer.len() - 1);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(*nr > 0, egui::Button::new("Voriger"))
            .clicked()
        {
            *nr -= 1;
        }
        let mut zahl = *nr + 1;
        ui.add(DragValue::new(&mut zahl).range(1..=treffer.len()));
        *nr = zahl - 1;
        ui.label(format!("von {}", treffer.len()));
        if ui
            .add_enabled(*nr + 1 < treffer.len(), egui::Button::new("Nächster"))
            .clicked()
        {
            *nr += 1;
        }
    });
    let id = treffer[*nr];
    if f.lasten[id].feld.is_some() {
        let l = &f.lasten[id];
        ui.small("Der erste Satz gilt in der Elementmitte. Der Verlauf wird in der Rechnung mit den Verlegeachsen gedreht.");
        ui.collapsing("Prüforte im Dreieck · Bauteilachsen",|ui|{
            let Some(d)=f.netz.iter().find(|e|e.id==l.element) else{return};
            match l.stationen(){
                Ok(orte)=>for (n,w) in orte{
                    let Some(n)=n else{continue};
                    let p=std::array::from_fn(|j|(0..3).map(|k|n[k]*d.punkte[k][j]).sum());
                    let [x,y,z]=f.global(f.lokal(p),0.);
                    ui.label(format!("XYZ {x:.4} / {y:.4} / {z:.4} m · Anteile {:.4} / {:.4} / {:.4}",n[0],n[1],n[2]));
                    ui.small(format!("Mx / My / Mxy  {:.5} / {:.5} / {:.5} kNm/m · Qx / Qy  {:.5} / {:.5} kN/m",w[3],w[4],w[5],w[6],w[7]));
                },
                Err(e)=>{ui.colored_label(ui.visuals().error_fg_color,e);}
            }
        });
    } else if !lokal {
        ui.small("Ältere Übergabe mit Elementmitten. Für die örtlichen Feldverläufe den aktuellen STRUCT-Lauf übernehmen.");
    }
    let last = &mut f.lasten[id];
    if lokal {
        eingabe(ui, "Kennung", &mut last.fall);
        ui.horizontal_wrapped(|ui| {
            for art in FAMILIEN {
                ui.selectable_value(&mut last.art, art.into(), art);
            }
        });
    } else {
        ui.strong(format!(
            "Dreieck {} · {} · {}",
            last.element, last.fall, last.art
        ));
    }
    egui::Grid::new("flaechen-lastwerte")
        .num_columns(4)
        .show(ui, |ui| {
            for (i, name) in ["Nx", "Ny", "Nxy", "Mx", "My", "Mxy", "Qx", "Qy"]
                .iter()
                .enumerate()
            {
                ui.label(*name);
                if lokal {
                    ui.add(
                        DragValue::new(&mut last.werte[i])
                            .speed(0.1)
                            .max_decimals(6),
                    );
                } else {
                    ui.monospace(format!("{:.5}", last.werte[i]));
                }
                if i % 2 == 1 {
                    ui.end_row()
                }
            }
        });
    if lokal && ui.button("Satz entfernen").clicked() {
        f.lasten.remove(id);
    }
}
fn zeichnen(ui: &mut Ui, f: &Feld, e: Option<&Ergebnis>, lage: usize, modus: usize) {
    let ringe = f.grundriss();
    let Some(rand) = ringe.first() else { return };
    let [lo, hi] = geometrie::grenzen(rand);
    let [w, h] = [hi[0] - lo[0], hi[1] - lo[1]];
    if !(w > 0. && h > 0.) {
        return;
    }
    let width = ui.available_width().max(100.);
    let height = (width * h as f32 / w as f32 + 65.).clamp(210., 525.);
    let (resp, p) = ui.allocate_painter(Vec2::new(width, height), Sense::hover());
    let rect = resp.rect.shrink(27.);
    let scale = (rect.width() / w as f32).min(rect.height() / h as f32);
    let ort = |q: Punkt| {
        rect.center()
            + Vec2::new(
                (q[0] - (hi[0] + lo[0]) * 0.5) as f32,
                ((hi[1] + lo[1]) * 0.5 - q[1]) as f32,
            ) * scale
    };
    let blau = Color32::from_rgb(18, 70, 95);
    let gruen = Color32::from_rgb(0, 122, 126);
    let grau = Color32::from_rgb(122, 131, 144);
    p.rect_filled(resp.rect, 6., Color32::from_rgb(245, 248, 251));
    let vorhanden = e
        .and_then(|e| e.nachweis.vorhanden[lage])
        .unwrap_or_default();
    let mut hilfe = None;
    for element in &f.netz {
        let tri = element.punkte.map(|q| ort(f.lokal(q)));
        if e.is_some() && modus == 0 {
            continue;
        }
        let bedarf = e
            .and_then(|v| v.nachweis.je_element.get(&element.id))
            .map(|k| k[lage]);
        let farbe = match bedarf {
            Some(b) if b > vorhanden + 1e-6 => Color32::from_rgb(237, 149, 137),
            Some(b) => Color32::from_rgb(
                208 - (b / vorhanden.max(1.) * 135.) as u8,
                231 - (b / vorhanden.max(1.) * 51.) as u8,
                231,
            ),
            None if e.is_some() => Color32::from_rgb(248, 221, 158),
            _ => Color32::from_rgb(224, 234, 240),
        };
        p.add(Shape::convex_polygon(
            tri.to_vec(),
            farbe,
            Stroke::new(0.55_f32, grau),
        ));
        if let Some(q) = resp.hover_pos() {
            let o = |i: usize| {
                let a = tri[(i + 1) % 3] - tri[i];
                let b = q - tri[i];
                a.x * b.y - a.y * b.x
            };
            if (0..3).all(|j| o(j) >= 0.) || (0..3).all(|j| o(j) <= 0.) {
                hilfe = Some(format!(
                    "Element {} · {}",
                    element.id,
                    bedarf
                        .map(|v| format!("As erforderlich {v:.1} mm²/m"))
                        .unwrap_or_else(|| "Bedarf offen".into())
                ));
            }
        }
    }
    for ring in &ringe {
        p.add(Shape::closed_line(
            ring.iter().copied().map(ort).collect(),
            Stroke::new(1.7_f32, blau),
        ));
    }
    if let Some(e) = e.filter(|_| modus != 1) {
        for st in e.plan.staebe.iter().filter(|v| v.lage == lage) {
            let punkte = [ort(st.a), ort(st.b)];
            p.line_segment(punkte, Stroke::new(1.55_f32, gruen));
            for a in punkte {
                p.circle_filled(a, 1.52, blau);
            }
            if resp.hover_pos().is_some_and(|q| {
                Rect::from_two_pos(punkte[0], punkte[1])
                    .expand(2.7)
                    .contains(q)
            }) {
                hilfe = Some(format!("Pos. {} · Ø {} · {} mm", st.pos, st.d, st.mm));
            }
        }
    }
    let font = egui::FontId::proportional(12.);
    p.text(
        resp.rect.center_top() + Vec2::new(0., 6.),
        egui::Align2::CENTER_TOP,
        format!("X · {w:.1} mm"),
        font.clone(),
        blau,
    );
    p.text(
        resp.rect.center_bottom() - Vec2::new(0., 6.),
        egui::Align2::CENTER_BOTTOM,
        format!("Y · {h:.1} mm    ↺ {:.2}°", f.winkel_grad),
        font,
        blau,
    );
    if let Some(text) = hilfe {
        resp.on_hover_text(text);
    }
}
fn ergebnisse(
    ui: &mut Ui,
    f: &Feld,
    e: &Ergebnis,
    lage: &mut usize,
    modus: &mut usize,
    ziel: &mut String,
) -> Option<String> {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "{} Stäbe · {} Positionen · {:.1} kg",
            e.anzahl(),
            e.positionen(),
            e.kg()
        ));
        ui.label(format!(
            "{:.2} m² · {:.1} kg/m²",
            e.plan.netto_m2,
            e.kg() / e.plan.netto_m2
        ));
    });
    let offen = e.offen.len();
    let fehler = e.fehlerzahl();
    ui.colored_label(
        if fehler > 0 {
            ui.visuals().error_fg_color
        } else {
            ui.visuals().warn_fg_color
        },
        format!(
            "{} · {offen} offene Punkte · Keine Ausführungsfreigabe",
            if fehler == 1 {
                "1 Überschreitung".into()
            } else {
                format!("{fehler} Überschreitungen")
            }
        ),
    );
    ui.horizontal_wrapped(|ui| {
        for (i, name) in f.lagnamen().iter().enumerate() {
            ui.selectable_value(lage, i, *name);
        }
    });
    if !f.netz.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Stäbe", "Bedarf", "Beides"].iter().enumerate() {
                ui.selectable_value(modus, i, *name);
            }
        });
    } else {
        *modus = 0
    }
    zeichnen(ui, f, Some(e), *lage, *modus);
    if *modus > 0 {
        ui.label("Blau zeigt den Bedarf je Dreieck. Rot übersteigt den Ansatz. Gelb bleibt offen. Zeiger auf ein Dreieck bewegen, um den Wert zu lesen.");
    }
    ui.label(format!(
        "Ø {} mm · Raster höchstens {} mm · tatsächlich {}",
        f.eingabe.stab_mm[*lage],
        f.eingabe.teilung_mm[*lage],
        e.plan.abstand_mm[*lage]
            .map(|s| format!("{s:.2} mm"))
            .unwrap_or_else(|| "eine Achse".into())
    ));
    ui.collapsing("Zuschnitt der aktuellen Lage", |ui| {
        for pos in e.plan.positionen.iter().filter(|v| v.lage == *lage) {
            ui.label(format!(
                "Pos. {} · {} × Ø {} · {} mm · {:.2} kg",
                pos.pos, pos.anzahl, pos.d, pos.mm, pos.kg
            ));
        }
    });
    ui.collapsing("Offene Punkte und Grenzen", |ui| {
        for t in e.hinweise() {
            ui.label(t);
        }
    });
    ec2::anzeigen(ui, &e.nachweis);
    if let Some(q) = &e.wandabgleich {
        ui.separator();
        crate::wandabgleich::anzeigen(ui, q);
    }
    if let Some(q) = &e.wandanschluss {
        ui.separator();
        crate::wandanschluss::anzeigen(ui, q);
    }
    if let Some(q) = &e.verformung {
        ui.separator();
        crate::plattenverformung::anzeigen(ui, q);
    }
    if let Some(q) = &e.plattenschub {
        ui.separator();
        super::plattenschub::anzeigen(ui, q);
    }
    if let Some(q) = &e.randstahl {
        ui.separator();
        super::randstahl::anzeigen(ui, q);
    }
    if let Some(q) = &e.deckung {
        ui.separator();
        crate::deckung::anzeigen(ui, q);
    }
    if let Some(q) = &e.durchstanzen {
        ui.separator();
        ui.strong("Durchstanzen");
        crate::durchstanzen::anzeigen(ui, q);
    }
    ui.separator();
    ui.strong("Aktuelle Fläche ausgeben");
    eingabe(
        ui,
        "Neue Datei · HTML mit Zeichnung, CSV mit Staborten, 3D-DXF oder JSON",
        ziel,
    );
    let mut pfad = None;
    ui.horizontal_wrapped(|ui| {
        #[cfg(windows)]
        if ui.button("Speichern unter …").clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .set_file_name("Flaechenplan.html")
                .add_filter("Druckansicht", &["html"])
                .add_filter("Stabliste", &["csv"])
                .add_filter("3D-DXF", &["dxf"])
                .add_filter("Berechnung", &["json"])
                .save_file()
            {
                *ziel = p.display().to_string();
            }
        }
        if ui.button("Entwurf ausgeben").clicked() {
            pfad = Some(ziel.trim().to_owned());
        }
    });
    pfad
}
impl Sicht {
    fn meldung(&mut self, wert: R<String>) {
        self.fehler = wert.is_err();
        self.info = wert.unwrap_or_else(|e| e);
    }
    fn import(&mut self, ui: &mut Ui, p: &Plan, felder: &mut Vec<Feld>) {
        if p.eigen() || p.bezug.beispiel {
            ui.label("Mit einem geöffneten PLAN-Projekt können hier Schalen und alle zugehörigen Kombinationen aus STRUCT übernommen werden.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.pfad)
                    .desired_width((ui.available_width() - 215.).max(105.))
                    .hint_text("STRUCT-Bericht oder PLAN-Rückgabe · JSON"),
            );
            #[cfg(windows)]
            if ui.button("Datei …").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("STRUCT-Bericht", &["json"])
                    .pick_file()
                {
                    self.pfad = path.display().to_string();
                }
            }
            if ui.button("Bericht prüfen").clicked() {
                self.uebernahme = None;
                match import::oeffnen(Path::new(self.pfad.trim()), p) {
                    Ok(r) => {
                        self.auswahl = vec![true; r.felder.len()];
                        self.uebernahme = Some(r);
                        self.info.clear();
                    }
                    Err(e) => self.meldung(Err(e)),
                }
            }
        });
        if let Some(q) = &self.uebernahme {
            for s in &q.offen {
                ui.colored_label(ui.visuals().warn_fg_color, s);
            }
            for (f, w) in q.felder.iter().zip(&mut self.auswahl) {
                ui.checkbox(
                    w,
                    format!(
                        "{} · {} · {} Elemente · {} Sätze · {} mm",
                        f.id,
                        f.region,
                        f.netz.len(),
                        f.lasten.len(),
                        f.dicke_mm
                    ),
                );
            }
            ui.label("Übernahme aktualisiert gleichnamige STRUCT-Flächen. Passende Bewehrungsangaben bleiben als Eingabe erhalten. Die Bestätigung verfällt.");
            let ok = ui.button("Ausgewählte Flächen übernehmen").clicked();
            if ui.button("Verwerfen").clicked() {
                self.uebernahme = None;
                return;
            }
            if ok {
                let mut neu = felder.clone();
                let mut ziel = None;
                for (mut f, _) in q
                    .felder
                    .iter()
                    .cloned()
                    .zip(&self.auswahl)
                    .filter(|(_, w)| **w)
                {
                    if let Some(i) = neu.iter().position(|v| v.id == f.id) {
                        let alt = &neu[i];
                        if alt.herkunft.is_none() {
                            self.meldung(Err(format!(
                                "{} ist eine manuelle Fläche. Vor der Übernahme umbenennen.",
                                f.id
                            )));
                            return;
                        }
                        f.abgleichen(alt);
                        neu[i] = f;
                        ziel = Some(i);
                    } else {
                        ziel = Some(neu.len());
                        neu.push(f);
                    }
                }
                let Some(i) = ziel else {
                    self.meldung(Err("Mindestens eine Fläche auswählen.".into()));
                    return;
                };
                if let Err(e) = pruefe_zuordnung(&neu, p) {
                    self.meldung(Err(e));
                    return;
                }
                *felder = neu;
                self.aktiv = i;
                self.uebernahme = None;
                self.seite = 0;
                self.result = None;
                self.meldung(Ok(
                    "Flächendaten aus STRUCT übernommen. Bitte die Eingaben prüfen.".into(),
                ));
            }
        }
    }
    pub fn zeigen(&mut self, ui: &mut Ui, p: &Plan, felder: &mut Vec<Feld>) {
        ui.horizontal_wrapped(|ui| {
            if !felder.is_empty() {
                self.aktiv = self.aktiv.min(felder.len() - 1);
                let vorher = self.aktiv;
                ComboBox::from_id_salt("platte")
                    .width(ui.available_width().min(360.))
                    .selected_text(gebaeude::titel(&felder[self.aktiv], p))
                    .show_ui(ui, |ui| {
                        for (i, f) in felder.iter().enumerate() {
                            ui.selectable_value(&mut self.aktiv, i, gebaeude::titel(f, p))
                                .on_hover_text(&f.id);
                        }
                    });
                if vorher != self.aktiv {
                    self.loeschen = false;
                    self.filter.clear();
                    self.nummer = 0;
                    self.info.clear();
                }
            }
            if ui.button("Fläche anlegen").clicked() {
                let id = (1..)
                    .map(|i| format!("F-{i:02}"))
                    .find(|k| !felder.iter().any(|f| &f.id == k))
                    .unwrap();
                self.aktiv = felder.len();
                self.seite = 0;
                self.loeschen = false;
                felder.push(Feld {
                    id,
                    ..Feld::default()
                });
                self.info.clear();
            }
            if !felder.is_empty() && ui.button("Entfernen …").clicked() {
                self.loeschen = true
            }
        });
        if self.loeschen && !felder.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} aus diesem Entwurf entfernen?",
                    felder[self.aktiv].id
                ));
                if ui.button("Entfernen").clicked() {
                    felder.remove(self.aktiv);
                    self.aktiv = 0;
                    self.loeschen = false;
                }
                if ui.button("Abbrechen").clicked() {
                    self.loeschen = false;
                }
            });
        }
        let offen = felder.is_empty() || self.uebernahme.is_some();
        egui::CollapsingHeader::new("Schalen aus STRUCT importieren")
            .default_open(offen)
            .open(self.uebernahme.as_ref().map(|_| true))
            .show(ui, |ui| self.import(ui, p, felder));
        if !self.info.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("×").clicked() {
                    self.info.clear();
                }
                ui.colored_label(
                    if self.fehler {
                        ui.visuals().error_fg_color
                    } else {
                        Color32::from_rgb(0, 118, 100)
                    },
                    &self.info,
                );
            });
        }
        if self.gebaeude.zeigen(ui, p, felder, &mut self.aktiv) {
            self.result = None;
            self.arbeit = None;
            self.deckungsgeometrie = None;
            self.loeschen = false;
        }
        if let Some(ids) =
            self.lagenwahl
                .zeigen(ui, p, felder, &mut self.aktiv, self.gebaeude.auswahl())
        {
            self.result = None;
            self.arbeit = None;
            self.deckungsgeometrie = None;
            if !ids.is_empty() {
                self.gebaeude.neu_berechnen(ids);
            }
            self.loeschen = false;
        }
        let Some(f) = felder.get_mut(self.aktiv) else {
            ui.label("Ein eigenes Feld anlegen oder die Platten und Wände aus dem STRUCT-Gesamtmodell des geöffneten PLAN-Projekts auswählen.");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for (i, name) in [
                "Grundlage",
                "Geometrie",
                "Schnittgrößen",
                "Bewehrung",
                "Durchstanzen",
                "Ränder und Öffnungen",
                "Betondeckung",
                if f.eingabe.wand {
                    "Wandabgleich"
                } else {
                    "Verformung"
                },
                "Plan und Nachweise",
                "Plattenschub",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.seite, i, *name);
            }
        });
        ui.separator();
        if let Some(r) = f.rastergrenze {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!(
                    "Gewählte Teilung · {:.1} / {:.1} / {:.1} / {:.1} mm",
                    r[0], r[1], r[2], r[3]
                ));
                if ui.button("Originalraster wiederherstellen").clicked() {
                    f.rastergrenze = None;
                    f.bestaetigt.clear();
                }
            });
        }
        match self.seite {
            0 => grundlage(ui, f, p),
            1 => geometrie_eingabe(ui, f),
            2 => lastwerte(ui, f, &mut self.filter, &mut self.nummer),
            3 => {
                ec2::zeigen(ui, &mut f.eingabe, f.dicke_mm, &f.land, &f.region);
                ui.separator();
                ui.label("Erste Stabachse vom unteren bzw. linken Rand des umschließenden Rechtecks. Ohne eigene Angabe gilt Randdeckung zuzüglich halbem Durchmesser.");
                for (i, name) in f.lagnamen().iter().enumerate() {
                    ui.horizontal_wrapped(|ui| optional(ui, name, &mut f.randstart[i]));
                }
            }
            4 => {
                let info = ec2::lagen(&f.eingabe, f.dicke_mm)
                    .and_then(|q| geometrie::verlegen(f, q))
                    .and_then(|v| f.durchstanzdaten(&v));
                match info {
                    Ok(k) => {
                        let stoff = f.eingabe.material();
                        ui.label(format!(
                            "Plattenwerte · fck {} MPa · fyk {} MPa · γc {} · γs {} · αcc {}",
                            stoff[0], stoff[1], stoff[2], stoff[3], stoff[4]
                        ));
                        if let Some(q) = &mut f.durchstanzen {
                            if ui
                                .button("Material und Teilsicherheiten der Platte übernehmen")
                                .clicked()
                            {
                                [q.fck, q.fyk, q.gamma_c, q.gamma_s, q.alpha_cc] = stoff;
                                q.stand.clear();
                            }
                        }
                        crate::durchstanzen::zeigen(ui, &mut f.durchstanzen, &k.kontext());
                    }
                    Err(e) => {
                        ui.label(e);
                        if f.durchstanzen.is_some()
                            && ui
                                .button("Durchstanznachweis aus dem Entwurf lösen")
                                .clicked()
                        {
                            f.durchstanzen = None;
                        }
                    }
                }
            }
            9 => super::plattenschub::zeigen(ui, f),
            5 => match ec2::lagen(&f.eingabe, f.dicke_mm).and_then(|l| geometrie::verlegen(f, l)) {
                Ok(plan) => {
                    let mut daten = f.randstahl.take();
                    super::randstahl::zeigen(ui, &mut daten, f, &plan);
                    f.randstahl = daten;
                }
                Err(m) => {
                    ui.colored_label(ui.visuals().error_fg_color, m);
                    if f.randstahl.is_some() && ui.button("Randbewehrung entfernen").clicked() {
                        f.randstahl = None;
                    }
                }
            },
            6 => {
                ui.label("Die Seiten beziehen sich auf die verlegten Lagen X und Y. An Rändern und Öffnungen gilt die Reihenfolge −Z X, −Z Y, +Z X, +Z Y. Der kürzeste Abstand wird für jeden Rand und jede Lage ermittelt.");
                let key = super::hash(&(
                    &f.randstahl,
                    &f.wandanschluss,
                    &f.wandabgleich,
                    &f.stahl,
                    &f.quelle,
                    f.quelle_hash(),
                    &f.eingabe,
                    f.dicke_mm,
                    f.winkel_grad,
                    &f.ringe_mm,
                    f.randstart,
                    f.rastergrenze,
                    f.lagerlaenge_mm,
                    f.dichte,
                ));
                if self
                    .deckungsgeometrie
                    .as_ref()
                    .is_none_or(|(s, _)| s != &key)
                {
                    let result = ec2::lagen(&f.eingabe, f.dicke_mm)
                        .and_then(|l| geometrie::verlegen(f, l))
                        .and_then(|v| {
                            let (rand, _) = f.zusatzstaebe(&v, None)?;
                            geometrie::deckung(f, &v, rand.as_ref())
                        });
                    self.deckungsgeometrie = Some((key, result));
                }
                if let Some((_, daten)) = &self.deckungsgeometrie {
                    match daten {
                        Ok(g) => g.zeigen(ui, &mut f.deckung, &f.land, &f.region, &f.id),
                        Err(m) => {
                            crate::betondeckung::unvollstaendig(ui, &mut f.deckung, m.clone())
                        }
                    }
                }
            }
            7 if f.eingabe.wand => {
                if let Some(mut q) = f.wandabgleich.take() {
                    let staebe = ec2::lagen(&f.eingabe, f.dicke_mm)
                        .and_then(|l| geometrie::verlegen(f, l))
                        .map(|p| Feld::wandstaebe(&p));
                    if crate::wandabgleich::zeigen(ui, &mut q, &mut f.eingabe, &f.ringe_mm, &staebe)
                    {
                        f.randstart = [None; 4];
                        f.rastergrenze = None;
                        f.bestaetigt.clear();
                    }
                    f.wandabgleich = Some(q);
                    let mut details = f.wandanschluss.take();
                    match f.anschlussbezug() {
                        Ok(b) => crate::wandanschluss::zeigen(ui, &mut details, &b, p),
                        Err(m) => {
                            ui.label(m);
                        }
                    }
                    f.wandanschluss = details;
                } else {
                    ui.label("Für den Abschnittsabgleich den vollständigen linearen Bericht mit Stahlbetonwänden aus STRUCT importieren.");
                }
            }
            7 => {
                let ringe = f.grundriss();
                crate::plattenverformung::zeigen(
                    ui,
                    &mut f.verformung,
                    &f.land,
                    &f.region,
                    !f.eingabe.wand && f.achsen[2][2] >= 1. - 1e-8,
                    f.dicke_mm,
                    &ringe,
                    &f.lasten,
                    f.netz.is_empty(),
                    f.eingabe.gzg_material(),
                );
            }
            _ => {}
        }
        ui.separator();
        let k = f.stand();
        if let Some((job, rx)) = &self.arbeit {
            match rx.try_recv() {
                Ok(Ok(e)) => {
                    if job == &k && k == f.bestaetigt {
                        self.result = Some(e);
                        self.seite = 8;
                        self.info.clear();
                    } else {
                        self.meldung(Err("Die Fläche wurde zwischenzeitlich geändert oder gewechselt. Ergebnis verworfen.".into()))
                    }
                    self.arbeit = None;
                }
                Ok(Err(err)) => {
                    self.meldung(Err(err));
                    self.arbeit = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.meldung(Err("Die Flächenrechnung wurde unterbrochen.".into()));
                    self.arbeit = None;
                }
                Err(TryRecvError::Empty) => {
                    ui.spinner();
                    ui.label("Querschnitte und Staborte werden berechnet …");
                }
            }
        }
        let bestaetigt = k == f.bestaetigt;
        let mut ausfuehren = false;
        ui.horizontal_wrapped(|ui| {
            if !bestaetigt {
                if ui.button("Eingaben und Bezugsachsen bestätigen").clicked() {
                    let r = f.bezug(p).and_then(|_| f.vorbereiten()).map(|_| {
                        f.bestaetigt = k.clone();
                        "Eingabe festgehalten. Die getrennte fachliche Prüfung bleibt erforderlich."
                            .to_owned()
                    });
                    self.meldung(r)
                }
            } else {
                ui.label(RichText::new("Eingaben bestätigt").strong());
                if ui.small_button("Zurücknehmen").clicked() {
                    f.bestaetigt.clear();
                }
            }
            ausfuehren = ui
                .add_enabled(
                    k == f.bestaetigt && self.arbeit.is_none(),
                    egui::Button::new("Fläche bemessen"),
                )
                .clicked();
        });
        if ausfuehren {
            let aktuell = (|| -> R<()> {
                if let Some(pfad) = &p.pfad {
                    let neu = Plan::oeffnen(pfad, &std::sync::atomic::AtomicBool::new(false))?;
                    if neu.bezug != p.bezug {
                        return Err("PLAN-Stand geändert. Projekt erneut öffnen.".into());
                    }
                    f.bezug(&neu)?;
                }
                f.bezug(p)
            })();
            if let Err(e) = aktuell {
                self.meldung(Err(e));
                return;
            }
            self.info.clear();
            self.result = None;
            let (send, recv) = mpsc::channel();
            let neu = f.clone();
            let ctx = ui.ctx().clone();
            self.arbeit = Some((k.clone(), recv));
            std::thread::spawn(move || {
                let _ = send.send(neu.rechnen());
                ctx.request_repaint();
            });
        }
        if self.seite == 8 {
            if let Some(e) = self
                .result
                .as_ref()
                .filter(|v| v.stand == k && f.bestaetigt == k)
            {
                if self.varianten.zeigen(ui, f, e) {
                    self.info="Neue Teilung als Eingabe übernommen. Bezugsachsen, Lagen und offene Punkte erneut prüfen.".into();
                    self.fehler = false;
                    return;
                }
                if let Some(path) = ergebnisse(
                    ui,
                    f,
                    e,
                    &mut self.lage,
                    &mut self.darstellung,
                    &mut self.ausgabe,
                ) {
                    let r = ausgabe::speichern(Path::new(&path), p, &[(f, e)])
                        .map(|_| format!("Entwurf gespeichert · {path}"));
                    self.meldung(r);
                }
            } else {
                if geometrie::pruefen(&f.ringe_mm).is_ok() {
                    zeichnen(ui, f, None, self.lage, 0);
                }
                ui.label("Bitte die bestätigte Fläche berechnen. Ergebnisse gehören immer zu genau einem Eingabestand.");
            }
        }
    }
}

impl Sicht {
    pub(crate) fn gesamtlauf(
        &mut self,
        p: &Plan,
        bytes: &[u8],
        wahl: Option<&str>,
    ) -> Result<(), String> {
        self.uebernahme = None;
        let neu = import::lesen(bytes, p)?;
        self.info.clear();
        let einzeln = neu.felder.iter().any(|f| Some(f.id.as_str()) == wahl);
        self.auswahl = neu
            .felder
            .iter()
            .map(|f| !einzeln || Some(f.id.as_str()) == wahl)
            .collect();
        self.uebernahme = Some(neu);
        Ok(())
    }
    pub(crate) fn wahl(&mut self, felder: &[Feld], id: &str) {
        if let Some(i) = felder.iter().position(|f| f.id == id) {
            self.aktiv = i;
            self.loeschen = false;
            self.filter.clear();
            self.nummer = 0;
            self.info.clear();
        }
    }
    pub(crate) fn aktiv<'a>(&self, felder: &'a [Feld]) -> Option<&'a str> {
        felder.get(self.aktiv).map(|f| f.id.as_str())
    }
}

impl Feld {
    pub(crate) fn abgleichen(&mut self, alt: &Feld) {
        let f = self;
        if f.land == alt.land && f.region == alt.region && f.eingabe.wand == alt.eingabe.wand {
            f.eingabe = alt.eingabe.clone();
            f.durchstanzen = alt.durchstanzen.clone();
            f.deckung = alt.deckung.clone();
            f.randstahl = alt.randstahl.clone();
            f.plattenschub = alt.plattenschub.clone();
            f.verformung = alt.verformung.clone();
            if f.wandabgleich
                .as_ref()
                .zip(alt.wandabgleich.as_ref())
                .is_some_and(|(x, y)| x.kennung() == y.kennung())
            {
                f.wandanschluss = alt.wandanschluss.clone();
            }
            if let (Some(q), Some(alt)) = (&mut f.wandabgleich, &alt.wandabgleich) {
                q.abgleichen(alt);
            }
            if let Some(q) = &mut f.durchstanzen {
                q.stand.clear();
            }
            f.stahl = alt.stahl.clone();
            f.rastergrenze = alt.rastergrenze;
            f.dichte = alt.dichte;
            f.randstart = alt.randstart;
            f.winkel_grad = alt.winkel_grad;
            f.lagerlaenge_mm = alt.lagerlaenge_mm;
        }

        f.bestaetigt.clear();
    }
}
