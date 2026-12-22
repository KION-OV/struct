//! Auswahl und Vorschau eines bestehenden geometrischen Punkts. Erst beim
//! Übernehmen wird der neue Körper über denselben Entwurf wie beim Zeichnen gesetzt.
use super::*;
#[derive(Default, Clone, Copy, PartialEq)]
enum Umfang {
    #[default]
    Punkt,
    Rand,
    Alles,
}
#[derive(Default)]
pub(super) struct Griff {
    quelle: Option<Körper>,
    ringe: Vec<Vec<Punkt>>,
    punkt: Option<(usize, usize)>,
    umfang: Umfang,
    fehler: String,
}
impl Griff {
    pub(super) fn binden(&mut self, teil: Option<&Körper>, s: &System) -> bool {
        if self.quelle.as_ref() == teil && !self.ringe.is_empty() {
            return false;
        }
        *self = Self::default();
        let Some(t) = teil else {
            self.fehler = "Zuerst ein Bauteil auswählen".into();
            return true;
        };
        if t.planpunkt.is_some()
            || t.bogen.is_some()
            || s.profile.values().any(|profil| profil.ids.contains(&t.id))
        {
            self.fehler = "Gebundene Punkte, Profile und Bögen im Fachformular ändern".into();
            return true;
        }
        let ringe = if t.flaeche {
            crate::polygon::ringe(t)
        } else {
            t.punkte
                .map(|p| vec![p.map(|q| plus(q, t.versatz.unwrap_or_default())).to_vec()])
                .ok_or("Stabachse fehlt".into())
        };
        match ringe {
            Err(e) => self.fehler = e,
            Ok(r) => {
                self.ringe = r;
                self.quelle = Some(t.clone());
            }
        }
        true
    }
    fn ursprung(&self) -> Option<Punkt> {
        let (i, j) = self.punkt?;
        Some(self.ringe[i][j])
    }
    fn position(&self, i: usize, j: usize, delta: Punkt) -> Punkt {
        let q = self.ringe[i][j];
        if self.punkt.is_some_and(|(a, b)| match self.umfang {
            Umfang::Alles => true,
            Umfang::Rand => i == a,
            Umfang::Punkt => i == a && j == b,
        }) {
            plus(q, delta)
        } else {
            q
        }
    }
    pub(super) fn neu(&self, nach: Option<Punkt>) -> Result<Körper, String> {
        let Some(mut t) = self.quelle.clone() else {
            return Err(self.fehler.clone());
        };
        let von = self.ursprung().ok_or("Markierten Eckpunkt anklicken")?;
        let nach = nach.ok_or("Ziel im Modell oder über XYZ setzen")?;
        let delta = minus(nach, von);
        if norm(delta) < 1e-7 {
            return Err("Anderen Zielpunkt wählen".into());
        }
        let mut r: Vec<Vec<_>> = self
            .ringe
            .iter()
            .enumerate()
            .map(|(i, a)| (0..a.len()).map(|j| self.position(i, j, delta)).collect())
            .collect();
        if r.iter()
            .flatten()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > 1e6)
        {
            return Err("Koordinaten in Metern prüfen".into());
        }
        let lokal = |q| minus(q, t.versatz.unwrap_or_default());
        if t.flaeche {
            darstellungsrand(&r)?;
            let i = self.punkt.unwrap().0;
            if self.umfang == Umfang::Alles {
                let schieben = |q: &mut Punkt| *q = plus(*q, delta);
                if let Some(q) = &mut t.punkte {
                    q.iter_mut().for_each(schieben)
                }
                t.kontur.iter_mut().for_each(schieben);
                t.loecher.iter_mut().flatten().for_each(schieben);
                t.aussparungen.iter_mut().flatten().for_each(schieben);
            } else if i == 0 {
                t.kontur = r.remove(0).into_iter().map(lokal).collect();
                t.punkte = None;
            } else {
                // Ein verschobener Rechteck-Eckpunkt kann ein allgemeines
                // Viereck bilden. Die Reihenfolge der Öffnungen bleibt erhalten.
                t.loecher.clear();
                t.aussparungen = r
                    .into_iter()
                    .skip(1)
                    .map(|p| p.into_iter().map(lokal).collect())
                    .collect();
            }
        } else {
            if norm(minus(r[0][0], r[0][1])) < 1e-6 {
                return Err("Stab darf nicht auf einen Punkt schrumpfen".into());
            }
            t.punkte = Some([r[0][0], r[0][1]].map(lokal))
        }
        t.gesperrt = true;
        Ok(t)
    }
    pub(super) fn leiste(
        &mut self,
        ui: &mut Ui,
        punkte: &mut Vec<Punkt>,
        p: &mut Punkt,
        h: &mut f64,
        ebene: usize,
    ) {
        let Some(t) = &self.quelle else { return };
        let mut index = self.punkt;
        let name = |(i, j): (usize, usize)| {
            if !t.flaeche {
                ["Anfang A", "Ende B"][j].to_owned()
            } else if i == 0 {
                format!("Ecke {}", j + 1)
            } else {
                format!("Öffnung {i} · Ecke {}", j + 1)
            }
        };
        ComboBox::from_id_salt("Bezugspunkt")
            .selected_text(index.map_or("Punkt wählen".into(), name))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut index, None, "Im Modell wählen");
                for (i, r) in self.ringe.iter().enumerate() {
                    for j in 0..r.len() {
                        ui.selectable_value(&mut index, Some((i, j)), name((i, j)));
                    }
                }
            });
        if index != self.punkt {
            self.punkt = index;
            punkte.clear();
            if let Some(q) = self.ursprung() {
                *p = q;
                *h = q[ebene]
            }
        }
        ui.selectable_value(&mut self.umfang, Umfang::Punkt, "Ecke");
        if t.flaeche {
            ui.selectable_value(
                &mut self.umfang,
                Umfang::Rand,
                if self.punkt.is_some_and(|(i, _)| i > 0) {
                    "Öffnung"
                } else {
                    "Außenrand"
                },
            );
        }
        ui.selectable_value(&mut self.umfang, Umfang::Alles, "Ganzes Bauteil");
        ui.small("Lager und Lastorte bleiben fest").on_hover_text(
            "Nach der Änderung Anschlüsse, Öffnungen und lokale Achsen im Gesamtmodell prüfen.",
        );
        if let Some((von, &nach)) = self.ursprung().zip(punkte.last()) {
            ui.small(format!("Δ {}", ort(minus(nach, von))));
        }
    }
    pub(super) fn marken(
        &mut self,
        p: &Painter,
        at: impl Fn(Punkt) -> Pos2,
        mouse: Option<Pos2>,
        click: bool,
        ebene: usize,
        h: &mut f64,
        q: &mut Punkt,
    ) -> bool {
        let mut nah = None;
        let mut radius = 11.;
        for (i, r) in self.ringe.iter().enumerate() {
            for (j, &a) in r.iter().enumerate() {
                let b = at(a);
                let aktiv = self.punkt == Some((i, j));
                p.circle_filled(
                    b,
                    if aktiv { 5.5 } else { 4. },
                    if aktiv { TEAL } else { WHITE },
                );
                p.circle_stroke(b, 4., Stroke::new(1.5_f32, INK));
                if let Some(m) = mouse {
                    if m.distance(b) < radius {
                        radius = m.distance(b);
                        nah = Some((i, j))
                    }
                }
            }
        }
        if self.punkt.is_some() {
            return false;
        }
        if let Some((i, j)) = nah {
            let start = self.ringe[i][j];
            p.circle_stroke(at(start), 8., Stroke::new(2_f32, TEAL));
            if click {
                self.punkt = Some((i, j));
                *q = start;
                *h = start[ebene];
            }
        }
        true
    }
    pub(super) fn vorschau(&self, p: &Painter, at: impl Fn(Punkt) -> Pos2, nach: Punkt) {
        let Some(von) = self.ursprung() else { return };
        let delta = minus(nach, von);
        let linie = |x, y, d| {
            p.line_segment([at(x), at(y)], Stroke::new(d, TEAL));
        };
        linie(von, nach, 1_f32);
        for (i, r) in self.ringe.iter().enumerate() {
            for j in 0..if r.len() == 2 { 1 } else { r.len() } {
                let b = (j + 1) % r.len();
                let a = self.position(i, j, delta);
                let z = self.position(i, b, delta);
                if a != r[j] || z != r[b] {
                    linie(a, z, 2.4_f32)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versetzte_oeffnung_und_ecke_belassen_original_und_exzentrizitaet() {
        let t = Körper {
            id: "F-1".into(),
            flaeche: true,
            rolle: Rolle::Tragend,
            punkte: Some([[0., 0., 0.], [8., 4., 0.]]),
            versatz: Some([0., 0., 0.15]),
            loecher: vec![[[1., 1., 0.], [2., 2., 0.]]],
            ..Default::default()
        };
        let mut g = Griff::default();
        assert!(g.binden(Some(&t), &System::quelle(&Plan::neu())));
        g.punkt = Some((1, 0));
        g.umfang = Umfang::Rand;
        assert!(g.neu(Some([-0.5, 1., 0.15])).is_err());
        let a = g.neu(Some([3., 1., 0.15])).unwrap();
        assert!(a.gesperrt);
        assert!(a.loecher.is_empty());
        assert_eq!(a.aussparungen[0][0], [3., 1., 0.]);
        assert_eq!(a.aussparungen[0][2], [4., 2., 0.]);
        g.punkt = Some((0, 0));
        g.umfang = Umfang::Punkt;
        assert!(g.neu(Some([-1., 0., 1.15])).is_err());
        let b = g.neu(Some([-1., 0., 0.15])).unwrap();
        assert_eq!(b.kontur[0], [-1., 0., 0.]);
        assert_eq!(b.loecher, t.loecher);
        assert_eq!(t.loecher[0][0], [1., 1., 0.]);
        assert_eq!(t.versatz, b.versatz);
    }
}
