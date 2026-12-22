use super::*;
use crate::design::{TEAL, WARNUNG};
use eframe::egui::{self, Ui};
mod bilder;
mod empfaenger;
#[derive(Default)]
pub(crate) struct Sicht {
    tab: usize,
    empfaenger: String,
    bild: usize,
    korrektur: String,
    alt: bool,
    vorschau: Option<(String, Nachweis, Box<System>, String)>,
    haken: bool,
    rueck: Option<(String, Box<System>)>,
    trennen: bool,
    meldung: String,
    fehler: String,
}
impl Sicht {
    pub(crate) fn ansicht(&self, s: &System, p: &Plan) -> Option<System> {
        let (key, _, q, _) = self.vorschau.as_ref()?;
        (!self.alt && *key == s.stand(p)).then(|| q.as_ref().clone())
    }
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &mut System,
        p: &Plan,
        wahl: &mut Option<String>,
    ) -> Option<String> {
        ui.strong("Lastbilder für das gesamte Gebäude");
        ui.small("Ein Lastbild ist ein gleichzeitiger Basisfall für alle zugeordneten Empfänger. Windrichtungen und Innendrücke wirken alternativ, ebenso verschiedene Schneeverteilungen.");
        if let Some((k, _)) = &self.rueck {
            if *k == s.stand(p)
                && ui
                    .button("Letzte Änderung der Wetterlasten zurücknehmen")
                    .clicked()
            {
                *s = *self.rueck.take().unwrap().1;
                s.bestaetigt.clear();
                self.vorschau = None;
                self.haken = false;
                self.meldung = "Zurückgenommen. Lasten und Kombinationen erneut prüfen.".into();
                return None;
            }
        }
        let Some(mut buch) = s.wetter.take() else {
            if s.norm.is_none() {
                ui.label("Zuerst im Register Kombinationen Land, Region und Rechenbasis eingeben.");
            } else if ui.button("Gebäudehülle und Lastbilder anlegen").clicked() {
                s.wetter = Some(Box::new(Buch::neu(s)));
                s.bestaetigt.clear();
                self.tab = 0;
                self.meldung.clear();
                self.fehler.clear();
                self.vorschau = None;
                self.haken = false;
            }
            ui.small("Für eine einzelne Fläche oder einen einzelnen Stab bleiben die Lastmodelle unter Einzellasten verfügbar.");
            return None;
        };
        let vorher = hash(&buch);
        let b = &mut *buch;
        ui.label(format!(
            "{} · {} · {} Empfänger · {} Stellungen",
            b.land,
            b.region,
            b.empfaenger.len(),
            b.bilder.len()
        ));
        if !b.bindung.original.is_empty() && b.bindung.original != p.bezug.digest {
            ui.colored_label(
                WARNUNG,
                "Anderer PLAN-Stand. Lastübertragung und Öffnungen neu prüfen.",
            );
        }
        if let Some(n) = &s.norm {
            if (n.country != b.land || n.region != b.region)
                && ui
                    .button("Land und Region neu binden, Belege und Faktoren zurücksetzen")
                    .clicked()
            {
                let neu = Buch::neu(s);
                b.land = neu.land;
                b.region = neu.region;
                b.wind = neu.wind;
                b.schnee = neu.schnee;
                b.umfang.clear();
                for a in &mut b.bilder {
                    a.beleg.clear();
                }
            }
        } else {
            ui.colored_label(WARNUNG, "EN 1990 unter Kombinationen einrichten.");
        }
        ui.horizontal_wrapped(|ui| {
            for (j, t) in [
                "Hülle",
                "Laststellungen",
                "Faktoren",
                "Prüfen und übernehmen",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.tab, j, *t);
            }
        });
        match self.tab {
            0 => self.huelle(ui, s, p, wahl, b),
            1 => self.bilder(ui, s, wahl, b),
            2 => {
                if let Some(n) = s.norm.as_ref() {
                    for (a, id, teil, w) in [
                        (&mut b.wind, LUFT, "1991-1-4", true),
                        (&mut b.schnee, DACH, "1991-1-3", false),
                    ] {
                        if b.bilder
                            .iter()
                            .any(|r| matches!(r.last, Ansatz::Wind(_)) == w)
                        {
                            ui.push_id(id, |ui| {
                                belege(ui, a, n, id, teil);
                            });
                        }
                    }
                    if b.bilder.is_empty() {
                        ui.label("Zuerst eine Laststellung anlegen.");
                    }
                }
            }
            _ => {
                ui.label("Annahmen zur Hülle, den Auflagerungen und der Vollständigkeit der angesetzten Laststellungen");
                ui.add(
                    egui::TextEdit::multiline(&mut b.umfang)
                        .desired_rows(3)
                        .char_limit(2048),
                );
            }
        }
        let geaendert = vorher != hash(&buch);
        s.wetter = Some(buch);
        if geaendert {
            s.bestaetigt.clear();
            self.fehler.clear();
            self.meldung.clear();
        }
        let key = s.stand(p);
        if self.vorschau.as_ref().is_some_and(|q| q.0 != key) {
            self.vorschau = None;
            self.haken = false;
        }
        let mut sprung = None;
        if self.tab == 3 {
            if ui
                .button("Alle Wetterbilder berechnen und in 3D prüfen")
                .clicked()
            {
                self.fehler.clear();
                self.meldung.clear();
                self.haken = false;
                self.vorschau = None;
                match p
                    .aktuell()
                    .and_then(|_| s.wetter.as_ref().unwrap().ableiten(s, p))
                {
                    Err(e) => self.fehler = e,
                    Ok((a, neu)) => {
                        let pruefung=match neu.norm.as_ref().unwrap().bilden(&neu)
                            .and_then(|d|{a.fallbildung(&d)?;Ok(d.len())}){
                            Ok(n)=>format!("{n} gebildete Kombinationen. Die Rechenmenge und den Erdbebenbezug im Gebäudelauf prüfen."),
                            Err(m)=>format!("Kombinationen noch offen · {m}")
                        };
                        self.alt = false;
                        sprung = a.cases.keys().next().cloned();
                        self.vorschau = Some((key.clone(), a, Box::new(neu), pruefung));
                    }
                }
            }
            let mut ok = false;
            if let Some((_, a, _, pruefung)) = &self.vorschau {
                ui.checkbox(&mut self.alt, "Bisherigen Stand in 3D zeigen");
                ui.label(format!(
                    "{} Basisfälle · {} Lastzeilen",
                    a.cases.len(),
                    a.zeilen.len()
                ));
                ui.label(pruefung);
                for (id, v) in &a.cases {
                    let [x, y, z, mx, my, mz] = v.expected;
                    if ui.link(format!("{id} · F [{x:.3}, {y:.3}, {z:.3}] kN · M [{mx:.3}, {my:.3}, {mz:.3}] kNm")).on_hover_text("In 3D anzeigen · Momente um den globalen Nullpunkt").clicked(){
                        sprung=Some(id.clone());self.alt=false;
                    }
                    ui.collapsing(format!("{id} · Einzelbeiträge und Faktoren"), |ui| {
                        let f = &a.aktionen[id];
                        ui.label(format!(
                            "γ {:?} · ψ {:?} · Alternativen in {} · Ausschlüsse {:?}",
                            f.gamma, f.psi, f.gruppe, f.ausschluss
                        ));
                        for (teil, x) in &v.members {
                            if ui.link(teil).clicked() {
                                *wahl = Some(teil.clone());
                                sprung = Some(id.clone());
                                self.alt = false;
                            }
                            if let Some(grund) = x["reason"].as_str().filter(|q| !q.is_empty()) {
                                ui.label(grund);
                            }
                            if let Some(weg) = x["derivation"]["rechenweg"].as_str() {
                                ui.small(format!(
                                    "{} · {weg}",
                                    x["application"].as_str().unwrap_or_default()
                                ));
                                if let Some(q) = x["forceMoment"].as_array() {
                                    ui.label(format!(
                                        "F und M in XYZ · {}",
                                        q.iter()
                                            .map(|n| format!(
                                                "{:.3}",
                                                n.as_f64().unwrap_or_default()
                                            ))
                                            .collect::<Vec<_>>()
                                            .join(" / ")
                                    ));
                                }
                                for (i, w) in
                                    x["openings"].as_array().into_iter().flatten().enumerate()
                                {
                                    ui.small(format!(
                                        "Öffnung {} · {} · {} Randlasten",
                                        i + 1,
                                        w["bearing"],
                                        w["edgeLoads"].as_array().map_or(0, Vec::len)
                                    ));
                                }
                            }
                        }
                    });
                }
                ui.checkbox(&mut self.haken,"Lastflächen, Vorzeichen, Lücken, alternative Stellungen und Parameter kontrolliert");
                ok = ui
                    .add_enabled(
                        self.haken,
                        egui::Button::new("Wetterlasten und zugehörige Aktionen übernehmen"),
                    )
                    .clicked();
                if ui.button("Vorschau verwerfen").clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    self.vorschau = None;
                    self.haken = false;
                }
            }
            if ok {
                if let Some((_, _, neu, _)) = self.vorschau.take() {
                    match p
                        .aktuell()
                        .and_then(|_| neu.wetter.as_ref().unwrap().pruefen(&neu, p))
                    {
                        Ok(_) => {
                            self.rueck = Some((neu.stand(p), Box::new(std::mem::replace(s, *neu))));
                            self.meldung="Übernommen. Raumlastbilanz, Kombinationen, Erdbebenmassen und Gesamtnetz vor der Berechnung neu prüfen.".into();
                            self.haken = false;
                        }
                        Err(e) => self.fehler = e,
                    }
                }
            }
        }
        if !self.fehler.is_empty() {
            ui.colored_label(WARNUNG, &self.fehler);
        }
        if !self.meldung.is_empty() {
            ui.colored_label(TEAL, &self.meldung);
        }
        ui.separator();
        if ui.button("Lastbilder lösen …").clicked() {
            self.trennen = true;
        }
        if self.trennen {
            ui.label("Alle bereits übernommenen Zeilen und Faktoren bleiben zur Einzelbearbeitung erhalten. Bei Änderungen der Druckverteilung auch alle Randlasten neu ermitteln.");
            if ui
                .button("Bezug lösen und Eingabeblatt entfernen")
                .clicked()
            {
                let mut modell = s.clone();
                modell.wetter = None;
                modell.bestaetigt.clear();
                if s.wetter
                    .as_ref()
                    .is_some_and(|v| !v.bindung.zeilen.is_empty())
                {
                    modell.annahmen.push_str(" Frühere Wetterlasten zur Einzelbearbeitung gelöst. Lasteinleitung und Randlasten der Füllungen neu kontrollieren.");
                }
                self.rueck = Some((modell.stand(p), Box::new(std::mem::replace(s, modell))));
                self.trennen = false;
                self.vorschau = None;
            }
            if ui.button("Abbrechen").clicked() {
                self.trennen = false;
            }
        }
        sprung
    }
}

