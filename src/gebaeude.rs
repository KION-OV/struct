//! Übertragung einer bewusst gewählten Gruppe von PLAN-Bauteilen.
//! Autoritativ bleiben die normalen Körper und Lasten des Fachmodells.
//! Weder die PLAN-Datei noch manuell bearbeitete Positionen werden überschrieben.
use crate::{
    bilanz::Rolle,
    plan::{Bauteil, Plan, Pt},
    streckenlast::Linie,
    system::{hash, Körper, Last, System, R},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod serien;
mod sicht;
pub use sicht::Sicht;
#[cfg(test)]
mod pruefung;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Art {
    #[default]
    Einzel,
    Schale,
    Stab,
    Fest,
    Aufbau,
    Treppe,
    Fuellung,
    Ohne,
}
impl Art {
    fn name(self) -> &'static str {
        match self {
            Self::Einzel => "Einzeln bearbeiten",
            Self::Schale => "Tragende Schale",
            Self::Stab => "Tragender Rechteckstab",
            Self::Fest => "Feste Trennwand",
            Self::Aufbau => "Auflast der Platte",
            Self::Treppe => "Zwei Treppenauflager",
            Self::Fuellung => "Fenster oder Tür als Last",
            Self::Ohne => "Ohne eigenen Lastansatz",
        }
    }
    fn passt(self, t: &Bauteil) -> bool {
        match self {
            Self::Einzel | Self::Ohne => true,
            Self::Stab => {
                matches!(t.art.as_str(), "Stütze" | "Träger" | "Dachstab")
                    && t.fach.bogen.is_none()
                    && t.fach.bim.is_none()
                    && t.fach.kontur.is_empty()
            }
            Self::Schale => {
                matches!(t.art.as_str(), "Decke" | "Gründung" | "Dach" | "Wand")
                    && t.fach.bogen.is_none()
                    && t.fach.bim.is_none()
                    && t.fach.linie.is_none()
            }
            Self::Fest => {
                t.art == "Wand"
                    && t.fach.bogen.is_none()
                    && t.fach.bim.is_none()
                    && t.fach.linie.is_none()
                    && t.fach.kontur.is_empty()
                    && t.fach.bereich.is_none()
            }
            Self::Fuellung => matches!(t.art.as_str(), "Tür" | "Fenster") && t.bezug.is_some(),
            Self::Treppe => t.art == "Treppe",
            Self::Aufbau => t.art == "Bodenaufbau",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ansatz {
    art: Art,
    beleg: String,
    material: String,
    e_gpa: f64,
    nu: f64,
    wichte: f64,
    g: f64,
    q: f64,
    fall_g: String,
    fall_q: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stab: Option<Stab>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stab {
    hoehe_m: f64,
    gelenke: [bool; 2],
    versatz: [f64; 3],
}
impl Default for Ansatz {
    fn default() -> Self {
        Self {
            art: Art::Einzel,
            beleg: String::new(),
            material: String::new(),
            e_gpa: 0.,
            nu: 0.,
            wichte: 0.,
            g: 0.,
            q: 0.,
            fall_g: "G".into(),
            fall_q: "Q".into(),
            stab: None,
        }
    }
}
impl Ansatz {
    fn pruefen(&self, t: &Bauteil) -> R<()> {
        if !self.art.passt(t) {
            return Err("Die Zuordnung passt nicht zum PLAN-Bauteil.".into());
        }
        if self.art == Art::Einzel {
            return Ok(());
        }
        if !(8..=2048).contains(&self.beleg.trim().len()) || self.beleg.contains('\0') {
            return Err("Quelle oder Begründung der Zuordnung ergänzen.".into());
        }
        let name = |q: &str| {
            !q.trim().is_empty()
                && q.len() <= 128
                && !q.chars().any(char::is_control)
                && q.trim() == q
        };
        if self.art != Art::Ohne
            && (!name(&self.fall_g)
                || self.q > 0. && (!name(&self.fall_q) || self.fall_q == self.fall_g))
        {
            return Err("Lastfallnamen prüfen. G und Q getrennt anlegen.".into());
        }
        if ![self.q, self.g].iter().all(|q| (0.0..=1e5).contains(q)) {
            return Err("Charakteristische Auflasten in kN/m² positiv nach unten angeben.".into());
        }
        if matches!(self.art, Art::Treppe | Art::Aufbau | Art::Fuellung) && self.g <= 0. {
            return Err("Ständige Last in kN/m² angeben.".into());
        }
        if self.art == Art::Stab {
            let a = self
                .stab
                .as_ref()
                .ok_or("Stabhöhe, Achslage und Gelenke fehlen.")?;
            if !(1e-5..=100.).contains(&a.hoehe_m)
                || a.versatz.iter().any(|x| !x.is_finite() || x.abs() > 100.)
                || self.g != 0.
                || t.fach.exzentrizitaet_m.is_some_and(|v| v != a.versatz)
                || t.fach
                    .anschluss
                    .as_ref()
                    .is_some_and(|x| x != "starr" || a.gelenke != [false; 2])
            {
                return Err("Stabquerschnitt, Achsversatz oder Endfreigaben fehlen oder widersprechen PLAN. Abweichungen einzeln bearbeiten.".into());
            }
        }
        if matches!(self.art, Art::Schale | Art::Stab)
            && (self.material.trim().is_empty()
                || self.material.len() > 255
                || !(1e-6..=5e3).contains(&self.e_gpa)
                || !(-0.99..0.5).contains(&self.nu))
        {
            return Err("Material, Elastizitätsmodul und Querdehnzahl belegen.".into());
        }
        if matches!(self.art, Art::Fest | Art::Schale | Art::Stab)
            && (!(0.001..=500.).contains(&self.wichte) || !(1e-5..=100.).contains(&t.dicke))
        {
            return Err("Wichte in kN/m³ und Bauteildicke prüfen.".into());
        }
        if !matches!(self.art, Art::Treppe | Art::Schale) && self.q != 0.
            || matches!(self.art, Art::Fest | Art::Ohne) && self.g != 0.
        {
            return Err("Für diese Zuordnung unpassende Zusatzlast. Werte zurücksetzen.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Bindung {
    teile: BTreeMap<String, String>,
    lasten: BTreeMap<String, usize>,
    ansatz: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    digest: String,
    ansaetze: BTreeMap<String, Ansatz>,
    bindung: Bindung,
    #[serde(skip_serializing_if = "Option::is_none")]
    serie: Option<serien::Vorlage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    herleitung: Option<serien::Herleitung>,
}
struct Vorschau {
    system: System,
    bindung: Bindung,
    lastzahl: usize,
    summe: BTreeMap<(String, String), f64>,
    frei: usize,
}
fn punkt(p: Pt, z: f64) -> [f64; 3] {
    [p.x, p.y, z]
}
fn last(ziel: &str, t: &Bauteil, fall: &str, wert: f64, linie: Option<Linie>) -> Last {
    Last {
        fall: fall.to_owned(),
        id: ziel.to_owned(),
        quelle: t.token.clone(),
        linie,
        v: [0., 0., -wert],
        ..Default::default()
    }
}
fn wandmass(t: &Bauteil, o: &Bauteil) -> R<(f64, f64, f64)> {
    let l = t.laenge();
    let x = |p: Pt| -> R<f64> {
        let (dx, dy) = (t.b.x - t.a.x, t.b.y - t.a.y);
        let (u, v) = (p.x - t.a.x, p.y - t.a.y);
        let r = (dx * u + dy * v) / l;
        if !r.is_finite()
            || l < 1e-6
            || (dx * v - dy * u).abs() > 1e-6 * l
            || r < -1e-6
            || r > l + 1e-6
        {
            return Err(format!(
                "{} · Öffnungsachse liegt nicht auf der Wand.",
                o.token
            ));
        }
        Ok(r.clamp(0., l))
    };
    let (a, b) = (x(o.a)?, x(o.b)?);
    let z = o.fach.bruestung_m.ok_or("Brüstung fehlt.")?;
    if (b - a).abs() < 1e-6
        || o.hoehe <= 0.
        || z < 0.
        || z + o.hoehe > t.hoehe + 1e-7
        || t.geschoss != o.geschoss
    {
        return Err(format!(
            "{} · Öffnungsbreite, Lage und Höhe prüfen.",
            o.token
        ));
    }
    Ok((a.min(b), a.max(b), z))
}
/// Erzeugt die Eigenlast einer fest eingebauten, nichttragenden Wand
/// als abschnittsweise konstante Last auf der Rohplattenmitte.
fn fest(p: &Plan, t: &Bauteil, a: &Ansatz, ziel: &str, z: f64) -> R<Vec<Last>> {
    let l = t.laenge();
    if l < 1e-6 || t.hoehe <= 0. {
        return Err("Wandlänge und Höhe prüfen.".into());
    }
    let mut schnitt = vec![0., l];
    let mut fenster = vec![];
    for o in p
        .teile
        .iter()
        .filter(|v| v.bezug.as_ref() == Some(&t.token))
    {
        if !matches!(o.art.as_str(), "Tür" | "Fenster") {
            return Err("Sonderöffnung einzeln zuordnen.".into());
        }
        let (x, y, h) = wandmass(t, o)?;
        schnitt.extend([x, y]);
        fenster.push((x, y, h, h + o.hoehe));
    }
    schnitt.sort_by(f64::total_cmp);
    schnitt.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
    let punkt = |x: f64| {
        [
            t.a.x + (t.b.x - t.a.x) * x / l,
            t.a.y + (t.b.y - t.a.y) * x / l,
            z,
        ]
    };
    let mut lasten = vec![];
    for w in schnitt.windows(2) {
        let x = (w[0] + w[1]) * 0.5;
        let mut teile = fenster
            .iter()
            .filter(|&&(a, b, _, _)| x > a && x < b)
            .map(|&(_, _, u, v)| (u, v))
            .collect::<Vec<_>>();
        teile.sort_by(|a, b| a.0.total_cmp(&b.0));
        if teile.windows(2).any(|s| s[1].0 < s[0].1 - 1e-8) {
            return Err("Überlappende Öffnungen in der Trennwand.".into());
        }
        let netto = t.hoehe - teile.iter().map(|(a, b)| b - a).sum::<f64>();
        if netto > 1e-8 {
            let linie = Linie {
                a: punkt(w[0]),
                b: punkt(w[1]),
                faktor_b: 1.,
            };
            lasten.push(last(
                ziel,
                t,
                &a.fall_g,
                netto * t.dicke * a.wichte,
                Some(linie),
            ));
        }
    }
    if lasten.is_empty() {
        return Err("Wand ohne verbleibende Fläche.".into());
    }
    Ok(lasten)
}
fn treppe(t: &Bauteil, a: &Ansatz, unten: &str, oben: &str, z0: f64, z1: f64) -> R<Vec<Last>> {
    let l = t.laenge();
    if l < 1e-6 || t.dicke <= 0. || z0 >= z1 || unten == oben {
        return Err("Lauflänge, Breite, Richtung und Platten der Treppe prüfen.".into());
    }
    let (x, y) = (
        (t.a.y - t.b.y) * t.dicke * 0.5 / l,
        (t.b.x - t.a.x) * t.dicke * 0.5 / l,
    );
    let mut lasten = vec![];
    for (ziel, o, z) in [(unten, t.a, z0), (oben, t.b, z1)] {
        let linie = Linie {
            a: [o.x - x, o.y - y, z],
            b: [o.x + x, o.y + y, z],
            faktor_b: 1.,
        };
        for (f, w) in [(&a.fall_g, a.g), (&a.fall_q, a.q)] {
            if w > 0. {
                lasten.push(last(ziel, t, f, w * l / 2., Some(linie.clone())))
            }
        }
    }
    Ok(lasten)
}
fn netto(k: &Körper) -> R<f64> {
    use crate::{
        fem::norm,
        system::{kreuz, minus, plus},
    };
    let mut fl = 0.;
    for (i, r) in crate::polygon::ringe(k)?.iter().enumerate() {
        let mut v = [0.; 3];
        for w in r[1..].windows(2) {
            v = plus(v, kreuz(minus(w[0], r[0]), minus(w[1], r[0])));
        }
        fl += if i == 0 { 0.5 } else { -0.5 } * norm(v);
    }
    if fl < 1e-8 || !fl.is_finite() {
        return Err("Nettoschalenfläche ist nicht positiv.".into());
    }
    Ok(fl)
}
fn form(k: &Körper) -> String {
    let mut b = k.clone();
    b.bettung = None;
    hash(&b)
}
impl Eingabe {
    fn neu(p: &Plan) -> Self {
        Self {
            digest: p.bezug.digest.clone(),
            ..Self::default()
        }
    }
    fn vorbereiten(&self, p: &Plan, s: &System) -> R<Vorschau> {
        if self.digest != p.bezug.digest || p.geschosse.is_empty() || p.pfad.is_none() {
            return Err(
                "Diese Zuordnungen gehören zu einem anderen PLAN-Stand. Arbeitsblatt neu anlegen."
                    .into(),
            );
        }
        let mut neu = s.clone();
        let original = System::quelle(p);
        let mut vorschlag = original.clone();
        vorschlag.regeln(p);
        let idx: BTreeMap<_, _> = s
            .teile
            .iter()
            .enumerate()
            .map(|(i, k)| (k.id.as_str(), i))
            .collect();
        let plan: BTreeMap<_, _> = p
            .teile
            .iter()
            .enumerate()
            .map(|(i, t)| (t.token.as_str(), i))
            .collect();
        if idx.len() != s.teile.len() || plan.len() != p.teile.len() || self.ansaetze.len() > 25000
        {
            return Err("Bauteilkennungen oder Anzahl ungültig.".into());
        }
        let mut zurueck = self.bindung.lasten.clone();
        neu.lasten.retain(|l| {
            if let Some(n) = zurueck.get_mut(&hash(l)).filter(|n| **n > 0) {
                *n -= 1;
                false
            } else {
                true
            }
        });
        if zurueck.values().any(|&v| v > 0) {
            return Err("Eine erzeugte Last wurde direkt verändert oder entfernt. Den Eintrag wiederherstellen oder das Arbeitsblatt lösen und die Einzelbearbeitung fortsetzen.".into());
        }
        let objekte: BTreeSet<_> = self
            .bindung
            .teile
            .keys()
            .chain(self.ansaetze.keys())
            .collect();
        let mut bindung = Bindung {
            ansatz: hash(&self.ansaetze),
            ..Default::default()
        };
        let mut summe = BTreeMap::<(String, String), f64>::new();
        let mut lasten = vec![];
        let mut fallarten = BTreeMap::new();
        for id in objekte {
            let i = *idx
                .get(id.as_str())
                .ok_or_else(|| format!("{id} · Bauteil im Fachmodell fehlt."))?;
            let j = *plan
                .get(id.as_str())
                .ok_or_else(|| format!("{id} · PLAN-Bezug fehlt."))?;
            let t = &p.teile[j];
            let k = &s.teile[i];
            let alt = &original.teile[j];
            let grund = self
                .bindung
                .teile
                .get(id)
                .cloned()
                .unwrap_or_else(|| form(alt));
            if k.gesperrt
                || form(k) != grund
                || s.profile.contains_key(id)
                || s.profile.values().any(|x| x.ids.contains(id))
            {
                return Err(format!("{id} · Bauteil manuell geändert, gesperrt oder idealisiert. In der Einzelbearbeitung belassen oder die ursprünglichen Werte wiederherstellen."));
            }
            if neu
                .lasten
                .iter()
                .any(|v| v.quelle == *id || v.id == *id && (v.eigengewicht || v.manuelles_gewicht))
            {
                return Err(format!(
                    "{id} · Bestehende Lasten derselben Quelle zuerst auf Doppelansatz prüfen."
                ));
            }
            let mut k_neu = alt.clone();
            k_neu.bettung = k.bettung.clone();
            let Some(a) = self.ansaetze.get(id).filter(|a| a.art != Art::Einzel) else {
                neu.teile[i] = k_neu;
                continue;
            };
            a.pruefen(t).map_err(|e| format!("{id} · {e}"))?;
            let g = p
                .geschosse
                .get(t.geschoss)
                .ok_or_else(|| format!("{id} · Geschoss fehlt."))?;
            if s.hoehen
                .get(&s.teile[i].geschoss)
                .is_none_or(|z| (*z - g.ffb).abs() > 1e-7)
            {
                return Err(format!("{id} · Abweichende Höhenlage. Beim Arbeitsblatt die PLAN-Höhe verwenden oder die Geometrie einzeln bearbeiten."));
            }
            if a.art != Art::Schale && k.bettung.is_some() {
                return Err(format!(
                    "{id} · Flächenbettung nur für die tragende Schale beibehalten."
                ));
            }
            if a.art != Art::Ohne {
                use crate::norm::Art as Wirkung;
                for (fall, art) in [(&a.fall_g, Wirkung::G), (&a.fall_q, Wirkung::Q)] {
                    if art == Wirkung::Q && a.q == 0. {
                        continue;
                    }
                    if fallarten.insert(fall, art).is_some_and(|vor| vor != art)
                        || s.norm
                            .as_ref()
                            .and_then(|n| n.aktionen.get(fall))
                            .is_some_and(|v| v.art != art && v.art != Wirkung::Offen)
                    {
                        return Err(format!(
                            "{id} · Der Fall {fall} hat widersprüchliche Einwirkungsarten."
                        ));
                    }
                }
            }
            let mut berechnet = vec![];
            k_neu.rolle = Rolle::Nichttragend;
            k_neu.offen.clear();
            let mut info = String::new();
            let mut flaeche = 0.;
            let mut gewicht = 0.;
            match a.art {
                Art::Einzel => unreachable!(),
                Art::Stab => {
                    let mut b = vorschlag.teile[j].clone();
                    let [start, end] = b.punkte.ok_or_else(|| format!("{id} · Achse ergänzen."))?;
                    if b.flaeche
                        || !b.offen.is_empty()
                        || !b.ersatz.is_empty()
                        || t.fach.rolle == Rolle::Nichttragend
                    {
                        return Err(format!("{id} · Rollen, Lasten oder offene Vorgaben des Stabs einzeln klären. {}",b.offen));
                    }
                    let v = a.stab.as_ref().ok_or("Stabeingaben fehlen.")?;
                    b.rolle = Rolle::Tragend;
                    b.gelenke = Some(v.gelenke);
                    b.versatz = Some(v.versatz);
                    b.material = a.material.clone();
                    b.nu = Some(a.nu);
                    b.e_gpa = a.e_gpa;
                    b.wichte = Some(a.wichte);
                    b.h = v.hoehe_m;
                    let l = crate::fem::norm(crate::system::minus(end, start));
                    if l < 1e-6 {
                        return Err(format!("{id} · Stabachse zu kurz."));
                    }
                    gewicht = l * b.b * b.h * a.wichte;
                    info=format!("A {start:.4?} bis B {end:.4?} m · Rechteck {:.4} × {:.4} m · konstante Exzentrizität {:.4?} m · Endfreigaben {:?}.",b.b,b.h,v.versatz,v.gelenke);
                    berechnet.push(Last {
                        fall: a.fall_g.clone(),
                        id: id.clone(),
                        quelle: id.clone(),
                        eigengewicht: true,
                        ..Default::default()
                    });
                    k_neu = b;
                }
                Art::Ohne => {
                    if t.fach.rolle == Rolle::Tragend
                        || t.fach.bim.is_some()
                        || t.fach.linie.is_some()
                    {
                        return Err(format!(
                            "{id} · Tragwerksangabe aus PLAN nur einzeln umordnen."
                        ));
                    }
                }
                Art::Schale => {
                    let mut b = vorschlag.teile[j].clone();
                    if !b.flaeche
                        || t.fach.rolle == Rolle::Nichttragend
                        || b.versatz.is_some_and(|v| v != [0.; 3])
                        || !b.offen.trim().is_empty()
                        || !b.ersatz.is_empty()
                    {
                        return Err(format!("{id} · Wandprofil, Versatz, Ersatz, Öffnungen oder offene Angaben müssen einzeln geprüft werden. {}",b.offen));
                    }
                    b.rolle = Rolle::Tragend;
                    b.material = a.material.clone();
                    b.nu = Some(a.nu);
                    b.e_gpa = a.e_gpa;
                    b.wichte = Some(a.wichte);
                    b.gelenke = Some([false; 2]);
                    b.versatz = Some([0.; 3]);
                    b.bettung = k.bettung.clone();
                    flaeche = netto(&b).map_err(|e| format!("{id} · {e}"))?;
                    let wand = t.art == "Wand";
                    let bereich = if wand {
                        if t.hoehe <= 0.
                            || t.hoehe > g.licht + 1e-7
                            || t.fach.bereich.is_some()
                            || !t.fach.kontur.is_empty()
                            || t.laenge() < 1e-6
                        {
                            return Err(format!(
                                "{id} · Abweichende Wandgeometrie einzeln festlegen."
                            ));
                        }
                        let mut fl = t.laenge() * t.hoehe;
                        for o in p.teile.iter().filter(|v| v.bezug.as_ref() == Some(id)) {
                            let (x, y, _) = wandmass(t, o)?;
                            fl -= (y - x) * o.hoehe;
                        }
                        if fl <= 0. {
                            return Err(format!("{id} · Wand ohne Nettofläche."));
                        }
                        gewicht = fl * t.dicke * a.wichte;
                        if a.g != 0. || a.q != 0. {
                            return Err(format!("{id} · Zusätzliche Wandlasten mit eigener Wirkungsrichtung eingeben."));
                        }
                        info=format!("Anschnitt der Platte bis zur Mittelfläche. Eigengewicht von {:.4} bis {:.4} m auf {:.4} m².",g.ffb,g.ffb+t.hoehe,fl);
                        Some([g.ffb, g.ffb + t.hoehe])
                    } else {
                        if crate::polygon::ringe(&b)?
                            .iter()
                            .flatten()
                            .any(|x| (x[2] - b.eckpunkte()[0][2]).abs() > 1e-7)
                        {
                            return Err(format!("{id} · Geneigte Platte einzeln zuordnen."));
                        }
                        gewicht = flaeche * t.dicke * a.wichte;
                        info =
                            format!("{flaeche:.4} m² netto. Flächenlasten in vertikaler Richtung.");
                        None
                    };
                    berechnet.push(Last {
                        fall: a.fall_g.clone(),
                        id: id.clone(),
                        quelle: id.clone(),
                        eigengewicht: true,
                        gewichtshoehe: bereich,
                        ..Default::default()
                    });
                    for (f, q) in [(&a.fall_g, a.g), (&a.fall_q, a.q)] {
                        if q > 0. {
                            berechnet.push(last(id, t, f, q, None))
                        }
                    }
                    k_neu = b;
                }
                Art::Fest => {
                    if t.hoehe > g.licht + 1e-7 || t.fach.rolle == Rolle::Tragend {
                        return Err(format!("{id} · Wandhöhe oder PLAN-Tragwirkung widerspricht der Zuordnung als feste Trennwand."));
                    }
                    berechnet =
                        fest(p, t, a, &g.platte, g.mitte).map_err(|e| format!("{id} · {e}"))?;
                    info = format!(
                        "Feste Trennwand · {:.3} kN/m³ · Linienlast abzüglich Öffnungen auf {}.",
                        a.wichte, g.platte
                    );
                }
                Art::Treppe => {
                    let ziel = t.bezug.as_deref().ok_or("Obere Platte der Treppe fehlt.")?;
                    if p.geschosse
                        .get(t.geschoss + 1)
                        .is_none_or(|g| g.platte != ziel)
                    {
                        return Err(format!(
                            "{id} · Treppe und obere Rohplatte passen nicht zusammen."
                        ));
                    }
                    berechnet = treppe(t, a, &g.platte, ziel, g.mitte, g.oben)?;
                    info=format!("Einfeldlauf, horizontal projiziert {:.3} m². Je die Hälfte auf {} und {ziel}. Kein Steifigkeitsbeitrag.",t.laenge()*t.dicke,g.platte);
                }
                Art::Aufbau => {
                    if t.bezug.as_deref() != Some(&g.platte) {
                        return Err(format!("{id} · Empfänger des Bodenaufbaus abgleichen."));
                    }
                    flaeche = netto(&vorschlag.teile[plan[g.platte.as_str()]])?;
                    berechnet.push(last(&g.platte, t, &a.fall_g, a.g, None));
                    info = format!("Flächenlast auf {} · {flaeche:.4} m² netto.", g.platte);
                }
                Art::Fuellung => {
                    let host = t.bezug.as_deref().ok_or("Träger der Öffnung fehlt.")?;
                    let wand = plan
                        .get(host)
                        .map(|&j| &p.teile[j])
                        .ok_or("Bezugswand fehlt.")?;
                    let (_, _, h) = wandmass(wand, t)?;
                    let (ziel, z) = match self.ansaetze.get(host).map(|b| b.art) {
                        Some(Art::Fest) => (&g.platte[..], g.mitte),
                        Some(Art::Schale) => (host, g.ffb + h),
                        _ => {
                            return Err(format!(
                                "{id} · Zuerst Bezugswand {host} auf dem Arbeitsblatt zuordnen."
                            ))
                        }
                    };
                    berechnet.push(last(
                        ziel,
                        t,
                        &a.fall_g,
                        a.g * t.hoehe,
                        Some(Linie {
                            a: punkt(t.a, z),
                            b: punkt(t.b, z),
                            faktor_b: 1.,
                        }),
                    ));
                    info = format!("Vertikale Ersatzlast auf {ziel} bei z = {z:.4} m.");
                }
            }
            k_neu.grund = format!("PLAN · {} · {}. {info} {}", t.art, a.art.name(), a.beleg);
            bindung.teile.insert(id.clone(), form(&k_neu));
            neu.teile[i] = k_neu;
            for l in berechnet {
                let q = if l.eigengewicht {
                    gewicht
                } else {
                    -l.v[2] * l.linie.as_ref().map(Linie::betrag).unwrap_or(flaeche)
                };
                if !q.is_finite() || q <= 0. {
                    return Err(format!("{id} · Errechnete Last unzulässig."));
                }
                *summe.entry((l.fall.clone(), t.art.clone())).or_default() += q;
                *bindung.lasten.entry(hash(&l)).or_default() += 1;
                lasten.push(l);
            }
        }
        for l in &lasten {
            if idx.get(l.id.as_str()).is_none_or(|&i| {
                neu.teile[i].rolle != Rolle::Tragend || !neu.teile[i].flaeche && !l.eigengewicht
            }) {
                return Err(format!(
                    "{} · Die vorgesehene Lastfläche {} ist nicht tragend.",
                    l.quelle, l.id
                ));
            }
        }
        let lastzahl = lasten.len();
        if neu.lasten.len() + lastzahl > 4096 {
            return Err("Mehr als 4096 Lasten. Lastansätze zusammenfassen.".into());
        }
        neu.lasten.extend(lasten);
        let frei = neu
            .teile
            .iter()
            .filter(|t| t.rolle == Rolle::Offen || !t.offen.is_empty())
            .count();
        neu.bestaetigt.clear();
        Ok(Vorschau {
            system: neu,
            bindung,
            lastzahl,
            summe,
            frei,
        })
    }
}
