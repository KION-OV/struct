//! Eigenformen einer beurteilten Massenverteilung ohne Spektrum.
//! Die Messwerte ändern den Eigenoperator nicht.
use super::*;
use std::collections::BTreeSet;
mod sicht;
pub(crate) use sicht::{anzeigen, eingabe};

#[derive(Debug, Default, PartialEq, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Eingabe {
    pub relativ: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub horizontal: bool,
    pub quelle: String,
    pub vereinfachung: String,
    pub massen: Vec<Masse>,
    pub anzahl: usize,
    pub formen: Vec<Messung>,
}
#[derive(Debug, Default, PartialEq, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Masse {
    pub ort: Punkt,
    pub wert: f64,
    pub name: String,
}
#[derive(Debug, Default, PartialEq, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Messung {
    pub kanal: String,
    pub richtung: Option<usize>,
    pub rang: usize,
    pub hz: f64,
    pub bezug: Option<String>,
    pub beleg: String,
    pub anteile: Vec<Amplitude>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub aus_rechnung: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referenz_prozent_xy: Option<[f64; 2]>,
}
#[derive(Debug, Default, PartialEq, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Amplitude {
    pub ort: Punkt,
    pub richtung: usize,
    pub wert: f64,
}
fn eindeutig(m: &Netz, p: Punkt) -> R<usize> {
    let mut ix = m
        .punkte
        .iter()
        .enumerate()
        .filter(|(_, r)| fem::norm(minus(**r, p)) < 1e-7);
    let (i, _) = ix
        .next()
        .ok_or_else(|| format!("Kein FE-Knoten bei {p:.7?} m."))?;
    if ix.next().is_some() {
        return Err("Knoten für die Schwingungsmessung mehrdeutig.".into());
    }
    Ok(i)
}
struct Form {
    hz: f64,
    feld: Vec<Punkt>,
    achse: Punkt,
    effektiv: Punkt,
}
fn passend(f: &[Form], q: &Messung) -> R<usize> {
    if q.richtung.is_some_and(|j| j > 2) || q.rang == 0 {
        return Err("Richtung oder Rang der Messung ungültig.".into());
    }
    f.iter()
        .enumerate()
        .filter(|(_, a)| q.richtung.is_none_or(|j| a.achse[j] > 0.5))
        .nth(q.rang - 1)
        .map(|(i, _)| i)
        .ok_or_else(|| {
            format!(
                "{} · keine eindeutige Form der gewählten Richtung und Rangfolge.",
                q.kanal
            )
        })
}
fn vergleich(m: &Netz, v: &Eingabe, f: &[Form], q: &Messung) -> R<Value> {
    let i = passend(f, q)?;
    if !pos(q.hz) || q.beleg.trim().is_empty() {
        return Err("Frequenz und Beleg fehlen.".into());
    }
    let massen = if let Some([x, y]) = q.referenz_prozent_xy {
        if ![x, y].into_iter().all(|u| (0.0..=100.).contains(&u)) || x + y > 100.01 {
            return Err(
                "Effektive Anteile in X und Y einzeln und zusammen auf 100 % begrenzen.".into(),
            );
        }
        Some([100. * f[i].effektiv[0] - x, 100. * f[i].effektiv[1] - y])
    } else {
        None
    };
    let mut bezugsindex = None;
    let (modell, soll) = if let Some(ref k) = q.bezug {
        let r = v
            .formen
            .iter()
            .find(|r| {
                &r.kanal == k
                    && r.kanal != q.kanal
                    && r.aus_rechnung == q.aus_rechnung
                    && pos(r.hz)
                    && !r.beleg.trim().is_empty()
            })
            .ok_or("Andere Bezugsfrequenz derselben Art mit Beleg wählen.")?;
        let j = passend(f, r)?;
        if i == j {
            return Err("Zwei verschiedene Eigenformen für das Verhältnis erforderlich.".into());
        }
        bezugsindex = Some(j + 1);
        (Some(f[i].hz / f[j].hz), Some(q.hz / r.hz))
    } else if v.relativ {
        (None, None)
    } else {
        (Some(f[i].hz), Some(q.hz))
    };
    let mut treffer = BTreeSet::new();
    let mut abtastung = Vec::new();
    let mut xy = 0.;
    let mut xx = 0.;
    let mut yy = 0.;
    let mut mac = None;
    for z in &q.anteile {
        let n = eindeutig(m, z.ort)?;
        if z.richtung > 2 || !treffer.insert((n, z.richtung)) || !z.wert.is_finite() {
            return Err("Ungültige oder doppelte Formordinate.".into());
        }
        let (x, y) = (f[i].feld[n][z.richtung], z.wert);
        xy += x * y;
        xx += x * x;
        yy += y * y;
        abtastung.push(json!({"node":n,"axis":z.richtung,"model":x,"observed":y}));
    }
    if !abtastung.is_empty() {
        if abtastung.len() < 2 || !pos(xx) || !pos(yy) || !(xx * yy).is_finite() {
            return Err("MAC braucht wenigstens zwei verschiedene Formordinaten und beide Vektoren mit endlicher positiver Norm.".into());
        }
        let w = xy.powi(2) / (xx * yy);
        if !w.is_finite() || w > 1. + 1e-7 {
            return Err("MAC nicht berechenbar.".into());
        }
        mac = Some(w.min(1.));
    }
    let delta = modell.zip(soll).map(|(a, b)| 100. * (a - b) / b);
    if delta.is_some_and(|x| !x.is_finite()) {
        return Err("Frequenzvergleich numerisch ungültig.".into());
    }
    Ok(
        json!({"channel":q.kanal,"mode":i+1,"relativeToMode":bezugsindex,"observedHz":q.hz,
        "unit":if bezugsindex.is_some(){"1"}else if v.relativ{"nur Bezug"}else{"Hz"},
        "externalCalculation":q.aus_rechnung,"differencePercentagePointsXY":massen,
        "expected":soll,"value":modell,"deviationPercent":delta,"mac":mac,"sample":abtastung}),
    )
}
fn rechnen(v: &Eingabe, m: &Netz, stop: &AtomicBool) -> R<Value> {
    if m.iteration.is_some() || !m.kontakt.is_empty() || m.polster.iter().any(|q| q.einseitig) {
        return Err(
            "Schwingungsvergleich nur mit linearer Steifigkeit und festem Lagerzustand.".into(),
        );
    }
    if v.quelle.trim().chars().count() < 4
        || v.vereinfachung.trim().chars().count() < 4
        || v.massen.is_empty()
        || v.massen.len() > 4096
        || !(1..=64).contains(&v.anzahl)
        || v.formen.len() > 256
        || v.formen.iter().map(|q| q.anteile.len()).sum::<usize>() > 4096
    {
        return Err("Massenquelle, Steifigkeitsannahmen, 1 bis 4096 Massenpunkte, 1 bis 64 Eigenformen, höchstens 256 Messungen und 4096 Formordinaten angeben.".into());
    }
    let mut gewichte = vec![0.; m.punkte.len()];
    let mut akt = Vec::new();
    let mut benannt = BTreeSet::new();
    for q in &v.massen {
        let i = eindeutig(m, q.ort)?;
        if !pos(q.wert)
            || q.name.trim().is_empty()
            || !benannt.insert(&q.name)
            || gewichte[i] != 0.
            || m.fix
                .get(&i)
                .is_some_and(|g| g[..if v.horizontal { 2 } else { 3 }].iter().all(|x| *x))
        {
            return Err(format!(
                "{} · Massenpunkt positiv, frei beweglich und eindeutig angeben.",
                q.name
            ));
        }
        gewichte[i] = q.wert;
        akt.push(i);
    }
    let gesamt = gewichte.iter().sum::<f64>();
    if !pos(gesamt) {
        return Err("Unzulässige Summe der Massen.".into());
    }
    // Einheitsnormierung allein für das Verhältnis. Absolute Frequenzen
    // und Massen gelangen in diesem Zweig weder in die UI noch in den Export.
    if v.relativ {
        for x in &mut gewichte {
            *x /= gesamt;
        }
    }
    let summe = if v.relativ { 1. } else { gesamt };
    let op = fem::Nachgiebigkeit::neu(m, stop)?;
    let eigen = modal::frei(v.anzahl, m, &gewichte, summe, &op, stop, v.horizontal)?;
    let ax = if v.horizontal { 2 } else { 3 };
    let (mitte, polar, ebenen) = traegheit(m, &gewichte, &akt, v.relativ)?;
    let lasten = eigen
        .formen
        .iter()
        .map(|f| f.last.clone())
        .collect::<Vec<_>>();
    let wege = op.verschieben(&lasten, stop)?;
    let mut formen = vec![];
    let mut daten = vec![];
    let mut anteil = [0.; 3];
    for (f, w) in eigen.formen.iter().zip(wege) {
        let lambda = std::f64::consts::TAU.powi(2) * f.hz.powi(2);
        let feld = w
            .chunks_exact(3)
            .map(|x| std::array::from_fn(|j| x[j] * lambda))
            .collect::<Vec<Punkt>>();
        let mut achse = [0.; 3];
        let mut gamma = [0.; 3];
        let mut dreh = 0.;
        for ((u, &mass), &p) in feld.iter().zip(&gewichte).zip(&m.punkte) {
            for k in 0..ax {
                achse[k] += mass * u[k] * u[k];
                gamma[k] += mass * u[k];
            }
            dreh += mass * ((p[0] - mitte[0]) * u[1] - (p[1] - mitte[1]) * u[0]);
        }
        let norm = achse.iter().sum::<f64>();
        if !norm.is_finite() || (norm - 1.).abs() > 5e-6 {
            return Err("Massenkontrolle der Eigenform verletzt.".into());
        }
        let effektiv = gamma.map(|x| x * x / summe);
        for k in 0..3 {
            anteil[k] += effektiv[k]
        }
        let rz = (polar > 1e-14).then(|| dreh * dreh / polar);
        if rz.is_some_and(|x| !x.is_finite() || x > 1. + 1e-5) {
            return Err("Unzulässige Drehbeteiligung.".into());
        }
        daten.push(json!({"measurement":true,"frequencyHz":(!v.relativ).then_some(f.hz),"polarParticipationZ":rz,
            "relativeToFirst":f.hz/eigen.formen[0].hz,"residual":f.rest,"directionFraction":achse,
            "participationFraction":effektiv,"translationXYZ":feld}));
        formen.push(Form {
            hz: f.hz,
            feld,
            achse,
            effektiv,
        });
    }
    if anteil.iter().any(|x| !x.is_finite() || *x > 1. + 1e-5) {
        return Err("Unzulässige effektive Massenanteile.".into());
    }
    let mut kanaele = BTreeSet::new();
    if v.formen
        .iter()
        .any(|q| q.kanal.trim().is_empty() || !kanaele.insert(&q.kanal))
    {
        return Err("Jede Messreihe eindeutig benennen.".into());
    }
    let mut offen = Vec::new();
    let mut rows = Vec::new();
    for q in &v.formen {
        match vergleich(m, v, &formen, q) {
            Ok(w) => rows.push(w),
            Err(w) => offen.push(format!("{} · {w}", q.kanal)),
        }
    }
    if eigen.formen.len() != v.anzahl {
        offen.push(format!(
            "{} von {} angeforderten Formen im beweglichen Massenraum.",
            eigen.formen.len(),
            v.anzahl
        ))
    }
    Ok(
        json!({"input":v,"modes":daten,"iterationCount":eigen.schritte,"orthogonality":eigen.orth,
        "rows":rows,"open":offen,"coverage":anteil,"nodes":akt,"levels":ebenen,"centerM":mitte,"meanSquareRadiusM2":polar/summe,
        "inertia":if v.horizontal{"Nur translatorische Massen X und Y. Räumliche Steifigkeit, vertikale Bewegung statisch mitgeführt."}else{"Translatorische Massen in X, Y, Z."},
        "totalMassT":(!v.relativ).then_some(gesamt)}),
    )
}
pub(crate) fn berechnen(s: &System, m: &Netz, run: &str, stop: &AtomicBool) -> Option<Value> {
    let v = s.eigenprobe.as_ref()?;
    let mut out = rechnen(v, m, stop).unwrap_or_else(|w| json!({"input":v,"block":w}));
    out["run"] = json!(run);
    out["schema"] = json!("kionov.modal-observation/1");
    out["method"]=json!("Räumliche lineare Eigenformen mit expliziten translatorischen Knotenmassen. Richtungsrang nur bei mehr als 50 % der massengewichteten Formnorm in der Achse. Ungewichteter MAC der benannten reellen Formordinaten. Kein Antwortspektrum, keine Bemessungsfreigabe.");
    out["designApproved"] = json!(false);
    Some(out)
}

