use super::*;
use crate::schnittkraft::Probe;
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
    let pt = &r["prestressDesign"];
    let e: Basis = read(&pt["input"])?;
    let run = text(r, "run")?;
    let basis = &r["designBasis"];
    let norm = &r["system"]["norm"];
    let rev = text(&r["system"], "revision")?;
    let probe = pt["synthetic"].as_bool().ok_or("Teststatus fehlt")?;
    let quelle: Bezug = read(&r["source"])?;
    check(pt["schema"]=="kionov.prestress/1"&&pt["units"]=="x m ab A, Tiefe mm ab OK, Kraft kN, Moment kNm, Spannung MPa (Zug positiv), Dehnung absolut"&&pt["revision"]==rev&&pt["run"]==run&&r["system"]["bestaetigt"]==run&&run.strip_prefix("sha256:").is_some_and(|s|s.len()==64&&s.bytes().all(|c|c.is_ascii_hexdigit()))&&r["analysis"]=="linear"&&pt["designApproved"]==false&&r["designApproved"]==false&&r["release"].is_null()&&r["units"]["forces"]=="kN"&&r["units"]["moments"]=="kNm"&&r["syntheticAssumptions"]==probe&&norm["probe"]==probe,"STRUCT · Lauf, Einheit, Generation oder Bestätigung widersprüchlich")?;
    check(
        basis["schema"] == "kionov.design-basis/1"
            && basis["run"] == run
            && basis["basis"] == norm["basis"]
            && [basis, norm]
                .iter()
                .all(|v| v["country"] == e.land && v["region"] == e.region && v["generation"] == 1)
            && da(&e.quelle)
            && da(&e.geltung)
            && if e.land == "DE" {
                e.norm == DE && e.regeln == Regeln::de() && !e.quelle.contains("ÖNORM")
            } else {
                e.land == "AT"
                    && e.norm == AT
                    && !e.quelle.contains("DIN ")
                    && (1. ..=2.).contains(&e.regeln.gs)
                    && (1. ..=1000.).contains(&e.regeln.deko)
            },
        "Länderprofil, Ausgabe oder nationale Parameter abweichend",
    )?;
    let g = &e.regeln;
    check(
        matches!(g.spannfall.as_str(), "SLS_QP" | "SLS_CHAR" | "SLS_FREQ")
            && g.press
                .into_iter()
                .chain(g.sofort)
                .chain(g.druck)
                .chain([g.spann, g.passiv, g.acc])
                .all(|x| (0.1..=1.).contains(&x))
            && g.sofort[0] <= g.press[0]
            && g.sofort[1] <= g.press[1]
            && (0.5..=1.).contains(&g.streu[0])
            && (1. ..=1.5).contains(&g.streu[1])
            && (1. ..=2.5).contains(&g.gc)
            && g.druck[1] <= g.druck[0],
        "Grenzwerte oder Streuung im STRUCT-Profil widersprüchlich",
    )?;
    let pr = &pt["planReference"];
    let req = &doc["request"];
    let (modell, snapshot) = if p.eigen() {
        check(
            quelle.projekt_id.starts_with("struct-local-")
                && quelle.revision == "Lokal"
                && quelle.digest.len() == 71
                && !quelle.beispiel
                && pr.is_null()
                && hand.is_none()
                && req.is_null(),
            "Nur isolierter STRUCT-Bericht ohne PLAN-Auftrag",
        )?;
        (String::new(), String::new())
    } else {
        let b = &p.bezug;
        let id = if pr.is_null() {
            text(req, "modelId")?
        } else {
            text(pr, "modelId")?
        };
        let snap = crate::planauftrag::snapshot(&b.projekt_id, id, &b.revision, &b.digest);
        let passt = |v: &Value| {
            v["projectId"] == b.projekt_id
                && v["revisionId"] == b.revision
                && v["modelId"] == id
                && v["snapshotHash"] == snap
        };
        check(
            (p.pfad.is_some() || p.intern())
                && !probe
                && !b.beispiel
                && *b == quelle
                && p.modell.as_ref().is_none_or(|a| a == id)
                && (pr.is_null()
                    || passt(pr)
                        && pr["run"] == run
                        && pr["country"] == e.land
                        && pr["region"] == e.region
                        && pr["generation"] == 1)
                && (hand.is_none() && req.is_null() || req["appId"] == "struct" && passt(req)),
            "PLAN-Projekt, Revision, Snapshot oder Modell nicht passend",
        )?;
        (id.to_string(), snap)
    };
    let mut out = Eingabe::neu(p);
    check(
        (1..=16).contains(&e.traeger.len()) && list(pt, "beams")?.len() == e.traeger.len(),
        "Trägeranzahl nicht passend",
    )?;
    let mut ids = BTreeSet::new();
    for t in &e.traeger {
        let id = &t.id;
        let b = one(pt, "beams", "memberId", id)?;
        if let Some(msg) = b["blocked"].as_str() {
            return Err(format!("STRUCT · {id} · {msg}"));
        }
        let mut edit = t.clone();
        edit.stand.clear();
        check(
            ids.insert(id)
                && t.stand
                    == hash(&(
                        "EC2-pt-1", run, &e.land, &e.region, &e.norm, &e.geltung, &e.quelle,
                        &e.regeln, edit,
                    ))
                && t.frei
                && b["reviewCurrent"] == true
                && b["designApproved"] == false
                && b["transferStrengthMet"] == true
                && t.fcm0 >= t.minimum
                && b["transferCase"] == t.uebergabe
                && b["sustainedCase"] == t.dauer,
            "Vorspannungsmodell ungeprüft oder veraltet",
        )?;
        let m = one(r, "memberResults", "memberId", id)?;
        let o = one(r, "objectResults", "objectId", id)?;
        let achse_m: [Punkt; 2] = read(&m["axisM"])?;
        let v = diff(achse_m[1], achse_m[0]);
        let xyz: [Punkt; 3] = read(&m["localAxesXYZ"])?;
        let u = [v[0] / len(v), v[1] / len(v), 0.];
        check(
            len(diff(u, xyz[0])) < 1e-8
                && len(diff([-u[1], u[0], 0.], xyz[1])) < 1e-8
                && len(diff([0., 0., 1.], xyz[2])) < 1e-8,
            "Lokale Achsen oder Oberkante abweichend",
        )?;
        let [breite, h]: P = read(&b["geometryMm"])?;
        let ab: P = read(&m["sectionM"])?;
        check(
            m["projectId"] == quelle.projekt_id
                && m["revisionId"] == quelle.revision
                && m["run"] == run
                && m["designApproved"] == false
                && m["release"].is_null()
                && m["steelSection"].is_null()
                && m["curveM"].is_null()
                && m["offsetM"] == json!([0., 0., 0.])
                && o["role"] == "Tragend"
                && o["sourceRevision"] == quelle.revision
                && o["run"] == run
                && o["barIndices"] == m["elementIndices"]
                && m["elementIndices"] == b["elements"]
                && nah(ab[0] * 1000., breite)
                && nah(ab[1] * 1000., h)
                && nah(len(v), num(b, "lengthM")?)
                && v[2].abs() < 1e-8
                && v[0].abs().min(v[1].abs()) < 1e-8,
            "Stab, Lagerachse, Rolle, Profil oder Bezug abweichend",
        )?;
        for (k, x) in [("modelId", &modell), ("snapshotHash", &snapshot)] {
            check(
                m[k].is_null() || !x.is_empty() && m[k] == *x,
                "Zusätzlicher Modellbezug abweichend",
            )?
        }
        if !p.eigen() {
            let mut bound = r.clone();
            let row = bound["memberResults"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|x| x["memberId"] == *id)
                .unwrap();
            row["modelId"] = json!(modell);
            row["snapshotHash"] = json!(snapshot);
            crate::rechenlauf::Lauf::lesen(&serde_json::to_vec(&bound).unwrap(), p, id, &modell)?;
        }
        let k = Kern {
            press: e.regeln.press,
            id: id.clone(),
            land: e.land.clone(),
            region: e.region.clone(),
            norm: e.norm.clone(),
            beleg: format!("{} · {} · {}", e.geltung, e.quelle, t.lastbeleg),
            system: t.zulassung.clone(),
            beton: t.beton.clone(),
            fck: t.fck,
            fck0: t.fc0,
            fyk: t.fyk,
            gs: e.regeln.gs,
            fpk: t.fpk,
            fp01: t.fp01,
            ap: t.ap,
            rohr: t.rohr,
            rand: t.rand,
            licht: t.licht,
            radius: t.radius,
            anker: t.anker,
            achse: t.achse,
            anker_rand: t.anker_rand,
            b: breite,
            h,
            l: len(v) * 1000.,
            profil: t.profil,
            gruppen: t.gruppen.clone(),
            stahl: t.stahl,
            abstand: t.abstand,
        };
        k.pruefen()?;
        let mut q = Referenz {
            eingabe: t.clone(),
            regeln: e.regeln.clone(),
            quelle: quelle.clone(),
            modell: modell.clone(),
            snapshot: snapshot.clone(),
            run: run.into(),
            systemrevision: rev.into(),
            bericht: format!("sha256:{:x}", Sha256::digest(bytes)),
            ursprung: k.clone(),
            annahme: probe,
            achse_m,
            anker: b["anchorage"].clone(),
            offen: read(&b["open"])?,
            stand: String::new(),
            faelle: vec![],
            stationen: vec![],
        };
        if r["reviewed"] != true {
            q.offen.push("Analyse ungeprüft".into())
        }
        stationen(&mut q, b, t, m, basis, &e.regeln)?;
        q.stand = q.key();
        out.liste.push(Balken {
            quelle: Some(q),
            kern: k,
            ..Default::default()
        })
    }
    check(
        serde_json::to_vec_pretty(&out).unwrap().len() < 12 * 1024 * 1024,
        "Stationsdaten auf kleinere Berichte aufteilen",
    )?;
    Ok(out)
}
fn plausibel(p: &Probe, case: &str, m: &Value) -> R<()> {
    let ss = &m["sectionForces"];
    check(
        ss["schema"] == "kionov.member-sections/1" && ss["convention"] == "positive-x-face",
        "Schnittkonvention fehlt",
    )?;
    let a = list(one(ss, "cases", "case", case)?, "samples")?;
    let from = a
        .iter()
        .find(|v| v["elementIndex"] == p.element_index && v["side"] == "right")
        .ok_or("Elementanfang fehlt")?;
    let to = a
        .iter()
        .find(|v| v["elementIndex"] == p.element_index && v["side"] == "left")
        .ok_or("Elementende fehlt")?;
    let l = num(to, "xM")? - num(from, "xM")?;
    let x = p.x_m - num(from, "xM")?;
    check(
        l > 0.
            && if p.side == "right" {
                nah(x, 0.)
            } else if p.side == "left" {
                nah(x, l)
            } else {
                p.side == "inside" && x > 0. && x < l
            },
        "Station oder Seite abweichend",
    )?;
    let v: [f64; 6] = read(&from["values"])?;
    let w: [f64; 6] = read(&to["values"])?;
    for (dx, s) in [(l, w), (x, p.values)] {
        let f = std::array::from_fn::<_, 3, _>(|j| v[j] + dx * (w[j] - v[j]) / l);
        check(
            [
                f[0],
                f[1],
                f[2],
                v[3],
                v[4] + dx * (v[2] + f[2]) / 2.,
                v[5] - dx * (v[1] + f[1]) / 2.,
            ]
            .iter()
            .zip(s)
            .all(|(&x, y)| nah(x, y))
                && s[1].abs().max(s[3].abs()).max(s[5].abs()) < 1e-6,
            "Schnittgrößen oder Gleichgewicht widersprüchlich",
        )?
    }
    Ok(())
}
fn stationen(
    r: &mut Referenz,
    b: &Value,
    t: &Träger,
    m: &Value,
    basis: &Value,
    g: &Regeln,
) -> R<()> {
    let k = &r.ursprung;
    let mut max = 0f64;
    let mut verletzt = false;
    let anker = list(b, "anchorage")?;
    check(anker.len() == t.gruppen.len(), "Ankeranzahl abweichend")?;
    for (a, q) in anker.iter().zip(&t.gruppen) {
        check(
            a["group"] == q.name
                && a["from"] == if q.von_b { "B" } else { "A" }
                && nah(num(a, "jackKN")?, q.kraft)
                && nah(num(a, "anchorRatio")?, q.kraft / k.anker)
                && num(a, "freeElongationMm")? > q.schlupf.unwrap(),
            "Ankerdaten abweichend",
        )?
    }
    let stations = list(b, "stations")?;
    let mut coords = vec![];
    for a in stations {
        let p: Probe = read(&a["source"])?;
        let qp: Probe = read(&a["sustained"])?;
        plausibel(&p, &t.uebergabe, m)?;
        plausibel(&qp, &t.dauer, m)?;
        let v = &a["calculation"];
        let x = p.x_m * 1000.;
        let [z, neigung] = k.form(x);
        check(
            p.x_m == qp.x_m
                && p.side == qp.side
                && qp.element_index == p.element_index
                && nah(num(v, "xM")?, p.x_m)
                && nah(num(v, "depthMm")?, z)
                && nah(num(v, "slope")?, neigung)
                && list(v, "losses")?.len() == t.gruppen.len()
                && list(v, "stages")?.len() == t.gruppen.len(),
            "Profil, Stufenzahl oder Dauerfall abweichend",
        )?;
        coords.push((p.x_m, p.element_index, p.side.clone()));
        let mut st = Station {
            x,
            z,
            neigung,
            seite: format!("{} E{}", p.seite(), p.element_index),
            p0: num(v, "P0KN")?,
            pmt: num(v, "PmtKN")?,
            eta: num(v, "transferRatio")?,
            gruppen: vec![],
        };
        let mut sum = [0.; 2];
        for (j, q) in t.gruppen.iter().enumerate() {
            let a = &v["losses"][j];
            let s = &v["stages"][j];
            let y = Verlust {
                vor: num(s, "beforeSeatingKN")?,
                nach: num(s, "afterSeatingKN")?,
                reibung: num(a, "frictionKN")?,
                setzen: num(a, "seatKN")?,
                elastisch: num(a, "elasticKN")?,
                kriechen: num(a, "creepMPa")?,
                schwinden: num(a, "shrinkageMPa")?,
                relaxation: num(a, "relaxationMPa")?,
                wirksam: num(a, "effectiveKN")?,
            };
            let anf = num(a, "initialMPa")?;
            let end = num(a, "finalMPa")?;
            let start = if q.von_b { k.l } else { 0. };
            let winkel = (neigung.atan() - k.form(start)[1].atan()).abs();
            let vor = q.kraft
                * (-t.mu
                    * (winkel
                        + t.k.ok_or("Welligkeit fehlt")? * (k.weg(start) - k.weg(x)).abs()
                            / 1000.))
                    .exp();
            check(
                a["group"] == q.name
                    && s["group"] == q.name
                    && nah(num(a, "count")?, q.anzahl())
                    && nah(y.vor, vor)
                    && nah(y.vor + y.reibung, q.kraft)
                    && nah(y.nach + y.setzen, y.vor)
                    && nah(y.nach - y.elastisch, anf * k.ap / 1000.)
                    && nah(end + y.kriechen + y.schwinden + y.relaxation, anf)
                    && nah(end * k.ap / 1000., y.wirksam)
                    && y.wirksam > 0.,
                "Spannstufen oder Verlustbilanz widersprüchlich",
            )?;
            sum[0] += anf * k.ap / 1000. * q.anzahl();
            sum[1] += y.wirksam * q.anzahl();
            st.gruppen.push(y)
        }
        check(
            nah(sum[0], st.p0) && nah(sum[1], st.pmt),
            "Spannkraftbilanz weicht ab",
        )?;
        max = max.max(st.eta);
        r.stationen.push(st)
    }
    let ids: Vec<usize> = read(&b["elements"])?;
    let folge: Vec<_> = coords
        .iter()
        .filter(|x| x.2 == "right")
        .map(|x| x.1)
        .collect();
    check(
        !ids.is_empty()
            && folge == ids
            && coords
                .iter()
                .filter(|x| x.2 == "left")
                .map(|x| x.1)
                .eq(ids.iter().copied())
            && coords.windows(2).all(|p| {
                p[0].0 < p[1].0 || p[0].0 == p[1].0 && p[0].2 == "left" && p[1].2 == "right"
            })
            && nah(coords[0].0, 0.)
            && nah(coords.last().unwrap().0, k.l / 1000.),
        "Stationsfolge oder Grenzwerte unvollständig",
    )?;
    let mut arten = BTreeSet::new();
    for co in list(basis, "combinations")? {
        let art = text(co, "kind")?;
        if !matches!(art, "ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP") {
            continue;
        }
        let name = text(co, "case")?;
        let c = list(b, "cases")?
            .iter()
            .find(|c| c["combination"] == *co)
            .ok_or("Kombination fehlt")?;
        let mut f = Fall {
            name: name.into(),
            art: art.into(),
            faktoren: co["factors"].clone(),
            eta: -1.,
            ..Default::default()
        };
        arten.insert(art);
        let uls = art == "ULS_STR";
        check(
            list(c, "rows")?.len() == coords.len(),
            "Stationslücke im Fall",
        )?;
        for (i, row) in list(c, "rows")?.iter().enumerate() {
            let p: Probe = read(&row["source"])?;
            plausibel(&p, name, m)?;
            check(
                row["station"] == i
                    && coords[i] == (p.x_m, p.element_index, p.side.clone())
                    && list(row, "checks")?.len() == if uls { 1 } else { 3 },
                "Schnittzuordnung oder Streuung fehlt",
            )?;
            let st = &r.stationen[i];
            for (j, z) in list(row, "checks")?.iter().enumerate() {
                let eta = num(z, "ratio")?;
                check(eta >= 0., "Negative Ausnutzung")?;
                if uls {
                    check(
                        nah(num(z, "NRdKN")?, p.values[0])
                            && nah(eta, (p.values[4] / num(z, "MRdKNm")?).abs())
                            && num(z, "residualN")?.abs() <= 0.01,
                        "GZT-Schnitt oder Gleichgewicht abweichend",
                    )?;
                } else {
                    let factor = [g.streu[0], 1., g.streu[1]][j];
                    let [a, b]: P = read(&z["strainPlane"])?;
                    let rad = if k.land == "DE" {
                        g.deko.max(k.h / 10.)
                    } else {
                        g.deko
                    } + k.rohr / 2. * st.neigung.hypot(1.);
                    let mut min = f64::INFINITY;
                    for (h, rand) in [(st.z - rad).max(0.), (st.z + rad).min(k.h)]
                        .into_iter()
                        .enumerate()
                    {
                        let druck = -t.ec * (a + b * (rand - k.h / 2.));
                        check(
                            z["zoneMm"][h].as_f64().is_some_and(|x| nah(x, rand))
                                && z["zoneCompressionMPa"][h]
                                    .as_f64()
                                    .is_some_and(|x| nah(x, druck)),
                            "Dekompressionszone oder Druckwert manipuliert",
                        )?;
                        min = min.min(druck);
                        if druck < 0. && f.deko.as_ref().is_none_or(|a| druck < a.druck) {
                            f.deko = Some(Kritisch {
                                x: st.x,
                                seite: st.seite.clone(),
                                faktor: factor,
                                rand,
                                druck,
                            })
                        }
                    }
                    check(
                        z["decompressed"] == (min < 0.) && nah(num(z, "r")?, factor),
                        "Dekompressionsstatus oder Faktor falsch",
                    )?;
                    if min < 0. {
                        verletzt = true;
                        f.anzahl += 1
                    }
                }
                if eta > f.eta {
                    f.eta = eta;
                    f.x = st.x;
                    f.seite = st.seite.clone()
                }
            }
        }
        max = max.max(f.eta);
        r.faelle.push(f)
    }
    check(
        arten.len() == 4
            && r.faelle.len() == list(b, "cases")?.len()
            && r.faelle
                .iter()
                .any(|f| f.name == t.dauer && f.art == "SLS_QP")
            && nah(max, num(b, "maxRatio")?)
            && b["decompressionViolation"] == verletzt
            && b["exceeded"] == (verletzt || max > 1.),
        "Fälle oder Nachweisstatus nicht vollständig",
    )?;
    if max > 1. {
        r.offen
            .push(format!("STRUCT · Ausnutzung {max:.4} überschritten"))
    }
    Ok(())
}
