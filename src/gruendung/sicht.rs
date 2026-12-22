use super::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Sicht {
    wahl: usize,
    fall: usize,
}
fn feld(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(TextEdit::singleline(v).desired_width(ui.available_width()));
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64) {
    ui.label(name);
    ui.add(DragValue::new(x).speed(0.01).max_decimals(7));
}
fn xyz(ui: &mut Ui, p: &mut Punkt) {
    ui.horizontal_wrapped(|ui| {
        for (n, x) in ["X", "Y", "Z"].into_iter().zip(p) {
            zahl(ui, n, x)
        }
    });
}
fn kraft(ui: &mut Ui, v: &mut [f64; 6]) {
    ui.horizontal_wrapped(|ui| {
        for (k, x) in ["Fx", "Fy", "Fz", "Mx", "My", "Mz"].into_iter().zip(v) {
            zahl(ui, k, x)
        }
    });
}
fn faktoren(ui: &mut Ui, s: &System, v: &mut BTreeMap<String, f64>) {
    let Some(n) = &s.norm else {
        ui.label("Basisfälle unter EN 1990 klassifizieren");
        return;
    };
    if n.aktionen.keys().ne(v.keys()) && ui.button("Faktorliste abgleichen").clicked() {
        v.retain(|k, _| n.aktionen.contains_key(k));
        for k in n.aktionen.keys() {
            v.entry(k.clone()).or_insert(-1.);
        }
    }
    for (k, x) in v {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, k, x);
            if let Some(a) = n.aktionen.get(k) {
                ui.label(format!("{:?} · {} · {}", a.art, a.kategorie, a.gruppe));
            }
        });
    }
}
fn last(ui: &mut Ui, f: &mut Fall, s: &System, fem: Fem, ueberdeckt: bool) {
    feld(ui, "Eindeutiger Fallname", &mut f.name);
    ui.horizontal_wrapped(|ui| {
        for art in [
            ArtFall::Geo,
            ArtFall::Str,
            ArtFall::Equ,
            ArtFall::Charakteristisch,
            ArtFall::Haeufig,
            ArtFall::Quasi,
        ] {
            if ui.selectable_value(&mut f.art, art, art.klasse()).changed() {
                f.fall.clear();
                f.stern = false;
            }
        }
    });
    feld(
        ui,
        "Bemessungssituation, Verfahren und Laststellung",
        &mut f.situation,
    );
    feld(
        ui,
        "Herkunft der Kräfte, Faktoren, Grenzwerte und Bodenparameter mit Ausgabe und Abschnitt",
        &mut f.quelle,
    );
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut f.bezug, Bezug::Manuell, "Manuelle Einwirkung");
        if ui
            .selectable_value(&mut f.bezug, Bezug::Lauf, "Gleichzeitige Reaktionen")
            .changed()
        {
            f.stern = false;
        }
        if f.art == ArtFall::Geo {
            ui.selectable_value(&mut f.bezug, Bezug::Basis, "Lineare GEO-Überlagerung");
        }
    });
    if f.art == ArtFall::Geo && matches!(f.bezug, Bezug::Basis | Bezug::Manuell) {
        ui.checkbox(
            &mut f.stern,
            "DA2* · charakteristischer Lastsatz für wirksame Fläche und Lastneigung",
        );
    }
    match f.bezug {
        Bezug::Manuell => {
            ui.label("Globaler Angriffspunkt [m]");
            xyz(ui, &mut f.ort);
            ui.label("Einwirkung auf das Fundament in XYZ [kN, kNm] · nach unten negativ, ohne Fundament, Überdeckung und Sohldruck");
            kraft(ui, &mut f.aktion);
            if f.stern {
                ui.label("Zugehörige charakteristische Lasten am selben Punkt");
                kraft(ui, &mut f.charakteristisch);
            }
        }
        Bezug::Basis => {
            ui.label("Endgültige Multiplikatoren einschließlich ψ. Nicht wirksame Fälle mit 0 angeben. −1 ist offen.");
            faktoren(ui, s, &mut f.faktoren);
            if f.stern {
                ui.label("Charakteristische Faktoren für dieselbe Laststellung");
                ui.push_id("k", |ui| faktoren(ui, s, &mut f.k_faktoren));
            }
        }
        Bezug::Lauf => {
            if let Some((m, _)) = fem {
                let mut anzahl = 0;
                for a in m.design.iter().filter(|x| x.kind == f.art.klasse()) {
                    ui.selectable_value(&mut f.fall, a.case.clone(), a.text());
                    anzahl += 1;
                }
                if anzahl == 0 {
                    ui.label("Kein passender klassifizierter Gesamtfall. Für GEO eigene Faktoren oder manuellen Satz verwenden.");
                }
            } else {
                ui.label("Gesamtmodell rechnen, um Fälle auszuwählen");
            }
        }
        _ => {}
    }
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut f.trocken, "Wasser unter der Sohle");
        if !f.trocken {
            if let Some(h) = &mut f.gw {
                zahl(ui, "Druckhöhe ab Sohle [m]", h);
            } else if ui.button("Grundwasserstand angeben").clicked() {
                f.gw = Some(0.);
            }
        }
    });
    if !f.art.gzg() {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "γ Beton", &mut f.g_beton);
            if ueberdeckt {
                zahl(ui, "γ Überdeckung", &mut f.g_erde);
            }
            if !f.trocken && f.gw.unwrap_or_default() > 0. {
                zahl(ui, "γ Wasser", &mut f.g_wasser);
            }
        });
    }
    match f.art {
        ArtFall::Geo => {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut f.boden, Boden::Gutachten, "Widerstand aus Gutachten");
                ui.selectable_value(&mut f.boden, Boden::AnhangD, "Anhang D.4 · drainiert");
            });
            ui.label("Gleiten ohne passiven Erdwiderstand oder Adhäsion. Für δ und γRh das belegte Faktorverfahren einhalten.");
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "δ [°]", &mut f.delta);
                zahl(ui, "γRh", &mut f.rh);
                if f.boden == Boden::Gutachten {
                    zahl(ui, "qRd brutto [kPa]", &mut f.rd);
                }
            });
            if f.boden == Boden::AnhangD {
                ui.label("Nur bei bestätigter Anwendbarkeit für ebenes Gelände und raue Sohle. Kennwerte im gewählten Sicherheitskonzept eingeben.");
                ui.horizontal_wrapped(|ui| {
                    zahl(ui, "φ′ [°]", &mut f.phi);
                    zahl(ui, "c′ [kPa]", &mut f.c);
                    zahl(ui, "γ′ unter Sohle [kN/m³]", &mut f.wichte);
                    zahl(ui, "γRv", &mut f.rv);
                });
            }
        }
        ArtFall::Str => {
            ui.label("Einwirkungen und Sohldruck für die Bewehrungsbemessung. Dieser Fall liefert keine geotechnischen Widerstände.");
        }
        art if art.gzg() => {
            ui.label(
                "Starre Sohle auf zugfreier Bettung · Grenzwerte auf die Bruttobelastung beziehen.",
            );
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "ks [kN/m³]", &mut f.ks);
                zahl(ui, "s max [mm]", &mut f.s_limit);
                zahl(ui, "Neigung [m/m]", &mut f.neigung_limit);
                zahl(ui, "Mindestkontakt 0–1", &mut f.kontakt_min);
            });
        }
        _ => {}
    }
}
fn nr(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn bild(ui: &mut Ui, f: &Fundament, r: &Value) {
    let Some(poly) = r["contact"]["polygon_m"].as_array() else {
        return;
    };
    let (r1, p) = ui.allocate_painter(vec2(ui.available_width(), 200.), Sense::hover());
    let c = r1.rect.center();
    let scale = 0.86 * (r1.rect.width() as f64 / f.bx).min(r1.rect.height() as f64 / f.by);
    let ort = |x: f64, y: f64| c + vec2((x * scale) as f32, (-y * scale) as f32);
    let v = poly.iter().map(|q| ort(nr(&q[0]), nr(&q[1]))).collect();
    p.add(Shape::convex_polygon(
        v,
        crate::design::TEAL.gamma_multiply(0.25),
        Stroke::new(1_f32, crate::design::TEAL),
    ));
    let rect = Rect::from_two_pos(ort(-f.bx / 2., -f.by / 2.), ort(f.bx / 2., f.by / 2.));
    p.rect_stroke(
        rect,
        0.,
        Stroke::new(1_f32, crate::design::SUB),
        StrokeKind::Inside,
    );
    p.circle_filled(c, 2., crate::design::SUB);
    let w = &r["design"];
    p.circle_filled(
        ort(nr(&w["ex_m"]), nr(&w["ey_m"])),
        4.,
        crate::design::WARNUNG,
    );
    ui.label("Lokale Sohle · x rechts, y oben · Türkis Druckkontakt · Punkt Druckresultierende");
}
fn ergebnis(ui: &mut Ui, f: &Fundament, r: &Value, fall: usize) {
    if let Some(b) = r["block"].as_str() {
        ui.colored_label(crate::design::WARNUNG, b);
        return;
    }
    ui.label("Maßgebende Einzelwerte je Familie · zugehörige Fälle separat beurteilen");
    if let Some(map) = r["maxima"].as_object() {
        for (k, x) in map {
            ui.label(format!("{} · {} · {:.4}", k, x[0], nr(&x[1])));
        }
    }
    ui.label(format!("Noch zu prüfen · {}", r["casesToReview"]));
    ui.label(format!(
        "Offene Fallgruppen · {}",
        r["familiesWithoutUnblockedCase"]
    ));
    let q = &r["cases"][fall];
    if let Some(m) = q["block"].as_str() {
        ui.colored_label(crate::design::WARNUNG, m);
    }
    if let Some(v) = q["open"].as_array() {
        for x in v {
            ui.colored_label(crate::design::WARNUNG, x.as_str().unwrap_or_default());
        }
    }
    if let Some(w) = q["design"].as_object() {
        ui.label(format!(
            "N {:.3} kN · H {:.3} kN · ex {:.4} m · ey {:.4} m · A′ {:.4} m²",
            nr(&w["n"]),
            nr(&w["h"]),
            nr(&w["ex_m"]),
            nr(&w["ey_m"]),
            nr(&w["flaeche_m2"])
        ));
        bild(ui, f, q);
        ui.label(format!(
            "Kontakt {:.2} % · Spitzendruck {:.3} kPa",
            100. * nr(&q["contact"]["anteil"]),
            nr(&q["contact"]["maximum_kpa"])
        ));
        for (name, x) in [
            ("Gleiten", &q["sliding"]["ratio"]),
            ("Grundbruch", &q["bearing"]["ratio"]),
            ("Kippen", &q["equilibrium"]["governing"]),
            ("Setzung", &q["settlement"]["ratio"][0]),
            ("Verdrehung", &q["settlement"]["ratio"][1]),
        ] {
            if let Some(wert) = x.as_f64() {
                ui.label(format!("{name} · Verhältnis {wert:.4}"));
            }
        }
        if let Some(x) = q["settlement"]["maxMm"].as_f64() {
            ui.label(format!(
                "Maximal {:.3} mm · Neigung {:.6}",
                x,
                nr(&q["settlement"]["tilt"])
            ));
        }
    }
    ui.collapsing("Lastanteile und Rechenwerte anzeigen", |ui| {
        ui.monospace(serde_json::to_string_pretty(q).unwrap_or_default());
    });
}
impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Einzelfundamente · EN 1997-1");
        ui.label("Eigenständige geotechnische Prüfung. EC2 einschließlich Durchstanzen, Gesamtstabilität, Aufschwimmen und hydraulische Nachweise bleiben offen.");
        if v.is_none() {
            if ui.button("Gründung anlegen").clicked() {
                *v = Some(Eingabe {
                    land: s
                        .norm
                        .as_ref()
                        .map(|x| x.country.clone())
                        .unwrap_or_default(),
                    region: s
                        .norm
                        .as_ref()
                        .map(|x| x.region.clone())
                        .unwrap_or_default(),
                    ..Default::default()
                });
            }
            return;
        }
        if ui
            .collapsing("Gesamte Gründung entfernen", |ui| {
                ui.button("Alle Fundamentdaten verwerfen").clicked()
            })
            .body_returned
            == Some(true)
        {
            *v = None;
            *self = Self::default();
            return;
        }
        let e = v.as_mut().unwrap();
        ui.horizontal_wrapped(|ui| {
            for land in ["DE", "AT"] {
                if ui.selectable_label(e.land == land, land).clicked() && e.land != land {
                    e.land = land.into();
                    e.region.clear();
                    e.geltung.clear();
                    e.ausgabe.clear();
                    for f in &mut e.fundamente {
                        for a in &mut f.faelle {
                            a.quelle.clear();
                        }
                    }
                }
            }
        });
        feld(ui, "Bundesland", &mut e.region);
        ui.label(if e.land == "DE" {
            "DIN EN 1997-1/NA:2010-12 + DIN 1054:2021-04"
        } else {
            "ÖNORM B 1997-1-1:2021-06-01 + ÖNORM B 1997-1-2:2021-08-15"
        });
        feld(
            ui,
            "Normausgaben einschließlich nationaler Ergänzungen",
            &mut e.ausgabe,
        );
        feld(ui, "Stichtag, Landesvorschrift und Geltung", &mut e.geltung);
        ui.horizontal_wrapped(|ui| {
            for (i, f) in e.fundamente.iter().enumerate() {
                if ui
                    .selectable_value(&mut self.wahl, i, format!("{} · {}", i + 1, f.id))
                    .clicked()
                {
                    self.fall = 0;
                }
            }
            if ui.button("Fundament ergänzen").clicked() {
                self.wahl = e.fundamente.len();
                self.fall = 0;
                e.fundamente.push(Default::default());
            }
        });
        if e.fundamente.is_empty() {
            return;
        }
        self.wahl = self.wahl.min(e.fundamente.len() - 1);
        if ui
            .collapsing("Auswahl entfernen", |ui| {
                ui.button("Ausgewähltes Fundament löschen").clicked()
            })
            .body_returned
            == Some(true)
        {
            e.fundamente.remove(self.wahl);
            self.fall = 0;
            return;
        }
        let f = &mut e.fundamente[self.wahl];
        feld(ui, "Fundamentkennung", &mut f.id);
        feld(
            ui,
            "Baugrundgutachten, Bodenprofil, Wasser und Abschnitt",
            &mut f.gutachten,
        );
        feld(
            ui,
            "Abgrenzung · Eigengewicht und Überdeckung nur einmal, keine Einspannung im Boden",
            &mut f.annahmen,
        );
        ui.label("Sohlenmitte global XYZ [m] · lokale x-Achse ab +X gegen Uhrzeigersinn");
        xyz(ui, &mut f.ort);
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Winkel [°]", &mut f.winkel);
            zahl(ui, "Bx [m]", &mut f.bx);
            zahl(ui, "By [m]", &mut f.by);
            zahl(ui, "Dicke [m]", &mut f.dicke);
            zahl(ui, "Tiefe [m]", &mut f.tiefe);
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Wichten [kN/m³]");
            zahl(ui, "Beton", &mut f.beton);
            zahl(ui, "Boden feucht", &mut f.erde);
            zahl(ui, "gesättigt", &mut f.satt);
            zahl(ui, "Wasser", &mut f.wasser);
        });
        ui.checkbox(&mut f.oberbau_allein,"Alle Eingangskräfte schließen Fundamentgewicht, Überdeckung und Sohlenwasser aus. Diese Anteile werden hier genau einmal ergänzt.");
        ui.collapsing(format!("Lagergruppe · {} Knoten",f.knoten.len()),|ui|{
 if let Some((m,_))=fem{
 ui.label("Reaktionen werden umgekehrt und an die Sohle transportiert. Lager je Fundament nur einmal auswählen.");
 if crate::polster::gruppieren(ui,m,&mut f.knoten){f.bindung.clear();}
 for &i in &m.lager{
 if crate::polster::einzelwert(m,i).is_err(){continue}
 let p=m.punkte[i];let mut an=f.knoten.contains_key(&i);
 if ui.checkbox(&mut an,format!("K{i} · {p:.4?} · {}",m.bezug(i))).changed(){
 if an{f.knoten.insert(i,p);}else{f.knoten.remove(&i);}f.bindung.clear();
 }}
 if ui.button("Lagergruppe leeren").clicked(){f.knoten.clear();f.bindung.clear();}
 if !f.knoten.is_empty()&&s.bestaetigt==run&&ui.button("Auswahl an diesen FEM-Lauf binden").clicked(){f.bindung=run.into();}
 }else{ui.label("Für Reaktionen zuerst das Gesamtmodell rechnen.");}
 });
        ui.horizontal_wrapped(|ui| {
            for (i, k) in f.faelle.iter().enumerate() {
                ui.selectable_value(&mut self.fall, i, format!("{} · {}", i + 1, k.name));
            }
            if ui.button("Fall ergänzen").clicked() {
                self.fall = f.faelle.len();
                f.faelle.push(Default::default());
            }
        });
        if f.faelle.is_empty() {
            return;
        }
        self.fall = self.fall.min(f.faelle.len() - 1);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Als neue Situation kopieren").clicked() {
                let mut x = f.faelle[self.fall].clone();
                x.name.clear();
                self.fall = f.faelle.len();
                f.faelle.push(x);
            }
            if ui.button("Fall entfernen").clicked() {
                f.faelle.remove(self.fall);
            }
        });
        if self.fall >= f.faelle.len() {
            return;
        }
        ui.push_id((self.wahl, self.fall), |ui| {
            last(ui, &mut f.faelle[self.fall], s, fem, f.tiefe > f.dicke)
        });
        let f = &e.fundamente[self.wahl];
        let key = f.schluessel(e, run);
        match f.auswerten(e, s, run, fem) {
            Err(x) => {
                ui.colored_label(crate::design::WARNUNG, x);
            }
            Ok(r) => {
                if f.stand != key {
                    ui.label("Vorschau · nach Änderung für den Bericht erneut bestätigen");
                } else {
                    ui.label("Eingabestand bestätigt · offene Punkte weiter prüfen");
                }
                ergebnis(ui, f, &r, self.fall);
                if !leer(run)
                    && s.bestaetigt == run
                    && ui
                        .button(
                            "Eingabestand einschließlich offener Punkte im Bericht dokumentieren",
                        )
                        .clicked()
                {
                    e.fundamente[self.wahl].stand = key;
                }
            }
        }
    }
}

impl Sicht {
    pub(crate) fn sprung(&mut self, i: usize) {
        self.wahl = i;
        self.fall = 0
    }
}
