use super::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Sicht {
    wahl: usize,
    loeschen: Option<String>,
}
fn txt(ui: &mut Ui, label: &str, v: &mut String) {
    ui.label(label);
    ui.add(TextEdit::singleline(v).desired_width(ui.available_width()));
}
fn zahl(ui: &mut Ui, label: &str, v: &mut f64) {
    ui.label(label);
    ui.add(DragValue::new(v).speed(0.01).max_decimals(6));
}
fn opt(ui: &mut Ui, label: &str, v: &mut Option<f64>) {
    let mut da = v.is_some();
    if ui.checkbox(&mut da, label).changed() {
        *v = da.then_some(0.)
    }
    if let Some(x) = v {
        zahl(ui, "Wert", x)
    }
}
fn auswahl(ui: &mut Ui, n: &mut Nachweis, s: &System, f: Fem) {
    ui.horizontal_wrapped(|ui| {
        for (k, name) in [
            (Balken, "Einfeldträger"),
            (Durchlaufbalken, "Durchlaufträger"),
            (Stuetze, "Stütze A"),
            (Wand, "Tragwand"),
            (Trennwand, "Trennwand EI"),
            (Platte, "Feldplatte"),
            (Durchlaufplatte, "Durchlaufplatte"),
            (Flachdecke, "Flachdecke"),
            (Rippe, "Rippe frei"),
            (RippeFest, "Rippe eingespannt"),
        ] {
            if ui.selectable_value(&mut n.typ, k, name).changed() {
                n.brand = false;
                n.kalt = false;
                n.stuetzdetail = false;
                n.anschluss = false;
                n.stoss = false;
                if k == Trennwand {
                    n.fem = false;
                    n.fall.clear();
                    n.referenz.clear();
                }
            }
        }
    });
    let t = n.typ;
    ComboBox::from_label("Bauteil")
        .selected_text(if n.objekt.is_empty() {
            "Handquerschnitt"
        } else {
            &n.objekt
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut n.objekt, String::new(), "Handquerschnitt");
            for a in &s.teile {
                if a.flaeche != t.stab() {
                    ui.selectable_value(
                        &mut n.objekt,
                        a.id.clone(),
                        format!("{} · {}", a.id, a.material),
                    );
                }
            }
        });
    if let Some(a) = s.teile.iter().find(|a| a.id == n.objekt) {
        ui.label(format!(
            "{} · {} · {:.1} mm",
            a.geschoss,
            a.material,
            a.b * 1000.
        ));
        if ui.button("Modellmaße übernehmen").clicked() {
            n.b = a.b * 1000.;
            n.h = a.h * 1000.;
        }
    }
    ui.horizontal_wrapped(|ui| {
        zahl(ui, if t.stab() { "b mm" } else { "Dicke mm" }, &mut n.b);
        if t.stab() {
            zahl(ui, "h mm", &mut n.h)
        }
        ui.label("Dauer min");
        ui.add(DragValue::new(&mut n.zeit));
        ui.label("Brandseiten");
        ui.add(DragValue::new(&mut n.seiten));
        ui.checkbox(&mut n.ei, "E und I");
        if matches!(t, Wand | Trennwand) {
            ui.checkbox(&mut n.stoss, "Stoß M");
        }
    });
    txt(
        ui,
        "Brandschutzkonzept · Schutzziel, Brandseiten, Bauteillage und Dokumentstand",
        &mut n.konzept,
    );
    txt(
        ui,
        "Materialnachweis · Beton, Zuschlag und Betonstahl",
        &mut n.material,
    );
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "fck MPa", &mut n.fck);
        zahl(ui, "Rohdichte kg/m³", &mut n.dichte);
    });
    ui.checkbox(
        &mut n.etk,
        "ETK, Normalbeton mit quarz- oder kalkhaltigem Zuschlag, keine Vorspannung",
    );
    if matches!(t, Stuetze | Wand | Trennwand) {
        zahl(
            ui,
            if t == Stuetze {
                "Ersatzlänge im Brandfall m"
            } else {
                "Lichte Höhe m"
            },
            &mut n.laenge,
        );
        ui.checkbox(
            &mut n.ausgesteift,
            "Ausgesteift, Tabellenanwendung national zulässig",
        );
    }
    if t.balken() && n.seiten == 3 {
        ui.checkbox(
            &mut n.oben_geschuetzt,
            "Oberseite bleibt über die geforderte Dauer wärmegedämmt",
        );
    }
    if t == Trennwand {
        return;
    }
    ui.strong("Gleichzeitige Einwirkungen · kN und kNm, Flächen je Meter");
    if ui
        .checkbox(&mut n.fem, "Aus dem aktuellen Gesamtmodell")
        .changed()
    {
        n.fall.clear();
        n.referenz.clear();
        n.brand = false
    }
    if n.fem {
        if let Some((m, l)) = f {
            for (kind, name) in [("ULS_ACC", &mut n.fall), ("ULS_STR", &mut n.referenz)] {
                if kind == "ULS_STR" && t.druck() {
                    continue;
                }
                ComboBox::from_label(kind)
                    .selected_text(name.as_str())
                    .show_ui(ui, |ui| {
                        for c in &m.design {
                            if c.kind == kind {
                                ui.selectable_value(name, c.case.clone(), c.text());
                            }
                        }
                    });
                if let Some(c) = m.design.iter().find(|k| k.case == *name) {
                    ui.label(c.text());
                }
            }
            if let Ok(Some(a)) = n.objekt(s) {
                if t.stab() {
                    match crate::stabschnitt::auswerten(a, m, l, &indices(m, a)) {
                        Ok(r) => {
                            if let Some(c) = r.cases.iter().find(|x| x.case == n.fall) {
                                ComboBox::from_label("Schnitt ab A")
                                    .selected_text(format!("#{}", n.station))
                                    .show_ui(ui, |ui| {
                                        for (k, p) in c.samples.iter().enumerate() {
                                            ui.selectable_value(
                                                &mut n.station,
                                                k,
                                                format!(
                                                    "#{k} · {:.3} m {} · N {:.2} My {:.2}",
                                                    p.x_m, p.side, p.values[0], p.values[4]
                                                ),
                                            );
                                        }
                                    });
                            }
                        }
                        Err(x) => {
                            ui.label(x);
                        }
                    }
                } else {
                    ui.checkbox(&mut n.y_achse, "Lokale y-Richtung verwenden (sonst x)");
                    ComboBox::from_label("Schalendreieck")
                        .selected_text(format!("#{}", n.station))
                        .show_ui(ui, |ui| {
                            for (j, (p, _, id)) in m.schalen.iter().enumerate() {
                                if *id == n.objekt {
                                    ui.selectable_value(
                                        &mut n.station,
                                        j,
                                        format!("#{j} · Knoten {p:?}"),
                                    );
                                }
                            }
                        });
                    let mut ort = n.feldpunkt.is_some();
                    if ui
                        .checkbox(&mut ort, "Gleicher Prüfort für Brand und Kaltbemessung")
                        .changed()
                    {
                        n.feldpunkt = ort.then_some([1. / 3.; 2]);
                    }
                    if let Some([x, y]) = &mut n.feldpunkt {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Anteile der zweiten und dritten Ecke");
                            for a in [&mut *x, &mut *y] {
                                ui.add(DragValue::new(a).speed(0.005).range(0.0..=1.));
                            }
                            ui.label(format!("Erste Ecke {:.3}", 1. - *x - *y));
                        });
                    }
                }
            }
        } else {
            ui.label("Gesamtmodell rechnen oder Handwerte verwenden.");
        }
    } else {
        txt(ui, "Brandkombination", &mut n.fall);
        if t.druck() {
            zahl(ui, "NEd,fi Druck positiv", &mut n.fi);
            zahl(ui, "M0y,fi", &mut n.my);
            if t == Stuetze {
                zahl(ui, "M0z,fi", &mut n.mz)
            }
        } else {
            txt(ui, "Kaltkombination", &mut n.referenz);
            zahl(ui, "MEd,fi", &mut n.fi);
            zahl(ui, "MEd", &mut n.ed);
        }
    }
    if t.druck() {
        zahl(ui, "NRd kalt, gleiche Ausmitte und II. Ordnung", &mut n.nrd)
    } else {
        zahl(ui, "As erforderlich kalt mm²", &mut n.as_kalt);
        zahl(ui, "γs kalt", &mut n.gamma_s)
    }
    txt(
        ui,
        "Quelle und Lastansatz mit Faktoren, Schnitt, Richtung, Kaltvergleich und ggf. NRd",
        &mut n.quelle,
    );
    ui.checkbox(
        &mut n.brand,
        "Brandfall geprüft, maßgebender Schnitt und Einwirkungsrichtung bestätigt",
    );
}
fn stahl(ui: &mut Ui, n: &mut Nachweis) {
    let t = n.typ;
    ui.strong("Bewehrung in mm");
    ui.label("x ab links, y ab Brandseite unten. Reihen in x-Richtung. Flächen im 1-m-Streifen. Bei Biegung nur untere Zugstäbe gleicher Güte.");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "cnom", &mut n.deckung);
        zahl(ui, "Bügel Ø", &mut n.buegel);
    });
    let mut weg = None;
    for (i, r) in n.stahl.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Anzahl");
                ui.add(DragValue::new(&mut r.n));
                zahl(ui, "Ø", &mut r.d);
                zahl(ui, "x", &mut r.x);
                zahl(ui, "y", &mut r.y);
                if r.n > 1 {
                    zahl(ui, "Teilung", &mut r.teilung)
                }
                if ui.small_button("Entfernen").clicked() {
                    weg = Some(i)
                }
            });
        });
    }
    if let Some(i) = weg {
        n.stahl.remove(i);
    }
    if ui.button("+ Stabgruppe").clicked() {
        n.stahl.push(Reihe {
            n: 1,
            ..Default::default()
        })
    }
    if t == Stuetze {
        ui.checkbox(
            &mut n.gleich,
            "Überwiegend Druck, Eckstäbe und Verteilung am Umfang geprüft",
        );
    }
    if let Ok(a) = n.bewehrung() {
        let (w, h) = if t.stab() { (n.b, n.h) } else { (1000., n.b) };
        let scale = ((ui.available_width() - 12.) / w as f32).min(160. / h as f32);
        if scale.is_finite() && scale > 0. {
            let (area, _) =
                ui.allocate_exact_size(vec2(w as f32 * scale, h as f32 * scale), Sense::hover());
            let stift = ui.painter();
            stift.rect_filled(area, 0., ui.visuals().faint_bg_color);
            stift.rect_stroke(
                area,
                0.,
                Stroke::new(1_f32, ui.visuals().text_color()),
                StrokeKind::Inside,
            );
            for g in &n.stahl {
                for j in 0..g.n {
                    let ort = area.left_bottom()
                        + vec2((g.x + j as f64 * g.teilung) as f32, -(g.y as f32)) * scale;
                    stift.circle_filled(
                        ort,
                        (g.d as f32 * scale / 2.).max(1.5),
                        ui.visuals().text_color(),
                    );
                }
            }
        }
        ui.label(format!(
            "As {:.1} mm² · a min {:.1} · Mittel {:.1} · max {:.1}",
            a.as_mm2, a.a_min, a.a_mittel, a.a_max
        ));
        if a.a_max >= 70. {
            zahl(ui, "Oberflächennetz Ø", &mut n.netz_d);
            zahl(ui, "Größte Masche", &mut n.netz_s);
            txt(ui, "Alternativ Versuchsbeleg", &mut n.versuch);
        }
    }
    if t.rippe() {
        ui.checkbox(
            &mut n.vier,
            "Zweiachsig, vier gestützte Ränder, Lagerung gemäß gewählter Tabelle",
        );
        ui.checkbox(&mut n.gleichlast, "Gleichmäßig verteilte Last");
        zahl(ui, "Flanschdicke mm", &mut n.flansch);
        zahl(ui, "Kleinster Achsabstand im Flansch mm", &mut n.flansch_a);
        txt(
            ui,
            "Flanschbeleg beider Richtungen, bei Einspannung oberer Stahl in oberer Hälfte",
            &mut n.flanschbeleg,
        );
    }
    if t == Platte {
        ui.checkbox(
            &mut n.vier,
            "Zweiachsig, rechtwinklig, vier Ränder gestützt",
        );
        if n.vier {
            zahl(ui, "lx m", &mut n.lx);
            zahl(ui, "ly m", &mut n.ly)
        }
    }
    if t.durch() || t == Flachdecke {
        opt(ui, "Momentenumlagerung kalt in %", &mut n.umlagerung);
        ui.checkbox(
            &mut n.stuetzdetail,
            "Stützdetails für alle Felder und Richtungen belegt",
        );
        if t == Flachdecke {
            for (j, x) in [&mut n.oben, &mut n.vorhanden].into_iter().enumerate() {
                ui.label(["Stützstreifen x", "Stützstreifen y"][j]);
                zahl(ui, "As erforderlich mm²/m", x);
                zahl(ui, "Davon durchgehend", &mut n.durch_as[j]);
            }
        } else {
            if t == Durchlaufbalken {
                ui.checkbox(&mut n.endmoment, "Momentenwiderstand am Endauflager");
                if !n.endmoment {
                    opt(ui, "|VEd| erste Innenstütze kN", &mut n.ved);
                    zahl(ui, "VRd,max kN", &mut n.vrd)
                }
            } else if t == Durchlaufplatte {
                ui.checkbox(&mut n.kaltstahl, "Kaltverformt");
                ui.checkbox(&mut n.zwei, "Zwei Felder ohne Endeinspannung");
                ui.checkbox(&mut n.quer, "Querumlagerung möglich");
            }
            zahl(ui, "Größere wirksame Spannweite m", &mut n.ly);
            zahl(ui, "As oben erforderlich mm²", &mut n.oben);
            zahl(ui, "As oben vorhanden mm²", &mut n.vorhanden);
            for j in 0..2 {
                ui.label(["Links", "Rechts"][j]);
                if t == Durchlaufplatte {
                    zahl(ui, "Zugkraftdeckung kalt m", &mut n.kalt_laenge[j])
                }
                zahl(
                    ui,
                    "Volle erforderliche As ab Stützmitte m",
                    &mut n.weiter[j],
                );
            }
        }
    }
}

impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Fem,
    ) {
        ui.heading("Stahlbeton im Brandfall");
        ui.label("EN 1992-1-2 · Generation 1 · Tabellen unter Normbrand. Je Schnitt, Richtung und Lastfall einen eigenen Nachweis führen.");
        if v.is_none() && ui.button("Brandbemessung anlegen").clicked() {
            *v = Some(Eingabe::default())
        }
        let Some(e) = v else { return };
        ui.horizontal_wrapped(|ui| {
            for land in ["DE", "AT"] {
                if ui
                    .selectable_value(&mut e.land, land.to_owned(), land)
                    .changed()
                {
                    e.norm.clear();
                    e.ndp.clear();
                    e.web.clear();
                    e.zuschlag = None;
                    e.eta = 0.;
                    e.emax = 0.;
                }
            }
        });
        ComboBox::from_label("Bundesland")
            .selected_text(&e.region)
            .show_ui(ui, |ui| {
                for &region in regionen(&e.land) {
                    ui.selectable_value(&mut e.region, region.to_owned(), region);
                }
            });
        if e.land == "DE"
            && ui
                .button("DIN-Ausgaben und deutsche NDP einsetzen")
                .clicked()
        {
            e.norm =
                "DIN EN 1992-1-2:2010-12 + A1:2019-11 · DIN EN 1992-1-2/NA:2010-12 + NA/A1:2015-09"
                    .into();
            e.ndp = "NA §§ 5.2(3), 5.3.2(2), 5.6.1(1), 5.7.3(2) und NA/A1 · Methode A".into();
            e.eta = 0.7;
            e.web = "WC".into();
            e.zuschlag = Some(0.15)
        }
        if e.land == "AT" {
            ui.label("ÖNORM B 1992-1-2:2011-11-15 · nationale Festlegungen einschließlich Zulässigkeit der Tabellen belegen.");
        }
        txt(
            ui,
            "Norm mit Ausgabe und nationalen Ergänzungen",
            &mut e.norm,
        );
        txt(
            ui,
            "Geltung am Standort, Landesrecht und Stichtag",
            &mut e.geltung,
        );
        txt(
            ui,
            "Abschnitte und Anwendungsbedingungen der nationalen Werte",
            &mut e.ndp,
        );
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "ηfi Grenze", &mut e.eta);
            if e.land == "AT" {
                zahl(ui, "emax als Anteil", &mut e.emax)
            }
            for c in ["WA", "WB", "WC"] {
                ui.selectable_value(&mut e.web, c.into(), c);
            }
            opt(ui, "Zusatzlänge als Anteil", &mut e.zuschlag);
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (j, a) in e.teile.iter().enumerate() {
                ui.selectable_value(&mut self.wahl, j, format!("{} · {}", j + 1, a.id));
            }
            if ui.button("+ Schnitt").clicked() {
                self.wahl = e.teile.len();
                e.teile.push(Nachweis::default())
            }
            if let Some(n) = e.teile.get(self.wahl) {
                if ui.button("Kopie").clicked() {
                    let mut n = n.clone();
                    n.id.clear();
                    n.stand.clear();
                    n.brand = false;
                    self.wahl = e.teile.len();
                    e.teile.push(n)
                }
            }
        });
        self.wahl = self.wahl.min(e.teile.len().saturating_sub(1));
        let j = self.wahl;
        let Some(n) = e.teile.get_mut(j) else { return };
        let key = hash(&(run, j, &n));
        if self.loeschen.as_ref() == Some(&key) {
            if ui.button("Schnitt endgültig entfernen").clicked() {
                e.teile.remove(j);
                self.loeschen = None;
                return;
            }
            if ui.button("Abbrechen").clicked() {
                self.loeschen = None
            }
        } else if ui.button("Schnitt entfernen …").clicked() {
            self.loeschen = Some(key)
        }
        let vorher = n.clone();
        ui.push_id(("Betonbrand", j), |ui| {
            txt(ui, "Eindeutige Bezeichnung", &mut n.id);
            auswahl(ui, n, s, fem);
            if !matches!(n.typ, Offen | Trennwand) {
                stahl(ui, n)
            }
            txt(
                ui,
                "Planstand und Detailbeleg einschließlich Eckstäben, Auflager und Exposition",
                &mut n.detail,
            );
            ui.checkbox(
                &mut n.kalt,
                "Kaltbemessung, Betondeckung, Stababstände und konstruktive Regeln geprüft",
            );
            ui.checkbox(
                &mut n.anschluss,
                "Lagerung, Zwang, Verankerung und Anschlüsse geprüft",
            );
            ui.checkbox(&mut n.abplatzen, "Abplatzen und Feuchte beurteilt");
            if n.ei {
                ui.checkbox(&mut n.fugen, "Offene Fuge im trennenden Querschnitt");
                if n.fugen {
                    zahl(ui, "Spalt mm", &mut n.spalt);
                    zahl(ui, "Tiefe mm", &mut n.tiefe)
                }
                ui.checkbox(
                    &mut n.raum,
                    "Fugen, Durchdringungen und Raumabschluss geprüft",
                );
            }
        });
        if n != &vorher {
            n.stand.clear()
        }
        if n.fall != vorher.fall
            || n.objekt != vorher.objekt
            || n.station != vorher.station
            || n.feldpunkt != vorher.feldpunkt
            || n.y_achse != vorher.y_achse
            || n.referenz != vorher.referenz
        {
            n.brand = false
        }
        let n = &e.teile[j];
        match n.rechnung(e, s, run, fem) {
            Err(x) => {
                ui.label(format!("Offen · {x}"));
            }
            Ok(r) => {
                let z = &r["requirements"];
                ui.strong(format!(
                    "Anforderung {} · Tabelle {}",
                    r["tableClass"].as_str().unwrap_or_default(),
                    z["tabelle"].as_str().unwrap_or_default()
                ));
                if z["minimum"] == 0 {
                    ui.label("Dicke gemäß Kaltbemessung. Nur R gefordert.");
                }
                for (key, label) in [
                    ("minimum", "Mindestmaß"),
                    ("paar", "Breite im gewählten Wertepaar"),
                    ("steg", "Mindeststeg"),
                    ("achse", "Achsabstand"),
                    ("flansch", "Flanschdicke"),
                    ("flansch_a", "Achse im Flansch"),
                ] {
                    if let Some(v) = z[key].as_u64().filter(|v| *v > 0) {
                        ui.label(format!("{label} ≥ {v} mm"));
                    }
                }
                if z["staebe"] != 0 {
                    ui.label(format!("Mindestens {} Längsstäbe", z["staebe"]));
                }
                if n.typ.balken() && (r["barCheck"]["mehrlagig"] == false || n.typ.rippe()) {
                    ui.label(format!("Seitlicher Randabstand ≥ {} mm", z["rand"]));
                }
                if n.typ.druck() {
                    ui.label(format!(
                        "NEd,fi {:.2} · NRd {:.2} · μfi {:.4} · Tabellenstufe {}",
                        r["fireEffect"].as_f64().unwrap_or_default(),
                        n.nrd,
                        r["muFi"].as_f64().unwrap_or_default(),
                        z["stufe"]
                    ));
                } else if n.typ != Trennwand {
                    ui.label(format!(
                        "MEd,fi {:.2} · MEd {:.2} · ηfi {:.4} · σs,fi/fyk {:.4}",
                        r["fireEffect"].as_f64().unwrap_or_default(),
                        r["ambientEffect"].as_f64().unwrap_or_default(),
                        r["details"]["etaFi"].as_f64().unwrap_or_default(),
                        r["details"]["sigmaFiOverFyk"].as_f64().unwrap_or_default()
                    ));
                }
                if let Some(a) = r["details"]["fullTopLengthMinM"].as_array() {
                    ui.label(format!("Volle Stützbewehrung ab Stützmitte mindestens {:.3} m links und {:.3} m rechts",a[0].as_f64().unwrap_or_default(),a[1].as_f64().unwrap_or_default()));
                }
                ui.collapsing("Lastansätze und Rechendetails", |ui| {
                    for k in ["load", "details"] {
                        ui.monospace(serde_json::to_string_pretty(&r[k]).unwrap());
                    }
                });
                for x in r["issues"].as_array().unwrap() {
                    ui.label(format!("Offen · {x}"));
                }
                if r["reviewCurrent"] == false {
                    ui.label("Eingaben, Modellstand und Lastzuordnung prüfen.");
                    if ui.button("Eingaben für diesen Lauf bestätigen").clicked() {
                        e.teile[j].stand = n.key(e, run)
                    }
                } else if r["criteriaMet"] == true {
                    ui.label("Geprüfte Tabellenkriterien am gewählten Schnitt eingehalten.");
                }
            }
        }
        ui.label("Kein Feuerwiderstandszeugnis und keine Bemessungsfreigabe.");
    }
}
