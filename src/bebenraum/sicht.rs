use super::*;
use eframe::egui::*;
use std::sync::{
    mpsc::{self, Receiver},
    Arc,
};
#[derive(Default)]
pub struct Sicht {
    lauf: Option<(String, Arc<AtomicBool>, Receiver<Value>)>,
    erg: Option<(String, Value)>,
    seite: usize,
    index: usize,
}
impl Drop for Sicht {
    fn drop(&mut self) {
        if let Some((_, stop, _)) = &self.lauf {
            stop.store(true, Ordering::Relaxed)
        }
    }
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(TextEdit::singleline(x).desired_width(ui.available_width()));
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(x).speed(0.001).max_decimals(8));
    });
}
fn wahl(ui: &mut Ui, name: &str, x: &mut Option<bool>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.selectable_value(x, Some(true), "Ja");
        ui.selectable_value(x, Some(false), "Nein");
        ui.selectable_value(x, None, "Offen");
    });
}
fn edit(ui: &mut Ui, v: &mut Eingabe) {
    text(
        ui,
        "Vertikalbedarf und Spektrum · Quelle, Ausgabe, Abschnitt und Gefährdung",
        &mut v.quelle,
    );
    zahl(ui, "qd für Z-Anregung", &mut v.qdz);
    let z = &mut v.z;
    let mut tab = !z.tabelle.is_empty();
    if ui
        .checkbox(&mut tab, "Fertige Sd,Z-Ordinaten in m/s²")
        .changed()
    {
        if tab {
            z.tabelle = vec![[0.; 2]; 2]
        } else {
            z.tabelle.clear()
        }
    }
    if tab {
        let mut i = 0;
        z.tabelle.retain_mut(|a| {
            i += 1;
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("T s");
                    ui.add(DragValue::new(&mut a[0]).speed(0.001));
                    ui.label("Sd,Z");
                    ui.add(DragValue::new(&mut a[1]).speed(0.01));
                    !ui.button("Entfernen").clicked()
                })
                .inner
            })
            .inner
        });
        if ui.button("+ Ordinate").clicked() {
            z.tabelle.push([0.; 2])
        }
    } else {
        z.boden = 1.;
        ui.label("Bemessungsspektrum · S = 1 · Plateau = av,R × γI × C / qZ");
        for (n, x) in [
            ("av,R m/s²", &mut z.agr),
            ("γI", &mut z.gamma),
            ("C für Bemessungsspektrum", &mut v.plateau),
            ("qZ", &mut z.q),
            ("TB,Z s", &mut z.tb),
            ("TC,Z s", &mut z.tc),
            ("TD,Z s", &mut z.td),
            ("βZ", &mut z.beta),
        ] {
            zahl(ui, n, x)
        }
    }
    text(
        ui,
        "Richtungsüberlagerung und Torsion · Beleg",
        &mut v.richtung,
    );
    let mut prozent = v.anteil.is_some();
    if ui
        .checkbox(
            &mut prozent,
            "Leitrichtung plus Anteile der beiden anderen statt SRSS",
        )
        .changed()
    {
        v.anteil = prozent.then_some(0.)
    }
    if let Some(a) = &mut v.anteil {
        zahl(ui, "Nebenanteil dezimal", a)
    }
    text(
        ui,
        "P-Δ, Geschossbezug und Driftgrenze · Beleg",
        &mut v.stabilitaet,
    );
    wahl(
        ui,
        "Vereinfachte Vergrößerung bei 0,10 < θ ≤ 0,20 zugelassen?",
        &mut v.vergroessern,
    );
    ui.collapsing("Regelmäßigkeit", |ui| {
        text(
            ui,
            "Steifigkeit, Massenverteilung, Rücksprünge und Hauptachsen",
            &mut v.regel,
        );
        wahl(ui, "Steife Deckenscheiben?", &mut v.scheibe);
        wahl(ui, "Annähernd symmetrisch?", &mut v.symmetrie);
        wahl(ui, "Kompakter Grundriss?", &mut v.kompakt);
        wahl(
            ui,
            "Stetige Aussteifung und regelmäßiger Aufriss?",
            &mut v.stetig,
        );
    });
    ui.collapsing("Verhaltensbeiwert und Duktilität", |ui| {
        text(
            ui,
            "Tragwerk, q-Grenze und Kapazitätsbelege je Richtung",
            &mut v.duktil,
        );
        ComboBox::from_label("Klasse · DCM/DCH für Stahlbeton")
            .selected_text(&v.klasse)
            .show_ui(ui, |ui| {
                for k in ["DCL", "DCM", "DCH", "Andere"] {
                    ui.selectable_value(&mut v.klasse, k.into(), k);
                }
            });
        zahl(ui, "qH des Spektrums", &mut v.qh);
        zahl(ui, "Zulässiges q nach allen Abminderungen", &mut v.qmax);
        zahl(ui, "TC horizontal s", &mut v.tc);
        if v.beton() {
            for (i, d) in ["X", "Y"].iter().enumerate() {
                ui.push_id(i, |ui| {
                    zahl(ui, &format!("q₀ {d}"), &mut v.q0[i]);
                    let mut aktiv = v.kapazitaet[i].is_some();
                    if ui.checkbox(&mut aktiv, format!("μϕ {d} belegt")).changed() {
                        v.kapazitaet[i] = aktiv.then_some(0.)
                    }
                    if let Some(x) = &mut v.kapazitaet[i] {
                        zahl(ui, "Vorhanden", x)
                    }
                });
            }
        }
    });
}
fn diagramm(ui: &mut Ui, x: &Value) {
    let Some(m) = x["modes"].as_array() else {
        return;
    };
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 94.), Sense::hover());
    let p = ui.painter_at(r);
    let w = r.width() / (m.len().max(1) * 4) as f32;
    for (i, a) in m.iter().enumerate() {
        for (j, f) in [
            Color32::LIGHT_BLUE,
            Color32::from_rgb(206, 134, 40),
            Color32::from_rgb(48, 175, 126),
        ]
        .into_iter()
        .enumerate()
        {
            let h = a["fraction"][j].as_f64().unwrap_or_default() as f32 * 90.;
            let x = r.left() + (i * 4 + j) as f32 * w;
            p.rect_filled(
                Rect::from_min_size(pos2(x, r.bottom() - h), vec2(w, h)),
                0.,
                f,
            );
        }
    }
    ui.label("Massenanteil je Form bis 100 % · X blau · Y orange · Z grün");
}
impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
        basis: Option<&Basis>,
    ) {
        ui.heading("Räumliche Erdbebenwirkung · XYZ");
        let Some(b) = basis.filter(|b| b.erforderlich == Some(true) && b.vertikal == Some(true))
        else {
            if let Some((_, stop, _)) = self.lauf.take() {
                stop.store(true, Ordering::Relaxed)
            }
            ui.label("Erdbeben und Vertikalanteil in den EC8-Grundlagen aktivieren.");
            return;
        };
        ui.label(format!(
            "{} · {} · {} · {} Ebenen",
            b.land,
            b.region,
            b.ausgabe,
            b.ebenen.len()
        ));
        if s.norm.as_ref().is_some_and(|n| n.probe) {
            ui.strong("Synthetische Prüfannahmen");
        }
        ui.push_id("ec8xyz", |ui| {
            if v.is_none() && ui.button("Z-Spektrum ergänzen").clicked() {
                *v = Some(Default::default())
            }
            let Some(v) = v else { return };
            edit(ui, v);
            let key = schluessel(v, b, run);
            if self.erg.as_ref().is_some_and(|(k, _)| k != &key) {
                self.erg = None
            }
            if let Some((k, stop, rx)) = &self.lauf {
                if k != &key || fem.is_none() || ui.button("Räumliche Rechnung abbrechen").clicked()
                {
                    stop.store(true, Ordering::Relaxed);
                    self.lauf = None;
                } else {
                    match rx.try_recv() {
                        Ok(x) => {
                            self.erg = Some((key.clone(), x));
                            self.lauf = None
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            self.lauf = None;
                            ui.label("Rechnung unterbrochen");
                        }
                        _ => {
                            ui.label("Eigenformen und Geschosse werden ausgewertet …");
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_millis(150));
                        }
                    }
                }
            }
            let Some((m, l)) = fem else {
                ui.label("Gesamtlauf bestätigen und rechnen.");
                return;
            };
            if let Err(x) = v.pruefen(b, s, m, run) {
                ui.colored_label(ui.visuals().error_fg_color, x);
                return;
            }
            ui.label(if key == v.stand {
                "Eingabestand bestätigt · keine Freigabe"
            } else {
                "Eingabestand offen"
            });
            if self.lauf.is_none() && ui.button("XYZ-Vorschau rechnen").clicked() {
                let (tx, rx) = mpsc::channel();
                let stop = Arc::new(AtomicBool::new(false));
                self.lauf = Some((key.clone(), stop.clone(), rx));
                self.erg = None;
                let (v, b, s, run, m, l) = (
                    v.clone(),
                    b.clone(),
                    s.clone(),
                    run.to_owned(),
                    m.clone(),
                    Lauf {
                        faelle: l.faelle.clone(),
                        anzahl: l.anzahl,
                    },
                );
                std::thread::spawn(move || {
                    let _ = tx.send(dokument(&v, &b, &s, &run, &m, &l, &stop));
                });
                ui.ctx().request_repaint();
            }
            let Some((_, x)) = &self.erg else { return };
            if let Some(b) = x["block"].as_str() {
                ui.colored_label(ui.visuals().error_fg_color, b);
            }
            if x["coverage"].is_array() {
                ui.label(format!("Abdeckung XYZ {}", x["coverage"]));
                diagramm(ui, x);
            }
            if x["stability"].is_object() {
                ui.label(format!(
                    "θ maximal {:.5} · Faktor {:.4} · Drift {:.5}",
                    x["stability"]["maxSensitivity"].as_f64().unwrap(),
                    x["stability"]["globalFactor"].as_f64().unwrap(),
                    x["stability"]["maxReducedDrift"].as_f64().unwrap()
                ));
                if x["stability"]["exceeded"] == true || x["ductility"]["exceeded"] == true {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "Drift oder Duktilitätsanforderung verletzt",
                    );
                }
                if x["regularity"]["numericAndDeclaredCriteria"] != true
                    || x["ductility"]["capacityOpen"] == true
                {
                    ui.label("Regelmäßigkeit oder Duktilität offen. Zulässiges q prüfen.");
                }
            }
            ui.label("Skalare Minima und Maxima sind keine gleichzeitigen Kräfte.");
            let seiten = [
                ("Moden", "modes"),
                ("Geschosse", "storeys"),
                ("Torsion", "torsion"),
                ("Regelmäßigkeit", "regularity"),
                ("Duktilität", "ductility"),
                ("Basis", "baseReaction"),
                ("Lager", "supportReactions"),
                ("Stäbe", "barEffects"),
                ("Flächen", "faceEffects"),
                ("Verschiebungen", "nodeDisplacementMm"),
            ];
            ui.horizontal_wrapped(|ui| {
                for (i, (n, _)) in seiten.iter().enumerate() {
                    if ui.selectable_value(&mut self.seite, i, *n).changed() {
                        self.index = 0
                    }
                }
            });
            let y = &x[seiten[self.seite].1];
            let data = if let Some(a) = y.as_array().filter(|v| !v.is_empty()) {
                self.index = self.index.min(a.len() - 1);
                ui.add(Slider::new(&mut self.index, 0..=a.len() - 1).text("Index"));
                &a[self.index]
            } else {
                y
            };
            ui.monospace(serde_json::to_string_pretty(data).unwrap());
            if x["block"].is_null()
                && ui
                    .button("Eingabestand bestätigen · keine Freigabe")
                    .clicked()
            {
                v.stand = key
            }
        });
    }
}

impl Sicht {
    pub(crate) fn formen(
        &self,
        v: &Eingabe,
        b: &Basis,
        run: &str,
    ) -> Option<crate::raum::Satz<'_>> {
        let (key, daten) = self.erg.as_ref()?;
        if b.erforderlich != Some(true) || b.vertikal != Some(true) || *key != schluessel(v, b, run)
        {
            return None;
        }
        crate::raum::Satz::modal(
            key,
            daten,
            if self.seite == 0 { self.index } else { 0 },
            true,
        )
    }
}
