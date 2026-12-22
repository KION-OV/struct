use super::*;
use crate::{bauwerkslauf, fem::Lauf, system::kreuz};
use serde_json::{json, Value};

/// Bilanz aller Basislasten auf dem unverformten Gebäude. Vor dem Einbau der
/// starren Arme hat die Lastebene denselben Kraft- und Momentenbezug wie der Lauf.
fn vektor(m: &Netz, i: usize) -> [f64; 6] {
    let mut erg = [0.; 6];
    for (j, a) in m.eingangsvektor(i) {
        let mom = kreuz(m.punkte[j], [a[0], a[1], a[2]]);
        for j in 0..3 {
            erg[j] += a[j];
            erg[j + 3] += a[j + 3] + mom[j];
        }
    }
    erg
}
pub(crate) fn bericht(s: &System, p: &Plan, m: &Netz, l: &Lauf) -> R<Value> {
    let x = pruefstand(s, p)?;
    if m.faelle.len() != l.faelle.len() {
        return Err("Lastbilanz · FEM-Fälle unvollständig.".into());
    }
    let mut geschosse = BTreeMap::<(&str, &str), f64>::new();
    let mut zeilen = BTreeMap::<&str, Vec<usize>>::new();
    let mut raumzeilen = BTreeMap::<&str, Vec<usize>>::new();
    let mut erfasst = BTreeSet::<&str>::new();
    for (nr, q) in s.lasten.iter().enumerate() {
        zeilen.entry(&q.fall).or_default().push(nr);
        if q.eigengewicht || q.manuelles_gewicht {
            erfasst.insert(&q.id);
        }
        if let Some(a) = &q.raum {
            raumzeilen.entry(&q.fall).or_default().push(nr);
            *geschosse.entry((&a.geschoss, &q.fall)).or_default() += a.gesamt_kn;
        }
    }
    let ohne: Vec<_> = s
        .teile
        .iter()
        .filter(|t| t.rolle == Rolle::Tragend && !erfasst.contains(t.id.as_str()))
        .map(|t| &t.id)
        .collect();
    let mut kontrolle = Vec::new();
    for (i, (name, f)) in m.faelle.iter().zip(&l.faelle).enumerate() {
        let familie = bauwerkslauf::familie(m, s, i);
        let art = s
            .norm
            .as_ref()
            .and_then(|a| a.aktionen.get(name))
            .map(|k| k.art)
            .or_else(|| x.as_ref().and_then(|z| z.faelle.get(name)).map(|v| v.art));
        let a = zeilen.get(name.as_str()).cloned().unwrap_or_default();
        let b = raumzeilen.get(name.as_str()).cloned().unwrap_or_default();
        let d = std::array::from_fn::<_, 6, _>(|j| {
            f.last[j] + f.reaktion[j] + if j >= 3 { f.zusatzmoment[j - 3] } else { 0. }
        });
        let eingang = (familie == "BASIS" && m.iteration.is_none()).then(|| vektor(m, i));
        let differenz = eingang.map(|v| std::array::from_fn::<_, 6, _>(|j| v[j] - f.last[j]));
        if differenz.is_some_and(|v| {
            v.iter()
                .enumerate()
                .any(|(j, y)| !y.is_finite() || y.abs() > 1e-5 + 1e-9 * f.last[j].abs())
        }) {
            return Err(format!(
                "{name} · Eingangsvektor und FEM-Gesamtlast widersprechen sich. Lastansatz prüfen."
            ));
        }
        let faktoren = m
            .design
            .iter()
            .find(|q| q.case == *name)
            .map(|q| &q.factors)
            .or_else(|| {
                s.kombinationen
                    .iter()
                    .find(|k| k.name == *name)
                    .map(|k| &k.faktoren)
            });
        kontrolle.push(json!({"case":name,"family":familie,"action":art,"loadIndices":a,"managedIndices":b,
            "input":eingang,"inputMismatch":differenz,"factors":faktoren,"load":f.last,"support":f.reaktion,"secondOrderMoment":f.zusatzmoment,"residual":d,"maxResidual":f.fehler}));
    }
    let mut lagen = Vec::new();
    if let Some(b) = &s.raumlasten {
        for g in &b.aufbauten {
            let benutzt = b
                .raeume
                .iter()
                .any(|r| !r.ausgenommen && r.aufbau == g.name);
            let rechnung = if benutzt { Some(g.berechnen()?) } else { None };
            lagen.push(json!({"name":g.name,"case":g.fall,"used":benutzt,"perSlopeArea":g.geneigt,
                "gkKNM2":rechnung,"source":g.beleg,"plan":g.plan,"difference":g.abweichung,"layers":g.lagen.iter().map(|q|json!({"input":q,"gkKNM2":q.g().ok()})).collect::<Vec<_>>() }));
        }
    }
    let geschosse = geschosse
        .into_iter()
        .map(|((etage, fall), wert)| json!({"storey":etage,"case":fall,"managedGravityKN":wert}))
        .collect::<Vec<_>>();
    Ok(
        json!({"schema":"kionov.building-loads/1","run":s.stand(p),"confirmed":s.stand(p)==s.bestaetigt,
        "reference":"XYZ at (0,0,0), kN and kNm, unfactored manager weights positive downward, loadIndices zero based in system.lasten",
        "floorPlans":grundrisse(s,p)?,"roomBook":"system.raumlasten","roomCheck":x,"storeyLoads":geschosse,"assemblies":lagen,
        "unmarkedWeight":ohne,"cases":kontrolle,"planRooms":p.raeume.len(),"areaPatterns":super::stellung::bericht(s),"release":null}),
    )
}

