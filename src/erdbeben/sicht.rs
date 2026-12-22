use super::*;
use eframe::egui::*;
use std::sync::{
    mpsc::{self, Receiver},
    Arc,
};
#[derive(Default)]
pub struct Sicht {
    lauf: Option<(String, Arc<AtomicBool>, Receiver<Value>)>,
    ergebnis: Option<(String, Value)>,
    mode: usize,
    seite: usize,
    element: usize,
}
impl Drop for Sicht {
    fn drop(&mut self) {
        if let Some((_, stop, _)) = &self.lauf {
            stop.store(true, Ordering::Relaxed);
        }
    }
}
pub(super) fn feld(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(TextEdit::singleline(v).desired_width(ui.available_width()));
}
pub(super) fn zahl(ui: &mut Ui, name: &str, x: &mut f64) {
    ui.label(name);
    ui.add(DragValue::new(x).speed(0.001).max_decimals(7));
}
pub(super) fn wahl(ui: &mut Ui, name: &str, x: &mut Option<bool>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.selectable_value(x, Some(true), "Ja");
        ui.selectable_value(x, Some(false), "Nein");
        ui.selectable_value(x, None, "Offen");
    });
}
fn spektrum(ui: &mut Ui, v: &mut Eingabe) {
    ui.strong("Horizontales Bemessungsspektrum Sd · m/s² und s");
    let sp = &mut v.spektrum;
    let mut liste = !sp.tabelle.is_empty();
    if ui
        .checkbox(
            &mut liste,
            "Projektkurve als endgültige Bemessungsordinaten",
        )
        .changed()
    {
        if liste {
            sp.tabelle = vec![[0.; 2]; 2]
        } else {
            sp.tabelle.clear()
        }
    }
    if liste {
        ui.label("Mit T = 0 beginnen. Boden, Bedeutung und q in Sd berücksichtigen. Keine Extrapolation.");
        let mut weg = None;
        for (i, p) in sp.tabelle.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "T", &mut p[0]);
                zahl(ui, "Sd", &mut p[1]);
                if ui.button("Entfernen").clicked() {
                    weg = Some(i)
                }
            });
        }
        if let Some(i) = weg {
            sp.tabelle.remove(i);
        }
        if ui.button("Ordinate ergänzen").clicked() {
            sp.tabelle.push([0.; 2]);
        }
    } else {
        ui.label("EN 1998-1 §3.2.2.5 · nur bei belegter Anwendbarkeit. Spektrales Plateau und Referenzbodenbeschleunigung unterscheiden.");
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "agR", &mut sp.agr);
            zahl(ui, "γI", &mut sp.gamma);
            zahl(ui, "S", &mut sp.boden);
            zahl(ui, "q", &mut sp.q);
            zahl(ui, "TB", &mut sp.tb);
            zahl(ui, "TC", &mut sp.tc);
            zahl(ui, "TD", &mut sp.td);
            zahl(ui, "β", &mut sp.beta);
        });
    }
    if sp.pruefen().is_ok() {
        let end = sp.tabelle.last().map(|p| p[0]).unwrap_or(4.);
        let (r, p) = ui.allocate_painter(vec2(ui.available_width(), 120.), Sense::hover());
        let a = r.rect.shrink(5.);
        let werte: Vec<_> = (0..=200)
            .filter_map(|i| {
                let t = end * (i as f64 / 200.);
                sp.sd(t).ok().map(|x| (t, x))
            })
            .collect();
        let max = werte.iter().map(|x| x.1).fold(0., f64::max);
        if pos(max) {
            let punkte = werte
                .iter()
                .map(|&(x, y)| {
                    pos2(
                        a.left() + a.width() * (x / end) as f32,
                        a.bottom() - a.height() * (y / max) as f32,
                    )
                })
                .collect();
            p.line_segment(
                [a.left_bottom(), a.right_bottom()],
                Stroke::new(1_f32, crate::design::SUB),
            );
            p.add(Shape::line(punkte, Stroke::new(2_f32, crate::design::TEAL)));
            ui.label(format!(
                "T von 0 bis {end:.3} s · Diagrammhöhe {max:.4} m/s²"
            ));
        }
    }
}
pub(super) fn eingaben(ui: &mut Ui, s: &System, v: &mut Eingabe, modal: bool) {
    wahl(ui, "Erdbebenrechnung erforderlich?", &mut v.erforderlich);
    feld(
        ui,
        "Entscheidung mit Landesrecht, Stichtag und Abschnitt",
        &mut v.grund,
    );
    ui.horizontal_wrapped(|ui| {
        for land in ["DE", "AT"] {
            if ui.selectable_label(v.land == land, land).clicked() && v.land != land {
                v.land = land.into();
                v.ausgabe.clear();
                v.region.clear();
                v.gefahr.clear();
                v.fundstelle.clear();
            }
        }
    });
    feld(ui, "Bundesland", &mut v.region);
    feld(
        ui,
        "EN 1998-1 und nationaler Anhang mit Ausgabe",
        &mut v.ausgabe,
    );
    ui.label(if v.land == "AT" {
        "ÖNORM B 1998-1:2017-07-01"
    } else {
        "DIN EN 1998-1/NA:2023-11"
    });
    feld(ui, "Standort", &mut v.ort);
    feld(
        ui,
        "Baugrund, Untergrund und Typ des Spektrums",
        &mut v.boden,
    );
    feld(ui, "Bedeutungsklasse und Nutzung", &mut v.bedeutung);
    feld(
        ui,
        "Gefährdungswert, Einheit, Karte und Quelle",
        &mut v.gefahr,
    );
    if v.erforderlich != Some(true) {
        return;
    }
    wahl(ui, "Vertikalanteil erforderlich?", &mut v.vertikal);
    feld(
        ui,
        "Fundstellen für Spektrum, λ, qd, ν, Drift und Exzentrizität",
        &mut v.fundstelle,
    );
    feld(
        ui,
        "Wirksame Steifigkeiten, Risszustand, Lagerung und Deckenscheiben",
        &mut v.steifigkeit,
    );
    ui.collapsing("Massen · G und φ × ψ2 × Q",|ui|{
 ui.label("Nur Gewichtsanteile aktivieren. Für den statischen Anteil gilt G + ψ2 Q aus den gewählten Fällen. Wind, Ad und unvereinbare Stellungen ausschließen und begründen.");
 if let Some(n)=&s.norm{
 v.vorschlaege(ui,s,n);
 if v.massen.keys().ne(n.aktionen.keys())&&ui.button("Massenquellen mit Basisfällen abgleichen").clicked(){
 v.massen.retain(|k,_|n.aktionen.contains_key(k));for k in n.aktionen.keys(){v.massen.entry(k.clone()).or_default();}
 }
 for (k,q) in &mut v.massen{
 let Some(a)=n.aktionen.get(k) else{continue};
 ui.push_id(k,|ui|{
 wahl(ui,&format!("{} · {:?} · {}",k,a.art,a.kategorie),&mut q.aktiv);
 if a.art==Art::Q&&q.aktiv==Some(true){
 ui.horizontal_wrapped(|ui|{
 ui.label(format!("ψ2 = {:?}",a.psi.map(|x|x[2])));
 if let Some(x)=&mut q.phi{zahl(ui,if v.phi_je_ebene.contains_key(k){"φ Basis"}else{"φ"},x)}else if ui.button("φ eingeben").clicked(){q.phi=Some(-1.);}
 });
 }
 feld(ui,"Quelle und Begründung",&mut q.grund);
 });
 }
 v.gewichtsebenen(ui,n);
 if let Err(m)=v.massenwahl(s,n){ui.colored_label(crate::design::WARNUNG,m);}
 }else{ui.label("Zuerst EN 1990 unter Lasten aktivieren.");}
 });
    ui.collapsing("Geschosse und Massenebenen",|ui|{
 ui.label("Von unten nach oben. Absolute Z-Koordinate der Massenpunkte auf der Decke und Grundrissabmessungen in globalen Richtungen. Untergeschosse oberhalb der festen Basis einschließen.");
 ui.horizontal_wrapped(|ui|zahl(ui,"Feste Basis Z [m]",&mut v.basis));
 let mut weg=None;
 for (i,e) in v.ebenen.iter_mut().enumerate(){ui.horizontal_wrapped(|ui|{
 ui.add(TextEdit::singleline(&mut e.name).hint_text("Geschoss").desired_width(90.));
 zahl(ui,"Z [m]",&mut e.z);zahl(ui,"LX [m]",&mut e.lx);zahl(ui,"LY [m]",&mut e.ly);
 if ui.button("Entfernen").clicked(){weg=Some(i)}
 });}
 if let Some(i)=weg{v.ebenen.remove(i);}
 if ui.button("Geschoss ergänzen").clicked(){v.ebenen.push(Default::default());}
 });
    ui.collapsing("Spektrum und Bodenparameter", |ui| spektrum(ui, v));
    ui.label("Dimensionslose Werte als Dezimalzahlen. Für 5 % den Wert 0,05 eintragen.");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Dämpfung ξ", &mut v.daempfung);
        if modal {
            zahl(ui, "Zielmasse", &mut v.ziel);
            ui.label("Formen");
            ui.add(DragValue::new(&mut v.anzahl));
        }
        zahl(ui, "qd", &mut v.qd);
        zahl(ui, "ν", &mut v.nu);
        zahl(ui, "Driftgrenze", &mut v.grenze);
    });
    if !modal {
        zahl(ui, "Zufällige Exzentrizität e/L", &mut v.exz);
        return;
    }
    ui.label("Statische Torsion · Bezugsform je Richtung nach Prüfung der Beteiligung wählen. Bei 0 zunächst nur Moden anzeigen.");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "e/L", &mut v.exz);
        zahl(ui, "λ", &mut v.lambda);
        for (i, d) in ["X", "Y"].iter().enumerate() {
            ui.label(format!("Form {d}"));
            ui.add(DragValue::new(&mut v.bezugsform[i]));
        }
    });
}
fn nr(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn formbild(ui: &mut Ui, m: &Netz, f: &Value) {
    let Some(q) = f["translationXYZ"].as_array() else {
        return;
    };
    if q.len() != m.punkte.len() {
        return;
    }
    let u: Vec<Punkt> = q
        .iter()
        .map(|x| std::array::from_fn(|j| nr(&x[j])))
        .collect();
    let max = u.iter().copied().map(fem::norm).fold(0., f64::max);
    if !pos(max) {
        return;
    }
    let mitte = m.punkte[0];
    let l = m
        .punkte
        .iter()
        .map(|&x| fem::norm(minus(x, mitte)))
        .fold(0., f64::max);
    let xy = |i: usize, k: f64| {
        let [x, y, z]: Punkt =
            std::array::from_fn(|d| m.punkte[i][d] - mitte[d] + k * u[i][d] * l * 0.15 / max);
        vec2((x - 0.65 * y) as f32, (0.32 * (x + y) - z) as f32)
    };
    let mut bounds = Rect::NOTHING;
    for i in 0..q.len() {
        for k in [0., 1.] {
            bounds.extend_with(xy(i, k).to_pos2());
        }
    }
    let (r, p) = ui.allocate_painter(vec2(ui.available_width(), 200.), Sense::hover());
    let scale = 0.9
        * (r.rect.width() / bounds.width().max(0.001))
            .min(r.rect.height() / bounds.height().max(0.001));
    for (k, color) in [(0., crate::design::SUB), (1., crate::design::TEAL)] {
        let ort = |i| r.rect.center() + (xy(i, k) - bounds.center().to_vec2()) * scale;
        let linie = |i, j| {
            p.line_segment([ort(i), ort(j)], Stroke::new(1_f32, color));
        };
        for &(i, j, ..) in &m.staebe {
            linie(i, j)
        }
        for (ids, ..) in &m.schalen {
            for j in 0..ids.len() {
                linie(ids[j], ids[(j + 1) % ids.len()]);
            }
        }
        for a in &m.arme {
            linie(a.bezug, a.ende);
        }
    }
    ui.label("Grau · Ausgangslage   Türkis · Eigenform, vergrößert, Vorzeichen beliebig");
}
fn anzeigen(
    ui: &mut Ui,
    m: &Netz,
    r: &Value,
    mode: &mut usize,
    seite: &mut usize,
    element: &mut usize,
) {
    ui.strong(r["status"].as_str().unwrap_or_default());
    if let Some(e) = r["block"].as_str() {
        ui.colored_label(crate::design::WARNUNG, e);
    }
    let Some(formen) = r["modes"].as_array() else {
        return;
    };
    if let Some(q) = r["massSources"].as_array() {
        super::gewichte::auszug(ui, q);
    }
    ui.label(format!(
        "Beweglich {:.3} t · basisfest {:.3} t · Abdeckung X {:.3} % / Y {:.3} %",
        nr(&r["movingMassT"]),
        nr(&r["fixedMassT"]),
        100. * nr(&r["coverage"][0]),
        100. * nr(&r["coverage"][1])
    ));
    for (i, f) in formen.iter().enumerate() {
        if ui.selectable_label(i==*mode,format!("{} · T {:.5} s · {:.4} Hz · X {:.2} % · Y {:.2} % · Sd {:.4} m/s² · Rest {:.2e}",i+1,nr(&f["periode_s"]),nr(&f["hz"]),100.*nr(&f["anteil"][0]),100.*nr(&f["anteil"][1]),nr(&f["sd"]),nr(&f["rest"]))).clicked(){*mode=i;}
    }
    if let Some(f) = formen.get(*mode) {
        formbild(ui, m, f);
    }
    let Some(drift) = r["drift"].as_array() else {
        return;
    };
    ui.collapsing("Statik der zufälligen Torsion", |ui| {
        if let Some(achsen) = r["torsion"].as_array() {
            for a in achsen {
                ui.label(format!("{} · Basis {:.3} kN", a["axis"], nr(&a["FbKN"])));
                if let Some(ebenen) = a["levels"].as_array() {
                    for e in ebenen {
                        ui.label(format!(
                            "{} · Fi {:.3} kN · e {:.4} m · ±{:.3} kNm",
                            e["level"],
                            nr(&e["FiKN"]),
                            nr(&e["eccentricityM"]),
                            nr(&e["plusMinusMzKNm"])
                        ));
                    }
                }
            }
        }
    });
    ui.strong("Reduzierte Geschossdrift ν dr / h");
    for f in drift {
        ui.label(format!(
            "{} · X {:.5} · Y {:.5} · Grenze {:.5} · {}",
            f["name"],
            nr(&f["reducedDriftRatio"][0]),
            nr(&f["reducedDriftRatio"][1]),
            nr(&f["limit"]),
            if f["exceeded"] == true {
                "überschritten"
            } else {
                "fachlich prüfen"
            }
        ));
    }
    ui.label(
        "Jede Zeile ist eine eigene Hülle. Keine gleichzeitigen Werte für Interaktionsnachweise.",
    );
    ui.horizontal_wrapped(|ui| {
        for (i, name) in ["Basis", "Stabenden", "Schalenmitte", "Knoten"]
            .iter()
            .enumerate()
        {
            if ui.selectable_value(seite, i, *name).changed() {
                *element = 0;
            }
        }
    });
    let (liste, namen, einheit): (&Value, &[&str], &str) = match *seite {
        1 => (
            &r["barEffects"],
            &[
                "A N", "A Vy", "A Vz", "A Mt", "A My", "A Mz", "B N", "B Vy", "B Vz", "B Mt",
                "B My", "B Mz",
            ],
            "kN, kNm lokal",
        ),
        2 => (
            &r["faceEffects"],
            &["Nx", "Ny", "Nxy", "Mx", "My", "Mxy", "Qx", "Qy"],
            "kN/m, kNm/m lokal",
        ),
        3 => (&r["nodeDisplacementMm"], &["ux", "uy", "uz"], "mm"),
        _ => (
            &r["baseReaction"],
            &["X", "Y", "Z", "Mx", "My", "Mz"],
            "kN, kNm",
        ),
    };
    let Some(v) = liste.as_array().filter(|v| !v.is_empty()) else {
        ui.label("Keine Elemente dieser Art");
        return;
    };
    if *seite != 0 {
        *element = (*element).min(v.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.label("Index ab 0");
            ui.add(DragValue::new(element).range(0..=v.len() - 1));
            ui.label(v[*element]["memberId"].as_str().unwrap_or_default());
        });
    }
    let row = match *seite {
        1 => &v[*element]["ends"],
        2 => &v[*element]["centre"],
        3 => &v[*element],
        _ => liste,
    };
    ui.label(einheit);
    for (i, k) in namen.iter().enumerate() {
        let w = &row[i];
        ui.label(format!(
            "{k} · statisch {:.4} · E ±{:.4} · [{:.4}, {:.4}]",
            nr(&w["statisch"]),
            nr(&w["srss"]),
            nr(&w["intervall"][0]),
            nr(&w["intervall"][1])
        ));
    }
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
        ui.heading("Erdbeben · EN 1998-1");
        ui.label("Horizontale modale Analyse am linearen Gesamtmodell. Keine Bemessungsfreigabe.");
        if v.is_none() {
            if ui.button("Erdbebenbeurteilung anlegen").clicked() {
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
            .collapsing("Beurteilung entfernen", |ui| {
                ui.button("EC8-Eingaben verwerfen").clicked()
            })
            .body_returned
            == Some(true)
        {
            *v = None;
            *self = Self::default();
            return;
        }
        let v = v.as_mut().unwrap();
        eingaben(ui, s, v, true);
        let key = v.schluessel(run);
        if self.ergebnis.as_ref().is_some_and(|(k, _)| k != &key) {
            self.ergebnis = None;
        }
        if v.stand != key {
            v.stand.clear();
        }
        if let Some((k, stop, rx)) = &self.lauf {
            if k != &key || ui.button("Modalrechnung abbrechen").clicked() {
                stop.store(true, Ordering::Relaxed);
                self.lauf = None;
                v.stand.clear();
            } else {
                ui.label("Globale Eigenformen werden berechnet …");
                match rx.try_recv() {
                    Ok(out) => {
                        self.ergebnis = Some((key.clone(), out));
                        self.lauf = None;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.lauf = None;
                        ui.label("Rechnung unterbrochen");
                    }
                    _ => ui
                        .ctx()
                        .request_repaint_after(std::time::Duration::from_millis(150)),
                }
            }
        }
        if v.erforderlich == Some(true) && v.vertikal == Some(true) {
            ui.label("Die gemeinsamen Grundlagen werden in der räumlichen Berechnung mit dem Vertikalspektrum geprüft.");
            return;
        }
        if let Err(e) = v.basispruefung(s) {
            ui.colored_label(crate::design::WARNUNG, e);
            return;
        }
        let Some((m, l)) = fem.filter(|_| s.bestaetigt == run && !run.is_empty()) else {
            ui.label("Gesamtlauf prüfen und rechnen.");
            return;
        };
        if v.erforderlich == Some(true) {
            match v.modell(s, m, l) {
                Err(e) => {
                    ui.colored_label(crate::design::WARNUNG, e);
                    return;
                }
                Ok(b) => {
                    for (g, e) in b.ebenen.iter().zip(&v.ebenen) {
                        ui.label(format!(
                            "{} · {:.3} t · Schwerpunkt {:.3?} m",
                            e.name, g.masse_t, g.schwerpunkt_m
                        ));
                    }
                }
            }
        }
        if self.lauf.is_none()
            && ui
                .button(if v.erforderlich == Some(true) {
                    "Ansätze bestätigen und Modalrechnung starten"
                } else {
                    "Begründeten Entfall für diesen Stand speichern"
                })
                .clicked()
        {
            v.stand = key.clone();
            self.ergebnis = None;
            self.mode = 0;
            let (tx, rx) = mpsc::channel();
            let stop = Arc::new(AtomicBool::new(false));
            self.lauf = Some((key.clone(), stop.clone(), rx));
            let (s, v, m, l, run) = (
                s.clone(),
                v.clone(),
                m.clone(),
                Lauf {
                    faelle: l.faelle.clone(),
                    anzahl: l.anzahl,
                },
                run.to_owned(),
            );
            std::thread::spawn(move || {
                let _ = tx.send(dokument(&v, &s, &run, &m, &l, &stop));
            });
            ui.ctx().request_repaint();
        }
        if let Some((_, r)) = &self.ergebnis {
            anzeigen(ui, m, r, &mut self.mode, &mut self.seite, &mut self.element);
        }
    }
}

impl Sicht {
    pub(crate) fn formen(&self, v: &Eingabe, run: &str) -> Option<crate::raum::Satz<'_>> {
        let (key, daten) = self.ergebnis.as_ref()?;
        if v.erforderlich != Some(true) || *key != v.schluessel(run) {
            return None;
        }
        crate::raum::Satz::modal(key, daten, self.mode, false)
    }
    pub(crate) fn perioden(
        &self,
        ui: &mut Ui,
        s: &System,
        p: &crate::plan::Plan,
        v: &Eingabe,
    ) -> Option<Box<ersatz::Ansatz>> {
        let (_, d) = self.ergebnis.as_ref()?;
        let a = ersatz::Ansatz::aus_formen(s, p, v, d).ok()?;
        ui.label("Die beiden Bezugsformen können als Periodenvorschlag in den Lastmanager übernommen werden. Torsionsformen und höhere Moden sind keine automatischen Grundformen.");
        ui.button("Mit diesen T₁ einen Lastentwurf anlegen")
            .clicked()
            .then(|| Box::new(a))
    }
}
