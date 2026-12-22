//! Nachweisgeometrie auf den eingegebenen Sohl- und Pfahlkopfkoordinaten.
//! Diese Körper sind kein zweiter Steifigkeits- oder Lastansatz.
use super::*;

fn gueltig(p: Punkt) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() <= 1e6)
}
pub(in crate::raum) fn platte(z: &mut Szene, o: Punkt, [x, y, h]: Punkt, w: f64, key: u32, c: Rgb) {
    if !gueltig(o) || !gueltig([x, y, h]) || x <= 0. || y <= 0. || h <= 0. || !w.is_finite() {
        z.offen
            .push("Sohlpunkt, Drehung oder Abmessungen ergänzen".into());
        return;
    }
    let (s, k) = w.to_radians().sin_cos();
    let unten = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]].map(|[a, b]| {
        plus(
            o,
            [
                (a * k * x - b * s * y) * 0.5,
                (a * s * x + b * k * y) * 0.5,
                0.,
            ],
        )
    });
    let oben = unten.map(|p| plus(p, [0., 0., h]));
    z.vier(unten, c, key);
    z.vier(oben, c, key);
    for j in 0..4 {
        let k = (j + 1) % 4;
        z.vier([unten[j], unten[k], oben[k], oben[j]], c, key);
        for (u, v) in [
            (unten[j], unten[k]),
            (oben[j], oben[k]),
            (unten[j], oben[j]),
        ] {
            z.linie(u, v, szene::DUNKEL, key, 1.);
        }
    }
}
impl Karte {
    pub fn zusatz(&self, id: &str) -> bool {
        matches!(self.fach, 9 | 24 | 28)
            && self
                .daten
                .as_ref()
                .is_some_and(|b| b.teile.contains_key(id))
    }
    pub fn grund(&self, z: &mut Szene, d: &Daten, k: &Raum) {
        let Some(s) = d.stand else { return };
        if !matches!(self.fach, 9 | 24 | 28) {
            return;
        }
        let mut zeige = |i: usize, id: &str, o: Punkt, b: Punkt, w: f64| {
            let fach = ergebnis::fuss(self.fach, i, id);
            if !gueltig(o) || k.sicht.aus.contains(&fach) {
                return;
            }
            if s.system.teile.iter().any(|t| t.id == fach) {
                z.offen.push(format!(
                    "{fach} · Namenskonflikt zwischen Gründung und Tragwerk"
                ));
                return;
            }
            let (c, info) = self.info(&fach);
            let key = z.teil(
                &fach,
                format!(
                    "{fach} · {}\n{info}\nFachgeometrie · kein zusätzliches FE-Element",
                    ort(o)
                ),
                None,
            );
            platte(z, o, b, w, key, c);
            z.namen.push((o, fach.clone()));
            if self.fach != 28 {
                return;
            }
            let Some(g) = s.pfahlgruppe.as_ref().and_then(|e| e.gruppen.get(i)) else {
                return;
            };
            for p in &g.pfaehle {
                let [x, y] = p.xy;
                let typ = g
                    .typen
                    .iter()
                    .filter(|t| !t.name.is_empty() && t.name == p.typ)
                    .collect::<Vec<_>>();
                let [t] = typ.as_slice() else {
                    z.offen.push(format!("{} · Pfahltyp nicht eindeutig", p.id));
                    continue;
                };
                if !gueltig([x, y, t.l]) || !(0. < t.d && t.d <= 100. && t.l > 0.) {
                    z.offen.push(format!("{} · Pfahlgeometrie prüfen", p.id));
                    continue;
                }
                let oben = plus(o, [x, y, 0.]);
                let unten = plus(oben, [0., 0., -t.l]);
                let nr = z.teil(
                    &fach,
                    format!(
                        "{fach} · Pfahl {} · {}\nØ {:.3} m · L {:.3} m · Kopf {}\nGruppe · {info}",
                        p.id,
                        t.name,
                        t.d,
                        t.l,
                        ort(oben)
                    ),
                    None,
                );
                let kreis = |j| {
                    let (s, c) = (std::f64::consts::TAU * j as f64 / 16.).sin_cos();
                    [0.5 * t.d * c, 0.5 * t.d * s, 0.]
                };
                for a in 0..16 {
                    let u = kreis(a);
                    let v = kreis(a + 1);
                    z.vier(
                        [plus(oben, u), plus(oben, v), plus(unten, v), plus(unten, u)],
                        c,
                        nr,
                    );
                    for q in [oben, unten] {
                        z.flaechen.push(([q, plus(q, u), plus(q, v)], c, nr));
                        z.linie(plus(q, u), plus(q, v), szene::DUNKEL, nr, 0.75);
                    }
                }
            }
        };
        if self.fach == 28 {
            if let Some(e) = &s.pfahlgruppe {
                for (i, t) in e.gruppen.iter().enumerate() {
                    zeige(i, &t.id, t.ort, t.platte, 0.)
                }
            }
        } else if let Some(e) = &s.gruendung {
            for (i, t) in e.fundamente.iter().enumerate() {
                zeige(i, &t.id, t.ort, [t.bx, t.by, t.dicke], t.winkel)
            }
        }
    }
}
