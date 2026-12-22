//! Plattenschub im gedrehten Verlegesystem. Alle Lasten je Element und Kombination getrennt.
use super::{ec2, geometrie, randstahl, Feld, Last, Ort, Punkt, R};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
#[path = "plattenschub/form.rs"]
mod form;
#[path = "plattenschub/sicht.rs"]
mod sicht;
#[cfg(test)]
#[path = "plattenschub/tests.rs"]
mod tests;
pub(super) use sicht::{anzeigen, bericht, zeigen};
macro_rules! daten{($n:ident{$($a:ident:$b:ty),*})=>{
#[derive(Default,Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct $n{$($a:$b),*}
}}
daten!(Eingabe{ausgabe:String,beleg:String,breite:f64,cot:f64,lbd:f64,zugbeleg:String,auflager:String,at:Option<At>,marken:Vec<Marke>,zonen:Vec<Zone>});
daten!(At {
    nu1: f64,
    alpha: f64,
    cot_min: f64,
    cot_max: f64,
    z: f64,
    rho0: f64,
    rho1: f64,
    hmin: f64,
    sl: f64,
    st: f64,
    sl_mm: f64,
    st_mm: f64,
    bh: f64
});
daten!(Marke {
    von: Punkt,
    bis: Punkt,
    beleg: String
});
daten!(Zone {
    name: String,
    y: bool,
    oben: bool,
    start: f64,
    n: usize,
    s: f64,
    quer: f64,
    paare: usize,
    d: f64,
    rolle: f64,
    haken: f64,
    rolle_min: f64,
    haken_min: f64,
    beleg: String
});
#[derive(Default, Clone, Debug, Serialize)]
pub(super) struct Ergebnis {
    pub offen: Vec<String>,
    pub fehler: Vec<String>,
    pub kg: f64,
    pub staebe: Vec<Buegel>,
    zeilen: Vec<Zeile>,
    profil: Vec<String>,
    ringe: Vec<Vec<Punkt>>,
    elemente: BTreeMap<usize, Vec<Punkt>>,
    details: Vec<Detail>,
    spitzen: BTreeSet<usize>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Buegel {
    pub pos: usize,
    pub form: String,
    pub bezug: String,
    pub d: f64,
    pub mm: f64,
    pub kg: f64,
    pub lokal_mm: Vec<Ort>,
    pub punkte_m: Vec<Ort>,
    pub rolle_mm: Option<f64>,
    pub schenkel_mm: Option<f64>,
    pub achshoehe_mm: Option<f64>,
    pub lbd_mm: f64,
}
#[derive(Clone, Debug, Serialize)]
struct Detail {
    zone: String,
    pos: usize,
    anzahl: usize,
    feld: [Punkt; 2],
    y: bool,
    sl: f64,
    st: f64,
    asw: f64,
    kg: f64,
    bindung: String,
}
#[derive(Clone, Debug, Serialize)]
struct Zeile {
    element: usize,
    baryzentrisch: Option<[f64; 3]>,
    fall: String,
    werte: [f64; 8],
    lage: [f64; 4],
    biegezug: Option<[f64; 4]>,
    mit_zusatz: Option<[f64; 4]>,
    richtungen: Vec<Wert>,
    zone: Option<String>,
    offen: Vec<String>,
}
#[derive(Clone, Debug, Default, Serialize)]
struct Wert {
    richtung: String,
    winkel: f64,
    v: f64,
    m: f64,
    scp: f64,
    d: f64,
    z: f64,
    rho: f64,
    vmin: f64,
    vrc: f64,
    vcc: f64,
    cot_limit: f64,
    vmax: f64,
    min: f64,
    bedarf: f64,
    s_l: f64,
    s_t: f64,
    delta_zug: f64,
    as_zusatz: f64,
    vorhanden: f64,
    vr_s: f64,
    eta: Option<f64>,
}
const DE: &str = "DIN EN 1992-1-1:2011-01 + A1:2015-03 + NA:2013-04 + NA/A1:2015-12";
const AT: &str = "ÖNORM EN 1992-1-1:2015-02-15 + ÖNORM B 1992-1-1:2018-01-01";
fn check(ok: bool, s: &str) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn da(s: &str) -> bool {
    !s.trim().is_empty() && s.len() < 4096
}
fn fl(d: f64) -> f64 {
    d * d * PI / 4.
}
fn feld(r: &[Punkt]) -> [Punkt; 2] {
    geometrie::grenzen(r)
}
fn beruehrt([a, b]: [Punkt; 2], [c, d]: [Punkt; 2]) -> bool {
    (0..2).all(|j| a[j] <= d[j] && b[j] >= c[j])
}
impl Eingabe {
    fn pruefen(&self, f: &Feld) -> R<()> {
        let h = f.dicke_mm;
        check(
            !f.eingabe.wand
                && da(&self.beleg)
                && self.lbd >= 0.
                && self.lbd < 10000.
                && (self.lbd == 0.
                    || da(&self.zugbeleg)
                        && self.lbd >= f.eingabe.stab_mm.into_iter().fold(10., f64::max) * 10.)
                && (1. ..=3.).contains(&self.cot)
                && self.breite > 0.
                && self.breite <= 1e6
                && self.zonen.len() <= 64
                && self.marken.len() <= 256,
            "Vollplatte, Bezugsbreite, cot θ, Quelle und gegebenenfalls lbd-Beleg ergänzen",
        )?;
        let [a, b] = feld(&f.grundriss()[0]);
        check(
            self.breite <= (b[0] - a[0]).min(b[1] - a[1]) + 1e-5,
            "Netto-Bauteilbreite größer als die kleinere Plattenabmessung",
        )?;
        for m in &self.marken {
            check(
                da(&m.beleg)
                    && (0..2).all(|j| m.von[j] < m.bis[j])
                    && beruehrt([a, b], [m.von, m.bis]),
                "Auflagerzone und Beleg prüfen",
            )?
        }
        if f.land == "DE" {
            check(
                self.ausgabe == DE
                    && self.at.is_none()
                    && !self.beleg.contains("ÖNORM")
                    && self.breite >= 4. * h,
                "DE · Generation 1 wählen. Bei b/h < 4 Balkennachweis erforderlich",
            )?
        } else {
            let q = self.at.as_ref().ok_or("ÖNORM-Projektparameter fehlen")?;
            check(f.land=="AT"&&self.ausgabe==AT&&!self.beleg.contains("DIN ")&&(0.1..=1.).contains(&q.nu1)&&(0.1..=1.25).contains(&q.alpha)&&q.cot_min>=1.&&self.cot>=q.cot_min&&self.cot<=q.cot_max&&q.cot_max<=3.&&(0.4..=0.95).contains(&q.z)&&(0. ..=0.02).contains(&q.rho0)&&q.rho1>=q.rho0&&(0.0001..=0.02).contains(&q.rho1)&&(100. ..=1000.).contains(&q.hmin)&&[q.sl,q.st].iter().all(|v|(0.1..=2.).contains(v))&&[q.sl_mm,q.st_mm].iter().all(|v|(20. ..=2000.).contains(v))&&q.bh>=1.&&self.breite>=q.bh*h,"ÖNORM · Ausgabe, Faktoren, Abstände und Anwendungsbereich nach Projektbeleg prüfen")?
        }
        Ok(())
    }
}
struct Modell<'a> {
    f: &'a Feld,
    v: &'a Eingabe,
    lagen: [[f64; 3]; 4],
    regel: [f64; 5],
}
impl Modell<'_> {
    // ρ nur aus realen, über beide Schnittseiten um lbd+d durchlaufenden Stäben.
    // Ungünstigerer Wert beider Seiten, keine günstige Annahme aus Vorzeichenwechseln.
    fn stahl(&self, p: &geometrie::Verlegung, [lo, hi]: [Punkt; 2]) -> [f64; 4] {
        let mut a = [0.; 4];
        if self.v.lbd <= 0. {
            return a;
        }
        for s in &p.staebe {
            let j = s.lage % 2;
            let d = self.f.dicke_mm - self.lagen[s.lage][2];
            let l = self.v.lbd + d;
            if s.a[j].min(s.b[j]) <= lo[j] - l
                && s.a[j].max(s.b[j]) >= hi[j] + l
                && s.a[1 - j] >= lo[1 - j]
                && s.a[1 - j] < hi[1 - j]
            {
                a[s.lage] += fl(s.d) * 1000. / (hi[1 - j] - lo[1 - j]).max(1.)
            }
        }
        for i in 0..4 {
            a[i] = a[i].min(p.abstand_mm[i].map_or(0., |s| fl(self.lagen[i][0]) * 1000. / s))
        }
        a
    }
    fn richtung(
        &self,
        l: &Last,
        a: [f64; 4],
        theta: f64,
        name: &str,
        zone: Option<&Detail>,
    ) -> Wert {
        let [nx, ny, nxy, mx, my, mxy, qx, qy] = l.werte;
        let (s, c) = theta.sin_cos();
        let h = self.f.dicke_mm;
        let v = (qx * c + qy * s).abs();
        let m = mx * c * c + my * s * s + 2. * mxy * s * c;
        let scp = -(nx * c * c + ny * s * s + 2. * nxy * s * c).max(0.) / h;
        let [fck, fyk, gc, gs, acc] = self.f.eingabe.material();
        let fcd = fck * acc / gc;
        let fyd = fyk / gs;
        let [crdc, k1, v600, v800, fctm] = self.regel;
        let mut d = h;
        let mut dmax = 0f64;
        let mut z = h;
        let mut rho = 0.02f64;
        for j in 0..2 {
            let mut as_l = 0.;
            for (i, w) in [c * c, s * s].into_iter().enumerate() {
                if w < 1e-12 {
                    continue;
                }
                let k = i + j * 2;
                let tiefe = h - self.lagen[k][2];
                let [dia, _, u] = self.lagen[i + 2 - j * 2];
                let cv = u - dia / 2.;
                d = d.min(tiefe);
                dmax = dmax.max(tiefe);
                as_l += a[k] * w / tiefe;
                z = z.min(if let Some(p) = &self.v.at {
                    p.z * tiefe
                } else {
                    (0.9 * tiefe).min((tiefe - 2. * cv).max(tiefe - cv - 30.))
                })
            }
            rho = rho.min(as_l / 1000.);
        }
        let k = (1. + (200. / dmax).sqrt()).min(2.);
        let vmin = (v600 + (v800 - v600) * ((dmax - 600.) / 200.).clamp(0., 1.))
            * k.powf(1.5)
            * fck.sqrt();
        let vrc = (vmin.max(crdc * k * (100. * rho * fck).cbrt()) + k1 * scp) * d;
        let ctheta = self.v.cot;
        let need = v > vrc + 1e-8;
        let mut vcc = 0.;
        let (cot_limit, nu, alpha, min) = if let Some(q) = &self.v.at {
            (
                q.cot_max,
                q.nu1,
                q.alpha,
                if need { q.rho1 } else { q.rho0 },
            )
        } else {
            vcc = 0.24 * fck.cbrt() * (1. - 1.2 * scp / fcd) * z;
            let limit = if v <= vcc {
                3.
            } else {
                ((1.2 + 1.4 * scp / fcd) / (1. - vcc / v)).min(3.)
            };
            let r = (self.v.breite / h - 4.).clamp(0., 1.);
            (
                limit,
                0.75 * (1.1 - fck / 500.).min(1.),
                1.,
                0.16 * fctm / fyk * (1. - if need { 0.4 * r } else { r }),
            )
        };
        let vmax = alpha * nu * fcd * z / (ctheta + 1. / ctheta);
        let min = min * 1e6;
        let bedarf = if need && z > 0. {
            (1_000_000. * v / (z * fyd * ctheta)).max(min)
        } else {
            min
        };
        let (s_l, s_t) = if let Some(q) = &self.v.at {
            ((d * q.sl).min(q.sl_mm), (d * q.st).min(q.st_mm))
        } else {
            (
                h * if v <= 0.3 * vmax {
                    0.7
                } else if v <= 0.6 * vmax {
                    0.5
                } else {
                    0.25
                },
                h,
            )
        };
        let vorhanden = zone.map_or(0., |q| q.asw);
        let vr_s = vorhanden * z * fyd * ctheta / 1_000_000.;
        let delta_zug = if need { 0.5 * v * ctheta } else { 0. };
        let eta = if vmax <= 0. || vrc <= 0. || bedarf > 0. && vorhanden == 0. {
            None
        } else {
            Some(
                (v / vmax)
                    .max(if need { v / vr_s } else { v / vrc })
                    .max(if min > 0. { min / vorhanden } else { 0. }),
            )
        };
        Wert {
            richtung: name.into(),
            winkel: theta.to_degrees(),
            v,
            m,
            scp,
            d,
            z,
            rho,
            vmin,
            vrc,
            vcc,
            cot_limit,
            vmax,
            min,
            bedarf,
            s_l,
            s_t,
            delta_zug,
            as_zusatz: delta_zug * 1000. / fyd,
            vorhanden,
            vr_s,
            eta,
        }
    }
}
impl Ergebnis {
    pub(super) fn anzahl(&self) -> usize {
        self.details.len()
    }
}
pub(super) fn rechnen(
    v: &Eingabe,
    f: &Feld,
    p: &geometrie::Verlegung,
    lasten: &[Last],
    gzt: &ec2::Ergebnis,
    rand: Option<&randstahl::Ergebnis>,
) -> R<Ergebnis> {
    v.pruefen(f)?;
    let mut e = Ergebnis {
        ringe: f.grundriss(),
        ..Default::default()
    };
    let model = Modell {
        f,
        v,
        lagen: ec2::lagen(&f.eingabe, f.dicke_mm)?,
        regel: f.eingabe.schubwerte(),
    };
    let [fck, fyk, gc, gs, acc] = f.eingabe.material();
    e.profil.push(format!(
        "{} · {} · {} · Breite {:.1} mm · h {:.1} mm · cot θ {:.3}",
        v.ausgabe, f.region, v.beleg, v.breite, f.dicke_mm, v.cot
    ));
    let [cr, k1, v6, v8, fctm] = model.regel;
    e.profil.push(format!("6.2.2 · CRd,c {cr:.5} · k1 {k1:.4} · Mindestbeiwerte {v6:.5} / {v8:.5} · fctm {fctm:.3} MPa"));
    e.profil.push(format!(
        "fck {fck} · fyk {fyk} · γc {gc} · γs {gs} · αcc {acc} · lbd {:.1} mm · {}",
        v.lbd, v.zugbeleg
    ));
    if v.lbd <= 0. {
        e.offen.push("Keine belegte Weiterführung · ρl = 0".into())
    }
    if let Some(at) = &v.at {
        e.profil.push(format!(
            "AT · ν1 {} · αcw {} · z/d {} · ρmin {} / {} · hmin {} · {}",
            at.nu1, at.alpha, at.z, at.rho0, at.rho1, at.hmin, v.beleg
        ))
    }
    if f.netz.is_empty() {
        e.elemente.insert(0, e.ringe[0].clone());
        e.offen.push(
            "Manuelle Flächenwerte · lokale Auflager, Lastkonzentrationen und Schubspitzen fehlen"
                .into(),
        )
    } else {
        for a in &f.netz {
            e.elemente
                .insert(a.id, a.punkte.iter().map(|q| f.lokal(*q)).collect());
        }
    }
    for m in &v.marken {
        e.profil.push(format!(
            "D-Bereich · {} · {:.1}/{:.1} bis {:.1}/{:.1}",
            m.beleg, m.von[0], m.von[1], m.bis[0], m.bis[1]
        ))
    }
    if !v.zonen.is_empty() {
        form::bauen(&model, p, rand, &mut e)?
    }
    check(
        e.elemente.len().saturating_mul(p.staebe.len()) <= 60_000_000,
        "Zu viele Stab-/Elementpaare für den örtlichen Verankerungsabgleich",
    )?;
    let mut bewehrung = BTreeMap::new();
    let mut spitzen = BTreeMap::new();
    for (&id, dreieck) in &e.elemente {
        let ext = feld(dreieck);
        bewehrung.insert(id, (ext, model.stahl(p, ext)));
        if v.marken.iter().any(|m| beruehrt(ext, [m.von, m.bis])) {
            e.spitzen.insert(id);
        }
    }
    let mut kombifehler = BTreeSet::new();
    let mut bedarf = BTreeSet::new();
    let mut druck = BTreeSet::new();
    let mut teilung = BTreeSet::new();
    let mut unklar = BTreeSet::new();
    for quelle in lasten.iter().filter(|l| l.art == "ULS_STR") {
        let mut teil = quelle.clone();
        teil.feld = None;
        let orte = quelle.stationen()?;
        if e.zeilen.len() + orte.len() > 300_000 {
            return Err("Mehr als 300.000 Prüforte für den örtlichen Plattenschub. Aufteilung und Fallzahl prüfen.".into());
        }
        let bedarfsorte = gzt.schub_lasten.get(&(quelle.element, quelle.fall.clone()));
        if bedarfsorte.is_some_and(|x| x.len() != orte.len()) {
            return Err("Biegezug und Schub haben unterschiedliche Prüfstellen.".into());
        }
        for (nummer, (baryzentrisch, werte)) in orte.into_iter().enumerate() {
            teil.werte = werte;
            let l = &teil;
            let (ext, as_l) = *bewehrung
                .get(&l.element)
                .ok_or("Schub · FEM-Element fehlt")?;
            let mut offen = vec![];
            let zone = e.details.iter().find(|q| {
                (0..2).all(|j| q.feld[0][j] <= ext[0][j] + 1e-6 && q.feld[1][j] >= ext[1][j] - 1e-6)
            });
            let theta = l.werte[7].atan2(l.werte[6]);
            let mut richtungen = vec![
                model.richtung(l, as_l, 0., "X", zone),
                model.richtung(l, as_l, PI / 2., "Y", zone),
                model.richtung(l, as_l, theta, "Q", zone),
            ];
            let mut peak = Wert::default();
            let mut kritisch = -1.;
            for a in 0..180 {
                let w = model.richtung(l, as_l, (a as f64).to_radians(), "Raster", zone);
                let eta = w.v / w.vrc.max(1e-8);
                if eta > kritisch {
                    kritisch = eta;
                    peak = w
                }
            }
            richtungen.push(peak);
            let [nx, ny, nxy, _, _, _, qx, qy] = l.werte;
            let mut h = l.clone();
            let n = (nx + ny) / 2. + ((nx - ny) / 2.).hypot(nxy);
            let q = qx.hypot(qy);
            h.werte = [n, n, 0., 0., 0., 0., q / 2f64.sqrt(), q / 2f64.sqrt()];
            let arm = as_l.into_iter().fold(f64::INFINITY, f64::min);
            let d_min = model
                .lagen
                .iter()
                .map(|l| f.dicke_mm - l[2])
                .fold(f64::INFINITY, f64::min);
            let d_max = model
                .lagen
                .iter()
                .map(|l| f.dicke_mm - l[2])
                .fold(0., f64::max);
            let mut huelle = model.richtung(&h, [arm * d_min / d_max; 4], PI / 4., "Hülle", zone);
            huelle.winkel = 0.;
            let m = spitzen.entry(l.element).or_insert(0f64);
            *m = m.max(q);
            richtungen.push(huelle);
            let mut eng = false;
            let mut zug = 0f64;
            for w in &richtungen {
                if w.vmax <= 0. || w.v > w.vmax + 1e-6 {
                    druck.insert(l.element);
                }
                if w.vrc <= 0. || w.z <= 0. || w.cot_limit + 1e-8 < v.cot && w.bedarf > 0. {
                    unklar.insert(l.element);
                }
                if w.bedarf > w.vorhanden + 1e-6 {
                    bedarf.insert(l.element);
                }
                if w.bedarf > 0. {
                    zug = zug.max(w.as_zusatz);
                    if let Some(z) = zone {
                        let (s, c) = w.winkel.to_radians().sin_cos();
                        let (u, t) = if z.y {
                            (s.abs(), c.abs())
                        } else {
                            (c.abs(), s.abs())
                        };
                        let (sl, st) = if w.richtung == "Hülle" {
                            let r = z.sl.hypot(z.st);
                            (r, r)
                        } else {
                            (z.sl * u + z.st * t, z.st * u + z.sl * t)
                        };
                        if sl > w.s_l + 1e-6 || st > w.s_t + 1e-6 {
                            eng = true;
                            teilung.insert(l.element);
                        }
                    }
                }
            }
            if eng {
                offen.push("Projizierter Schenkelabstand zu groß".into())
            }
            if zug > 0. {
                offen.push(format!("Zusätzliche Längszugkraft · bis {zug:.2} mm²/m mit Biegezug überlagern und verankern"))
            }
            if zone.is_none() && richtungen.iter().any(|w| w.bedarf > 0.) {
                offen.push("Keine einzelne passende Zone deckt das ganze Element".into())
            }
            let biegezug = bedarfsorte.and_then(|w| w[nummer]);
            let mit_zusatz = biegezug.map(|a| a.map(|x| x + zug));
            if zug > 0. {
                if let Some(soll) = mit_zusatz {
                    if (0..4).any(|i| as_l[i] + 1e-6 < soll[i]) {
                        kombifehler.insert(l.element);
                        offen.push("Gleichzeitige Bewehrungsanforderung nicht mit weitergeführten Stäben gedeckt".into())
                    }
                } else {
                    offen.push("Kein rückgerechneter Bewehrungsbedarf für diese Kombination".into())
                }
            }
            e.zeilen.push(Zeile {
                baryzentrisch,
                biegezug,
                mit_zusatz,
                element: l.element,
                fall: l.fall.clone(),
                werte: l.werte,
                lage: as_l,
                richtungen,
                zone: zone.map(|q| q.zone.clone()),
                offen,
            })
        }
    }
    check(!e.zeilen.is_empty(), "STR-Kombination fehlt")?;
    if !f.netz.is_empty() {
        let mut kanten = BTreeMap::new();
        for (&id, pts) in &e.elemente {
            for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
                let key = |a: &Punkt| a.map(|x| (x * 1000.).round() as i64);
                let (a, b) = (key(a), key(b));
                if let Some(j) = kanten.insert((a.min(b), a.max(b)), id) {
                    if let (Some(&x), Some(&y)) = (spitzen.get(&id), spitzen.get(&j)) {
                        if x.max(y) > 2. * x.min(y) + 1e-6 {
                            e.spitzen.insert(if x > y { id } else { j });
                        }
                    }
                }
            }
        }
        if let Some((&j, _)) = spitzen.iter().max_by(|a, b| a.1.total_cmp(b.1)) {
            e.spitzen.insert(j);
        }
    }
    for (set, name) in [
        (&kombifehler, "Biegezug mit Zusatzkraft nicht gedeckt"),
        (&bedarf, "Schubstahl fehlt oder reicht nicht"),
        (&druck, "Druckstrebe überschritten"),
        (&teilung, "Schenkelabstand überschritten"),
        (
            &unklar,
            "Betonzug, Hebelarm oder cot θ außerhalb des Ansatzes",
        ),
    ] {
        if !set.is_empty() {
            e.fehler.push(format!(
                "{} · {} Elemente · {}",
                name,
                set.len(),
                set.iter()
                    .take(12)
                    .map(|a| a.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        }
    }
    if !e.spitzen.is_empty() {
        e.offen.push(format!("{} Elemente mit Extremwert, Sprung oder markiertem D-Bereich · Netzkonvergenz und Lastpfad nachweisen",e.spitzen.len()))
    }
    if da(&v.auflager) {
        e.profil.push(format!("Auflager · {}", v.auflager))
    } else {
        e.offen
            .push("Auflager- und Singularitätsabgleich fehlt".into())
    }
    if e.zeilen
        .iter()
        .any(|q| q.richtungen.iter().any(|w| w.delta_zug > 0.))
    {
        e.offen.push(
            "Zusatzlängszug nach 6.2.3 mit der gleichzeitigen Biege- und Membranwirkung nachweisen"
                .into(),
        )
    }
    e.offen.push("Durchstanzen, lokale Krafteinleitung und Schubspitzen separat prüfen. Keine automatische Freigabe.".into());
    Ok(e)
}