fn belege(ui: &mut Ui, v: &mut Beleg, n: &crate::norm::Ansatz, id: &str, teil: &str) {
    ui.strong(id);
    feld(
        ui,
        &format!("EN {teil} mit nationalem Anhang und genauer Ausgabe"),
        &mut v.ausgabe,
    );
    feld(ui, "Abschnitt, Tabelle und Bedingungen", &mut v.abschnitt);
    feld(ui, "Standortbeleg und Berechnungsquelle", &mut v.quelle);
    let a = &mut v.aktion;
    crate::einwirkung::zeigen(ui, id, &n.country, &n.region, &n.basis, a);
    ui.collapsing("Projektfaktoren direkt eintragen",|ui|{
        ui.small("Für nationale Werte den geltenden Abschnitt angeben. Ein Katalogbezug gilt nur für die übernommenen Kennwerte. Bei Änderung den Beleg durch eine eigene Quelle ersetzen.");
        feld(ui,"Kategorie",&mut a.kategorie);
        feld(ui,"Beleg für γ und ψ",&mut a.quelle);
        ui.horizontal_wrapped(|ui|{
            zahl(ui,"γ ungünstig",&mut a.gamma[1]);
            if n.equ{zahl(ui,"γ EQU",&mut a.equ[1]);}
            if n.paar{zahl(ui,"ξ",&mut a.xi);}
        });
        let mut psi=a.psi.is_some();
        if ui.checkbox(&mut psi,"ψ-Werte belegen").changed(){a.psi=psi.then_some([0.;3]);}
        if let Some(f)=&mut a.psi{
            ui.horizontal_wrapped(|ui|{for (x,v)in ["ψ₀","ψ₁","ψ₂"].into_iter().zip(f){zahl(ui,x,v);}});
        }
    });
    ui.small(format!("{} · γ {:?} · ψ {:?}", a.kategorie, a.gamma, a.psi));
}
