//! STRUCT-Austausch über kionov.footings/1. EC7-Bemessungswiderstände
//! sind ausschließlich Informationen zur Abgrenzung des Geltungsbereichs.
use super::*;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
const EINHEIT:&str="m, kN, kNm, kPa, degrees. Local actions +z up, N compression positive. Corners --,+-,++,-+. Edge margins +x,-x,+y,-y.";
const LIMIT: u64 = 128 * 1024 * 1024;
type Kraft = [f64; 6];
fn text<'a>(v: &'a Value, k: &str) -> R<&'a str> {
    v[k].as_str()
        .filter(|x| beleg(x))
        .ok_or_else(|| format!("STRUCT · {k} fehlt oder ist leer."))
}
fn liste<'a>(v: &'a Value, k: &str) -> R<&'a [Value]> {
    v[k].as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("STRUCT · Liste {k} fehlt."))
}
fn wert<T: serde::de::DeserializeOwned>(v: &Value, k: &str) -> R<T> {
    serde_json::from_value(v[k].clone()).map_err(|e| format!("STRUCT · {k} unlesbar. {e}"))
}
fn sha(s: &str) -> bool {
    s.starts_with("sha256:") && s.len() == 71 && s.as_bytes()[7..].iter().all(u8::is_ascii_hexdigit)
}
fn gleich<const N: usize>(x: [f64; N], y: [f64; N]) -> bool {
    (0..N).all(|i| nah(x[i], y[i]))
}
fn verschieben(f: &Fundament, ort: Ort, k: Kraft) -> Kraft {
    let [fx, fy, fz, mx, my, mz] = k;
    let [x, y, z]: Ort = std::array::from_fn(|i| ort[i] - f.ort[i]);
    let (a, b) = (mx + y * fz - z * fy, my + z * fx - x * fz);
    let (s, c) = f.winkel.to_radians().sin_cos();
    [
        c * fx + s * fy,
        c * fy - s * fx,
        fz,
        c * a + s * b,
        c * b - s * a,
        mz + x * fy - y * fx,
    ]
}
struct Lauf<'a> {
    r: &'a Value,
    run: &'a str,
    modell: &'a str,
    land: &'a str,
    region: &'a str,
    index: BTreeMap<&'a str, usize>,
    komb: BTreeMap<&'a str, &'a Value>,
    lager: BTreeMap<usize, usize>,
}
impl<'a> Lauf<'a> {
    fn pruefen(r: &'a Value, p: &Plan) -> R<Self> {
        let q: Bezug = wert(r, "source")?;
        pruefe(
            q == p.bezug
                && !p.eigen()
                && !q.beispiel
                && r["analysis"] == "linear"
                && r["fixtureOnly"] == false
                && r["designApproved"] == false,
            "Linearen STRUCT-Lauf zum geöffneten PLAN-Modell wählen.",
        )?;
        let d = &r["foundationDesign"];
        let basis = &r["designBasis"];
        let norm = &r["system"]["norm"];
        let run = text(r, "run")?;
        let id = &d["planReference"];
        let modell = text(id, "modelId")?;
        let land = text(id, "country")?;
        let region = text(id, "region")?;
        let snapshot = crate::planauftrag::snapshot(&q.projekt_id, modell, &q.revision, &q.digest);
        pruefe(
            id["projectId"] == q.projekt_id
                && id["revisionId"] == q.revision
                && id["snapshotHash"] == snapshot
                && p.modell.as_ref().is_none_or(|x| x == modell),
            "Projekt, Modell oder PLAN-Momentaufnahme stimmt nicht überein.",
        )?;
        pruefe(
            sha(run)
                && id["run"] == run
                && d["run"] == run
                && basis["run"] == run
                && r["system"]["bestaetigt"] == run
                && basis["schema"] == "kionov.design-basis/1"
                && d["schema"] == "kionov.footings/1"
                && d["designApproved"] == false,
            "STRUCT-Lauf, Schema oder Bestätigung ist nicht eindeutig.",
        )?;
        pruefe(
            d["units"] == EINHEIT
                && r["units"]["axes"] == "XYZ"
                && r["units"]["forces"] == "kN"
                && r["units"]["moments"] == "kNm",
            "Einheiten und Vorzeichen der Fundamentlasten prüfen.",
        )?;
        pruefe(
            matches!(land, "DE" | "AT")
                && [id, basis, norm]
                    .iter()
                    .all(|v| v["country"] == land && v["region"] == region && v["generation"] == 1)
                && d["input"]["land"] == land
                && d["input"]["region"] == region
                && text(basis, "basis")? == text(norm, "basis")?
                && norm["probe"] == r["syntheticAssumptions"]
                && r["syntheticAssumptions"].is_boolean(),
            "Widersprüchliche nationale Bemessungsgrundlage, Revision oder Generation.",
        )?;
        let mut index = BTreeMap::new();
        for (i, key) in liste(r, "cases")?.iter().enumerate() {
            let name = key.as_str().ok_or("Ungültige STRUCT-Fallkennung.")?;
            pruefe(
                beleg(name) && index.insert(name, i).is_none(),
                "Doppelte Fallkennung.",
            )?;
        }
        pruefe(
            index.len() == liste(r, "results")?.len(),
            "STRUCT-Ergebnisliste ist unvollständig.",
        )?;
        let mut komb = BTreeMap::new();
        for v in liste(basis, "combinations")? {
            let name = text(v, "case")?;
            pruefe(
                index.contains_key(name) && komb.insert(name, v).is_none(),
                "Fehlende oder doppelte Lastkombination.",
            )?;
        }
        let mut lager = BTreeMap::new();
        for (i, k) in liste(r, "supportNodes")?.iter().enumerate() {
            let node = k.as_u64().ok_or("Ungültige Knotennummer.")? as usize;
            pruefe(
                node < liste(r, "pointsM")?.len() && lager.insert(node, i).is_none(),
                "Lagerknoten doppelt oder außerhalb des Netzes.",
            )?;
        }
        Ok(Self {
            r,
            run,
            modell,
            land,
            region,
            index,
            komb,
            lager,
        })
    }

