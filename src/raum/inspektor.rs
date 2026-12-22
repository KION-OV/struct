//! Werte an den tatsächlich gezeichneten Messstellen. Dieser Auszug teilt die
//! Objektkennungen mit dem 3D-Bild und führt keine eigene FEM-Auswertung aus.
use super::*;
use messung::Stelle;

pub(super) struct Auflagerwert {
    pub id: u32,
    pub name: String,
    pub fall: usize,
    pub wert: [f64; 6],
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Zeile {
    pub id: u32,
    pub wert: f64,
    pub fall: usize,
}

pub(super) struct Auszug {
    modus: Modus,
    fall: usize,
    huelle: Option<huelle::Auswahl>,
    achse: usize,
    pub anzahl: usize,
    pub feldstellen: usize,
    pub min: Zeile,
    pub max: Zeile,
}

impl Auszug {
    pub(super) fn neu(z: &Szene, k: &Raum, d: &Daten) -> Option<Self> {
        if !k.modus.result() || d.vorschau || d.probe.is_some() || k.schieben {
            return None;
        }
        let m = d.netz?;
        let f = d.lauf?.faelle.get(d.fall)?;
        let mut auszug = None::<Self>;
        let mut aufnehmen = |p: Punkt, wert: f64, id: u32| {
            if !wert.is_finite() || bild::abstand(p, k.schnitt) < -1e-8 {
                return;
            }
            let Some(t) = z.objekt(id) else { return };
            if t.stelle.is_none() || t.massgebend.is_some() != k.huelle.aktiv.is_some() {
                return;
            }
            let fall = t.massgebend.unwrap_or(d.fall);
            if fall >= m.faelle.len() {
                return;
            }
            let q = Zeile { id, wert, fall };
            let a = auszug.get_or_insert_with(|| Self {
                modus: k.modus,
                fall: d.fall,
                huelle: k.huelle.aktiv.clone(),
                achse: k.spitzen.reaktion,
                min: q,
                max: q,
                anzahl: 0,
                feldstellen: 0,
            });
            a.anzahl += 1;
            a.feldstellen += usize::from(matches!(t.stelle, Some(Stelle::Feld(..))));
            if wert < a.min.wert {
                a.min = q;
            }
            if wert > a.max.wert {
                a.max = q;
            }
        };
        if k.modus == Modus::Reaktion && k.huelle.aktiv.is_none() {
            // Für die Knotenrangfolge gilt nur die gewählte globale Komponente.
            // Bei horizontal gehaltenen Knoten einer Auflagerfläche ist Rz
            // bereits in der separat ausgewiesenen Resultierenden enthalten.
            let polster = extrem::polsterknoten(m, k.spitzen.reaktion);
            let mut last: std::collections::BTreeMap<_, _> = m
                .lager
                .iter()
                .copied()
                .zip(f.lager.iter().map(|r| r[k.spitzen.reaktion]))
                .filter(|(i, _)| !polster.contains(i))
                .collect();
            for a in &z.marken {
                if !matches!(a.symbol, "△" | szene::VERTEILT) {
                    continue;
                }
                if let Some(Stelle::Reaktion(i)) = z.objekt(a.id).and_then(|t| t.stelle) {
                    if let Some(v) = last.remove(&i) {
                        aufnehmen(a.p, v, a.id)
                    }
                }
            }
        } else {
            for &(p, wert, id) in &z.zahlen {
                aufnehmen(p, wert, id)
            }
        }
        auszug
    }
    fn aktuell(&self, k: &Raum, fall: usize) -> bool {
        self.modus == k.modus
            && self.fall == fall
            && self.huelle == k.huelle.aktiv
            && (self.modus != Modus::Reaktion || self.achse == k.spitzen.reaktion)
    }
}

fn ortstext(t: &szene::Teil) -> String {
    let ort = match t.stelle {
        Some(Stelle::Knoten(i) | Stelle::Boden(i)) => format!("K{i}"),
        Some(Stelle::Schale(i)) => format!("Schale {i}"),
        Some(Stelle::Schnitt(i, x)) => format!("E{i} · x = {} m", werte::kurzform(x)),
        Some(Stelle::Ende(i, b)) => format!("E{i} · Ende {}", if b { "B" } else { "A" }),
        Some(Stelle::Feld(i, r)) => format!("E{i} · {:.1} %", 100. * r),
        Some(Stelle::Reaktion(i)) => format!("Lagerknoten K{i}"),
        None => String::new(),
    };
    if t.id.is_empty() {
        ort
    } else {
        format!("{} · {ort}", kurz(&t.id))
    }
}

impl Raum {
    /// Dieselbe Aktion für den Zeiger im Bild und die Werte rechts.
    pub(super) fn bildwahl(&mut self, hit: u32, wahl: &mut Option<String>, links: bool) {
        let Some(t) = self.szene.objekt(hit) else {
            return;
        };
        self.details.ziel = t.fach.filter(|_| links && !self.werkvorschau);
        self.details.werkziel = t.werkziel.filter(|_| links);
        self.details.stabziel = t
            .stabziel
            .filter(|_| links)
            .and_then(|i| self.details.staebe.eisen.get(i))
            .map(|l| (l.teil.clone(), l.liste));
        if t.fach.is_some() && t.id.is_empty() {
            *wahl = None;
            self.karte.ausserhalb = None;
        } else if t.entfallen {
            *wahl = None;
            self.karte.ausserhalb = None;
        } else if self.modus == Modus::Karte && self.karte.zusatz(&t.id) {
            *wahl = None;
            self.karte.ausserhalb = Some(t.id.clone());
        } else if !t.id.is_empty() {
            *wahl = Some(t.id.clone());
            self.karte.ausserhalb = None;
        } else if self.modus.result() && !self.solo {
            // Knoten und gemeinsame Auflager gehören keinem einzelnen Körper.
            *wahl = None;
        }
        self.auswahl = t.ziel;
        self.spitzen.pin = None;
        if let Some(i) = t.massgebend.filter(|_| links) {
            if let Some(q) = &self.huelle.aktiv {
                self.spitzen.reaktion = q.achse;
            }
            self.fall = i;
            self.huelle.wechsel(self.modus, None);
        }
        if self.huelle.aktiv.is_none() {
            self.messung.anwaehlen(t.stelle);
        }
        self.hinweis = t.info.clone();
    }

