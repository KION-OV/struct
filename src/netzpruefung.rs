//! Netzdiagnose in räumlichen Koordinaten. Alle Höhen und Winkel beziehen sich auf
//! das tatsächliche Dreieck nach Einfügen der Anschlüsse und der Netzverfeinerung.
use crate::{
    fem::{norm, Lauf, Netz, Punkt},
    plan::Plan,
    system::{kreuz, minus, System},
};
use eframe::egui;
use serde::Serialize;

pub(crate) mod kontrolle;
pub(crate) mod lokal;
use std::collections::BTreeMap;

#[derive(Default, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Kennwerte {
    pub triangles: usize,
    other_faces: usize,
    area_m2: f64,
    min_angle_deg: f64,
    max_aspect: f64,
    min_edge_m: f64,
    max_edge_m: f64,
    worst_face: usize,
    smallest_angle_face: usize,
}
/// Dieselben geometrischen Größen für den Netzbericht und jede 3D-Zelle.
/// Winkel in Grad, Formzahl, kürzeste und längste Kante in m, Fläche in m².
pub(crate) fn dreieck(punkte: [Punkt; 3]) -> [f64; 5] {
    let [a, b, c] = punkte;
    let mut l = [norm(minus(a, b)), norm(minus(b, c)), norm(minus(c, a))];
    l.sort_by(f64::total_cmp);
    let doppelt = norm(kreuz(minus(b, a), minus(c, a)));
    let h = l[2].powi(2) / doppelt;
    let winkel = doppelt
        .atan2((l[1].powi(2) + l[2].powi(2) - l[0].powi(2)) * 0.5)
        .to_degrees();
    [winkel, h, l[0], l[2], doppelt / 2.]
}
impl Kennwerte {
    fn zelle(&mut self, i: usize, punkte: [Punkt; 3]) {
        let [winkel, h, kurz, lang, flaeche] = dreieck(punkte);
        if self.triangles == 0 || winkel < self.min_angle_deg {
            self.min_angle_deg = winkel;
            self.smallest_angle_face = i;
        }
        if self.triangles == 0 || h > self.max_aspect {
            self.max_aspect = h;
            self.worst_face = i;
        }
        if self.triangles == 0 || kurz < self.min_edge_m {
            self.min_edge_m = kurz;
        }
        self.max_edge_m = self.max_edge_m.max(lang);
        self.area_m2 += flaeche;
        self.triangles += 1;
    }
    pub fn zeigen(&self, ui: &mut egui::Ui, m: &Netz) {
        if self.triangles == 0 {
            return;
        }
        ui.label(format!(
            "Dreiecke · {} · {:.3} m² · Kanten {:.4} bis {:.4} m",
            self.triangles, self.area_m2, self.min_edge_m, self.max_edge_m
        ));
        ui.label(format!("Kleinster Winkel {:.2}° · größte Formzahl {:.2}",self.min_angle_deg,self.max_aspect)).on_hover_text("Die Formzahl ist das Verhältnis der längsten Kante zur zugehörigen Höhe. Ihre Verteilung ersetzt keinen Konvergenzvergleich.");
        ui.collapsing("Betroffene Elemente", |ui| {
            for (i, name) in [
                (self.smallest_angle_face, "Winkel"),
                (self.worst_face, "Formzahl"),
            ] {
                if let Some((v, _, id)) = m.schalen.get(i) {
                    ui.label(format!("{name} · {id} · Element {i}"));
                    for &k in v {
                        ui.monospace(format!("K{k} · {:.4?} m", m.punkte[k]));
                    }
                }
            }
        });
    }
}
pub fn qualitaet(m: &Netz) -> Kennwerte {
    let mut k = Kennwerte::default();
    for (i, (v, _, _)) in m.schalen.iter().enumerate() {
        if let &[a, b, c] = v.as_slice() {
            k.zelle(i, [a, b, c].map(|i| m.punkte[i]))
        } else {
            k.other_faces += 1;
        }
    }
    k
}
#[derive(Default, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Groesse {
    wert: f64,
    position: Punkt,
    index: usize,
}
impl Groesse {
    fn setze(&mut self, wert: f64, position: Punkt, index: usize) {
        if wert > self.wert {
            *self = Self {
                wert,
                position,
                index,
            };
        }
    }
}
#[derive(Default, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Spitze {
    weg_mm: Groesse,
    senkung_mm: Groesse,
    hauptmoment_knm_m: Groesse,
    querkraft_kn_m: Groesse,
}
impl Spitze {
    fn knoten(&mut self, i: usize, p: Punkt, u: Punkt) {
        self.weg_mm.setze(norm(u), p, i);
        self.senkung_mm.setze((-u[2]).max(0.), p, i);
    }
    fn feld(&mut self, i: usize, p: Punkt, [_, _, _, mx, my, mxy, qx, qy]: [f64; 8]) {
        let haupt = 0.5 * (mx + my).abs() + (0.5 * (mx - my)).hypot(mxy);
        self.hauptmoment_knm_m.setze(haupt, p, i);
        self.querkraft_kn_m.setze(qx.hypot(qy), p, i);
    }
}
fn werte(m: &Netz, f: &crate::fem::Fall, id: Option<&str>) -> Spitze {
    let mut sp = Spitze::default();
    if id.is_none() {
        for (j, (&p, &u)) in m.punkte.iter().zip(&f.u).enumerate() {
            sp.knoten(j, p, u);
        }
    }
    for (i, ((v, _, teil), &q)) in m.schalen.iter().zip(&f.mitte).enumerate() {
        if id.is_some_and(|x| teil != x) {
            continue;
        }
        let mut p = [0.; 3];
        for &k in v {
            if id.is_some() {
                sp.knoten(k, m.punkte[k], f.u[k]);
            }
            for (a, x) in p.iter_mut().zip(m.punkte[k]) {
                *a += x / v.len() as f64;
            }
        }
        sp.feld(i, p, q);
    }
    sp
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Studie {
    basis: String,
    teilung: usize,
    zielweite_m: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    verdichtung: Vec<lokal::Bereich>,
    knoten: usize,
    elemente: usize,
    gesamt: Kennwerte,
    je_fall: BTreeMap<String, Spitze>,
}
impl Studie {
    fn key(s: &System, p: &Plan) -> String {
        let mut basis = s.clone();
        basis.teilung = 0;
        basis.zielweite = None;
        basis.kontrollnetz = None;
        basis.netzfolge = None;
        basis.verdichtung.clear();
        basis.stand(p)
    }
    pub fn neu(s: &System, p: &Plan, m: &Netz, l: &Lauf) -> Self {
        Self {
            basis: Self::key(s, p),
            teilung: s.teilung,
            zielweite_m: s.zielweite,
            verdichtung: s.verdichtung.clone(),
            knoten: m.punkte.len(),
            elemente: m.schalen.len(),
            gesamt: qualitaet(m),
            je_fall: m
                .faelle
                .iter()
                .zip(&l.faelle)
                .map(|(n, f)| (n.clone(), werte(m, f, None)))
                .collect(),
        }
    }
    pub fn aufnehmen(self, liste: &mut Vec<Self>) {
        liste.retain(|v| {
            v.basis != self.basis
                || v.teilung != self.teilung
                || v.zielweite_m != self.zielweite_m
                || v.verdichtung != self.verdichtung
        });
        liste.push(self);
        if liste.len() > 48 {
            liste.remove(0);
        }
    }
}
fn zelle(ui: &mut egui::Ui, a: &Groesse, vorher: Option<f64>, einheit: &str, art: &str) {
    let delta = vorher
        .filter(|v| *v > 1e-10)
        .map(|v| format!(" · {:+.2} %", 100. * (a.wert / v - 1.)))
        .unwrap_or_default();
    let r = ui.label(format!("{:.5} {einheit}{delta}", a.wert));
    if a.wert > 0. {
        r.on_hover_text(format!("{art} {} · {:.4?} m", a.index, a.position));
    }
}
pub fn vergleich(ui: &mut egui::Ui, liste: &[Studie], s: &System, p: &Plan, fall: &str) {
    let id = Studie::key(s, p);
    ui.label(format!(
        "Fall {fall} · Reihenfolge der Läufe · Änderung zum vorherigen Netz"
    ));
    ui.small("Spitzenwerte des Gesamtmodells. Knoten und Elementmitten können zwischen Läufen wechseln. Für die Lage den Zeiger auf einen Wert bewegen.");
    let mut vorher: Option<&Spitze> = None;
    for k in liste.iter().filter(|v| v.basis == id) {
        let Some(a) = k.je_fall.get(fall) else {
            continue;
        };
        let h = k
            .zielweite_m
            .map(|v| format!("Zielweite {v:.3} m"))
            .unwrap_or_else(|| "Grundnetz".into());
        ui.separator();
        ui.strong(format!(
            "{h} · Teilung {} · {} Knoten · {} Flächen",
            k.teilung, k.knoten, k.elemente
        ));
        for b in &k.verdichtung {
            if let Some(z) = b.raumzugabe_m {
                ui.small(format!(
                    "{} · Anschlussraum · {} lokale Halbierungen · {:.3} m Zugabe an allen Seiten",
                    b.id, b.stufen, z
                ));
                if let Some(n) = b.nur_rand_ab {
                    ui.small(format!(
                        "Ab Stufe {n} nur an den Schnittflächen ohne Zugabe."
                    ));
                }
                continue;
            }
            ui.small(format!(
                "{} · {} lokale Halbierungen {}",
                b.id,
                b.stufen,
                b.kreis
                    .as_ref()
                    .map_or("der ganzen Fläche", lokal::Kreis::gebiet)
            ));
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Verschiebungsbetrag");
            zelle(ui, &a.weg_mm, vorher.map(|v| v.weg_mm.wert), "mm", "Knoten");
            ui.label("Senkung");
            zelle(
                ui,
                &a.senkung_mm,
                vorher.map(|v| v.senkung_mm.wert),
                "mm",
                "Knoten",
            );
        });
        if k.elemente != 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label("|Hauptmoment|");
                zelle(
                    ui,
                    &a.hauptmoment_knm_m,
                    vorher.map(|v| v.hauptmoment_knm_m.wert),
                    "kNm/m",
                    "Element",
                );
                ui.label("|Querkraft|");
                zelle(
                    ui,
                    &a.querkraft_kn_m,
                    vorher.map(|v| v.querkraft_kn_m.wert),
                    "kN/m",
                    "Element",
                );
            });
        }
        vorher = Some(a);
    }
    ui.small("Ein stabiler Weg allein belegt keine Konvergenz der inneren Kräfte. Bei starken Abweichungen die Last- und Lagerflächen, einspringende Ecken und Anschlüsse gesondert untersuchen.");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kennwerte_und_hauptmomente() {
        let mut k = Kennwerte::default();
        k.zelle(4, [[0., 0., 1.], [3., 0., 1.], [0., 0., 5.]]);
        assert!((k.min_angle_deg - 36.8698976458).abs() < 1e-8);
        assert!((k.max_aspect - 25. / 12.).abs() < 1e-10);
        assert_eq!(k.area_m2, 6.);
        assert_eq!(k.worst_face, 4);
        let mut sp = Spitze::default();
        sp.feld(7, [1., 0., 0.], [0., 0., 0., -7., -1., 4., 3., -4.]);
        assert_eq!(sp.hauptmoment_knm_m.wert, 9.);
        assert_eq!(sp.querkraft_kn_m.wert, 5.);
    }
}
