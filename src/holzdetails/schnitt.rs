//! Lokale Schnittgrößen. Auswertung an den beiden Ufern von Schnittsprüngen
//! und an den inneren Extremstellen auf jedem betroffenen Element.
use super::*;

pub(super) fn ort(s: &Segment, xi: f64) -> Ort {
    Ort {
        x_mm: s.ort(xi) * 1000.,
        element: s.element,
        ufer: if xi < 1e-10 {
            "rechts"
        } else if xi > 1. - 1e-10 {
            "links"
        } else {
            "innen"
        },
        werte: s.schnitt(xi),
    }
}
pub(super) fn punkt(seg: &[Segment], x: f64) -> R<Vec<Ort>> {
    let mut liste = Vec::new();
    for s in seg {
        if s.a * 1000. > x + TOL || s.b * 1000. < x - TOL {
            continue;
        }
        let xi = ((x * 0.001 - s.a) / (s.b - s.a)).clamp(0., 1.);
        liste.push(ort(s, xi));
    }
    if liste.is_empty() || liste.len() > 2 {
        return Err(format!("Schnittufer bei x = {x:.1} mm nicht eindeutig."));
    }
    Ok(liste)
}
/// Einzelnachweise in der Trägerebene. Alle anderen Anteile werden im
/// Ergebnis mit den Schnittgrößen dokumentiert, nie unbemerkt verworfen.
pub(super) fn ebene(d: &mut Detail, o: &Ort) {
    if [1, 3, 5].iter().any(|&i| o.werte[i].abs() > 1e-6) {
        d.offen("Vy, Mt oder Mz vorhanden. Der räumlich beanspruchte Restquerschnitt und seine Interaktionen sind zusätzlich nachzuweisen.");
    }
}
pub(super) fn sprungfrei(seg: &[Segment], l: f64, r: f64) -> R<()> {
    for pair in seg.windows(2) {
        let x = pair[1].a * 1000.;
        if x < l - TOL || x > r + TOL {
            continue;
        }
        let a = pair[0].schnitt(1.);
        let b = pair[1].schnitt(0.);
        if (0..6).any(|i| (a[i] - b[i]).abs() > 1e-6 * (1. + a[i].abs() + b[i].abs())) {
            return Err(format!("Sprung an der Öffnung bei x = {x:.1} mm. Die örtliche Lasteinleitung benötigt ein eigenes Modell."));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Netto {
    pub b: f64,
    pub h: f64,
    pub z_mm: f64,
    pub a_mm2: f64,
    pub i_mm4: f64,
    pub w_mm3: f64,
}
impl Netto {
    pub fn rechteck(b: f64, h: f64, z_mm: f64) -> Self {
        Self {
            b,
            h,
            z_mm,
            a_mm2: b * h,
            i_mm4: b * h.powi(3) / 12.,
            w_mm3: b * h.powi(2) / 6.,
        }
    }
    pub fn oeffnung(b: &Basis, m: geometrie::Masse) -> R<Self> {
        // Koordinate der Öffnungsmitte relativ zur Achse des Bruttostabs.
        let z = m.unten + m.hd / 2. - b.h / 2.;
        let h = b.h - m.hd;
        let zs = -m.hd * z / h;
        let a = b.b * h;
        let i = b.b * ((b.h.powi(3) - m.hd.powi(3)) / 12. - m.hd * z.powi(2)) - a * zs.powi(2);
        if !i.is_finite() || i <= 0. {
            return Err("Restquerschnitt der Öffnung ist nicht auswertbar.".into());
        }
        Ok(Self {
            b: b.b,
            h,
            z_mm: zs,
            a_mm2: a,
            i_mm4: i,
            w_mm3: i / (0.5 * b.h + zs.abs()),
        })
    }
}
#[derive(Clone, Copy)]
pub(super) enum Rand {
    Kerbe {
        unten: bool,
        kerb: f64,
        kv: f64,
    },
    Voute {
        unten: bool,
        kerb: f64,
        kv: f64,
        i: f64,
        ft90: f64,
    },
    Loch {
        sigma: f64,
        tau: f64,
    },
    Bohrung,
}
impl Rand {
    fn namen(self) -> (&'static str, &'static str) {
        match self {
            Self::Kerbe { .. } => ("N und Biegung am Absatz", "Schub am Absatz"),
            Self::Voute { .. } => ("N und Biegung an der Voute", "Schub an der Voute"),
            Self::Loch { .. } => (
                "N und Biegung im Restquerschnitt",
                "Schubbezug der Restgurte",
            ),
            Self::Bohrung => ("N und Biegung in der Stabreihe", "Schub in der Stabreihe"),
        }
    }
    fn faktor(self, biegung: f64, f: &Last) -> (f64, f64, f64, bool) {
        // Am positiven x-Schnittufer führt negatives My unten zu Zug.
        match self {
            Self::Loch { sigma, tau } => (sigma, tau, 1., false),
            Self::Bohrung => (1., 1., 1., false),
            Self::Kerbe { unten, kerb, kv }
            | Self::Voute {
                unten, kerb, kv, ..
            } => {
                let zug = if unten { biegung < 0. } else { biegung > 0. };
                let (km, steil) = if let Self::Voute { i, ft90, .. } = self {
                    let (c, q) = if zug { (0.75, ft90) } else { (1.5, f.fc90) };
                    let k = 1.
                        / (1. + (f.fm / (i * c * f.fv)).powi(2) + (f.fm / (i * i * q)).powi(2))
                            .sqrt();
                    (k, i < 10.)
                } else {
                    (1., true)
                };
                let faktor = if zug && steil { kerb.max(1.) } else { 1. };
                (
                    faktor / km,
                    1. / kv,
                    km,
                    zug && steil && kerb == 0. && biegung.abs() > 1e-8,
                )
            }
        }
    }
}

/// Restspannungen aus derselben Schnittordinate. Für N und My konservativ
/// linear, für beide Vorzeichen. Auf einer Voute wird die kleine Resthöhe
/// mit beiden Grenzlagen der Nettoachse kombiniert.
pub(super) fn bereich(
    d: &mut Detail,
    b: &Basis,
    f: &Last,
    seg: &[Segment],
    grenze: [f64; 2],
    q: Netto,
    rand: Rand,
) -> R<()> {
    let (a, bis) = (grenze[0] * 0.001, grenze[1] * 0.001);
    let mut gesehen = false;
    for s in seg {
        if s.b + TOL * 0.001 < a || s.a - TOL * 0.001 > bis {
            continue;
        }
        let l = ((a - s.a) / (s.b - s.a)).clamp(0., 1.);
        let r = ((bis - s.a) / (s.b - s.a)).clamp(0., 1.);
        let n = s.p[0];
        let m = s.p[4] - n * (q.z_mm * 0.001);
        let mut xi = vec![l, r];
        if l < r {
            n.nullen(l, r, &mut xi);
            m.nullen(l, r, &mut xi);
            m.ableitung().nullen(l, r, &mut xi);
            for (zeichen, fd) in [(1., f.ft), (-1., f.fc)] {
                for vor in [-1., 1.] {
                    let (ks, _, _, _) = rand.faktor(vor, f);
                    let eta = n * (1000. * zeichen / (q.a_mm2 * fd))
                        + m * (1e6 * vor * ks / (q.w_mm3 * f.fm));
                    eta.ableitung().nullen(l, r, &mut xi);
                }
            }
        }
        xi.sort_by(f64::total_cmp);
        xi.dedup_by(|a, b| (*a - *b).abs() < 1e-11);
        for u in xi {
            gesehen = true;
            let o = ort(s, u);
            ebene(d, &o);
            let mz = m.wert(u);
            let (ks, kt, km, offen) = rand.faktor(mz, f);
            if offen {
                d.offen("6.5.1 · Biegezug an der Ausklinkung bei steilem Faseranschnitt. Den Kerbspannungsfaktor mit Beleg ergänzen. Angezeigt wird nur die Nennspannung.")
            }
            let normal = o.werte[0] * 1000. / q.a_mm2;
            let biegung = mz * 1e6 / q.w_mm3;
            let eta =
                normal.abs() / if normal >= 0. { f.ft } else { f.fc } + ks * biegung.abs() / f.fm;
            let (name, schub) = rand.namen();
            let regel=match rand{
                Rand::Voute{..}=>"6.4.2 (6.37–40), 6.5.1 · konservative lineare Interaktion an der Mindesthöhe",
                Rand::Loch{..}=>"Netto-Nennspannungen nach Querschnittsabzug · lineare Interaktion und örtliche Faktoren laut Beleg",
                _=>"6.2.3–4 und 6.5.1 · lineare Interaktion am geschwächten Querschnitt",
            };
            d.pruefe(name,regel,"1",eta,1.,&o,json!({"netto":q,"My_netto_kNm":mz,"sigma_N":normal,"sigma_m":biegung,"k_m_alpha":km,"faktor_Biegung":ks}))?;
            let tau = 1500. * o.werte[2].abs() / (q.b * q.h * b.kcr);
            let regel = if matches!(rand, Rand::Loch { .. }) {
                "Projektansatz · 1,5 |Vz|/(kcr b ΣhGurt) mit örtlichem Faktor"
            } else if matches!(rand, Rand::Bohrung) {
                "6.1.7 · Nettoquerschnitt der inneren Verstärkung"
            } else {
                "6.5.2 · zusätzlich konservativ mit kcr auf der Restbreite"
            };
            d.pruefe(
                schub,
                regel,
                "N/mm²",
                tau * kt,
                f.fv,
                &o,
                json!({"netto":q,"kcr":b.kcr,"tau_Bezug":tau,"faktor_Schub":kt}),
            )?;
        }
    }
    if !gesehen {
        return Err(format!("{} · Kein Schnitt im Detailbereich.", d.name));
    }
    Ok(())
}
