use super::*;
use crate::bogen::{
    Kurve,
    Teil::{Bogen, Linie},
};
#[derive(Serialize)]
pub(super) struct Pos {
    pub nr: String,
    pub form: String,
    pub d: f64,
    pub l: f64,
    pub kg: f64,
    pub stab: Vec<Punkt>,
    pub von: f64,
    pub bis: f64,
    pub plan: Vec<Punkt>,
    pub x: Vec<f64>,
    pub gerade: f64,
    pub bogen: f64,
    pub masse: String,
}
impl Pos {
    pub fn zahl(&self) -> usize {
        self.stab.len() + self.x.len()
    }
    fn neu(nr: String, form: &str, d: f64, gerade: f64, bogen: f64, masse: String) -> Self {
        Self {
            nr,
            form: form.into(),
            d,
            l: gerade + bogen,
            kg: 0.,
            stab: vec![],
            von: 0.,
            bis: 0.,
            plan: vec![],
            x: vec![],
            gerade,
            bogen,
            masse,
        }
    }
    fn lang(nr: &str, form: &str, d: f64, von: f64, bis: f64, stab: Vec<Punkt>) -> Self {
        let mut p = Self::neu(
            nr.into(),
            form,
            d,
            bis - von,
            0.,
            format!("x {von:.2} … {bis:.2} mm"),
        );
        p.von = von;
        p.bis = bis;
        p.stab = stab;
        p
    }
}
#[derive(Default, Serialize)]
pub(super) struct Ergebnis {
    pub pos: Vec<Pos>,
    pub kg: f64,
    pub vergleich: Vec<String>,
    pub offen: BTreeSet<String>,
    pub fehler: BTreeSet<String>,
    pub stand: String,
}
impl Ergebnis {
    pub(super) fn check(&mut self, b: bool, t: impl Into<String>) {
        if !b {
            self.fehler.insert(t.into());
        }
    }
    pub(super) fn info(&mut self, t: impl Into<String>) {
        self.vergleich.push(t.into());
    }
    pub(super) fn offen(&mut self, t: impl Into<String>) {
        self.offen.insert(t.into());
    }
    fn push(&mut self, mut p: Pos) {
        if p.zahl() == 0 {
            return;
        }
        p.kg = fl(p.d) * p.l * 7.85e-6 * p.zahl() as f64;
        self.kg += p.kg;
        self.pos.push(p);
    }
}
fn aussen(d: &Bemessung, t: &Detail, unten: bool) -> R<Kurve> {
    let k = &d.modell.korb;
    let a = k.c + k.buegel / 2.;
    let r = (t.rolle + k.buegel) / 2.;
    let y = d.b / 2.;
    let l = y - t.spalt / 2.;
    let re = y + t.spalt / 2.;
    let u = d.h - a;
    let b = d.b - a;
    ok(
        t.spalt >= 2. * r + k.buegel && l >= a + r && u - a > 2. * r,
        "Schlossöffnung, Biegerolle und Eckbögen passen nicht in die Bügelbreite.",
    )?;
    let mut teile = vec![];
    let mut pt = [l, a];
    for (zentrum, start, winkel, ziel) in [
        ([l, a + r], -PI / 2., PI * 0.75, None),
        ([a + r, a + r], -PI / 2., -PI / 2., Some([a, u - r])),
        ([a + r, u - r], PI, -PI / 2., Some([b - r, u])),
        ([b - r, u - r], PI / 2., -PI / 2., Some([b, a + r])),
        ([b - r, a + r], 0., -PI / 2., Some([re, a])),
        ([re, a + r], -PI / 2., -PI * 0.75, None),
    ] {
        let arc = Bogen {
            zentrum,
            r,
            start,
            winkel,
        };
        let p = arc.pos(1.);
        if let Some(z) = ziel {
            teile.push(arc);
            teile.push(Linie(p, z));
            pt = z;
        } else {
            let sign = if zentrum[0] < y { 1. } else { -1. };
            let q = [
                p[0] - sign * t.haken / 2f64.sqrt(),
                p[1] + t.haken / 2f64.sqrt(),
            ];
            ok(
                q[0] >= a + k.buegel && q[0] <= b - k.buegel && q[1] <= u - k.buegel,
                "Hakenende berührt einen anderen Schenkel.",
            )?;
            if sign > 0. {
                teile.push(Linie(q, p));
                teile.push(Bogen {
                    zentrum,
                    r,
                    start: start + winkel,
                    winkel: -winkel,
                });
                teile.push(Linie([l, a], [a + r, a]));
            } else {
                ok(dist(pt, arc.pos(0.)) < 1e-6, "Schloss passt nicht.")?;
                teile.push(arc);
                teile.push(Linie(p, q));
            }
        }
    }
    let mut gerade = 0.;
    let mut bogen = 0.;
    for teil in &mut teile {
        match teil {
            Linie(a, b) => {
                gerade += dist(*a, *b);
                if unten {
                    a[1] = d.h - a[1];
                    b[1] = d.h - b[1];
                }
            }
            Bogen {
                zentrum,
                start,
                winkel,
                ..
            } => {
                bogen += r * winkel.abs();
                if unten {
                    zentrum[1] = d.h - zentrum[1];
                    *start = -*start;
                    *winkel = -*winkel;
                }
            }
        }
    }
    let k0 = Kurve {
        teile,
        gerade_mm: gerade,
        bogen_mm: bogen,
    };
    for i in [0, k0.teile.len() - 1] {
        let rest = Kurve {
            teile: k0.teile[3..k0.teile.len() - 3].to_vec(),
            gerade_mm: 0.,
            bogen_mm: 0.,
        };
        ok(
            rest.abstand(k0.teile[i].pos(if i == 0 { 0. } else { 1. })) + 1e-6 >= k.buegel,
            "Haken kollidiert mit Eckbogen.",
        )?;
    }
    Ok(k0)
}
// 180°-Rückhänger an gegenüberliegenden Zwischenstäben, je Richtung eigene Station.
fn innen(mitte: f64, breite: f64, rand: f64, t: &Detail, k: &Korb, quer: bool) -> R<Kurve> {
    let r = (t.rolle + k.buegel) / 2.;
    let a = rand + r - (k.d + k.buegel) / 2.;
    let b = breite - a;
    ok(
        b - a > 2. * t.haken + k.buegel,
        "Rückhänger zu kurz für die beiden Enden.",
    )?;
    let mut teile = vec![
        Linie([mitte + r, a + t.haken], [mitte + r, a]),
        Bogen {
            zentrum: [mitte, a],
            r,
            start: 0.,
            winkel: -PI,
        },
        Linie([mitte - r, a], [mitte - r, b]),
        Bogen {
            zentrum: [mitte, b],
            r,
            start: PI,
            winkel: -PI,
        },
        Linie([mitte + r, b], [mitte + r, b - t.haken]),
    ];
    if quer {
        for teil in &mut teile {
            match teil {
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
                    *start = PI / 2. - *start;
                    *winkel = -*winkel;
                }
            }
        }
    }
    Ok(Kurve {
        teile,
        gerade_mm: b - a + 2. * t.haken,
        bogen_mm: 2. * PI * r,
    })
}
fn raster(a: f64, b: f64, s: f64) -> R<Vec<f64>> {
    let n = ((b - a) / s).ceil() as usize;
    ok(n > 0 && n <= 5000, "Bügelraster leer oder zu dicht.")?;
    Ok((0..=n).map(|i| a + (b - a) * i as f64 / n as f64).collect())
}
fn stationen(d: &Bemessung, t: &Detail, block: f64) -> R<Vec<f64>> {
    let k = &d.modell.korb;
    let ende = d.l - t.ende - block;
    ok(
        ende > t.anfang && t.zone_a <= d.l && t.zone_b <= d.l,
        "Endzonen oder Randabstände passen nicht zur Länge.",
    )?;
    let mut x = vec![t.anfang];
    // Überlappende Verdichtungsbereiche vereinigen. So wird die Teilung
    // innerhalb eines Stoßes nicht durch die Anschlussgrenze unterbrochen.
    let unten = t.zone_a.max(t.unten.stoss + k.c);
    let oben = d.l - t.zone_b.max(t.oben.stoss + k.c);
    let mut grenzen = vec![ende];
    if unten < oben {
        for grenze in [unten, oben] {
            if grenze > t.anfang && grenze < ende {
                grenzen.push(grenze);
            }
        }
    }
    grenzen.sort_by(f64::total_cmp);
    for b in grenzen {
        let a = *x.last().unwrap();
        let s = if a < unten || b > oben {
            k.s_ende.min(k.s)
        } else {
            k.s
        };
        let mut teil = raster(a, b, s)?;
        *teil.last_mut().unwrap() = b;
        x.extend(teil.into_iter().skip(1));
    }
    ok(x.len() <= 5000, "Mehr als 5000 Bügelebenen.")?;
    Ok(x)
}
fn endteil(e: &mut Ergebnis, d: &Bemessung, t: &Detail, punkte: &[Punkt], oben: bool) -> R<f64> {
    let m = &d.modell;
    let k = &m.korb;
    let a = if oben { &t.oben } else { &t.unten };
    let ort = if oben { "Kopf" } else { "Fuß" };
    let lap = a.art == STOSS;
    ok(
        (lap || a.art == DIREKT)
            && da(&a.quelle)
            && inhalt(a.ueberstand, 1., 50000.)
            && inhalt(a.raum, 1., 50000.)
            && inhalt(a.fbd, 0.01, 20.)
            && inhalt(a.sigma, 0.01, m.fyk / m.gamma_s + 1e-6)
            && inhalt(a.min_l, 1., 50000.),
        &format!("{ort} · Anschlussform, Raum, Länge, Beleg, σsd bis fyd und fbd angeben."),
    )?;
    let fctk = match m.fck {
        12. => 1.1,
        16. => 1.3,
        20. => 1.5,
        25. => 1.8,
        30. => 2.,
        35. => 2.2,
        40. => 2.5,
        45. => 2.7,
        50. => 2.9,
        _ => return Err("Tabelle 3.1 · Normalbetonklasse C12/15 bis C50/60 wählen.".into()),
    };
    ok(a.fbd<=2.25*fctk/m.gamma_c+1e-6,"8.4.2 · fbd über Obergrenze für guten Verbund. Anschlussbeton und Festigkeitsklasse prüfen.")?;
    let lb = k.d * a.sigma / (4. * a.fbd);
    let anker = lb.max(10. * k.d).max(100.).max(a.min_l);
    e.info(format!("{ort} · 8.4 · {} · σsd {:.2} / fbd {:.3} MPa · lb,rqd {lb:.1} · erforderlich {anker:.1} / vorhanden {:.1} mm · Anschlussraum {:.1} mm · {}",a.art,a.sigma,a.fbd,a.ueberstand,a.raum,a.quelle));
    e.check(
        a.ueberstand >= anker && a.raum >= a.ueberstand + t.deckung + t.vorhalt,
        format!("{ort} · Verankerung oder stirnseitige Deckung im Anschlussbauteil zu kurz."),
    );
    if !lap {
        ok(a.stoss == 0., "Stoßlänge bei gerader Verankerung löschen.")?;
        return Ok(a.ueberstand);
    }
    ok(
        inhalt(a.stoss, 1., d.l)
            && inhalt(a.versatz, k.d, d.b.min(d.h) / 2.)
            && inhalt(
                a.alpha6,
                if m.land == "DE" {
                    if k.d < 16. {
                        1.4
                    } else {
                        2.
                    }
                } else {
                    1.5
                },
                3.,
            ),
        "8.7 · Länge, Achsversatz und α6 für 100 % Übergreifung prüfen.",
    )?;
    let licht = a.versatz - k.d;
    let zusatz = if licht > 50f64.min(4. * k.d) {
        licht
    } else {
        0.
    };
    let soll = (a.alpha6 * lb)
        .max(0.3 * a.alpha6 * lb)
        .max(15. * k.d)
        .max(200.)
        .max(a.min_l)
        + zusatz;
    let einzug = k.c;
    let l = a.stoss + einzug;
    let (von, bis) = if oben {
        (d.l - l, d.l + a.ueberstand)
    } else {
        (-a.ueberstand, l)
    };
    e.check(a.stoss >= soll, format!("{ort} · Stoß zu kurz."));
    e.info(format!("{ort} · 8.7 · 100 % · α6 {} · licht {licht:.1} mm · l0 inkl. Zuschlag {soll:.1} / {:.1} mm · x {von:.1} bis {bis:.1}",a.alpha6,a.stoss));
    let mut starter = vec![];
    for &[y, z] in punkte {
        let dy = if gleich(y, punkte[0][0]) {
            1.
        } else if gleich(y, d.b - punkte[0][0]) {
            -1.
        } else {
            0.
        };
        let dz = if gleich(z, punkte[0][1]) {
            1.
        } else if gleich(z, d.h - punkte[0][1]) {
            -1.
        } else {
            0.
        };
        let s = a.versatz / f64::hypot(dy, dz);
        let pt = [y + dy * s, z + dz * s];
        ok(
            dist(pt, [d.b / 2., d.h / 2.]) < dist([y, z], [d.b / 2., d.h / 2.]),
            "Stoßpartner außerhalb der Innenzone.",
        )?;
        for &q in punkte.iter().chain(&starter) {
            if q != [y, z] {
                ok(
                    dist(pt, q) - k.d
                        >= k.abstand_min.max(2. * k.d).max(20.).max(
                            t.korn
                                + if m.land == "DE" {
                                    if t.korn <= 16. {
                                        0.
                                    } else {
                                        5.
                                    }
                                } else {
                                    t.k2
                                },
                        ) - 1e-6,
                    "Stoßpartner kollidiert oder Mindestabstand 8.7.2 unterschritten.",
                )?;
            }
        }
        starter.push(pt);
    }
    e.push(Pos::lang(
        if oben { "L3" } else { "L2" },
        ort,
        k.d,
        von,
        bis,
        starter,
    ));
    e.offen(format!("{ort} · 100-%-Stoß nur nach fachlicher Klärung von zulässigem Stoßanteil, Druck/Zug, Spaltzug, Außenbügeln und Rückhalt der Anschlussstäbe."));
    Ok(-einzug)
}
fn quer(
    s: &Stuetze,
    d: &Bemessung,
    t: &Detail,
    e: &mut Ergebnis,
    abstand: f64,
    rand: f64,
) -> R<()> {
    let m = &d.modell;
    let k = &m.korb;
    let de = m.land == "DE";
    let fc = m.fck * m.alpha / m.gamma_c;
    let fy = m.fyk / m.gamma_s;
    let (nu, cw, rho) = if de {
        let ft = match m.fck {
            12. => 1.6,
            16. => 1.9,
            20. => 2.2,
            25. => 2.6,
            30. => 2.9,
            35. => 3.2,
            40. => 3.5,
            45. => 3.8,
            50. => 4.1,
            _ => return Err("DE · Normalbetonklasse C12/15 bis C50/60 wählen.".into()),
        };
        (0.75 * (1.1 - m.fck / 500.).min(1.), 1., 0.16 * ft / m.fyk)
    } else {
        (t.nu, t.cw, t.rho)
    };
    ok(inhalt(nu,0.01,1.)&&inhalt(cw,0.1,1.25)&&inhalt(rho,0.00001,0.1)&&inhalt(t.zy,1.,d.b-rand)&&inhalt(t.zz,1.,d.h-rand)&&inhalt(t.schub_s,1.,2000.)&&inhalt(t.schub_t,1.,2000.)&&da(&t.schubquelle),"6.2.3 · Nationale Beiwerte, Abstandsvorgaben und Hebelarme für beide Richtungen mit Beleg angeben.")?;
    e.check(
        abstand <= t.schub_s && d.b - 2. * k.c - k.buegel <= t.schub_t,
        "9.2.2 · Projektgrenze für Längs- oder Querabstand der Schubbügel überschritten.",
    );
    // Nur geschlossene Ringe liefern auch den zweiten y-Schenkel.
    let voll = korbquer::ring(s);
    let cot = s.quer.as_ref().map_or(1., |q| q.cot);
    ok(inhalt(cot, 1., 3.), "cot θ zwischen 1 und 3 angeben.")?;
    let trag = |beine: f64, z: f64, b: f64| -> (f64, f64, f64) {
        let asw = beine * fl(k.buegel) / abstand;
        (
            asw * z * fy * cot / 1000.,
            cw * b * z * nu * fc / (1000. * (cot + 1. / cot)),
            asw / b,
        )
    };
    let (sy, cy, ry) = trag(if voll { 2. } else { 1. }, t.zy, d.h);
    let (sz, cz, rz) = trag(2., t.zz, d.b);
    if s.quer.is_none() {
        e.info(format!("6.2.3 · Fachwerk 45° · z y/z {:.1}/{:.1} mm · ν1 {nu:.4} · αcw {cw:.4} · VRd,s y/z {sy:.3}/{sz:.3} kN · VRd,max {cy:.3}/{cz:.3} kN · ρw y/z {ry:.6}/{rz:.6} ≥ {rho:.6} · {}",t.zy,t.zz,t.schubquelle));
    } else {
        e.info(format!(
            "9.2.2 · ρw y/z {ry:.6}/{rz:.6} · min {rho:.6} · {}",
            t.schubquelle
        ));
    }
    e.check(
        ry >= rho && rz >= rho,
        "9.2.2 · Mindestquerkraftbewehrung nicht in beiden Richtungen erreicht.",
    );
    ok(
        da(&d.lastquelle) && !d.faelle.is_empty() && d.faelle.len() <= 50000,
        "ULS_STR-Schnittwerte mit Quelle erforderlich.",
    )?;
    let mut namen = BTreeSet::new();
    let mut max_n = 0f64;
    let mut druck = [0f64; 2];
    let mut eta = -1.;
    let mut ort = String::new();
    for l in &d.faelle {
        ok(
            da(&l.name)
                && da(&l.seite)
                && inhalt(l.x, -1e-5, d.l + 1e-5)
                && inhalt(l.n, 0.001, 1e8)
                && [l.my, l.mz, l.vy, l.vz, l.mt]
                    .iter()
                    .all(|x| inhalt(*x, -1e8, 1e8))
                && namen.insert((l.name.trim(), l.x.to_bits(), l.seite.trim())),
            "Druckkraft, eindeutige Kombination, Station und Schnittseite prüfen.",
        )?;
        let as_min = (m.grenzen.as_n * l.n * 1000. / fy).max(m.grenzen.as_ac * d.b * d.h);
        let y = l.vy.abs() / sy.min(cy);
        let z = l.vz.abs() / sz.min(cz);
        druck[0] = druck[0].max(l.vy.abs() / cy);
        druck[1] = druck[1].max(l.vz.abs() / cz);
        let [x, n, vy, vz, mt, my, mz] =
            [l.x, l.n, l.vy, l.vz, l.mt, l.my, l.mz].map(crate::schnittkraft::dez);
        let key = format!(
            "{} · x {x} mm {} · N {n} kN · Vy/Vz {vy}/{vz} kN · Mt/My/Mz {mt}/{my}/{mz} kNm",
            l.name, l.seite
        );
        if y + z > eta {
            eta = y + z;
            ort = key.clone();
        }
        max_n = max_n.max(l.n);
        if s.quer.is_none() && l.mt.abs() > 1e-6 {
            e.offen("Torsion · zusätzlicher Nachweis 6.3 für geschlossene Bewehrung erforderlich.")
        }
        e.info(format!(
            "{key} · As,min {as_min:.2} mm² · ηV {y:.4} + {z:.4}"
        ));
    }
    if de {
        for (i, h) in [d.b, d.h].into_iter().enumerate() {
            let u = druck[i];
            let sl = if u <= 0.3 {
                (0.7 * h).min(300.)
            } else if u <= 0.6 {
                (0.5 * h).min(300.)
            } else {
                (0.25 * h).min(200.)
            };
            let st = h.min(if u <= 0.3 { 800. } else { 600. });
            let name = ["y", "z"][i];
            e.info(format!("Zusätzlicher DE-Vergleich NA.9.1/2 · V{name} · VEd/VRd,max {u:.4} · sl ≤ {sl:.1} · st ≤ {st:.1} mm"));
            e.check(
                abstand <= sl + 1e-6 && (i == 0 || d.b - 2. * k.c - k.buegel <= st),
                format!("V{name} · Zusatzvergleich der Bügelabstände nach NA.9.1/2 überschritten."),
            );
        }
    }
    let req = (max_n * 1000. * m.grenzen.as_n / fy).max(m.grenzen.as_ac * d.b * d.h);
    let area = 2. * (k.ny + k.nz - 2) as f64 * fl(k.d);
    e.info(format!("9.5.2 · As,min {req:.2} / vorhanden {area:.2} mm² · maßgebender Schubvergleich {ort} · ηV {eta:.4}"));
    e.check(area >= req, "9.5.2 · Mindestlängsbewehrung unterschritten.");
    e.check(
        eta <= 1.,
        "6.2.3 · Konservative lineare Überlagerung beider Querkraftrichtungen überschreitet 1.",
    );
    if s.quer.is_none() {
        e.offen("Querkraft · Fachwerk, Schubabstände, Zusatzlängskraft und Knoten prüfen. Vergleich an den erfassten Schnitten.");
    }
    Ok(())
}
impl Stuetze {
    pub(super) fn rechnen(&self, p: &Plan) -> R<Ergebnis> {
        let d = &self.daten;
        let t = &self.detail;
        let m = &d.modell;
        let g = &m.grenzen;
        let k = &m.korb;
        let de = m.land == "DE";
        let punkte = d.achsen(t.innen)?;
        let mut e = Ergebnis {
            stand: self.schluessel(p),
            ..Default::default()
        };
        if let Some(r) = &self.referenz {
            ok(
                r.passt(p) && r.daten.id == d.id,
                "PLAN- oder STRUCT-Referenz passt nicht zur Stütze.",
            )?;
            let punkt = |p: [i32; 3]| format!("({} / {} / {})", p[0], p[1], p[2]);
            e.info(format!(
                "STRUCT · {} · {} · {} · Achse {} bis {} · Versatz {} mm · {}",
                r.modell,
                r.snapshot,
                r.run,
                punkt(r.achse[0]),
                punkt(r.achse[1]),
                punkt(r.versatz),
                r.datei
            ));
            for t in &r.hinweise {
                e.offen(format!("STRUCT · {t}"));
            }
            e.info(format!(
                "Einrückung je Achse · STRUCT {} mm · verlegt {} mm · Stand {}",
                crate::schnittkraft::dez(r.daten.modell.korb.einzug()),
                crate::schnittkraft::dez(t.innen),
                r.daten.modell.bestaetigt
            ));
            if !self.deckungsgleich(r) {
                if self.sonderfall() {
                    e.offen("N–My–Mz · Schlossstäbe und Übergreifungsstöße gesondert nachweisen. Kein automatischer Rückabgleich.");
                }
                if r.daten != *d || t.innen != r.daten.modell.korb.einzug() {
                    e.offen("N–My–Mz · Bemessungsdaten oder Stablage geändert. Neue STRUCT-Bemessung erforderlich.");
                }
            } else {
                for f in r.ergebnis["faelle"]
                    .as_array()
                    .ok_or("STRUCT-Referenz fehlt.")?
                {
                    let z = &f["massgebend"];
                    let zahl = |v: &Value| {
                        v.as_f64()
                            .map(crate::schnittkraft::dez)
                            .unwrap_or_else(|| "offen".into())
                    };
                    e.info(format!(
                        "STRUCT-Referenz {} · x {} m · {} · η {} · obere Schranke {} · {}",
                        f["fall"].as_str().unwrap_or("offen"),
                        zahl(&z["station_m"]),
                        z["seite"].as_str().unwrap_or("offen"),
                        zahl(&z["interaktion"]),
                        zahl(&f["obere_grenze"]),
                        f["status"].as_str().unwrap_or("offen")
                    ));
                    e.check(
                        f["obere_grenze"].as_f64().is_some_and(|x| x <= 1.),
                        "STRUCT · N–My–Mz nicht nachgewiesen.",
                    );
                }
            }
        } else {
            e.offen("N–My–Mz, Stabilität und vollständige Kombinationen extern nachweisen. Manuelle Fachangaben.");
        }
        if !de {
            e.offen("ÖNORM · Nationale Parameter und Projektgeltung anhand der angegebenen Ausgabe kontrollieren.");
        }
        let k2 = if de {
            if t.korn <= 16. {
                0.
            } else {
                5.
            }
        } else {
            t.k2
        };
        ok(
            da(&t.stahl)
                && da(&t.exposition)
                && da(&t.beleg)
                && da(&t.detail)
                && inhalt(t.deckung, 1., 300.)
                && inhalt(t.vorhalt, 0., 100.)
                && inhalt(t.korn, 1., 100.)
                && inhalt(k2, 0., 100.),
            "4.4 / 8.2 · Stahl, Exposition, cmin, Vorhalt, Korn und Detailbeleg fehlen.",
        )?;
        let c = t.deckung + t.vorhalt;
        let licht = k.abstand_min.max(k.d).max(t.korn + k2).max(20.);
        let rand = punkte[0][0];
        let dy = (d.b - 2. * rand) / (k.ny - 1) as f64;
        let dz = (d.h - 2. * rand) / (k.nz - 1) as f64;
        let dmax = d.b.max(d.h);
        let smax = (g.s_faktor * k.d).min(g.s_max).min(d.b.min(d.h));
        let area = fl(k.d) * punkte.len() as f64;
        let lap = t.oben.art == STOSS || t.unten.art == STOSS;
        let max = g.rho_max * d.b * d.h;
        let peak = area * if lap { 2. } else { 1. } + 4. * fl(t.schloss);
        e.info(format!(
            "{} · {} · {} · {} · {} · {} · {}",
            m.land, m.region, m.regel, m.quelle, m.annahmen, t.stahl, d.lastquelle
        ));
        e.info(format!("4.4 · {} · cmin {} + Δc {} = {c:.1} mm · vorhanden {} mm · {} · 8.2 licht {:.2} / Soll {licht:.2} mm",t.exposition,t.deckung,t.vorhalt,k.c,t.beleg,dy.min(dz)-k.d));
        e.info(format!("9.5 · {} × Ø{} · As {area:.2} · Spitze {peak:.2} / {max:.2} mm² · dy/dz {dy:.2}/{dz:.2} mm · {}",punkte.len(),k.d,t.detail));
        e.check(
            k.c >= c && k.c >= k.buegel && rand - k.d / 2. >= k.d,
            "4.4 · Deckung oder Verbundmaß unterschritten.",
        );
        e.check(
            dy.min(dz) - k.d >= licht - 1e-6,
            "8.2 · Korn oder Mindestlichtmaß nicht eingehalten.",
        );
        e.check(
            dy.max(dz) <= g.stab_max || de && dmax <= 400.,
            "9.5.2 · Längsstababstand zu groß.",
        );
        e.check(
            peak <= max,
            "9.5.2 · Höchstbewehrung einschließlich Übergreifungen überschritten.",
        );
        let lo = endteil(&mut e, d, t, &punkte, false)?;
        let hi = endteil(&mut e, d, t, &punkte, true)?;
        ok(
            t.unten.stoss + t.oben.stoss + 2. * k.c < d.l,
            "Übergreifungen oder Stabenden überschneiden sich.",
        )?;
        e.push(Pos::lang(
            "L1",
            "Längsstab",
            k.d,
            -lo,
            d.l + hi,
            punkte.clone(),
        ));
        if t.schloss != 0. {
            let ds = t.schloss;
            ok(
                inhalt(ds, g.d_min, k.d.min(t.rolle))
                    && t.anfang >= k.c + k.buegel / 2.
                    && t.ende >= k.c + k.buegel / 2.,
                "Schlossstäbe · Ø, Überdeckung der äußeren Bügel und Biegerolle prüfen.",
            )?;
            let a = k.c + k.buegel + ds / 2.;
            let mut halter = Vec::new();
            for y in [(d.b - t.spalt) / 2., (d.b + t.spalt) / 2.] {
                for z in [a, d.h - a] {
                    let pt = [y, z];
                    ok(
                        y.min(d.b - y) - ds / 2. >= c && z.min(d.h - z) - ds / 2. >= c,
                        "Deckung am Schlossstab unterschritten.",
                    )?;
                    for q in &e.pos {
                        ok(
                            q.stab
                                .iter()
                                .all(|&b| dist(b, pt) - (q.d + ds) / 2. >= licht - 1e-6),
                            "Schlossstäbe zu nahe an Längs- oder Anschlussstäben.",
                        )?;
                    }
                    ok(
                        halter.iter().all(|&b| dist(b, pt) - ds >= licht - 1e-6),
                        "Schlossstäbe zu dicht beieinander.",
                    )?;
                    halter.push(pt);
                }
            }
            e.push(Pos::lang("L4", "Schlossstab", ds, k.c, d.l - k.c, halter));
            e.info("Vier Schlossstäbe an den Hakentangenten. Sie zählen nur bei Höchstbewehrung und Masse.");
        } else {
            if self.quer.is_none() {
                e.offen("Keine zusätzlichen Schlossstäbe. Umschlingung der 135°-Haken durch bestehende Stäbe belegen oder Bewehrung ergänzen.");
            }
        }
        let rolle = if k.buegel < if de { 20. } else { 16. } {
            4.
        } else {
            7.
        };
        ok(
            inhalt(t.rolle, rolle * k.buegel, 1000.)
                && inhalt(t.haken, (5. * k.buegel).max(50.), 1000.)
                && (korbquer::ring(self) || inhalt(t.spalt, 1., d.b)),
            "8.3 / 8.5 · Biegerolle, Hakenende oder Schlossöffnung prüfen.",
        )?;
        let ab = if de {
            (15. * k.buegel).min(150.)
        } else {
            t.rueckhalt
        };
        ok(
            inhalt(ab, 1., 150.),
            "AT · zulässige Entfernung zur Rückhaltung bis 150 mm belegen.",
        )?;
        let ring = korbquer::ring(self);
        let form = if ring { korbquer::geschlossen } else { aussen };
        let mut kurven = vec![(form(d, t, false)?, 0., 0), (form(d, t, true)?, 0., 1)];
        let mut block = 0.;
        let mut eck = [1; 4];
        for (achse, n, schritt, breite) in [(0, k.ny, dy, d.h), (1, k.nz, dz, d.b)] {
            let mut gebraucht = false;
            for j in 1..n - 1 {
                let x = rand + j as f64 * schritt;
                if t.zwischen {
                    if !gebraucht {
                        block += k.buegel;
                        gebraucht = true
                    }
                    kurven.push((innen(x, breite, rand, t, k, achse == 1)?, block, 2));
                } else {
                    let ende = usize::from(j * 2 > n - 1);
                    for i in 0..2 {
                        eck[if achse == 0 {
                            ende + 2 * i
                        } else {
                            i + 2 * ende
                        }] += 1;
                    }
                    e.check(schritt*j.min(n-1-j) as f64<=ab,format!("9.5.3 · Zwischenstab {} bei {x:.1} mm weiter als {ab} mm von der Rückhaltung. Zwischenbügel aktivieren.",if achse==0{"y"}else{"z"}));
                }
            }
        }
        e.check(
            !de || eck.iter().all(|&n| n <= 5),
            "9.5.3 · Mehr als fünf Stäbe an einer Ecke. Zwischenbügel ergänzen.",
        );
        ok(inhalt(t.anfang,k.buegel/2.,d.l)&&inhalt(t.ende,k.buegel/2.,d.l)&&inhalt(t.zone_a,dmax,d.l)&&inhalt(t.zone_b,dmax,d.l),"9.5.3 · Anschlussabstände und Verdichtungszonen mindestens über größere Seitenlänge prüfen.")?;
        let x = stationen(d, t, block)?;
        let max_s = x.windows(2).map(|w| w[1] - w[0]).fold(0., f64::max);
        let min_s = x
            .windows(2)
            .map(|w| w[1] - w[0])
            .fold(f64::INFINITY, f64::min);
        ok(
            min_s >= block + k.buegel - 1e-6,
            "Querlagen kollidieren. Abschnittsgrenzen oder Verdichtung ändern.",
        )?;
        let frei = max_s.max(t.anfang + block).max(t.ende + block);
        e.check(
            k.s_ende <= k.s
                && k.s <= smax
                && k.s_ende <= 0.6 * smax
                && t.anfang.max(t.ende) + block <= 0.6 * smax,
            "9.5.3 · Feld-, End- oder Randabstand überschritten.",
        );
        e.info(format!("9.5.3 · {} Ebenen · Raster {min_s:.2}–{max_s:.2} · zulässig {smax:.2} / Ende {:.2} mm · Zonen {:.1} / {:.1} mm · Rückhalt ≤ {ab:.1} mm · freie Länge {frei:.2} mm · l/Ø {:.2}",x.len(),0.6*smax,t.zone_a,t.zone_b,frei/k.d));
        for (a, oben) in [(&t.unten, false), (&t.oben, true)] {
            if a.art != STOSS {
                continue;
            }
            let ort = if oben { "Kopf" } else { "Fuß" };
            let lagen = x
                .iter()
                .map(|u| if oben { d.l - u } else { *u })
                .filter(|&u| u >= k.c && u <= k.c + a.stoss)
                .collect::<Vec<_>>();
            let enden = [0, 2].map(|i| {
                lagen
                    .iter()
                    .filter(|&&u| {
                        u >= k.c + a.stoss * i as f64 / 3.
                            && u <= k.c + a.stoss * (i + 1) as f64 / 3.
                    })
                    .count()
            });
            e.info(format!(
                "8.7.4 · {ort} · {} Bügel · äußere Drittel {} / {} · je Schenkel {:.2} mm²",
                lagen.len(),
                enden[0],
                enden[1],
                fl(k.buegel)
            ));
            e.check(
                lagen.len() >= 3
                    && lagen.windows(3).all(|p| gleich(p[1] - p[0], p[2] - p[1]))
                    && enden
                        .iter()
                        .all(|&n| n as f64 * fl(k.buegel) >= fl(k.d) / 2.),
                format!("{ort} · Querbewehrung am Stoß unzureichend."),
            );
        }
        if !t.zwischen && (k.ny > 2 || k.nz > 2) {
            e.offen("Bei ungestützten Zwischenstäben Nähe zu den Eckrückhaltungen und tatsächliche Anlage prüfen.");
        }
        let mut vorher: Vec<(f64, Vec<Punkt>)> = vec![];
        for (i, (kurve, offset, art)) in kurven.iter().enumerate() {
            let (offset, art) = (*offset, *art);
            let nr = format!("B{}", i + 1);
            let plan = kurve.punkte();
            for &[y, z] in &plan {
                ok(
                    y.min(d.b - y).min(z).min(d.h - z) >= c + k.buegel / 2. - 1e-6,
                    "Bügel unterschreitet Deckung.",
                )?;
            }
            for l in e.pos.iter().filter(|l| !l.stab.is_empty()) {
                for &pt in &l.stab {
                    let sp = kurve.abstand(pt) - (l.d + k.buegel) / 2.;
                    ok(sp>=-1e-6,&format!("{nr} ↔ {} · y/z {:.1}/{:.1} mm · Überschneidung {:.3} mm. Einrückung, Schloss oder Rolle korrigieren.",l.nr,pt[0],pt[1],-sp))?;
                }
            }
            if art == 2 {
                for (o, pts) in &vorher {
                    if *o == offset {
                        ok(
                            pts.iter().all(|&p| kurve.abstand(p) >= k.buegel + 0.03),
                            "Zwischenbügel überlagern sich.",
                        )?;
                    }
                }
                vorher.push((offset, plan.clone()));
            }
            if art < 2 {
                for &pt in &punkte {
                    if (gleich(pt[0], rand) || gleich(pt[0], d.b - rand))
                        && (gleich(pt[1], rand) || gleich(pt[1], d.h - rand))
                    {
                        e.check(
                            kurve.abstand(pt) <= (k.d + k.buegel) / 2. + 0.5,
                            "9.5.3 · Eckstab ohne unmittelbare Anlage. Einrückung prüfen.",
                        );
                    }
                }
            }
            let form = match art {
                0 if ring => "Ring · Naht z−",
                1 if ring => "Ring · Naht z+",
                0 => "Außenbügel A",
                1 => "Außenbügel B",
                _ => "Zwischenbügel",
            };
            let details = if ring && art < 2 {
                format!(
                    "Achsen {:.2} × {:.2} · 4×90° · Rolle {} mm · Naht mittig nach Biegen",
                    d.b - 2. * k.c - k.buegel,
                    d.h - 2. * k.c - k.buegel,
                    t.rolle
                )
            } else if art < 2 {
                format!(
                    "Achsen {:.2} × {:.2} · 4×90° · 2×135° · Öffnung {}",
                    d.b - 2. * k.c - k.buegel,
                    d.h - 2. * k.c - k.buegel,
                    t.spalt
                )
            } else {
                format!("2×180° · Achsgerade {:.2}", kurve.gerade_mm - 2. * t.haken)
            };
            let mut pos = Pos::neu(
                nr.into(),
                form,
                k.buegel,
                kurve.gerade_mm,
                kurve.bogen_mm,
                if ring && art < 2 {
                    details
                } else {
                    format!("{details} · D {} · Enden 2×{} mm", t.rolle, t.haken)
                },
            );
            pos.plan = plan;
            pos.x = x
                .iter()
                .enumerate()
                .filter(|(i, _)| art == 2 || i % 2 == art)
                .map(|(_, x)| x + offset)
                .collect();
            e.push(pos)
        }
        quer(self, d, t, &mut e, frei, rand)?;
        korbquer::pruefen(self, &mut e, &kurven, &x)?;
        if self.quer.is_none() {
            e.offen("Ausknicken konstruktiv nach 9.5.3 geprüft. Bügelschluss, Hakenumschlingung und Anschlusskörper gesondert nachweisen.");
        }
        Ok(e)
    }
}
