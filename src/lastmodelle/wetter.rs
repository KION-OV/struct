//! Zusammengehörige Lastbilder für die Gebäudehülle. Die übernommenen
//! Zeilen verwenden unverändert den EN-1991-Rechenkern des Einzelmodells.
use super::{
    feld, optional, schnee, uebernehmen, windmaske, zahl, zonen, Ansatz, Ergebnis, Geometrie,
    Modell, Schnee, Wind, Zone,
};
use crate::{
    bilanz::Rolle,
    fem::{norm, Netz, Punkt},
    norm::{Aktion, Art, Muster},
    plan::Plan,
    polygon::{dot, ringe},
    system::{hash, kreuz, minus, plus, Körper, Last, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
mod felder;
mod randlast;
mod sicht;
#[cfg(test)]
mod tests;
pub(crate) use sicht::Sicht;
const LUFT: &str = "Gebäude · Wind";
const DACH: &str = "Gebäude · Schnee";
type Wrench = [f64; 6];

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Buch {
    land: String,
    region: String,
    umfang: String,
    empfaenger: BTreeMap<String, Empfaenger>,
    wind: Beleg,
    schnee: Beleg,
    bilder: Vec<Bild>,
    bindung: Bindung,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Bindung {
    stand: String,
    original: String,
    zeilen: BTreeMap<String, usize>,
    aktionen: BTreeMap<String, String>,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Beleg {
    ausgabe: String,
    abschnitt: String,
    quelle: String,
    aktion: Aktion,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Empfaenger {
    wind: bool,
    schnee: bool,
    aussen: Option<Punkt>,
    band_w: f64,
    band_s: f64,
    neigung: f64,
    begruendung: String,
    oeffnungen: Vec<Loch>,
    geometrie: String,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Loch {
    #[default]
    Offen,
    Frei,
    Rand13,
    Rand24,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Bild {
    fall: String,
    beleg: String,
    last: Ansatz,
    /// Strömungsrichtung im globalen Grundriss, mathematisch positiv.
    winkel: Option<f64>,
    luv: Option<f64>,
    lee: Option<f64>,
    seite: Option<f64>,
    /// Bei einer zweiten Öffnungssituation wird cpi für die ganze Hülle ersetzt.
    innen: Option<(String, f64)>,
    felder: BTreeMap<String, Korrektur>,
    ausschluss: BTreeSet<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Korrektur {
    wert: Option<f64>,
    ze: Option<f64>,
    qp: Option<f64>,
    zonen: Vec<Zone>,
    auslassen: bool,
    grund: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Nachweis {
    stand: String,
    cases: BTreeMap<String, Stellung>,
    #[serde(skip)]
    zeilen: Vec<Last>,
    #[serde(skip)]
    aktionen: BTreeMap<String, Aktion>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stellung {
    kind: &'static str,
    expected: Wrench,
    scale: Wrench,
    members: BTreeMap<String, Value>,
}
fn text(v: &str) -> bool {
    (8..=2048).contains(&v.trim().len()) && !v.contains('\0')
}
fn stand(t: &Körper) -> String {
    hash(&(
        &t.id,
        &t.geschoss,
        &t.punkte,
        &t.kontur,
        &t.aussparungen,
        &t.loecher,
        &t.versatz,
        &t.flaeche,
        &t.rolle,
        &t.bogen,
    ))
}
fn neu_aktion(titel: &str) -> Aktion {
    Aktion {
        art: Art::Q,
        kategorie: titel.into(),
        alpha: 1.,
        ..Default::default()
    }
}
impl Buch {
    fn neu(s: &System) -> Self {
        let mut v = Self::default();
        if let Some(n) = &s.norm {
            v.land = n.country.clone();
            v.region = n.region.clone();
        }
        v.wind.aktion = neu_aktion("Wind");
        v.schnee.aktion = neu_aktion("Schnee");
        v
    }
    pub(crate) fn gehoert(&self, l: &Last) -> bool {
        self.bindung.aktionen.contains_key(&l.fall) && self.bindung.zeilen.contains_key(&hash(l))
    }
    fn grundmodell(&self, s: &System) -> R<System> {
        let mut q = s.clone();
        q.wetter = None;
        q.bestaetigt.clear();
        let mut b = self.bindung.zeilen.clone();
        q.lasten.retain(|l| {
            if !self.bindung.aktionen.contains_key(&l.fall) {
                return true;
            }
            if let Some(a) = b.get_mut(&hash(l)).filter(|n| **n > 0) {
                *a -= 1;
                false
            } else {
                true
            }
        });
        if b.values().any(|&a| a != 0) {
            return Err("Übernommene Wetterlast wurde einzeln geändert oder entfernt. Den früheren Stand wiederherstellen oder den Bezug lösen und die Einzelwerte prüfen.".into());
        }
        let n = q
            .norm
            .as_mut()
            .ok_or("Unter Kombinationen das Projektland und die Berechnungsgrundlage eintragen.")?;
        for (k, h) in &self.bindung.aktionen {
            if n.aktionen.get(k).is_none_or(|a| hash(a) != *h) {
                return Err(format!("{k} · Übernommene Aktion geändert. Faktoren, Gruppen und Ausschlüsse im Wetterbild pflegen oder Bezug lösen."));
            }
            n.aktionen.remove(k);
        }
        Ok(q)
    }
    fn ableiten(&self, s: &System, p: &Plan) -> R<(Nachweis, System)> {
        if !text(&self.umfang) {
            return Err("Gebäudehülle, Lasteinleitung, geschlossene und offene Anteile sowie betrachtete Laststellungen begründen.".into());
        }
        if self.empfaenger.is_empty()
            || self.empfaenger.len() > 2048
            || self.bilder.is_empty()
            || self.bilder.len() > 64
        {
            return Err("1 bis 2048 Empfänger und 1 bis 64 Lastbilder erforderlich.".into());
        }
        let mut q = self.grundmodell(s)?;
        let n = q.norm.as_ref().unwrap();
        if n.generation != 1
            || n.country != self.land
            || n.region != self.region
            || !["DE", "AT"].contains(&self.land.as_str())
        {
            return Err(
                "Land, Region und erste Normgeneration mit den Kombinationen abgleichen.".into(),
            );
        }
        let ids = q
            .faelle()
            .into_iter()
            .chain(n.aktionen.keys().cloned())
            .chain(q.kombinationen.iter().map(|k| k.name.clone()))
            .collect::<BTreeSet<_>>();
        let mut a = Nachweis {
            stand: String::new(),
            zeilen: vec![],
            aktionen: BTreeMap::new(),
            cases: BTreeMap::new(),
        };
        let mut vor = self.clone();
        vor.bindung = Bindung::default();
        let index = q
            .teile
            .iter()
            .map(|t| (t.id.as_str(), t))
            .collect::<BTreeMap<_, _>>();
        if index.len() != q.teile.len() {
            return Err("Doppelte Bauteilkennung.".into());
        }
        for (id, r) in &self.empfaenger {
            let t = index
                .get(id.as_str())
                .ok_or_else(|| format!("{id} · Lastempfänger fehlt."))?;
            if !r.wind && !r.schnee
                || stand(t) != r.geometrie
                || t.gesperrt
                || t.rolle != Rolle::Tragend
                || t.bogen.is_some()
                || q.profile.contains_key(id)
            {
                return Err(format!("{id} · Geometrie, Bearbeitungssperre oder Tragfunktion geändert. Empfänger erneut zuordnen und Öffnungen prüfen."));
            }
            if r.wind
                && !self
                    .bilder
                    .iter()
                    .any(|b| matches!(&b.last, Ansatz::Wind(_)))
                || r.schnee
                    && !self
                        .bilder
                        .iter()
                        .any(|b| matches!(&b.last, Ansatz::Schnee(_)))
            {
                return Err(format!("{id} · Gewählte Wetterart ohne Laststellung."));
            }
        }
        for b in &self.bilder {
            let w = matches!(&b.last, Ansatz::Wind(_));
            if !w && (!matches!(&b.last, Ansatz::Schnee(_)) || b.innen.is_some()) {
                return Err("Lastbild nur für Wind oder Schnee.".into());
            }
            if !text(&b.beleg) {
                return Err(format!("{} · Annahmen der Laststellung belegen.", b.fall));
            }
            if b.felder.keys().any(|k| {
                self.empfaenger
                    .get(k)
                    .is_none_or(|a| if w { !a.wind } else { !a.schnee })
            }) {
                return Err(format!(
                    "{} · Feldkorrekturen ohne passenden Empfänger prüfen.",
                    b.fall
                ));
            }
            let (quelle, gruppe, code) = if w {
                (&self.wind, LUFT, "W")
            } else {
                (&self.schnee, DACH, "S")
            };
            if !text(&quelle.quelle) || !text(&quelle.abschnitt) {
                return Err(format!(
                    "{gruppe} · Abschnitt und Quelle der Kennwerte fehlen."
                ));
            }
            let mut wirkung = vec![(&b.fall, None)];
            if let Some((name, v)) = &b.innen {
                if !v.is_finite() || matches!(&b.last,Ansatz::Wind(z) if z.cpi==Some(*v)) {
                    return Err("Zweite Innendruckstellung unterscheidbar eingeben.".into());
                }
                wirkung.push((name, Some(*v)));
            }
            for (fall, cpi) in wirkung {
                if fall.trim() != fall
                    || fall.is_empty()
                    || fall.len() > 100
                    || fall.chars().any(char::is_control)
                    || ids.contains(fall)
                    || a.cases.contains_key(fall)
                {
                    return Err(format!(
                        "Lastfall „{fall}“ eindeutig benennen und von bestehenden Fällen trennen."
                    ));
                }
                let mut aktion =
                    crate::einwirkung::wetterfall(n, &quelle.aktion, code, gruppe, fall)?;
                if aktion.psi.is_none()
                    || aktion.gamma[1] <= 0.
                    || aktion.art != Art::Q
                    || aktion.alpha != 1.
                {
                    return Err(format!("{gruppe} · Veränderliche Einwirkung mit γ und ψ ohne Nutzlastreduktion angeben."));
                }
                aktion.gruppe = gruppe.into();
                aktion.muster = Muster::Alternativ;
                aktion.ausschluss = b.ausschluss.clone();
                a.aktionen.insert(fall.clone(), aktion);
                let mut v = Stellung {
                    kind: if w { "wind" } else { "snow" },
                    expected: [0.; 6],
                    scale: [0.; 6],
                    members: BTreeMap::new(),
                };
                let start = a.zeilen.len();
                for (id, r) in &self.empfaenger {
                    if !(if w { r.wind } else { r.schnee }) {
                        continue;
                    }
                    let t = index[id.as_str()];
                    v.erfassen(&mut a.zeilen, t, p, r, b, fall, cpi, quelle, &self.land)
                        .map_err(|x| format!("{fall} · {id} · {x}"))?;
                    if q.lasten.len() + a.zeilen.len() > 4096 {
                        return Err("Mehr als 4096 Lastzeilen einschließlich der Lasteinleitung an Öffnungen.".into());
                    }
                }
                if a.zeilen.len() == start {
                    return Err(format!("{fall} · Kein wirksamer Lastempfänger."));
                }
                a.cases.insert(fall.clone(), v);
            }
        }
        for n in a.aktionen.values() {
            for name in &n.ausschluss {
                if !ids.contains(name) && !a.aktionen.contains_key(name) {
                    return Err(format!("Ausschluss für {name} ohne passenden Lastfall."));
                }
            }
        }
        a.stand = hash(&(
            "struct-wetter/1",
            &p.bezug,
            &n.basis,
            n.generation,
            &vor,
            &a.aktionen,
            &a.zeilen,
        ));
        let n = q.norm.as_mut().unwrap();
        n.aktionen.extend(a.aktionen.clone());
        q.lasten.extend(a.zeilen.clone());
        let mut b = self.clone();
        b.bindung = Bindung {
            stand: a.stand.clone(),
            original: p.bezug.digest.clone(),
            aktionen: a
                .aktionen
                .iter()
                .map(|(k, v)| (k.clone(), hash(v)))
                .collect(),
            zeilen: BTreeMap::new(),
        };
        for l in &a.zeilen {
            *b.bindung.zeilen.entry(hash(l)).or_default() += 1;
        }
        q.wetter = Some(Box::new(b));
        if q.faelle().len() > 64 {
            return Err("Über 64 Basisfälle im Gesamtmodell. Lastbilder prüfen.".into());
        }
        // Die Einzelmodellprüfung erfasst auch ältere Wind- und Schneelasten.
        super::pruefen(&q, p)?;
        Ok((a, q))
    }
    pub(crate) fn pruefen(&self, s: &System, p: &Plan) -> R<Nachweis> {
        let (a, neu) = self.ableiten(s, p)?;
        if self.bindung.stand != a.stand
            || self.bindung.original != p.bezug.digest
            || neu.wetter.as_deref() != Some(self)
            || s.lasten
                .iter()
                .filter(|l| a.aktionen.contains_key(&l.fall))
                .count()
                != a.zeilen.len()
        {
            return Err("Wetterbilder, Hülle oder Projektstand geändert. Lasten erneut prüfen und übernehmen.".into());
        }
        Ok(a)
    }
    pub(crate) fn bericht(&self, s: &System, p: &Plan, m: &Netz) -> R<Value> {
        let a = self.pruefen(s, p)?;
        a.fallbildung(&m.design)?;
        let vergleich = a.vergleichen(m)?;
        Ok(
            json!({"schema":"kionov.weather-actions/1","run":s.stand(p),"snapshot":p.bezug.digest,
            "input":self,"actions":a.aktionen,"derivation":&a,"meshAudit":vergleich,
            "units":["kN","kNm"],"momentAboutM":[0,0,0],"approved":false}),
        )
    }
}
