use super::*;

fn read<T: serde::de::DeserializeOwned>(v: &Value) -> R<T> {
    serde_json::from_value(v.clone()).map_err(|e| format!("STRUCT · {e}"))
}
fn list<'a>(v: &'a Value, k: &str) -> R<&'a Vec<Value>> {
    v[k].as_array().ok_or_else(|| format!("STRUCT · {k} fehlt"))
}
fn num(v: &Value, k: &str) -> R<f64> {
    v[k].as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("STRUCT · Zahlenwert {k} fehlt"))
}
fn text<'a>(v: &'a Value, k: &str) -> R<&'a str> {
    v[k].as_str()
        .filter(|x| da(x))
        .ok_or_else(|| format!("STRUCT · {k} fehlt"))
}
fn one<'a>(v: &'a Value, k: &str, f: &str, id: &str) -> R<&'a Value> {
    let mut a = list(v, k)?.iter().filter(|x| x[f] == id);
    let row = a.next().ok_or_else(|| format!("{id} fehlt in {k}"))?;
    check(a.next().is_none(), "Doppelte Zuordnung")?;
    Ok(row)
}
pub(super) fn lesen(p: &Plan, bytes: &[u8]) -> R<Eingabe> {
    check(bytes.len() <= 96 * 1024 * 1024, "Bericht größer als 96 MiB")?;
    let doc: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let hand = doc.pointer("/result/payload");
    let r = hand.unwrap_or(&doc);
    let pt = &r["pileFoundationDesign"];
    let basis = &r["designBasis"];
    let n = &r["system"]["norm"];
    let e: Basis = read(&pt["input"])?;
    let run = text(r, "run")?;
    let rev = text(&r["system"], "revision")?;
    let probe = pt["synthetic"].as_bool().ok_or("Teststatus fehlt")?;
    let quelle: Bezug = read(&r["source"])?;
    check(pt["schema"]=="kionov.pile-foundations/1"&&pt["units"]=="m, kN, kNm, kPa, kN/m. Setzungen mm positiv abwärts, Rotation rad, Kopfkräfte global XYZ als Last auf Pfahl, N positiv Druck."&&pt["revision"]==rev&&pt["run"]==run&&r["system"]["bestaetigt"]==run&&run.strip_prefix("sha256:").is_some_and(|s|s.len()==64&&s.bytes().all(|c|c.is_ascii_hexdigit()))&&r["analysis"]=="linear"&&pt["designApproved"]==false&&r["designApproved"]==false&&r["release"].is_null()&&r["units"]["forces"]=="kN"&&r["units"]["moments"]=="kNm"&&r["syntheticAssumptions"]==probe&&n["probe"]==probe,"STRUCT · Lauf, Einheit, Generation oder Bestätigung widersprüchlich")?;
    check(
        basis["schema"] == "kionov.design-basis/1"
            && basis["run"] == run
            && basis["basis"] == n["basis"]
            && [basis, n]
                .iter()
                .all(|v| v["country"] == e.land && v["region"] == e.region && v["generation"] == 1)
            && da(&e.geltung)
            && match e.land.as_str() {
                "DE" => e.norm == "DIN EN 1997-1/NA:2010-12 + DIN 1054:2021-04",
                "AT" => e.norm == "ÖNORM B 1997-1-1:2021-06-01 + ÖNORM B 1997-1-3:2015-08-01",
                _ => false,
            },
        "Land, EC7-Ausgabe oder Generation abweichend",
    )?;
    let req = &doc["request"];
    let (modell, snapshot) = if p.eigen() {
        check(
            quelle.projekt_id.starts_with("struct-local-")
                && quelle.revision == "Lokal"
                && quelle.digest.len() == 71
                && !quelle.beispiel
                && hand.is_none()
                && req.is_null(),
            "Isolierter STRUCT-Bericht erforderlich",
        )?;
        (String::new(), String::new())
    } else {
        let b = &p.bezug;
        let id = text(req, "modelId")?;
        let snap = crate::planauftrag::snapshot(&b.projekt_id, id, &b.revision, &b.digest);
        check(
            hand.is_some()
                && req["appId"] == "struct"
                && req["projectId"] == b.projekt_id
                && req["revisionId"] == b.revision
                && req["snapshotHash"] == snap
                && (p.pfad.is_some() || p.intern())
                && !probe
                && !b.beispiel
                && *b == quelle
                && p.modell.as_ref().is_none_or(|a| a == id),
            "Aktueller STRUCT-Auftrag mit PLAN-Bezug erforderlich",
        )?;
        (id.to_string(), snap)
    };
    let belegung: Vec<_> = e.gruppen.iter().map(|g| (&g.id, &g.knoten)).collect();
    let mut out = Eingabe::neu(p);
    let mut ids = BTreeSet::new();
    let mut knoten = BTreeSet::new();
    check(
        (1..=16).contains(&e.gruppen.len()) && list(pt, "foundations")?.len() == e.gruppen.len(),
        "Gruppenzuordnung prüfen",
    )?;
    for g in &e.gruppen {
        let b = one(pt, "foundations", "id", &g.id)?;
        let mut orig = g.clone();
        orig.stand.clear();
        check(
            ids.insert(&g.id)
                && g.modell
                && g.bindung == run
                && g.stand
                    == hash(&(
                        "EC7-piles-1",
                        run,
                        &e.land,
                        &e.region,
                        &e.norm,
                        &e.geltung,
                        &belegung,
                        orig,
                    ))
                && b["reviewCurrent"] == true
                && b["blockedCases"] == false
                && b["designApproved"] == false
                && list(b, "missing")?.is_empty()
                && list(b, "cases")?.len() == g.faelle.len(),
            "Pfahlgruppe ungeprüft, unvollständig oder veraltet",
        )?;
        let mut k = Kern {
            id: g.id.clone(),
            land: e.land.clone(),
            region: e.region.clone(),
            beleg: format!("{} · {} · {}", e.norm, e.geltung, g.lastbeleg),
            xyz: g.ort.map(|x| 1000. * x),
            masse: g.platte.map(|x| 1000. * x),
            ..Default::default()
        };
        for (&i, a) in &g.knoten {
            check(
                knoten.insert(i)
                    && r["pointsM"][i] == json!(a)
                    && nah(a[2] - g.ort[2], g.platte[2]),
                "Stützenfuß nicht an OK Platte oder bereits zugeordnet",
            )?;
            k.punkte.push(Ort {
                id: format!("K{i}"),
                pfahl: false,
                xy: [(a[0] - g.ort[0]) * 1000., (a[1] - g.ort[1]) * 1000.],
                d: 0.,
            })
        }
        for a in &g.pfaehle {
            k.punkte.push(Ort {
                id: a.id.clone(),
                pfahl: true,
                xy: a.xy.map(|x| 1000. * x),
                d: typ(g, a)?.d * 1000.,
            })
        }
        let mut komb = BTreeSet::new();
        for a in &g.faelle {
            let row = one(b, "cases", "name", &a.name)?;
            if a.geo {
                check(row["kind"] == "ULS_GEO", "GEO-Zuordnung abweichend")?;
                continue;
            }
            let co = one(basis, "combinations", "case", &a.vorlage)?;
            let src = &row["source"];
            let art = text(co, "kind")?;
            check(
                komb.insert(&a.vorlage)
                    && src["referenceCombination"] == *co
                    && src["direct"] == true
                    && row["kind"] == art
                    && src["kind"] == art
                    && a.faktoren.is_empty()
                    && list(src, "contributions")?.len() == g.knoten.len()
                    && list(row, "piles")?.len() == g.pfaehle.len()
                    && nah(
                        num(src, "capWeightKN")?,
                        g.platte.iter().product::<f64>() * g.wichte * a.beton,
                    )
                    && src["centralAdditionalKN"] == json!(a.zusatz),
                "Kombination, Gewicht oder Lastzuordnung abweichend",
            )?;
            let mut f = Fall {
                name: a.vorlage.clone(),
                art: art.into(),
                beleg: format!("{} · {} · {}", a.beleg, a.situation, co["factors"]),
                gewicht: num(src, "capWeightKN")?,
                zusatz: num(src, "centralAdditionalKN")?,
                eta: num(row, "ratio")?,
                ..Default::default()
            };
            let index = list(r, "cases")?
                .iter()
                .position(|v| v == &a.vorlage)
                .ok_or("FEM-Fall fehlt")?;
            let mut sum = [0.; 6];
            for (&i, punkt) in &g.knoten {
                let j = list(r, "supportNodes")?
                    .iter()
                    .position(|v| v == i)
                    .ok_or("FEM-Lager fehlt")?;
                let q = list(src, "contributions")?
                    .iter()
                    .find(|q| q["node"] == i)
                    .ok_or("Lastanteil fehlt")?;
                let a: Kraft = read(&q["reaction"])?;
                check(
                    q["case"] == f.name
                        && q["point"] == json!(punkt)
                        && q["factor"] == 1.
                        && r["results"][index]["lager"][j] == q["reaction"],
                    "Auflagerkraft passt nicht zum FEM-Ergebnis",
                )?;
                let l = a.map(|x| -x);
                let m = moment(diff(*punkt, g.ort), l);
                let mut at = l;
                for j in 0..3 {
                    at[j + 3] += m[j]
                }
                check(
                    gleich(at, read(&q["atCapUnfactored"])?),
                    "Lagerhebel abweichend",
                )?;
                for j in 0..6 {
                    sum[j] += at[j]
                }
                f.last.insert(format!("K{i}"), l);
            }
            check(
                gleich(sum, read(&src["superstructure"])?),
                "Oberbauanteil abweichend",
            )?;
            sum[2] -= f.gewicht + f.zusatz;
            check(
                gleich(sum, read(&src["resultant"])?)
                    && gleich([0.; 6], read(&row["equilibriumResidual"])?),
                "Resultierende abweichend",
            )?;
            let u: Kraft = read(&row["capMotionMAndRad"])?;
            for pf in &g.pfaehle {
                let [x, y] = pf.xy;
                let v = one(row, "piles", "id", &pf.id)?;
                let l: Punkt = read(&v["forceXYZ"])?;
                let kopf = [u[0] - y * u[5], u[1] + x * u[5], u[2] + y * u[3] - x * u[4]];
                let soll: Punkt = read(&v["headDisplacementMm"])?;
                let t = typ(g, pf)?;
                let mut ver = [0., 0., -pf.frei.ok_or("Freie Setzung fehlt")? / 1000.];
                for other in &g.pfaehle {
                    let q = typ(g, other)?;
                    let last: Punkt = read(&one(row, "piles", "id", &other.id)?["forceXYZ"])?;
                    let (ah, az) = if other.id == pf.id {
                        (1., 1.)
                    } else {
                        g.paare
                            .iter()
                            .find(|a| {
                                a.a == pf.id && a.b == other.id || a.b == pf.id && a.a == other.id
                            })
                            .map_or((0., 0.), |a| (a.ah, a.az))
                    };
                    for j in 0..3 {
                        ver[j] += last[j]
                            * if j == 2 {
                                az / (t.kz * q.kz).sqrt()
                            } else {
                                ah / (t.kh * q.kh).sqrt()
                            }
                    }
                }
                check(
                    nah(-l[2], num(v, "headCompression")?)
                        && nah(l[0].hypot(l[1]), num(v, "transverse")?)
                        && len(diff(kopf.map(|a| a * 1000.), soll)) < 1e-5
                        && len(diff(kopf, ver)) < 1e-9,
                    "Pfahlkraft, Setzung oder Interaktion abweichend",
                )?;
                f.setzung = f.setzung.max(soll[2].abs());
                f.last
                    .insert(pf.id.clone(), [-l[0], -l[1], -l[2], 0., 0., 0.]);
            }
            k.faelle.push(f)
        }
        check(
            list(basis, "combinations")?
                .iter()
                .filter(|v| {
                    matches!(
                        v["kind"].as_str(),
                        Some("ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP")
                    )
                })
                .all(|c| komb.iter().any(|a| c["case"] == a.as_str())),
            "Fehlende Kombination",
        )?;
        k.pruefen()?;
        let mut q = Referenz {
            quelle: quelle.clone(),
            modell: modell.clone(),
            snapshot: snapshot.clone(),
            run: run.into(),
            revision: rev.into(),
            pruefwert: g.stand.clone(),
            bericht: format!("sha256:{:x}", Sha256::digest(bytes)),
            probe,
            gruppe: g.clone(),
            ursprung: k.clone(),
            offen: read(&b["open"])?,
            stand: String::new(),
        };
        if r["reviewed"] != true {
            q.offen.push("Gesamtanalyse nicht geprüft".into())
        }
        if b["exceeded"] != false {
            q.offen.push("STRUCT-Grenzwert überschritten".into())
        }
        q.stand = q.key();
        out.liste.push(Platte {
            quelle: Some(q),
            kern: k,
            ..Default::default()
        })
    }
    check(
        serde_json::to_vec_pretty(&out).unwrap().len() < 12 * 1024 * 1024,
        "Projekt zu groß",
    )?;
    Ok(out)
}
fn gleich(a: Kraft, b: Kraft) -> bool {
    a.into_iter().zip(b).all(|(x, y)| nah(x, y))
}
fn typ<'a>(g: &'a Gruppe, p: &Pfahl) -> R<&'a Typ> {
    g.typen
        .iter()
        .find(|t| t.name == p.typ)
        .ok_or_else(|| "Pfahltyp fehlt".into())
}
