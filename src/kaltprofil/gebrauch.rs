//! Gebrauchstauglichkeit mit reduzierter Biegesteifigkeit im gekoppelten
//! Gebäudemodell. Einwirkungsvektoren, Auflager, Gelenke und Eigengewicht
//! bleiben unverändert. Die Iteration verringert Steifigkeiten monoton.
use super::*;

pub(super) const NAMEN: [&str; 3] = ["SLS_CHAR", "SLS_FREQ", "SLS_QP"];
pub(super) const TITEL_FALL: [&str; 3] = ["Charakteristisch", "Häufig", "Quasi-ständig"];
#[derive(Clone, Debug, Serialize)]
pub(super) struct Reduktion {
    pub id: String,
    pub brutto: [f64; 5],
    pub reduziert: [f64; 5],
    pub i_eff_mm4: Ort,
    pub i_fic_mm4: Ort,
    pub sigma_gr_mpa: f64,
    pub faktor: f64,
    pub massgebend: String,
    pub x_m: f64,
}
pub(super) struct Global {
    pub netz: Netz,
    pub lauf: Lauf,
    pub schritte: usize,
    pub werte: BTreeMap<String, Reduktion>,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Maximum {
    pub x_m: f64,
    pub wert_mm: f64,
}
impl Maximum {
    fn wert(&mut self, x_m: f64, wert_mm: f64) {
        if wert_mm.abs() > self.wert_mm.abs() {
            self.x_m = x_m;
            self.wert_mm = wert_mm
        }
    }
}
#[derive(Debug, Serialize)]
pub(super) struct Nachweis {
    pub fall: String,
    pub art: &'static str,
    pub aktiv: bool,
    pub eta: Option<f64>,
    pub y: Maximum,
    pub z: Maximum,
    pub drill: torsion::Wert,
    pub sigma_gr_mpa: f64,
    pub warping: torsion::Verlauf,
    pub grenzen: Vec<Grenze>,
    pub massgebend: Option<usize>,
    pub verlauf: Vec<[f64; 3]>,
}
struct Modell<'a> {
    t: &'a Körper,
    g: Geometrie,
    w: Breiten,
    fy: f64,
    indizes: Vec<usize>,
}
fn koppeln(m: profil::Momente) -> Ort {
    [m.iy - m.iyz * m.iyz / m.iz, m.iz - m.iyz * m.iyz / m.iy]
}

