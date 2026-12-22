use super::*;
#[derive(Clone, Debug, Serialize)]
pub(super) struct Planung {
    pub d: f64,
    pub lagen: [Raster; 4],
    pub ringe: Vec<Korb>,
    pub positionen: Vec<Position>,
    pub staebe: Vec<Stab>,
    pub masse_kg: f64,
    pub laenge_m: f64,
    pub fehler: Vec<String>,
    pub offen: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Raster {
    pub phi: f64,
    pub achse_mm: f64,
    pub d: f64,
    pub quer_mm: Vec<f64>,
    pub teilung: f64,
    pub streifen_max: f64,
    pub as_mm2_m: f64,
    pub as_total: f64,
    pub start: f64,
    pub ende: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Korb {
    pub a_mm: f64,
    pub umfang_mm: f64,
    pub asw_mm2: f64,
    pub st_mm: f64,
    pub schenkel: Vec<P>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Position {
    pub pos: usize,
    pub text: String,
    pub phi: f64,
    pub anzahl: usize,
    pub einzeln_mm: f64,
    pub kg: f64,
    pub dorn_mm: Option<f64>,
    pub breite_mm: Option<f64>,
    pub hoehe_mm: Option<f64>,
    pub haken_mm: Option<f64>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Stab {
    pub pos: usize,
    pub nummer: usize,
    pub lokal_mm: Vec<Ort>,
    pub modell_m: Vec<Ort>,
}
fn position(i: usize, name: &str, phi: f64, anzahl: usize, l: f64, dichte: f64) -> Position {
    Position {
        pos: i,
        text: name.into(),
        phi,
        anzahl,
        einzeln_mm: l,
        kg: flaeche(phi) * l * anzahl as f64 * dichte * 1e-9,
        dorn_mm: None,
        breite_mm: None,
        hoehe_mm: None,
        haken_mm: None,
    }
}
fn welt(f: &Fundament, p: Ort) -> Ort {
    let (s, c) = f.winkel.to_radians().sin_cos();
    [
        f.ort[0] + (p[0] * c - p[1] * s) / 1000.,
        f.ort[1] + (p[0] * s + p[1] * c) / 1000.,
        f.ort[2] + p[2] / 1000.,
    ]
}
fn achsen(f: &Fundament) -> [f64; 4] {
    let mut achsen = [0.; 4];
    let buegel = f.ringe.iter().map(|r| r.phi).fold(0., f64::max);
    for seite in 0..2 {
        let a = seite * 2 + usize::from(f.y_aussen[seite]);
        let b = a ^ 1;
        let c = f.deck[seite] + buegel;
        achsen[a] = c + f.lagen[a].phi / 2.;
        achsen[b] = c + f.lagen[a].phi + f.lagen[b].phi / 2.;
    }
    achsen
}
fn raster(f: &Fundament, i: usize, achse: f64) -> R<Raster> {
    let l = &f.lagen[i];
    let a = i % 2;
    let b = a ^ 1;
    let start = -f.b[a] / 2. + f.deck[2 + 2 * a];
    let ende = f.b[a] / 2. - f.deck[3 + 2 * a];
    let unten = -f.b[b] / 2. + f.deck[2 + 2 * b] + l.phi / 2.;
    let oben = f.b[b] / 2. - f.deck[3 + 2 * b] - l.phi / 2.;
    pruefe(
        ende > start && oben > unten && achse < f.h / 2.,
        format!("{} · Die Stäbe passen nicht in das Fundament.", LAGEN[i]),
    )?;
    let n = ((oben - unten) / l.teilung).ceil().max(1.) as usize;
    pruefe(
        n <= 4096,
        "Mehr als 4097 Stäbe pro Lage. Geometrie und Einheiten prüfen.",
    )?;
    let teilung = (oben - unten) / n as f64;
    let streifen_max = teilung
        .max(teilung / 2. + f.b[b] / 2. + unten)
        .max(teilung / 2. + f.b[b] / 2. - oben);
    let quer_mm = (0..=n).map(|j| unten + teilung * j as f64).collect();
    Ok(Raster {
        phi: l.phi,
        achse_mm: if i < 2 { achse } else { f.h - achse },
        d: f.h - achse,
        quer_mm,
        teilung,
        streifen_max,
        as_mm2_m: flaeche(l.phi) * 1000. / streifen_max,
        as_total: flaeche(l.phi) * (n + 1) as f64,
        start,
        ende,
    })
}
impl Raster {
    pub fn band(&self, mitte: f64, breite: f64, quer: f64) -> f64 {
        let unten = (mitte - breite / 2.).max(-quer / 2.);
        let oben = (mitte + breite / 2.).min(quer / 2.);
        let n = self
            .quer_mm
            .iter()
            .filter(|&&b| b >= unten && b <= oben)
            .count();
        n as f64 * flaeche(self.phi) * 1000. / (oben - unten)
    }
}
impl Fundament {
    pub fn verlegen(&self) -> R<Planung> {
        self.geometrie()?;
        let a = achsen(self);
        let d = self.h - (a[0] + a[1]) / 2.;
        let n = self.profil(d)?;
        let lagen = [
            raster(self, 0, a[0])?,
            raster(self, 1, a[1])?,
            raster(self, 2, a[2])?,
            raster(self, 3, a[3])?,
        ];
        let mut p = Planung {
            d,
            lagen,
            ringe: vec![],
            positionen: vec![],
            staebe: vec![],
            masse_kg: 0.,
            laenge_m: 0.,
            fehler: vec![],
            offen: vec![],
        };
        if self.h < n.mindestdicke {
            p.fehler.push(format!(
                "Dicke {} mm unterschreitet {} mm.",
                z(self.h),
                z(n.mindestdicke)
            ))
        }
        let mut maxlicht: f64 = 0.;
        for (i, l) in p.lagen.iter().enumerate() {
            let name = LAGEN[i];
            let licht = n.min_licht(l.phi, self.dg);
            maxlicht = maxlicht.max(licht);
            if l.phi < n.phi_min {
                p.fehler.push(format!(
                    "{name} · Stabstahl Ø {} mm unterschreitet {} mm.",
                    z(l.phi),
                    z(n.phi_min)
                ))
            }
            if l.teilung - l.phi < licht - 1e-7 {
                p.fehler.push(format!(
                    "{name} · Lichter Abstand {} mm unterschreitet {} mm.",
                    z(l.teilung - l.phi),
                    z(licht)
                ))
            }
            if l.teilung > n.abstand + 1e-7 {
                p.fehler.push(format!(
                    "{name} · Abstand {} mm überschreitet {} mm.",
                    z(l.teilung),
                    z(n.abstand)
                ))
            }
            if l.as_total > n.as_max * self.h * self.b[(i % 2) ^ 1] {
                p.fehler
                    .push(format!("{name} · Höchstbewehrung überschritten."))
            }
            if l.as_mm2_m < n.quer_min * p.lagen[i ^ 1].as_mm2_m {
                p.fehler
                    .push(format!("{name} · Querbewehrungsanteil nicht erreicht."))
            }
            let pos = position(
                i + 1,
                name,
                l.phi,
                l.quer_mm.len(),
                l.ende - l.start,
                self.dichte,
            );
            for (j, &quer) in l.quer_mm.iter().enumerate() {
                let punkt = |x| {
                    if i % 2 == 0 {
                        [x, quer, l.achse_mm]
                    } else {
                        [quer, x, l.achse_mm]
                    }
                };
                let lokal_mm = vec![punkt(l.start), punkt(l.ende)];
                let modell_m = lokal_mm.iter().map(|&x| welt(self, x)).collect();
                p.staebe.push(Stab {
                    pos: pos.pos,
                    nummer: j + 1,
                    lokal_mm,
                    modell_m,
                })
            }
            p.positionen.push(pos);
        }
        let luft = self.h
            - self.deck[0]
            - self.deck[1]
            - self.lagen.iter().map(|l| l.phi).sum::<f64>()
            - 2. * self.ringe.iter().map(|r| r.phi).fold(0., f64::max);
        if luft < maxlicht {
            p.fehler.push(format!(
                "Lichter Abstand der beiden Netze {} mm unterschreitet {} mm.",
                z(luft),
                z(maxlicht)
            ))
        }
        let mut letzte = 0.;
        for (i, r) in self.ringe.iter().enumerate() {
            pruefe(
                r.a_d > letzte,
                "Durchstanzreihen von innen nach außen mit wachsendem Abstand angeben.",
            )?;
            p.reihe(self, &n, i, r)?;
            letzte = r.a_d;
        }
        p.masse_kg = p.positionen.iter().map(|x| x.kg).sum();
        p.laenge_m = p
            .positionen
            .iter()
            .map(|x| x.einzeln_mm * x.anzahl as f64 / 1000.)
            .sum();
        Ok(p)
    }
}

/// Lauflänge im Uhrzeigersinn ab der unteren linken Tangente.
fn auf_ring(f: &Fundament, r: f64, mut s: f64) -> P {
    let [x, y] = f.c;
    s = s.rem_euclid(2. * (x + y) + 2. * PI * r);
    let gerade = [x, y, x, y];
    let ecken = [
        [x / 2., -y / 2.],
        [x / 2., y / 2.],
        [-x / 2., y / 2.],
        [-x / 2., -y / 2.],
    ];
    let mut p = ecken[0];
    for i in 0..4 {
        let t = i as f64 * PI / 2.;
        if s <= gerade[i] {
            let l = gerade[i] - s;
            p = [
                ecken[i][0] + r * t.sin() - l * t.cos(),
                ecken[i][1] - r * t.cos() - l * t.sin(),
            ];
            break;
        }
        s -= gerade[i];
        if s <= r * PI / 2. {
            p = [
                ecken[i][0] + r * (t + s / r).sin(),
                ecken[i][1] - r * (t + s / r).cos(),
            ];
            break;
        }
        s -= r * PI / 2.;
    }
    [p[0] + f.mitte[0], p[1] + f.mitte[1]]
}
fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn paar(f: &Fundament, r: f64, s: f64, b: f64, platz: f64) -> Option<(P, P, f64)> {
    let (mut unten, mut oben) = (0., platz / 2.);
    let p = |h: f64| (auf_ring(f, r, s - h), auf_ring(f, r, s + h));
    let (a, t) = p(oben);
    if dist(a, t) < b {
        return None;
    }
    for _ in 0..38 {
        let mitte = (unten + oben) / 2.;
        let (a, t) = p(mitte);
        if dist(a, t) < b {
            unten = mitte
        } else {
            oben = mitte
        }
    }
    let (a, b) = p(oben);
    Some((a, b, oben))
}
/// Mittellinie eines Bügels mit zwei 135°-Haken. Ausschlag der Haken
/// quer zur Biegeebene und Schließen in der Druckzone separat prüfen.
fn form(a: P, b: P, z0: f64, z1: f64, r: f64, l: f64) -> Vec<Ort> {
    let w = dist(a, b);
    let u = [(b[0] - a[0]) / w, (b[1] - a[1]) / w];
    let punkt = |x: f64, z: f64| [a[0] + u[0] * x, a[1] + u[1] * x, z];
    let q = 0.5_f64.sqrt();
    let mut p = vec![punkt(r + (r + l) * q, z1 - r + (r - l) * q)];
    let mut bogen = |x: f64, z: f64, anf: f64, ende: f64| {
        for i in 0..=16 {
            let t = anf + (ende - anf) * i as f64 / 16.;
            p.push(punkt(x + r * t.cos(), z + r * t.sin()));
        }
    };
    bogen(r, z1 - r, PI / 4., PI);
    bogen(r, z0 + r, PI, 1.5 * PI);
    bogen(w - r, z0 + r, -PI / 2., 0.);
    bogen(w - r, z1 - r, 0., PI / 2.);
    bogen(r, z1 - r, PI / 2., 1.25 * PI);
    p.push(punkt(r + (l - r) * q, z1 - r - (r + l) * q));
    p
}

impl Planung {
    fn platz(&self, p: P, phi: f64) -> f64 {
        let mut m = f64::INFINITY;
        for (i, l) in self.lagen.iter().enumerate() {
            let q = p[1 - i % 2];
            let j = l.quer_mm.partition_point(|&x| x < q);
            for &b in &l.quer_mm[j.saturating_sub(1)..(j + 1).min(l.quer_mm.len())] {
                m = m.min((q - b).abs() - (phi + l.phi) / 2.);
            }
        }
        m
    }
    fn reihe(&mut self, f: &Fundament, n: &National, i: usize, r: &Reihe) -> R<()> {
        let nr = i + 1;
        let a = r.a_d * self.d;
        let r0 = (r.dorn + r.phi) / 2.;
        let u = 2. * (f.c[0] + f.c[1]) + 2. * PI * a;
        let dz0 = f.deck[0] + r.phi / 2.;
        let dz1 = f.h - f.deck[1] - r.phi / 2.;
        let h = dz1 - dz0;
        pruefe(
            h > 2. * r0
                && r.buegelbreite > 2. * r0
                && r0 + (r0 + r.auslauf) * 0.5_f64.sqrt() < r.buegelbreite
                && r0 + (r0 + r.auslauf) * 0.5_f64.sqrt() < h,
            format!("Reihe {nr} · Der Haken passt nicht in den Bügel."),
        )?;
        let platz = u / r.zahl as f64;
        let min = n.min_licht(r.phi, f.dg);
        let mut schenkel = Vec::new();
        let mut lagen = Vec::new();
        let mut koll = 0;
        let mut ausserhalb = false;
        for j in 0..r.zahl {
            let s0 = (j as f64 + 0.5) * platz;
            let mut bester = None;
            let mut reserve = f64::NEG_INFINITY;
            for k in 0usize..=32 {
                let s = s0 + kennung(k) * k.div_ceil(2) as f64 * platz / 100.;
                let Some((x, y, t)) = paar(f, a, s, r.buegelbreite, platz) else {
                    continue;
                };
                let rand = platz / 2. - (s - s0).abs() - t;
                let wert = self
                    .platz(x, r.phi)
                    .min(self.platz(y, r.phi))
                    .min(2. * rand - r.phi - min);
                if wert > reserve {
                    reserve = wert;
                    bester = Some((x, y, s, t));
                }
                if wert >= 0.0 {
                    break;
                }
            }
            let (x, y, s, t) = bester
                .ok_or_else(|| format!("Reihe {nr} · Bügel zu breit für die gewählte Anzahl."))?;
            if self.platz(x, r.phi).min(self.platz(y, r.phi)) < -1e-6 {
                koll += 1
            }
            schenkel.extend([x, y]);
            lagen.extend([s - t, s + t]);
            let lokal_mm = form(x, y, dz0, dz1, r0, r.auslauf);
            for q in &lokal_mm {
                for b in 0..2 {
                    if q[b] + f.b[b] / 2. - r.phi / 2. + 1e-6 < f.deck[2 + 2 * b]
                        || f.b[b] / 2. - q[b] - r.phi / 2. + 1e-6 < f.deck[3 + 2 * b]
                    {
                        ausserhalb = true;
                    }
                }
            }
            let modell_m = lokal_mm.iter().map(|&x| welt(f, x)).collect();
            self.staebe.push(Stab {
                pos: 5 + i,
                nummer: j + 1,
                lokal_mm,
                modell_m,
            });
        }
        let mut st: f64 = 0.;
        let mut klein = f64::INFINITY;
        for j in 0..lagen.len() {
            let next = (j + 1) % lagen.len();
            let ds = lagen[next] - lagen[j] + if next == 0 { u } else { 0. };
            st = st.max(ds);
            klein = klein.min(dist(schenkel[j], schenkel[next]) - r.phi);
            if ds <= 0. {
                klein = -r.phi;
            }
        }
        let asw = 2. * r.zahl as f64 * flaeche(r.phi);
        if ausserhalb {
            self.fehler
                .push(format!("Reihe {nr} · Bügel verletzt die Randdeckung."))
        }
        if koll > 0 {
            self.fehler.push(format!(
                "Reihe {nr} · {koll} Bügel kollidieren mit der Längsbewehrung."
            ))
        }
        if klein < min - 1e-6 {
            self.fehler.push(format!(
                "Reihe {nr} · Lichter Schenkelabstand {} mm kleiner als {} mm.",
                z(klein),
                z(min)
            ))
        }
        if r.phi > n.phi_d * self.d {
            self.fehler.push(format!(
                "Reihe {nr} · Stabdurchmesser größer als {} mm.",
                z(n.phi_d * self.d)
            ))
        }
        if st > n.tangential * self.d {
            self.fehler.push(format!(
                "Reihe {nr} · Tangentialabstand {} mm über {} mm.",
                z(st),
                z(n.tangential * self.d)
            ))
        }
        if f.de()
            && (r.auslauf < (5. * r.phi).max(50.)
                || r.dorn < r.phi * if r.phi < 20. { 4. } else { 7. })
        {
            self.fehler.push(format!(
                "Reihe {nr} · Biegerolle oder gerades Hakenende nach 8.1DE und Bild 8.5DE zu kurz."
            ))
        }
        if i > 0 {
            let ds = a - self.ringe[i - 1].a_mm;
            let r_alt = &f.ringe[i - 1];
            if ds - (r.phi + r_alt.phi) / 2. < min.max(n.min_licht(r_alt.phi, f.dg)) {
                self.fehler
                    .push(format!("Reihe {nr} · Lichter radialer Abstand zu klein."))
            }
        }
        self.ringe.push(Korb {
            a_mm: a,
            umfang_mm: u,
            asw_mm2: asw,
            st_mm: st,
            schenkel,
        });
        let laenge = 2. * (r.buegelbreite + h) - 8. * r0 + 3. * PI * r0 + 2. * r.auslauf;
        let mut pos = position(
            5 + i,
            &format!("Durchstanzbügel {nr}"),
            r.phi,
            r.zahl,
            laenge,
            f.dichte,
        );
        pos.dorn_mm = Some(r.dorn);
        pos.breite_mm = Some(r.buegelbreite);
        pos.hoehe_mm = Some(h);
        pos.haken_mm = Some(r.auslauf);
        self.positionen.push(pos);
        Ok(())
    }
    pub fn deckung(&self, f: &Fundament) -> R<betondeckung::Geometrie> {
        let mut g = betondeckung::Geometrie::default();
        for (i, name) in SEITEN.iter().enumerate() {
            let mut gruppen = Vec::new();
            for (j, l) in self.lagen.iter().enumerate() {
                if i < 2 && j / 2 != i {
                    continue;
                }
                let c = if i < 2 {
                    f.h - l.d - l.phi / 2.
                } else {
                    f.deck[i]
                };
                let achse = if i < 2 || (i - 2) / 2 != j % 2 {
                    Some(c + l.phi / 2.)
                } else {
                    None
                };
                gruppen.push((l.phi, c, achse));
            }
            for (j, r) in f.ringe.iter().enumerate() {
                let c = if i < 2 {
                    f.deck[i]
                } else {
                    let a = (i - 2) / 2;
                    let abstand = self
                        .staebe
                        .iter()
                        .filter(|x| x.pos == j + 5)
                        .flat_map(|x| &x.lokal_mm)
                        .map(|p| f.b[a] / 2. - kennung(i) * p[a] - r.phi / 2.)
                        .fold(f64::INFINITY, f64::min);
                    abstand.min(f.arm(i - 2) - self.ringe[j].a_mm - r.phi / 2.)
                };
                gruppen.push((r.phi, c, None));
            }
            g.zufuegen(name, &gruppen)?;
        }
        Ok(g)
    }
}
