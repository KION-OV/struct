use super::*;
use crate::{
    bauwerkslauf::{Auswertung, Sprung},
    design::RED,
    nachweise::Bereich,
};
use eframe::egui::*;

#[derive(Default)]
pub(crate) struct Sicht {
    liste: Option<(String, Liste)>,
    filter: String,
    nur_offene: bool,
    gruppe: String,
    vorlage: String,
    vorschau: Option<(String, String, usize, String)>,
    meldung: String,
}
pub(crate) enum Ziel {
    Fach(usize, Option<usize>),
    Ort(Sprung),
}
fn titel(f: &[Bereich], i: usize) -> &'static str {
    f.iter().find(|f| f.id == i).map_or("Auswählen", |x| x.name)
}

fn bereiche(t: &Körper) -> &'static [usize] {
    if t.flaeche {
        &[10, 13, 19, 21, 27, 31, 32, 34, 38, 40]
    } else {
        &[
            5, 6, 7, 10, 11, 12, 14, 15, 16, 17, 20, 21, 22, 23, 25, 26, 29, 30, 33, 38,
        ]
    }
}
fn auswahl(
    ui: &mut Ui,
    q: &mut Vorgabe,
    t: &Körper,
    f: &[Bereich],
    basis: &str,
    rechenbar: bool,
) -> Option<Ziel> {
    let mut ziel = None;
    let alt = q.key(&t.id, basis);
    ui.horizontal_wrapped(|ui| {
        ui.label("Hauptnachweis");
        ComboBox::from_id_salt("haupt")
            .selected_text(titel(f, q.fach))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut q.fach, 0, "Offen");
                for &i in wahl(t) {
                    ui.selectable_value(&mut q.fach, i, titel(f, i));
                }
            });
    });
    ui.collapsing("Zusätzlich erforderliche Nachweise", |ui| {
        for &nr in bereiche(t) {
            if nr == q.fach {
                continue;
            }
            let mut an = q.pflicht.contains(&nr);
            if ui.checkbox(&mut an, titel(f, nr)).changed() {
                if an {
                    q.pflicht.insert(nr);
                } else {
                    q.pflicht.remove(&nr);
                }
            }
        }
        let fremd = q
            .pflicht
            .iter()
            .filter(|n| !bereiche(t).contains(n))
            .copied()
            .collect::<Vec<_>>();
        for i in fremd {
            if ui
                .button(format!("Veraltete Vorgabe {i} entfernen"))
                .clicked()
            {
                q.pflicht.remove(&i);
            }
        }
    });
    q.pflicht.remove(&q.fach);
    ui.label("Nachweisumfang am Bauteil");
    ui.add(
        TextEdit::multiline(&mut q.aufgabe)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .hint_text("Bemessungssituationen, Ausschnitte und Zusatzprüfungen"),
    );
    ui.label("Projektbeleg und Verantwortung");
    ui.add(
        TextEdit::singleline(&mut q.quelle)
            .hint_text("Dokument, Stand und Abschnitt")
            .desired_width(f32::INFINITY),
    );
    ui.add(TextEdit::singleline(&mut q.bearbeiter).hint_text("Bearbeitet von"));
    let key = q.key(&t.id, basis);
    if alt != key {
        q.bestaetigt.clear();
    }
    if q.bestaetigt == key && rechenbar && q.voll(t) {
        ui.label("Umfang für diesen Rechenstand bestätigt.");
        if ui.button("Bestätigung zurücknehmen").clicked() {
            q.bestaetigt.clear();
        }
    } else {
        if !q.bestaetigt.is_empty() {
            ui.colored_label(RED, "Fachstand geändert. Umfang erneut prüfen.");
        }
        if ui
            .add_enabled(
                q.voll(t) && rechenbar,
                Button::new("Umfang für diesen Stand bestätigen"),
            )
            .clicked()
        {
            q.bestaetigt = key;
        }
    }
    if let Some(v) = &q.vorlage {
        ui.small(format!(
            "Übernommen aus {} · {} · Eingabestand {}",
            v.von,
            titel(f, v.feld),
            v.stand
        ));
    }
    ui.horizontal_wrapped(|ui| {
        for i in std::iter::once(q.fach)
            .chain(q.pflicht.iter().copied())
            .filter(|n| *n > 0)
        {
            if ui.button(format!("{} öffnen", titel(f, i))).clicked() {
                ziel = Some(Ziel::Fach(i, None));
            }
        }
    });
    ziel
}
fn bearbeitung(
    ui: &mut Ui,
    q: &Teil,
    run: &str,
    e: &Ergebnis,
    gruppe: &mut String,
) -> Option<Ziel> {
    let mut ziel = None;
    ui.strong(format!("{} · {} Elemente", q.status(), q.elements));
    for v in q.conflicts.iter().chain(&q.open).chain(&q.mesh_open) {
        ui.colored_label(RED, v);
    }
    for w in &q.checks {
        ui.push_id((w.page, w.index), |ui| {
            ui.group(|ui| {
                ui.strong(w.title);
                ui.label(&w.label);
                if let Some(f) = &w.case {
                    ui.label(format!("{f} · {}", w.kind.unwrap_or("")));
                    if let Some(d) = e.m.design.iter().find(|d| d.case == *f) {
                        ui.small(d.text());
                    }
                }
                if !w.notes.is_empty() {
                    ui.label(&w.notes);
                }
                if !w.recorded_cases.is_empty() || !w.missing_cases.is_empty() {
                    ui.collapsing(
                        format!(
                            "{} Fälle zugeordnet · {} fehlen",
                            w.recorded_cases.len(),
                            w.missing_cases.len()
                        ),
                        |ui| {
                            ui.label(w.recorded_cases.join(" · "));
                            if !w.missing_cases.is_empty() {
                                ui.colored_label(RED, w.missing_cases.join(" · "));
                            }
                        },
                    );
                }
                if ui.button("Zum Rechenweg").clicked() {
                    ziel = Some(Ziel::Fach(w.page, Some(w.index)));
                }
            });
        });
    }
    if let Some(t) = e.teile.members.get(&q.member_id) {
        if let Some(g) = feld(ui, &t.response, run, gruppe) {
            ziel = Some(Ziel::Ort(g));
        }
    }
    ziel
}
fn feld(ui: &mut Ui, a: &Auswertung, run: &str, gruppe: &mut String) -> Option<Sprung> {
    ui.separator();
    ui.strong("Gleichzeitige Werte und Ort im Gebäude");
    if !a.familien.contains_key(gruppe.as_str()) {
        *gruppe = if a.familien.contains_key("ULS_STR") {
            "ULS_STR".into()
        } else {
            a.familien.keys().next()?.to_string()
        };
    }
    ComboBox::from_id_salt("hülle")
        .selected_text(&*gruppe)
        .show_ui(ui, |ui| {
            for (&k, g) in &a.familien {
                ui.selectable_value(
                    gruppe,
                    k.to_owned(),
                    format!("{k} · {} Fälle", g.faelle.len()),
                );
            }
        });
    let g = a.familien.get(gruppe.as_str())?;
    ui.small("Minima und Maxima separat wählen. Jeder Klick springt zur zugehörigen Kombination und Station.");
    crate::bauwerkslauf::bauteilzeilen(ui, g, run)
}

