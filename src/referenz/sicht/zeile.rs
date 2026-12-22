use super::*;
pub(super) fn frei(q: &Serie) -> String {
    let keys = q
        .punkte
        .iter()
        .map(|p| p.zeichen.as_str())
        .collect::<BTreeSet<_>>();
    (1..)
        .map(|i| format!("R{i:04}"))
        .find(|x| !keys.contains(x.as_str()))
        .unwrap()
}
fn setze(q: &mut Punktwert, o: Ort, s: &System, e: &Ergebnis, id: Option<&str>) {
    let name = id
        .filter(|k| s.teile.iter().any(|t| t.id == *k))
        .unwrap_or("");
    *q = Punktwert {
        zeichen: q.zeichen.clone(),
        fall: q.fall.clone(),
        ort: o,
        komponente: o.groessen()[0].0.into(),
        einheit: o.groessen()[0].1.into(),
        ..Default::default()
    };
    if o.teil() {
        q.name = name.into()
    }
    if o.punkt() {
        q.punkt_m = Some(if o == Ort::Auflager {
            e.m.lager
                .first()
                .map(|&i| e.m.punkte[i])
                .unwrap_or_default()
        } else if let Some(i) = e.m.schalen.iter().position(|v| v.2 == name) {
            if o == Ort::Schalenmitte {
                messstelle::mitte(&e.m, i)
            } else {
                e.m.punkte[e.m.schalen[i].0[0]]
            }
        } else {
            e.m.staebe
                .iter()
                .find(|r| r.4 == name)
                .map(|r| e.m.punkte[r.0])
                .unwrap_or_default()
        });
    }
    if o.stab() {
        q.station_m = Some(0.);
        q.seite = Some(Seite::Rechts)
    }
    if o == Ort::Faser {
        q.faser_yz_m = Some([0.; 2]);
    }
    if o.lokal() {
        q.achsen = messstelle::lokal(q, &e.m, s).ok();
    }
}
pub(super) fn neuer_wert(
    serie: &Serie,
    s: &System,
    e: &Ergebnis,
    fall: usize,
    id: Option<&str>,
) -> Punktwert {
    let mut q = Punktwert {
        zeichen: frei(serie),
        fall: e.m.faelle[fall].clone(),
        ..Default::default()
    };
    setze(&mut q, Ort::Weg, s, e, id);
    q
}
fn punkt(ui: &mut Ui, p: &mut Punkt) {
    ui.horizontal_wrapped(|ui| {
        for (c, x) in ["X", "Y", "Z"].into_iter().zip(p) {
            ui.add(
                egui::DragValue::new(x)
                    .speed(0.005)
                    .prefix(format!("{c} "))
                    .suffix(" m")
                    .max_decimals(12),
            );
        }
    });
}
fn auswahl<'a>(
    ui: &mut Ui,
    key: &str,
    name: &mut String,
    namen: impl IntoIterator<Item = &'a String>,
) {
    egui::ComboBox::from_id_salt(key)
        .width(ui.available_width().clamp(120., 350.))
        .selected_text(if name.is_empty() {
            "Auswählen …"
        } else {
            name.as_str()
        })
        .show_ui(ui, |ui| {
            for t in namen {
                if ui.selectable_label(*name == *t, t.as_str()).clicked() {
                    *name = t.clone()
                }
            }
        });
}
pub(super) fn bearbeiten(
    ui: &mut Ui,
    q: &mut Punktwert,
    s: &System,
    e: &Ergebnis,
    fall: usize,
    id: Option<&str>,
) {
    let m = &e.m;
    ui.horizontal_wrapped(|ui| {
        ui.label("Kennung");
        ui.add(egui::TextEdit::singleline(&mut q.zeichen).desired_width(110.));
        if ui.button("Aktueller Fall").clicked() {
            q.fall = m.faelle[fall].clone()
        }
    });
    auswahl(ui, "fall", &mut q.fall, &m.faelle);
    let mut o = q.ort;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("ort")
            .selected_text(q.ort.titel())
            .show_ui(ui, |ui| {
                for ort in Ort::ALLE {
                    ui.selectable_value(&mut o, ort, ort.titel());
                }
            });
        if o != q.ort {
            setze(q, o, s, e, id)
        }
        egui::ComboBox::from_id_salt("komp")
            .selected_text(format!("{} · {}", q.komponente, q.einheit))
            .show_ui(ui, |ui| {
                for &(name, unit) in o.groessen() {
                    if ui
                        .selectable_label(q.komponente == name, format!("{name} · {unit}"))
                        .clicked()
                        && (q.komponente != name || q.einheit != unit)
                    {
                        q.komponente = name.into();
                        q.einheit = unit.into();
                        q.wert = None;
                        q.ziel = None;
                    }
                }
            });
    });
    if o.teil() {
        if let Some(id) = id {
            if ui.link("Bauteil aus der 3D-Auswahl").clicked() {
                q.name = id.into()
            }
        }
        auswahl(
            ui,
            "teil",
            &mut q.name,
            s.teile
                .iter()
                .filter(|t| {
                    t.rolle == crate::bilanz::Rolle::Tragend
                        && match o {
                            Ort::Stab | Ort::Faser => !t.flaeche,
                            Ort::Schalenmitte => t.flaeche,
                            _ => true,
                        }
                })
                .map(|t| &t.id),
        );
    }
    match o {
        Ort::Linie => auswahl(
            ui,
            "linie",
            &mut q.name,
            e.schnitte.lines.iter().map(|z| &z.line.name),
        ),
        Ort::Schnitt | Ort::Freischnitt => auswahl(
            ui,
            "schnitt",
            &mut q.name,
            e.schnitte.cuts.iter().map(|z| &z.plane.name),
        ),
        Ort::Geschosspaar => auswahl(
            ui,
            "paar",
            &mut q.name,
            e.schnitte.movement_pairs.iter().map(|z| &z.pair.name),
        ),
        Ort::Stab | Ort::Faser => {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::DragValue::new(q.station_m.get_or_insert(0.))
                        .speed(0.01)
                        .prefix("Ab A ")
                        .suffix(" m")
                        .max_decimals(10),
                );
                for (u, n) in [
                    (Seite::Links, "x−"),
                    (Seite::Innen, "im Element"),
                    (Seite::Rechts, "x+"),
                ] {
                    ui.selectable_value(&mut q.seite, Some(u), n);
                }
            });
            ui.small("Schnitt am linken Teil in positiver x-Fläche. Anfang x+, Ende x−. Beide Seiten bei Sprüngen getrennt bewerten.");
            if o == Ort::Faser {
                ui.horizontal_wrapped(|ui| {
                    for (achse, w) in ["y ", "z "]
                        .into_iter()
                        .zip(q.faser_yz_m.get_or_insert([0.; 2]))
                    {
                        ui.add(
                            egui::DragValue::new(w)
                                .prefix(achse)
                                .suffix(" m")
                                .speed(0.001)
                                .max_decimals(9),
                        );
                    }
                });
                ui.small("Ab Stabschwerpunkt in lokalen Achsen. Nur elastischer Anteil aus N/A + My·z/Iy − Mz·y/Iz, Zug positiv. Wölbung, lokale Spannungsspitzen und freie Temperaturdehnung bleiben unberücksichtigt.");
            }
        }
        _ => {}
    }
    if o.punkt() {
        if o == Ort::Lagersumme {
            ui.label("Momentenbezug in Weltkoordinaten");
        }
        let p = q.punkt_m.get_or_insert([0.; 3]);
        punkt(ui, p);
        let mut eintraege = Vec::new();
        if o == Ort::Schalenmitte {
            for (i, t) in m.schalen.iter().enumerate() {
                if t.2 == q.name {
                    eintraege.push((i, messstelle::mitte(m, i)))
                }
            }
        } else if matches!(o, Ort::Weg | Ort::Drehung) {
            let mut ids = BTreeSet::new();
            for (v, _, name) in &m.schalen {
                if *name == q.name {
                    ids.extend(v.iter().copied())
                }
            }
            for (a, b, _, _, name) in &m.staebe {
                if *name == q.name {
                    ids.insert(*a);
                    ids.insert(*b);
                }
            }
            eintraege.extend(ids.into_iter().map(|i| (i, m.punkte[i])));
        } else {
            eintraege.extend(m.lager.iter().map(|&i| (i, m.punkte[i])))
        }
        let mut los = None;
        egui::ComboBox::from_id_salt("knoten")
            .selected_text(match o {
                Ort::Schalenmitte => "Schalenmittelpunkt wählen",
                Ort::Lagersumme => "Lager zur Gruppe hinzufügen",
                _ => "Netzknoten wählen",
            })
            .show_ui(ui, |ui| {
                egui::ScrollArea::vertical().max_height(240.).show_rows(
                    ui,
                    20.,
                    eintraege.len(),
                    |ui, r| {
                        for i in r {
                            let (n, z) = eintraege[i];
                            if ui
                                .selectable_label(
                                    z == *p,
                                    format!(
                                        "{}{} · {z:.6?}",
                                        if o == Ort::Schalenmitte { "E" } else { "K" },
                                        n
                                    ),
                                )
                                .clicked()
                            {
                                los = Some(z)
                            }
                        }
                    },
                );
            });
        if let Some(z) = los {
            if o == Ort::Lagersumme {
                if !q.lager_m.contains(&z) && q.lager_m.len() < 2048 {
                    q.lager_m.push(z)
                }
            } else {
                *p = z
            }
        }
        if o == Ort::Lagersumme {
            let mut entfernen = None;
            for (i, z) in q.lager_m.iter().enumerate() {
                if ui.small_button(format!("{z:.6?} m · entfernen")).clicked() {
                    entfernen = Some(i)
                }
            }
            if let Some(i) = entfernen {
                q.lager_m.remove(i);
            }
        }
    }
    if o.lokal() {
        match messstelle::lokal(q, m, s) {
            Ok(achsen) => {
                ui.small(format!("Lokal x/y/z in XYZ · {achsen:.5?}"));
                if q.achsen != Some(achsen) && ui.button("Achsen nach Prüfung übernehmen").clicked()
                {
                    q.achsen = Some(achsen);
                }
            }
            Err(w) => {
                ui.colored_label(WARNUNG, w);
            }
        }
    }
    ui.horizontal_wrapped(|ui| {
        let mut vorhanden = q.wert.is_some();
        if ui.checkbox(&mut vorhanden, "Bezugswert").changed() {
            q.wert = vorhanden.then_some(0.)
        }
        if let Some(x) = q.wert.as_mut() {
            ui.add(
                egui::DragValue::new(x)
                    .speed(0.01)
                    .max_decimals(12)
                    .suffix(format!(" {}", q.einheit)),
            );
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut vorhanden = q.ziel.is_some();
        if ui.checkbox(&mut vorhanden, "Grenze").changed() {
            q.ziel = vorhanden.then_some(Ziel::default());
        }
        if let Some(g) = q.ziel.as_mut() {
            ui.add(
                egui::DragValue::new(&mut g.absolut)
                    .speed(0.001)
                    .prefix("± ")
                    .suffix(format!(" {}", q.einheit))
                    .max_decimals(12),
            );
            ui.add(
                egui::DragValue::new(&mut g.prozent)
                    .speed(0.1)
                    .prefix("+ ")
                    .suffix(" %")
                    .max_decimals(8),
            );
        }
    });
    textfeld(ui, "Einzelbeleg, Seite oder Messpunkt", &mut q.fundstelle);
}
