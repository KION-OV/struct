//! Lokales PNG aus derselben 3D-Szene. Beim Zeichnen des Modellblatts
//! bleiben Werkzeuge, Seitenleiste, Dialoge und freie Notizen außen vor.
use super::*;

#[derive(Default)]
pub(super) struct Ausgabe {
    pub wunsch: bool,
    pub aktiv: bool,
    basis: String,
    fall: String,
    unterzeile: String,
    kennung: String,
    hinweis: String,
    fehler: Option<String>,
}
impl Raum {
    pub(crate) fn bildwunsch(&mut self) -> bool {
        std::mem::take(&mut self.ausgabe.wunsch)
    }
    pub(crate) fn bildbereit(&self, p: &Plan, s: &crate::entwurf::Stand) -> Result<(), String> {
        if self.ausgabe.basis != s.system.stand(p) {
            return Err("Modell wurde geändert. Die 3D-Ansicht erneut öffnen.".into());
        }
        if self.entwurf.aktiv() {
            return Err("Zuerst die Eingabe abschließen.".into());
        }
        if let Some(e) = &self.ausgabe.fehler {
            return Err(e.clone());
        }
        p.aktuell()
    }
    pub(super) fn bilddaten(&mut self, d: &Daten, key: &str, fall: &str, wahl: Option<&str>) {
        let z = &self.szene;
        let vergleich = self.vergleicht().then(|| self.vergleichstext());
        let a = &mut self.ausgabe;
        a.basis = key.into();
        a.fehler = if d.p.bezug.beispiel || d.vorschau || self.schieben || self.werkvorschau {
            Some("Für das Bild die endgültige Arbeitsansicht einstellen.".into())
        } else if z.flaechen.is_empty() && z.linien.is_empty() && z.marken.is_empty() {
            Some("Es gibt keine sichtbare Geometrie.".into())
        } else if self.modus == Modus::Karte && self.karte.bindung().is_none() {
            Some("Für die Prüfkarte zuerst Fachwerte abrufen.".into())
        } else if self.modus == Modus::Bewehrung && z.stahlzahl == 0 {
            Some("Keine Bewehrung in dieser Ansicht".into())
        } else {
            None
        };
        let mut info = vec![];
        if let Some(titel) = &vergleich {
            info.push(titel.clone());
        }
        if self.abstand > 0. {
            info.push(format!(
                "Geschosse grafisch +{:.2} m · Lager ausgeblendet",
                self.abstand
            ));
        }
        if !self.filter.is_empty() {
            info.push(self.filter.clone());
        }
        if self.solo {
            info.push("Isoliert".into());
        }
        if self.sicht.box3d.is_some() {
            info.push("Schnittbox".into());
        }
        if let Some((j, h, rev)) = self.schnitt {
            info.push(format!(
                "{} {} {h:.3} m",
                ["X", "Y", "Z"][j],
                if rev { "≥" } else { "≤" }
            ));
        }
        if self.nur_system && matches!(self.modus, Modus::Achsen | Modus::Koerper) {
            info.push("Tragwerk und offene Teile".into());
        }
        if !self.sicht.aus.is_empty() {
            info.push(format!("{} ausgeblendet", self.sicht.aus.len()));
        }
        if let Some(t) = &self.sicht.glas {
            info.push(format!("Transparent · {}", kurz(t)));
        }
        if let Some(id) = wahl {
            info.push(format!(
                "Auswahl {}",
                z.titel.get(id).cloned().unwrap_or_else(|| kurz(id))
            ));
        }
        a.kennung = info.join(" · ");
        a.fall = if self.huelle.aktiv.is_some() {
            self.huelle.titel()
        } else if self.modus == Modus::Eigen {
            self.eigen.bildtitel(d)
        } else if self.modus == Modus::Karte {
            self.karte.bildtitel(d)
        } else if !fall.is_empty() {
            let art = d
                .netz
                .and_then(|m| m.design.iter().find(|f| f.case == fall))
                .map(|f| f.kind);
            format!("{} · {fall}", art.unwrap_or("Fall"))
        } else {
            String::new()
        };
        let mut zeile = match self.modus {
            Modus::Koerper => "Tragwerksgeometrie".into(),
            Modus::Achsen => "Systemachsen und Mittelflächen".into(),
            Modus::Last if self.ohne_lastwerte => "Eingabelasten · Kraft rot, Moment orange".into(),
            Modus::Last => "Eingabelasten · Kraft rot, Moment orange · Beträge am Pfeil".into(),
            Modus::Knoten => "FE-Lastvektoren vor Kondensation".into(),
            Modus::Reaktion => "Lagerreaktionen · Kräfte in kN, Momente in kNm".into(),
            Modus::Sohldruck | Modus::Setzung => z
                .lastinfo
                .clone()
                .unwrap_or_else(|| "Knotenwerte der Flächenbettung".into()),
            Modus::Netz | Modus::Qualitaet(_) => z
                .lastinfo
                .clone()
                .unwrap_or_else(|| "FE-Netz · Starrarme orange".into()),
            Modus::Detail(f) => format!("{} · Fachgeometrie · Entwurf", f.titel()),
            Modus::Bewehrung => {
                format!("{} · kein Verlegeplan", z.bewehrungstext())
            }
            Modus::Schale(j) => schalen::quelle(j).into(),
            Modus::Stab(_) if z.stationen > 0 => {
                "Positives x-Ufer · Stationen und Elementenden".into()
            }
            Modus::Stab(_) => "Positives x-Ufer · nur Endwerte".into(),
            Modus::U(_) if z.biegelinien > 0 => "Knoten und Stabfelder".into(),
            Modus::U(_) | Modus::Drehung(_) => "Werte an den FE-Knoten".into(),
            Modus::Eigen => "Relative Form · keine absoluten Verschiebungen".into(),
            Modus::Karte => self.karte.text(),
        };
        if vergleich.is_some() {
            zeile = "Vergleich · Türkis neu · Ocker geändert · Weinrot bisher".into();
        }
        if self.huelle.aktiv.is_some() {
            zeile = format!(
                "{} · getrennte Fälle je Stelle",
                z.lastinfo
                    .as_deref()
                    .unwrap_or("Hülle")
                    .split(" · Klick")
                    .next()
                    .unwrap_or("Hülle")
            );
        }
        if let Some(pin) = &self.spitzen.pin {
            zeile.push_str(&format!(" · {} · {}", pin.text, ort(pin.ort)));
        }
        if let Some([a, b]) = z.bereich.filter(|_| self.modus != Modus::Eigen) {
            zeile.push_str(&format!(
                " · Gesamt {} bis {}",
                werte::kurzform(a),
                werte::kurzform(b)
            ));
        }
        if z.faktor > 0. {
            zeile.push_str(&format!(" · u × {:.2}", z.faktor));
        }
        a.unterzeile = zeile;
        a.hinweis = if z.offen.is_empty() {
            String::new()
        } else {
            format!("{} Hinweise zur Darstellung", z.offen.len())
        };
    }
    pub(crate) fn druckbild(&mut self, ctx: &Context, projekt: &str, wahl: &mut Option<String>) {
        self.ausgabe.aktiv = true;
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(22, 16)),
            )
            .show(ctx, |ui| {
                let farbe = TEAL;
                ui.horizontal(|ui| {
                    ui.label(bold(crate::profil::NAME, 18.).color(farbe));
                    ui.add_space(12.);
                    ui.add(Label::new(txt(projekt)).truncate());
                });
                ui.separator();
                let titel = if self.ausgabe.fall.is_empty() {
                    self.modus.text().to_owned()
                } else {
                    format!("{}   ·   {}", self.modus.text(), self.ausgabe.fall)
                };
                ui.add(Label::new(title(&titel, 21.)).wrap());
                if !self.ausgabe.kennung.is_empty() {
                    ui.add(Label::new(txt(&self.ausgabe.kennung)).wrap());
                }
                let breit = ui.available_width();
                let unten =
                    ui.painter()
                        .layout(self.ausgabe.unterzeile.clone(), sem(13.), INK, breit);
                let platz = (ui.available_height() - unten.size().y - 56.).max(90.);
                self.zeichnen(ui, wahl, platz, true, false);
                let (r, _) = ui.allocate_exact_size(unten.size(), Sense::hover());
                ui.painter().galley(r.min, unten, INK);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(bold("Arbeitsstand · keine Freigabe", 12.).color(TEAL));
                    if !self.ausgabe.hinweis.is_empty() {
                        ui.colored_label(RED, &self.ausgabe.hinweis);
                    }
                    let code = self
                        .ausgabe
                        .basis
                        .trim_start_matches("sha256:")
                        .chars()
                        .take(16)
                        .collect::<String>();
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.small(format!("Stand {code}"));
                    });
                });
            });
        self.ausgabe.aktiv = false;
    }
}
