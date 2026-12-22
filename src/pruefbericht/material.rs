use super::*;

pub(super) fn abschnitt(d: &V, out: &mut String) -> R<()> {
    let q = &d["materialSchedule"];
    if q.is_null() {
        return Ok(());
    }
    if q["run"] != d["run"] || q["designApproved"] != false {
        return Err("Nachweisplan gehört zu einem anderen Gebäudelauf.".into());
    }
    titel(
        out,
        "nachweisplan",
        "Nachweisplan · Bauteile und Kombinationen",
    );
    let _ = write!(
        out,
        "<p>{}<br>Stand {} · Revision {}<br>{}</p>",
        txt(&q["scope"]),
        txt(&q["basis"]),
        txt(&q["revision"]),
        txt(&q["counts"])
    );
    for x in seq(&q["globalOpen"]).iter().chain(seq(&q["detached"])) {
        let _ = write!(out, "<p><b>Offen</b> · {}</p>", txt(x));
    }
    tabelle(out,"Bauteil · Geschoss|Material · Modell|Fachaufgabe · Beleg|Anteil im Gebäude|Zuordnung|Numerik und offene Punkte");
    for t in seq(&q["members"]) {
        let v = &q["assignments"][t["memberId"].as_str().unwrap_or_default()];
        zeile(
            out,
            &[
                format!("{} · {}", txt(&t["memberId"]), txt(&t["storey"])),
                format!("{} · {}", txt(&t["material"]), txt(&t["geometry"])),
                format!(
                    "{}<br>{} · {}",
                    txt(&v["aufgabe"]),
                    txt(&v["quelle"]),
                    txt(&v["bearbeiter"])
                ),
                format!(
                    "{} Elemente<br>{}",
                    txt(&t["elements"]),
                    txt(&t["responseFamilies"])
                ),
                format!(
                    "{}<br>Umfang bestätigt · {}",
                    txt(&t["state"]),
                    txt(&t["assignmentCurrent"])
                ),
                ["meshOpen", "open", "conflicts"]
                    .iter()
                    .filter_map(|k| (!seq(&t[*k]).is_empty()).then(|| txt(&t[*k])))
                    .collect::<Vec<_>>()
                    .join("<br>"),
            ],
        );
    }
    ende(out);
    for t in seq(&q["members"])
        .iter()
        .filter(|v| !seq(&v["checks"]).is_empty())
    {
        let _ = write!(
            out,
            "<h3>{} · {}</h3>",
            txt(&t["memberId"]),
            txt(&t["material"])
        );
        tabelle(out,"Verfahren · Quelle|Ergebnis|Maßgebende Kombination|Belegte Fälle · fehlende Fälle|Hinweise");
        for x in seq(&t["checks"]) {
            zeile(
                out,
                &[
                    format!(
                        "{}<br>{} [{}]",
                        txt(&x["title"]),
                        txt(&x["source"]),
                        txt(&x["index"])
                    ),
                    txt(&x["label"]),
                    format!(
                        "{} · {}<br>{}",
                        txt(&x["case"]),
                        txt(&x["kind"]),
                        txt(&x["factors"])
                    ),
                    format!(
                        "{} einzeln aufgeführt<br>Offen · {}",
                        seq(&x["recordedCases"]).len(),
                        txt(&x["missingCases"])
                    ),
                    txt(&x["notes"]),
                ],
            );
        }
        ende(out);
        begrenzen(out)?;
    }
    for f in seq(&d["reinforcedSurfaceDesign"]["members"]) {
        let _=write!(out,"<h3>Flächenbewehrung · {}</h3><p>{} · {}<br>Stationen {} · Anzahl Beanstandungen {}<br>Maximaler Bedarf {} mm²/m · vorhanden {} mm²/m<br>Gesperrt oder offen · {} {} {}</p>",txt(&f["memberId"]),txt(&f["country"]),txt(&f["region"]),txt(&f["stations"]),txt(&f["failureCount"]),txt(&f["maxRequired"]),txt(&f["provided"]),txt(&f["blocked"]),txt(&f["fieldFailures"]),txt(&f["issues"]));
        tabelle(
            out,
            "Kriterium|Kombination|Element|N, M, Q je m in Verlegeachsen|Verhältnis",
        );
        for x in seq(&f["peaks"]) {
            zeile(
                out,
                &["criterion", "case", "element", "actions", "ratio"].map(|k| txt(&x[k])),
            );
        }
        ende(out);
    }
    let mut mit_querweg = false;
    querwege(d, |id, fall, zeit, r| {
        if !mit_querweg {
            titel(
                out,
                "querweg",
                "Stahl und Holz · gemeinsame Querverschiebung",
            );
            out.push_str("<p>Lokale y- und z-Komponente jeweils am selben Ort. Der größte Betrag und der größte Quotient der Projektvorgabe können an unterschiedlichen Stellen auftreten. Grenzachsen in mm. Δ FEM betrifft nur den elastischen Biegeanteil.</p>");
            tabelle(out,"Stab · Feld m|Fall · Zeit · Bezug|Größter Betrag mm · x m|y und z dort mm|Grenzen y und z · Beleg|Größtes Verhältnis · x m|y und z dort mm|Δ FEM mm");
            mit_querweg = true;
        }
        let b = &r["betrag"];
        let q = &r["massgebend"];
        zeile(
            out,
            &[
                format!("{} · {}", txt(id), txt(&fall["feld_m"])),
                format!(
                    "{} · {}<br>{zeit} · {}",
                    txt(&fall["fall"]),
                    txt(&fall["qp"]),
                    txt(&fall["bezug"])
                ),
                format!("{} · {}", txt(&b["betrag_mm"]), txt(&b["ort_m"])),
                txt(&b["yz_mm"]),
                format!("{}<br>{}", txt(&r["grenzen_mm"]), txt(&r["ziel"]["beleg"])),
                format!("{} · {}", txt(&q["eta"]), txt(&q["ort_m"])),
                txt(&q["yz_mm"]),
                r["abgleich_mm"]
                    .as_f64()
                    .map(|x| format!("{x:.4e}"))
                    .unwrap_or_default(),
            ],
        );
        begrenzen(out)
    })?;
    if mit_querweg {
        ende(out);
    }
    let mut mit_wand = false;
    wandufer(d, |art, w, fall, h, bezug| {
        if !mit_wand {
            titel(out, "wandufer", "Wandabschnitte · Feld und Gleichgewicht");
            let _=write!(out,"<p>{} Größen in kN und kNm in der Reihenfolge Nv, Vh, Qv, Mv, Mt, Mplane. Differenz = Feld − Bilanz. Die EC6-Rechnung führt die Druckkraft mit umgekehrtem Vorzeichen.</p>",crate::bauwerkslauf::schnitte::wandufer::METHODE);
            tabelle(out,"Verfahren · Wand · Abschnitt|Fall · Höhe ab Bezug [m]|Seite · Mitte XYZ [m]|Feldintegral|Knoten · Lastkorrektur|Bilanz · Differenz|Vorgaben · Klärung");
            mit_wand = true;
        }
        let a = &h["control"];
        zeile(
            out,
            &[
                format!(
                    "{} · {}<br>{} {}",
                    art,
                    txt(&w["memberId"]),
                    txt(&w["id"]),
                    txt(&w["section"])
                ),
                format!("{} · {}", txt(fall), txt(&h["heightM"])),
                format!(
                    "{}<br>{}",
                    if h["above"] == true {
                        "oberhalb"
                    } else {
                        "unterhalb"
                    },
                    txt(&bezug["referenceM"])
                ),
                txt(&a["raw"]),
                format!("{}<br>{}", txt(&a["nodal"]), txt(&a["correction"])),
                format!("{}<br>{}", txt(&a["balanced"]), txt(&a["difference"])),
                format!("{}<br>{}", txt(&a["targets"]), txt(&a["open"])),
            ],
        );
        begrenzen(out)
    })?;
    if mit_wand {
        ende(out);
    }
    let g = &d["plateSettlement"];
    if !g.is_null() {
        titel(out, "setzungslinien", "Sohldruck und Setzungslinien");
        let _ = write!(out, "<p>{}<br>{}</p>", txt(&g["method"]), txt(&g["scope"]));
        for z in seq(&g["lines"]) {
            let t = &z["input"];
            let _=write!(out,"<h3>{} · {}</h3><p>A {} m · B {} m · {}<br>{} · {}<br>Vorgaben {} · {}<br>Bestätigt {} · Überschreitung {} · {} {}</p>",txt(&z["memberId"]),txt(&t["name"]),txt(&t["a"]),txt(&t["b"]),txt(&t["familie"]),txt(&t["beleg"]),txt(&t["bearbeiter"]),txt(&g["criteria"]),txt(&t["grenzen"]),txt(&z["confirmed"]),txt(&z["exceeded"]),txt(&z["open"]),txt(&z["warnings"]));
            tabelle(out,"Kombination · Faktoren|Δs mm|θ mrad|f mm · x m|β mrad|GZG-Verhältnisse|p max kPa · Knoten|GEO-Vergleich");
            for f in seq(&z["cases"]) {
                let a = &f["profile"];
                let i = a["sagAt"].as_u64().unwrap_or_default() as usize;
                zeile(
                    out,
                    &[
                        format!(
                            "{} · {}<br>{}",
                            txt(&f["case"]),
                            txt(&f["family"]),
                            txt(&f["factors"])
                        ),
                        txt(&a["deltaMm"]),
                        txt(&a["tiltMrad"]),
                        format!(
                            "{} · {}",
                            txt(&a["sagMm"]),
                            txt(&z["stations"][i]["distanceM"])
                        ),
                        txt(&a["criticalSlopeMrad"]),
                        txt(&f["ratios"]),
                        format!("{} · K{}", txt(&f["maxPressureKPa"]), txt(&f["node"])),
                        format!(
                            "{} · {}",
                            txt(&f["pressureRatio"]),
                            txt(&f["pressureCheck"])
                        ),
                    ],
                );
            }
            ende(out);
            begrenzen(out)?;
        }
    }
    begrenzen(out)
}

