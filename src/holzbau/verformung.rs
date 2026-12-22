//! EC5 2.2.3 einschließlich A2. Zeitanteile gehören immer zur selben
//! Laststellung. Die Biegelinie wird aus der tatsächlichen Momentenlinie
//! rekonstruiert und um die örtliche Schubverformung ergänzt.
use super::*;

pub(super) fn pruefen(felder: &[Feld], laenge: f64) -> R<()> {
    if !(1..=64).contains(&felder.len()) {
        return Err("1 bis 64 durchgehende Verformungsfelder vorsehen.".into());
    }
    let mut x = 0.0_f64;
    for (i, f) in felder.iter().enumerate() {
        if !f.anfang_m.is_finite()
            || !f.ende_m.is_finite()
            || (x - f.anfang_m).abs() > 1e-8
            || f.ende_m - f.anfang_m < 0.01
            || f.ende_m > laenge + 1e-8
            || f.grenzen
                .iter()
                .flatten()
                .any(|d| !(10.0..=20000.).contains(d))
            || f.ueberhoehung_mm
                .iter()
                .any(|w| !w.is_finite() || w.abs() > (f.ende_m - f.anfang_m) * 100.)
            || f.system == Systemart::KragarmA && i + 1 != felder.len()
            || f.system == Systemart::KragarmB && i != 0
        {
            return Err(format!("Feld {} · Durchgehende Grenzen von A bis B, Kragarm am freien Ende, Überhöhung und L/n in beiden Richtungen prüfen.",i+1));
        }
        x = f.ende_m;
    }
    if (laenge - x).abs() > 1e-8 {
        return Err("Die Verformungsfelder müssen den ganzen Stab abdecken.".into());
    }
    Ok(())
}

pub(crate) fn korrespondierend<'a>(
    f: &Fall,
    basis: &Ansatz,
    faelle: &'a [Fall],
) -> R<Option<&'a Fall>> {
    let mut werte = BTreeMap::new();
    for (k, &a) in &f.factors {
        if a == 0. {
            continue;
        }
        let aktion = basis.aktionen.get(k).ok_or("Unbekannte GZG-Einwirkung.")?;
        let w = match aktion.art {
            Art::G => 1.,
            Art::Q => aktion.psi.ok_or("ψ2 für Kriechverformung fehlt.")?[2],
            _ => return Err("Ungültige Einwirkung in der charakteristischen Kombination.".into()),
        };
        if w != 0. {
            werte.insert(k.clone(), w);
        }
    }
    // Ohne G und mit ψ2 = 0 erzeugt die Kombinationsermittlung keinen Nullfall.
    if werte.is_empty() {
        return Ok(None);
    }
    faelle
        .iter()
        .find(|q| q.kind == "SLS_QP" && q.factors == werte)
        .map(Some)
        .ok_or_else(|| {
            format!(
                "{} · Die zugehörige quasi-ständige Laststellung fehlt.",
                f.case
            )
        })
}

#[derive(Serialize, Default)]
pub(super) struct Durchbiegung {
    pub ort_m: f64,
    pub wert_mm: f64,
    pub grenze_mm: f64,
    pub eta: f64,
    pub anfang_mm: f64,
    pub schubanteil_anfang_mm: f64,
    pub quasi_mm: f64,
    pub kriechen_mm: f64,
    pub vorform_mm: f64,
}

#[derive(Serialize)]
pub(super) struct Gzg {
    pub fall: String,
    pub qp: Option<String>,
    pub feld_m: [f64; 2],
    pub richtungen: [[Durchbiegung; 3]; 2],
    pub massgebend: String,
    pub maximal: f64,
}

/// ξ bezieht sich jeweils auf ein FEM-Element. Alle Integrale werden in mm
/// geführt. Die Elementgrenzen sind mögliche Maxima, auch bei einer
/// unstetigen Schubneigung an einer Einzelkraft.
fn linie(q: &Profil, h: &Stoff, seg: &[Segment], feld: &Feld, richtung: usize) -> Vec<[Pol; 2]> {
    let (mut winkel, mut w, mut schub) = (0., 0., 0.);
    let l = feld.ende_m - feld.anfang_m;
    let mut teile = Vec::with_capacity(seg.len());
    for a in seg {
        let dx = (a.b - a.a) * 1000.;
        let moment = if richtung == 0 { a.p[5] } else { -a.p[4] };
        let kruemmung = moment * (1e6 / (h.e * q.i_mm4[1 - richtung]));
        let rot = Pol::konstant(winkel) + kruemmung.integral() * dx;
        // Für das parabolische Schubspannungsfeld eines Vollrechtecks
        // gilt integral(tau² dA) = (6/5) V²/A.
        let gamma = a.p[1 + richtung] * (1200. / (h.g * q.flaeche_mm2));
        let biegung = Pol::konstant(w) + rot.integral() * dx;
        let s = Pol::konstant(schub) + gamma.integral() * dx;
        teile.push([biegung, s]);
        w = biegung.wert(1.);
        schub = s.wert(1.);
        winkel = rot.wert(1.);
    }
    for (a, [wb, ws]) in seg.iter().zip(&mut teile) {
        let x = Pol([(a.a - feld.anfang_m) / l, (a.b - a.a) / l, 0., 0., 0.]);
        match feld.system {
            Systemart::Sehne => {
                *wb = *wb - x * w;
                *ws = *ws - x * schub;
            }
            Systemart::KragarmA => (), // Anfang an der Einspanntangente
            Systemart::KragarmB => {
                *wb = *wb - Pol::konstant(w) + (Pol::konstant(1.) - x) * (l * 1000. * winkel);
                *ws = *ws - Pol::konstant(schub);
            }
        }
    }
    teile
}

