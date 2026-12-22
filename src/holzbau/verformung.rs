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
        for g in f.quer.iter().flatten().flatten() {
            g.pruefen()?;
        }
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
    pub quer: [crate::querweg::Paar; 3],
    pub bezug: Systemart,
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

/// Biegung der aus Momenten integrierten Linie gegen die aus dem
/// Gesamtlauf abgeleitete Verschiebung. Bei einem Kragarm wird die
/// Tangente am gebundenen Ende abgezogen, bei einem Feld die Sehne.
fn abgleich(
    m: &Netz,
    l: &Lauf,
    k: &Fall,
    seg: &[Segment],
    feld: &Feld,
    richtung: usize,
    biegung: &[[Pol; 2]],
) -> R<f64> {
    let i = m
        .faelle
        .iter()
        .position(|v| *v == k.case)
        .ok_or("Holz · Kombination fehlt im Gebäudelauf.")?;
    let f = &l.faelle[i];
    let mut linien = Vec::with_capacity(seg.len());
    for a in seg {
        let b = crate::fem::biegelinie::Linie::neu(m, f, i, a.element)
            .ok_or("Holz · unvollständiges FEM-Biegefeld oder unverträgliche Elementenden.")?;
        let (u, w, ..) = m.staebe[a.element];
        let ex = crate::stabschnitt::achsen(crate::system::minus(m.punkte[w], m.punkte[u]));
        linien.push((Pol(b.lokal(ex[richtung + 1])), b.laenge));
    }
    let &(a, dx) = linien.first().ok_or("Biegefeld ohne Element.")?;
    let &(b, dy) = linien.last().unwrap();
    let breite = feld.ende_m - feld.anfang_m;
    let (null, neigung) = match feld.system {
        Systemart::Sehne => (a.wert(0.), (b.wert(1.) - a.wert(0.)) / breite),
        Systemart::KragarmA => (a.wert(0.), a.ableitung().wert(0.) / dx),
        Systemart::KragarmB => {
            let t = b.ableitung().wert(1.) / dy;
            (b.wert(1.) - t * breite, t)
        }
    };
    let mut fehler = 0f64;
    for ((a, (p, dx)), wb) in seg.iter().zip(linien).zip(biegung) {
        let mut soll = p.0;
        soll[0] -= null + neigung * (a.a - feld.anfang_m);
        soll[1] -= neigung * dx;
        fehler = fehler.max(crate::querweg::abgleich(wb[0].0, soll, dx)?);
    }
    Ok(fehler)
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
    fem: Option<(&Netz, &Lauf)>,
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
        quer: Default::default(),
        bezug: feld.system,
        fall: fall.case.clone(),
        qp: qp.map(|w| w.case.clone()),
        feld_m: [feld.anfang_m, feld.ende_m],
        richtungen: Default::default(),
        massgebend: String::new(),
        maximal: 0.,
    };
    let mut gemeinsam = vec![[[0.; 5]; 3]; teile.len()];
    for j in 0..2 {
        let inst = linie(q, &v.holz, teile, feld, j);
        let quasi = qseg.map(|s| linie(q, &v.holz, &s[a..=b], feld, j));
        if let Some((m, lauf)) = fem {
            let anfang = abgleich(m, lauf, fall, teile, feld, j, &inst)?;
            let lang = if let (Some(qf), Some(v), Some(t)) = (qp, &quasi, qseg) {
                abgleich(m, lauf, qf, &t[a..=b], feld, j, v)?
            } else {
                0.
            };
            for (i, p) in z.quer.iter_mut().enumerate() {
                p.abgleich_mm = p
                    .abgleich_mm
                    .max(if i == 0 { anfang } else { anfang.max(lang) });
            }
        }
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
                if j == 0 {
                    gemeinsam[i][art] = pol.0;
                } else {
                    let r = &mut z.quer[art];
                    let ziel = feld.quer.as_ref().and_then(|v| v[art].as_ref());
                    r.merke(
                        u.element,
                        u.a,
                        u.b - u.a,
                        [gemeinsam[i][art], pol.0],
                        ziel,
                        [0, 1].map(|i| l * 1000. / feld.grenzen[i][art]),
                    )?;
                    if let Some(eta) = r.eta().filter(|v| *v > z.maximal) {
                        z.maximal = eta;
                        z.massgebend = format!(
                            "Querweg · {} · Feld {:.3} bis {:.3} m",
                            ["Anfang", "Ende", "Netto"][art],
                            feld.anfang_m,
                            feld.ende_m
                        );
                    }
                }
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
