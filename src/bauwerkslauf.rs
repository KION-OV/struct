//! Auswertung eines abgeschlossenen, gekoppelten Gebäudelaufs. Jede Extremstelle
//! behält den zugehörigen vollständigen Vektor, den Fall und die Modellposition.
use crate::{
    fem::{biegelinie::Linie, norm, Lauf, Netz, Punkt},
    stabschnitt,
    system::{minus, plus, System, R},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod bauteile;
pub(crate) mod bemessung;
pub(crate) mod schnitte;
mod sicht;
mod vorlauf;
pub(crate) use sicht::{bauteilzeilen, Sicht, Sprung};
pub(crate) use vorlauf::Vorlauf;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Ort {
    pub bauteil: String,
    pub fall: usize,
    pub name: String,
    pub art: &'static str,
    pub index: usize,
    pub punkt_m: Punkt,
    pub x_m: Option<f64>,
    pub seite: &'static str,
    pub u_mm: Option<Punkt>,
    pub gleichzeitig: Vec<f64>,
    pub achsen: Option<[Punkt; 3]>,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Spitze {
    pub wert: f64,
    pub ort: Ort,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Paar {
    pub min: Spitze,
    pub max: Spitze,
}
type Zeilen = BTreeMap<&'static str, Paar>;
#[derive(Default, Debug, Serialize)]
pub(crate) struct Gruppe {
    pub faelle: Vec<usize>,
    pub verschiebung: Zeilen,
    pub sehne: Zeilen,
    pub stab: Zeilen,
    pub schale: Zeilen,
    pub schalenrand: Zeilen,
    pub auflager: Zeilen,
    pub nur_endkraefte: BTreeSet<String>,
    pub ohne_feldweg: BTreeSet<String>,
}
#[derive(Debug, Serialize)]
pub(crate) struct Auswertung {
    pub schema: &'static str,
    pub familien: BTreeMap<&'static str, Gruppe>,
    pub bezug: Option<String>,
    pub offen: Vec<String>,
}
fn zwischen(a: Punkt, b: Punkt, x: f64) -> Punkt {
    plus(a, minus(b, a).map(|p| x * p))
}
fn mitte(v: &[Punkt], idx: &[usize]) -> Punkt {
    idx.iter()
        .fold([0.; 3], |q, &i| plus(q, v[i]))
        .map(|q| q / idx.len() as f64)
}
const UX: [&str; 4] = ["|u|", "ux", "uy", "uz"];
const STAB: [&str; 6] = ["N", "Vy", "Vz", "Mt", "My", "Mz"];
pub(crate) const SCHALEN: [&str; 10] = [
    "Nx",
    "Ny",
    "Nxy",
    "Mx",
    "My",
    "Mxy",
    "Qx",
    "Qy",
    "|M₁,₂|max",
    "|Q|",
];
const REAKTION: [&str; 6] = ["Rx", "Ry", "Rz", "Mx", "My", "Mz"];
fn pruefe(z: &mut Zeilen, art: &'static str, wert: f64, ort: impl FnOnce() -> Ort) -> R<()> {
    if !wert.is_finite() {
        return Err(format!("Nicht endlicher Wert für {art} im Gesamtlauf."));
    }
    if let Some(q) = z.get_mut(art) {
        if wert < q.min.wert {
            q.min = Spitze { wert, ort: ort() }
        } else if wert > q.max.wert {
            q.max = Spitze { wert, ort: ort() }
        }
    } else {
        let min = Spitze { wert, ort: ort() };
        z.insert(
            art,
            Paar {
                max: min.clone(),
                min,
            },
        );
    }
    Ok(())
}
fn weg(z: &mut Zeilen, u: Punkt, ort: impl Fn() -> Ort) -> R<()> {
    for (j, h) in UX.iter().enumerate() {
        pruefe(z, h, crate::fem::biegelinie::wert(u, j), &ort)?
    }
    Ok(())
}
pub(crate) fn familie(m: &Netz, s: &System, i: usize) -> &'static str {
    let v = m.familie(i);
    if !matches!(v, "Freie Fälle" | "Freie Kombinationen") {
        v
    } else if s.kombinationen.iter().any(|k| k.name == m.faelle[i]) {
        "FREI"
    } else {
        "BASIS"
    }
}
pub(crate) fn titel(v: &str) -> &str {
    match v {
        "BASIS" => "Basisfälle",
        "FREI" => "Freie Kombinationen",
        "ULS_STR" => "GZT · Tragfähigkeit",
        "ULS_EQU" => "GZT · Gleichgewicht",
        "ULS_ACC" => "GZT · außergewöhnlich",
        "ULS_SEIS" => "GZT · Erdbeben",
        "SLS_CHAR" => "GZG · charakteristisch",
        "SLS_FREQ" => "GZG · häufig",
        "SLS_QP" => "GZG · quasi-ständig",
        _ => v,
    }
}
pub(crate) fn auswerten(s: &System, m: &Netz, l: &Lauf, wahl: Option<&str>) -> R<Auswertung> {
    let mut netz = Teilnetz::default();
    let passt = |id: &str| {
        wahl.is_none_or(|v| {
            id == v
                || s.profile
                    .get(v)
                    .is_some_and(|p| p.ids.iter().any(|k| k == id))
        })
    };
    for (i, t) in m.staebe.iter().enumerate().filter(|(_, t)| passt(&t.4)) {
        netz.stab(&t.4, i, t.0, t.1);
    }
    for (i, t) in m.schalen.iter().enumerate().filter(|(_, t)| passt(&t.2)) {
        netz.schale(&t.2, i, &t.0);
    }
    if wahl.is_none() {
        for i in 0..m.punkte.len() {
            netz.knoten.entry(i).or_insert("");
        }
    }
    for (i, j) in m.lager.iter().enumerate() {
        if netz.knoten.contains_key(j) {
            netz.lager.push((*j, i))
        }
    }
    teilwerte(s, m, l, wahl, netz)
}

/// Indizes in den unveränderten globalen Ergebnisfeldern. Die Auflagerkraft
/// gehört dem ganzen Knoten, auch wenn dort mehrere Teile anschließen.
#[derive(Default)]
struct Teilnetz<'a> {
    knoten: BTreeMap<usize, &'a str>,
    staebe: BTreeMap<&'a str, Vec<usize>>,
    schalen: Vec<usize>,
    lager: Vec<(usize, usize)>,
}
impl<'a> Teilnetz<'a> {
    fn stab(&mut self, id: &'a str, i: usize, a: usize, b: usize) {
        self.staebe.entry(id).or_default().push(i);
        for j in [a, b] {
            self.knoten.entry(j).or_insert(id);
        }
    }
    fn schale(&mut self, id: &'a str, i: usize, q: &[usize]) {
        self.schalen.push(i);
        for &j in q {
            self.knoten.entry(j).or_insert(id);
        }
    }
}
fn teilwerte(
    s: &System,
    m: &Netz,
    l: &Lauf,
    wahl: Option<&str>,
    netz: Teilnetz<'_>,
) -> R<Auswertung> {
    let Teilnetz {
        knoten,
        staebe,
        schalen,
        lager,
    } = netz;
    if m.faelle.len() != l.faelle.len() || m.faelle.is_empty() {
        return Err("Lastfälle im Gesamtmodell fehlen.".into());
    }
    let mut raus = Auswertung {
        schema: "kionov.building-response/1",
        familien: BTreeMap::new(),
        bezug: wahl.map(str::to_owned),
        offen: vec![],
    };
    if knoten.is_empty() {
        return Err("Keine vernetzten Elemente zur Auswahl vorhanden.".into());
    }
    let zu: Vec<_> = (0..m.faelle.len()).map(|k| familie(m, s, k)).collect();
    for (k, f) in l.faelle.iter().enumerate() {
        let name = &m.faelle[k];
        if f.u.len() != m.punkte.len()
            || f.enden.len() != m.staebe.len()
            || f.mitte.len() != m.schalen.len()
            || f.lager.len() != m.lager.len()
        {
            return Err(format!("{name} · unvollständiges FEM-Ergebnis."));
        }
        let g = raus.familien.entry(zu[k]).or_default();
        g.faelle.push(k);
        for (&i, &id) in &knoten {
            weg(&mut g.verschiebung, f.u[i], || Ort {
                bauteil: id.into(),
                fall: k,
                name: name.clone(),
                art: "Knoten",
                index: i,
                punkt_m: m.punkte[i],
                x_m: None,
                seite: "",
                u_mm: Some(f.u[i]),
                gleichzeitig: f.u[i].into(),
                achsen: None,
            })?;
        }
        for &(i, index) in &lager {
            let v = &f.lager[index];
            if let Some(&id) = knoten.get(&i) {
                for (j, bez) in REAKTION.iter().enumerate() {
                    pruefe(&mut g.auflager, bez, v[j], || Ort {
                        bauteil: id.into(),
                        fall: k,
                        name: name.clone(),
                        art: "Lagerknoten",
                        index: i,
                        punkt_m: m.punkte[i],
                        x_m: None,
                        seite: "",
                        u_mm: Some(f.u[i]),
                        gleichzeitig: v.to_vec(),
                        achsen: None,
                    })?;
                }
            }
        }
        for &i in &schalen {
            let (q, _, id) = &m.schalen[i];
            let v = f.mitte[i];
            for (j, bez) in SCHALEN.iter().enumerate() {
                pruefe(&mut g.schale, bez, crate::fem::schalenwert(&v, j), || Ort {
                    bauteil: id.clone(),
                    fall: k,
                    name: name.clone(),
                    art: "Schale",
                    index: i,
                    punkt_m: mitte(&m.punkte, q),
                    x_m: None,
                    seite: "Mitte",
                    u_mm: Some(mitte(&f.u, q)),
                    gleichzeitig: v.into(),
                    achsen: m.basis(i, id).copied(),
                })?;
            }
            let feld = crate::fem::Verlauf::neu(m, f, i)?;
            // Für jede lineare Momentenkomponente ist die Zusatzkrümmung
            // proportional zu a·grad(27 N₀N₁N₂). Sie hat im Inneren nur
            // einen Sattel. Am Rand liegen die Extrema in den Kantenmitten
            // oder an den Ecken. Auch das Maximum des Spektralradius ist
            // dort enthalten (Maximum der gerichteten Biegemomente).
            if m.innenrotation {
                for (h, seite) in ["Mitte AB", "Mitte BC", "Mitte CA"].into_iter().enumerate() {
                    let paar = [q[h], q[(h + 1) % 3]];
                    let punkt_m = mitte(&m.punkte, &paar);
                    let rand = feld.bei(punkt_m);
                    for j in [3, 4, 5, 8] {
                        pruefe(
                            &mut g.schalenrand,
                            SCHALEN[j],
                            crate::fem::schalenwert(&rand, j),
                            || Ort {
                                bauteil: id.clone(),
                                fall: k,
                                name: name.clone(),
                                art: "Schale",
                                index: i,
                                punkt_m,
                                x_m: None,
                                seite,
                                u_mm: Some(mitte(&f.u, &paar)),
                                gleichzeitig: rand.into(),
                                achsen: Some(feld.achsen),
                            },
                        )?;
                    }
                }
            }
            for (&node, seite) in q.iter().zip(["Ecke A", "Ecke B", "Ecke C"]) {
                let punkt_m = m.punkte[node];
                let rand = feld.bei(punkt_m);
                for j in [6, 7, 9] {
                    pruefe(
                        &mut g.schalenrand,
                        SCHALEN[j],
                        crate::fem::schalenwert(&rand, j),
                        || Ort {
                            bauteil: id.clone(),
                            fall: k,
                            name: name.clone(),
                            art: "Schale",
                            index: i,
                            punkt_m,
                            x_m: None,
                            seite,
                            u_mm: Some(f.u[node]),
                            gleichzeitig: rand.into(),
                            achsen: Some(feld.achsen),
                        },
                    )?;
                }
            }
        }
    }
    for (id, indices) in staebe {
        let t = s
            .teile
            .iter()
            .find(|t| t.id == id)
            .ok_or_else(|| format!("{id} · Modellbezug des Stabs fehlt."))?;
        let reihe = match stabschnitt::auswerten(t, m, l, &indices) {
            Ok(z) => Some(z),
            Err(e) => {
                raus.offen
                    .push(format!("{id} · nur Elementendkräfte · {e}"));
                None
            }
        };
        let start = m.staebe[indices[0]].0;
        let ende = m.staebe[*indices.last().unwrap()].1;
        let laenge = norm(minus(m.punkte[ende], m.punkte[start]));
        for (k, f) in l.faelle.iter().enumerate() {
            let g = raus.familien.get_mut(zu[k]).unwrap();
            let name = &m.faelle[k];
            let mut vorher = 0.;
            let mut probe = 0;
            for &i in &indices {
                let (a, b, _, _, _) = m.staebe[i];
                let d = minus(m.punkte[b], m.punkte[a]);
                let dx = norm(d);
                let linie = Linie::neu(m, f, k, i);
                let ort = |x: f64, seite, gleichzeitig: Vec<f64>| Ort {
                    bauteil: id.into(),
                    fall: k,
                    name: name.clone(),
                    art: "Stab",
                    index: i,
                    punkt_m: zwischen(m.punkte[a], m.punkte[b], x),
                    x_m: reihe.as_ref().map(|_| vorher + x * dx),
                    seite,
                    u_mm: linie.map(|l| l.u(x)).or_else(|| {
                        if x == 0. {
                            Some(f.u[a])
                        } else if x == 1. {
                            Some(f.u[b])
                        } else {
                            None
                        }
                    }),
                    gleichzeitig,
                    achsen: Some(stabschnitt::achsen(d)),
                };
                let mut schnitt = |x: f64, seite: &'static str, v: [f64; 6]| -> R<()> {
                    for (j, bez) in STAB.iter().enumerate() {
                        pruefe(&mut g.stab, bez, v[j], || ort(x, seite, v.into()))?;
                    }
                    Ok(())
                };
                if let Some(r) = &reihe {
                    let zeile = &r.cases[k].samples;
                    while let Some(p) = zeile.get(probe).filter(|p| p.element_index == i) {
                        let x = ((p.x_m - vorher) / dx).clamp(0., 1.);
                        schnitt(x, p.side, p.values)?;
                        probe += 1;
                    }
                } else {
                    g.nur_endkraefte.insert(id.to_owned());
                    schnitt(0., "right", std::array::from_fn(|j| -f.enden[i][j]))?;
                    schnitt(1., "left", std::array::from_fn(|j| f.enden[i][j + 6]))?;
                }
                if let Some(linie) = linie {
                    for j in 0..4 {
                        for x in linie.innen(j) {
                            let u = linie.u(x);
                            weg(&mut g.verschiebung, u, || ort(x, "inside", u.into()))?;
                        }
                    }
                    if reihe.is_some() && laenge > 1e-8 {
                        let p = |x: f64| zwischen(f.u[start], f.u[ende], x / laenge);
                        let rel = linie.relativ(p(vorher), p(vorher + dx));
                        for j in 0..4 {
                            for x in rel.innen(j).into_iter().chain([0., 1.]) {
                                let u = rel.u(x);
                                weg(&mut g.sehne, u, || ort(x, "Sehne A–B", u.into()))?;
                            }
                        }
                    }
                } else {
                    g.ohne_feldweg.insert(id.to_owned());
                }
                vorher += dx;
            }
        }
    }
    if raus.familien.values().any(|f| !f.ohne_feldweg.is_empty()) {
        raus.offen.push("Stäbe ohne gültige lineare Feldrekonstruktion · Verschiebungen nur an Knoten, keine vollständigen Feldextrema.".into())
    }
    if !m.faelle.iter().enumerate().any(|(i, _)| zu[i] == "ULS_STR") {
        raus.offen.push(
            "Kein als ULS_STR klassifizierter Fall. Keine GZT-Schnittgrößen für Bauteilbemessung."
                .into(),
        )
    }
    if !zu.iter().any(|f| f.starts_with("SLS_")) {
        raus.offen.push("Keine GZG-Familie berechnet.".into())
    }
    Ok(raus)
}