/// Schwerpunkt und polares Massenträgheitsmoment aus den tatsächlich
/// gesetzten Massenpunkten. Ebenen werden nur in der Ausgabe gruppiert.
fn traegheit(m: &Netz, w: &[f64], aktiv: &[usize], relativ: bool) -> R<(Punkt, f64, Vec<Value>)> {
    let daten = |idx: &[usize]| -> R<(Punkt, f64, f64)> {
        let a = m.punkte[idx[0]];
        let mass = idx.iter().map(|&i| w[i]).sum::<f64>();
        let c = std::array::from_fn(|j| {
            a[j] + idx
                .iter()
                .map(|&i| (m.punkte[i][j] - a[j]) * w[i])
                .sum::<f64>()
                / mass
        });
        let pol = idx
            .iter()
            .map(|&i| w[i] * ((m.punkte[i][0] - c[0]).powi(2) + (m.punkte[i][1] - c[1]).powi(2)))
            .sum::<f64>();
        if !pos(mass)
            || !pol.is_finite()
            || !c.iter().all(|v| v.is_finite())
            || !(pol / mass).is_finite()
        {
            return Err("Schwerpunkt und Trägheit nicht bestimmbar.".into());
        }
        Ok((c, pol, mass))
    };
    let (mitte, polar, sum) = daten(aktiv)?;
    let mut idx = aktiv.to_vec();
    idx.sort_by(|&i, &j| m.punkte[i][2].total_cmp(&m.punkte[j][2]));
    let mut ebenen = vec![];
    let mut rest = idx.as_slice();
    while let Some(&i) = rest.first() {
        let n = rest.partition_point(|&j| (m.punkte[i][2] - m.punkte[j][2]).abs() <= 1e-7);
        let (c, j, mass) = daten(&rest[..n])?;
        ebenen.push(json!({"centerM":c,"massT":(!relativ).then_some(mass),"fraction":mass/sum,"polarTm2":(!relativ).then_some(j),"meanSquareRadiusM2":j/mass,"nodes":rest[..n]}));
        rest = &rest[n..];
    }
    Ok((mitte, polar, ebenen))
}
