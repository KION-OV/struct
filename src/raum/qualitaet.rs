//! Geometrische Kennzahlen. Für jedes Element gelten dieselben Werte und
//! dieselbe räumliche Geometrie wie in der Netzstudie.
use super::*;

pub(super) const NAMEN: [&str; 6] = [
    "Min. Winkel · °",
    "Formzahl",
    "Kürzeste Kante · m",
    "Längste Kante · m",
    "Dreiecksfläche · m²",
    "Stablänge · m",
];
const DETAILS: [&str; 6] = [
    "Kleinster Innenwinkel im Dreieck",
    "Längste Kante geteilt durch zugehörige Höhe",
    "Kürzeste Seite je Dreieck",
    "Längste Seite je Dreieck",
    "Fläche des räumlichen Dreiecks",
    "Länge eines Stabelements zwischen FE-Knoten",
];
fn dreieck(m: &Netz, i: usize) -> Option<[f64; 5]> {
    let &[a, b, c] = m.schalen.get(i)?.0.as_slice() else {
        return None;
    };
    let werte = crate::netzpruefung::dreieck([a, b, c].map(|i| m.punkte[i]));
    werte
        .iter()
        .all(|w| w.is_finite() && *w > 0.)
        .then_some(werte)
}
fn beschreibung([winkel, h, a, b, f]: [f64; 5]) -> String {
    format!("Kleinster Winkel {winkel:.3}° · Formzahl {h:.4}\nKanten {a:.5} bis {b:.5} m · Fläche {f:.6} m²")
}
impl Modus {
    pub(super) fn bereich(self) -> bool {
        self.boden() || matches!(self, Self::Qualitaet(_))
    }
    pub(super) fn netzbild(self) -> bool {
        matches!(self, Self::Qualitaet(_) | Self::Netz)
    }
}
struct Zelle {
    nr: usize,
    wert: f64,
    detail: String,
}
pub(super) struct Feld {
    j: usize,
    werte: Vec<Option<f64>>,
    skala: [f64; 2],
}
impl Feld {
    fn neu(m: &Netz, j: usize) -> Self {
        let werte: Vec<_> = if j == 5 {
            m.staebe
                .iter()
                .map(|(a, b, ..)| norm(minus(m.punkte[*a], m.punkte[*b])))
                .map(|w| (w.is_finite() && w > 0.).then_some(w))
                .collect()
        } else {
            (0..m.schalen.len())
                .map(|i| dreieck(m, i).map(|w| w[j]))
                .collect()
        };
        let mut skala = [f64::INFINITY, f64::NEG_INFINITY];
        for &w in werte.iter().flatten() {
            skala[0] = skala[0].min(w);
            skala[1] = skala[1].max(w);
        }
        Self { j, werte, skala }
    }
    pub fn fuer(z: &mut Szene, m: &Netz, modus: Modus) -> Option<Self> {
        let Modus::Qualitaet(j) = modus else {
            return None;
        };
        let f = Self::neu(m, j);
        let anzahl = f.werte.iter().filter(|w| w.is_some()).count();
        let unbelegt = f.werte.len() - anzahl;
        if anzahl == 0 {
            z.offen
                .push(format!("{} · keine geeigneten Elemente im Netz", NAMEN[j]));
        } else {
            z.bereich = Some(f.skala);
            if unbelegt > 0 {
                z.offen
                    .push(format!("{unbelegt} Elemente ohne auswertbaren Wert · grau"));
            }
            z.lastinfo = Some(format!(
                "{anzahl} {} · {} · keine Konvergenzaussage",
                if j == 5 { "Stäbe" } else { "Dreiecke" },
                DETAILS[j]
            ));
        }
        Some(f)
    }
    pub fn farbe(&self, i: usize, stab: bool, info: &mut String, m: &Netz) -> Option<(Rgb, f64)> {
        if stab != (self.j == 5) {
            return None;
        }
        let Some(v) = self.werte[i] else {
            info.push_str("\nKeine passende Elementgeometrie");
            return None;
        };
        if stab {
            info.push_str(&format!("\nElementlänge {v:.6} m"))
        } else if let Some(q) = dreieck(m, i) {
            info.push('\n');
            info.push_str(&beschreibung(q));
        }
        Some((boden::farbe(v, self.skala), v))
    }
    fn teil<'a>(&self, m: &'a Netz, i: usize) -> &'a str {
        if self.j == 5 {
            &m.staebe[i].4
        } else {
            &m.schalen[i].2
        }
    }
    fn ort(&self, m: &Netz, i: usize) -> Punkt {
        if self.j == 5 {
            let (a, b, ..) = m.staebe[i];
            mitte(m.punkte[a], m.punkte[b])
        } else {
            mal(
                m.schalen[i]
                    .0
                    .iter()
                    .map(|&a| m.punkte[a])
                    .fold([0.; 3], plus),
                1. / 3.,
            )
        }
    }
    fn liste(&self, m: &Netz, nur: Option<&str>) -> Vec<Zelle> {
        let mut werte = self
            .werte
            .iter()
            .enumerate()
            .filter_map(|(i, &w)| {
                let w = w?;
                (nur.is_none_or(|id| id == self.teil(m, i))).then_some((i, w))
            })
            .collect::<Vec<_>>();
        let klein = matches!(self.j, 0 | 2 | 4);
        werte.sort_by(|a, b| {
            if klein {
                a.1.total_cmp(&b.1)
            } else {
                b.1.total_cmp(&a.1)
            }
        });
        // Beide Listenenden. Der erste Eintrag ist die fachlich häufig gesuchte Seite.
        let mut liste = Vec::new();
        for (i, (nr, wert)) in werte.iter().copied().enumerate() {
            if i >= 12 && i + 12 < werte.len() {
                continue;
            }
            let detail = if self.j == 5 {
                let (a, b, ..) = m.staebe[nr];
                format!("K{a} → K{b} · Länge {wert:.6} m")
            } else {
                format!(
                    "Knoten {:?}\n{}",
                    m.schalen[nr].0,
                    beschreibung(dreieck(m, nr).unwrap())
                )
            };
            liste.push(Zelle { nr, wert, detail });
        }
        liste
    }
}
impl Raum {
    pub(super) fn netzmenue(&mut self, ui: &mut Ui, d: &Daten, wahl: &mut Option<String>) {
        if !self.modus.netzbild() {
            return;
        }
        let Some(m) = d.netz else { return };
        ui.menu_button("Netzqualität", |ui| {
            ui.set_width(300.);
            ui.selectable_value(&mut self.modus, Modus::Netz, "Netz ohne Farbwerte");
            for (j, &name) in NAMEN.iter().enumerate() {
                let aktiv = if j == 5 {
                    !m.staebe.is_empty()
                } else {
                    m.schalen.iter().any(|e| e.0.len() == 3)
                };
                ui.add_enabled_ui(aktiv, |ui| {
                    ui.selectable_value(&mut self.modus, Modus::Qualitaet(j), name)
                        .on_hover_text(DETAILS[j]);
                });
            }
            if let Modus::Qualitaet(j) = self.modus {
                ui.separator();
                ui.label(DETAILS[j]);
                if let Some(id) = wahl.as_deref() {
                    ui.checkbox(&mut self.qual_wahl, format!("Liste nur für {}", kurz(id)));
                }
                let f = Feld::neu(m, j);
                let l = f.liste(m, wahl.as_deref().filter(|_| self.qual_wahl));
                if l.is_empty() {
                    ui.small("Keine zugehörigen Elemente.");
                    return;
                }
                ui.small("Kleinste und größte Werte · Klick zeigt die Stelle");
                ScrollArea::vertical()
                    .max_height(172.)
                    .id_salt("liste_elemente")
                    .show(ui, |ui| {
                        for (n, v) in l.iter().enumerate() {
                            if n == 12 {
                                ui.separator();
                            }
                            let id = f.teil(m, v.nr);
                            if ui
                                .selectable_label(
                                    false,
                                    format!(
                                        "{} · {}{} · {}",
                                        werte::kurzform(v.wert),
                                        if j == 5 { "E" } else { "S" },
                                        v.nr,
                                        kurz(id)
                                    ),
                                )
                                .on_hover_text(&v.detail)
                                .clicked()
                            {
                                self.sicht.reset();
                                self.schnitt = None;
                                self.filter.clear();
                                self.solo = false;
                                self.einpassen();
                                *wahl = Some(id.into());
                                self.fokus = Some(id.into());
                                self.spitzen.pin = Some(extrem::Ort {
                                    wert: v.wert,
                                    fall: 0,
                                    id: wahl.clone(),
                                    ort: f.ort(m, v.nr),
                                    u: [0.; 3],
                                    text: format!(
                                        "{id} · {} {}",
                                        if j == 5 { "Stab" } else { "Schale" },
                                        v.nr
                                    ),
                                    info: v.detail.clone(),
                                });
                                self.sprung = true;
                                ui.close_menu();
                            }
                        }
                    });
            }
        })
        .response
        .on_hover_text("Winkel, Formzahl, Kanten, Flächen oder Stablängen prüfen");
        if matches!(self.modus, Modus::Qualitaet(_))
            && self.spitzen.pin.is_some()
            && ui.small_button("Marke lösen").clicked()
        {
            self.spitzen.pin = None;
            self.hinweis.clear();
        }
    }
}
