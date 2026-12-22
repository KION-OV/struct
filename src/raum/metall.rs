//! Anbau an die Achse des Gesamtmodells. Werkmaße in mm, Ortsvektoren in m.
//! Adapter liefern ausschließlich Geometrie aus der Eingabe. Über Nachweise
//! entscheidet weiterhin der vollständige Lauf der jeweiligen Fachseite.
use super::*;

#[derive(Clone, Copy)]
pub(crate) struct Rahmen {
    pub o: Punkt,
    pub u: Punkt,
    pub v: Punkt,
    pub n: Punkt,
}
impl Rahmen {
    pub(crate) fn ort(self, [u, v, w]: Punkt) -> Punkt {
        plus(
            self.o,
            mal(
                plus(plus(mal(self.u, u), mal(self.v, v)), mal(self.n, w)),
                0.001,
            ),
        )
    }
    pub(crate) fn ab(self, p: Punkt) -> Self {
        Self {
            o: self.ort(p),
            ..self
        }
    }
    pub(crate) fn stab(t: &Körper, ende_b: bool) -> Result<Self, String> {
        let [a, b] = t.punkte.ok_or("Stabachse fehlt")?;
        if t.bogen.is_some() || t.flaeche || norm(minus(b, a)) < 1e-6 {
            return Err("Eine gerade Stabachse zuordnen".into());
        }
        let [x, y, z] = crate::stabschnitt::achsen(minus(b, a));
        let o = plus(if ende_b { b } else { a }, t.versatz.unwrap_or_default());
        Ok(Self {
            o,
            u: x,
            v: y,
            n: z,
        })
    }
}
#[derive(Default)]
pub(crate) struct Bauteile {
    pub platten: Vec<Platte>,
    pub stifte: Vec<(String, Punkt, Punkt, f64)>,
    pub naehte: Vec<(String, Punkt, Punkt, f64)>,
    pub hinweise: Vec<String>,
}
pub(crate) struct Platte {
    pub name: String,
    pub rahmen: Rahmen,
    pub mass: Punkt,
    pub bohrungen: Vec<[f64; 3]>,
    pub farbe: Rgb,
}
impl Platte {
    // Konturen auf beiden Seiten triangulieren. Ungültige Lochbilder nie an
    // den Triangulator geben oder aus dem Raster erratene Randlöcher zeigen.
    fn gitter(&self) -> Result<(Vec<Vec<[f64; 2]>>, Vec<usize>), String> {
        let [a, b, h] = self.mass;
        if self.mass.iter().any(|d| !(0.001..=1e6).contains(d)) {
            return Err("Blech- oder Bauteilmaße fehlen".into());
        }
        let (x, y) = (a / 2., b / 2.);
        let mut konturen = vec![vec![[-x, -y], [x, -y], [x, y], [-x, y]]];
        let mut loecher = Vec::new();
        let mut n = 4;
        for (i, &[u, v, d]) in self.bohrungen.iter().enumerate() {
            let r = d / 2.;
            if !(0.05..=x.min(y)).contains(&r)
                || u.abs() + r >= x
                || v.abs() + r >= y
                || self.bohrungen[..i]
                    .iter()
                    .any(|[z, w, q]| (z - u).hypot(w - v) <= r + q * 0.5)
            {
                return Err("Lochdurchmesser, Rand oder überlappende Bohrungen prüfen".into());
            }
            loecher.push(n);
            konturen.push(
                (0..16)
                    .map(|j| {
                        let (s, c) = (std::f64::consts::TAU * j as f64 / 16.).sin_cos();
                        [u + r * c, v - r * s]
                    })
                    .collect(),
            );
            n += 16;
        }
        let coords: Vec<_> = konturen.iter().flatten().flatten().copied().collect();
        let f = earcutr::earcut(&coords, &loecher, 2)
            .map_err(|_| format!("Lochbild für {h:.1} mm Dicke nicht darstellbar"))?;
        Ok((konturen, f))
    }
    fn zeichnen(&self, z: &mut Szene, id: u32, draht: bool) -> Result<(), String> {
        let (ringe, ix) = self.gitter()?;
        let p = |[x, y]: [f64; 2], f: f64| self.rahmen.ort([x, y, f * self.mass[2] * 0.5]);
        for (i, r) in ringe.iter().enumerate() {
            for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
                let (u, v, s, t) = (p(*a, -1.), p(*b, -1.), p(*b, 1.), p(*a, 1.));
                if !draht {
                    z.vier(
                        [u, v, s, t],
                        if i == 0 {
                            self.farbe
                        } else {
                            mix(self.farbe, szene::DUNKEL, 0.5)
                        },
                        id,
                    )
                }
                z.linie(u, v, szene::DUNKEL, id, 1.);
                z.linie(t, s, szene::DUNKEL, id, 1.);
                if i == 0 {
                    z.linie(u, t, szene::DUNKEL, id, 1.)
                }
            }
        }
        if !draht {
            let alle: Vec<_> = ringe.into_iter().flatten().collect();
            for tri in ix.chunks_exact(3) {
                for f in [-1., 1.] {
                    let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| p(alle[i], f));
                    z.flaechen
                        .push((if f < 0. { [b, a, c] } else { [a, b, c] }, self.farbe, id));
                }
            }
        }
        Ok(())
    }
}
impl Szene {
    fn montieren(
        &mut self,
        k: &Raum,
        id: &str,
        seite: usize,
        index: usize,
        b: Result<Bauteile, String>,
    ) {
        let opt = &k.details.optionen;
        let b = match b {
            Ok(x) => x,
            Err(e) => {
                self.offen.push(format!("{id} · {e}"));
                return;
            }
        };
        self.offen
            .extend(b.hinweise.into_iter().map(|e| format!("{id} · {e}")));
        for p in b.platten {
            let [x, y, h] = p.mass;
            let info = format!(
                "{} · {}\n{:.1} × {:.1} × {:.1} mm · {} Bohrungen\nMitte {}",
                id,
                p.name,
                x,
                y,
                h,
                p.bohrungen.len(),
                ort(p.rahmen.o)
            );
            let hit = self.detail(id, info, seite, index);
            if let Err(e) = p.zeichnen(self, hit, opt.durchsichtig) {
                self.offen.push(format!("{id} · {} · {e}", p.name))
            }
        }
        if !opt.stifte_aus {
            for (name, a, c, d) in b.stifte {
                let hit = self.detail(
                    id,
                    format!("{id} · {name}\nØ {d:.1} mm · {} → {}", ort(a), ort(c)),
                    seite,
                    index,
                );
                self.rohr3d(a, c, d, [26, 100, 122], hit);
            }
        }
        for (name, a, c, breite) in b.naehte {
            let hit = self.detail(
                id,
                format!("{id} · {name}\n{} → {}", ort(a), ort(c)),
                seite,
                index,
            );
            if breite > 0. {
                self.rohr3d(a, c, breite, [228, 130, 38], hit)
            }
            self.linie(a, c, [214, 104, 30], hit, 2.);
        }
    }
    pub(super) fn stahlwerk(&mut self, k: &Raum, d: &Daten, wahl: Option<&str>) {
        let Some(s) = d.stand else { return };
        let stab = |id: &str| d.system.teile.iter().find(|t| t.id == id);
        for (i, (name, v)) in s.stahlanschluss.iter().enumerate() {
            let Some(t) = stab(&v.bauteil) else {
                self.offen.push(format!("{name} · Stab fehlt"));
                continue;
            };
            if k.sichtbar(t, wahl) {
                self.montieren(k, &t.id, 16, i, v.detail3d(t))
            }
        }
        if let Some(q) = &s.stuetzenfuss {
            for (i, (id, v)) in q.stuetzen.iter().enumerate() {
                let Some(t) = stab(id) else {
                    self.offen.push(format!("{id} · Stütze fehlt"));
                    continue;
                };
                if k.sichtbar(t, wahl) {
                    self.montieren(k, id, 26, i, v.detail3d(t))
                }
            }
        }
    }
    pub(super) fn holzanschluesse(&mut self, k: &Raum, d: &Daten, wahl: Option<&str>) {
        let Some(s) = d.stand else { return };
        if k.details.optionen.gruppe.is_some() {
            return;
        }
        for (i, (name, v)) in s.holzanschluss.iter().enumerate() {
            let Some(t) = d.system.teile.iter().find(|t| t.id == v.stabkennung()) else {
                self.offen.push(format!("{name} · Holzstab fehlt"));
                continue;
            };
            if k.sichtbar(t, wahl) {
                self.montieren(k, &t.id, 11, i, v.detail3d(t))
            }
        }
        if let Some(q) = &s.holzdetails {
            for t in &d.system.teile {
                if k.sichtbar(t, wahl) {
                    if let Some(x) = q.detail3d(t) {
                        self.montieren(k, &t.id, 20, 0, x)
                    }
                }
            }
        }
    }
}
