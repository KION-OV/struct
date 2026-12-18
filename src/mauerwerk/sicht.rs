use super::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Sicht {
    wahl: usize,
    fall: usize,
    weg: Option<String>,
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(TextEdit::singleline(x).desired_width(ui.available_width()));
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64) {
    ui.label(name);
    ui.add(DragValue::new(x).speed(0.01).max_decimals(6));
}
fn opt(ui: &mut Ui, name: &str, x: &mut Option<f64>) {
    ui.horizontal_wrapped(|ui| {
        let mut da = x.is_some();
        if ui.checkbox(&mut da, name).changed() {
            *x = da.then_some(0.)
        }
        if let Some(q) = x {
            zahl(ui, "Wert", q)
        }
    });
}
fn wahl(ui: &mut Ui, name: &str, v: &mut String, a: &[&str]) {
    ComboBox::from_label(name)
        .selected_text(if v.is_empty() {
            "Auswählen"
        } else {
            v.as_str()
        })
        .show_ui(ui, |ui| {
            for &s in a {
                ui.selectable_value(v, s.to_string(), s);
            }
        });
}
fn skizze(ui: &mut Ui, w: &Wand) {
    if ![w.l, w.h, w.t].into_iter().all(positiv) {
        return;
    }
    let width = ui.available_width().min(560.);
    if width < 160. {
        return;
    }
    let (platz, _) = ui.allocate_exact_size(vec2(width, 235.), Sense::hover());
    let p = ui.painter().with_clip_rect(platz);
    let c = ui.visuals().text_color();
    let farbe = ui.visuals().selection.stroke.color;
    let scale = ((width - 88.) / w.l as f32).min(130. / w.h as f32);
    if !scale.is_finite() || scale <= 0. {
        return;
    }
    let a = platz.left_top() + vec2(16., 32.);
    let rect = Rect::from_min_size(a, vec2(w.l as f32, w.h as f32) * scale);
    p.rect_filled(rect, 1., ui.visuals().faint_bg_color);
    let linie = Stroke::new(1_f32, c);
    p.rect_stroke(rect, 0., linie, StrokeKind::Inside);
    let unten = rect.bottom() + 34.;
    let grund = Rect::from_min_size(
        pos2(rect.left(), unten),
        vec2(rect.width(), (w.t as f32 * scale).clamp(3., 21.)),
    );
    p.rect_stroke(grund, 0., linie, StrokeKind::Inside);
    let label = |ort: Pos2, s: String| {
        p.text(ort, Align2::LEFT_CENTER, s, FontId::proportional(11.), c);
    };
    for (f, n) in [(0., "Kopf"), (0.5, "Mitte"), (1., "Fuß")] {
        let y = rect.top() + rect.height() * f;
        p.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.5_f32, farbe),
        );
        label(pos2(rect.right() + 4., y), n.into())
    }
    for k in &w.lager {
        let x = rect.left() + k.x as f32 * scale;
        let b = k.breite as f32 * scale;
        if k.breite <= 0. || x < rect.left() || x + b > rect.right() + 0.1 {
            continue;
        }
        p.line_segment([pos2(x, a.y), pos2(x + b, a.y)], Stroke::new(4_f32, farbe));
        p.arrow(pos2(x + b / 2., a.y - 24.), vec2(0., 20.), linie);
        let h = grund.height() * (k.tiefe / w.t) as f32;
        let y = grund.center().y + grund.height() * (k.ex / w.t) as f32;
        if h > 0. && h.is_finite() && y.is_finite() {
            p.rect_filled(
                Rect::from_center_size(pos2(x + b / 2., y), vec2(b, h)),
                0.,
                farbe,
            );
        }
    }
    label(
        pos2(rect.left(), rect.bottom() + 15.),
        format!("L {:.3} m × H {:.3} m", w.l, w.h),
    );
    label(
        pos2(grund.left(), grund.bottom() + 10.),
        format!("Grundriss · t {:.0} mm", 1000. * w.t),
    );
}
fn eingeben(ui: &mut Ui, w: &mut Wand, de: bool, s: &System) {
    text(ui, "Nachweiskennung", &mut w.id);
    let mut ids = vec![""];
    ids.extend(
        s.teile
            .iter()
            .filter(|t| t.flaeche && t.rolle == Rolle::Tragend)
            .map(|t| t.id.as_str()),
    );
    wahl(ui, "Modellwand · leer für Handmaß", &mut w.objekt, &ids);
    if let Some(t) = s.teile.iter().find(|t| t.id == w.objekt) {
        match schale::masse(t, s) {
            Ok([l, h, d]) => {
                ui.label(format!(
                    "{} · {} · L {l:.3} m · H {h:.3} m · t {d:.3} m · E {:.1} MPa",
                    t.geschoss,
                    t.material,
                    t.e_gpa * 1000.
                ));
                if ui.button("Modellmaße übernehmen").clicked() {
                    w.l = l;
                    w.h = h;
                    w.t = d;
                    w.schnitte_ok = false
                }
            }
            Err(x) => {
                ui.label(x);
            }
        }
    }
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "L m", &mut w.l);
        zahl(ui, "H licht m", &mut w.h);
        zahl(ui, "t m", &mut w.t);
        zahl(ui, "t min m", &mut w.tmin);
    });
    skizze(ui, w);
    text(
        ui,
        "Halterung und Knicklängenbeleg · volle Auflagertiefe",
        &mut w.halterung,
    );
    if de
        && ui
            .checkbox(
                &mut w.massiv,
                "Flächige Massivdecken · ρ₂ aus Kopfausmitte nach NA.16",
            )
            .changed()
    {
        w.rho = 1.;
    }
    if !w.massiv {
        zahl(ui, "ρ = hef / H", &mut w.rho)
    }
    ui.checkbox(
        &mut w.ausgesteift,
        "Ausgesteift, vertikale Rechteckwand ohne Schwächungen, voll aufliegend",
    );
    ui.strong("Mauerwerk · Festigkeiten in MPa");
    text(
        ui,
        "Stein · Produkt, Kategorie, Gruppe und Zulassung",
        &mut w.stein,
    );
    text(ui, "Mörtel einschließlich Kimmschicht", &mut w.moertel);
    text(
        ui,
        "Kennwertnachweis mit Ausgabe und Abschnitt",
        &mut w.beleg,
    );
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Steinhöhe mm", &mut w.steinhoehe);
        zahl(ui, "Steinlänge mm", &mut w.steinlaenge);
        zahl(ui, "Überbindung mm", &mut w.verband);
    });
    ui.checkbox(&mut w.vermortelt, "Stoßfugen voll vermörtelt");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "fk", &mut w.fk);
        zahl(ui, "E", &mut w.emod);
        zahl(ui, "γM", &mut w.gamma);
        zahl(ui, "ζ", &mut w.dauer);
    });
    opt(ui, "Endkriechzahl φ∞", &mut w.kriechen);
    if de {
        if ui
            .button("DE · Kategorie I, γM 1,5 und ζ 0,85, t min ≥ 115 mm einsetzen")
            .clicked()
        {
            w.gamma = 1.5;
            w.dauer = 0.85;
            w.tmin = w.tmin.max(0.115)
        }
        zahl(ui, "Rechnerische Steinzugfestigkeit fbt,cal", &mut w.fbt);
        ui.checkbox(
            &mut w.wind,
            "Ausschließlich Wind als Scheibenlast in allen Fällen · NA.19",
        );
        ui.label(
            "fvk0 nach Tabelle NA.12 vor Stoßfugenabminderung. Null verzichtet auf den Haftanteil.",
        );
    } else {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Reibungsbeiwert", &mut w.reibung);
            zahl(ui, "Grenze fvk", &mut w.schubgrenze);
            zahl(ui, "Plattenschub fvk,quer", &mut w.quergrenze);
        });
        text(ui,"Projektbeleg zu Anhang G, Reibung, Stoßfugen und Grenzwerten für beide Schubrichtungen",&mut w.plattenbeleg);
    }
    opt(ui, "Haftscherfestigkeit fvk0", &mut w.fvk0);
    ui.checkbox(
        &mut w.material_ok,
        "Unbewehrt, Kategorie I, vollflächige Lagerfugen, Verband und Materialwerte geprüft",
    );
    ui.checkbox(
        &mut w.national,
        "Nationale Regeln und Anwendbarkeit am Standort geprüft",
    );
}
fn lasten(ui: &mut Ui, w: &mut Wand, m: Fem) {
    ui.strong("Einwirkungen · ganze Wand");
    if ui
        .checkbox(
            &mut w.fem,
            "Alle STR-, charakteristischen und häufigen Kombinationen aus der FEM",
        )
        .changed()
    {
        w.schnitte_ok = false
    }
    ui.label("N Druck positiv in kN, M quer und Mw in der Wandebene in kNm, V in der Wandebene und Q quer in kN.");
    if !w.fem || !w.faelle.is_empty() {
        if w.fem {
            ui.label("Handfälle separat halten. Für die FEM eine eigene Wand anlegen.");
        }
        let mut weg = None;
        for (i, k) in w.faelle.iter_mut().enumerate() {
            ui.push_id(("fall", i), |ui| {
                ui.separator();
                text(ui, "Eindeutiger Fallname", &mut k.name);
                wahl(
                    ui,
                    "Situation",
                    &mut k.art,
                    &["ULS_STR", "SLS_CHAR", "SLS_FREQ"],
                );
                text(
                    ui,
                    "Quelle, gleichzeitige Lasten, Faktoren, Vorzeichen und Schnittlage",
                    &mut k.beleg,
                );
                for (ort, p) in ["Fuß", "Mitte", "Kopf"].into_iter().zip(&mut k.werte) {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(ort);
                        for (n, v) in [
                            ("N", &mut p.n),
                            ("M", &mut p.m),
                            ("Mw", &mut p.mw),
                            ("V", &mut p.v),
                            ("Q", &mut p.q),
                        ] {
                            zahl(ui, n, v)
                        }
                    });
                }
                if ui.small_button("Handfall entfernen").clicked() {
                    weg = Some(i)
                }
            });
        }
        if let Some(i) = weg {
            w.faelle.remove(i);
        }
        if !w.fem && ui.button("+ Handfall").clicked() {
            w.faelle.push(Lastfall::default())
        }
    }
    text(
        ui,
        "Modellbeleg · Laststellungen, Zusatzmomente, E-Modul, Netz und Lasteinleitung",
        &mut w.modell,
    );
    ui.checkbox(
        &mut w.schnitte_ok,
        "Alle maßgebenden Fälle, Lastspitzen, Torsion und Schnittlage geprüft",
    );
    ui.strong("Örtliche Lasten am Wandkopf");
    ui.checkbox(&mut w.lagerfrei, "Keine örtlichen Einzellasten");
    let options: Vec<&str> = if w.fem {
        m.map(|(netz, _)| {
            netz.design
                .iter()
                .filter(|k| k.kind == "ULS_STR")
                .map(|k| k.case.as_str())
                .collect()
        })
        .unwrap_or_default()
    } else {
        w.faelle
            .iter()
            .filter(|k| k.art == "ULS_STR")
            .map(|k| k.name.as_str())
            .collect()
    };
    let mut weg = None;
    for (i, a) in w.lager.iter_mut().enumerate() {
        ui.push_id(("lager",i),|ui|{
 text(ui,"Auflagerkennung je Fall",&mut a.name);wahl(ui,"Zugehöriger STR-Fall",&mut a.fall,&options);
 ui.horizontal_wrapped(|ui|{
 zahl(ui,"Links ab Ursprung m",&mut a.x);zahl(ui,"Breite m",&mut a.breite);zahl(ui,"Tiefe m",&mut a.tiefe);zahl(ui,"Ausmitte quer m",&mut a.ex);zahl(ui,"N lokal kN",&mut a.kraft);
 });
 opt(ui,"Zusätzliche Pressung MPa",&mut a.hintergrund);
 text(ui,"Lastbeleg einschließlich maßgebender Stellungen und Lastverteilung",&mut a.beleg);
 ui.checkbox(&mut a.vollstein,"Vollstein Gruppe 1, gleichförmige Pressung, 60° Ausbreitung und Überlagerung in Wandmitte geprüft");
 if ui.small_button("Auflager entfernen").clicked(){weg=Some(i)}
 });
    }
    if let Some(i) = weg {
        w.lager.remove(i);
    }
    if ui.button("+ Örtliche Pressung").clicked() {
        w.lagerfrei = false;
        w.lager.push(Auflager::default())
    }
}