    /// Die Seitenleiste wird vor der Zeichenfläche aufgebaut. Keine Werte
    /// zwischen zwei Modellständen, Fällen oder Ergebnisarten weiterreichen.
    pub(crate) fn ergebnisleiste(
        &mut self,
        ui: &mut Ui,
        m: &Netz,
        key: &str,
        fall: usize,
        wahl: &mut Option<String>,
    ) -> (bool, bool) {
        if self.stand != key || self.key.is_empty() || self.entwurf.aktiv() || self.fall != fall {
            return (false, false);
        }
        let hat_flaechen = self.modus == Modus::Reaktion
            && self.huelle.aktiv.is_none()
            && !self.szene.auflager.is_empty()
            && self.szene.auflager.iter().all(|z| z.fall == fall);
        let auszug = self.szene.auszug.as_ref().filter(|a| a.aktuell(self, fall));
        if auszug.is_none() && !hat_flaechen {
            return (false, false);
        }
        let huelle = self.huelle.aktiv.is_some();
        let einheit = if huelle {
            self.huelle.einheit(self.modus)
        } else {
            self.spitzen.einheit(self.modus)
        };
        let titel = if huelle {
            self.huelle.titel()
        } else {
            m.faelle[fall].clone()
        };
        let mut ziel = None;
        let mut zurueck = false;
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(einheit, 15.).color(TEAL));
            ui.label(bold(&titel, 13.));
        });
        if !huelle {
            if self.modus == Modus::Reaktion {
                let mut achse = self.spitzen.reaktion;
                ui.horizontal_wrapped(|ui| {
                    for (i, n) in ["Rx", "Ry", "Rz", "Mx", "My", "Mz"].into_iter().enumerate() {
                        ui.selectable_value(&mut achse, i, n);
                    }
                });
                if achse != self.spitzen.reaktion {
                    self.spitzen.reaktion = achse;
                    self.spitzen.pin = None;
                    self.hinweis.clear();
                    ui.ctx().request_repaint();
                    return (true, false);
                }
            }
            if let Some(f) = m.design.iter().find(|f| f.case == m.faelle[fall]) {
                let faktoren = f
                    .factors
                    .iter()
                    .map(|(name, v)| format!("{} × {name}", werte::faktor(*v)))
                    .collect::<Vec<_>>()
                    .join(" + ");
                ui.add(Label::new(txt(&faktoren)).truncate())
                    .on_hover_text(f.text());
            }
            if self.huelle.zurueck_moeglich(self.modus) {
                zurueck = ui.small_button("Zurück zur Hülle").clicked();
            }
        }
        if hat_flaechen {
            let j = self.spitzen.reaktion;
            ui.label(bold("Ganze Auflagerflächen", 13.));
            if (2..=4).contains(&j) {
                ui.small(if j == 2 {
                    "Rz je Fläche · getrennt von den Knotenwerten"
                } else {
                    "Moment aus Rz um die jeweilige Flächenmitte"
                });
                let mut hit = None;
                ScrollArea::vertical()
                    .id_salt("lagerflaechen-3d")
                    .max_height(139.)
                    .show(ui, |ui| {
                        for z in &self.szene.auflager {
                            let Some(t) = self.szene.objekt(z.id) else {
                                continue;
                            };
                            let label = format!(
                                "{}   {:+.3} {}",
                                z.name,
                                z.wert[j],
                                if j == 2 { "kN" } else { "kNm" }
                            );
                            if ui
                                .add_sized(
                                    [ui.available_width(), 26.],
                                    Button::new(label).truncate(),
                                )
                                .on_hover_text(&t.info)
                                .clicked()
                            {
                                hit = Some(z.id);
                            }
                        }
                    });
                if let Some(id) = hit {
                    self.bildwahl(id, wahl, true);
                    self.einpassen();
                    self.fokus = wahl.clone();
                    ui.ctx().request_repaint();
                    return (true, true);
                }
            } else {
                ui.small("Vertikale Auflagerflächen wirken in Rz, Mx und My.");
            }
        }
        if zurueck {
            self.huelle.zurueck(self.modus, &mut self.spitzen.reaktion);
            self.spitzen.pin = None;
            self.messung = Default::default();
            self.hinweis.clear();
            ui.ctx().request_repaint();
            return (true, true);
        }
        let Some(a) = auszug else {
            ui.separator();
            return (true, false);
        };
        if self.modus == Modus::Reaktion && huelle && !m.polster.is_empty() {
            ui.small("Knotenhülle mit FE-Anteilen der Auflagerflächen. Ganze Flächen über Min / Max vergleichen.");
        }
        let mut zeilen = |ui: &mut Ui| {
            let gleich = a.min.wert == a.max.wert;
            for (typ, q) in [(if gleich { "Wert" } else { "Min" }, a.min), ("Max", a.max)] {
                let Some(t) = self.szene.objekt(q.id) else {
                    continue;
                };
                let name = &m.faelle[q.fall];
                let zahl = if q.wert != 0.
                    && q.wert.abs() < a.min.wert.abs().max(a.max.wert.abs()) * 1e-12
                {
                    "≈ 0".into()
                } else {
                    werte::kurzform(q.wert)
                };
                let text = if huelle {
                    format!("{typ}   {zahl}    ·    {name}")
                } else {
                    format!("{typ}   {zahl}")
                };
                let r = ui.add_sized([ui.available_width(), 30.], Button::new(text).truncate());
                let detail = if let Some(f) = m.design.iter().find(|f| &f.case == name) {
                    f.text()
                } else {
                    name.clone()
                };
                if r.on_hover_text(format!(
                    "{} · {:.10e}\n{}\n{}\nMessstelle im Fall öffnen",
                    einheit, q.wert, t.info, detail
                ))
                .clicked()
                {
                    ziel = Some(q);
                }
                ui.add(Label::new(RichText::new(ortstext(t)).small().color(SUB)).truncate())
                    .on_hover_text(&t.info);
                if gleich {
                    break;
                }
            }
        };
        let quelle = match self.modus {
            Modus::Schale(10) => "Eckspitzen",
            Modus::Schale(11..=12) => "Vergleichsflächen",
            Modus::Schale(13..=15 | 17..=18) => "Schubkontrolle",
            Modus::Schale(16) => "Kantenmitten",
            Modus::Schale(_) => "Elementmitten",
            Modus::Stab(_) if self.szene.stationen == 0 => "Endwerte",
            Modus::Stab(_) => "Stationswerte",
            Modus::U(_) => "FE-Knoten",
            Modus::Reaktion => "Lagerknoten",
            _ => "Knoten",
        };
        let ort =
            if self.solo || self.schnitt.is_some() || self.sicht.aktiv() || !self.filter.is_empty()
            {
                "im Ausschnitt"
            } else {
                "im Modell"
            };
        let scope = if a.feldstellen > 0 {
            let k = a.anzahl - a.feldstellen;
            let f = a.feldstellen;
            let einheit = if f == 1 { "Feldstelle" } else { "Feldstellen" };
            if k == 0 {
                format!("{f} {einheit} {ort}")
            } else {
                format!("{k} FE-Knoten und {f} {einheit} {ort}")
            }
        } else if a.anzahl == 1 && self.modus == Modus::Reaktion {
            format!("1 Lagerknoten {ort}")
        } else if a.anzahl == 1 {
            format!("1 Messstelle {ort}")
        } else {
            format!("{} {quelle} {ort}", a.anzahl)
        };
        if self.spitzen.pin.is_some() {
            CollapsingHeader::new(scope)
                .id_salt("rauminhalt")
                .show(ui, &mut zeilen);
        } else {
            ui.label(txt(&scope));
            zeilen(ui);
            if huelle {
                ui.small("Ein Klick zeigt die Stelle im zugehörigen Einzelfall.");
            }
        }
        ui.separator();
        if let Some(ziel) = ziel {
            self.bildwahl(ziel.id, wahl, true);
            self.einpassen();
            if let Some(id) = wahl
                .as_ref()
                .filter(|_| self.szene.objekt(ziel.id).is_some_and(|t| !t.id.is_empty()))
            {
                self.fokus = Some(id.clone());
            }
            ui.ctx().request_repaint();
            return (true, true);
        }
        (true, false)
    }
}
