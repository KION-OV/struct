//! Schraubengruppen mit normalem Lochspiel. Die elastische Verteilung
//! arbeitet mit gleich steifen Punkten im Schwerpunkt des Lochbilds.
use super::{
    belegt,
    blech::{Abstand, Lagerdruck, Plattenfall},
    im_bereich,
    last::Satz,
    stummel::{Stummel, Versagen},
    Art, Eingabe, Profil, EPS, R,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Kategorie {
    #[default]
    A,
    B,
    C,
}
impl Kategorie {
    pub fn gzt_und_gzg(self) -> bool {
        self == Self::B
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Klasse {
    #[default]
    Offen,
    K46,
    K56,
    K88,
    K109,
}
impl Klasse {
    pub fn fub(self) -> f64 {
        match self {
            Self::Offen => 0.,
            Self::K46 => 400.,
            Self::K56 => 500.,
            Self::K88 => 800.,
            Self::K109 => 1000.,
        }
    }
    pub fn hochfest(self) -> bool {
        matches!(self, Self::K88 | Self::K109)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Reibung {
    #[default]
    Offen,
    A,
    B,
    C,
    D,
    Versuch,
}
impl Reibung {
    pub fn wert(self, eingabe: f64) -> f64 {
        match self {
            Self::Offen => 0.,
            Self::A => 0.5,
            Self::B => 0.4,
            Self::C => 0.3,
            Self::D => 0.2,
            Self::Versuch => eingabe,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Schraubendaten {
    pub kategorie: Kategorie,
    pub vorgespannt: bool,
    pub klasse: Klasse,
    pub d_mm: f64,
    pub d0_mm: f64,
    pub as_mm2: f64,
    pub gewinde: bool,
    pub zwei: bool,
    pub futter_mm: f64,
    pub kopf_mm: [f64; 2],
    pub mutter_mm: [f64; 2],
    pub montage_mm: f64,
    pub anzahl: [usize; 2],
    pub teilung_mm: [f64; 2],
    pub bewittert: bool,
    pub druck: bool,
    pub scheiben: bool,
    pub ausfuehrung: String,
    pub geprueft: bool,
    pub reibung: Reibung,
    pub mu: f64,
    pub reibbeleg: String,
    pub vorspannbeleg: String,
    pub zugfaktor: f64,
    pub dehnlaenge_mm: f64,
    pub zugbeleg: String,
    pub druck_rd_kn: f64,
    pub druckbeleg: String,
    pub stummel: [Stummel; 2],
}
impl Schraubendaten {
    pub fn punkt(&self, i: usize, j: usize) -> [f64; 2] {
        std::array::from_fn(|k| {
            ([i, j][k] as f64 - (self.anzahl[k] as f64 - 1.) / 2.) * self.teilung_mm[k]
        })
    }
    pub fn raster_ok(&self) -> bool {
        self.anzahl.iter().all(|n| (1..=16).contains(n))
            && (0..2).all(|i| {
                im_bereich(self.teilung_mm[i], 0., 1e4)
                    && (self.anzahl[i] == 1 || self.teilung_mm[i] > 0.)
            })
    }
    pub fn dm(&self) -> f64 {
        let mittel = |v: [f64; 2]| (v[0] + v[1]) / 2.;
        mittel(self.kopf_mm).min(mittel(self.mutter_mm))
    }
}

#[derive(Debug, Serialize)]
pub(super) struct Raster {
    pub punkte_mm: Vec<[f64; 2]>,
    pub abstand: [Abstand; 2],
    pub dm_mm: f64,
    pub a_scher_mm2: f64,
    pub alpha_v: f64,
    pub beta_p: f64,
    pub fv_kurz_kn: f64,
    pub ft_rd_kn: f64,
    pub bp_rd_kn: [f64; 2],
    pub fp_c_kn: f64,
    pub mu: f64,
    pub quadratsummen_mm2: [f64; 2],
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Punkt {
    pub nummer: usize,
    pub ort_mm: [f64; 2],
    pub kraft_kn: [f64; 3],
    pub abscherung_kn: f64,
    pub zug_kn: f64,
    pub abstuetzkraft_kn: f64,
    pub grad_zug: f64,
    pub grad_kontakt: f64,
    pub grad_schub: f64,
    pub grad_kombiniert: f64,
    pub stanzgrad: [f64; 2],
    pub loch: [[Lagerdruck; 2]; 2],
    pub gleitwiderstand_kn: Option<f64>,
    pub grad_gleiten: Option<f64>,
    pub ausnutzung: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Schraubenfall {
    pub lj_mm: f64,
    pub beta_lf: f64,
    pub fv_rd_kn: f64,
    pub punkte: Vec<Punkt>,
    pub platten: Vec<Plattenfall>,
    pub stummel: Vec<Versagen>,
    pub grad_schrauben: f64,
    pub grad_bleche: f64,
    pub grad_stummel: f64,
    pub ausnutzung: f64,
}

fn distanz(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (u, v) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * u + (p[1] - a[1]) * v) / (u * u + v * v)).clamp(0., 1.);
    (p[0] - a[0] - t * u).hypot(p[1] - a[1] - t * v)
}
fn einbauraum(v: &Eingabe, q: &Profil, p: [f64; 2]) -> R<()> {
    let radius = v.schrauben.montage_mm / 2.;
    if v.bleche.iter().any(|b| !b.enthaelt(p, radius)) {
        return Err("Kopf, Mutter oder Montagekreis ragt über die Platte hinaus.".into());
    }
    if v.art != Art::Stirnplatte {
        return Ok(());
    }
    let [u, w] = [(p[0] - v.hebel_mm[0]).abs(), (p[1] - v.hebel_mm[1]).abs()];
    let (x, y) = (q.b_mm / 2., q.h_mm / 2.);
    let nah = |b: f64, h: f64| (u - b).max(0.).hypot((w - h).max(0.)) < radius;
    let kollision = if q.i_profil {
        // Den Bereich der Ausrundung als geschlossenes Rechteck freihalten.
        nah(q.steg_mm / 2., y)
            || (u - x)
                .max(0.)
                .hypot((y - q.gurt_mm - w).max(0.).max(w - y))
                < radius
            || (u - q.steg_mm / 2. - q.radius_mm)
                .max(0.)
                .hypot((y - q.gurt_mm - q.radius_mm - w).max(0.).max(w - y))
                < radius
    } else if q.rund {
        u.hypot(w) < x + radius
    } else {
        nah(x, y)
    };
    if kollision
        || v.naehte
            .linien
            .iter()
            .any(|l| distanz(p, l.von, l.bis) < radius + 2_f64.sqrt() * l.a_mm - EPS)
    {
        return Err("Montagekreis überschneidet Profil oder Kehlnaht. Lochbild, Profilversatz und Freiraum prüfen.".into());
    }
    Ok(())
}
impl Raster {
    pub fn bilden(v: &Eingabe, q: &Profil) -> R<Self> {
        let d = &v.schrauben;
        let (durch, loch) = (d.d_mm, d.d0_mm);
        let aschaft = PI * durch.powi(2) / 4.;
        if !d.geprueft || !belegt(&d.ausfuehrung) || d.klasse == Klasse::Offen || !d.raster_ok() {
            return Err("Schraubengarnitur, normales Lochspiel, gleich steife Verteilung und Raster mit 1 bis 16 Punkten je Richtung bestätigen.".into());
        }
        if ![12., 14., 16., 18., 20., 22., 24., 27., 30., 33., 36.].contains(&durch)
            || !im_bereich(d.as_mm2, 0.5 * aschaft, aschaft)
            || !im_bereich(
                loch,
                durch + 0.01,
                durch
                    + if durch <= 14. {
                        1.
                    } else if durch <= 24. {
                        2.
                    } else {
                        3.
                    },
            )
            || !im_bereich(d.futter_mm, 0., 200.)
            || !im_bereich(d.montage_mm, loch + 0.01, 500.)
        {
            return Err("Durchmesser, normales Rundloch, Spannungsquerschnitt, Futterdicke und Montagekreis prüfen. Für M12 und M14 ist hier höchstens 1 mm Lochspiel abgebildet.".into());
        }
        for [schluessel, eck] in [d.kopf_mm, d.mutter_mm] {
            if !im_bereich(schluessel, loch + 0.01, 4. * durch)
                || !im_bereich(eck, schluessel, d.montage_mm)
            {
                return Err("Schlüsselweite und Eckmaß an Kopf und Mutter sowie den freien Montagekreis prüfen.".into());
            }
        }
        if (!d.zwei && d.anzahl.contains(&1)) && !d.scheiben {
            return Err("Bei nur einer Reihe beidseitige Scheiben, bei hochfesten Schrauben gehärtete Scheiben bestätigen.".into());
        }
        if v.art == Art::Stirnplatte && d.zwei {
            return Err("Der Stirnplattenstoß hat eine Scherfuge.".into());
        }
        if d.kategorie != Kategorie::A && !d.vorgespannt {
            return Err("Gleitfeste Verbindungen benötigen kontrollierte Vorspannung.".into());
        }
        if d.vorgespannt && (!d.klasse.hochfest() || !belegt(&d.vorspannbeleg)) {
            return Err("Für volle Vorspannung eine geeignete Garnitur 8.8 oder 10.9 und das belegte Vorspannverfahren wählen.".into());
        }
        let mu = if d.kategorie == Kategorie::A {
            0.
        } else {
            d.reibung.wert(d.mu)
        };
        if d.kategorie != Kategorie::A && (!belegt(&d.reibbeleg) || !im_bereich(mu, 0.01, 1.)) {
            return Err("Gleitflächenklasse oder geprüften Reibwert mit Beleg für die verwendeten Oberflächen eingeben.".into());
        }
        let mut punkte_mm = Vec::new();
        let mut quadratsummen_mm2 = [0.; 2];
        for j in 0..2 {
            if d.anzahl[j] > 1 && d.teilung_mm[j] + EPS < d.montage_mm.max(2.2 * loch) {
                return Err(
                    "Montagekreise müssen frei sein. Die Teilung muss mindestens 2,2 d₀ betragen."
                        .into(),
                );
            }
        }
        let abstand = [
            v.bleche[0]
                .abstand(d)
                .map_err(|e| format!("Blech 1 · {e}"))?,
            v.bleche[1]
                .abstand(d)
                .map_err(|e| format!("Blech 2 · {e}"))?,
        ];
        for j in 0..d.anzahl[1] {
            for i in 0..d.anzahl[0] {
                let p = d.punkt(i, j);
                einbauraum(v, q, p)
                    .map_err(|e| format!("Schraube {} · {e}", punkte_mm.len() + 1))?;
                punkte_mm.push(p);
                for k in 0..2 {
                    quadratsummen_mm2[k] += p[k].powi(2);
                }
            }
        }
        let alpha_v = if d.gewinde && d.klasse == Klasse::K109 {
            0.5
        } else {
            0.6
        };
        let a_scher_mm2 = if d.gewinde { d.as_mm2 } else { aschaft };
        let fub = d.klasse.fub();
        let beta_p = (9. * durch / (8. * durch + 3. * d.futter_mm)).min(1.);
        let fv_kurz_kn = alpha_v * fub * a_scher_mm2 / v.basis.gamma2
            * 1e-3
            * beta_p
            * if d.zwei { 2. } else { 1. };
        let ft_rd_kn = 0.9 * fub * d.as_mm2 / v.basis.gamma2 * 1e-3;
        let dm_mm = d.dm();
        let bp_rd_kn = std::array::from_fn(|i| {
            0.6 * PI * dm_mm * v.bleche[i].t_mm * v.bleche[i].stahl.fu_mpa / v.basis.gamma2 * 1e-3
        });
        let fp_c_kn = if d.vorgespannt {
            0.7 * fub * d.as_mm2 * 1e-3
        } else {
            0.
        };
        Ok(Self {
            punkte_mm,
            abstand,
            dm_mm,
            a_scher_mm2,
            alpha_v,
            beta_p,
            fv_kurz_kn,
            ft_rd_kn,
            bp_rd_kn,
            fp_c_kn,
            mu,
            quadratsummen_mm2,
        })
    }

    pub fn pruefen(&self, v: &Eingabe, s: &Satz, offen: &mut Vec<String>) -> R<Schraubenfall> {
        let d = &v.schrauben;
        let [fu, fv, fw] = s.am_ursprung.kraft_kn;
        let [mu, mv, mw] = s.am_ursprung.moment_knm.map(|m| m * 1000.);
        let [su, sv] = self.quadratsummen_mm2;
        let polar = su + sv;
        let n = self.punkte_mm.len() as f64;
        if (sv == 0. && mu.abs() > EPS)
            || (su == 0. && mv.abs() > EPS)
            || (polar == 0. && mw.abs() > EPS)
        {
            return Err(
                "Das Raster hat keinen Hebelarm für mindestens ein angreifendes Moment.".into(),
            );
        }
        if d.zwei && (fw.abs() > EPS || mu.abs() > EPS || mv.abs() > EPS) {
            return Err("Zwei Scherfugen sind nur bei symmetrischer Laschenwirkung mit Kräften und Moment in der Blechebene abgebildet.".into());
        }
        // Eine Teilung quer zu einer aktiven Kraft muss 2,4 d0 erreichen.
        for (i, kraft) in [fv, fu].into_iter().enumerate() {
            if d.anzahl[i] > 1
                && (kraft.abs() > EPS || mw.abs() > EPS)
                && d.teilung_mm[i] + EPS < 2.4 * d.d0_mm
            {
                return Err("Quer zu einer wirksamen Kraft ist eine Teilung von mindestens 2,4 d₀ erforderlich.".into());
            }
        }
        let [u, vv] = std::array::from_fn(|i| (d.anzahl[i] - 1) as f64 * d.teilung_mm[i]);
        let lj_mm = if mw.abs() > EPS {
            u.hypot(vv)
        } else if fu.hypot(fv) > EPS {
            (u * fu.abs() + vv * fv.abs()) / fu.hypot(fv)
        } else {
            0.
        };
        let beta_lf = (1. - (lj_mm - 15. * d.d_mm) / (200. * d.d_mm)).clamp(0.75, 1.);
        let fv_rd_kn = self.fv_kurz_kn * beta_lf;
        let teiler = |m: f64, i: f64| if i > 0. { m / i } else { 0. };
        let mut punkte = Vec::new();
        let mut zug = Vec::new();
        for (i, &ort_mm) in self.punkte_mm.iter().enumerate() {
            let [x, y] = ort_mm;
            let u = fu / n - y * teiler(mw, polar);
            let w = fv / n + x * teiler(mw, polar);
            let axial = fw / n + y * teiler(mu, sv) - x * teiler(mv, su);
            let abscherung_kn = u.hypot(w);
            let zug_kraft = if axial > EPS { axial } else { 0. };
            zug.push(zug_kraft);
            if zug_kraft > 0. && (!im_bereich(d.zugfaktor, 1., 1e3) || !belegt(&d.zugbeleg)) {
                return Err("Für Schraubenzug den belegten Faktor einschließlich Abstützkräften nach 3.11 angeben.".into());
            }
            if axial < -EPS
                && (!d.druck || !belegt(&d.druckbeleg) || !im_bereich(d.druck_rd_kn, 1e-6, 1e9))
            {
                return Err("Druck über Kontakt erfordert einen belegten Widerstand je zugeordneter Kontaktzone und die Prüfung auf Druck.".into());
            }
            let zug_kn = if zug_kraft > 0. {
                zug_kraft * d.zugfaktor
            } else {
                0.
            };
            let abstuetzkraft_kn = zug_kn - zug_kraft;
            let grad_kontakt = if axial < -EPS {
                -axial / d.druck_rd_kn
            } else {
                0.
            };
            let grad_schub = abscherung_kn / fv_rd_kn;
            let grad_zug = zug_kn / self.ft_rd_kn;
            let grad_kombiniert = grad_schub + grad_zug / 1.4;
            let stanzgrad = self.bp_rd_kn.map(|bp| zug_kn / bp);
            let index = [i % d.anzahl[0], i / d.anzahl[0]];
            let loch = std::array::from_fn(|seite| {
                let faktor = if seite == 0 {
                    -1.
                } else if d.zwei {
                    0.5
                } else {
                    1.
                };
                std::array::from_fn(|j| {
                    v.bleche[seite].lochleibung(
                        v,
                        &self.abstand[seite],
                        index,
                        j,
                        faktor * [u, w][j],
                    )
                })
            });
            let gleiten = matches!(
                (d.kategorie, s.gzg),
                (Kategorie::B, true) | (Kategorie::C, false)
            );
            let (gleitwiderstand_kn, grad_gleiten) = if gleiten {
                let gamma = if s.gzg {
                    v.basis.gamma3_ser
                } else {
                    v.basis.gamma3
                };
                let rd =
                    self.mu * (self.fp_c_kn - 0.8 * zug_kn) / gamma * if d.zwei { 2. } else { 1. };
                if rd <= 0. && abscherung_kn > EPS {
                    return Err(format!(
                        "Schraube {} · Die Zugkraft hebt den verfügbaren Gleitwiderstand auf.",
                        i + 1
                    ));
                }
                (
                    Some(rd.max(0.)),
                    Some(if rd > 0. { abscherung_kn / rd } else { 0. }),
                )
            } else {
                (None, None)
            };
            let mut ausnutzung = grad_gleiten.unwrap_or(0.);
            if !s.gzg {
                ausnutzung = ausnutzung
                    .max(grad_schub)
                    .max(grad_zug)
                    .max(grad_kombiniert)
                    .max(grad_kontakt);
                for j in 0..2 {
                    ausnutzung = ausnutzung
                        .max(stanzgrad[j])
                        .max(loch[j][0].grad + loch[j][1].grad);
                }
            }
            punkte.push(Punkt {
                nummer: i + 1,
                ort_mm,
                kraft_kn: [u, w, axial],
                abscherung_kn,
                zug_kn,
                abstuetzkraft_kn,
                grad_zug,
                grad_kontakt,
                grad_schub,
                grad_kombiniert,
                stanzgrad,
                loch,
                gleitwiderstand_kn,
                grad_gleiten,
                ausnutzung,
            });
        }
        let mut platten = Vec::new();
        let mut stummel = Vec::new();
        if !s.gzg {
            if zug.iter().any(|&a| a > EPS)
                && d.stummel
                    .iter()
                    .any(|t| !matches!(t.ansatz, super::stummel::Ansatz::Extern))
            {
                let klemm = v.bleche[0].t_mm + v.bleche[1].t_mm + d.futter_mm;
                if !im_bereich(d.dehnlaenge_mm, klemm + 0.01, 1e4) {
                    return Err("Dehnlänge Lb einschließlich Scheiben und halber Kopf- und Mutternhöhe prüfen.".into());
                }
                if d.futter_mm > EPS {
                    return Err(
                        "Die T-Stummel-Prüfung ist für Platten ohne Futterbleche umgesetzt.".into(),
                    );
                }
            }
            for i in 0..2 {
                platten.push(v.bleche[i].nachweise(v, &self.abstand[i], i, &punkte));
                stummel.extend(d.stummel[i].pruefen(v, i, &zug, self.ft_rd_kn, offen)?);
            }
        }
        let grad_schrauben = punkte.iter().map(|x| x.ausnutzung).fold(0., f64::max);
        let grad_bleche = platten.iter().map(|x| x.ausnutzung).fold(0., f64::max);
        let grad_stummel = stummel.iter().map(|x| x.grad).fold(0., f64::max);
        let ausnutzung = grad_schrauben.max(grad_bleche).max(grad_stummel);
        Ok(Schraubenfall {
            lj_mm,
            beta_lf,
            fv_rd_kn,
            punkte,
            platten,
            stummel,
            grad_schrauben,
            grad_bleche,
            grad_stummel,
            ausnutzung,
        })
    }
}
