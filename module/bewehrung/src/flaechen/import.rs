use super::*;
use serde_json::Value;
use std::io::Read;
mod verlauf;

const LIMIT: u64 = 128 * 1024 * 1024;
fn liste<'a>(v: &'a Value, feld: &str) -> R<&'a [Value]> {
    v[feld]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("STRUCT · {feld} fehlt oder ist keine Liste."))
}
fn text<'a>(v: &'a Value, feld: &str) -> R<&'a str> {
    v[feld]
        .as_str()
        .filter(|t| !t.trim().is_empty() && t.len() <= 1024)
        .ok_or_else(|| format!("STRUCT · {feld} fehlt oder ist unlesbar."))
}
fn wert<T: serde::de::DeserializeOwned>(v: &Value, feld: &str) -> R<T> {
    serde_json::from_value(v.clone()).map_err(|e| format!("STRUCT · {feld} ungültig. {e}"))
}
struct Fall {
    name: String,
    index: usize,
    art: String,
    anteile: Vec<(usize, f64)>,
}
fn fremder_baustoff(r: &Value, teil: &Value, id: &str) -> bool {
    teil["materialSystem"].as_str().is_some_and(|s| {
        matches!(
            s.to_ascii_uppercase().as_str(),
            "CLT" | "TIMBER" | "MASONRY" | "STEEL" | "ALUMINIUM"
        )
    }) || r["system"]["schichtplatten"].get(id).is_some()
        || !teil["orthotropicStiffness"].is_null()
        || [
            ("timberWallDesign", "walls"),
            ("timberCltDesign", "members"),
            ("timberCltDesign", "panels"),
            ("masonryDesign", "walls"),
        ]
        .iter()
        .any(|&(fach, werte)| {
            r[fach][werte].as_array().is_some_and(|v| {
                v.iter()
                    .any(|b| b["memberId"] == id || (fach == "masonryDesign" && b["object"] == id))
            })
        })
}

pub struct Bericht {
    pub felder: Vec<Feld>,
    pub offen: Vec<String>,
}
pub fn oeffnen(path: &Path, p: &Plan) -> R<Bericht> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Reguläre Berichtsdatei wählen.".into());
    }
    let mut bytes = Vec::new();
    f.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("Der STRUCT-Bericht überschreitet 128 MiB.".into());
    }
    lesen(&bytes, p)
}

