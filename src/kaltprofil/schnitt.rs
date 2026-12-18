//! Gleichzeitige Querschnitts- und Stabilitätsnachweise je Ort und Fall.
use super::*;
use torsion::{Loesung, Wert};

#[derive(Debug, Serialize)]
pub(super) struct Widerstand {
    pub nt_kn: f64,
    pub nc_kn: f64,
    pub lambda_w: f64,
    pub fbv_mpa: f64,
    pub vw_kn: f64,
    pub m_pl_knm: f64,
    pub m_f_knm: [f64; 2],
    pub my_druck_knm: Ort,
    pub my_zug_knm: Ort,
    pub mz_druck_knm: Ort,
    pub mz_zug_knm: Ort,
}
impl Widerstand {
    pub fn neu(g: &Geometrie, w: &Breiten, v: &Stab, n: &National) -> R<Self> {
        let fy = v.fy_mpa;
        let fd = fy / n.gamma_m0;
        let lambda_w = 0.346 * g.hw / g.t * (fy / E).sqrt();
        let fbv_mpa = fy
            * if lambda_w <= 0.83 {
                0.58
            } else if lambda_w < 1.4 || v.steifer_steg {
                0.48 / lambda_w
            } else {
                0.67 / lambda_w.powi(2)
            };
        let vw_kn = g.hw * g.t * fbv_mpa / n.gamma_m0 / 1000.;
        let mut wpl = 0.;
        for p in &g.teile {
            for [a, b] in [[0., p.bp / 2.], [p.bp / 2., p.bp]] {
                p.integral(a, b, g.t, |o, da| wpl += da * o[1].abs())
            }
        }
        let m_pl_knm = wpl * fd / 1e6;
        // Für Mf nur die kleinere wirksame Gurtfläche ansetzen. Lippen
        // werden ignoriert. Abstand der beiden nächsten Eckmitten.
        let m_f_knm = std::array::from_fn(|i| {
            let y = &w.my[i];
            y.a_gurt_oben.min(y.a_gurt_unten) * g.platte(Teil::Steg).bp * fd / 1e6
        });
        if m_f_knm.iter().any(|&x| x <= 0. || x > m_pl_knm) || vw_kn <= 0. {
            return Err("Wirksame Gurtflächen oder Stegschubwiderstand unplausibel.".into());
        }
        Ok(Self {
            nt_kn: g.brutto.a * fd / 1000.,
            nc_kn: w.druck.q.a * fd / 1000.,
            lambda_w,
            fbv_mpa,
            vw_kn,
            m_pl_knm,
            m_f_knm,
            my_druck_knm: std::array::from_fn(|i| w.my[i].w_druck * fd / 1e6),
            my_zug_knm: std::array::from_fn(|i| w.my[i].w_zug * fd / 1e6),
            mz_druck_knm: std::array::from_fn(|i| w.mz[i].w_druck * fd / 1e6),
            mz_zug_knm: std::array::from_fn(|i| w.mz[i].w_zug * fd / 1e6),
        })
    }
}
#[derive(Debug, Serialize)]
pub(super) struct Schnitt {
    pub x_m: f64,
    pub ufer: &'static str,
    pub element: usize,
    pub kraefte: [f64; 6],
    pub torsion: Wert,
    pub dmz_knm: f64,
    pub mz_eff_knm: f64,
    pub sigma_mpa: f64,
    pub tau_mpa: f64,
    pub sigma_v_mpa: f64,
    pub grenzwerte: Vec<Grenze>,
    pub massgebend: usize,
    pub eta: f64,
}
pub(super) struct Daten<'a> {
    pub g: &'a Geometrie,
    pub w: &'a Breiten,
    pub r: &'a Widerstand,
    pub k: &'a Stabilitaet,
    pub v: &'a Stab,
    pub n: &'a National,
}
impl Daten<'_> {
    fn pruefen(&self, p: &Probe, t: Wert, offen: &mut BTreeSet<String>) -> R<Schnitt> {
        let (g, w, r, k, v) = (self.g, self.w, self.r, self.k, self.v);
        let [n, vy, vz, _, my, mz] = p.values;
        let fd = v.fy_mpa / self.n.gamma_m0;
        let druck = n < 0.;
        let dmz = if druck { w.enz * n / 1000. } else { 0. };
        let mze = mz + dmz;
        let iy = (my < 0.) as usize;
        let iz = (mze < 0.) as usize;
        let myd = r.my_druck_knm[iy];
        let myz = r.my_zug_knm[iy];
        let mzd = r.mz_druck_knm[iz];
        let mzz = r.mz_zug_knm[iz];
        let m_d = my.abs() / myd + mze.abs() / mzd;
        let m_z = my.abs() / myz + mze.abs() / mzz;
        let nrd = if druck { r.nc_kn } else { r.nt_kn };
        let eta_n = n.abs() / nrd;
        let eta_v = vz.abs() / r.vw_kn;
        let m_abs = my.abs() / myd.min(myz) + mze.abs() / mzd.min(mzz);
        let mut u = vec![
            Grenze::neu(
                if druck {
                    "Druck"
                } else {
                    "Zug ohne Querschnittsschwächung"
                },
                if druck { "6.1.3" } else { "6.1.2" },
                n.abs(),
                nrd,
                "kN",
            ),
            Grenze::neu("Stegschub", "6.8 und Tabelle 6.1", vz.abs(), r.vw_kn, "kN"),
        ];
        if druck {
            u.push(Grenze::anteil(
                "Druck und Biegung · Druckrand",
                "6.25",
                eta_n + m_d,
            ));
            u.push(Grenze::anteil(
                "Druck und Biegung · Zugrand",
                "6.26",
                (m_z - eta_n).max(0.),
            ));
        } else {
            u.push(Grenze::anteil(
                "Zug und Biegung · Zugrand",
                "6.23",
                eta_n + m_z,
            ));
            u.push(Grenze::anteil(
                "Zug und Biegung · Druckrand",
                "6.24",
                (m_d - eta_n).max(0.),
            ));
        }
        if eta_v > 0.5 {
            let abminderung = (1. - r.m_f_knm[iy] / r.m_pl_knm) * (2. * eta_v - 1.).powi(2);
            u.push(Grenze::anteil(
                "N, Biegung und hoher Stegschub",
                "6.27 · mit zusätzlichem Betrag der schwachen Biegeachse",
                eta_n + m_abs + abminderung,
            ));
        }
        // Obere Schranken über die Querschnittskoordinate. Sämtliche
        // Beanspruchungen gehören zu einem einzigen Stabschnitt.
        let sigma = fd * (eta_n + m_abs) + t.sigma_w_mpa;
        let tau =
            1000. * (vy.abs() * g.schub_vy + vz.abs() * g.schub_vz) + t.tau_t_mpa + t.tau_w_mpa;
        let sigma_v = sigma.hypot(3_f64.sqrt() * tau);
        u.push(Grenze::neu(
            "Längsspannung einschließlich Wölbung",
            "6.11a und 6.12a · Betragssumme",
            sigma,
            fd,
            "MPa",
        ));
        u.push(Grenze::neu(
            "Schubspannung einschließlich Torsion",
            "6.11b und 6.12b · Betragssumme",
            tau,
            fd / 3_f64.sqrt(),
            "MPa",
        ));
        u.push(Grenze::neu(
            "Vergleichsspannung",
            "6.11c · ungünstige Hülle im Querschnitt",
            sigma_v,
            1.1 * fd,
            "MPa",
        ));
        if druck {
            u.push(Grenze::neu(
                k.massgebend,
                "6.2.2 und 6.2.3",
                n.abs(),
                k.n_b_rd_kn,
                "kN",
            ))
        }
        u.push(Grenze::neu(
            "Biegedrillknicken um y",
            "6.2.4",
            my.abs(),
            k.m_b_rd_knm,
            "kNm",
        ));
        let eta_ax = if druck { n.abs() / k.n_b_rd_kn } else { eta_n };
        let eta_y = my.abs() / k.m_b_rd_knm;
        let eta_z = mze.abs() / k.m_z_rd_knm[iz];
        if mze.abs() > EPS {
            if !v.halt.schwache_achse || !beleg(&v.halt.interaktion) {
                return Err("Schwache Biegung, auch durch Schwerpunktverschiebung. Halterung und Interaktion beider Achsen belegen.".into());
            }
            u.push(Grenze::neu(
                "Biegung um z einschließlich eNz",
                "6.1.4",
                mze.abs(),
                k.m_z_rd_knm[iz],
                "kNm",
            ));
        }
        if mze.abs() > EPS && my.abs() > EPS {
            u.push(Grenze::anteil(
                "N und zweiachsige Biegung · Zusatzvergleich",
                "Erweiterte Betragssumme, gesonderter Nachweis erforderlich",
                eta_ax.powf(0.8) + eta_y.powf(0.8) + eta_z.powf(0.8),
            ));
            offen.insert("Zweiachsige Stabilität. Gleichung 6.36 ist einachsig. Der zusätzliche Vergleich beider Momentenanteile ersetzt keinen räumlichen Stabilitätsnachweis.".into());
        } else if n.abs() > EPS && my.abs().max(mze.abs()) > EPS {
            u.push(Grenze::anteil(
                "Normalkraft und Biegung",
                "6.36 und 6.3",
                eta_ax.powf(0.8) + eta_y.max(eta_z).powf(0.8),
            ));
        }
        if vy.abs() > EPS {
            offen.insert("Querkräfte in Flanschrichtung. Der elastische Schubfluss ist berücksichtigt. Lokale Krafteinleitung und Plattenstabilität der Gurte zusätzlich prüfen.".into());
        }
        if t.t_knm.abs() > EPS || t.b_knm2.abs() > EPS {
            if v.halt.kippen == Kippen::Gabel {
                return Err("Beanspruchung durch Torsion vorhanden. Kippmoment unter Berücksichtigung der Torsion oder durchgehende Kipphalterung belegen.".into());
            }
            offen.insert("Wölbtorsion wird am Einzelstab aus dem globalen Schnittverlauf ermittelt. Übertragung der Zusatzreaktionen, Aussteifung und Rückwirkung auf den Rahmen prüfen.".into());
        }
        // EN 1993-1-3 5.4. Größere Randspannung des Bruttoquerschnitts
        // anstelle der mittleren Flanschspannung als obere Schranke.
        let sigma_a = 1000. * n.abs() / g.brutto.a
            + my.abs() * 1e6 * g.hw / (2. * g.brutto.iy)
            + mz.abs()
                * 1e6
                * g.brutto
                    .y
                    .abs()
                    .max((g.bw * g.vorzeichen - g.brutto.y).abs())
                / g.brutto.iz;
        let u_f = 2. * (sigma_a / E).powi(2) * g.b.powi(4) / (g.t.powi(2) * g.hw / 2.);
        if u_f >= 0.05 * g.h {
            return Err(format!("Flanscheindrehen nach 5.4 am Ort x = {:.4} m erreicht die Anwendungsgrenze. Gekoppelte Berechnung erforderlich.",p.x_m));
        }
        u.push(Grenze::neu(
            "Eindrehen der Gurte · Anwendungsgrenze",
            "5.3a",
            u_f,
            0.05 * g.h,
            "mm",
        ));
        let massgebend = maximum(&u)?;
        let eta = u[massgebend].eta;
        Ok(Schnitt {
            x_m: p.x_m,
            ufer: p.side,
            element: p.element_index,
            kraefte: p.values,
            torsion: t,
            dmz_knm: dmz,
            mz_eff_knm: mze,
            sigma_mpa: sigma,
            tau_mpa: tau,
            sigma_v_mpa: sigma_v,
            grenzwerte: u,
            massgebend,
            eta,
        })
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Lagerwert {
    pub x_m: f64,
    pub f_kn: f64,
    pub my_knm: f64,
    pub ss_mm: f64,
    pub c_mm: f64,
    pub gegendruck: bool,
    pub abstand_mm: Option<f64>,
    pub beiwerte: [f64; 5],
    pub gleichung: &'static str,
    pub rw_kn: f64,
    pub grenzen: Vec<Grenze>,
    pub massgebend: usize,
    pub eta: f64,
}
pub(super) fn kraefte(f: &stabschnitt::Fall) -> R<Vec<(f64, f64, f64)>> {
    let elemente = torsion::elemente(f)?;
    let mut lasten = vec![];
    for i in 0..=elemente.len() {
        let links = i.checked_sub(1).map(|k| elemente[k].1);
        let rechts = elemente.get(i).map(|e| e.0);
        let x = links.or(rechts).unwrap().x_m;
        let kraft = links.map_or(0., |p| p.values[2]) - rechts.map_or(0., |p| p.values[2]);
        let m = links
            .into_iter()
            .chain(rechts)
            .map(|p| p.values[4])
            .max_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap();
        if kraft.abs() > 1e-7 {
            lasten.push((x, kraft, m))
        }
    }
    Ok(lasten)
}
pub(super) fn rw(
    g: &Geometrie,
    v: &Stab,
    n: &National,
    l: &Einleitung,
    gegen: bool,
) -> R<(f64, &'static str, [f64; 5])> {
    if l.art == Halter::Steife && gueltig(l.kraft_kn, 1e-5, 1e8) {
        return Ok((
            l.kraft_kn,
            "6.1.7.1(3) · bemessene Krafteinleitungssteife",
            [0.; 5],
        ));
    }
    let h = g.hw / g.t;
    let r = g.r / g.t;
    let a = l.ss_mm / g.t;
    if l.art != Halter::Direkt
        || r > 6.
        || h > 200.
        || !gueltig(a, 0.01, 500.)
        || !gueltig(l.c_mm, 0., 1e6)
    {
        return Err(format!("x = {:.4} m · Einleitung mit ss und Randabstand gemäß 6.1.7.2 (hw/t ≤ 200, r/t ≤ 6) oder bemessene Steife belegen.",l.x_m));
    }
    let k = v.fy_mpa / 228.;
    let werte = [
        1.33 - 0.33 * k,
        (1.15 - 0.15 * r).clamp(0.5, 1.),
        1.,
        1.22 - 0.22 * k,
        (1.06 - 0.06 * r).min(1.),
    ];
    let [k1, k2, k3, k4, k5] = werte;
    let am_ende = l.c_mm <= 1.5 * g.hw;
    let (x, formel) = match (gegen, am_ende) {
        (true, true) => (k1 * k2 * k3 * (6.66 - h / 64.) * (1. + 0.01 * a), "6.15f"),
        (true, false) => (k3 * k4 * k5 * (21. - h / 16.3) * (1. + 0.0013 * a), "6.15g"),
        (false, true) if g.lippe() => (k1 * k2 * k3 * (9.04 - h / 60.) * (1. + 0.01 * a), "6.15a"),
        (false, true) if a <= 60. => (k1 * k2 * k3 * (5.92 - h / 132.) * (1. + 0.01 * a), "6.15b"),
        (false, true) => (
            k1 * k2 * k3 * (5.92 - h / 132.) * (0.71 + 0.015 * a),
            "6.15c",
        ),
        (false, false) if a <= 60. => {
            (k3 * k4 * k5 * (14.7 - h / 49.5) * (1. + 0.007 * a), "6.15d")
        }
        (false, false) => (
            k3 * k4 * k5 * (14.7 - h / 49.5) * (0.75 + 0.011 * a),
            "6.15e",
        ),
    };
    Ok((x * g.t * g.t * v.fy_mpa / n.gamma_m1 / 1000., formel, werte))
}

impl Daten<'_> {
    fn einleitung(&self, f: &stabschnitt::Fall) -> R<Vec<Lagerwert>> {
        let last = kraefte(f)?;
        let laenge = f.samples.last().ok_or("Stabende unbekannt.")?.x_m;
        let mut zonen = vec![];
        for &(x, _, _) in &last {
            let mut passend = self.v.lager.iter().filter(|l| (x - l.x_m).abs() < 1e-6);
            let Some(l) = passend.next() else {
                return Err(format!("x = {x:.6} m · örtliche Querlast aus Querkraftsprung. Lasteinleitung oder Auflager ergänzen."));
            };
            if passend.next().is_some() || !beleg(&l.beleg) {
                return Err(format!(
                    "x = {x:.6} m · Lasteinleitung eindeutig zuordnen und belegen."
                ));
            }
            if self.v.steifer_steg && (x < EPS || laenge - x < EPS) && l.art != Halter::Steife {
                return Err("Für den am Auflager gehaltenen Steg die Lasteinleitungssteifen der Endauflager nachweisen.".into());
            }
            if !gueltig(l.ss_mm, 0.01, laenge * 1000.)
                || !gueltig(l.c_mm, 0., x.min(laenge - x) * 1000. + 1e-5)
            {
                return Err(format!("x = {x:.6} m · positive Aufstandsbreite und Abstand des belasteten Randes zum nächsten freien Ende prüfen."));
            }
            let a = (x * 1000. - l.ss_mm / 2.).clamp(0., (laenge * 1000. - l.ss_mm).max(0.));
            if l.c_mm > a.min(laenge * 1000. - a - l.ss_mm) + 1e-4 {
                return Err(format!("x = {x:.6} m · der Randabstand ist größer als der verfügbare Abstand zur Belastungsfläche."));
            }
            zonen.push((l, a, a + l.ss_mm));
        }
        let mut ergebnisse = vec![];
        for (i, &(x, kraft, m)) in last.iter().enumerate() {
            let (l, a, b) = zonen[i];
            let mut abstand_mm = None::<f64>;
            for (j, &(_, u, v)) in zonen.iter().enumerate() {
                if j == i {
                    continue;
                }
                let dist = (u - b).max(a - v);
                if last[j].1 * kraft < 0. {
                    abstand_mm = Some(abstand_mm.map_or(dist, |y| y.min(dist)));
                } else if dist < 0. {
                    return Err("Überlappende Aufstandsflächen gleicher Lastrichtung zusammenhängend bewerten.".into());
                }
            }
            let gegen = abstand_mm.is_some_and(|x| x <= 1.5 * self.g.hw);
            let (mut rw_kn, mut gleichung, beiwerte) = rw(self.g, self.v, self.n, l, gegen)?;
            if gegen {
                // Zusätzlich die kleinere Einzeltragfähigkeit prüfen.
                let (r, formel, _) = rw(self.g, self.v, self.n, l, false)?;
                if r < rw_kn {
                    rw_kn = r;
                    gleichung = formel
                }
            }
            let j = (m < 0.) as usize;
            let mc = self.r.my_druck_knm[j].min(self.r.my_zug_knm[j]);
            let mut grenzen = vec![
                Grenze::neu(
                    "Örtliche Lasteinleitung",
                    gleichung,
                    kraft.abs(),
                    rw_kn,
                    "kN",
                ),
                Grenze::neu("Biegung am Lastort", "6.28a", m.abs(), mc, "kNm"),
            ];
            if l.art == Halter::Direkt {
                grenzen.push(Grenze::neu(
                    "Lasteinleitung und Biegung",
                    "6.28c",
                    kraft.abs() / rw_kn + m.abs() / mc,
                    1.25,
                    "–",
                ))
            }
            let massgebend = maximum(&grenzen)?;
            let eta = grenzen[massgebend].eta;
            ergebnisse.push(Lagerwert {
                x_m: x,
                f_kn: kraft,
                my_knm: m,
                ss_mm: l.ss_mm,
                c_mm: l.c_mm,
                gegendruck: gegen,
                abstand_mm,
                beiwerte,
                gleichung,
                rw_kn,
                grenzen,
                massgebend,
                eta,
            })
        }
        Ok(ergebnisse)
    }
    pub fn fall(
        &self,
        f: &stabschnitt::Fall,
        rotation: Ort,
        offen: &mut BTreeSet<String>,
    ) -> R<Nachweis> {
        let Loesung { bericht, werte } = torsion::berechnen(self.g, &self.v.torsion, f, rotation)?;
        let lager = self.einleitung(f)?;
        let mut max = None::<Schnitt>;
        let mut verlauf = vec![];
        let mut maxima = BTreeMap::new();
        for (p, t) in werte {
            let schnitt = self.pruefen(&p, t, offen)?;
            for k in &schnitt.grenzwerte {
                let b = maxima.entry(k.kriterium).or_insert((0usize, -1_f64));
                if k.eta > b.1 {
                    *b = (verlauf.len(), k.eta)
                }
            }
            verlauf.push(Station {
                x_m: p.x_m,
                ufer: p.side,
                element: p.element_index,
                kraefte: p.values,
                eta: schnitt.eta,
                kriterium: schnitt.grenzwerte[schnitt.massgebend].kriterium,
            });
            if max.as_ref().is_none_or(|x| schnitt.eta > x.eta) {
                max = Some(schnitt)
            }
        }
        let schnitt = max.ok_or("Kein auswertbarer Schnitt vorhanden.")?;
        let mut eta = schnitt.eta;
        let mut x_m = schnitt.x_m;
        let mut kriterium = schnitt.grenzwerte[schnitt.massgebend].kriterium;
        for l in &lager {
            if l.eta > eta {
                eta = l.eta;
                x_m = l.x_m;
                kriterium = l.grenzen[l.massgebend].kriterium;
            }
        }
        Ok(Nachweis {
            fall: f.case.clone(),
            kriterium,
            x_m,
            eta,
            schnitt,
            verlauf,
            lager,
            maxima,
            torsion: bericht,
        })
    }
}
#[derive(Debug, Serialize)]
pub(super) struct Station {
    pub x_m: f64,
    pub ufer: &'static str,
    pub element: usize,
    pub kraefte: [f64; 6],
    pub eta: f64,
    pub kriterium: &'static str,
}
#[derive(Debug, Serialize)]
pub(super) struct Nachweis {
    pub fall: String,
    pub kriterium: &'static str,
    pub x_m: f64,
    pub eta: f64,
    pub schnitt: Schnitt,
    pub verlauf: Vec<Station>,
    pub lager: Vec<Lagerwert>,
    pub maxima: BTreeMap<&'static str, (usize, f64)>,
    pub torsion: torsion::Verlauf,
}