impl Sicht {
    fn uebertragen(
        &mut self,
        ui: &mut Ui,
        s: &mut Stand,
        id: &str,
        run: &str,
        grund: &str,
        f: &[Bereich],
    ) -> Option<Ziel> {
        let t = s.system.teile.iter().find(|t| t.id == id)?;
        let fach = s.pruefplan.get(id)?.fach;
        if !matches!(fach, 5 | 6 | 7 | 13 | 19 | 33) || !vorlage::primär(s, id).is_empty() {
            return None;
        }
        let quellen = s
            .system
            .teile
            .iter()
            .filter(|u| vorlage::passt(t, u) && vorlage::primär(s, &u.id).contains(&fach))
            .map(|u| u.id.clone())
            .collect::<Vec<_>>();
        if quellen.is_empty() {
            return None;
        }
        if !quellen.contains(&self.vorlage) {
            self.vorlage = quellen[0].clone();
        }
        ui.separator();
        ui.strong("Eingaben eines gleichartigen Bauteils");
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("vorlage")
                .selected_text(&self.vorlage)
                .show_ui(ui, |ui| {
                    for x in quellen {
                        ui.selectable_value(&mut self.vorlage, x.clone(), x);
                    }
                });
            if ui.button("Kopie prüfen").clicked() {
                self.vorschau = Some((self.vorlage.clone(), id.into(), fach, grund.into()));
            }
        });
        let (von, ziel, n, k) = self.vorschau.clone()?;
        if k != grund || von != self.vorlage || ziel != id || n != fach {
            self.vorschau = None;
            return None;
        }
        ui.group(|ui|{
            ui.strong(format!("{} · {von} → {id}",titel(f,fach)));
            ui.label(format!("{} · {} · b {:.0} mm · h {:.0} mm",t.geschoss,t.material,1000.*t.b,1000.*t.h));
            ui.label("Querschnitt und Steifigkeit stimmen überein. Werkstoff- und Detailvorgaben übernehmen. Lagerung, Stabilität, Verankerung und örtliche Randbedingungen am Ziel prüfen. Alle Bestätigungen bleiben offen.");
            if ui.button("Abbrechen").clicked()||ui.input(|i|i.key_pressed(Key::Escape)){self.vorschau=None;}
        });
        if self.vorschau.is_some() && ui.button("Unbestätigte Kopie anlegen").clicked() {
            self.vorschau = None;
            match vorlage::kopie(s, &von, id, fach, run) {
                Err(x) => self.meldung = x,
                Ok(i) => {
                    self.liste = None;
                    return Some(Ziel::Fach(fach, Some(i)));
                }
            }
        }
        None
    }

    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        s: &mut Stand,
        wahl: &mut Option<String>,
        run: &str,
        e: Option<&Ergebnis>,
    ) -> Option<Ziel> {
        ui.heading("Nachweisplan");
        ui.label("Pro tragendem Teil die Aufgabe zuordnen und den Rechenweg im Fachbereich prüfen. Die Bestätigung gilt nur für den gewählten Umfang.");
        let grund = basis(s, run);
        let key = hash(&(&grund, &s.pruefplan));
        if self.liste.as_ref().is_some_and(|(k, _)| *k != key) || e.is_none() {
            self.liste = None;
        }
        if let Some(e) = e {
            if ui
                .button("Nachweise aus dem Gebäudelauf auswerten")
                .clicked()
            {
                self.meldung.clear();
                self.liste = None;
                match teilberichte(s, p, e, run) {
                    Ok(a) => self.liste = Some((key.clone(), aufstellen(s, run, e, &a))),
                    Err(x) => self.meldung = x,
                }
            }
        } else {
            ui.label("Fachaufgaben können vorbereitet werden. Für Ergebnisse das Gesamtmodell bestätigen und rechnen.");
            if ui.button("Netz und Lauf").clicked() {
                return Some(Ziel::Fach(3, None));
            }
        }
        if !self.meldung.is_empty() {
            ui.colored_label(RED, &self.meldung);
        }
        let mut sprung = None;
        let f = crate::nachweise::liste(s);
        let liste = self.liste.as_ref().map(|(_, q)| q);
        if let Some(liste) = liste {
            ui.label(
                liste
                    .counts
                    .iter()
                    .map(|(k, n)| format!("{n} {k}"))
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
            for x in liste.detached.iter().chain(&liste.global_open) {
                ui.colored_label(RED, x);
            }
            if !liste.foundations.is_empty() {
                ui.collapsing("Gründungen und Baugrund", |ui| {
                    for (id, checks) in &liste.foundations {
                        ui.strong(id);
                        for w in checks {
                            if ui.button(format!("{} · {}", w.title, w.label)).clicked() {
                                sprung = Some(Ziel::Fach(w.page, Some(w.index)));
                            }
                            ui.label(&w.notes);
                        }
                    }
                });
            }
        }
        let mut loeschen = None;
        for id in s.pruefplan.keys().filter(|id| {
            !s.system
                .teile
                .iter()
                .any(|t| t.rolle == Rolle::Tragend && t.id == **id)
        }) {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(RED, format!("{id} · Bauteil fehlt"));
                if ui.button("Zuordnung entfernen").clicked() {
                    loeschen = Some(id.clone());
                }
            });
        }
        if let Some(i) = loeschen {
            s.pruefplan.remove(&i);
            self.liste = None;
            return None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .hint_text("Bauteil, Geschoss, Material")
                    .desired_width(188.),
            );
            ui.checkbox(&mut self.nur_offene, "Mit Handlungsbedarf");
        });
        let text = self.filter.trim().to_lowercase();
        let ergebnisse = liste
            .into_iter()
            .flat_map(|l| &l.members)
            .map(|t| (t.member_id.as_str(), t))
            .collect::<BTreeMap<_, _>>();
        let zeilen = s
            .system
            .teile
            .iter()
            .filter(|t| t.rolle == Rolle::Tragend)
            .filter_map(|t| {
                let st = ergebnisse.get(t.id.as_str()).map_or_else(
                    || {
                        if s.pruefplan.contains_key(&t.id) {
                            "Zugeordnet"
                        } else {
                            "Offen"
                        }
                    },
                    |x| x.status(),
                );
                if self.nur_offene && st == "Rechenwerte" {
                    return None;
                }
                let label = format!("{} · {} · {} · {st}", t.id, t.geschoss, t.material);
                text.split_whitespace()
                    .all(|q| label.to_lowercase().contains(q))
                    .then_some((t, label))
            })
            .collect::<Vec<_>>();
        ui.small(format!("{} Bauteile im Filter", zeilen.len()));
        ScrollArea::vertical()
            .id_salt("pruefplan_liste")
            .max_height(172.)
            .show(ui, |ui| {
                for (t, label) in &zeilen {
                    if ui
                        .selectable_label(wahl.as_ref() == Some(&t.id), label)
                        .clicked()
                    {
                        *wahl = Some(t.id.clone());
                    }
                }
            });
        let Some((t, _)) = zeilen.iter().find(|(t, _)| wahl.as_ref() == Some(&t.id)) else {
            return sprung;
        };
        let id = t.id.clone();
        ui.separator();
        ui.strong(format!("{} · {}", t.id, t.material));
        let mut entfernen = false;
        if let Some(q) = s.pruefplan.get_mut(&id) {
            ui.collapsing("Aufgabe und Nachweisumfang", |ui| {
                if let Some(z) = auswahl(ui, q, t, &f, &grund, e.is_some()) {
                    sprung = Some(z);
                }
                if ui.button("Aufgabe entfernen").clicked() {
                    entfernen = true;
                }
            });
        } else {
            let vorhanden = vorlage::primär(s, &id);
            let vorgeschlagen = if vorhanden.len() == 1 {
                vorhanden.first().copied().filter(|i| wahl_fuer(t, *i))
            } else if t.kaltprofil.is_some() {
                Some(30)
            } else if t.stahlprofil.is_some() && vorhanden.is_empty() {
                Some(6)
            } else {
                None
            };
            if let Some(n) = vorgeschlagen {
                ui.label(format!("Passend zu den Eingaben · {}", titel(&f, n)));
            }
            if ui.button("Nachweisumfang anlegen").clicked() {
                s.pruefplan.insert(
                    id.clone(),
                    Vorgabe {
                        fach: vorgeschlagen.unwrap_or(0),
                        ..Default::default()
                    },
                );
            }
        }
        if entfernen {
            s.pruefplan.remove(&id);
        }
        if hash(&(&grund, &s.pruefplan)) != key {
            self.liste = None;
            return sprung;
        }
        if let (Some(q), Some(e)) = (ergebnisse.get(id.as_str()), e) {
            if let Some(z) = bearbeitung(ui, q, run, e, &mut self.gruppe) {
                sprung = Some(z);
            }
        } else if let Some(e) = e {
            if let Some(t) = e.teile.members.get(&id) {
                if let Some(z) = feld(ui, &t.response, run, &mut self.gruppe) {
                    sprung = Some(Ziel::Ort(z));
                }
            }
        }
        if let Some(z) = self.uebertragen(ui, s, &id, run, &grund, &f) {
            sprung = Some(z);
        }
        sprung
    }
}
fn wahl_fuer(t: &Körper, n: usize) -> bool {
    wahl(t).contains(&n)
}
