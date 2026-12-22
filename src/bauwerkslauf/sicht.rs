use super::*;
use crate::{design::WARNUNG, raum::Modus};
use eframe::egui::{self, Ui};

#[derive(Default)]
pub(crate) struct Sicht {
    liste: bauteile::Liste,
    cache: Option<(String, Option<String>, R<Auswertung>)>,
    teil: bool,
    gruppe: String,
    suche: String,
    pub(crate) sprung: Option<Sprung>,
    fund: Option<Sprung>,
}

#[derive(Clone)]
pub(crate) struct Sprung {
    pub key: String,
    pub wert: Spitze,
    pub modus: Modus,
    pub j: usize,
    pub bez: String,
    pub info: String,
    pub text: String,
}

pub(super) fn knopf(ui: &mut Ui, sp: &Spitze, bez: &str, typ: &str, titel: &str) -> bool {
    let ort = &sp.ort;
    let zahl = if sp.wert.abs() < 0.0005 { 0. } else { sp.wert };
    let text = format!("{zahl:.3}");
    ui.button(text)
        .on_hover_text(format!(
            "{titel} · {bez} · {typ}\n{} · {}\n{}\n{}\nIm Gesamtmodell anzeigen",
            ort.name,
            ort.bauteil,
            ort.stelle(),
            ort.vektor()
        ))
        .clicked()
}
fn zeilen(
    ui: &mut Ui,
    block: &str,
    werte: &Zeilen,
    namen: &[&str],
    modus: impl Fn(usize) -> Modus,
    key: &str,
    fund: &mut Option<Sprung>,
) {
    if werte.is_empty() {
        return;
    }
    ui.add_space(6.);
    ui.strong(block);
    egui::Grid::new(("bauwerkslauf", block))
        .spacing([6., 4.])
        .striped(true)
        .min_col_width(46.)
        .show(ui, |ui| {
            ui.small("Größe");
            ui.small("Minimum");
            ui.small("Maximum");
            ui.end_row();
            for (j, &name) in namen.iter().enumerate() {
                let Some(p) = werte.get(name) else { continue };
                let art = modus(j);
                let einheit = if matches!(art, Modus::Reaktion) {
                    if j < 3 {
                        "kN"
                    } else {
                        "kNm"
                    }
                } else {
                    art.text().split(" · ").nth(1).unwrap_or("")
                };
                let bez = format!("{name} · {einheit}");
                ui.label(&bez);
                for (typ, v) in [("min", &p.min), ("max", &p.max)] {
                    if knopf(ui, v, &bez, typ, block) {
                        let ort = &v.ort;
                        let rel = ort.seite == "Sehne A–B";
                        *fund = Some(Sprung {
                            key: key.into(),
                            wert: v.clone(),
                            modus: art,
                            j,
                            bez: format!("{block} · {typ} {bez}"),
                            info: format!(
                                "{}{}",
                                ort.vektor(),
                                if rel {
                                    " · 3D zeigt die absolute Verformung."
                                } else {
                                    ""
                                }
                            ),
                            text: format!("{} · {}", ort.bauteil, ort.stelle()),
                        });
                    }
                }
                ui.end_row();
            }
        });
}
pub(crate) fn bauteilzeilen(ui: &mut Ui, g: &Gruppe, key: &str) -> Option<Sprung> {
    let mut z = None;
    zeilen(
        ui,
        "Stäbe · lokal",
        &g.stab,
        &STAB,
        Modus::Stab,
        key,
        &mut z,
    );
    zeilen(
        ui,
        "Schalen · lokale Elementmitten",
        &g.schale,
        &SCHALEN,
        Modus::Schale,
        key,
        &mut z,
    );
    zeilen(
        ui,
        "Schalen · örtliche Randwerte",
        &g.schalenrand,
        &SCHALEN,
        Modus::Schale,
        key,
        &mut z,
    );
    zeilen(
        ui,
        "Verschiebung · global",
        &g.verschiebung,
        &UX,
        Modus::U,
        key,
        &mut z,
    );
    zeilen(
        ui,
        "Abweichung zur Stabsehne",
        &g.sehne,
        &UX,
        Modus::U,
        key,
        &mut z,
    );
    zeilen(
        ui,
        "Auflager am Bauteil",
        &g.auflager,
        &REAKTION,
        |_| Modus::Reaktion,
        key,
        &mut z,
    );
    z
}
impl Sicht {
    pub(crate) fn fallwahl(&mut self, ui: &mut Ui, m: &Netz, fall: &mut usize) {
        if m.faelle.len() <= 8 {
            ui.horizontal_wrapped(|ui| {
                for (i, name) in m.faelle.iter().enumerate() {
                    ui.selectable_value(fall, i, name);
                }
            });
        } else {
            egui::ComboBox::from_id_salt("gebaeude_fall")
                .selected_text(format!("{} · {}", m.familie(*fall), m.faelle[*fall]))
                .width((ui.available_width() - 8.).max(40.))
                .show_ui(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.suche)
                            .hint_text("Fall oder Faktoren suchen"),
                    );
                    let suche = self.suche.trim().to_lowercase();
                    for (i, name) in m.faelle.iter().enumerate() {
                        let text = m
                            .design
                            .iter()
                            .find(|f| f.case == *name)
                            .map_or_else(|| name.clone(), |f| f.text());
                        if suche.is_empty()
                            || format!("{} {name} {text}", m.familie(i))
                                .to_lowercase()
                                .contains(&suche)
                        {
                            if ui
                                .selectable_value(fall, i, format!("{} · {name}", m.familie(i)))
                                .on_hover_text(text)
                                .clicked()
                            {
                                self.suche.clear();
                            }
                        }
                    }
                });
        }
    }
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        e: &crate::arbeit::Ergebnis,
        key: &str,
        fall: &mut usize,
        wahl: &mut Option<String>,
    ) {
        let (m, l) = (&e.m, &e.l);
        egui::CollapsingHeader::new("Schnittgrößen und Verformungen")
            .default_open(true)
            .show(ui, |ui| {
                if wahl.is_none() {
                    self.teil = false;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.teil, false, "Gebäude");
                    if let Some(id) = wahl.as_deref() {
                        ui.selectable_value(&mut self.teil, true, "Auswahl")
                            .on_hover_text(id);
                    }
                });
                let id = if self.teil { wahl.as_deref() } else { None };
                if self
                    .cache
                    .as_ref()
                    .is_none_or(|(k, q, _)| k != key || q.as_deref() != id)
                {
                    self.fund = None;
                    self.cache = Some((key.into(), id.map(str::to_owned), auswerten(s, m, l, id)));
                }
                let a = match &self.cache.as_ref().unwrap().2 {
                    Ok(a) => a,
                    Err(e) => {
                        ui.colored_label(WARNUNG, e);
                        return;
                    }
                };
                if !a.familien.contains_key(self.gruppe.as_str()) {
                    self.gruppe = if a.familien.contains_key("ULS_STR") {
                        "ULS_STR"
                    } else {
                        familie(m, s, *fall)
                    }
                    .into();
                }
                let vorher = self.gruppe.clone();
                egui::ComboBox::from_id_salt("familie-uebersicht")
                    .selected_text(titel(&self.gruppe))
                    .width((ui.available_width() - 8.).max(40.))
                    .show_ui(ui, |ui| {
                        for (&name, g) in &a.familien {
                            ui.selectable_value(
                                &mut self.gruppe,
                                name.into(),
                                format!("{} ({})", titel(name), g.faelle.len()),
                            );
                        }
                    });
                if vorher != self.gruppe {
                    self.fund = None
                }
                let Some(g) = a.familien.get(self.gruppe.as_str()) else {
                    return;
                };
                ui.small(format!(
                    "{} Fälle · Wert anklicken für Ort, Fall und gleichzeitige Komponenten.",
                    g.faelle.len()
                ));
                if matches!(self.gruppe.as_str(), "BASIS" | "FREI") {
                    ui.colored_label(WARNUNG, "Keine Einstufung als GZT oder GZG.");
                }
                if !a.offen.is_empty() {
                    ui.collapsing(
                        format!("{} Hinweise zum Rechenbereich", a.offen.len()),
                        |ui| {
                            for x in &a.offen {
                                ui.label(x);
                            }
                        },
                    );
                }
                if let Some(f) = &self.fund {
                    ui.group(|ui| {
                        ui.strong(format!("{} · {:.4}", f.bez, f.wert.wert));
                        ui.label(format!("{} · {}", f.wert.ort.name, f.text));
                        ui.label(&f.info);
                        if let Some(v) = m.design.iter().find(|v| v.case == f.wert.ort.name) {
                            ui.small(v.text());
                        }
                        if ui.small_button("Erneut in 3D zeigen").clicked() {
                            self.sprung = Some(f.clone());
                        }
                    });
                }
                let mut fund = self.liste.zeigen(ui,e,&self.gruppe);
                let weg = |ui: &mut Ui, z: &mut Option<Sprung>| {
                    zeilen(
                        ui,
                        "Verschiebung · global",
                        &g.verschiebung,
                        &UX,
                        Modus::U,
                        key,
                        z,
                    );
                    zeilen(
                        ui,
                        "Abweichung zur Stabsehne",
                        &g.sehne,
                        &UX,
                        Modus::U,
                        key,
                        z,
                    );
                };
                let gzg = self.gruppe.starts_with("SLS_");
                if gzg {
                    weg(ui, &mut fund);
                }
                zeilen(
                    ui,
                    "Stäbe · lokal",
                    &g.stab,
                    &STAB,
                    Modus::Stab,
                    key,
                    &mut fund,
                );
                zeilen(
                    ui,
                    "Schalen · lokale Elementmitten",
                    &g.schale,
                    &SCHALEN,
                    Modus::Schale,
                    key,
                    &mut fund,
                );
                zeilen(ui,"Querkraft · nur Dreiecksecken",&g.schalenrand,&["Qx","Qy","|Q|"],|j|Modus::Schale([6,7,9][j]),key,&mut fund);
                if g.schalenrand.contains_key(SCHALEN[3]){
                    zeilen(ui,"Momente · Kantenmitten",&g.schalenrand,&[SCHALEN[3],SCHALEN[4],SCHALEN[5],SCHALEN[8]],|j|Modus::Schale([3,4,5,8][j]),key,&mut fund);
                    ui.small("Quadratisches Feld. Positive und negative Komponentenextrema an den Kantenmitten. Minimum des Hauptmomentenbetrags nur unter den Messpunkten.");
                }
                if !g.schalenrand.is_empty(){ui.small("Einseitige Elementwerte ohne Glättung. Maximum des Betrags über das ganze Dreieck, Minimum nur an Ecken. Lokale Spitzen im Netzvergleich und am Schnitt prüfen.");}
                if !gzg {
                    weg(ui, &mut fund);
                }
                zeilen(
                    ui,
                    "Auflager · global",
                    &g.auflager,
                    &REAKTION,
                    |_| Modus::Reaktion,
                    key,
                    &mut fund,
                );
                if let Some(v) = fund {
                    self.fund = Some(v.clone());
                    self.sprung = Some(v)
                }
                if let Some(v) = &self.sprung {
                    *fall = v.wert.ort.fall;
                    *wahl = (!v.wert.ort.bauteil.is_empty()).then(|| v.wert.ort.bauteil.clone());
                    ui.ctx().request_repaint();
                }
            });
    }
}