pub(super) fn lesen(bytes: &[u8], p: &Plan) -> R<Bericht> {
    if p.bezug.beispiel || p.eigen() {
        return Err("Für den STRUCT-Import zuerst das zugehörige PLAN-Modell öffnen.".into());
    }
    let doc: Value = serde_json::from_slice(bytes).map_err(|e| format!("Kein STRUCT-JSON. {e}"))?;
    let r = doc.pointer("/result/payload").unwrap_or(&doc);
    let quelle: crate::plan::Bezug = wert(&r["source"], "PLAN-Bezug")?;
    if quelle != p.bezug
        || r["analysis"] != "linear"
        || r["fixtureOnly"] != false
        || r["designApproved"] != false
    {
        return Err("Linearen STRUCT-Analysebericht zum geöffneten PLAN-Stand wählen.".into());
    }
    let serien = &r["surfaceMembers"];
    let basis = &r["designBasis"];
    let run = text(r, "run")?;
    if !run.starts_with("sha256:")
        || run.len() != 71
        || !run.as_bytes()[7..].iter().all(u8::is_ascii_hexdigit)
        || serien["schema"] != "kionov.surface-sections/1"
        || serien["run"] != run
        || basis["run"] != run
        || basis["schema"] != "kionov.design-basis/1"
        || basis["generation"] != 1
        || !matches!(text(basis, "country")?, "DE" | "AT")
        || serien["axes"] != "local-right-handed"
        || serien["location"] != "triangle-centroid"
        || serien["values"] != "Nx Ny Nxy Mx My Mxy Qx Qy"
        || serien["units"]
            != serde_json::json!([
                "kN/m", "kN/m", "kN/m", "kNm/m", "kNm/m", "kNm/m", "kN/m", "kN/m"
            ])
        || serien["convention"] != "tension-positive;positive-moment-tension-at-plus-z"
        || r["units"]["axes"] != "XYZ"
    {
        return Err(
            "Lauf, EC-Generation, Einheiten oder Vorzeichen der Schalen sind nicht eindeutig."
                .into(),
        );
    }
    let region = text(basis, "region")?;
    let land = text(basis, "country")?;
    let regel = text(basis, "basis")?;
    let probe = r["syntheticAssumptions"]
        .as_bool()
        .ok_or("Kennzeichnung der Einwirkungen fehlt.")?;
    let norm = &r["system"]["norm"];
    if norm["country"] != land
        || norm["region"] != region
        || norm["generation"] != 1
        || norm["basis"] != regel
        || norm["probe"] != probe
        || r["system"]["bestaetigt"] != run
    {
        return Err("Ansatz und bestätigte Bemessungsgrundlage widersprechen sich.".into());
    }
    let names = liste(r, "cases")?;
    let rows = liste(r, "results")?;
    let faces = liste(r, "faces")?;
    if names.len() != rows.len()
        || names.is_empty()
        || faces.is_empty()
        || rows
            .iter()
            .any(|f| f["mitte"].as_array().is_none_or(|m| m.len() != faces.len()))
    {
        return Err("Fälle und Schalen sind im STRUCT-Bericht unvollständig.".into());
    }
    let mut index = BTreeMap::new();
    for (i, key) in names.iter().enumerate() {
        let name = key.as_str().ok_or("Ungültige Lastfallkennung.")?;
        if name.trim().is_empty() || index.insert(name, i).is_some() {
            return Err("Doppelte oder leere Lastfallkennung.".into());
        }
    }
    let mut faelle = vec![];
    let mut kombinationen = BTreeMap::new();
    let mut alle = BTreeSet::new();
    for v in liste(basis, "combinations")? {
        let name = text(v, "case")?;
        if !alle.insert(name) || !index.contains_key(name) {
            return Err("Doppelte oder fehlende Kombination.".into());
        }
    }
    for v in liste(basis, "combinations")? {
        let name = text(v, "case")?;
        let art = text(v, "kind")?;
        if !FAMILIEN.contains(&art) {
            continue;
        }
        let faktoren: BTreeMap<String, f64> = wert(&v["factors"], "Kombinationsfaktoren")?;
        if faktoren.is_empty() || faktoren.values().all(|x| *x == 0.) {
            return Err("Leere Einwirkungskombination.".into());
        }
        let mut anteile = Vec::new();
        for (fall, &f) in &faktoren {
            if alle.contains(fall.as_str())
                || !f.is_finite()
                || norm["aktionen"].get(fall).is_none()
            {
                return Err("Bereits kombinierte oder unbekannte Einwirkung.".into());
            }
            anteile.push((
                *index.get(fall.as_str()).ok_or("Basiseinwirkung fehlt.")?,
                f,
            ));
        }
        kombinationen.insert(name.to_owned(), faktoren);
        faelle.push(Fall {
            name: name.to_owned(),
            index: index[name],
            art: art.into(),
            anteile,
        });
    }
    if !faelle.iter().any(|k| k.art == "ULS_STR") {
        return Err("Keine GZT-Kombination für den Bauteilwiderstand vorhanden.".into());
    }
    let hash = hex(bytes);
    let mut felder = Vec::new();
    let mut offen = Vec::new();
    let mut ids = BTreeSet::new();
    let mut elemente = BTreeSet::new();
    let mut anzahl = 0;
    for teil in liste(serien, "members")? {
        let id = text(teil, "memberId")?;
        if !ids.insert(id) {
            return Err(format!("Doppelte Fläche {id}."));
        }
        if let Some(block) = teil.get("blocked") {
            let grund = block
                .as_str()
                .ok_or("Unlesbare Sperre für den Flächenimport.")?;
            if grund != gleichungen::feld::MITTENSPERRE || teil.get("fieldModel").is_none() {
                offen.push(format!("{id} · {grund}"));
                continue;
            }
            if r["system"]["innenrotation"] != true {
                return Err(format!("{id} · Grund der Feldsperre nicht eindeutig."));
            }
        }
        if fremder_baustoff(r, teil, id) {
            offen.push(format!("{id} · Fachnachweis eines anderen Baustoffs oder orthotroper Querschnitt. Keine Übernahme als Stahlbeton."));
            continue;
        }
        let quelle = text(teil, "sourceId")?;
        if !quelle_vorhanden(p, quelle) {
            offen.push(format!(
                "{id} · Kein zugehöriger PLAN-Körper mit Kennung {quelle}."
            ));
            continue;
        }
        let modell = text(teil, "modelId")?;
        let b = &p.bezug;
        let snapshot = crate::planauftrag::snapshot(&b.projekt_id, modell, &b.revision, &b.digest);
        if p.modell.as_ref().is_some_and(|m| m != modell)
            || r.get("sourceModel")
                .is_some_and(|q| q["modelId"] != modell || q["snapshotHash"] != snapshot)
            || r["system"]
                .get("modellkennung")
                .is_some_and(|q| q != modell)
            || teil["projectId"] != b.projekt_id
            || teil["snapshotHash"] != snapshot
            || teil["revisionId"] != b.revision
            || teil["run"] != run
            || teil["designApproved"] != false
        {
            return Err(format!(
                "{id} · PLAN-Modell, Revisionsprüfwert oder Lauf weicht ab."
            ));
        }
        if let Some(auftrag) = doc.get("request") {
            if auftrag["appId"] != "struct"
                || auftrag["projectId"] != b.projekt_id
                || auftrag["revisionId"] != b.revision
                || auftrag["modelId"] != modell
                || auftrag["snapshotHash"] != snapshot
            {
                return Err("Abweichender STRUCT-Auftrag.".into());
            }
        }
        let mut objekte = liste(r, "objectResults")?
            .iter()
            .filter(|v| v["objectId"] == id);
        let objekt = objekte.next().ok_or("Quellobjekt der Schale fehlt.")?;
        if objekte.next().is_some()
            || objekt["faceIndices"] != teil["faceIndices"]
            || objekt["role"] != "Tragend"
            || objekt["run"] != run
            || objekt["sourceRevision"] != b.revision
            || objekt["planParent"].as_str().unwrap_or(id) != quelle
        {
            return Err(format!("{id} · PLAN-Objektbezug ist widersprüchlich."));
        }
        let fem_basis: [Ort; 3] = wert(&teil["basisXYZ"], "Schalenachsen")?;
        if teil["basisXYZ"] != r["surfaceAxesXYZ"][id]
            || fem_basis.iter().any(|&v| !gleich(dot(v, v), 1.))
            || dot(fem_basis[0], fem_basis[1]).abs() > 1e-8
            || !gleich(dot(kreuz(fem_basis[0], fem_basis[1]), fem_basis[2]), 1.)
        {
            return Err(format!(
                "{id} · Die lokalen FEM-Achsen sind kein rechtsgängiges Orthonormalsystem."
            ));
        }
        let dicke: f64 = wert(&teil["thicknessM"], "Dicke")?;
        let material = text(teil, "material")?;
        let stoff = material.to_lowercase();
        if [
            "brettsperrholz",
            "holztafel",
            "holzrahmen",
            "mauerwerk",
            "aluminium",
            "stahlblech",
        ]
        .iter()
        .any(|k| stoff.contains(k))
            || matches!(
                stoff.split_whitespace().next(),
                Some("clt" | "bsp" | "holz" | "timber" | "ziegel" | "stahl")
            )
        {
            offen.push(format!(
                "{id} · Werkstoff {material} passt nicht zu einer Stahlbetonfläche."
            ));
            continue;
        }
        let mut teile = liste(&r["system"], "teile")?
            .iter()
            .filter(|v| v["id"] == id);
        let t = teile.next().ok_or("Tragwerksfläche fehlt.")?;
        if teile.next().is_some()
            || t["b"] != teil["thicknessM"]
            || t["material"] != material
            || t["flaeche"] != true
            || t["rolle"] != "Tragend"
        {
            return Err(format!("{id} · Systemdaten und Schale widersprechen sich."));
        }
        let feld = verlauf::lesen(r, teil, t, fem_basis, run).map_err(|e| format!("{id} · {e}"))?;
        let wand = fem_basis[2][2].abs() < 1e-8;
        let seite = if !wand && fem_basis[2][2] < 0. {
            -1.
        } else {
            1.
        };
        let z = fem_basis[2].map(|x| x * seite);
        let x = if wand {
            einheit(kreuz([0., 0., 1.], z))?
        } else {
            fem_basis[0]
        };
        let y = einheit(kreuz(z, x))?;
        let [c, s] = [dot(fem_basis[0], x), dot(fem_basis[1], x)];
        let ringe: Vec<Vec<Ort>> = wert(&teil["ringsM"], "Kontur")?;
        let ursprung = *ringe
            .first()
            .and_then(|r| r.first())
            .ok_or("Außenkontur fehlt.")?;
        let lokal = |q: Ort| -> R<Punkt> {
            let v = minus(q, ursprung);
            if !q.iter().all(|x| x.is_finite() && x.abs() < 1e6) || dot(v, z).abs() > 1e-6 {
                return Err("Schalenknoten liegt außerhalb der Ebene.".into());
            }
            Ok([dot(v, x) * 1000., dot(v, y) * 1000.])
        };
        let ringe_mm: Vec<Vec<Punkt>> = ringe
            .iter()
            .map(|r| r.iter().copied().map(lokal).collect())
            .collect::<R<_>>()?;
        let flaeche = geometrie::pruefen(&ringe_mm)?;
        let indices: Vec<usize> = wert(&teil["faceIndices"], "Elemente")?;
        if indices.is_empty() || indices.len().saturating_mul(faelle.len()) > MAX_LASTEN {
            return Err(format!(
                "{id} · Kein Netz oder mehr als {MAX_LASTEN} simultane Flächensätze."
            ));
        }
        anzahl += indices.len() * faelle.len();
        if anzahl > 4 * MAX_LASTEN {
            return Err("Bericht zu groß. Flächen und Fallauswahl in STRUCT prüfen.".into());
        }
        let mut netz = Vec::new();
        let mut lasten = Vec::new();
        let mut summe = 0.;
        let mut kanten = BTreeMap::new();
        let mut xy = BTreeMap::new();
        let punkte = liste(r, "pointsM")?;
        if faces.iter().filter(|v| v[2] == id).count() != indices.len() {
            return Err(format!("{id} · Nicht alle Elemente sind zugeordnet."));
        }
        for i in indices {
            if !elemente.insert(i) {
                return Err("Schalenelement mehrfach zugeordnet.".into());
            }
            let face = faces.get(i).ok_or("Element fehlt.")?;
            if face[2] != id || face[1] != teil["thicknessM"] {
                return Err(format!("{id} · Element {i} mit fremder Zuordnung."));
            }
            let ecken: [usize; 3] = wert(&face[0], "Dreiecksknoten")?;
            let mut tri = [[0.; 2]; 3];
            for j in 0..3 {
                let key = ecken[j];
                let next = ecken[(j + 1) % 3];
                let global: Ort = wert(punkte.get(key).ok_or("Schalenknoten fehlt.")?, "Knoten")?;
                tri[j] = lokal(global)?;
                xy.insert(key, tri[j]);
                *kanten.entry((key.min(next), key.max(next))).or_insert(0) += 1;
            }
            let a = geometrie::flaeche(&tri).abs();
            let mitte = std::array::from_fn(|j| (tri[0][j] + tri[1][j] + tri[2][j]) / 3.);
            if a < 1e-6 || !geometrie::beton(&ringe_mm, mitte) {
                return Err(format!(
                    "{id} · Dreieck {i} entartet oder außerhalb des Betons."
                ));
            }
            summe += a;
            netz.push(Element { id: i, punkte: tri });
            for k in &faelle {
                let mut v: [f64; 8] = wert(&rows[k.index]["mitte"][i], "Schnittgrößen")?;
                let mut gewichtet = [0.; 8];
                let mut groesse = [0.; 8];
                for (j, f) in &k.anteile {
                    let basis: [f64; 8] = wert(&rows[*j]["mitte"][i], "Basisschnittgrößen")?;
                    for n in 0..8 {
                        let beitrag = f * basis[n];
                        gewichtet[n] += beitrag;
                        groesse[n] += beitrag.abs()
                    }
                }
                if (0..8).any(|n| (gewichtet[n] - v[n]).abs() > 2e-6 * (1. + groesse[n])) {
                    return Err(format!("{id} · {} · Element {i} · Schnittgrößen weichen von der Kombination der Basisfälle ab.",k.name));
                }
                // Das FEM integriert z * sigma. EC2 erwartet Zug unten bei positivem Moment.
                let feld = feld
                    .as_ref()
                    .map(|q| q.auswerten(v, ecken, punkte, k, rows))
                    .transpose()?
                    .map(|d| Box::new(felddrehung(d, c, s, seite, -1.)));
                for m in &mut v[3..6] {
                    *m = -*m;
                }
                lasten.push(Last {
                    feld,
                    fall: k.name.clone(),
                    art: k.art.clone(),
                    element: i,
                    werte: drehen(v, c, s, seite),
                });
            }
        }
        for ((a, b), anzahl) in kanten {
            if anzahl == 2 {
                continue;
            }
            let [u, v] = [xy[&a], xy[&b]];
            let mittel = std::array::from_fn(|i| (u[i] + v[i]) / 2.);
            if anzahl != 1
                || [u, v, mittel]
                    .iter()
                    .any(|&p| !geometrie::am_rand(&ringe_mm, p))
            {
                return Err(format!("{id} · Offene oder mehrfache Netzkante {a}–{b}."));
            }
        }
        if !gleich(flaeche, summe) {
            return Err(format!(
                "{id} · Dreiecksfläche und Fläche abzüglich Öffnungen stimmen nicht überein."
            ));
        }
        let herkunft = Herkunft {
            id: id.into(),
            quelle: quelle.into(),
            modell: modell.into(),
            snapshot,
            lauf: run.into(),
            bericht: hash.clone(),
            land: land.into(),
            region: region.into(),
            regel: regel.into(),
            probe,
            geprueft: r["reviewed"] == true,
            stoff: material.into(),
            stand: String::new(),
            kombinationen: kombinationen.clone(),
        };
        let mut f = Feld {
            id: id.into(),
            land: land.into(),
            region: region.into(),
            grundlage: regel.into(),
            dicke_mm: dicke * 1000.,
            nullpunkt_m: ursprung,
            achsen: [x, y, z],
            ringe_mm,
            netz: netz.into(),
            lasten: lasten.into(),
            herkunft: Some(herkunft),
            quelle: format!("STRUCT · {} · {id} · {}", b.revision, run),
            ..Feld::default()
        };
        f.eingabe.wand = wand;
        if wand {
            f.wandabgleich = crate::wandabgleich::importieren(r, &f.wandbezug()?)?;
        } else if r["concreteWallDesign"]["walls"]
            .as_array()
            .is_some_and(|t| {
                t.iter()
                    .any(|q| q["memberId"] == id && q.get("blocked").is_none())
            })
        {
            return Err(format!(
                "{id} · Wandnachweis für eine nicht lotrechte Fläche."
            ));
        }
        let stand = f.quelle_hash();
        f.herkunft.as_mut().unwrap().stand = stand;
        f.bezug(p)?;
        felder.push(f);
    }
    if let Some(waende) = r["concreteWallDesign"]["walls"].as_array() {
        for w in waende.iter().filter(|q| q.get("blocked").is_none()) {
            if !felder.iter().any(|f| {
                f.wandabgleich.is_some()
                    && f.herkunft.as_ref().is_some_and(|h| w["memberId"] == h.id)
            }) {
                return Err(
                    "Aktiver STRUCT-Wandabschnitt ohne eindeutig zugeordnete vertikale Schale."
                        .into(),
                );
            }
        }
    }
    if felder.is_empty() {
        return Err(format!(
            "Keine eindeutig zugeordnete ebene Schale aus PLAN. {}",
            offen.join(" ")
        ));
    }
    Ok(Bericht { felder, offen })
}

#[test]
fn holz_schale_ohne_manuellen_sperrvermerk() {
    use serde_json::json;
    for (r, teil) in [
        (json!({}), json!({"materialSystem":"CLT"})),
        (json!({"system":{"schichtplatten":{"A":{}}}}), json!({})),
        (
            json!({"timberWallDesign":{"walls":[{"memberId":"A"}]}}),
            json!({}),
        ),
    ] {
        assert!(fremder_baustoff(&r, &teil, "A"));
        assert!(!fremder_baustoff(&r, &json!({}), "B"));
    }
}
