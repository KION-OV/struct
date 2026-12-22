//! Offene Bügelachse mit tangentialen Endhaken. Alle Maße beziehen sich
//! auf die Stabmitte. Die Länge wird analytisch aus Geraden und Bögen gebildet.
use crate::fach::Vorgabe;
use eframe::egui::{DragValue, Ui};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2 as Q, PI, TAU};
type Punkt = [f64; 2];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Haken {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub seitlich: bool,
    pub unten: bool,
    pub abstand: i32,
    // Je Ende Winkel in Grad, Achsradius und gerade Länge in mm
    pub links: [i32; 3],
    pub rechts: [i32; 3],
}
impl Haken {
    pub fn typ(&self) -> &'static str {
        match (self.links[0], self.rechts[0]) {
            (90, 90) => "Winkelpaar",
            (135, 135) => "Hakenpaar",
            (180, 180) => "Schlaufenpaar",
            (a, b) if a != b => "Mischschluss",
            _ => "Doppelhaken",
        }
    }
    pub fn lage(&self) -> &'static str {
        match (self.seitlich, self.unten) {
            (false, false) => "oben",
            (false, true) => "unten",
            (true, false) => "links",
            (true, true) => "rechts",
        }
    }
    pub fn namen(&self) -> [&'static str; 2] {
        if self.seitlich {
            ["oben", "unten"]
        } else {
            ["links", "rechts"]
        }
    }
}
pub fn eingabe(ui: &mut Ui, wert: &mut Option<Haken>) {
    let mut aktiv = wert.is_some();
    if ui
        .checkbox(&mut aktiv, "Endhaken geometrisch festlegen")
        .changed()
    {
        *wert = aktiv.then(Haken::default)
    }
    if let Some(h) = wert {
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Oben", "Unten", "Links", "Rechts"].iter().enumerate() {
                if ui
                    .selectable_label(h.seitlich == (i >= 2) && h.unten == (i % 2 == 1), *name)
                    .clicked()
                {
                    h.seitlich = i >= 2;
                    h.unten = i % 2 == 1;
                }
            }
            ui.label("Abstand der Bogenanfänge");
            ui.add(DragValue::new(&mut h.abstand).suffix(" mm"));
        });
        let [a, b] = h.namen();
        for (seite, werte) in [(a, &mut h.links), (b, &mut h.rechts)] {
            ui.horizontal_wrapped(|ui| {
                ui.label(seite);
                for (n, t) in werte
                    .iter_mut()
                    .zip(["Winkel", "Achsradius", "Gerades Ende"])
                {
                    ui.label(t);
                    ui.add(DragValue::new(n).suffix(if t == "Winkel" { "°" } else { " mm" }));
                }
            });
        }
        ui.label(format!(
            "{} · Schluss {} · {}° und {}°",
            h.typ(),
            h.lage(),
            h.links[0],
            h.rechts[0]
        ));
        ui.label("Beide Enden biegen zur Innenseite. Die tatsächliche Achslänge ersetzt die pauschale Zugabe.");
    }
}
#[derive(Clone, Copy, Serialize)]
pub enum Teil {
    Linie(Punkt, Punkt),
    Bogen {
        zentrum: Punkt,
        r: f64,
        start: f64,
        winkel: f64,
    },
}
fn punkt([x, y]: Punkt, r: f64, a: f64) -> Punkt {
    [x + r * a.cos(), y + r * a.sin()]
}
fn dist(a: Punkt, b: Punkt) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
impl Teil {
    pub(crate) fn pos(self, t: f64) -> Punkt {
        match self {
            Self::Linie(a, b) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
            Self::Bogen {
                zentrum,
                r,
                start,
                winkel,
            } => punkt(zentrum, r, start + t * winkel),
        }
    }
    fn abstand(self, p: Punkt) -> f64 {
        match self {
            Self::Linie(a, b) => {
                let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
                let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-12);
                dist(p, self.pos(t.clamp(0., 1.)))
            }
            Self::Bogen {
                zentrum: c,
                r,
                start,
                winkel,
            } => {
                let a = (p[1] - c[1]).atan2(p[0] - c[0]);
                if ((a - start) * winkel.signum()).rem_euclid(TAU) <= winkel.abs() {
                    (dist(p, c) - r).abs()
                } else {
                    dist(p, self.pos(0.)).min(dist(p, self.pos(1.)))
                }
            }
        }
    }
}
#[derive(Serialize)]
pub struct Kurve {
    pub teile: Vec<Teil>,
    pub gerade_mm: f64,
    pub bogen_mm: f64,
}
impl Kurve {
    pub fn laenge(&self) -> f64 {
        self.gerade_mm + self.bogen_mm
    }
    pub fn abstand(&self, p: Punkt) -> f64 {
        self.teile
            .iter()
            .map(|t| t.abstand(p))
            .fold(f64::INFINITY, f64::min)
    }
    pub fn punkte(&self) -> Vec<Punkt> {
        let mut out = vec![self.teile[0].pos(0.)];
        for &t in &self.teile {
            let n = match t {
                Teil::Linie(..) => 1,
                Teil::Bogen { winkel, .. } => (winkel.abs() * 12.).ceil() as usize,
            };
            for i in 1..=n {
                out.push(t.pos(i as f64 / n as f64))
            }
        }
        out
    }
    pub fn svg(&self) -> String {
        use std::fmt::Write;
        let [x, y] = self.teile[0].pos(0.);
        let mut out = format!("M{x:.5} {y:.5}");
        for &t in &self.teile {
            let [u, v] = t.pos(1.);
            match t {
                Teil::Linie(..) => write!(out, " L{u:.5} {v:.5}"),
                Teil::Bogen { r, winkel, .. } => {
                    write!(out, " A{r} {r} 0 0 {} {u:.5} {v:.5}", u8::from(winkel > 0.))
                }
            }
            .unwrap()
        }
        out
    }
}
impl Vorgabe {
    pub fn kurve(&self, rect: [f32; 4]) -> Result<Kurve, String> {
        use Teil::*;
        let h = self.haken.as_ref().ok_or("Hakenführung fehlt.")?;
        if h.seitlich {
            let mut v = self.clone();
            v.haken.as_mut().unwrap().seitlich = false;
            let mut k = v.kurve([rect[1], rect[0], rect[3], rect[2]])?;
            for e in &mut k.teile {
                match e {
                    Linie(a, b) => {
                        a.swap(0, 1);
                        b.swap(0, 1)
                    }
                    Bogen {
                        zentrum,
                        start,
                        winkel,
                        ..
                    } => {
                        zentrum.swap(0, 1);
                        *start = Q - *start;
                        *winkel = -*winkel
                    }
                }
            }
            return Ok(k);
        }
        let [l, t, b, u] = rect.map(f64::from);
        let d = self.diameter as f64;
        let r = self.radius.ok_or("Biegeachsenradius fehlt.")? as f64;
        let gap = h.abstand as f64;
        let mx = (l + b) / 2.;
        let x = mx - gap / 2.;
        let y = mx + gap / 2.;
        if gap <= 0. || x < l + r || y > b - r || r <= d / 2. || u - t < 2. * r {
            return Err("Bogenanfänge passen nicht zwischen die Eckradien.".into());
        }
        let ende = |[grad, radius, len]: [i32; 3],
                    sx: f64,
                    cx: f64|
         -> Result<(Teil, Punkt, Punkt), String> {
            let radius = radius as f64;
            if !(90..=180).contains(&grad) || radius <= d / 2. || len <= 0 {
                return Err("Je Haken 90–180°, Achsradius größer als halber Ø und positive Endlänge angeben.".into());
            }
            let a = (grad as f64).to_radians();
            let c = [cx, t + radius];
            let p = punkt(c, radius, -Q + sx * a);
            let q = [
                p[0] + sx * a.cos() * len as f64,
                p[1] + a.sin() * len as f64,
            ];
            if radius + d / 2. > gap / 2.
                || q[0] < l + d
                || q[0] > b - d
                || q[1] > u - d
                || q[1] < t + d
            {
                return Err(
                    "Haken überlappt den gegenüberliegenden Haken oder einen Bügelschenkel.".into(),
                );
            }
            let arc = if sx > 0. {
                Bogen {
                    zentrum: c,
                    r: radius,
                    start: -Q + a,
                    winkel: -a,
                }
            } else {
                Bogen {
                    zentrum: c,
                    r: radius,
                    start: -Q,
                    winkel: -a,
                }
            };
            Ok((arc, p, q))
        };
        let (links, p1, q1) = ende(h.links, 1., x)?;
        let (rechts, p2, q2) = ende(h.rechts, -1., y)?;
        let mut teile = vec![Linie(q1, p1), links, Linie([x, t], [l + r, t])];
        for (c, start, to) in [
            ([l + r, t + r], -Q, [l, u - r]),
            ([l + r, u - r], PI, [b - r, u]),
            ([b - r, u - r], Q, [b, t + r]),
            ([b - r, t + r], 0., [y, t]),
        ] {
            let arc = Bogen {
                zentrum: c,
                r,
                start,
                winkel: -Q,
            };
            teile.extend([arc, Linie(arc.pos(1.), to)]);
        }
        teile.extend([rechts, Linie(p2, q2)]);
        for q in [q1, q2] {
            if teile[2..11].iter().any(|a| a.abstand(q) < d - 1e-6) {
                return Err("Hakenende berührt einen Eckbogen oder Schenkel.".into());
            }
        }
        let mut gerade_mm = 0.;
        let mut bogen_mm = 0.;
        for el in &mut teile {
            match el {
                Linie(a, b) => {
                    gerade_mm += dist(*a, *b);
                    if h.unten {
                        a[1] = t + u - a[1];
                        b[1] = t + u - b[1]
                    }
                }
                Bogen {
                    zentrum,
                    r,
                    start,
                    winkel,
                } => {
                    bogen_mm += *r * winkel.abs();
                    if h.unten {
                        zentrum[1] = t + u - zentrum[1];
                        *start = -*start;
                        *winkel = -*winkel
                    }
                }
            }
        }
        Ok(Kurve {
            teile,
            gerade_mm,
            bogen_mm,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn seitliche_schliessung() {
        let mut f = crate::fach::Fach::beispiel().feld.unwrap().eingabe;
        f.haken = Some(super::Haken {
            abstand: 70,
            links: [90, 25, 60],
            rechts: [135, 25, 60],
            ..Default::default()
        });
        let a = f.kurve([30., 40., 270., 510.]).unwrap();
        let h = f.haken.as_mut().unwrap();
        h.seitlich = true;
        assert_eq!(h.typ(), "Mischschluss");
        let b = f.kurve([40., 30., 510., 270.]).unwrap();
        assert!((a.laenge() - b.laenge()).abs() < 1e-8);
        for [x, y] in a.punkte() {
            assert!(b.abstand([y, x]) < 1e-6);
        }
    }
}
