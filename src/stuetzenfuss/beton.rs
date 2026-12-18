//! Gerissener Beton. Gruppen nach Überschneidung der projizierten Flächen.
//! Keine günstige Anrechnung von Rand-, Rückhänge- oder Anschlussbewehrung.
use super::*;
const KANTEN: [&str; 4] = ["−u", "+u", "−v", "+v"];

#[derive(Debug, Serialize)]
pub(super) struct Kegel {
    pub art: &'static str,
    pub nummern: Vec<usize>,
    pub virtuell: bool,
    pub c_mm: f64,
    pub ccr_mm: f64,
    pub e_mm: Ort,
    pub a0_mm2: f64,
    pub a_mm2: f64,
    pub psi_s: f64,
    pub psi_re: f64,
    pub psi_ec: f64,
    pub r0_kn: f64,
    pub rk_kn: f64,
    pub ed_kn: f64,
    pub rd_kn: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Kante {
    pub art: &'static str,
    pub seite: &'static str,
    pub nummern: Vec<usize>,
    pub c1_mm: f64,
    pub c2_mm: f64,
    pub s_mm: f64,
    pub e_mm: f64,
    pub richtung_kn: Ort,
    pub a0_mm2: f64,
    pub a_mm2: f64,
    pub psi_s: f64,
    pub psi_h: f64,
    pub psi_ec: f64,
    pub psi_alpha: f64,
    pub psi_g: f64,
    pub r0_kn: f64,
    pub rk_kn: f64,
    pub rd_kn: f64,
    pub ed_kn: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Betonseite {
    pub c_mm: [f64; 4],
    pub hebel_mm: f64,
    pub gamma_mc_n: f64,
    pub gamma_mc_v: f64,
    pub spalt_erf_mm2: Option<f64>,
    pub spaltregel: &'static str,
    pub gruppen: Vec<Kegel>,
    pub kanten: Vec<Kante>,
    pub eta_n: f64,
    pub eta_v: f64,
    pub interaktion: Option<f64>,
}
// Verbundene Komponenten der überdeckten quadratischen Projektionen.
// Randabstände oder große Achsabstände dürfen keine unbeteiligten Anker
// derselben Bemessungsgruppe zuschlagen.
fn gruppen(orte: [Ort; 4], mut id: Vec<usize>, s: f64) -> Vec<Vec<usize>> {
    let mut erg = vec![];
    while let Some(i) = id.pop() {
        let mut g = vec![i];
        let mut j = 0;
        while j < g.len() {
            let x = orte[g[j]];
            id.retain(|&l| {
                if (0..2).all(|k| (orte[l][k] - x[k]).abs() <= s + TOL) {
                    g.push(l);
                    false
                } else {
                    true
                }
            });
            j += 1;
        }
        g.sort_unstable();
        erg.push(g);
    }
    erg
}
// Streifenzerlegung der tatsächlichen Vereinigung. Auch eine L-förmige
// Zugzone aus drei aktiven Ankern wird weder zu einem Vollrechteck ergänzt
// noch als dreifache Fläche derselben Überdeckung angesetzt.
fn flaeche(r: &[[f64; 4]]) -> f64 {
    let mut x = r.iter().flat_map(|q| [q[0], q[1]]).collect::<Vec<_>>();
    x.sort_by(f64::total_cmp);
    x.dedup();
    x.windows(2)
        .map(|p| {
            let mut seg = r
                .iter()
                .filter(|q| q[0] < p[1] && q[1] > p[0])
                .map(|q| (q[2], q[3]))
                .collect::<Vec<_>>();
            seg.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut oben = f64::NEG_INFINITY;
            let mut dy = 0.;
            for (u, v) in seg {
                dy += (v - u.max(oben)).max(0.);
                oben = oben.max(v)
            }
            dy * (p[1] - p[0])
        })
        .sum()
}
fn kegel(v: &Fuss, a: &Anker, k: &Kontakt, quer: bool, spalt: bool, virtuell: bool) -> Vec<Kegel> {
    let pos = v.ankerorte();
    let kraft = k
        .anker
        .each_ref()
        .map(|x| if quer { ort(x.quer_kn) } else { x.zug_kn });
    let id = (0..4).filter(|&j| kraft[j] > TOL).collect::<Vec<_>>();
    let ccr = if spalt { a.ccr_sp_mm } else { a.ccr_n_mm };
    let n0 = a.kcr_n * v.beton.fck_mpa.sqrt() * a.hef_mm.powf(1.5) / 1000.;
    let gamma = if quer {
        v.werte.gamma_c_anker
    } else {
        v.werte.gamma_c_anker * a.gamma_inst
    };
    let (art, r0) = if spalt {
        (
            "Spalten",
            if a.nrksp0_kn > 0. {
                a.nrksp0_kn
            } else {
                n0.min(a.nrkp_kn)
            },
        )
    } else if quer {
        ("Rückwärtiger Ausbruch", a.k8 * n0)
    } else {
        ("Betonkegel", n0)
    };
    let b = v.beton.seiten_mm;
    let gs = gruppen(pos, id, if virtuell { 0. } else { 2. * ccr });
    let mut erg = vec![];
    for g in gs {
        let mut r = vec![];
        let mut c = f64::INFINITY;
        let mut sum = [0.; 2];
        let mut last = [0.; 2];
        let mut ed = 0.;
        for &idx in &g {
            let x = pos[idx];
            let mut rechteck = [0.; 4];
            for j in 0..2 {
                let grenzen = if virtuell {
                    if x[j] < 0. {
                        [-b[2 * j], 0.]
                    } else {
                        [0., b[2 * j + 1]]
                    }
                } else {
                    [-b[2 * j], b[2 * j + 1]]
                };
                c = c.min(x[j] - grenzen[0]).min(grenzen[1] - x[j]);
                rechteck[2 * j] = (x[j] - ccr).max(grenzen[0]);
                rechteck[2 * j + 1] = (x[j] + ccr).min(grenzen[1]);
                sum[j] += x[j];
                last[j] += kraft[idx] * x[j];
            }
            ed += kraft[idx];
            r.push(rechteck);
        }
        let e_mm = std::array::from_fn(|j| (last[j] / ed - sum[j] / g.len() as f64).abs());
        let psi_ec = 1. / ((1. + e_mm[0] / ccr) * (1. + e_mm[1] / ccr));
        let psi_s = (0.7 + 0.3 * c / ccr).min(1.);
        let psi_re = (0.5 + a.hef_mm / 200.).min(1.);
        let a0_mm2 = 4. * ccr * ccr;
        let a_mm2 = flaeche(&r);
        // ψM,N = 1 und ψh,sp = 1. Keine günstige Erhöhung durch Druck,
        // dickere Betonbauteile oder reduzierte wirksame Verankerungstiefe.
        let rk_kn = r0 * a_mm2 / a0_mm2 * psi_s * psi_re * psi_ec;
        erg.push(Kegel {
            art,
            nummern: g.iter().map(|j| j + 1).collect(),
            virtuell,
            c_mm: c,
            ccr_mm: ccr,
            e_mm,
            a0_mm2,
            a_mm2,
            psi_s,
            psi_re,
            psi_ec,
            r0_kn: r0,
            rk_kn,
            ed_kn: ed,
            rd_kn: rk_kn / gamma,
        });
    }
    erg
}
fn randgruppen(v: &Fuss, nr: usize, spalt: f64, last: [f64; 4]) -> Vec<Vec<usize>> {
    let i = nr / 2;
    let s = if nr % 2 == 0 { -1. } else { 1. };
    let x = v.ankerorte();
    let id = (0..4)
        .filter(|&j| s * x[j][i] > 0. && last[j] > TOL)
        .collect();
    gruppen(x, id, spalt)
}
// Projektion auf die Seitenfläche. Richtung j verläuft längs des Betonrandes.
fn projektion(
    v: &Fuss,
    j: usize,
    id: &[usize],
    last: [f64; 4],
    breite: f64,
) -> (f64, f64, f64, f64) {
    let x = v.ankerorte();
    let mut c2 = f64::INFINITY;
    let (mut unten, mut oben) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut f = 0.;
    let mut m = 0.;
    for &k in id {
        let y = x[k][j];
        c2 = c2
            .min(y + v.beton.seiten_mm[2 * j])
            .min(v.beton.seiten_mm[2 * j + 1] - y);
        unten = unten.min(y);
        oben = oben.max(y);
        f += last[k];
        m += last[k] * y;
    }
    let ex = (m / f - 0.5 * (unten + oben)).abs();
    let l = (oben + breite).min(v.beton.seiten_mm[2 * j + 1])
        - (unten - breite).max(-v.beton.seiten_mm[2 * j]);
    (c2, oben - unten, ex, l)
}
fn lokal(v: &Fuss, a: &Anker, k: &Kontakt, nr: usize, c: f64) -> Vec<Kante> {
    if a.kopf_mm2 == 0. || c > 0.5 * a.hef_mm {
        return vec![];
    }
    let j = 1 - nr / 2;
    let zug = k.anker.each_ref().map(|x| x.zug_kn);
    let mut erg = vec![];
    for g in randgruppen(v, nr, 4. * c, zug) {
        let (c2, s, e, l) = projektion(v, j, &g, zug, 2. * c);
        let h = (v.beton.h_mm - a.hef_mm).min(2. * c) + a.hef_mm.min(2. * c);
        let a0 = (4. * c).powi(2);
        let psi_s = (0.7 + 0.3 * c2 / (2. * c)).min(1.);
        let n = (g.len() as f64).sqrt();
        let psi_g = (n + (1. - n) * s / (4. * c)).max(1.);
        let psi_ec = 1. / (1. + e / (2. * c));
        let r0 = 8.7 * c * (v.beton.fck_mpa * a.kopf_mm2).sqrt() / 1000.;
        let rk = r0 * l * h / a0 * psi_s * psi_g * psi_ec;
        let ed = g.iter().map(|&i| zug[i]).sum();
        erg.push(Kante {
            art: "Lokaler Betonausbruch",
            seite: KANTEN[nr],
            nummern: g.iter().map(|i| i + 1).collect(),
            c1_mm: c,
            c2_mm: c2,
            s_mm: s,
            e_mm: e,
            richtung_kn: [0.; 2],
            a0_mm2: a0,
            a_mm2: l * h,
            psi_s,
            psi_h: 1.,
            psi_ec,
            psi_alpha: 1.,
            psi_g,
            r0_kn: r0,
            rk_kn: rk,
            rd_kn: rk / (v.werte.gamma_c_anker * a.gamma_inst),
            ed_kn: ed,
        });
    }
    erg
}

fn kantenbruch(v: &Fuss, a: &Anker, k: &Kontakt, nr: usize, c: f64, z: &mut Pruefer) -> Vec<Kante> {
    let i = nr / 2;
    let j = 1 - i;
    let s = if nr % 2 == 0 { -1. } else { 1. };
    let [_, u, w, _, _, mz] = k.last_unten;
    let vlot = [u, w][i];
    let grenze = (10. * a.hef_mm).max(60. * a.d_mm);
    // Normale Komponente bei kleinem Randabstand vollständig in der vorderen
    // Reihe. Die parallele Komponente und Torsion wirken je Anker unverändert.
    let f = k.anker.each_ref().map(|x| {
        let lot = x.quer_kn[i] + if c < grenze { vlot / 4. } else { 0. };
        [(s * lot).max(0.), x.quer_kn[j].abs()]
    });
    let last = f.map(ort);
    let mut erg = vec![];
    for g in randgruppen(v, nr, 3. * c, last) {
        if c <= grenze && a.hebel(v) > TOL {
            z.anker_offen(format!("Kante {} · Querlast mit Hebelarm und c ≤ {:.1} mm. EN 1992-4 Abschnitt 7.2.2.5(1) deckt diesen Kantenbruch nicht ab. Betoninteraktion unvollständig.",KANTEN[nr],grenze));
            continue;
        }
        let (c2, abstand, mut e, l) = projektion(v, j, &g, last, 1.5 * c);
        let h = v.beton.h_mm;
        let av = l * h.min(1.5 * c);
        let a0 = 4.5 * c * c;
        let psi_s = (0.7 + 0.3 * c2 / (1.5 * c)).min(1.);
        let psi_h = (1.5 * c / h).sqrt().max(1.);
        let richtung_kn = std::array::from_fn(|r| g.iter().map(|&i| f[i][r]).sum::<f64>());
        let [fnorm, ftang] = richtung_kn;
        let mut ed = ort(richtung_kn);
        let mut psi_alpha = ed / fnorm.hypot(0.5 * ftang);
        if mz.abs() > TOL {
            // Nichtparallele Einzelkräfte. Zusätzlich ungünstige Hülle über
            // das volle Beanspruchungsniveau bis zur äußersten Ankerachse.
            ed = g.iter().map(|&i| last[i]).sum();
            e = abstand * 0.5;
            psi_alpha = 1.;
            z.offen("Bei Torsion ist die Kantenrechnung eine Hülle mit ungünstigster Richtung und Exzentrizität. Überschneidungen der Ausbruchkörper und Kraftverteilung am Rand gesondert untersuchen.");
        }
        let psi_ec = 1. / (1. + 2. * e / (3. * c));
        let alpha = 0.1 * (a.lf_mm / c).sqrt();
        let beta = 0.1 * (a.d_mm / c).powf(0.2);
        let r0 =
            1.7 * a.d_mm.powf(alpha) * a.lf_mm.powf(beta) * v.beton.fck_mpa.sqrt() * c.powf(1.5)
                / 1000.;
        let rk = r0 * av / a0 * psi_s * psi_h * psi_ec * psi_alpha;
        erg.push(Kante {
            art: "Kantenbruch",
            seite: KANTEN[nr],
            nummern: g.iter().map(|i| i + 1).collect(),
            c1_mm: c,
            c2_mm: c2,
            s_mm: abstand,
            e_mm: e,
            richtung_kn,
            a0_mm2: a0,
            a_mm2: av,
            psi_s,
            psi_h,
            psi_ec,
            psi_alpha,
            psi_g: 1.,
            r0_kn: r0,
            rk_kn: rk,
            rd_kn: rk / v.werte.gamma_c_anker,
            ed_kn: ed,
        });
    }
    erg
}
pub(super) fn rechnen(
    v: &Fuss,
    a: &Anker,
    k: &Kontakt,
    _w: &Wirkung,
    z: &mut Pruefer,
) -> R<Betonseite> {
    let p = &v.werte;
    let gamma_mc_n = p.gamma_c_anker * a.gamma_inst;
    let gamma_mc_v = p.gamma_c_anker;
    let hebel_mm = a.hebel(v);
    let c_mm = v.kanten();
    let mut eta_n = 0_f64;
    let mut eta_v = 0_f64;
    let nrd = a.nrks_kn / p.gamma_ms_n;
    for (i, x) in k.anker.iter().enumerate() {
        let id = i + 1;
        let n = x.zug_kn;
        let q = ort(x.quer_kn);
        let eta1 = z.wert(
            format!("Anker {id} · Stahlbruch bei Zug"),
            "EN 1992-4 7.2.1.3",
            "kN",
            n,
            nrd,
        );
        let eta2 = z.wert(
            format!("Anker {id} · Stahlbruch bei Querlast"),
            "EN 1992-4 (7.35)",
            "kN",
            q,
            a.k7 * a.vrks0_kn / p.gamma_ms_v,
        );
        if hebel_mm <= TOL {
            z.wert(
                format!("Anker {id} · Stahlinteraktion"),
                "EN 1992-4 (7.54)",
                "–",
                eta1 * eta1 + eta2 * eta2,
                1.,
            );
        } else {
            // (7.37) und (7.38) äquivalent, αM = 1. Kein Teilen durch einen
            // bei voll ausgeschöpfter Zugtragfähigkeit verschwindenden Nenner.
            let eta = eta1 + q * hebel_mm * p.gamma_ms_v / a.mrks0_nm;
            z.wert(
                format!("Anker {id} · Hebelarm mit Zug"),
                "EN 1992-4 (7.37) und (7.38)",
                "–",
                eta,
                1.,
            );
        }
        eta_n = eta_n.max(z.wert(
            format!("Anker {id} · Herausziehen"),
            "EN 1992-4 7.2.1.5 und ETA",
            "kN",
            n,
            a.nrkp_kn / gamma_mc_n,
        ));
    }
    let mut gruppen = kegel(v, a, k, false, false, false);
    let mut spalt_erf_mm2 = None;
    let spaltregel = if a.kopf_mm2 > 0. {
        // Die ETA verlangt auch bei großem Randabstand Spaltbewehrung.
        let erf = 0.5 * k.zug_kn * 1000. * p.gamma_s / v.beton.fyk_bewehrung_mpa;
        spalt_erf_mm2 = Some(erf);
        for (i, teil) in ["u", "v"].iter().enumerate() {
            z.wert(
                format!("Spaltbewehrung {teil}"),
                "EN 1992-4 (7.22), ETA-02/0006 Tab. 8",
                "mm²",
                erf,
                v.beton.spalt_mm2[i],
            );
        }
        "Spaltbewehrung nach ETA in beiden Richtungen. Rissbreite und Verankerung der Bewehrung extern belegt."
    } else if c_mm.iter().all(|&x| x >= 1.2 * a.ccr_sp_mm) {
        "Alle Ränder mindestens 1,2 ccr,sp, Bauteildicke eingehalten."
    } else {
        gruppen.extend(kegel(v, a, k, false, true, false));
        "Spalttragfähigkeit mit ccr,sp und ψh,sp = 1. Ohne ETA-Widerstand konservativ min(N⁰Rk,c, NRk,p)."
    };
    let gegenlaeufig = (0..2).any(|j| {
        k.anker.iter().any(|x| x.quer_kn[j] < -TOL) && k.anker.iter().any(|x| x.quer_kn[j] > TOL)
    });
    gruppen.extend(kegel(v, a, k, true, false, false));
    if gegenlaeufig || k.last_unten[5].abs() > TOL {
        gruppen.extend(kegel(v, a, k, true, false, true));
    }
    for g in &gruppen {
        let quer = g.art == "Rückwärtiger Ausbruch";
        let abschnitt = match g.art {
            "Betonkegel" => "EN 1992-4 (7.1)–(7.7)",
            "Spalten" => "EN 1992-4 (7.23) und (7.24)",
            _ => "EN 1992-4 (7.39a) und 7.2.2.4(4)",
        };
        let text = if g.virtuell {
            " · virtueller Rand"
        } else {
            ""
        };
        let eta = z.wert(
            format!("{} {:?}{text}", g.art, g.nummern),
            abschnitt,
            "kN",
            g.ed_kn,
            g.rd_kn,
        );
        if quer {
            eta_v = eta_v.max(eta)
        } else {
            eta_n = eta_n.max(eta)
        }
    }
    let mut kanten = vec![];
    for (nr, c) in c_mm.into_iter().enumerate() {
        kanten.extend(lokal(v, a, k, nr, c));
        kanten.extend(kantenbruch(v, a, k, nr, c, z));
    }
    for e in &kanten {
        let quer = e.art == "Kantenbruch";
        let regel = if quer {
            "EN 1992-4 (7.40)–(7.48)"
        } else {
            "EN 1992-4 (7.25)–(7.30)"
        };
        let eta = z.wert(
            format!("{} {} · Anker {:?}", e.art, e.seite, e.nummern),
            regel,
            "kN",
            e.ed_kn,
            e.rd_kn,
        );
        if quer {
            eta_v = eta_v.max(eta)
        } else {
            eta_n = eta_n.max(eta)
        }
    }
    let interaktion = if z.anker_unvollstaendig {
        None
    } else {
        Some(z.wert(
            "Beton · kombinierter Zug und Querlast",
            "EN 1992-4 Tab. 7.3 (7.55)",
            "–",
            eta_n.powf(1.5) + eta_v.powf(1.5),
            1.,
        ))
    };
    Ok(Betonseite {
        c_mm,
        hebel_mm,
        gamma_mc_n,
        gamma_mc_v,
        spalt_erf_mm2,
        spaltregel,
        gruppen,
        kanten,
        eta_n,
        eta_v,
        interaktion,
    })
}