pub(super) fn bemessen(
    v: &Eingabe,
    q: &Profil,
    p: &Parameter,
    fall: &Fall,
    seg: &[Segment],
    qp: Option<&Fall>,
    qseg: Option<&[Segment]>,
    feld: &Feld,
) -> R<Gzg> {
    let a = seg
        .iter()
        .position(|u| (u.a - feld.anfang_m).abs() < 1e-8)
        .ok_or("Feldanfang auf einen FEM-Knoten legen.")?;
    let b = seg
        .iter()
        .position(|u| (u.b - feld.ende_m).abs() < 1e-8)
        .ok_or("Feldende auf einen FEM-Knoten legen.")?;
    if b < a
        || qseg.is_some_and(|s| {
            s.len() != seg.len() || s.iter().zip(seg).any(|(x, y)| x.element != y.element)
        })
    {
        return Err("Abweichende FEM-Zuordnung in der Verformungsrechnung.".into());
    }
    let teile = &seg[a..=b];
    let l = feld.ende_m - feld.anfang_m;
    let mut z = Gzg {
        fall: fall.case.clone(),
        qp: qp.map(|w| w.case.clone()),
        feld_m: [feld.anfang_m, feld.ende_m],
        richtungen: Default::default(),
        massgebend: String::new(),
        maximal: 0.,
    };
    for j in 0..2 {
        let inst = linie(q, &v.holz, teile, feld, j);
        let quasi = qseg.map(|s| linie(q, &v.holz, &s[a..=b], feld, j));
        for (i, u) in teile.iter().enumerate() {
            let x = Pol([(u.a - feld.anfang_m) / l, (u.b - u.a) / l, 0., 0., 0.]);
            let oben = match feld.system {
                Systemart::Sehne => (x - x.quadrat()) * 4.,
                Systemart::KragarmA => x.quadrat(),
                Systemart::KragarmB => (Pol::konstant(1.) - x).quadrat(),
            } * feld.ueberhoehung_mm[j];
            let wi = inst[i][0] + inst[i][1];
            let wq = quasi
                .as_ref()
                .map_or_else(Pol::default, |s| s[i][0] + s[i][1]);
            let wk = wq * p.kdef;
            let ende = wi + wk;
            // Die Eingabe ist eine geometrische, vorzeichenbehaftete Vorform.
            // Eine positive Überhöhung in z gleicht negative Durchbiegung aus.
            let netto = match p.netto {
                Netto::Quasi => wq + wk + oben,
                Netto::Charakteristisch => ende + oben,
                Netto::Offen => return Err("Netto-Regel fehlt.".into()),
            };
            for (art, pol) in [wi, ende, netto].into_iter().enumerate() {
                let [ort, w] = pol.maximum(0., 1., true);
                let limit = l * 1000. / feld.grenzen[j][art];
                let eta = w / limit;
                if !eta.is_finite() {
                    return Err("Verformungsgrenze nicht auswertbar.".into());
                }
                let d = &mut z.richtungen[j][art];
                if d.grenze_mm == 0. || eta > d.eta {
                    *d = Durchbiegung {
                        ort_m: u.ort(ort),
                        wert_mm: pol.wert(ort),
                        grenze_mm: limit,
                        eta,
                        anfang_mm: wi.wert(ort),
                        schubanteil_anfang_mm: inst[i][1].wert(ort),
                        quasi_mm: wq.wert(ort),
                        kriechen_mm: wk.wert(ort),
                        vorform_mm: oben.wert(ort),
                    };
                }
                if eta > z.maximal || z.massgebend.is_empty() {
                    let name = ["Anfang", "Ende", "Netto"][art];
                    z.massgebend = format!(
                        "{} · {name} · Feld {:.3} bis {:.3} m",
                        ["y", "z"][j],
                        feld.anfang_m,
                        feld.ende_m
                    );
                    z.maximal = eta;
                }
            }
        }
    }
    Ok(z)
}