fn wert(v: &Value) -> String {
    v.as_f64()
        .map(|x| format!("{x:.4}"))
        .unwrap_or_else(|| "–".into())
}
fn name(v: &Value) -> &str {
    v.as_str().unwrap_or("–")
}
fn ergebnis(ui: &mut Ui, r: &Value, fall: &mut usize) {
    ui.separator();
    ui.strong(format!(
        "{} · fd {} MPa",
        name(&r["method"]),
        wert(&r["fdMPa"])
    ));
    let k = &r["governing"];
    if !k.is_null() {
        ui.label(format!(
            "Größte berechenbare Ausnutzung {} · {} · {}",
            wert(&k["ratio"]),
            name(&k["case"]),
            name(k.get("location").unwrap_or(&k["bearing"]))
        ));
    }
    let rows = r["cases"].as_array().unwrap();
    *fall = (*fall).min(rows.len().saturating_sub(1));
    if let Some(i) = rows.iter().position(|v| v["case"] == k["case"]) {
        if ui.button("Maßgebenden Fall zeigen").clicked() {
            *fall = i
        }
    }
    if !rows.is_empty() {
        ComboBox::from_label("Kombination")
            .selected_text(name(&rows[*fall]["case"]))
            .show_ui(ui, |ui| {
                for (j, a) in rows.iter().enumerate() {
                    let offen = a["sections"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|v| !v["issues"].as_array().unwrap().is_empty());
                    ui.selectable_value(
                        fall,
                        j,
                        format!(
                            "{} · {} {}",
                            name(&a["case"]),
                            name(&a["kind"]),
                            if offen { "· offen" } else { "" }
                        ),
                    );
                }
            });
        let a = &rows[*fall];
        ui.label(format!(
            "ρ {} · hef {} m · hef/t {}",
            wert(&a["rho"]),
            wert(&a["effectiveHeightM"]),
            wert(&a["slenderness"])
        ));
        for v in a["sections"].as_array().unwrap() {
            let p = &v["actions"];
            ui.strong(name(&v["location"]));
            ui.label(format!(
                "N {} · M {} · Mw {} · V {} · Q {}",
                wert(&p["n"]),
                wert(&p["m"]),
                wert(&p["mw"]),
                wert(&p["v"]),
                wert(&p["q"])
            ));
            ui.label(format!(
                "M/N {} m · Mw/N {} m",
                wert(&v["eLoadM"]),
                wert(&v["eInPlaneM"])
            ));
            if let Some(d) = v.get("stability") {
                ui.label(format!(
                    "einit {} + ek {} · e gesamt {} m · Φ quer {} · Φ längs {}",
                    wert(&d["eInitM"]),
                    wert(&d["eCreepM"]),
                    wert(&d["eDesignM"]),
                    wert(&d["phiTransverse"]),
                    wert(&d["phiLongitudinal"])
                ));
                let q = &v["shear"];
                ui.label(format!(
                    "NRd {} kN · VRd {} kN · QRd {} kN",
                    wert(&d["NRd"]),
                    wert(&q["VRd"]),
                    wert(&q["QRd"])
                ));
                ui.label(format!(
                    "Druck {} · Schub in Ebene {} · quer {} · Summe {}",
                    wert(&d["utilization"]),
                    wert(&q["ratioV"]),
                    wert(&q["ratioQ"]),
                    wert(&q["sum"])
                ));
            }
            for x in v["issues"].as_array().unwrap() {
                ui.label(format!("Offen · {}", name(x)));
            }
        }
        ui.collapsing("Rechenwerte und Herkunft", |ui| {
            ui.monospace(serde_json::to_string_pretty(a).unwrap());
        });
    }
    for x in r["bearings"].as_array().unwrap() {
        ui.label(format!(
            "{} · {} · {} MPa · Ausnutzung {}",
            name(&x["name"]),
            name(&x["case"]),
            wert(&x["pressureMPa"]),
            wert(&x["utilization"])
        ));
        if let Some(t) = x.get("blocked") {
            ui.label(name(t));
        }
    }
    if !r["mesh"].is_null() {
        ui.collapsing("Schnittlinien und Elemente", |ui| {
            ui.monospace(serde_json::to_string_pretty(&r["mesh"]).unwrap());
        });
    }
    for x in r["issues"].as_array().unwrap() {
        ui.label(format!("Offen · {}", name(x)));
    }
    if r["criteriaMet"] == true {
        ui.label("Erfasste Kriterien im bestätigten Rechenbereich eingehalten.");
    }
}
impl Sicht {
    pub fn zeigen(&mut self, ui: &mut Ui, s: &System, v: &mut Option<Eingabe>, run: &str, f: Fem) {
        ui.heading("Tragendes Mauerwerk");
        ui.label("EC6 · Generation 1 · Unbewehrte Rechteckwände. Keine Bemessungsfreigabe.");
        if v.is_none() && ui.button("Wandbemessung anlegen").clicked() {
            *v = Some(Eingabe::default())
        }
        let Some(e) = v else { return };
        ui.horizontal_wrapped(|ui| {
            for land in ["DE", "AT"] {
                if ui
                    .selectable_value(&mut e.land, land.to_owned(), land)
                    .changed()
                {
                    e.norm = if land == "DE" { DE } else { AT }.into();
                    e.region.clear();
                    e.parameter.clear();
                    e.geltung.clear();
                    for w in &mut e.waende {
                        w.national = false;
                        w.stand.clear();
                        w.tmin = 0.;
                        w.gamma = 0.;
                        w.dauer = 0.;
                        w.massiv = false;
                        w.wind = false;
                        w.fvk0 = None;
                        w.plattenbeleg.clear();
                    }
                }
            }
            ui.checkbox(&mut e.probe, "Synthetische Rechenprobe");
        });
        wahl(ui, "Bundesland", &mut e.region, regionen(&e.land));
        ui.label(&e.norm);
        if e.land == "AT" {
            ui.label("Nationale Werte und Zulässigkeit des EN-Anhangs G anhand der ÖNORM projektbezogen prüfen.");
        }
        text(ui, "Landesrecht, Stichtag und Geltung", &mut e.geltung);
        text(
            ui,
            "Nationale Abschnitte und Parameterbelege",
            &mut e.parameter,
        );
        ui.horizontal_wrapped(|ui| {
            for (i, w) in e.waende.iter().enumerate() {
                if ui
                    .selectable_value(&mut self.wahl, i, format!("{} · {}", i + 1, w.id))
                    .changed()
                {
                    self.fall = 0
                }
            }
            if ui.button("+ Wand").clicked() {
                self.wahl = e.waende.len();
                e.waende.push(Wand::default());
                self.fall = 0
            }
            if let Some(w) = e.waende.get(self.wahl) {
                if ui.button("Kopie anlegen").clicked() {
                    let mut w = w.clone();
                    w.id.clear();
                    w.stand.clear();
                    w.schnitte_ok = false;
                    self.wahl = e.waende.len();
                    e.waende.push(w)
                }
            }
        });
        self.wahl = self.wahl.min(e.waende.len().saturating_sub(1));
        let i = self.wahl;
        let Some(w) = e.waende.get_mut(i) else { return };
        let key = hash(&(run, i, &w));
        if self.weg.as_ref() == Some(&key) {
            if ui.button("Wandnachweis endgültig entfernen").clicked() {
                e.waende.remove(i);
                self.weg = None;
                return;
            }
            if ui.button("Abbrechen").clicked() {
                self.weg = None
            }
        } else if ui.button("Wandnachweis entfernen …").clicked() {
            self.weg = Some(key)
        }
        let before = w.clone();
        ui.push_id(("ec6", i), |ui| {
            eingeben(ui, w, e.land == "DE", s);
            lasten(ui, w, f)
        });
        if *w != before {
            w.stand.clear()
        }
        let w = &e.waende[i];
        match w.rechnen(e, s, run, f) {
            Err(x) => {
                ui.label(format!("Gesperrt · {x}"));
            }
            Ok(r) => {
                ergebnis(ui, &r, &mut self.fall);
                if r["reviewCurrent"] == false {
                    ui.label(
                        "Prüfstand offen oder veraltet. Quellen und Schnittwerte neu beurteilen.",
                    );
                    if ui.button("Eingaben für diesen Lauf bestätigen").clicked() {
                        e.waende[i].stand = w.key(e, run)
                    }
                }
            }
        }
    }
}
