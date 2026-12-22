use super::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Sicht {
    vorschau: Option<(String, Value)>,
    sprung: Option<usize>,
}
fn text(ui: &mut Ui, label: &str, x: &mut String) {
    ui.label(label);
    ui.add(TextEdit::singleline(x).desired_width(ui.available_width()));
}
fn zahl(ui: &mut Ui, label: &str, x: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.add(DragValue::new(x).speed(0.01).max_decimals(12));
    });
}
fn optional(ui: &mut Ui, label: &str, x: &mut Option<f64>) {
    let mut aktiv = x.is_some();
    if ui.checkbox(&mut aktiv, label).changed() {
        *x = aktiv.then_some(0.)
    }
    if let Some(v) = x {
        zahl(ui, "Wert", v)
    }
}
fn zeichne(ui: &mut Ui, v: &Eingabe, f: &Fundament) {
    let tiefe = v.schichten.iter().map(|a| a.dicke).sum::<f64>();
    if !pos(tiefe) || v.schichten.iter().any(|a| !pos(a.dicke)) || !pos(f.tiefe) {
        return;
    }
    ui.label(format!(
        "{} · Schichtprofil am Sohlmittelpunkt · Breite schematisch",
        f.id
    ));
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 245.), Sense::hover());
    let p = ui.painter_at(r);
    let c = ui.visuals().text_color();
    let y = |z: f64| r.top() + 12. + 220. * ((z + f.tiefe) / (tiefe + f.tiefe)) as f32;
    let x = r.left() + 8.;
    let mut z = 0.;
    let band = |oben, unten, farbe, text: String| {
        p.rect_filled(
            Rect::from_min_max(pos2(x, y(oben)), pos2(x + 86., y(unten))),
            0.,
            farbe,
        );
        p.text(
            pos2(x + 95., y((oben + unten) / 2.)),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(12.),
            c,
        );
    };
    band(
        -f.tiefe,
        0.,
        Color32::from_gray(110),
        format!("Sohle Z {:.2} m", f.ort[2]),
    );
    for (i, a) in v.schichten.iter().enumerate() {
        band(
            z,
            z + a.dicke,
            if i % 2 == 0 {
                Color32::from_rgb(165, 123, 81)
            } else {
                Color32::from_rgb(190, 166, 118)
            },
            format!("{} · bis −{:.2} m", a.name, z + a.dicke),
        );
        z += a.dicke;
    }
    for w in &v.wasser {
        if let Some(h) = w.pegel.filter(|_| w.upl) {
            let yy = y(f.ort[2] - h);
            p.line_segment(
                [pos2(x, yy), pos2(x + 88., yy)],
                Stroke::new(2_f32, Color32::LIGHT_BLUE),
            );
        }
    }
}
fn ergebnis(ui: &mut Ui, x: &Value) {
    if let Some(b) = x["block"].as_str() {
        ui.colored_label(ui.visuals().error_fg_color, b);
        return;
    }
    for a in x["open"].as_array().into_iter().flatten() {
        ui.label(a.as_str().unwrap_or_default());
    }
    for (i, q) in x["cases"].as_array().into_iter().flatten().enumerate() {
        ui.push_id(i, |ui| {
            ui.strong(q["name"].as_str().unwrap_or_default());
            if let Some(b) = q["block"].as_str() {
                ui.colored_label(ui.visuals().error_fg_color, b);
                return;
            }
            let eta = q["ratio"].as_f64().unwrap_or_default();
            if eta > 1. {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("Grenze überschritten · η = {eta:.4}"),
                );
            } else {
                ui.label(format!("Teilprüfung · η = {eta:.4}"));
            }
            for a in q["footings"].as_array().into_iter().flatten() {
                let id = a["id"].as_str().unwrap_or_default();
                if let Some(mm) = a["settlementMm"].as_f64() {
                    ui.label(format!("{id} · {mm:.3} mm"));
                } else {
                    ui.label(format!("{id} · Rest {} kN", a["marginKN"]));
                }
            }
            for p in q["pairs"].as_array().into_iter().flatten() {
                ui.label(format!(
                    "{} → {} · Δs {:.3} mm · β {:.6}",
                    p["from"],
                    p["to"],
                    p["deltaMm"].as_f64().unwrap_or_default(),
                    p["beta"].as_f64().unwrap_or_default()
                ));
            }
            ui.collapsing("Lasten und Rechenweg", |ui| {
                ui.monospace(serde_json::to_string_pretty(q).unwrap());
            });
        });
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
        g: Option<&Basis>,
    ) {
        ui.heading("Baugrund · Setzungen und Grundwasser");
        ui.label("Lineares Gesamtmodell · zentrische Einzelfundamente · erste Generation · keine Freigabe");
        let Some(g) = g else {
            ui.label("Zuerst Gründung und Lagergruppen anlegen.");
            return;
        };
        ui.label(format!("{} · {} · {}", g.land, g.region, g.ausgabe));
        if s.norm.as_ref().is_some_and(|n| n.probe) {
            ui.strong("Synthetische Prüfannahmen");
        }
        if v.is_none() && ui.button("Baugrund anlegen").clicked() {
            *v = Some(Eingabe::default())
        }
        let Some(v) = v else { return };
        text(
            ui,
            "Gutachten · Verfasser, Datum, Bohrprofil und Seiten",
            &mut v.gutachten,
        );
        text(
            ui,
            "Nationale Regeln · Ausgabe und Abschnitte",
            &mut v.regel,
        );
        text(
            ui,
            "Genehmigte Grundlage · Prüfer, Stichtag, Wasserstände und Faktoren",
            &mut v.freigabe,
        );
        text(
            ui,
            "Modellbegründung · Grenztiefe, Vorbelastung, Nachbarn und Toleranzen",
            &mut v.modell,
        );
        if let Some(f) = g.fundamente.first() {
            zeichne(ui, v, f)
        }
        ui.strong("Schichten ab Sohle bis zur belegten Grenztiefe");
        let mut tausch = None;
        let mut index = 0;
        v.schichten.retain_mut(|a| {
            let i = index;
            index += 1;
            ui.push_id(("boden", i), |ui| {
                if self.sprung == Some(i) {
                    ui.scroll_to_cursor(Some(Align::Center));
                    self.sprung = None;
                }
                text(ui, &format!("Schicht {}", i + 1), &mut a.name);
                text(
                    ui,
                    "Kennwerte · Fundstelle und Spannungsbereich",
                    &mut a.quelle,
                );
                zahl(ui, "Dicke m", &mut a.dicke);
                zahl(ui, "Es Erstbelastung kPa", &mut a.es);
                zahl(ui, "Ew Ent- und Wiederbelastung kPa", &mut a.ew);
                zahl(ui, "γ gesättigt kN/m³", &mut a.satt);
                zahl(ui, "kv m/s", &mut a.k);
                if i > 0 && ui.button("Nach oben").clicked() {
                    tausch = Some(i)
                }
                !ui.button("Schicht entfernen").clicked()
            })
            .inner
        });
        if let Some(i) = tausch.filter(|i| *i < v.schichten.len()) {
            v.schichten.swap(i, i - 1)
        }
        if ui.button("+ Schicht").clicked() {
            v.schichten.push(Default::default())
        }
        ui.separator();
        ui.strong("GZG · gleichzeitige Laststellung aller Fundamente");
        ui.checkbox(&mut v.interaktion, "Nachbarpressungen überlagern");
        for (x, name) in
            v.grenzen
                .iter_mut()
                .zip(["|s| zulässig mm", "|Δs| zulässig mm", "β zulässig m/m"])
        {
            zahl(ui, name, x)
        }
        let mut i = 0;
        v.zustaende.retain_mut(|z| {
            i += 1;
            ui.push_id(("s", i), |ui| {
                text(ui, "Bauzustand", &mut z.name);
                text(ui, "Beleg · Aushub, Wasser, Bezugszeitpunkt", &mut z.quelle);
                ui.checkbox(&mut z.ab_aushub, "Nullmessung nach Aushub statt vor Aushub");
                ComboBox::from_id_salt("fall")
                    .selected_text(if z.fall.is_empty() {
                        "GZG auswählen"
                    } else {
                        &z.fall
                    })
                    .show_ui(ui, |ui| {
                        if let Some((m, _)) = fem {
                            for k in &m.design {
                                if k.kind.starts_with("SLS_") {
                                    ui.selectable_value(
                                        &mut z.fall,
                                        k.case.clone(),
                                        format!("{} · {}", k.kind, k.case),
                                    );
                                }
                            }
                        }
                    });
                !ui.button("Bauzustand entfernen").clicked()
            })
            .inner
        });
        if ui.button("+ Bauzustand").clicked() {
            v.zustaende.push(Default::default())
        }
        ui.separator();
        ui.strong("Wasser · globale Potenzialhöhen in m");
        let mut i = 0;
        let versatz = v.schichten.len();
        v.wasser.retain_mut(|w|{
i+=1;
ui.push_id(("w",i),|ui|{
if self.sprung == Some(versatz + i - 1) {
    ui.scroll_to_cursor(Some(Align::Center));
    self.sprung = None;
}
text(ui,"Wassersituation",&mut w.name);
text(ui,"Beleg · Wasserstände, Kombination und Faktoren",&mut w.quelle);
ui.checkbox(&mut w.upl,"UPL · hydrostatischer Auftrieb");
if w.upl{
ui.label("Ständige Lasten abwärts, günstige Q entfallen. Kein Wasserdruck im FEM-Oberbau.");
optional(ui,"Pegel Z",&mut w.pegel);
for (x,label) in w.g.iter_mut().zip(["γ Auftrieb","γ Oberbau G und Beton","γ Überdeckung"]){zahl(ui,label,x)}
optional(ui,"Rd kN · ohne Widerstand ausdrücklich 0",&mut w.widerstand);
text(ui,"Beleg für Rd",&mut w.beleg);
}
ui.checkbox(&mut w.hyd,"HYD · stationäre vertikale Durchströmung");
if w.hyd{
optional(ui,"Potenzial am Austritt Z",&mut w.oben);optional(ui,"Potenzial unter letzter Schicht Z",&mut w.unten);
zahl(ui,"γ Strömung",&mut w.h[0]);zahl(ui,"γ Gewicht unter Auftrieb",&mut w.h[1]);
}
!ui.button("Wasserfall entfernen").clicked()
}).inner});
        if ui.button("+ Wasserfall").clicked() {
            v.wasser.push(Default::default())
        }
        let Some((m, l)) = fem else {
            ui.label("Bestätigten Gesamtlauf laden.");
            return;
        };
        let k = key(v, g, run);
        if k != v.stand {
            ui.label("Stand offen · nach Änderungen neu rechnen und prüfen.");
        }
        if ui.button("Vorschau berechnen").clicked() {
            let r = rechnen(v, g, s, run, m, l).unwrap_or_else(|e| json!({"block":e}));
            self.vorschau = Some((k.clone(), r))
        }
        if let Some((_, x)) = self.vorschau.as_ref().filter(|(id, _)| id == &k) {
            ergebnis(ui, x);
            if x["blockedCases"] == false
                && ui
                    .button("Eingabestand bestätigen · offene Punkte bleiben")
                    .clicked()
            {
                v.stand = k;
            }
        } else if v.stand == k {
            ui.label("Bestätigter Eingabestand · Vorschau erneut berechnen für Einzelwerte.");
        }
    }
}

impl Sicht {
    pub(crate) fn sprung(&mut self, i: usize) {
        self.sprung = Some(i)
    }
}