pub(super) fn querwege(d: &V, mut zeile: impl FnMut(&V, &V, &str, &V) -> R<()>) -> R<()> {
    for (fach, liste) in [("steelDesign", "gebrauch"), ("timberDesign", "gzg")] {
        for t in seq(&d[fach]["members"]) {
            for f in seq(&t["result"][liste]) {
                if f["quer"].is_null() {
                    continue;
                }
                if fach == "steelDesign" {
                    zeile(
                        &t["memberId"],
                        f,
                        f["familie"].as_str().unwrap_or_default(),
                        &f["quer"],
                    )?;
                } else {
                    if seq(&f["quer"]).len() != 3 {
                        return Err("Querwege für Anfang, Ende und Netto unvollständig.".into());
                    }
                    for (stufe, q) in ["Anfang", "Ende", "Netto"].into_iter().zip(seq(&f["quer"])) {
                        zeile(&t["memberId"], f, stufe, q)?;
                    }
                }
            }
        }
    }
    Ok(())
}
pub(super) fn wandufer(d: &V, mut zeile: impl FnMut(&str, &V, &V, &V, &V) -> R<()>) -> R<()> {
    for (art, feld) in [("EC2", "concreteWallDesign"), ("EC6", "masonryDesign")] {
        for w in seq(&d[feld]["walls"]) {
            for f in seq(&w["cases"]) {
                let (fall, liste, bezuege) = if art == "EC2" {
                    (
                        &f["combination"]["case"],
                        &f["sectionControl"],
                        &w["sectionReference"]["sections"],
                    )
                } else {
                    (
                        &f["case"],
                        &f["source"]["sectionControl"],
                        &w["mesh"]["references"],
                    )
                };
                if liste.is_null() {
                    continue;
                }
                if seq(liste).len() != seq(bezuege).len() {
                    return Err("Unvollständige Wandabschnittsbezüge.".into());
                }
                for (u, r) in seq(liste).iter().zip(seq(bezuege)) {
                    zeile(art, w, fall, u, r)?;
                }
            }
        }
    }
    Ok(())
}
