//! Elastische räumliche Verteilung auf ein ebenes System gerader Kehlnähte.
//! Linienintegrale werden analytisch über die wirksamen Längen berechnet.
use super::{belegt, im_bereich, last::Wirkung, Art, Eingabe, Profil, EPS, R};
use serde::{Deserialize, Serialize};
use std::f64::consts::SQRT_2;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Linie {
    pub von: [f64; 2],
    pub bis: [f64; 2],
    pub a_mm: f64,
    pub teil_mm: f64,
    pub platz_mm: f64,
    pub links: bool,
    pub volle_enden: bool,
}
impl Linie {
    fn laenge(&self) -> f64 {
        (self.bis[0] - self.von[0]).hypot(self.bis[1] - self.von[1])
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Naehtedaten {
    pub vereinfacht: bool,
    pub beta_w: f64,
    pub a_min_mm: f64,
    pub ueberlappt: bool,
    pub ueberlappung_mm: f64,
    pub ausfuehrung: String,
    pub bestaetigt: bool,
    pub linien: Vec<Linie>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Naht {
    pub von_mm: [f64; 2],
    pub bis_mm: [f64; 2],
    pub a_mm: f64,
    pub l_eff_mm: f64,
    pub min_a_mm: f64,
    pub beta_lw: f64,
    pub links: bool,
    pub richtung: [f64; 2],
}
#[derive(Debug, Serialize)]
pub(super) struct Nahtgruppe {
    pub linien: Vec<Naht>,
    pub flaeche_mm2: f64,
    pub mitte_mm: [f64; 3],
    pub iu_mm4: f64,
    pub iv_mm4: f64,
    pub iuv_mm4: f64,
    pub beta_w: f64,
    pub fu_mpa: f64,
    pub f_ve_mpa: f64,
    pub f_senkrecht_mpa: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Stelle {
    pub nummer: usize,
    pub ort_mm: [f64; 2],
    pub spannung_mpa: [f64; 3],
    pub normal_mpa: f64,
    pub quer_mpa: f64,
    pub parallel_mpa: f64,
    pub vergleich_mpa: f64,
    pub grad_vergleich: f64,
    pub grad_normal: f64,
    pub grad_vereinfacht: f64,
    pub ausnutzung: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Nahtfall {
    pub last: Wirkung,
    pub endpunkte: Vec<Stelle>,
    pub massgebend: Stelle,
    pub ausnutzung: f64,
}

fn zwischen(p: [f64; 2], l: &Linie, tol: f64) -> bool {
    (0..2).all(|i| {
        p[i] > l.von[i].min(l.bis[i]) + tol && p[i] < l.von[i].max(l.bis[i]) - tol
            || (l.von[i] - l.bis[i]).abs() < tol
    })
}
fn ueberschneidung(a: &Linie, b: &Linie) -> bool {
    let delta = |a: [f64; 2], b: [f64; 2]| [a[0] - b[0], a[1] - b[1]];
    let kreuz = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
    let (u, v, r) = (
        delta(a.bis, a.von),
        delta(b.bis, b.von),
        delta(b.von, a.von),
    );
    let det = kreuz(u, v);
    if det.abs() > 1e-8 {
        let t = kreuz(r, v) / det;
        let s = kreuz(r, u) / det;
        return (1e-9..1. - 1e-9).contains(&t) && (1e-9..1. - 1e-9).contains(&s);
    }
    if kreuz(u, r).abs() > 1e-8 {
        return false;
    }
    zwischen(b.von, a, 1e-6)
        || zwischen(b.bis, a, 1e-6)
        || zwischen(a.von, b, 1e-6)
        || zwischen(a.bis, b, 1e-6)
        || (a.von == b.von && a.bis == b.bis)
        || (a.von == b.bis && a.bis == b.von)
}

impl Naehtedaten {
    // Der Vorschlag legt die Nahtwurzeln auf die geraden Profilkanten.
    // Ausrundungen und die Endabzüge werden getrennt berücksichtigt.
    pub fn vorschlag(&mut self, q: &Profil, zentrum: [f64; 2], a: f64) -> R<()> {
        if q.rund {
            return Err("Rundnähte brauchen eine eigene Berechnung.".into());
        }
        let (x, y) = (q.b_mm / 2., q.h_mm / 2.);
        let (r, tf, tw) = (q.radius_mm, q.gurt_mm, q.steg_mm);
        let mut linien = Vec::new();
        let mut linie = |von: [f64; 2], bis: [f64; 2], links: bool, teil_mm: f64| {
            let p = |v: [f64; 2]| [zentrum[0] + v[0], zentrum[1] + v[1]];
            linien.push(Linie {
                von: p(von),
                bis: p(bis),
                links,
                a_mm: a,
                teil_mm,
                platz_mm: teil_mm,
                volle_enden: false,
            });
        };
        if q.i_profil {
            for s in [-1., 1.] {
                linie([-x, s * y], [x, s * y], s > 0., tf);
                // Innere Gurtnähte beiderseits des Stegs. Kurze Abschnitte
                // werden nicht zusammengefasst und benötigen volle Länge.
                for k in [-1., 1.] {
                    linie(
                        [k * (tw / 2. + r), s * (y - tf)],
                        [k * x, s * (y - tf)],
                        k * s < 0.,
                        tf,
                    );
                }
                linie(
                    [s * tw / 2., -y + tf + r],
                    [s * tw / 2., y - tf - r],
                    s < 0.,
                    tw,
                );
            }
        } else {
            let dicke = if q.hohl { tw } else { q.b_mm.min(q.h_mm) };
            for s in [-1., 1.] {
                linie([-x + r, s * y], [x - r, s * y], s > 0., dicke);
                linie([s * x, -y + r], [s * x, y - r], s < 0., dicke);
            }
        }
        self.linien = linien;
        self.bestaetigt = false;
        Ok(())
    }
}
impl Nahtgruppe {
    pub fn bilden(v: &Eingabe, q: &Profil) -> R<Self> {
        let w = &v.naehte;
        let b = &v.bleche[0];
        let mut kontur = Naehtedaten::default();
        if v.ebene == super::Ebene::YZ {
            kontur.vorschlag(q, [v.hebel_mm[0], v.hebel_mm[1]], 3.)?;
        }
        let fu = b.stahl.fu_mpa.min(v.stahl.fu_mpa);
        let beta = if v.basis.din_alt() {
            // Bei unterschiedlichen Stählen bestimmt der schwächere
            // Werkstoff die Naht. Bei Gleichstand ist größeres β ungünstiger.
            let mut beta = 0_f64;
            for stahl in [&v.stahl, &b.stahl] {
                if stahl.fu_mpa == fu {
                    beta = beta.max(match stahl.nenn {
                        235 => 0.8,
                        275 => 0.85,
                        355 => 0.9,
                        460 => 0.85,
                        _ => return Err("Stahlsorte für die deutsche Nahtbemessung prüfen.".into()),
                    });
                }
            }
            beta
        } else {
            if !im_bereich(w.a_min_mm, 3., 50.) || !im_bereich(w.beta_w, 0.8, 1.2) {
                return Err(
                    "Für den gewählten Anhang βw und die Mindestdicke mit Beleg eintragen.".into(),
                );
            }
            w.beta_w
        };
        if w.linien.is_empty() || w.linien.len() > 64 || !w.bestaetigt || !belegt(&w.ausfuehrung) {
            return Err("1 bis 64 geradlinige Kehlnähte und die belegte Ausführung mit gleichschenkligen Nähten am rechtwinkligen Stoß bestätigen.".into());
        }
        if w.ueberlappt && !im_bereich(w.ueberlappung_mm, 1., 1e5) {
            return Err("Die wirksame Überlappung in Kraftrichtung fehlt.".into());
        }
        let mut flaeche = 0.;
        let mut erst = [0.; 2];
        let mut linien = Vec::new();
        for (i, p) in w.linien.iter().enumerate() {
            let l = p.laenge();
            let a = p.a_mm;
            let nummer = i + 1;
            if !im_bereich(p.teil_mm, 3., 40.)
                || p.teil_mm > q.dicke_mm + 1e-6
                || !im_bereich(p.platz_mm, 1., 1e4)
                || !im_bereich(l, 0.01, 1e5)
                || !im_bereich(a, 3., 40.)
            {
                return Err(format!(
                    "Naht {nummer} · Teilblechdicke, Schenkelfreiraum, a-Maß und Länge prüfen."
                ));
            }
            let a_min = if v.basis.din_alt() {
                (b.t_mm.max(p.teil_mm).sqrt() - 0.5).max(3.)
            } else {
                w.a_min_mm
            };
            if a < a_min - 1e-8 || SQRT_2 * a > p.platz_mm + 1e-8 {
                return Err(format!("Naht {nummer} · a muss mindestens {a_min:.2} mm betragen. Die Schenkellänge √2 a muss in den freien Raum passen."));
            }
            if w.linien[..i]
                .iter()
                .any(|vorher| ueberschneidung(p, vorher))
            {
                return Err(format!(
                    "Naht {nummer} schneidet oder überdeckt eine andere Naht."
                ));
            }
            let abzug = if p.volle_enden { 0. } else { a };
            let eff = l - 2. * abzug;
            if eff + 1e-8 < 30_f64.max(6. * a) {
                return Err(format!(
                    "Naht {nummer} · wirksame Länge {eff:.2} mm ist kleiner als max(30 mm, 6a)."
                ));
            }
            let beta_lw = if w.ueberlappt {
                (1.2 - 0.2 * w.ueberlappung_mm / (150. * a)).min(1.)
            } else {
                1.
            };
            if beta_lw <= 0. {
                return Err(format!(
                    "Naht {nummer} · lange Überlappung außerhalb des Rechenbereichs."
                ));
            }
            let r = [(p.bis[0] - p.von[0]) / l, (p.bis[1] - p.von[1]) / l];
            if !kontur.linien.is_empty()
                && !kontur.linien.iter().any(|kante| {
                    let delta = [kante.bis[0] - kante.von[0], kante.bis[1] - kante.von[1]];
                    let laenge = kante.laenge();
                    let passt = |punkt: [f64; 2]| {
                        let u = punkt[0] - kante.von[0];
                        let w = punkt[1] - kante.von[1];
                        let x = (u * delta[0] + w * delta[1]) / laenge;
                        let y = (u * delta[1] - w * delta[0]) / laenge;
                        y.abs() < 1e-5 && x >= -1e-5 && x <= laenge + 1e-5
                    };
                    let gleich = delta[0] * r[0] + delta[1] * r[1] > 0.;
                    passt(p.von)
                        && passt(p.bis)
                        && (p.teil_mm - kante.teil_mm).abs() < 1e-5
                        && (p.links == kante.links) == gleich
                })
            {
                return Err(format!("Naht {nummer} · Lage auf der geraden Profilkante, Nahtseite und Teilblechdicke am Stabende prüfen."));
            }
            let versatz = |x: [f64; 2], d: f64| [x[0] + d * r[0], x[1] + d * r[1]];
            let links = if p.links { 1. } else { -1. };
            let quer = [-links * r[1], links * r[0]];
            for x in [p.von, p.bis] {
                if !b.enthaelt(x, 0.)
                    || !b.enthaelt(
                        [x[0] + quer[0] * SQRT_2 * a, x[1] + quer[1] * SQRT_2 * a],
                        0.,
                    )
                {
                    return Err(format!(
                        "Naht {nummer} oder ihr Schenkel liegt außerhalb des Anschlussblechs."
                    ));
                }
            }
            let von_mm = versatz(p.von, abzug);
            let bis_mm = versatz(p.bis, -abzug);
            for j in 0..2 {
                erst[j] += eff * a * (von_mm[j] + bis_mm[j]) / 2.;
            }
            flaeche += eff * a;
            linien.push(Naht {
                von_mm,
                bis_mm,
                a_mm: a,
                l_eff_mm: eff,
                min_a_mm: a_min,
                beta_lw,
                links: p.links,
                richtung: r,
            });
        }
        let mitte_mm = [
            erst[0] / flaeche,
            erst[1] / flaeche,
            if v.art == Art::Stirnplatte {
                b.t_mm
            } else {
                0.
            },
        ];
        let (mut iu, mut iv, mut iuv) = (0., 0., 0.);
        for n in &linien {
            let x = |j: usize| (n.von_mm[j] + n.bis_mm[j]) / 2. - mitte_mm[j];
            let delta = |j: usize| n.bis_mm[j] - n.von_mm[j];
            let integral = |j: usize, k: usize| {
                n.a_mm * n.l_eff_mm * (x(j) * x(k) + delta(j) * delta(k) / 12.)
            };
            iu += integral(1, 1);
            iv += integral(0, 0);
            iuv += integral(0, 1);
        }
        if !im_bereich(iu + iv, 1e-8, 1e20) {
            return Err("Unbrauchbares Trägheitsmoment der Nahtgruppe.".into());
        }
        let f = fu / v.basis.gamma2;
        Ok(Self {
            linien,
            flaeche_mm2: flaeche,
            mitte_mm,
            iu_mm4: iu,
            iv_mm4: iv,
            iuv_mm4: iuv,
            beta_w: beta,
            fu_mpa: fu,
            f_ve_mpa: f / beta,
            f_senkrecht_mpa: 0.9 * f,
        })
    }

    pub fn pruefen(&self, w: &Naehtedaten, ursprung: Wirkung) -> R<Nahtfall> {
        let last = ursprung.versetzt(self.mitte_mm.map(|x| -x));
        let [fu, fv, fw] = last.kraft_kn.map(|v| 1000. * v);
        let [mu, mv, mw] = last.moment_knm.map(|v| 1e6 * v);
        let (iu, iv, iuv) = (self.iu_mm4, self.iv_mm4, self.iuv_mm4);
        let ip = iu + iv;
        let det = iu * iv - iuv * iuv;
        let (ku, kv) = if det > 1e-12 * ip * ip {
            ((-mv * iu - mu * iuv) / det, (mu * iv + mv * iuv) / det)
        } else if mu.abs().max(mv.abs()) < EPS * 1e6 {
            (0., 0.)
        } else {
            return Err("Eine linienförmige Nahtgruppe kann das räumliche Biegemoment in diesem Modell nicht abtragen.".into());
        };
        let mut endpunkte = Vec::with_capacity(self.linien.len() * 2);
        let mut massgebend = Stelle::default();
        for (i, n) in self.linien.iter().enumerate() {
            let [du, dv] = n.richtung;
            let seite = if n.links { 1. } else { -1. };
            for ort in [n.von_mm, n.bis_mm] {
                let u = ort[0] - self.mitte_mm[0];
                let v = ort[1] - self.mitte_mm[1];
                let tu = fu / self.flaeche_mm2 - mw * v / ip;
                let tv = fv / self.flaeche_mm2 + mw * u / ip;
                let sw = fw / self.flaeche_mm2 + ku * u + kv * v;
                let parallel = tu * du + tv * dv;
                let transverse = seite * (tv * du - tu * dv);
                // Für gleichschenklige Kehlnähte liegt die wirksame
                // Kehlebene 45° zur Blechebene. +w zeigt zum Stab.
                let normal = (sw - transverse) / SQRT_2;
                let quer = (sw + transverse) / SQRT_2;
                let vergleich = normal.hypot(3_f64.sqrt() * quer.hypot(parallel));
                let grad_vergleich = vergleich / (self.f_ve_mpa * n.beta_lw);
                let grad_normal = normal.abs() / (self.f_senkrecht_mpa * n.beta_lw);
                let grad_vereinfacht =
                    3_f64.sqrt() * tu.hypot(tv).hypot(sw) / (self.f_ve_mpa * n.beta_lw);
                let ausnutzung = if w.vereinfacht {
                    grad_vereinfacht
                } else {
                    grad_vergleich.max(grad_normal)
                };
                let punkt = Stelle {
                    nummer: i + 1,
                    ort_mm: ort,
                    spannung_mpa: [tu, tv, sw],
                    normal_mpa: normal,
                    quer_mpa: quer,
                    parallel_mpa: parallel,
                    vergleich_mpa: vergleich,
                    grad_vergleich,
                    grad_normal,
                    grad_vereinfacht,
                    ausnutzung,
                };
                if endpunkte.is_empty() || ausnutzung > massgebend.ausnutzung {
                    massgebend = punkt;
                }
                endpunkte.push(punkt);
            }
        }
        Ok(Nahtfall {
            last,
            endpunkte,
            massgebend,
            ausnutzung: massgebend.ausnutzung,
        })
    }
}