/// Dieselbe horizontale Projektion mit denselben Versätzen und Aussparungen
/// wie bei der Integration. Kennziffern stehen im tatsächlich belasteten Bereich.
fn grundrisse(s: &System, p: &Plan) -> R<Vec<Value>> {
    let Some(b) = s.raumlasten.as_deref() else {
        return Ok(Vec::new());
    };
    let mut je_geschoss = BTreeMap::<&str, Vec<usize>>::new();
    for (i, u) in b.raeume.iter().enumerate().filter(|(_, r)| !r.ausgenommen) {
        je_geschoss.entry(&u.geschoss).or_default().push(i);
    }
    let teile = s
        .teile
        .iter()
        .map(|t| (t.id.as_str(), t))
        .collect::<BTreeMap<_, _>>();
    let mut erg = Vec::new();
    for (etage, ids) in je_geschoss {
        let mut platten = BTreeMap::<&str, feld::Platte>::new();
        let mut raeume = Vec::new();
        for i in ids {
            let r = &b.raeume[i];
            let g = feld::Gebiet::neu(&r.rand)?;
            let mut anker = None;
            let mut max = 0.;
            for id in &r.traeger {
                let pl = match platten.entry(id.as_str()) {
                    std::collections::btree_map::Entry::Vacant(e) => e.insert(feld::Platte::neu(
                        teile
                            .get(id.as_str())
                            .ok_or("Lastplan · Empfänger fehlt.")?,
                    )?),
                    std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                };
                let (gebiet, lage) = pl.schnitt(&g).ok_or("Keine wirksame Fläche im Lastplan.")?;
                let [x, y, _] = lage.schwerpunkt;
                if gebiet.enthaelt([x, y]) && pl.punkt([x, y]) {
                    if max < lage.flaeche {
                        max = lage.flaeche;
                        anker = Some([x, y]);
                    }
                } else {
                    for [a, b, c] in pl.flaechen(&g) {
                        let f = ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]))
                            .abs()
                            * 0.5;
                        if max < f {
                            max = f;
                            anker = Some([(a[0] + b[0] + c[0]) / 3., (a[1] + b[1] + c[1]) / 3.]);
                        }
                    }
                }
            }
            let mut extras = Vec::new();
            for (j, e) in r.ergaenzung.iter().enumerate() {
                let ring = match e.form {
                    Form::Teilflaeche => e.rand.clone(),
                    Form::Kategorie | Form::Rechteck => e.rechteck()?,
                    _ => Vec::new(),
                };
                let punkt = matches!(e.form, Form::Einzelkraft | Form::Kategorie | Form::Rechteck)
                    .then_some(e.ort);
                extras.push(json!({"index":j,"point":punkt,"ring":ring}));
            }
            raeume.push(json!({"index":i,"label":anker.ok_or("Lastplan · Ankerpunkt fehlt.")?,"extras":extras}));
        }
        let empfaenger = platten
            .iter()
            .map(|(id, pl)| (*id, &pl.rand))
            .collect::<BTreeMap<_, _>>();
        erg.push(
            json!({"storey":etage,"yDown":p.pfad.is_some(),"plates":empfaenger,"rooms":raeume}),
        );
    }
    Ok(erg)
}