    fn reaktion(&self, fall: &str, knoten: usize) -> R<Kraft> {
        let i = *self.index.get(fall).ok_or("Basiseinwirkung fehlt.")?;
        let j = *self.lager.get(&knoten).ok_or("Reaktionsknoten fehlt.")?;
        let r = &self.r["results"][i];
        let f: f64 = wert(r, "fehler")?;
        pruefe(
            f.abs() <= 1e-5 && liste(r, "lager")?.len() == self.lager.len(),
            "FEM-Gleichgewicht oder Lagerergebnis nicht bestätigt.",
        )?;
        serde_json::from_value(r["lager"][j].clone())
            .map_err(|_| "Sechs Komponenten der Lagerreaktion erforderlich.".into())
    }
    fn abgleich(
        &self,
        f: &Fundament,
        ursprung: &Value,
        fall: &Value,
        a: &Value,
        art: &str,
    ) -> R<String> {
        let aktion: Kraft = wert(a, "atBaseLocal")?;
        let beitraege = liste(a, "contributions")?;
        if fall["bezug"] == "Manuell" {
            let ort: Ort = wert(fall, "ort")?;
            let kraft: Kraft = wert(fall, "aktion")?;
            pruefe(
                a["sourceCombination"].is_null()
                    && beitraege.len() == 1
                    && beitraege[0]["globalAction"] == fall["aktion"]
                    && beitraege[0]["pointM"] == fall["ort"]
                    && gleich(verschieben(f, ort, kraft), aktion),
                "Manuelle STRUCT-Wirkung und Bezugspunkt widersprechen sich.",
            )?;
            return Ok(String::new());
        }
        let name = text(a, "sourceCombination")?;
        pruefe(
            fall["bezug"] == "Lauf" && fall["fall"] == name && ursprung["bindung"] == self.run,
            "Nur vollständige und unveränderte STRUCT-Kombinationen übernehmen.",
        )?;
        let komb = self
            .komb
            .get(name)
            .ok_or("Bemessungskombination im STRUCT-Lauf nicht vorhanden.")?;
        pruefe(
            komb["kind"] == art,
            "Fallfamilie und Kombination widersprechen sich.",
        )?;
        let faktoren: BTreeMap<String, f64> = wert(komb, "factors")?;
        pruefe(
            !faktoren.is_empty()
                && faktoren.values().any(|q| *q != 0.)
                && faktoren.iter().all(|(id, faktor)| {
                    faktor.is_finite()
                        && !self.komb.contains_key(id.as_str())
                        && self.r["system"]["norm"]["aktionen"].get(id).is_some()
                }),
            "Doppelte Gewichtung, leere oder unbekannte Einwirkung.",
        )?;
        let knoten: BTreeMap<usize, Ort> = wert(ursprung, "knoten")?;
        let mut gesehen = BTreeSet::new();
        let mut sum = [0.; 6];
        for b in beitraege {
            let node: usize = wert(b, "node")?;
            let punkt: Ort = wert(b, "pointM")?;
            let pos = knoten
                .get(&node)
                .ok_or("Nicht zugeordnetes Lager im Lastfall.")?;
            pruefe(
                gesehen.insert(node)
                    && b["case"] == name
                    && b["factor"] == 1.0
                    && gleich(punkt, *pos)
                    && b["pointM"] == self.r["pointsM"][node],
                "Lager, Lage oder Faktor am Sohlenbeitrag widersprüchlich.",
            )?;
            let ist = self.reaktion(name, node)?;
            let mut pruefung = [0.; 6];
            for (id, a) in &faktoren {
                let r = self.reaktion(id, node)?;
                for j in 0..6 {
                    pruefung[j] += r[j] * a
                }
            }
            pruefe(
                gleich(ist, pruefung) && gleich(ist, wert(b, "reactionXYZ")?),
                "Lagerreaktion stimmt nicht mit der Rekombination der Basisfälle überein.",
            )?;
            let lokal = verschieben(f, punkt, ist.map(|x| -x));
            pruefe(
                gleich(lokal, wert(b, "atBaseLocalUnfactored")?),
                "Vorzeichen, Momentenbezug oder lokale Fundamentachsen inkonsistent.",
            )?;
            for j in 0..6 {
                sum[j] += lokal[j]
            }
        }
        pruefe(
            !knoten.is_empty() && knoten.len() == gesehen.len() && gleich(sum, aktion),
            "Sohlenkräfte stimmen nicht mit allen Lagerbeiträgen überein.",
        )?;
        Ok(name.into())
    }
    fn fundament(&self, ursprung: &Value, bericht: &str) -> R<Fundament> {
        let d = &self.r["foundationDesign"];
        let id = text(ursprung, "id")?;
        let mut kandidaten = liste(d, "foundations")?.iter().filter(|v| v["id"] == id);
        let q = kandidaten
            .next()
            .ok_or("Zuordnung zum Fundamentergebnis fehlt.")?;
        pruefe(
            kandidaten.next().is_none()
                && q["designApproved"] == false
                && q["block"].is_null()
                && sha(text(ursprung, "stand")?),
            format!("{id} · Fundament nicht eindeutig zugeordnet oder im Ausgangslauf gesperrt."),
        )?;
        pruefe(
            ursprung["oberbau_allein"] == true,
            "Gewichtsausschluss des Fundamentkörpers, Bodens und Wassers in STRUCT bestätigen.",
        )?;
        let mut f = Fundament {
            id: id.into(),
            land: self.land.into(),
            region: self.region.into(),
            norm: if self.land == "DE" { DIN } else { OEN }.into(),
            ort: wert(ursprung, "ort")?,
            winkel: wert(ursprung, "winkel")?,
            tiefe: wert::<f64>(ursprung, "tiefe")? * 1000.,
            b: [
                wert::<f64>(ursprung, "bx")? * 1000.,
                wert::<f64>(ursprung, "by")? * 1000.,
            ],
            h: wert::<f64>(ursprung, "dicke")? * 1000.,
            beton: wert(ursprung, "beton")?,
            erde: wert(ursprung, "erde")?,
            satt: wert(ursprung, "satt")?,
            wasser: wert(ursprung, "wasser")?,
            boden: format!(
                "{} · {}",
                text(ursprung, "gutachten")?,
                text(ursprung, "annahmen")?
            ),
            ohne_gewicht: true,
            ..Default::default()
        };
        let mut gesehen = BTreeSet::new();
        let mut kombinationen = BTreeSet::new();
        let mut pruefung = vec![];
        let eingang = liste(ursprung, "faelle")?;
        let ergebnis = liste(q, "cases")?;
        pruefe(
            eingang.len() == ergebnis.len(),
            "Anzahl der Eingabe- und Ergebnisfälle widerspricht sich.",
        )?;
        for a in ergebnis {
            let name = text(a, "name")?;
            let art = text(a, "kind")?;
            pruefe(gesehen.insert(name), "Doppelte Fallzuordnung.")?;
            let b = eingang
                .iter()
                .find(|f| f["name"] == name)
                .ok_or("Zugehörige Fallangaben fehlen.")?;
            let erwartet = match text(b, "art")? {
                "Str" => "ULS_STR",
                "Geo" => "ULS_GEO",
                "Equ" => "ULS_EQU",
                "Haeufig" => "SLS_FREQ",
                "Quasi" => "SLS_QP",
                "Charakteristisch" => "SLS_CHAR",
                _ => return Err("Unbekannte Lastfallfamilie.".into()),
            };
            pruefe(
                art == erwartet,
                "Unzulässige Umdeutung einer STRUCT-Bemessungssituation.",
            )?;
            if !ART.contains(&art) {
                continue;
            }
            pruefe(
                a["block"].is_null()
                    && a["atBaseExcludesFootingCoverWater"] == true
                    && b["stern"] == false,
                format!("{name} · Gesperrte Situation oder unbestätigter Gewichtsausschluss."),
            )?;
            let komb = self.abgleich(&f, ursprung, b, a, art)?;
            if !komb.is_empty() {
                kombinationen.insert(komb.clone());
            }
            let trocken: bool = wert(b, "trocken")?;
            let wasser_mm = if trocken {
                0.
            } else {
                wert::<f64>(b, "gw")? * 1000.
            };
            let g: Ort = wert(a, "concreteCoverUpliftKN")?;
            let faktoren: Ort = wert(a, "factors")?;
            let soll = if art == "ULS_STR" {
                [
                    wert(b, "g_beton")?,
                    if g[1] > 0. { wert(b, "g_erde")? } else { 0. },
                    if g[2] > 0. { wert(b, "g_wasser")? } else { 0. },
                ]
            } else {
                [1.; 3]
            };
            pruefe(
                gleich(soll, faktoren),
                "Abweichende Faktoren für Fundamentgewicht, Erdauflast oder Auftrieb.",
            )?;
            let l = Last {
                name: name.into(),
                art: art.into(),
                beleg: format!("{} · {}", text(b, "situation")?, text(b, "quelle")?),
                aktion: wert(a, "atBaseLocal")?,
                wasser_mm,
                faktoren,
                kombination: komb,
                gewichte: Some(g),
                druck: Some(wert(a, "netCompressionKN")?),
                ecken: Some(wert(&a["contact"], "ecken_kpa")?),
                beta: None,
            };
            let s = kontakt::Sohle::neu(&f, &l)?;
            pruefe(
                nah(s.zusatz_kn, wert(a, "additionalCompressionKN")?)
                    && nah(s.n_kn, wert(&a["design"], "n")?)
                    && gleich(
                        s.e_m,
                        [wert(&a["design"], "ex_m")?, wert(&a["design"], "ey_m")?],
                    )
                    && nah(s.flaeche_m2, wert(&a["contact"], "flaeche_m2")?)
                    && gleich(s.ebene_kpa, wert(&a["contact"], "ebene_kpa")?),
                format!("{name} · Gesamtgewicht, Ausmitte oder Kontaktfläche widersprechen sich."),
            )?;
            for msg in liste(a, "open")? {
                pruefung.push(format!("STRUCT · {name} · {msg}"))
            }
            f.lasten.push(l);
        }
        pruefe(
            f.lasten.iter().any(|l| l.art == "ULS_STR"),
            "Keine übertragbare ULS_STR-Situation. GEO- oder EQU-Kräfte werden nicht verwendet.",
        )?;
        for (&key, k) in &self.komb {
            if ART.contains(&text(k, "kind")?) && !kombinationen.contains(key) {
                pruefung.push(format!(
                    "Kombination {key} im Fundament nicht enthalten. Vollständigkeit nachweisen."
                ))
            }
        }
        let im = Import {
            bericht: bericht.into(),
            lauf: self.run.into(),
            modell: self.modell.into(),
            snapshot: text(&d["planReference"], "snapshotHash")?.into(),
            regel: text(&self.r["designBasis"], "basis")?.into(),
            synthetisch: wert(self.r, "syntheticAssumptions")?,
            bezug: f.quellstand(),
            pruefung,
        };
        f.herkunft = Some(im);
        Ok(f)
    }
}

