use super::*;
pub(super) fn arr(x: &Value) -> R<&Vec<Value>> {
    x.as_array().ok_or_else(|| "STRUCT-Liste fehlt".into())
}
pub(super) fn num(x: &Value) -> R<f64> {
    x.as_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| "STRUCT-Zahlenwert fehlt".into())
}
fn decode<T: serde::de::DeserializeOwned>(v: &Value) -> R<T> {
    serde_json::from_value(v.clone()).map_err(|e| format!("STRUCT · {e}"))
}
pub(super) fn neu(bytes: &[u8], p: &Plan) -> R<Eingabe> {
    check(bytes.len() <= 64 * 1024 * 1024, "Bericht größer als 64 MiB")?;
    let doc: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let hand = doc.pointer("/result/payload");
    let r = hand.unwrap_or(&doc);
    let mut q = json!({});
    for k in [
        "strutTieDesign",
        "designBasis",
        "source",
        "run",
        "analysis",
        "designApproved",
        "cases",
        "supportNodes",
        "syntheticAssumptions",
        "units",
    ] {
        q[k] = r[k].clone()
    }
    q["revision"] = r["system"]["revision"].clone();
    q["norm"] = r["system"]["norm"].clone();
    q["stand"] = r["system"]["bestaetigt"].clone();
    q["request"] = doc["request"].clone();
    if hand.is_some() {
        check(q["request"]["appId"] == "struct", "STRUCT-Auftrag fehlt")?
    }
    q["lager"] = Value::Array(
        arr(&r["results"])?
            .iter()
            .map(|x| x["lager"].clone())
            .collect(),
    );
    check(
        serde_json::to_vec_pretty(&q).unwrap().len() < 12 * 1024 * 1024,
        "Zu viele Daten für den Entwurf. STRUCT-Bericht aufteilen.",
    )?;
    let b = lesen(&q, p)?;
    Ok(Eingabe {
        plan: Some(p.bezug.clone()),
        pruefwert: hash(&(&p.bezug, &q)),
        quelle: q,
        details: b.modelle.iter().map(Detail::neu).collect(),
    })
}
fn sha(s: &str) -> bool {
    s.strip_prefix("sha256:")
        .is_some_and(|x| x.len() == 64 && x.bytes().all(|c| c.is_ascii_hexdigit()))
}
pub(super) fn lesen(q: &Value, p: &Plan) -> R<Basis> {
    let t = &q["strutTieDesign"];
    let run = q["run"].as_str().ok_or("Lauf fehlt")?;
    let b: Basis = decode(&t["input"])?;
    let src: Bezug = decode(&q["source"])?;
    check(t["schema"]=="kionov.strut-tie/1"&&t["run"]==run&&sha(run)&&t["revision"]==q["revision"]&&q["revision"].as_str().is_some_and(da)&&sha(&src.digest)&&t["designApproved"]==false&&q["designApproved"]==false&&q["analysis"]=="linear"&&q["units"]["forces"]=="kN"&&q["units"]["moments"]=="kNm"&&t["units"]=="Knoten und Aussparungen m, Querschnitt und Verankerung mm, Bewehrung mm², Kräfte kN, Momente kNm, Spannungen MPa","STRUCT · Quelle, Lauf, Einheiten oder Schema abweichend")?;
    let pr = &t["planReference"];
    let req = &q["request"];
    if p.eigen() {
        check(
            src.projekt_id.starts_with("struct-local-")
                && src.revision == "Lokal"
                && pr.is_null()
                && req.is_null()
                && !src.beispiel,
            "Nur isolierte lokale STRUCT-Stände ohne PLAN-Auftrag",
        )?;
    } else {
        let id = pr["modelId"]
            .as_str()
            .or(req["modelId"].as_str())
            .ok_or("PLAN-Modell fehlt")?;
        let snap = crate::planauftrag::snapshot(&src.projekt_id, id, &src.revision, &src.digest);
        let passt = |v: &Value| {
            v["projectId"] == src.projekt_id
                && v["modelId"] == id
                && v["revisionId"] == src.revision
                && v["snapshotHash"] == snap
        };
        check(
            !p.bezug.beispiel
                && (p.pfad.is_some() || p.intern())
                && src == p.bezug
                && !b.probe
                && da(id)
                && p.modell.as_ref().is_none_or(|x| x == id)
                && (pr.is_null() || passt(pr) && pr["run"] == run)
                && (req.is_null() || req["appId"] == "struct" && passt(req)),
            "PLAN-Bezug, Teststatus oder Auftrag nicht passend",
        )?;
    }
    let basis = &q["designBasis"];
    for z in [pr, basis, &q["norm"]] {
        if !z.is_null() {
            check(
                z["generation"] == 1 && z["country"] == b.land && z["region"] == b.region,
                "Land, Region oder Generation abweichend",
            )?
        }
    }
    let de = b.land == "DE";
    let r = &b.regeln;
    check(
        da(&b.region)
            && da(&b.beleg)
            && da(&b.geltung)
            && if de {
                b.norm == DE
                    && r.gc == 1.5
                    && r.gs == 1.15
                    && r.acc == 0.85
                    && r.act == 1.
                    && r.nu == [1.25, 1., 0.875]
                    && r.knoten == [1.1, 0.75, 0.75]
                    && r.verbund == 0.7
                    && r.quer == 1.5
                    && r.ohne_spalt == 0.6
                    && !b.beleg.contains("ÖNORM")
            } else {
                b.land == "AT"
                    && b.norm == AT
                    && b.beleg.contains("ÖNORM B 1992-1-1:2018-01-01")
                    && !b.beleg.contains("DIN EN")
                    && (1. ..=2.5).contains(&r.gc)
                    && (1. ..=2.).contains(&r.gs)
                    && (0.5..=1.).contains(&r.acc)
                    && (0.5..=1.).contains(&r.act)
                    && (0.1..=1.).contains(&r.verbund)
                    && (1. ..=2.).contains(&r.quer)
                    && (0. ..=1.).contains(&r.ohne_spalt)
                    && r.knoten
                        .iter()
                        .chain(&r.nu)
                        .all(|x| (0.1..=1.5).contains(x))
            },
        "EC2-Profil, Geltung und nationale Belege prüfen",
    )?;
    check(
        !b.modelle.is_empty()
            && b.modelle.len() <= 64
            && arr(&t["models"])?.len() == b.modelle.len(),
        "Modelle fehlen oder Umfang zu groß",
    )?;
    for (i, m) in b.modelle.iter().enumerate() {
        let v = &t["models"][i];
        let mut a = m.clone();
        a.stand.clear();
        check(
            m.stand
                == hash(&(
                    "EC2-stm-1",
                    run,
                    &b.land,
                    &b.region,
                    &b.norm,
                    &b.geltung,
                    &b.beleg,
                    b.probe,
                    r,
                    a,
                ))
                && v["reviewCurrent"] == true
                && v["designApproved"] == false
                && m.fachlich
                && v["memberId"] == m.bauteil
                && v["name"] == m.name
                && da(&m.name)
                && da(&m.bauteil)
                && !b.modelle[..i].iter().any(|x| x.name == m.name),
            &format!("{} · Bestätigung, Objekt oder Modellstand veraltet", m.name),
        )?;
        check(
            p.eigen() || p.index(&m.bauteil).is_some(),
            "PLAN-Objekt fehlt. Keine automatische Symbolzuordnung.",
        )?;
        check(
            (2..=100).contains(&m.knoten.len())
                && (1..=300).contains(&m.staebe.len())
                && m.oeffnungen.len() <= 32
                && m.oeffnungen.iter().all(|a| a[0] < a[1] && a[2] < a[3])
                && (80. ..=4000.).contains(&m.dicke)
                && (10. ..=150.).contains(&m.deckung)
                && (16. ..=50.).contains(&m.fck)
                && (0.5..=4.).contains(&m.fctk)
                && (400. ..=600.).contains(&m.fyk)
                && (4. ..=64.).contains(&m.korn)
                && (15000. ..=50000.).contains(&m.ecm),
            "Geometrie oder Material außerhalb des STRUCT-Profils",
        )?;
        check(
            m.knoten.iter().all(|k| k.p.iter().all(|v| v.abs() < 1e5))
                && m.oeffnungen.iter().flatten().all(|x| x.abs() < 1e5),
            "Koordinaten außerhalb des Arbeitsbereichs",
        )?;
        for s in &m.staebe {
            check(
                s.a < m.knoten.len()
                    && s.b < m.knoten.len()
                    && len(diff(ort(m, s.b), ort(m, s.a))) > 0.009
                    && if s.zug {
                        (1..=100).contains(&s.anzahl) && (6. ..=32.).contains(&s.d)
                    } else {
                        s.risse < 3 && s.breite.iter().all(|&x| x > 0. && x <= s.ausbreitung)
                    },
                "Stabgeometrie prüfen",
            )?
        }
        let cases = arr(&v["cases"])?;
        let mut erwartet = BTreeSet::new();
        if m.fem {
            check(
                basis["schema"] == "kionov.design-basis/1"
                    && basis["run"] == run
                    && q["norm"]["basis"] == basis["basis"]
                    && q["stand"] == run
                    && q["norm"]["probe"] == q["syntheticAssumptions"]
                    && (q["norm"]["probe"] == false || b.probe)
                    && !m.quellen.is_empty()
                    && m.faelle.is_empty()
                    && nah(len(m.x), 1.)
                    && nah(len(m.y), 1.)
                    && nah(sk(m.x, m.y), 0.),
                "FEM-Lauf, Ebenenachsen oder EN 1990 abweichend",
            )?;
            for a in arr(&basis["combinations"])?
                .iter()
                .filter(|x| x["kind"] == "ULS_STR")
            {
                check(
                    erwartet.insert(a["case"].as_str().ok_or("Fall fehlt")?),
                    "Doppelter STR-Fall",
                )?
            }
        } else {
            for a in &m.faelle {
                check(
                    erwartet.insert(&a.name) && da(&a.beleg) && m.quellen.is_empty(),
                    "Manuelle STR-Quelle prüfen",
                )?
            }
        }
        check(
            !cases.is_empty() && cases.len() <= 512 && cases.len() == erwartet.len(),
            "Alle STR-Fälle erforderlich",
        )?;
        for c in cases {
            let name = c["case"].as_str().ok_or("STR-Name fehlt")?;
            check(
                erwartet.remove(name) && da(name),
                "STR-Fall doppelt oder fremd",
            )?;
            fall(m, c, name, q, r).map_err(|e| format!("{} · {name} · {e}", m.name))?
        }
    }
    Ok(b)
}
fn fall(m: &Modell, c: &Value, name: &str, q: &Value, r: &Regeln) -> R<()> {
    let src = &c["source"];
    let x = &c["check"];
    let n = m.knoten.len();
    if let Some(s) = x["blocked"].as_str() {
        return Err(s.into());
    }
    let mut f = vec![[0.; 2]; n];
    if m.fem {
        let j = src["caseIndex"].as_u64().ok_or("Fallindex fehlt")? as usize;
        let d = &src["combination"];
        check(
            src["manual"] == false
                && q["cases"][j] == name
                && d["case"] == name
                && d["kind"] == "ULS_STR"
                && arr(&q["designBasis"]["combinations"])?.contains(d)
                && arr(&src["contributions"])?.len() == m.quellen.len(),
            "FEM-Fall gemischt",
        )?;
        for (a, v) in m.quellen.iter().zip(arr(&src["contributions"])?) {
            let t = &v["applied"];
            let sign = if a.umkehren { -1. } else { 1. };
            check(
                a.ziel < n
                    && a.paar.is_none_or(|i| i < n && i != a.ziel)
                    && v["sign"] == sign
                    && t["target"] == a.ziel
                    && t["coupleNode"] == json!(a.paar),
                "Lastziel oder Vorzeichen prüfen",
            )?;
            let w: [f64; 6] = decode(&t["signedXYZ"])?;
            if !a.schnitt {
                let l = arr(&q["supportNodes"])?
                    .iter()
                    .position(|x| *x == a.lager)
                    .ok_or("Lager fehlt")?;
                let orig: [f64; 6] = decode(&q["lager"][j][l])?;
                check(
                    v["support"] == a.lager
                        && v["reaction"] == json!(orig)
                        && w == orig.map(|v| sign * v)
                        && t["pointXYZ"] == json!(a.ort),
                    "Auflagerreaktion abweichend",
                )?
            } else {
                let sample = &v["sample"];
                let values: [f64; 6] = decode(&sample["values"])?;
                let ax: [Punkt; 3] = decode(&v["axes"])?;
                check(
                    v["member"] == a.id
                        && nah(num(&sample["xM"])?, a.station)
                        && (sample["side"] == "inside"
                            || sample["side"] == if a.links { "left" } else { "right" })
                        && (0..3)
                            .all(|i| nah(len(ax[i]), 1.) && nah(sk(ax[i], ax[(i + 1) % 3]), 0.))
                        && (0..6).all(|i| {
                            nah(
                                w[i],
                                sign * (0..3)
                                    .map(|k| values[k + 3 * (i / 3)] * ax[k][i % 3])
                                    .sum::<f64>(),
                            )
                        }),
                    "Schnittquelle, Achse oder Seite abweichend",
                )?
            }
            let u = diff(decode(&t["pointXYZ"])?, m.null);
            let normal = std::array::from_fn(|i| {
                m.x[(i + 1) % 3] * m.y[(i + 2) % 3] - m.x[(i + 2) % 3] * m.y[(i + 1) % 3]
            });
            let kraft = [w[0], w[1], w[2]];
            let mom = [w[3], w[4], w[5]];
            let k = [sk(kraft, m.x), sk(kraft, m.y)];
            let pos = m.knoten[a.ziel].p;
            let moment =
                sk(mom, normal) + (sk(u, m.x) - pos[0]) * k[1] - (sk(u, m.y) - pos[1]) * k[0];
            let paar: P = decode(&t["coupleForce"])?;
            check(
                nah(sk(u, normal), 0.)
                    && nah(sk(kraft, normal), 0.)
                    && nah(sk(mom, m.x), 0.)
                    && nah(sk(mom, m.y), 0.)
                    && nah(moment, num(&t["momentAtTarget"])?)
                    && (0..2).all(|j| t["forceUV"][j].as_f64().is_some_and(|x| nah(x, k[j]))),
                "Projektion außerhalb der Ebene",
            )?;
            let mut soll = [0.; 2];
            if let Some(i) = a.paar {
                let b = diff(ort(m, i), ort(m, a.ziel));
                soll = [-b[1], b[0]].map(|x| 1000. * moment * x / sk(b, b));
                for h in 0..2 {
                    f[i][h] += paar[h]
                }
            }
            for h in 0..2 {
                check(nah(paar[h], soll[h]), "Kräftepaar abweichend")?;
                f[a.ziel][h] += k[h] - paar[h]
            }
        }
    } else {
        let a = m
            .faelle
            .iter()
            .find(|a| a.name == name)
            .ok_or("Lastfall fehlt")?;
        check(
            src["manual"] == true
                && src["basis"] == a.beleg
                && src["kind"] == "ULS_STR"
                && !a.lasten.is_empty(),
            "Lastbeleg fehlt",
        )?;
        for l in &a.lasten {
            check(l.ziel < n, "Lastziel fehlt")?;
            for h in 0..2 {
                f[l.ziel][h] += l.f[h]
            }
        }
    }
    let u: Vec<P> = decode(&x["solution"]["u_mm"])?;
    let re: Vec<P> = decode(&x["solution"]["reaktionen"])?;
    check(
        nah(num(&x["fyd"])?, m.fyk / r.gs)
            && nah(num(&x["fcd"])?, m.fck * r.acc / r.gc)
            && arr(&x["members"])?.len() == m.staebe.len()
            && arr(&x["nodes"])?.len() == n
            && re.len() == n
            && u.len() == n
            && c["loads"] == json!(f)
            && x["issues"].is_array()
            && x["open"].is_array(),
        "Lasten, Widerstände oder Knoten unvollständig",
    )?;
    for i in 0..n {
        let node = &x["nodes"][i];
        check(
            node["index"] == i && node["reaction"] == json!(re[i]) && node["load"] == json!(f[i]),
            "Knotenwerte abweichend",
        )?;
        for h in 0..2 {
            check(
                nah(
                    if m.knoten[i].fest[h] {
                        u[i][h]
                    } else {
                        re[i][h]
                    },
                    0.,
                ),
                "Lagerbedingung verletzt",
            )?;
            f[i][h] += re[i][h]
        }
    }
    for (i, s) in m.staebe.iter().enumerate() {
        let v = &x["members"][i];
        let force = num(&v["N"])?;
        let a = diff(ort(m, s.b), ort(m, s.a));
        let d = ein(a);
        let [l, h] = s.breite;
        let ea = if s.zug {
            200000. * s.anzahl as f64 * fl(s.d)
        } else {
            m.ecm
                * m.dicke
                * if (l - h).abs() < 1e-6 {
                    l
                } else {
                    (l - h) / (l / h).ln()
                }
        };
        let delta: f64 = (0..2).map(|j| (u[s.b][j] - u[s.a][j]) * d[j]).sum();
        check(
            v["index"] == i
                && nah(force, num(&x["solution"]["kraefte"][i])?)
                && nah(force, ea * delta / (1000. * len(a))),
            "Stabkraft und Dehnung widersprechen sich",
        )?;
        for j in 0..2 {
            f[s.a][j] += force * d[j];
            f[s.b][j] -= force * d[j]
        }
    }
    check(
        f.iter().flatten().all(|v| v.abs() < 1e-5),
        "Knotengleichgewicht verletzt",
    )
}
