//! Lesende Anzeige von Bewehrungsplänen. Es werden ausschließlich Stabgeometrie
//! und Herkunft gespeichert, keine Lasten, Freigaben oder Bemessungseingaben.
use super::{
    stahl::{dot, Art, Korb, Rahmen},
    *,
};
use crate::{
    entwurf::Stand,
    polygon::ringe,
    system::{hash, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Read, path::Path, sync::Arc};
const FLAECHE: &str = "kionov.surface-reinforcement/1";
const STUETZE: &str = "kionov.rebar-column-cages/1";
const LIMIT: u64 = 64 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Planbild(Arc<Gesichert>);
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gesichert {
    daten: Bild,
    pruefwert: String,
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bild {
    pub titel: String,
    pub digest: String,
    pub modell: String,
    pub snapshot: String,
    pub lauf: String,
    pub eingabe: String,
    pub koerbe: Vec<Korb>,
    pub hinweise: Vec<String>,
}
impl Serialize for Planbild {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // Kompakt halten, auch wenn der restliche Fachentwurf eingerückt ist.
        s.serialize_str(&serde_json::to_string(self.0.as_ref()).map_err(serde::ser::Error::custom)?)
    }
}
impl<'de> Deserialize<'de> for Planbild {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d)?;
        let z: Gesichert = serde_json::from_str(&raw).map_err(serde::de::Error::custom)?;
        if hash(&z.daten) != z.pruefwert
            || z.daten.koerbe.is_empty()
            || z.daten.koerbe.iter().any(|k| {
                k.staebe.is_empty()
                    || k.staebe.iter().any(|s| {
                        !(1. ..=100.).contains(&s.d)
                            || !(2..=4096).contains(&s.punkte.len())
                            || s.punkte
                                .iter()
                                .flatten()
                                .any(|x| !x.is_finite() || x.abs() > 1e9)
                            || s.punkte.windows(2).any(|p| norm(minus(p[0], p[1])) < 1e-8)
                    })
            })
        {
            return Err(serde::de::Error::custom(
                "Ungültiges Vergleichsansichtsbild",
            ));
        }
        Ok(Self(Arc::new(z)))
    }
}
pub(super) fn eingabestand(s: &Stand) -> String {
    hash(&(&s.stuetzen, &s.ruecklaeufe, &s.betontraeger, &s.betonwand))
}
fn snapshot(p: &Plan, m: &str) -> String {
    let b = &p.bezug;
    crate::planauftrag::snapshot(&b.projekt_id, m, &b.revision, &b.digest)
}
impl Planbild {
    pub(super) fn kennung(&self) -> &str {
        &self.0.pruefwert
    }
    pub(super) fn daten(&self) -> &Bild {
        &self.0.daten
    }
    pub(super) fn aktuell(&self, p: &Plan, s: &Stand, key: &str, basis: &str) -> bool {
        let d = self.daten();
        s.system.bestaetigt == key
            && d.lauf == key
            && !key.is_empty()
            && d.eingabe == basis
            && s.system.modell(p, s.auftrag.as_ref()).ok().flatten() == Some(d.modell.as_str())
            && d.snapshot == snapshot(p, &d.modell)
    }
    pub(super) fn titel(&self) -> String {
        let d = self.daten();
        let n = d.koerbe.iter().map(|k| k.staebe.len()).sum::<usize>();
        format!("{} · {} Bauteile · {n} Stäbe", d.titel, d.koerbe.len())
    }
    pub(super) fn lesen(path: &Path, p: &Plan, s: &Stand) -> R<Self> {
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            return Err("Bewehrungsplan im JSON-Format wählen".into());
        }
        let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let meta = f.metadata().map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > LIMIT {
            return Err("Reguläre Plandatei bis 64 MiB wählen".into());
        }
        let mut bytes = Vec::new();
        f.take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err("Bewehrungsplan über 64 MiB".into());
        }
        Self::aus_bytes(&bytes, p, s)
    }
    pub(super) fn aus_bytes(bytes: &[u8], p: &Plan, s: &Stand) -> R<Self> {
        if p.lokal() || p.bezug.beispiel || p.pfad.is_none() {
            return Err(
                "Zum Abgleich eine gemeinsame PLAN-Datei mit passendem STRUCT-Entwurf öffnen."
                    .into(),
            );
        }
        p.aktuell()?;
        let run = s.system.stand(p);
        if run != s.system.bestaetigt {
            return Err("Zuerst den unveränderten Gesamtmodellstand bestätigen.".into());
        }
        let modell = s
            .system
            .modell(p, s.auftrag.as_ref())?
            .ok_or("Gemeinsame PLAN-Modellkennung fehlt")?;
        let h: Kopf = serde_json::from_slice(bytes)
            .map_err(|_| "Flächenplan oder Stützenplan als JSON wählen.")?;
        if h.source != json!(&p.bezug) || h.approved {
            return Err("Quelle des Vergleichsplans stimmt nicht mit Projekt, Revision und Prüfwert überein oder ist kein Entwurf.".into());
        }
        let mut d = Bild {
            titel: String::new(),
            digest: format!("sha256:{:x}", Sha256::digest(bytes)),
            modell: modell.into(),
            snapshot: snapshot(p, modell),
            lauf: run,
            eingabe: eingabestand(s),
            koerbe: vec![],
            hinweise: vec![],
        };
        match h.schema.as_str() {
            FLAECHE => d.flaechen(bytes, s)?,
            STUETZE => d.stuetzen(bytes, p, s)?,
            _ => {
                return Err(
                    "Nur Flächenplan oder Stützenplan im Bereich Bewehrung unterstützt".into(),
                )
            }
        }
        let mut ids = BTreeSet::new();
        let mut segmente = 0;
        for k in &d.koerbe {
            if k.staebe.is_empty() || !ids.insert(&k.id) {
                return Err(format!("{} · Stäbe fehlen oder ID ist doppelt", k.id));
            }
            segmente += k.staebe.iter().map(|v| v.punkte.len() - 1).sum::<usize>();
        }
        if segmente > 250000 || ids.is_empty() {
            return Err(
                "Der Plan enthält keine oder zu viele Stabsegmente für die Anzeige.".into(),
            );
        }
        p.aktuell()?;
        Ok(Self(Arc::new(Gesichert {
            pruefwert: hash(&d),
            daten: d,
        })))
    }
}
#[derive(Deserialize)]
struct Kopf {
    schema: String,
    source: Value,
    #[serde(rename = "designApproved")]
    approved: bool,
}
fn lesen<T: serde::de::DeserializeOwned>(v: &Value) -> R<T> {
    T::deserialize(v).map_err(|_| "Bewehrungseingaben, Maße oder Ausgabedaten fehlen.".into())
}
fn nahe(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-5
}
fn eindeutig<'a>(s: &'a Stand, id: &str) -> R<&'a Körper> {
    let mut t = s.system.teile.iter().filter(|t| t.id == id);
    let q = t
        .next()
        .ok_or_else(|| format!("{id} · Bauteil fehlt im Rechenmodell"))?;
    if q.rolle != Rolle::Tragend
        || t.next().is_some()
        || q.bogen.is_some()
        || q.stahlprofil.is_some()
        || q.kaltprofil.is_some()
    {
        return Err(format!("{id} · Kein eindeutiger tragender Betonkörper"));
    }
    Ok(q)
}
#[derive(Deserialize)]
struct Flaechenplan {
    units: Value,
    layers: [String; 4],
    members: Vec<Flaeche>,
}
#[derive(Deserialize)]
struct Flaeche {
    input: Feld,
    result: Ergebnis,
    totals: Summen,
}
#[derive(Deserialize)]
struct Summen {
    bars: usize,
}
#[derive(Deserialize)]
struct Feld {
    id: String,
    achsen: [Punkt; 3],
    nullpunkt_m: Punkt,
    dicke_mm: f64,
    ringe_mm: Vec<Vec<[f64; 2]>>,
    winkel_grad: f64,
    herkunft: Herkunft,
    bestaetigt: String,
    land: String,
    region: String,
}
#[derive(Deserialize)]
struct Herkunft {
    id: String,
    quelle: String,
    stoff: String,
    land: String,
    region: String,
    probe: bool,
    modell: String,
    snapshot: String,
    lauf: String,
}
#[derive(Deserialize)]
struct Ergebnis {
    stand: String,
    offen: Vec<String>,
    plan: Planstaebe,
    randstahl: Option<Randstahl>,
}
#[derive(Deserialize)]
struct Planstaebe {
    staebe: Vec<Gerade>,
}
#[derive(Deserialize)]
struct Gerade {
    lage: usize,
    pos: usize,
    d: f64,
    a: [f64; 2],
    b: [f64; 2],
    start_m: Punkt,
    ende_m: Punkt,
}
#[derive(Deserialize)]
struct Randstahl {
    fehler: Vec<String>,
    staebe: Vec<Gebogen>,
}
#[derive(Deserialize)]
struct Gebogen {
    bezug: String,
    pos: usize,
    d: f64,
    lokal_mm: Vec<Punkt>,
    punkte_m: Vec<Punkt>,
}
impl Feld {
    fn global(&self, [x, y, z]: Punkt) -> Punkt {
        self.achsen
            .iter()
            .zip([x, y, z])
            .fold(self.nullpunkt_m, |p, (dir, q)| {
                plus(p, mal(*dir, q * 0.001))
            })
    }
    fn drehen(&self, p: [f64; 2], inv: bool) -> [f64; 2] {
        let (s, c) = (self.winkel_grad.to_radians() * if inv { -1. } else { 1. }).sin_cos();
        [c * p[0] - s * p[1], s * p[0] + c * p[1]]
    }
    fn kontrollieren(&self, d: &Bild, s: &Stand) -> R<()> {
        let t = eindeutig(s, &self.id)?;
        let h = &self.herkunft;
        let parent = s
            .system
            .profile
            .iter()
            .find(|(_, a)| a.ids.contains(&t.id))
            .map(|(id, _)| id)
            .unwrap_or(&t.id);
        let normfall = s
            .system
            .norm
            .as_ref()
            .ok_or("Länderbezug im Tragwerk fehlt")?;
        if !t.flaeche
            || s.system.schichtplatten.contains_key(&t.id)
            || h.id != t.id
            || &h.quelle != parent
            || h.stoff != t.material
            || h.modell != d.modell
            || h.lauf != d.lauf
            || h.snapshot != d.snapshot
            || !nahe(self.dicke_mm, t.b * 1000.)
            || h.land != self.land
            || h.region != self.region
            || h.land != normfall.country
            || h.region != normfall.region
            || normfall.probe != h.probe
            || self.winkel_grad.abs() > 360.
        {
            return Err(format!(
                "{} · Bauteil, Land, Modell, Lauf, Querschnitt oder Quelle abweichend",
                t.id
            ));
        }
        let r = ringe(t)?;
        let g = super::darstellungsrand(&r)?;
        let [u, v, n] = self.achsen;
        if !nahe(norm(u), 1.)
            || !nahe(norm(v), 1.)
            || !nahe(norm(n), 1.)
            || dot(u, v).abs() > 1e-7
            || norm(minus(kreuz(u, v), n)) > 1e-7
            || (dot(n, g.achsen[2]).abs() - 1.).abs() > 1e-7
            || r.len() != self.ringe_mm.len()
            || r.iter().zip(&self.ringe_mm).any(|(a, b)| {
                a.len() != b.len()
                    || a.iter()
                        .zip(b)
                        .any(|(&q, &[x, y])| norm(minus(q, self.global([x, y, 0.]))) > 1e-6)
            })
        {
            return Err(format!(
                "{} · Außenrand, Öffnungen oder Orientierung stimmen nicht mit der Schale überein",
                t.id
            ));
        }
        Ok(())
    }
    fn lokal(&self, [x, y, z]: Punkt) -> Punkt {
        let [u, v] = self.drehen([x, y], false);
        self.global([u, v, z])
    }
    fn flachstahl(&self, k: &mut Korb, plan: Planstaebe) -> R<()> {
        let ringe = self
            .ringe_mm
            .iter()
            .map(|r| r.iter().map(|&q| self.drehen(q, true)).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let vertikal = ringe
            .iter()
            .map(|r| r.iter().map(|&[x, y]| [y, x]).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        if ringe
            .iter()
            .map(Vec::len)
            .sum::<usize>()
            .saturating_mul(plan.staebe.len())
            > 16_000_000
        {
            return Err("Zu viele Konturprüfungen für den Ansichtsplan".into());
        }
        for g in plan.staebe {
            let art = *[Art::MinusX, Art::MinusY, Art::PlusX, Art::PlusY]
                .get(g.lage)
                .ok_or("Unbekannte Bewehrungslage")?;
            let j = g.lage % 2;
            let z = dot(minus(g.start_m, self.nullpunkt_m), self.achsen[2]) * 1000.;
            let achse = |[x, y]: [f64; 2]| self.lokal([x, y, z]);
            let (a, b) = (g.a[j].min(g.b[j]), g.a[j].max(g.b[j]));
            if !nahe(g.a[1 - j], g.b[1 - j])
                || z.abs() + 0.5 * g.d > self.dicke_mm / 2. + 1e-6
                || (z < 0.) != (g.lage < 2)
                || norm(minus(achse(g.a), g.start_m)) > 1e-6
                || norm(minus(achse(g.b), g.ende_m)) > 1e-6
                || !wand::innen(
                    if j == 0 { &ringe } else { &vertikal },
                    g.a[1 - j],
                    g.d / 2.,
                )
                .iter()
                .any(|&[l, r]| a >= l - 1e-4 && b <= r + 1e-4)
            {
                return Err(format!(
                    "{} · Lage, Öffnung oder Stabenden von Pos. {} prüfen",
                    self.id, g.pos
                ));
            }
            k.stab(
                art,
                format!(
                    "Pos. {} · {}",
                    g.pos,
                    ["−n x", "−n y", "+n x", "+n y"][g.lage]
                ),
                g.d,
                vec![g.start_m, g.ende_m],
            )?;
        }
        Ok(())
    }
}
impl Bild {
    fn flaechen(&mut self, bytes: &[u8], s: &Stand) -> R<()> {
        let doc: Flaechenplan =
            serde_json::from_slice(bytes).map_err(|e| format!("Flächenplan · {e}"))?;
        if doc.units["start_m"] != "XYZ m"
            || doc.units["ende_m"] != "XYZ m"
            || doc.units["d"] != "mm"
            || doc.units["a"] != "local mm"
            || doc.units["b"] != "local mm"
            || doc.layers != ["-Z x", "-Z y", "+Z x", "+Z y"]
            || doc.members.len() > 2048
        {
            return Err("Einheiten, Lagen oder Bauteilzahl des Flächenplans prüfen".into());
        }
        self.titel = "Flächenplan".into();
        self.hinweise
            .push("Geometrieabgleich ohne Rückgabeprüfwert. Keine Bemessungsübernahme.".into());
        for Flaeche {
            input: f,
            result: r,
            totals,
        } in doc.members
        {
            f.kontrollieren(self, s)?;
            if f.bestaetigt.is_empty() || f.bestaetigt != r.stand {
                return Err(format!(
                    "{} · Bestätigung der Bewehrung oder Ausgabestand fehlt",
                    f.id
                ));
            }
            let mut k = Korb {
                id: f.id.clone(),
                quelle: format!(
                    "Flächenplan · {} · {} Hinweise",
                    if f.herkunft.probe {
                        "Testdaten"
                    } else {
                        "Entwurf"
                    },
                    r.offen.len()
                ),
                staebe: vec![],
            };
            self.hinweise
                .extend(r.offen.into_iter().map(|h| format!("{} · {h}", f.id)));
            f.flachstahl(&mut k, r.plan)?;
            if let Some(rand) = r.randstahl {
                if !rand.fehler.is_empty() {
                    return Err(format!("{} · Randplan enthält Fehler", f.id));
                }
                for b in rand.staebe {
                    if b.lokal_mm.len() != b.punkte_m.len()
                        || b.lokal_mm.iter().zip(&b.punkte_m).any(|(&q, &p)| {
                            norm(minus(f.lokal(q), p)) > 1e-6
                                || q[2].abs() + b.d / 2. > f.dicke_mm / 2. + 1e-5
                        })
                    {
                        return Err(format!(
                            "{} · Randstab {} weicht von der lokalen Lage ab",
                            f.id, b.pos
                        ));
                    }
                    k.stab(
                        Art::Rand,
                        format!("Pos. {} · {}", b.pos, b.bezug),
                        b.d,
                        b.punkte_m,
                    )?;
                }
            }
            if k.staebe.len() != totals.bars {
                return Err(format!("{} · Der Export enthält weitere Stabtypen. Die Stabzahl ist nicht vollständig zuordenbar.",f.id));
            }
            self.koerbe.push(k);
        }
        Ok(())
    }
}
#[derive(Deserialize)]
struct Position {
    nr: String,
    form: String,
    d: f64,
    stab: Vec<[f64; 2]>,
    plan: Vec<[f64; 2]>,
    x: Vec<f64>,
    von: f64,
    bis: f64,
}
impl Bild {
    fn stuetzen(&mut self, bytes: &[u8], p: &Plan, s: &Stand) -> R<()> {
        let mut v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let pruefwert = v.as_object_mut().and_then(|v| v.remove("returnHash"));
        if let Some(q) = pruefwert {
            if q != hash(&v) {
                return Err("Prüfwert des Stützenplans weicht ab".into());
            }
        } else {
            self.hinweise.push("Älterer Stützenplan ohne Rückgabeprüfwert. Nur als geometrische Vergleichsansicht verwenden.".into());
        }
        let input = &v["input"];
        if v["units"] != "x ab Fuß, y/z ab Ecke in mm, kN, kNm, MPa, kg"
            || input["plan"] != v["source"]
            || input["modell"] != self.modell
        {
            return Err("Stützenplan · Modell, PLAN-Quelle oder Einheiten abweichend".into());
        }
        let liste = input["liste"].as_array().ok_or("Stützenliste fehlt")?;
        let results = v["results"].as_array().ok_or("Stützenausgabe fehlt")?;
        if liste.len() != results.len() || liste.len() > 128 {
            return Err("Unvollständige Stützenliste".into());
        }
        self.titel = "Stützenplan".into();
        for (eingabe, ergebnis) in liste.iter().zip(results) {
            let daten = &eingabe["daten"];
            let id = daten["id"].as_str().ok_or("Stützenkennung fehlt")?;
            let t = eindeutig(s, id)?;
            let r = Rahmen::neu(t)?;
            let q = &eingabe["referenz"];
            let achse: [Punkt; 2] = lesen(&q["achse"])?;
            let versatz: Punkt = lesen(&q["versatz"])?;
            let basis: [Punkt; 3] = lesen(&q["basis"])?;
            let [b, h] = [t.b * 1000., t.h * 1000.];
            let gleich = |key: &str, soll: f64| daten[key].as_f64().is_some_and(|x| nahe(x, soll));
            if p.index(id).is_none()
                || t.beton_gurt.is_some()
                || q["daten"]["id"] != id
                || q["run"] != self.lauf
                || q["modell"] != self.modell
                || q["snapshot"] != self.snapshot
                || !gleich("b", b)
                || !gleich("h", h)
                || !gleich("l", r.laenge)
                || r.basis[0][2] < 1. - 1e-8
                || achse
                    .into_iter()
                    .zip(t.punkte.unwrap())
                    .any(|(a, b)| norm(minus(a, mal(b, 1000.))) > 1e-5)
                || norm(minus(versatz, mal(t.versatz.unwrap_or_default(), 1000.))) > 1e-5
                || basis
                    .into_iter()
                    .zip(r.basis)
                    .any(|(a, b)| norm(minus(a, b)) > 1e-8)
            {
                return Err(format!(
                    "{id} · Modell, Lauf, Querschnitt, Versatz oder Orientierung abweichend"
                ));
            }
            if !q["anker"].is_null() {
                let mut quelle = json!({"members":[{"memberId":id}]});
                crate::planpunkt::ergaenzen(&mut quelle, p, std::slice::from_ref(t), &self.lauf)?;
                if q["anker"] != quelle["members"][0]["planAnchor"] {
                    return Err(format!("{id} · PLAN-Anker abweichend"));
                }
            }
            if !ergebnis["fehler"].as_array().is_some_and(Vec::is_empty)
                || ergebnis["stand"] != eingabe["stand"]
                || !eingabe["stand"]
                    .as_str()
                    .is_some_and(|v| v.starts_with("sha256:"))
                || !eingabe["pruefung"]
                    .as_str()
                    .is_some_and(|v| !v.trim().is_empty())
            {
                return Err(format!(
                    "{id} · Bewehrungseingabe und Ergebnis nicht aktuell oder fehlerhaft"
                ));
            }
            let offen: Vec<String> = lesen(&ergebnis["offen"])?;
            let mut k = Korb {
                id: id.into(),
                quelle: format!("Stützenplan · Vergleich · {} Hinweise", offen.len()),
                staebe: vec![],
            };
            self.hinweise
                .extend(offen.into_iter().map(|h| format!("{id} · {h}")));
            let positionen: Vec<Position> = lesen(&ergebnis["pos"])?;
            let mut menge = 0;
            let mut nummern = BTreeSet::new();
            for a in positionen {
                if !nummern.insert(a.nr.clone())
                    || a.nr.trim().is_empty()
                    || !(1. ..=100.).contains(&a.d)
                {
                    return Err(format!("{id} · Positionen und Durchmesser prüfen"));
                }
                let pos = format!("{} · {}", a.nr, a.form);
                let punkt = |x, [y, z]: [f64; 2]| -> R<Punkt> {
                    let gr = a.d / 2. - 1e-5;
                    if y < gr || y > b - gr || z < gr || z > h - gr {
                        return Err(format!("{id} · {pos} außerhalb des Stützenquerschnitts"));
                    }
                    Ok(r.punkt(x, y - b / 2., z - h / 2.))
                };
                if !a.stab.is_empty()
                    && a.plan.is_empty()
                    && a.x.is_empty()
                    && a.von < a.bis
                    && a.bis > 0.
                    && a.von < r.laenge
                    && a.von >= -1e5
                    && a.bis <= r.laenge + 1e5
                {
                    for q in a.stab {
                        k.stab(
                            Art::Laengs,
                            pos.clone(),
                            a.d,
                            vec![punkt(a.von, q)?, punkt(a.bis, q)?],
                        )?;
                    }
                } else if a.stab.is_empty() && a.plan.len() > 1 && !a.x.is_empty() {
                    menge += a.plan.len().saturating_mul(a.x.len());
                    if menge > 250000 {
                        return Err("Zu viele Bügelpunkte".into());
                    }
                    for x in a.x {
                        if !(0. ..=r.laenge).contains(&x) {
                            return Err(format!("{id} · Bügel außerhalb der Stützenlänge"));
                        }
                        let mut v = a.plan.iter().map(|&q| punkt(x, q)).collect::<R<Vec<_>>>()?;
                        v.dedup_by(|a, b| norm(minus(*a, *b)) < 1e-8);
                        k.stab(
                            Art::Buegel,
                            format!("{pos} · x = {:.3} m", x / 1000.),
                            a.d,
                            v,
                        )?;
                    }
                } else {
                    return Err(format!(
                        "{id} · Position {pos} nicht eindeutig in 3D darstellbar"
                    ));
                }
            }
            self.koerbe.push(k);
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Anzeige {
    pub probe: Option<Planbild>,
    pub basis: String,
    pub nur_struct: bool,
    pub aus: [bool; 5],
    pub ohne_rand: bool,
    pub achsen: bool,
    auftrag: Option<Aktion>,
    pfad: String,
    meldung: String,
}
enum Aktion {
    Merken,
    Entfernen(usize),
}
impl Anzeige {
    pub fn code(&self, s: &Stand) -> String {
        let dateien = s
            .ansichtsplaene
            .iter()
            .chain(self.probe.iter())
            .map(|b| &b.0.pruefwert)
            .collect::<Vec<_>>();
        format!(
            "{dateien:?}|{}|{}|{:?}|{}|{}|{}|{:?}",
            self.basis,
            self.nur_struct,
            self.aus,
            self.ohne_rand,
            self.achsen,
            s.system.bestaetigt,
            s.auftrag.as_ref().map(|a| &a["modelId"])
        )
    }
    fn oeffnen(&mut self, path: &Path, p: &Plan, s: &Stand) -> R<()> {
        let bild = Planbild::lesen(path, p, s)?;
        self.probe = Some(bild);
        self.nur_struct = false;
        self.aus = [false; 5];
        self.meldung.clear();
        Ok(())
    }
    pub fn menue(&mut self, ui: &mut Ui, d: &Daten, key: &str) {
        let Some(s) = d.stand else { return };
        self.basis = eingabestand(s);
        ui.menu_button("Lagen", |ui| {
            ui.label("Einblenden");
            for (i, &titel) in stahl::LAGEN.iter().enumerate() {
                let mut an = !self.aus[i];
                if ui.checkbox(&mut an, titel).changed() {
                    self.aus[i] = !an
                }
            }
            ui.separator();
            ui.checkbox(&mut self.achsen, "Nur Stabachsen");
            ui.checkbox(&mut self.ohne_rand, "Betonränder ausblenden");
            if ui.button("Alle Lagen").clicked() {
                self.aus = [false; 5];
                self.achsen = false
            }
            ui.weak("Schematische Lagen sind keine Verlegepläne.");
        });
        ui.menu_button(if self.probe.is_some(){"Planvorschau"}else{"Planvergleich"},|ui|{
            ui.set_max_width(360.);
            ui.strong("Bewehrung aus einer Vergleichsdatei");
            ui.label("Flächen- oder Stützenplan zur Ansicht laden. Der Vergleich ändert weder Stabanzahl im Nachweis noch Rechenwerte.");
            if d.p.lokal(){
                ui.weak("Eine gemeinsame PLAN-Datei mit passendem Entwurf ist erforderlich.");
            }else{
                ui.add(TextEdit::singleline(&mut self.pfad).desired_width(325.).hint_text("Pfad zum Bewehrungsplan (.json)"));
                ui.horizontal_wrapped(|ui|{
                    let mut laden=ui.button("Vorschau laden").clicked();
                    #[cfg(windows)]
                    if ui.button("Datei wählen …").clicked(){
                        if let Some(path)=rfd::FileDialog::new().add_filter("Bewehrungsplan",&["json"]).pick_file(){
                            self.pfad=path.to_string_lossy().to_string();
                            laden=true;
                        }
                    }
                    if laden{
                        let path=std::path::PathBuf::from(self.pfad.trim().trim_matches('"'));
                        if let Err(e)=self.oeffnen(&path,d.p,s){
                            self.meldung=e;self.probe=None
                        }
                    }
                });
            }
            if !self.meldung.is_empty(){ui.colored_label(Color32::from_rgb(168,59,48),&self.meldung);}
            if self.probe.is_some()||!s.ansichtsplaene.is_empty(){
                ui.checkbox(&mut self.nur_struct,"Nur STRUCT-Eingaben anzeigen");
            }
            ScrollArea::vertical().id_salt("rebar-plaene").max_height(280.).show(ui,|ui|{
                for (i,b) in s.ansichtsplaene.iter().enumerate(){
                    ui.separator();
                    Self::info(ui,b,b.aktuell(d.p,s,key,&self.basis));
                    if ui.button("Ansichtsplan entfernen").clicked(){self.auftrag=Some(Aktion::Entfernen(i))}
                }
                if let Some(b)=&self.probe{
                    ui.separator();
                    let aktuell=b.aktuell(d.p,s,key,&self.basis);
                    ui.strong("Vorschau · nicht gespeichert");
                    Self::info(ui,b,aktuell);
                    if ui.add_enabled(aktuell&&!self.nur_struct,Button::new("Ansicht im Entwurf merken")).clicked(){self.auftrag=Some(Aktion::Merken)}
                    if ui.button("Vorschau schließen").clicked(){self.probe=None;self.meldung.clear()}
                }
            });
        });
    }
    fn info(ui: &mut Ui, b: &Planbild, aktuell: bool) {
        ui.label(b.titel());
        if !aktuell {
            ui.colored_label(
                Color32::from_rgb(176, 65, 41),
                "Stand abweichend · ausgeblendet",
            );
        }
        let d = b.daten();
        ui.collapsing(
            format!("{} · Herkunft und {} Hinweise", d.modell, d.hinweise.len()),
            |ui| {
                ui.label(format!(
                    "Datei {}\nLauf {}\nSnapshot {}",
                    d.digest, d.lauf, d.snapshot
                ));
                for h in &d.hinweise {
                    ui.label(h);
                }
            },
        );
    }
}
impl Raum {
    pub fn rebar(&mut self, path: &Path, p: &Plan, s: &Stand) -> R<()> {
        self.korb.oeffnen(path, p, s)
    }
    pub(crate) fn plan_geaendert(&self) -> bool {
        self.korb.auftrag.is_some()
    }
    pub fn planaktion(&mut self, p: &Plan, s: &mut Stand) -> Option<R<&'static str>> {
        let a = self.korb.auftrag.take()?;
        Some((|| match a {
            Aktion::Entfernen(i) => {
                if i >= s.ansichtsplaene.len() {
                    return Err("Ansicht nicht mehr vorhanden".into());
                }
                s.ansichtsplaene.remove(i);
                Ok("Vergleichsansicht entfernt")
            }
            Aktion::Merken => {
                let bild = self.korb.probe.as_ref().ok_or("Vorschau fehlt")?;
                p.aktuell()?;
                if !bild.aktuell(p, s, &s.system.stand(p), &eingabestand(s)) {
                    return Err("Fachstand hat sich geändert. Bewehrungsplan neu laden.".into());
                }
                let ids = bild
                    .daten()
                    .koerbe
                    .iter()
                    .map(|k| &k.id)
                    .collect::<BTreeSet<_>>();
                if s.ansichtsplaene
                    .iter()
                    .any(|a| a.daten().koerbe.iter().any(|k| ids.contains(&k.id)))
                {
                    return Err("Diese Bauteile haben bereits einen Ansichtsplan. Vor dem Austausch den bisherigen Plan entfernen.".into());
                }
                let mut neu = s.clone();
                neu.ansichtsplaene.push(bild.clone());
                crate::entwurf::speicherbar(p, &neu)?;
                *s = neu;
                self.korb.probe = None;
                Ok("Vergleichsansicht im Entwurf vorgemerkt")
            }
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ansichtsplan_und_revisionsschutz() {
        // Optionale, rein lokale gemeinsame synthetische PLAN-Testprojekte.
        let Some(ordner) = std::env::var_os("STRUCT_3D_ABGLEICH") else {
            return;
        };
        let basis = Path::new(&ordner);
        for (pfad, datei, entwurf, plan, anz) in [
            (
                "Wand/DE",
                "Wand.kplan",
                "Tragwerk.json",
                "REBAR/Flaechenplan.json",
                144,
            ),
            (
                "Stuetze/DE",
                "Stuetze.kplan",
                "Abgleich/Tragwerk.json",
                "Abgleich/REBAR/Stuetzenplan.json",
                0,
            ),
            (
                "Gebaeude/R075/DE",
                "Haus.kplan",
                "Tragwerk.json",
                "REBAR/Flaechenplan.json",
                6446,
            ),
        ] {
            let root = basis.join(pfad);
            let p = Plan::oeffnen(
                &root.join(datei),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
            let mut s = crate::entwurf::lesen(&root.join(entwurf), &p).unwrap();
            let stand = s.system.stand(&p);
            let mut k = Raum::default();
            k.modus = Modus::Bewehrung;
            k.stand = stand.clone();
            k.rebar(&root.join(plan), &p, &s)
                .unwrap_or_else(|e| panic!("{pfad} · {e}"));
            k.korb.auftrag = Some(Aktion::Merken);
            k.planaktion(&p, &mut s).unwrap().unwrap();
            assert_eq!(s.system.stand(&p), stand);
            let mut s2: Stand = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
            assert_eq!(s, s2);
            k.korb.basis = eingabestand(&s);
            let d = Daten {
                gesamt: None,
                formen: vec![],
                stand: Some(&s),
                p: &p,
                system: &s.system,
                netz: None,
                lauf: None,
                probe: None,
                fall: 0,
                vorschau: false,
            };
            let z = Szene::neu(&k, &d, None, "");
            assert!(z.offen.is_empty(), "{:?}", z.offen);
            assert!(z.stahlzahl > 0 && !z.flaechen.is_empty());
            if anz > 0 {
                assert_eq!(z.stahlzahl, anz)
            }
            if pfad == "Gebaeude/R075/DE" {
                k.modus = Modus::Koerper;
                k.referenzen = true;
                let bau = Szene::neu(&k, &d, None, "");
                assert!(bau.offen.is_empty(), "{:?}", bau.offen);
                assert_eq!(bau.referenzen, 44);
                k.abstand = 1.5;
                let getrennt = Szene::neu(&k, &d, None, "");
                assert!(getrennt.offen.is_empty(), "{:?}", getrennt.offen);
                assert_eq!(bau.namen.len(), getrennt.namen.len());
                for ((u, alt), (v, neu)) in bau.namen.iter().zip(&getrennt.namen) {
                    assert_eq!(alt, neu);
                    let teil = &p.teile[p.index(alt).unwrap()];
                    let geschoss = teil.geschoss
                        + usize::from(teil.art == "Dach" && teil.geschoss + 1 == p.ebenen.len());
                    assert!(
                        norm(minus(*v, plus(*u, [0., 0., 1.5 * geschoss as f64]))) < 1e-8,
                        "{alt} · {u:?} · {v:?}"
                    );
                }
                assert_eq!(s.system.stand(&p), stand);
                k.modus = Modus::Netz;
                k.originalhoehe(&d);
                assert_eq!(k.abstand, 0.);
                assert_eq!(
                    bau.namen
                        .iter()
                        .map(|(_, id)| id)
                        .collect::<std::collections::BTreeSet<_>>()
                        .len(),
                    s.system.teile.len()
                );
            }
            s2.system.teile[0].b += 0.01;
            assert!(!s2.ansichtsplaene[0].aktuell(&p, &s2, &s2.system.stand(&p), &k.korb.basis));
            assert!(Planbild::lesen(&root.join(plan), &p, &s2).is_err());
        }
    }
}
