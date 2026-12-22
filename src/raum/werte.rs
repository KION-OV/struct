//! Zahlen mit Bezug zur tatsächlichen Messstelle. Freie Schriftflächen
//! und die Sichtbarkeit hängen vom jeweiligen Kamerastand ab.
use super::*;
#[derive(Default, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) enum Umfang {
    Ohne,
    #[default]
    Spitzen,
    Viele,
}

impl Raum {
    pub(super) fn wertewahl(&mut self, ui: &mut Ui, wahl: Option<&str>) {
        if self.modus == Modus::Netz {
            if ui
                .selectable_label(self.knotennamen, "Knoten")
                .on_hover_text("Knotenkennungen im FE-Netz")
                .clicked()
            {
                self.knotennamen = !self.knotennamen;
            }
            if self.weg_lager || wahl.is_some() {
                if ui
                    .selectable_label(self.weg_lager, "Anschlussweg")
                    .on_hover_text("Kürzester Weg im Gesamtnetz zum Lager · ohne Kraftaussage")
                    .clicked()
                {
                    self.weg_lager = !self.weg_lager;
                    if self.weg_lager {
                        self.sicht.reset();
                        self.schnitt = None;
                        self.filter.clear();
                        self.solo = false;
                        self.einpassen();
                    }
                }
            }
        } else if matches!(
            self.modus,
            Modus::U(_)
                | Modus::Drehung(_)
                | Modus::Schale(_)
                | Modus::Stab(_)
                | Modus::Qualitaet(_)
                | Modus::Sohldruck
                | Modus::Setzung
        ) {
            ui.menu_button("Zahlen",|ui|{
                ui.set_max_width(306.);
                let modus=if self.modus.bereich(){"Niedrigster und höchster Wert"}else{"Größte Beträge je Vorzeichen"};
                for (u,n) in [(Umfang::Spitzen,modus),(Umfang::Viele,"Weitere Messstellen"),(Umfang::Ohne,"Ausblenden")]{
                    if ui.selectable_value(&mut self.zahlen,u,n).clicked(){ui.close_menu();}
                }
                ui.small("Nur ablesbare Stellen im Bild. Die Einheit steht an der Farbskala. Für das ganze Gebäude „Min / Max“ verwenden.");
            });
        }
    }
}

impl Szene {
    pub(super) fn verbindung(&mut self, m: &Netz, wahl: Option<&str>) {
        let Some(id) = wahl else {
            self.lastinfo = Some("Für den Anschlussweg ein Bauteil auswählen.".into());
            return;
        };
        let weg = m.pfad(id);
        if weg.is_empty() {
            self.offen
                .push(format!("{id} · Kein Weg über Netzkanten zu einem Lager."));
            return;
        }
        let status = format!(
            "{} · K{} → Lager K{} · {} Kanten im Gesamtmodell · keine Kraftaussage",
            kurz(id),
            weg[0],
            weg.last().unwrap(),
            weg.len() - 1
        );
        self.lastinfo = Some(status.clone());
        let index = self.teil(id, status.clone(), None);
        for k in weg.windows(2) {
            self.linie(m.punkte[k[0]], m.punkte[k[1]], [192, 57, 125], index, 5.);
        }
        for &i in &weg {
            let key = self.teil(id, format!("{status}\nK{i} · {}", ort(m.punkte[i])), None);
            self.marke(m.punkte[i], key, None, [192, 57, 125], "·");
            self.beschriftung.push((m.punkte[i], format!("K{i}"), key));
        }
    }
    pub(super) fn ordnen(&mut self, modus: Modus) {
        let mitte = self
            .bereich
            .filter(|_| modus.bereich())
            .map_or(0., |[lo, hi]| 0.5 * (lo + hi));
        self.zahlen.sort_unstable_by(|a, b| {
            (b.1 - mitte)
                .abs()
                .total_cmp(&(a.1 - mitte).abs())
                .then(a.2.cmp(&b.2))
        });
    }
}

/// Zeige z. B. das Produkt von 1,5 und 0,7 als 1,05. Eine bewusste
/// Eingabegenauigkeit oder einen sehr kleinen Faktor nicht wegkürzen.
pub(super) fn faktor(v: f64) -> String {
    let kurz = format!("{v:.12}");
    if kurz
        .parse::<f64>()
        .is_ok_and(|n| (n - v).abs() <= 4. * f64::EPSILON * v.abs())
    {
        kurz.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        v.to_string()
    }
}

pub(super) fn kurzform(v: f64) -> String {
    if v == 0. {
        "0".into()
    } else if !(1e-4..10000.).contains(&v.abs()) {
        format!("{v:.3e}")
    } else {
        let n = (3 - v.abs().log10().floor() as i32).clamp(0, 7) as usize;
        let s = format!("{v:.n$}");
        if n > 0 {
            s.trim_end_matches('0').trim_end_matches('.').into()
        } else {
            s
        }
    }
}
