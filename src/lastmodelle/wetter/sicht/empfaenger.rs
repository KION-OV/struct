use super::*;

/// Eine Stützebene der Gesamtgeometrie liefert eine eindeutige mögliche
/// Außenseite. Innenhöfe und Staffelungen sind damit nicht klassifizierbar.
pub(in crate::lastmodelle::wetter) fn huelle(
    s: &System,
    p: &Plan,
) -> R<BTreeMap<String, Empfaenger>> {
    let teile = s
        .teile
        .iter()
        .filter(|t| t.rolle == Rolle::Tragend)
        .collect::<Vec<_>>();
    let punkte = teile.iter().flat_map(|t| t.eckpunkte()).collect::<Vec<_>>();
    if teile.len().saturating_mul(punkte.len()) > 16_000_000 {
        return Err("Großes Modell · Empfänger zur Begrenzung des Aufwands einzeln aus der 3D-Auswahl hinzufügen.".into());
    }
    let mut neu = BTreeMap::new();
    for t in teile {
        if !t.flaeche || t.gesperrt || t.bogen.is_some() || s.profile.contains_key(&t.id) {
            continue;
        }
        let Ok(g) = Geometrie::neu(t) else { continue };
        let Some(x) = t.eckpunkte().into_iter().next() else {
            continue;
        };
        let mut innen = false;
        let mut außen = false;
        for &a in &punkte {
            let d = dot(minus(a, x), g.normale);
            innen |= d < -1e-6;
            außen |= d > 1e-6;
            if innen && außen {
                break;
            }
        }
        let art = p
            .index(&t.id)
            .map(|j| p.teile[j].art.as_str())
            .unwrap_or_default();
        let n = if innen != außen {
            if außen {
                g.normale.map(|x| -x)
            } else {
                g.normale
            }
        } else if art == "Dach" && g.normale[2].abs() > 1e-6 {
            if g.normale[2] < 0. {
                g.normale.map(|x| -x)
            } else {
                g.normale
            }
        } else {
            continue;
        };
        if n[2] < -1e-6 || art == "Gründung" {
            continue;
        }
        neu.insert(
            t.id.clone(),
            Empfaenger {
                wind: true,
                schnee: n[2] > 1e-6,
                aussen: Some(n),
                oeffnungen: vec![Loch::Offen; ringe(t)?.len() - 1],
                geometrie: stand(t),
                ..Default::default()
            },
        );
    }
    Ok(neu)
}
impl Sicht {
    pub(super) fn huelle(
        &mut self,
        ui: &mut Ui,
        s: &System,
        p: &Plan,
        wahl: &mut Option<String>,
        b: &mut Buch,
    ) {
        ui.small("Vorschlag für äußere Stützebenen und PLAN-Dächer. Höfe, Staffelungen, Gelände, Anbauten und nichttragende Fassaden gesondert prüfen. Nur die nachstehende Liste wird belastet.");
        if ui
            .button("Mögliche Außenflächen und Dächer ergänzen")
            .clicked()
        {
            match huelle(s, p) {
                Ok(liste) => {
                    let alt = b.empfaenger.len();
                    for (id, r) in liste {
                        b.empfaenger.entry(id).or_insert(r);
                    }
                    self.meldung=format!("{} zusätzliche Vorschläge. Außenrichtung, freie Fassadenhöhe, Öffnungen und Tragwirkung kontrollieren.",b.empfaenger.len()-alt);
                }
                Err(x) => self.fehler = x,
            }
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(id) = wahl.as_ref() {
                if ui.link(format!("Aus 3D · {id}")).clicked() {
                    self.empfaenger = id.clone();
                }
            }
            egui::ComboBox::from_id_salt("Tragwerk")
                .selected_text(if self.empfaenger.is_empty() {
                    "Bauteil auswählen"
                } else {
                    &self.empfaenger
                })
                .width(ui.available_width().min(280.))
                .show_ui(ui, |ui| {
                    for t in &s.teile {
                        if t.rolle != Rolle::Tragend
                            || t.gesperrt
                            || t.bogen.is_some()
                            || s.profile.contains_key(&t.id)
                        {
                            continue;
                        }
                        if ui
                            .selectable_value(
                                &mut self.empfaenger,
                                t.id.clone(),
                                format!(
                                    "{} · {} · {}",
                                    t.geschoss,
                                    if t.flaeche { "Fläche" } else { "Stab" },
                                    t.id
                                ),
                            )
                            .clicked()
                        {
                            *wahl = Some(t.id.clone());
                        }
                    }
                });
            if let Some(t) = s.teile.iter().find(|t| {
                t.id == self.empfaenger
                    && t.rolle == Rolle::Tragend
                    && !t.gesperrt
                    && t.bogen.is_none()
                    && !s.profile.contains_key(&t.id)
            }) {
                if !b.empfaenger.contains_key(&t.id)
                    && ui.button("Als Empfänger aufnehmen").clicked()
                {
                    let n = if t.flaeche {
                        ringe(t).map_or(0, |q| q.len() - 1)
                    } else {
                        0
                    };
                    b.empfaenger.insert(
                        t.id.clone(),
                        Empfaenger {
                            geometrie: stand(t),
                            oeffnungen: vec![Loch::Offen; n],
                            ..Default::default()
                        },
                    );
                }
            }
        });
        if b.empfaenger.is_empty() {
            return;
        }
        ui.label("Am gemeinsamen Lastbild beteiligt");
        let titel = |id: &str| {
            s.teile.iter().find(|t| t.id == id).map_or_else(
                || format!("Fehlt · {id}"),
                |t| format!("{} · {id}", t.geschoss),
            )
        };
        egui::ScrollArea::vertical()
            .id_salt("Hüllteile")
            .max_height(155.)
            .show(ui, |ui| {
                for (id, r) in &b.empfaenger {
                    let status = match (r.wind, r.schnee) {
                        (true, true) => "Wind + Schnee",
                        (true, _) => "Wind",
                        (_, true) => "Schnee",
                        _ => "offen",
                    };
                    if ui
                        .selectable_value(
                            &mut self.empfaenger,
                            id.clone(),
                            format!("{status} · {}", titel(id)),
                        )
                        .clicked()
                    {
                        *wahl = Some(id.clone());
                    }
                }
            });
        let Some(r) = b.empfaenger.get_mut(&self.empfaenger) else {
            return;
        };
        let id = self.empfaenger.clone();
        ui.separator();
        ui.strong(titel(&id));
        if ui
            .button("Empfänger und seine Feldkorrekturen aus den Wetterbildern lösen")
            .clicked()
        {
            b.empfaenger.remove(&id);
            for z in &mut b.bilder {
                z.felder.remove(&id);
            }
            return;
        }
        let Some(t) = s.teile.iter().find(|t| t.id == id) else {
            ui.colored_label(WARNUNG, "Bauteil fehlt in diesem Stand.");
            return;
        };
        let g = match Geometrie::neu(t) {
            Ok(g) => g,
            Err(e) => {
                ui.colored_label(WARNUNG, e);
                return;
            }
        };
        let rand = if t.flaeche {
            ringe(t).unwrap_or_default()
        } else {
            vec![]
        };
        if r.geometrie != stand(t) {
            ui.colored_label(WARNUNG,"Geometrie geändert. Öffnungsreihenfolge und Außenrichtung erneut festlegen. Feldkorrekturen an der neuen Geometrie prüfen.");
            if ui
                .button("Geometrie neu zuordnen und Öffnungen zurücksetzen")
                .clicked()
            {
                r.geometrie = stand(t);
                r.aussen = None;
                r.begruendung.clear();
                r.oeffnungen = vec![Loch::Offen; rand.len().saturating_sub(1)];
                for bild in &mut b.bilder {
                    if let Some(k) = bild.felder.get_mut(&id) {
                        k.grund.clear();
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut r.wind, "Wind");
            ui.checkbox(&mut r.schnee, "Schnee");
            ui.label(format!(
                "{:.3} {}",
                g.laenge,
                if t.flaeche { "m² netto" } else { "m Achse" }
            ));
        });
        if r.wind {
            ui.label("Außennormale in globalen Achsen");
            if t.flaeche {
                ui.horizontal_wrapped(|ui| {
                    for f in [1., -1.] {
                        let n = g.normale.map(|x| f * x);
                        ui.selectable_value(&mut r.aussen, Some(n), format!("{n:.4?}"));
                    }
                });
            } else {
                super::super::super::vektor(ui, r.aussen.get_or_insert([0.; 3]));
                zahl(ui, "Einzugsbreite am Stab für Wind [m]", &mut r.band_w);
            }
        }
        if r.schnee && !t.flaeche {
            zahl(
                ui,
                "Einzugsbreite im Grundriss für Schnee [m]",
                &mut r.band_s,
            );
            zahl(ui, "Dachneigung [°]", &mut r.neigung);
        }
        if !r.oeffnungen.is_empty() {
            ui.small("Für eine geschlossene Füllung trägt eine einfache einachsig gespannte Platte auf dem ausgewählten Kantenpaar. Alle Wetterstellungen wirken auf diese Fläche. Offene Aussparungen bleiben lastfrei.");
            for (i, (o, u)) in r.oeffnungen.iter_mut().zip(rand.iter().skip(1)).enumerate() {
                ui.push_id(i, |ui| {
                    ui.label(format!("Öffnung {} · {} Ecken", i + 1, u.len()));
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(o, Loch::Offen, "Ungeklärt");
                        ui.selectable_value(o, Loch::Frei, "Lastfrei");
                        if u.len() == 4 {
                            ui.selectable_value(o, Loch::Rand13, "Kanten 1 und 3");
                            ui.selectable_value(o, Loch::Rand24, "Kanten 2 und 4");
                        }
                    });
                    if u.len() == 4 {
                        skizze(ui, &g, u, *o)
                    }
                    for (j, p) in u.iter().enumerate() {
                        ui.small(format!("Kante {} · ab {p:.4?} m", j + 1));
                    }
                });
            }
        }
        feld(
            ui,
            "Lastabgrenzung, Öffnungen und konstruktive Lasteinleitung",
            &mut r.begruendung,
        );
    }
}
fn skizze(ui: &mut Ui, g: &Geometrie, p: &[Punkt], wahl: Loch) {
    let v = p.iter().map(|&x| g.xy(x)).collect::<Vec<_>>();
    let e = egui::vec2(ui.available_width().clamp(90., 260.), 116.);
    let (a, paint) = ui.allocate_painter(e, egui::Sense::hover());
    let min: [f64; 2] =
        std::array::from_fn(|j| v.iter().map(|x| x[j]).fold(f64::INFINITY, f64::min));
    let max: [f64; 2] =
        std::array::from_fn(|j| v.iter().map(|x| x[j]).fold(f64::NEG_INFINITY, f64::max));
    let k = (((e.x - 42.) as f64 / (max[0] - min[0]).max(1e-6))
        .min((e.y - 32.) as f64 / (max[1] - min[1]).max(1e-6))) as f32;
    let ort = |q: [f64; 2]| {
        a.rect.center()
            + egui::vec2(
                (q[0] - (min[0] + max[0]) / 2.) as f32,
                ((min[1] + max[1]) / 2. - q[1]) as f32,
            ) * k
    };
    for j in 0..4 {
        let aktiv = if j % 2 == 0 {
            wahl == Loch::Rand13
        } else {
            wahl == Loch::Rand24
        };
        let (x, y) = (ort(v[j]), ort(v[(j + 1) % 4]));
        let m = x + (y - x) * 0.5;
        let farbe = if aktiv {
            TEAL
        } else {
            ui.visuals().text_color()
        };
        paint.line_segment(
            [x, y],
            egui::Stroke::new(if aktiv { 4.0_f32 } else { 1.0_f32 }, farbe),
        );
        paint.text(
            m + (m - a.rect.center()).normalized() * 10.,
            egui::Align2::CENTER_CENTER,
            (j + 1).to_string(),
            egui::FontId::proportional(12.),
            farbe,
        );
    }
}
