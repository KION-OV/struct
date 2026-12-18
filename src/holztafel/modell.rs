//! Verformung und Lastaufteilung bei steifem Wandkopf. Das gemeinsame
//! Verschiebungsmaß erzwingt die Verträglichkeit aller beteiligten Tafeln.
use super::*;
use befestigung::Daten;
use netz::Last;

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub(super) enum Zustand {
    Anfang,
    Ende,
    Gzt,
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Feder {
    pub k_kn_mm: f64,
    pub seitenanteile: Vec<f64>,
    pub nachgiebig_mm_kn: [f64; 6],
}
pub(super) fn feder(
    w: &Wand,
    t: &Tafel,
    d: &Daten,
    n: &National,
    z: Zustand,
    rechts: bool,
) -> R<Feder> {
    let b = d.b_mm;
    let h = d.h_mm;
    let l = d.hebel_mm;
    let holz = &w.holz;
    let anker = &t.enden[usize::from(rechts)];
    let nachgiebig = |kdef: f64, gamma: f64, vbm: bool| match z {
        Zustand::Anfang => 1.,
        Zustand::Ende => 1. + kdef,
        Zustand::Gzt => {
            if vbm {
                1.5 * gamma
            } else {
                gamma
            }
        }
    };
    let ch = nachgiebig(n.holz.kdef, n.gamma_h, false);
    let mut seitenanteile = Vec::new();
    let mut teile = vec![];
    for p in &d.seiten {
        let cf = nachgiebig(2. * (p.feuchte.kdef * n.holz.kdef).sqrt(), n.gamma_v, true);
        let cg = nachgiebig(p.feuchte.kdef, n.gamma_p, false);
        // IHBV III.13–18 · Serie von Verbindung und Scheibenverformung je Seite.
        let f = cf * 2. * p.s_mm * (b + h) / (p.kser_n_mm * b * b);
        let g = cg * h / (p.g_mpa * p.t_mm * b);
        teile.push((f, g));
        seitenanteile.push(1. / (f + g))
    }
    let summe = seitenanteile.iter().sum::<f64>();
    let (mut f, mut g) = (0., 0.);
    for (q, (u, v)) in seitenanteile.iter_mut().zip(teile) {
        *q /= summe;
        f += u * (*q) * (*q);
        g += v * (*q) * (*q);
    }
    if !nah((f + g) * summe, 1.) {
        return Err("Energie der Beplankungsfedern widerspricht der Lastverteilung.".into());
    }
    let [oben, unten] = w.rahmen_mm;
    let inv_a = (1. / oben + 1. / unten) * 0.5 / (w.tiefe_mm * w.netto_rahmen);
    let av = t.rand_mm * w.tiefe_mm * t.netto_pfosten;
    // III.5 mit tatsächlichem Abstand der Endständer im Kräftepaar.
    let rippen = ch * (2. / 3.) * (b * inv_a + h.powi(3) / (l * l * av)) / holz.e;
    let zug = nachgiebig(anker.kdef, n.gamma_v, true) * (h / l).powi(2) / (1000. * anker.k_kn_mm);
    let schub = nachgiebig(t.winkel.kdef, n.gamma_v, true)
        / (1000. * t.winkel.k_kn_mm * t.winkel.anzahl as f64);
    let druck = ch * (h / l).powi(2) * unten / (2. * w.tiefe_mm * holz.e90)
        * (1. / t.rand_mm + 1. / (t.rand_mm + unten));
    let nachgiebig_mm_kn = [f, rippen, zug, schub, druck, g].map(|v| 1000. * v);
    if !nachgiebig_mm_kn.iter().all(|&x| pos(x)) {
        return Err("Keine positive Wandnachgiebigkeit.".into());
    }
    Ok(Feder {
        k_kn_mm: 1. / nachgiebig_mm_kn.iter().sum::<f64>(),
        seitenanteile,
        nachgiebig_mm_kn,
    })
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Verbund {
    pub zustand: Zustand,
    pub k_kn_mm: f64,
    pub tafel: Vec<Feder>,
}
impl Verbund {
    pub fn neu(w: &Wand, d: &[Daten], n: &National, z: Zustand, negativ: bool) -> R<Self> {
        let tafel = w
            .tafeln
            .iter()
            .zip(d)
            .map(|(t, q)| feder(w, t, q, n, z, negativ))
            .collect::<R<Vec<_>>>()?;
        let k_kn_mm = tafel.iter().map(|t| t.k_kn_mm).sum();
        if !pos(k_kn_mm) {
            return Err("Kein aussteifendes Wandelement.".into());
        }
        Ok(Self {
            zustand: z,
            k_kn_mm,
            tafel,
        })
    }
}
pub(super) type Federn = [[Verbund; 2]; 3];
pub(super) fn steif(w: &Wand, d: &[Daten], n: &National) -> R<Federn> {
    let paar = |z| -> R<[Verbund; 2]> {
        Ok([
            Verbund::neu(w, d, n, z, false)?,
            Verbund::neu(w, d, n, z, true)?,
        ])
    };
    Ok([
        paar(Zustand::Anfang)?,
        paar(Zustand::Ende)?,
        paar(Zustand::Gzt)?,
    ])
}
pub(super) fn index(h: f64) -> usize {
    usize::from(h < 0.)
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Sammler {
    pub x_mm: Vec<f64>,
    pub vertikal_kn: Vec<f64>,
    pub auflagerzug_kn: Vec<f64>,
    pub auflagerdruck_kn: Vec<f64>,
    pub v_kn: f64,
    pub m_knm: f64,
    pub spannweite_mm: f64,
    pub kragarm_mm: f64,
    pub ort_mm: [f64; 2],
    pub u_lot_mm: f64,
    pub bilanz: [f64; 2],
}
/// Lasten am oberen Sammler bzw. konservativ auf Kopfhöhe projizierte
/// vertikale Zwischenlasten. Die Reaktionsanteile ergeben sich aus dem
/// Gleichgewicht der statisch bestimmt angesetzten Abschnitte.
pub(super) fn sammler(w: &Wand, d: &[Daten], last: &Last, l_m: f64) -> R<Sammler> {
    let x_mm = d
        .iter()
        .flat_map(|u| u.x_mm.iter().copied())
        .collect::<Vec<_>>();
    let n = x_mm.len();
    let mut vertikal_kn = vec![0.; n];
    let mut auflagerzug_kn = vec![0.; n];
    let mut auflagerdruck_kn = vec![0.; n];
    let mut punkte = vec![];
    for k in last.oben() {
        if k.n_kn == 0. {
            continue;
        }
        let x = k.x_m * 1000.;
        let j = x_mm.partition_point(|p| *p < x).clamp(1, n - 1);
        let a = (x - x_mm[j - 1]) / (x_mm[j] - x_mm[j - 1]);
        for (i, q) in [(j - 1, 1. - a), (j, a)] {
            let f = q * k.n_kn;
            vertikal_kn[i] += f;
            auflagerzug_kn[i] += f.max(0.);
            auflagerdruck_kn[i] += (-f).max(0.);
        }
        punkte.push((x, k.n_kn))
    }
    punkte.extend(x_mm.iter().zip(&vertikal_kn).map(|(&x, &q)| (x, -q)));
    punkte.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut vorher, mut m, mut v, mut v_kn, mut m_knm) = (0., 0., 0., 0., 0.);
    let mut ort_mm = [0.; 2];
    let mut j = 0;
    while j < punkte.len() {
        let x = punkte[j].0;
        m += v * (x - vorher) * 0.001;
        if m.abs() > m_knm {
            m_knm = m.abs();
            ort_mm[1] = x
        }
        while j < punkte.len() && (punkte[j].0 - x).abs() <= 1e-8 {
            v += punkte[j].1;
            j += 1
        }
        if v.abs() > v_kn {
            v_kn = v.abs();
            ort_mm[0] = x
        }
        vorher = x;
    }
    if !nah(m, 0.) || !nah(v, 0.) {
        return Err("Vertikale Weiterleitung über den Sammler verletzt das Gleichgewicht.".into());
    }
    let spannweite_mm = x_mm.windows(2).map(|a| a[1] - a[0]).fold(0., f64::max);
    let kragarm_mm = x_mm[0].max(l_m * 1000. - x_mm[n - 1]);
    let b = w.tiefe_mm;
    let h = w.rahmen_mm[0];
    let ei = w.holz.e * b * h.powi(3) * w.netto_rahmen / 12.;
    let ga = w.holz.g * b * h * w.netto_rahmen * (5. / 6.);
    // Interpolationsfehler zur Auflagersehne aus der maximalen Krümmung.
    // Am Überstand wird auch die maximal mögliche Stützdrehung angesetzt.
    let k = m_knm * 1e6 / ei;
    let s = v_kn * 1000. / ga;
    let u_lot_mm = (k * spannweite_mm.powi(2) / 8. + s * spannweite_mm)
        .max((k * (spannweite_mm + kragarm_mm) * 0.5 + 2. * s) * kragarm_mm);
    Ok(Sammler {
        x_mm,
        vertikal_kn,
        auflagerzug_kn,
        auflagerdruck_kn,
        v_kn,
        m_knm,
        spannweite_mm,
        kragarm_mm,
        ort_mm,
        u_lot_mm,
        bilanz: [v, m],
    })
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Horizontal {
    pub schub_kn: Vec<f64>,
    pub momentenpaar_kn: Vec<f64>,
    pub kopf_max_kn: f64,
    pub n_gurt_kn: f64,
    pub ort_m: f64,
    pub fussfuge_max_kn: f64,
    pub u_mm: f64,
    pub bilanz: [f64; 3],
}
/// Zusatzlasten bei Schiefstellung wirken in der Mitte der oberen
/// Sammellinie. Beim Wechsel wird die Gegenrichtung knotengenau umgekehrt.
pub(super) fn horizontal(
    w: &Wand,
    d: &[Daten],
    k: &Verbund,
    l: &Last,
    s: &Sammler,
    b: f64,
    schief: f64,
    wechsel: Option<&Last>,
) -> R<Horizontal> {
    let h = d[0].h_mm;
    let gesamt = l.h_kn + schief - 0.5 * wechsel.map_or(0., |a| a.h_kn);
    let u_mm = gesamt / k.k_kn_mm;
    let schub_kn = k.tafel.iter().map(|f| u_mm * f.k_kn_mm).collect::<Vec<_>>();
    let mut x = vec![];
    let mut fussfuge_max_kn = 0_f64;
    let mut momentenpaar_kn = vec![];
    let mut mv = 0.;
    let mut summe = 0.;
    let mut offset = 0;
    for ((q, t), &f) in d.iter().zip(&w.tafeln).zip(&schub_kn) {
        let kraft = f * h / q.hebel_mm;
        momentenpaar_kn.push(kraft);
        fussfuge_max_kn = fussfuge_max_kn.max(f.abs());
        for (i, &p) in q.x_mm.iter().enumerate() {
            let n = s.vertikal_kn[offset + i]
                + if i == 0 {
                    kraft
                } else if i + 1 == q.x_mm.len() {
                    -kraft
                } else {
                    0.
                };
            summe += n;
            mv += n * (p * 0.001 - 0.5 * b)
        }
        offset += q.x_mm.len();
        x.extend([(t.von_m, 0.), (t.bis_m, 0.)]);
    }
    let mut kraft = |a: &Last, z: f64| {
        for p in a.oben().filter(|p| p.h_kn != 0.) {
            x.push((p.x_m, z * p.h_kn))
        }
    };
    kraft(l, 1.);
    if let Some(a) = wechsel {
        kraft(a, -0.5)
    }
    if schief != 0. {
        x.push((0.5 * b, schief))
    }
    x.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut zufluss, mut n_gurt_kn, mut ort_m, mut kopf_max_kn) = (0_f64, 0., 0., 0_f64);
    let mut j = 0;
    while j < x.len() {
        let p = x[j].0;
        let mut f = 0.;
        while j < x.len() && (x[j].0 - p).abs() < 1e-9 {
            f += x[j].1;
            j += 1
        }
        kopf_max_kn = kopf_max_kn.max(f.abs());
        let ab = w
            .tafeln
            .iter()
            .zip(&schub_kn)
            .map(|(t, &v)| v * ((p - t.von_m) / (t.bis_m - t.von_m)).clamp(0., 1.))
            .sum::<f64>();
        for wert in [zufluss - ab, zufluss + f - ab] {
            if wert.abs() > n_gurt_kn {
                n_gurt_kn = wert.abs();
                ort_m = p
            }
        }
        zufluss += f;
    }
    let bilanz = [
        schub_kn.iter().sum::<f64>() - gesamt,
        summe - l.n_kn,
        mv - l.m_knm + (gesamt - l.h_kn) * h * 0.001,
    ];
    if bilanz
        .iter()
        .any(|a| !a.is_finite() || a.abs() > 1e-6 * (1. + l.druck_kn + gesamt.abs()) * (1. + b))
        || !nah(zufluss, gesamt)
    {
        return Err("Gleichgewicht zwischen Wandkopf, diskreten Tafeln, Randständern und Fundament verletzt.".into());
    }
    Ok(Horizontal {
        schub_kn,
        momentenpaar_kn,
        kopf_max_kn,
        n_gurt_kn,
        ort_m,
        fussfuge_max_kn,
        u_mm,
        bilanz,
    })
}
