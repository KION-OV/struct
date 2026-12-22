//! Resultierende eines durch Materialgrenzen bestimmten Wandabschnitts.
//! Beide Wege behalten denselben Bezugspunkt. Eine Streifenwahl im
//! durchgehenden Material kann nur den Feldweg liefern.
use super::*;

pub(crate) const KOMPONENTEN: [&str; 6] = ["Nv", "Vh", "Qv", "Mv", "Mt", "Mplane"];
pub(crate) const METHODE:&str="Wirkung am unteren Teil. Bezug in der Abschnittsmitte. Nv positiv auf Zug, Vh und Qv in horizontaler Richtung bzw. in Normalenrichtung. Mv um −h, Mt um +Z einschließlich Hebelarm der Querkräfte, Mplane um +n. Knotenbilanz abzüglich geometrischer Lastkorrektur. Getrennte Schalenabschnitte nur bei echter Materiallücke.";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Wandstreifen {
    pub a_m: Punkt,
    pub b_m: Punkt,
    pub reference_m: Punkt,
    pub above: bool,
    pub h: Punkt,
    pub normal: Punkt,
    pub balance: ufer::Bezug,
    #[serde(skip)]
    teile: Vec<(usize, f64, f64)>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Kontrolle {
    pub raw: Kraft,
    pub nodal: Option<Kraft>,
    pub correction: Option<Kraft>,
    pub balanced: Option<Kraft>,
    pub difference: Option<Kraft>,
    pub targets: Option<Kraft>,
    pub exceeded: Vec<&'static str>,
    pub open: Option<String>,
}
const Z: Punkt = [0., 0., 1.];
pub(crate) fn zeigen(ui: &mut eframe::egui::Ui, q: &serde_json::Value) {
    use eframe::egui::{Grid, ScrollArea};
    ui.small(METHODE);
    ScrollArea::horizontal()
        .id_salt("Wandschnitt")
        .show(ui, |ui| {
            Grid::new("Ufer").striped(true).show(ui, |ui| {
                for h in [
                    "Wert",
                    "Feld",
                    "Knoten",
                    "Abzug",
                    "Bilanz",
                    "Feld − Bilanz",
                    "Ziel",
                ] {
                    ui.strong(h);
                }
                ui.end_row();
                for (j, k) in KOMPONENTEN.iter().enumerate() {
                    ui.label(format!("{k} {}", if j < 3 { "kN" } else { "kNm" }));
                    for key in [
                        "raw",
                        "nodal",
                        "correction",
                        "balanced",
                        "difference",
                        "targets",
                    ] {
                        ui.label(
                            q[key][j]
                                .as_f64()
                                .map(|x| format!("{x:.4}"))
                                .unwrap_or_else(|| "–".into()),
                        );
                    }
                    ui.end_row();
                }
            });
        });
}
/// Achsen der Schnittlinie sind [Z,−h,n]. N = Fz, Vh = −F2,
/// Qv = F3, Mv = M2, Mt = M1, Mplane = M3.
fn wand([a, b, c, d, e, f]: Kraft) -> Kraft {
    [a, -b, c, e, d, f]
}
impl Wandstreifen {
    fn basis(&self) -> [Punkt; 3] {
        [Z, mal(self.h, -1.), self.normal]
    }
    pub(crate) fn neu(s: &System, m: &Netz, id: &str, a: Punkt, b: Punkt, oben: bool) -> R<Self> {
        let v = Linie {
            name: "Abschnitt der Wand".into(),
            id: id.to_owned(),
            a,
            b,
            positive_seite: oben,
            band: [0.; 2],
            anschluss: false,
            netzkante: false,
            stationen_m: Vec::new(),
        };
        let g = v.geometrie(m)?;
        let h = einheit(minus(b, a));
        let n = kreuz(h, Z);
        if h[2].abs() > 1e-8 || m.rahmen.get(id).is_none_or(|x| norm(minus(n, x[2])) > 1e-7) {
            return Err(
                "Für den Wandschnitt ist eine lotrechte Wand mit x = Z × n erforderlich.".into(),
            );
        }
        let teile = g.teile().collect::<Vec<_>>();
        let breite = teile.iter().map(|(_, von, bis)| bis - von).sum::<f64>();
        if g.bereiche.len() != 1 || (breite - norm(minus(b, a))).abs() > 1e-7 {
            return Err("Unvollständiger Wandstreifen. Öffnungen getrennt erfassen.".into());
        }
        let balance =
            ufer::Bezug::ermitteln(&v, [Z, mal(h, -1.), n], s, m, &AtomicBool::new(false), true)?;
        Ok(Self {
            a_m: a,
            b_m: b,
            reference_m: mitte(a, b),
            above: oben,
            h,
            normal: n,
            balance,
            teile,
        })
    }
    pub(crate) fn vergleichen(&self, s: &System, m: &Netz, f: &Fall, k: usize) -> R<Kontrolle> {
        let basis = self.basis();
        let mut feld = [0.; 6];
        for &(i, a, b) in &self.teile {
            let v = Verlauf::neu(m, f, i)?;
            for (x, w) in [(a, 1.), ((a + b) * 0.5, 4.), (b, 1.)] {
                let p = plus(self.a_m, mal(self.h, x));
                let [kraft, moment] = linie::wirkung(v.achsen, Z, v.bei(p));
                addiere(
                    &mut feld,
                    transport(kraft, moment, [0.; 3]),
                    minus(p, self.reference_m),
                    w * (b - a) / 6.,
                );
            }
        }
        if feld.iter().any(|v| !v.is_finite()) {
            return Err("Nicht endliche Wandschnittgröße.".into());
        }
        let direkt = lokal(feld, basis);
        let mut q = Kontrolle {
            raw: wand(direkt),
            nodal: None,
            correction: None,
            balanced: None,
            difference: None,
            targets: None,
            exceeded: vec![],
            open: self.balance.open.clone(),
        };
        let Some(u) = self.balance.auswerten(
            m,
            f,
            lastgrenze::Faktoren::neu(s, m, k),
            basis,
            self.reference_m,
            direkt,
        )?
        else {
            return Ok(q);
        };
        q.nodal = Some(wand(lokal(u.nodal, basis)));
        let Some(delta) = u.load_correction else {
            return Ok(q);
        };
        q.correction = Some(wand(lokal(delta, basis)));
        let bilanziert = wand(u.local);
        q.balanced = Some(bilanziert);
        let diff = wand(u.stress_minus_local);
        q.difference = Some(diff);
        let groesse = s.schnitte.as_ref().and_then(|p| p.grenzen.as_ref());
        if let Some(g) = groesse {
            g.pruefen()?;
            let grenze: Kraft = std::array::from_fn(|i| {
                g.limit(q.raw[i], bilanziert[i], if i < 3 { "kN" } else { "kNm" })
            });
            q.targets = Some(grenze);
            for j in 0..6 {
                if diff[j].abs() > grenze[j] {
                    q.exceeded.push(KOMPONENTEN[j]);
                }
            }
            if !q.exceeded.is_empty() {
                q.open = Some(format!(
                    "Feld und Bilanz außerhalb der Projektziele · {}",
                    q.exceeded.join(", ")
                ));
            }
        } else if (0..6).any(|j| diff[j].abs() > 1e-8 + 1e-10 * bilanziert[j].abs()) {
            // Nur numerisch gleiche Werte ohne Rundungsrauschen erkennen.
            // Kein selbst gewähltes fachliches Akzeptanzkriterium.
            q.open=Some("Abweichende Schnittwege. Vergleichsziele unter den Kontrollschnitten mit Beleg eintragen.".into());
        }
        Ok(q)
    }
}
