use super::*;
use crate::norm::Art;
fn faktor(x: f64) -> bool {
    pos(x) && x <= 5.
}
fn hoehe(h: Option<f64>) -> R<f64> {
    h.filter(|x| x.is_finite() && x.abs() < 100000.)
        .ok_or_else(|| "Wasserkote in globalen Metern eintragen".into())
}
pub(super) fn upl(w: &Wasser, g: &Basis, s: &System, m: &Netz, l: &Lauf) -> R<Value> {
    let pegel = hoehe(w.pegel)?;
    let [gw, gb, ge] = w.g;
    if !w.g.into_iter().all(faktor) {
        return Err("UPL · Faktoren > 0 und ≤ 5 mit Nachweis erforderlich".into());
    }
    let rd = w
        .widerstand
        .ok_or("Zusatzwiderstand je Fundament explizit angeben, ggf. 0")?;
    if !rd.is_finite() || rd < 0. || rd > 0. && (fehlt(&w.beleg) || g.fundamente.len() != 1) {
        return Err(
            "Positiven Bemessungswiderstand separat belegen, nur bei einem Fundament".into(),
        );
    }
    let n = s.norm.as_ref().ok_or("Normansatz fehlt")?;
    if n.aktionen.len() != s.faelle().len() || n.aktionen.is_empty() {
        return Err("Vollständige Basisfälle erforderlich".into());
    }
    let mut out = vec![];
    let mut eta = 0_f64;
    for f in &g.fundamente {
        let h = pegel - f.ort[2];
        if h < 0. || h > f.tiefe || f.satt <= f.wasser || f.satt < f.erde {
            return Err(format!(
                "{} · Pegel zwischen Sohle und Gelände und gesättigte Wichte prüfen",
                f.id
            ));
        }
        let mut lasten = vec![];
        let mut bau = 0.;
        for name in s.faelle() {
            let a = n
                .aktionen
                .get(&name)
                .ok_or("Basisfall nicht klassifiziert")?;
            if !matches!(a.art, Art::G | Art::Q)
                || !a.gruppe.is_empty()
                || !a.ausschluss.is_empty()
                || a.muster != crate::norm::Muster::Zusammen
                || fehlt(&a.quelle)
            {
                return Err(format!(
                    "{name} · nur belegte, gemeinsame G und entfallende günstige Q ohne Gruppen"
                ));
            }
            let i = m
                .faelle
                .iter()
                .position(|v| *v == name)
                .ok_or("FEM-Basisfall fehlt")?;
            let fall = l.faelle.get(i).ok_or("Reaktionen fehlen")?;
            if !fall.fehler.is_finite() || fall.fehler > 1e-5 || fall.lager.len() != m.lager.len() {
                return Err("Gleichgewicht im FEM-Basisfall prüfen".into());
            }
            let mut sum = [0.; 6];
            let mut beitraege = vec![];
            for (j, id) in m.lager.iter().enumerate() {
                if let Some(&ort) = f.knoten.get(id) {
                    let r = fall.lager[j];
                    let dm =
                        crate::system::kreuz(crate::system::minus(ort, f.ort), [r[0], r[1], r[2]]);
                    for k in 0..3 {
                        sum[k] += r[k];
                        sum[k + 3] += r[k + 3] + dm[k]
                    }
                    beitraege.push(json!({"node":id,"reaction":r,"momentTransport":dm}));
                }
            }
            if sum[2] < -1e-7
                || [0, 1, 3, 4, 5].iter().any(|&i| sum[i].abs() > 1e-6)
                || sum.iter().any(|x| !x.is_finite())
            {
                return Err(format!(
                    "{} · {name} · UPL nur bei zentrischen, abwärts wirkenden Oberbaulasten",
                    f.id
                ));
            }
            let gamma = if a.art == Art::G { gb } else { 0. };
            bau += sum[2].max(0.) * gamma;
            lasten
                .push(json!({"case":name,"factor":gamma,"compressionKN":sum[2],"nodes":beitraege}));
        }
        let area = f.bx * f.by;
        let nass = (h - f.dicke).max(0.);
        let beton = gb * f.dicke * f.beton * area;
        let erde = ge * ((f.tiefe - f.dicke - nass) * f.erde + nass * f.satt) * area;
        let dst = gw * h * f.wasser * area;
        let stb = bau + beton + erde;
        let ratio = dst / (stb + rd);
        if !ratio.is_finite() {
            return Err("UPL · ungültige Kräftebilanz".into());
        }
        eta = eta.max(ratio);
        out.push(json!({"id":f.id,"headM":h,"actions":lasten,"structureDesignKN":bau,"footingDesignKN":beton,"coverDesignKN":erde,"VdstKN":dst,"GstbKN":stb,"RdKN":rd,"marginKN":stb+rd-dst,"ratio":ratio}));
    }
    Ok(json!({"kind":"UPL","equation":"2.8","footings":out,"ratio":eta,"exceeded":eta>1.}))
}
pub(super) fn hyd(w: &Wasser, v: &Eingabe, f: &Fundament) -> R<Value> {
    let oben = hoehe(w.oben)?;
    let unten = hoehe(w.unten)?;
    if oben < f.ort[2] || unten < oben || !w.h.into_iter().all(faktor) {
        return Err("HYD · gesättigter Austritt an der Sohlkote, unteres Potenzial ≥ oberes und Faktoren (0,5] prüfen".into());
    }
    let mut r = 0.;
    for a in &v.schichten {
        if !(1e-15..=1.).contains(&a.k) || a.satt <= f.wasser || a.satt > 40. {
            return Err(format!(
                "{} · Durchlässigkeit in m/s und gesättigte Wichte prüfen",
                a.name
            ));
        }
        r += a.dicke / a.k;
    }
    let flux = (unten - oben) / r;
    let (mut dst, mut stb, mut eta, mut z, mut head) = (0., 0., 0_f64, 0., oben);
    let mut rows = vec![];
    for a in &v.schichten {
        let gradient = flux / a.k;
        let d = w.h[0] * f.wasser * gradient * a.dicke;
        let b = w.h[1] * (a.satt - f.wasser) * a.dicke;
        dst += d;
        stb += b;
        z += a.dicke;
        head += gradient * a.dicke;
        eta = eta.max(d / b).max(dst / stb);
        rows.push(json!({"layer":a.name,"baseZ":f.ort[2]-z,"headM":head,"poreKPa":f.wasser*(head-f.ort[2]+z),"gradient":gradient,"SdstKPa":d,"GsubStbKPa":b,"columnRatio":dst/stb,"layerRatio":d/b,"columnMarginKPa":stb-dst}));
    }
    if !eta.is_finite() || (head - unten).abs() > 1e-6 {
        return Err("HYD · Potenzialbilanz fehlerhaft".into());
    }
    Ok(
        json!({"kind":"HYD","equation":"2.9b","fluxMPerS":flux,"layers":rows,"ratio":eta,"exceeded":eta>1.}),
    )
}