// Größter Druck am Bruttoquerschnitt, einschließlich der Scheitel von
// N/A + My z/Iy − Mz y/Iz zwischen den FEM-Stützstellen.
fn druck(g: &Geometrie, f: &stabschnitt::Fall) -> R<(f64, f64)> {
    let mut max = (0., 0.);
    let t = (g.h - g.hw) / 2.;
    for (p, q) in torsion::elemente(f)? {
        for y in [
            -t * g.vorzeichen - g.brutto.y,
            (g.b - t) * g.vorzeichen - g.brutto.y,
        ] {
            for z in [-g.h / 2., g.h / 2.] {
                let wert = |x: Probe| {
                    -1000. * x.values[0] / g.brutto.a - 1e6 * x.values[4] * z / g.brutto.iy
                        + 1e6 * x.values[5] * y / g.brutto.iz
                };
                let x = (p.x_m + q.x_m) / 2.;
                let (a, b, c) = (wert(p), wert(torsion::innen(p, q, x)), wert(q));
                if a > max.0 {
                    max = (a, p.x_m)
                }
                if c > max.0 {
                    max = (c, q.x_m)
                }
                let k = 2. * (a - 2. * b + c);
                if k < 0. {
                    let t = (a - c + k) / (2. * k);
                    if t > 0. && t < 1. {
                        let x = p.x_m + t * (q.x_m - p.x_m);
                        let v = wert(torsion::innen(p, q, x));
                        if v > max.0 {
                            max = (v, x)
                        }
                    }
                }
            }
        }
    }
    Ok(max)
}
impl Modell<'_> {
    fn mindern(&self, m: &Netz, l: &Lauf, ursprung: &Netz) -> R<Reduktion> {
        let id = self.t.id.clone();
        let brutto = *ursprung
            .querschnitte
            .get(&id)
            .ok_or("Kaltprofil im GZG-Modell fehlt.")?;
        let alt = m.querschnitte[&id];
        let f = stabschnitt::auswerten(self.t, m, l, &self.indizes)?;
        let g = &self.g;
        let w = &self.w;
        let mut i_eff_mm4 = [g.brutto.iy, g.brutto.iz];
        let mut a_eff = g.brutto.a;
        let mut sigma_gr_mpa = 0.;
        let mut x_m = 0.;
        let mut massgebend = String::new();
        for (i, c) in f.cases.iter().enumerate() {
            if !NAMEN.contains(&m.familie(i)) {
                continue;
            }
            let (s, x) = druck(g, c)?;
            if s > sigma_gr_mpa {
                sigma_gr_mpa = s;
                x_m = x;
                massgebend = c.case.clone()
            }
            if s <= EPS {
                continue;
            }
            for p in &c.samples {
                let [n, _, _, _, my, mz] = p.values;
                let mut anwenden = |q: profil::Momente| {
                    let a = koppeln(q);
                    for j in 0..2 {
                        i_eff_mm4[j] = i_eff_mm4[j].min(a[j]);
                    }
                };
                if n < -EPS {
                    anwenden(w.druck.q);
                    a_eff = a_eff.min(w.druck.q.a)
                }
                if my.abs() > EPS {
                    anwenden(w.my(my).q)
                }
                if mz.abs() > EPS {
                    anwenden(w.mz(mz).q)
                }
            }
        }
        let faktor = (sigma_gr_mpa / self.fy).clamp(0., 1.);
        let i_fic_mm4: Ort = std::array::from_fn(|i| {
            let ig = [g.brutto.iy, g.brutto.iz][i];
            (ig - (ig - i_eff_mm4[i]) * faktor).min(alt[i + 1] * 1e12)
        });
        let reduziert = [
            (a_eff * 1e-6).min(alt[0]),
            i_fic_mm4[0] * 1e-12,
            i_fic_mm4[1] * 1e-12,
            g.j * 1e-12,
            alt[4],
        ];
        Ok(Reduktion {
            id,
            brutto,
            reduziert,
            i_eff_mm4,
            i_fic_mm4,
            sigma_gr_mpa,
            faktor,
            massgebend,
            x_m,
        })
    }
}
pub(super) fn system(e: &Eingabe, s: &System, m: &Netz, l: &Lauf) -> R<Global> {
    let mut modelle = vec![];
    for t in s
        .teile
        .iter()
        .filter(|t| t.rolle == Rolle::Tragend && t.kaltprofil.is_some())
    {
        let v = e.staebe.get(&t.id).ok_or_else(|| {
            format!(
                "{} · Für den gemeinsamen GZG-Lauf fehlt die Kaltprofilzuordnung.",
                t.id
            )
        })?;
        let g = modell::profil(t, v, &e.national)?;
        let w = Breiten::neu(&g, v.fy_mpa)?;
        modelle.push(Modell {
            t,
            g,
            w,
            fy: v.fy_mpa,
            indizes: modell::indizes(t, m),
        })
    }
    if modelle.is_empty() {
        return Err("Keine rechenbaren Kaltprofile im Tragwerk.".into());
    }
    let mut netz = m.clone();
    let mut lauf = None;
    let mut werte = BTreeMap::new();
    for schritt in 1..=12 {
        let mut delta = 0_f64;
        for g in &modelle {
            let r = g.mindern(&netz, lauf.as_ref().unwrap_or(l), m)?;
            let alt = netz.querschnitte[&r.id];
            for j in 0..4 {
                delta = delta.max((alt[j] - r.reduziert[j]).abs() / alt[j]);
            }
            werte.insert(r.id.clone(), r);
        }
        for r in werte.values() {
            netz.querschnitte.insert(r.id.clone(), r.reduziert);
        }
        let neu = fem::rechnen(&netz, false)
            .map_err(|x| format!("GZG mit wirksamen Steifigkeiten · {x}"))?;
        if neu.faelle.len() != netz.faelle.len()
            || neu.faelle.iter().any(|f| !gueltig(f.fehler, 0., 1e-5))
        {
            return Err("GZG-Lauf außerhalb der Gleichgewichtstoleranz.".into());
        }
        if delta < 1e-5 {
            return Ok(Global {
                netz,
                lauf: neu,
                schritte: schritt,
                werte,
            });
        }
        lauf = Some(neu);
    }
    Err("Wirksame Steifigkeiten im GZG nach zwölf Schritten nicht stabil. Gekoppelte Berechnung prüfen.".into())
}

