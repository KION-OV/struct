//! Lagebezug ausschließlich aus den Fachformularen. Punktuelle Bodenprofile
//! werden geschnitten an der Sohle dargestellt, nicht über das Grundstück
//! fortgeschrieben. Grundwasserhöhen sind Weltkoten in m.
use super::*;
use fachwerte::geometrie::platte;
const BODEN: [Rgb; 5] = [
    [185, 133, 78],
    [210, 173, 110],
    [132, 115, 93],
    [173, 146, 115],
    [138, 148, 142],
];
const WASSER: Rgb = [28, 143, 194];
fn ok(p: Punkt) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() < 1e6)
}
impl Szene {
    fn profilfeld(&mut self, q: [Punkt; 4], c: Rgb, nr: u32, offen: bool) {
        if !q.iter().copied().all(ok) {
            return;
        }
        if !offen {
            self.vier(q, c, nr)
        }
        for i in 0..4 {
            self.linie(q[i], q[(i + 1) % 4], mix(c, szene::DUNKEL, 0.3), nr, 1.3)
        }
        if c == WASSER {
            for j in 1..10 {
                let s = j as f64 / 10.;
                let teil = |a, b| plus(a, mal(minus(b, a), s));
                self.linie(teil(q[0], q[1]), teil(q[3], q[2]), WASSER, nr, 1.);
            }
        }
    }
    fn lagerorte(&mut self, o: Punkt, nr: u32, punkte: &std::collections::BTreeMap<usize, Punkt>) {
        for (&j, &p) in punkte.iter().filter(|(_, p)| ok(**p)) {
            self.linie(o, p, szene::PETROL, nr, 1.25);
            self.beschriftung.push((p, format!("Knoten {}", j + 1), nr));
            self.fang.push(p)
        }
    }
    pub(super) fn baugrund(&mut self, k: &Raum, d: &Daten, wahl: Option<&str>) {
        let Some(s) = d.stand else { return };
        let opt = &k.details.optionen;
        if let Some(w) = &d.system.stuetzwand {
            match w.detailbild(d.system, opt.erddruck.as_deref()) {
                Ok(b) => {
                    let sichtbar = |name: &str| {
                        d.system
                            .teile
                            .iter()
                            .find(|t| t.id == name)
                            .is_some_and(|t| k.sichtbar(t, wahl))
                    };
                    if sichtbar(&b.wand) || sichtbar(&b.sohle) {
                        let name = if sichtbar(&b.wand) { &b.wand } else { &b.sohle };
                        if !opt.schichten_aus {
                            for (i, (q, info)) in b.schichten.into_iter().enumerate() {
                                let nr = self.detail(name, format!("Stützwand · {info}"), 32, 0);
                                self.profilfeld(q, BODEN[i % BODEN.len()], nr, opt.durchsichtig)
                            }
                        }
                        if !opt.wasser_aus {
                            for (q, info) in b.wasser {
                                let nr = self.detail(name, format!("Stützwand · {info}"), 32, 0);
                                self.profilfeld(q, WASSER, nr, true)
                            }
                        }
                        for (id, info, p, v) in b.last {
                            if !sichtbar(&id) {
                                continue;
                            }
                            let nr = self.detail(&id, info, 32, 0);
                            for t in [0., 0.5, 1.] {
                                let teil = |[a, b]: [Punkt; 2]| plus(a, mal(minus(b, a), t));
                                if norm(teil(v)) > 1e-8 {
                                    self.marke(teil(p), nr, Some(teil(v)), [190, 83, 56], "F")
                                }
                            }
                        }
                    }
                }
                Err(e) => self.offen.push(format!("Stützwand · {e}")),
            }
        }
        // Fundamente sind zusätzliche Nachweisobjekte ohne erfundene PLAN-ID.
        if k.solo || !k.filter.is_empty() {
            return;
        }
        if let Some(g) = &s.gruendung {
            for (i, f) in g.fundamente.iter().enumerate() {
                if !ok(f.ort)
                    || !ok([f.bx, f.by, f.dicke])
                    || f.bx <= 0.
                    || f.by <= 0.
                    || f.dicke <= 0.
                    || !f.winkel.is_finite()
                {
                    self.offen.push(format!(
                        "{} · Sohle, Drehung oder Abmessungen ergänzen",
                        f.id
                    ));
                    continue;
                }
                let nr = self.detail(
                    "",
                    format!(
                        "{} · Fundament {}\n{:.3} × {:.3} × {:.3} m · {:.1}°\n{} · {} Lagerknoten",
                        f.id,
                        i + 1,
                        f.bx,
                        f.by,
                        f.dicke,
                        f.winkel,
                        ort(f.ort),
                        f.knoten.len()
                    ),
                    9,
                    i,
                );
                self.obj[nr as usize - 1].fach_id = Some(format!("Fundament/{}", f.id));
                let start = self.flaechen.len();
                platte(
                    self,
                    f.ort,
                    [f.bx, f.by, f.dicke],
                    f.winkel,
                    nr,
                    [116, 154, 158],
                );
                if opt.durchsichtig {
                    self.flaechen.truncate(start)
                }
                self.namen.push((f.ort, f.id.clone()));
                self.lagerorte(f.ort, nr, &f.knoten);
                let Some(b) = &s.baugrund else { continue };
                let (sn, c) = f.winkel.to_radians().sin_cos();
                let ort = |x: f64, y: f64, z: f64| {
                    [f.ort[0] + x * c - y * sn, f.ort[1] + x * sn + y * c, z]
                };
                let (x, y) = (f.bx * 0.5, f.by * 0.5);
                let mut z = f.ort[2];
                if !opt.schichten_aus {
                    for (j, a) in b.schichten.iter().enumerate() {
                        if !(0.001..=1e5).contains(&a.dicke) {
                            self.offen.push(format!(
                                "{} · Schicht {} · Mächtigkeit fehlt, Verlauf unterhalb offen",
                                f.id,
                                j + 1
                            ));
                            break;
                        }
                        let unten = z - a.dicke;
                        let nr=self.detail("",format!("{} · Schicht {} · {}\nProfil ab Sohle · z {:+.3} bis {:+.3} m · {:.3} m\n{}",f.id,j+1,a.name,z,unten,a.dicke,a.quelle),24,j);
                        self.obj[nr as usize - 1].fach_id =
                            Some(format!("Fundament/{}/Boden/{}-{}", f.id, j + 1, a.name));
                        let q = [
                            ort(-x, 0., z),
                            ort(x, 0., z),
                            ort(x, 0., unten),
                            ort(-x, 0., unten),
                        ];
                        self.profilfeld(q, BODEN[j % BODEN.len()], nr, opt.durchsichtig);
                        self.beschriftung
                            .push((ort(x, 0., (z + unten) / 2.), a.name.clone(), nr));
                        z = unten;
                    }
                }
                if !opt.wasser_aus {
                    if let Some(w) = b.wasser.get(opt.pegel) {
                        for (zeige, kote, bez) in [
                            (w.upl, w.pegel, "Pegel UPL"),
                            (w.hyd, w.oben, "Druckhöhe oben HYD"),
                            (w.hyd, w.unten, "Druckhöhe unten HYD"),
                        ] {
                            if !zeige {
                                continue;
                            }
                            if let Some(z) = kote.filter(|h| h.abs() < 1e6) {
                                let nr=self.detail("",format!("{} · {} · {}\nKote {:+.3} m · {}\nDarstellung über dem Fundamentumriss",f.id,w.name,bez,z,w.quelle),24,b.schichten.len()+opt.pegel);
                                self.obj[nr as usize - 1].fach_id =
                                    Some(format!("Fundament/{}/Wasser/{}/{}", f.id, w.name, bez));
                                let q =
                                    [ort(-x, -y, z), ort(x, -y, z), ort(x, y, z), ort(-x, y, z)];
                                self.profilfeld(q, WASSER, nr, true);
                                self.beschriftung
                                    .push((q[1], format!("{bez} {z:+.2} m"), nr));
                            } else {
                                self.offen.push(format!("{} · {bez} fehlt", w.name))
                            }
                        }
                    }
                }
            }
        }
        if let Some(q) = &s.pfahlgruppe {
            for (i, (anfang, g)) in q.ziele().enumerate() {
                if !ok(g.ort) {
                    self.offen
                        .push(format!("{} · Pfahlkopfposition prüfen", g.id));
                    continue;
                }
                let nr = self.detail(
                    "",
                    format!(
                        "{} · Pfahlkopfplatte\n{:?} m · {} Pfähle · {}",
                        g.id,
                        g.platte,
                        g.pfaehle.len(),
                        ort(g.ort)
                    ),
                    28,
                    i,
                );
                self.obj[nr as usize - 1].fach_id = Some(format!("Pfahlgruppe/{}/Kopf", g.id));
                let start = self.flaechen.len();
                platte(self, g.ort, g.platte, 0., nr, [105, 143, 162]);
                if opt.durchsichtig {
                    self.flaechen.truncate(start)
                }
                self.lagerorte(g.ort, nr, &g.knoten);
                self.namen.push((g.ort, g.id.clone()));
                for (j, p) in g.pfaehle.iter().enumerate() {
                    let mut typen = g
                        .typen
                        .iter()
                        .filter(|t| !t.name.is_empty() && t.name == p.typ);
                    let Some(t) = typen.next().filter(|t| {
                        typen.next().is_none()
                            && (0.001..=20.).contains(&t.d)
                            && (0.001..=1e5).contains(&t.l)
                    }) else {
                        self.offen.push(format!(
                            "{} · {} · eindeutigen Typ mit Durchmesser und Länge wählen",
                            g.id, p.id
                        ));
                        continue;
                    };
                    let a = plus(g.ort, [p.xy[0], p.xy[1], 0.]);
                    let b = plus(a, [0., 0., -t.l]);
                    let nr = self.detail(
                        "",
                        format!(
                            "{} · Pfahl {} · {}\nØ {:.3} m · L {:.3} m · Kopf {} · Spitze {}",
                            g.id,
                            p.id,
                            p.typ,
                            t.d,
                            t.l,
                            ort(a),
                            ort(b)
                        ),
                        28,
                        anfang + j,
                    );
                    self.obj[nr as usize - 1].fach_id =
                        Some(format!("Pfahlgruppe/{}/Pfahl/{}", g.id, p.id));
                    self.rohr3d(a, b, t.d * 1000., [86, 139, 145], nr);
                    self.beschriftung.push((b, p.id.clone(), nr));
                }
            }
        }
    }
}