impl Ort {
    pub(crate) fn stelle(&self) -> String {
        let [x, y, z] = self.punkt_m;
        let station = self
            .x_m
            .map(|d| format!(" · x = {d:.3} m"))
            .unwrap_or_default();
        let seite = match self.seite {
            "right" => " · aus x+",
            "left" => " · aus x−",
            "inside" => " · Feld",
            "Mitte" => " · Mitte",
            "Ecke A" => " · Ecke A",
            "Ecke B" => " · Ecke B",
            "Ecke C" => " · Ecke C",
            "Sehne A–B" => " · Sehne A–B",
            _ => "",
        };
        format!(
            "{} {}{station}{seite} · ({x:.3} / {y:.3} / {z:.3}) m",
            self.art, self.index
        )
    }
    pub(crate) fn vektor(&self) -> String {
        let namen: &[&str] = match self.gleichzeitig.len() {
            8 => &SCHALEN,
            6 if self.art == "Stab" => &STAB,
            6 => &REAKTION,
            _ => &UX[1..],
        };
        let einheit = match self.gleichzeitig.len() {
            8 => "kN/m und kNm/m",
            6 => "kN und kNm",
            _ => "mm",
        };
        format!(
            "{} · {einheit}",
            namen
                .iter()
                .zip(&self.gleichzeitig)
                .map(|(n, x)| format!("{n} {x:.4}"))
                .collect::<Vec<_>>()
                .join(" · ")
        )
    }
}