fn wert([a, b, c, d, e]: [f64; 5], x: f64) -> f64 {
    (((e * x + d) * x + c) * x + b) * x + a
}
fn extremen(p: [f64; 5]) -> Vec<f64> {
    let [_, b, c, d, e] = p;
    let ableitung = |x: f64| ((4. * e * x + 3. * d) * x + 2. * c) * x + b;
    let mut stellen = vec![0., 1.];
    let mut teil = |x: f64| {
        if x > 0. && x < 1. {
            stellen.push(x)
        }
    };
    if e == 0. {
        if d != 0. {
            teil(-c / (3. * d))
        }
    } else {
        let diskr = 9. * d * d - 24. * e * c;
        if diskr >= 0. {
            let r = -3. * d - diskr.sqrt().copysign(d);
            if r == 0. {
                teil(-d / (4. * e))
            } else {
                teil(r / (12. * e));
                teil(2. * c / r)
            }
        }
    }
    stellen.sort_by(f64::total_cmp);
    let mut pruefen = stellen.clone();
    for f in stellen.windows(2) {
        let (mut a, mut v) = (f[0], f[1]);
        let vor = ableitung(a);
        if vor * ableitung(v) >= 0. {
            continue;
        }
        for _ in 0..48 {
            let x = (a + v) / 2.;
            if vor * ableitung(x) > 0. {
                a = x
            } else {
                v = x
            }
        }
        pruefen.push((a + v) / 2.)
    }
    pruefen
}
impl Global {
    pub fn auswerten(
        &self,
        t: &Körper,
        v: &Stab,
        n: &National,
        g: &Geometrie,
        indizes: &[usize],
    ) -> R<Vec<Nachweis>> {
        let r = stabschnitt::auswerten(t, &self.netz, &self.lauf, indizes)?;
        let i_fic = self.werte[&t.id].i_fic_mm4;
        let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
        let basis = stabschnitt::achsen(crate::system::minus(b, a));
        let m = &self.netz;
        let start = m.staebe[indizes[0]].0;
        let ende = m.staebe[*indizes.last().unwrap()].1;
        let mut nachweise = vec![];
        for (i, c) in r.cases.iter().enumerate() {
            let art = m.familie(i);
            let Some(art_nr) = NAMEN.iter().position(|&s| s == art) else {
                continue;
            };
            let f = &self.lauf.faelle[i];
            let lim = &v.gzg[art_nr];
            let dreh = modell::rotation(t, m, f, indizes)?;
            let torsion = torsion::berechnen(g, &v.torsion, c, dreh)?.bericht;
            let drill = torsion.verdrehung;
            let (sigma_gr_mpa, _) = druck(g, c)?;
            let mut max = [Maximum::default(); 2];
            let mut verlauf = vec![];
            let laenge = c.samples.last().ok_or("Schnittufer fehlen.")?.x_m;
            let mut grenzen = vec![];
            for (p, q) in torsion::elemente(c)? {
                let dl = q.x_m - p.x_m;
                let mut polynome = [[0.; 5]; 2];
                let (ka, kb, ..) = m.staebe[p.element_index];
                for j in [1, 2] {
                    let u = |k: usize| crate::polygon::dot(f.u[k], basis[j]);
                    let ort =
                        |x: f64, k: usize| u(k) - u(start) - x / laenge * (u(ende) - u(start));
                    let u0 = ort(p.x_m, ka);
                    let u1 = ort(q.x_m, kb);
                    let moment = if j == 1 { p.values[5] } else { -p.values[4] };
                    let a = dl * dl * 1e12 / (E * i_fic[2 - j]);
                    let p2 = 0.5 * a * moment;
                    let p3 = -a * dl * p.values[j] / 6.;
                    let p4 = -a * dl * (q.values[j] - p.values[j]) / 24.;
                    let poly = [u0, u1 - u0 - p2 - p3 - p4, p2, p3, p4];
                    polynome[j - 1] = poly;
                    for x in extremen(poly) {
                        max[j - 1].wert(p.x_m + x * dl, wert(poly, x));
                    }
                }
                for k in 0..=8 {
                    let x = k as f64 / 8.;
                    verlauf.push([p.x_m + x * dl, wert(polynome[0], x), wert(polynome[1], x)])
                }
            }
            if lim.aktiv {
                let grenze = |x: f64| if lim.relativ { laenge * 1000. / x } else { x };
                for (j, mx) in max.iter().enumerate() {
                    grenzen.push(Grenze::neu(
                        ["Durchbiegung y", "Durchbiegung z"][j],
                        "7.1 und 7.3 · Sehne A–B",
                        mx.wert_mm.abs(),
                        grenze([lim.y, lim.z][j]),
                        "mm",
                    ));
                }
                grenzen.push(Grenze::neu(
                    "Verdrehung",
                    "Projektgrenze",
                    drill.theta_mrad.abs(),
                    lim.drill_mrad,
                    "mrad",
                ));
                grenzen.push(Grenze::neu(
                    "Druckspannung am Bruttoquerschnitt",
                    "Elastische Anwendungsgrenze",
                    sigma_gr_mpa,
                    v.fy_mpa / n.gamma_ser,
                    "MPa",
                ));
            }
            let massgebend = if lim.aktiv {
                Some(maximum(&grenzen)?)
            } else {
                None
            };
            let eta = massgebend.map(|j| grenzen[j].eta);
            nachweise.push(Nachweis {
                fall: c.case.clone(),
                art,
                aktiv: lim.aktiv,
                eta,
                y: max[0],
                z: max[1],
                drill,
                sigma_gr_mpa,
                warping: torsion,
                grenzen,
                massgebend,
                verlauf,
            });
        }
        if !nachweise.iter().any(|f| f.aktiv) {
            return Err("Kein GZG-Fall der ausgewählten Familie vorhanden.".into());
        }
        Ok(nachweise)
    }
}