pub(super) fn lesen(bytes: &[u8], p: &Plan) -> R<Eingabe> {
    let doc: Value = serde_json::from_slice(bytes).map_err(|e| format!("Ungültiges JSON. {e}"))?;
    if doc["schema"] == VERSION {
        let v: Eingabe = wert(&doc, "input")?;
        pruefe(
            doc["inputHash"] == hash(&v),
            "Gespeicherte Eingabe des Fundamentplans nachträglich verändert.",
        )?;
        v.starten(p)?;
        return Ok(v);
    }
    let r = doc.pointer("/result/payload").unwrap_or(&doc);
    let lauf = Lauf::pruefen(r, p)?;
    let eingang = liste(&r["foundationDesign"]["input"], "fundamente")?;
    let mut ids = BTreeSet::new();
    let mut v = Eingabe::neu(p);
    let digest = format!("sha256:{:x}", Sha256::digest(bytes));
    for f in eingang {
        let id = text(f, "id")?;
        pruefe(ids.insert(id), "Doppelte Fundamentkennung in STRUCT.")?;
        v.fundamente.push(
            lauf.fundament(f, &digest)
                .map_err(|m| format!("{id} · {m}"))?,
        );
    }
    pruefe(!v.fundamente.is_empty(), "Kein Einzelfundament im Bericht.")?;
    Ok(v)
}
pub(super) fn datei(path: &Path, p: &Plan) -> R<Eingabe> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    pruefe(
        f.metadata().map_err(|e| e.to_string())?.is_file(),
        "Reguläre Berichtsdatei wählen.",
    )?;
    let mut bytes = Vec::new();
    f.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    pruefe(
        bytes.len() as u64 <= LIMIT,
        "Die JSON-Datei überschreitet 128 MiB.",
    )?;
    lesen(&bytes, p)
}
