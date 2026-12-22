use super::*;

fn bindung(d: &V, k: &V) -> R<()> {
    if k["run"] != d["run"] || !d["run"].is_string() {
        return Err("Bauwerksnachweis und Rechenstand stimmen nicht überein.".into());
    }
    Ok(())
}
fn felder(out: &mut String, d: &V, f: &[(&str, &str)]) {
    for (name, k) in f {
        zeile(out, &[esc(name), txt(&d[*k])]);
    }
}
pub(super) fn referenz(d: &V, out: &mut String) -> R<()> {
    schwingungen(d, out)?;
    let b = &d["referenceComparison"];
    if b.is_null() {
        return Ok(());
    }
    bindung(d, b)?;
    titel(out, "referenzen", "Vergleich mit Berechnung oder Messung");
    let _ = write!(
        out,
        "<p>{} {}</p><p>{}</p>",
        txt(&b["difference"]),
        txt(&b["scope"]),
        txt(&b["open"])
    );
    tabelle(out, "Erfasster Umfang|Kennungen");
    felder(
        out,
        b,
        &[
            ("Verglichene Fälle", "comparedCases"),
            (
                "Zugeordnete Fremdrechnung mit Grenze",
                "casesWithMappedExternalCalculationAndLimit",
            ),
            ("Fälle ohne Vergleich", "uncomparedCases"),
            (
                "Bauteile ohne örtlichen Vergleich",
                "membersWithoutLocalSample",
            ),
        ],
    );
    ende(out);
    for a in seq(&b["series"]) {
        let s = &a["input"];
        let q = &a["comparison"];
        let _ = write!(out, "<h3>{} · {}</h3>", txt(&s["name"]), txt(&s["art"]));
        tabelle(out, "Vergleich|Quelle und Verfahren");
        felder(
            out,
            s,
            &[
                ("Urheber", "urheber"),
                ("Dokument", "dokument"),
                ("Verfahren", "verfahren"),
                ("Grenzen der Vergleichbarkeit", "abgrenzung"),
                ("Toleranzgrundlage", "grundlage"),
                ("Bezugsstand", "stand"),
                ("Umbindungen", "wechsel"),
            ],
        );
        felder(
            out,
            q,
            &[
                ("Zuordnung bestätigt", "reviewedMapping"),
                ("Verglichen", "compared"),
                ("Überschritten", "exceeded"),
                ("Ohne Toleranz", "withoutLimit"),
                ("Offen", "open"),
            ],
        );
        ende(out);
        tabelle(
            out,
            "Kennung und Fall|Bezugsort und Größe|Bezug|STRUCT|Differenz|Abw. [%]|Grenze|Ergebnis",
        );
        for (i, p) in seq(&s["punkte"]).iter().enumerate() {
            let r = &q["rows"][i];
            let t = &r["sample"];
            let state = if r["within"] == true {
                "innerhalb"
            } else if r["within"] == false {
                "überschritten"
            } else {
                "offen"
            };
            let pos = if t["pointM"].is_array() {
                txt(&t["pointM"])
            } else {
                txt(&p["punkt_m"])
            };
            zeile(
                out,
                &[
                    format!(
                        "{} · {}<br>{}",
                        txt(&p["zeichen"]),
                        txt(&p["fall"]),
                        txt(&p["fundstelle"])
                    ),
                    format!(
                        "{} · {}<br>{} · P {} m<br>{} [{}]",
                        txt(&p["ort"]),
                        txt(&p["name"]),
                        txt(&t["location"]),
                        pos,
                        txt(&p["komponente"]),
                        txt(&p["einheit"])
                    ),
                    txt(&p["wert"]),
                    txt(&t["value"]),
                    txt(&r["difference"]),
                    txt(&r["deviationPercent"]),
                    txt(&r["tolerance"]),
                    format!("{state} {}", txt(&r["open"])),
                ],
            );
            begrenzen(out)?;
        }
        ende(out);
        tabelle(out,"Messstelle|Achsen x/y/z in XYZ, Lagerpunkte in m|Vollständiger Vektor des verglichenen Zustands");
        for (i, p) in seq(&s["punkte"]).iter().enumerate() {
            let r = &q["rows"][i];
            zeile(
                out,
                &[
                    txt(&p["zeichen"]),
                    format!("{} {}", txt(&p["achsen"]), txt(&p["lager_m"])),
                    txt(&r["sample"]["components"]),
                ],
            );
            begrenzen(out)?;
        }
        ende(out);
    }
    Ok(())
}
pub(super) fn system(d: &V, out: &mut String) -> R<()> {
    let v = &d["loadPaths"];
    if v.is_null() {
        return Ok(());
    }
    bindung(d, v)?;
    titel(out, "nachvollzug", "Herleitung des Systems und Lastwege");
    let q = &d["structureDerivation"];
    if q.is_object() {
        let _=write!(out,"<p>{} Quellstand aktuell {} · Zuordnungen aktuell {} · Herleitung unverändert {} · abgeleitete Lasten vorhanden {}</p>",txt(&q["method"]),txt(&q["sourceCurrent"]),txt(&q["assignmentsCurrent"]),txt(&q["acceptedSystemCurrent"]),txt(&q["assignedLoadsPresent"]));
        tabelle(out, "PLAN-Objekt|Regel und Entscheidung|Geometrie aktuell");
        for z in seq(&q["assignments"]) {
            zeile(
                out,
                &[
                    txt(&z["object"]),
                    txt(&z["assignment"]),
                    txt(&z["geometryCurrent"]),
                ],
            );
            begrenzen(out)?;
        }
        ende(out);
        if let Some(m) = q["acceptedSystem"].as_object() {
            tabelle(out, "Übernommenes Konzept|Eingabe");
            for (k, v) in m {
                zeile(out, &[esc(k), txt(v)]);
                begrenzen(out)?;
            }
            ende(out);
        }
    }
    let top = &v["topology"];
    let _=write!(out,"<p>{}</p><p>Knotenbilanz vorhanden {} · offen {} · maximaler Rest je Komponente {}</p><p>{}</p>",txt(&v["convention"]),txt(&v["balanceAvailable"]),txt(&v["unbalanced"]),txt(&v["maxNodalResidual"]),txt(&v["limitations"]));
    tabelle(
        out,
        "Teilnetz|Bauteile|Knoten|Lager|Rang der Starrkörperbindung|Bedingter Halt",
    );
    for (i, u) in seq(&top["components"]).iter().enumerate() {
        zeile(
            out,
            &[
                (i + 1).to_string(),
                txt(&u["members"]),
                txt(&u["nodes"]),
                txt(&u["supports"]),
                txt(&u["restraintRank"]),
                txt(&u["conditionalSupports"]),
            ],
        );
    }
    ende(out);
    tabelle(out, "Bauteil|Möglicher Weg in X|Y|Z");
    if let Some(r) = top["routes"].as_object() {
        for (id, a) in r {
            let pfad = |i: usize| {
                let p = &a[i];
                if p.is_null() {
                    "offen".into()
                } else {
                    format!(
                        "K{} → K{} · {} m · {} Schritte",
                        txt(&p["start"]),
                        txt(&p["end"]),
                        txt(&p["lengthM"]),
                        txt(&p["steps"])
                    )
                }
            };
            zeile(out, &[esc(id), pfad(0), pfad(1), pfad(2)]);
            begrenzen(out)?;
        }
    }
    ende(out);
    let joint = seq(&top["joints"]);
    let _=write!(out,"<p>{} Anschlüsse · {} punktförmige Schalenanschlüsse · {} freie Enden. Bei einem verteilten Übergang sind die tatsächlichen Kanten und aufgebrachten Lasten zu prüfen. Die Tabelle nennt je Anschluss die Fälle mit dem größten einzelnen Kraft- und Momentenrest. Vollständige Anschlussvektoren stehen in den Rechendaten.</p>",joint.len(),txt(&top["pointShellJoints"]),txt(&top["singleEnds"]));
    tabelle(out,"Anschluss|P [m] · Bauteile|Knoten / Kanten|Größter Kraftrest|Größter Momentenrest|Prüfpunkte");
    for (i, j) in joint.iter().enumerate() {
        let spitze = |a: usize| {
            let mut max: Option<(f64, &V)> = None;
            for x in seq(&j["cases"]) {
                for y in seq(&x["maxNodalResidual"])
                    .iter()
                    .skip(a)
                    .take(3)
                    .filter_map(V::as_f64)
                {
                    if max.is_none_or(|(w, _)| w < y.abs()) {
                        max = Some((y.abs(), &x["case"]))
                    }
                }
            }
            max.map_or("offen".into(), |(w, c)| format!("{} · {}", txt(c), dez(w)))
        };
        let mut warn = Vec::new();
        if j["pointOnlyShellJoint"] == true {
            warn.push("Punktkontakt")
        }
        if j["pointLoad"] == true {
            warn.push("Einzellast")
        }
        if j["freeEnd"] == true {
            warn.push("freies Ende")
        }
        if seq(&j["cases"]).iter().any(|t| t["balanced"] != true) {
            warn.push("Bilanz offen")
        }
        zeile(
            out,
            &[
                i.to_string(),
                format!("{}<br>{}", txt(&j["pointM"]), txt(&j["members"])),
                format!("{} / {}", seq(&j["nodes"]).len(), seq(&j["edges"]).len()),
                spitze(0),
                spitze(3),
                warn.join(" · "),
            ],
        );
        begrenzen(out)?;
    }
    ende(out);
    Ok(())
}

pub(super) fn lasten(d: &V, out: &mut String) -> R<()> {
    let b = &d["loadManager"]["verification"];
    if b.is_null() {
        return Ok(());
    }
    bindung(d, b)?;
    titel(out, "lastbelege", "Von der Einwirkung zum Lastvektor");
    let _ = write!(
        out,
        "<p>{} Komponenten in der Reihenfolge Fx, Fy, Fz, Mx, My, Mz.</p>",
        txt(&b["reference"])
    );
    let muster = seq(&d["loadManager"]["areaPatterns"]);
    if !muster.is_empty() {
        tabelle(
            out,
            "Nutzung|Gruppe · Belegung|Beleg|Raum und Geschoss|Basisfall|Aktuell",
        );
        for a in muster {
            for p in seq(&a["rooms"]) {
                zeile(
                    out,
                    &[
                        txt(&a["category"]),
                        format!(
                            "{} · {}",
                            txt(&a["input"]["gruppe"]),
                            txt(&a["input"]["muster"])
                        ),
                        txt(&a["input"]["beleg"]),
                        format!("{} · {}", txt(&p["room"]), txt(&p["storey"])),
                        txt(&p["case"]),
                        txt(&a["current"]),
                    ],
                );
            }
        }
        ende(out);
    }
    tabelle(
        out,
        "Index|Fall|Herkunft|Empfänger|Geschoss|Art|Resultierende um den Ursprung",
    );
    for r in seq(&b["rows"]) {
        zeile(
            out,
            &[
                txt(&r["index"]),
                txt(&r["case"]),
                txt(&r["source"]),
                txt(&r["recipient"]),
                txt(&r["storey"]),
                txt(&r["kind"]),
                txt(&r["actions"]),
            ],
        );
        begrenzen(out)?;
    }
    ende(out);
    tabelle(out,"Fall|Führend|Aus Eingaben|Zusätzliche Generatoren im Basisfall|Δ Netz|Δ bei Aufbringung|II. Ordnung|Gleichgewichtsrest");
    for r in seq(&b["cases"]) {
        zeile(
            out,
            &[
                txt(&r["case"]),
                txt(&r["leadingGroup"]),
                txt(&r["expected"]),
                txt(&r["extraBasisActions"]),
                txt(&r["inputDifference"]),
                txt(&r["appliedDifference"]),
                txt(&r["secondOrder"]),
                txt(&r["residual"]),
            ],
        );
    }
    ende(out);
    tabelle(out,"Fall|Größte Differenz der Knotenansätze je Komponente|Größte Differenz je Streckenlastrichtung");
    for r in seq(&b["cases"]) {
        zeile(
            out,
            &[
                txt(&r["case"]),
                txt(&r["maxNodalInputError"]),
                txt(&r["maxLineInputError"]),
            ],
        );
    }
    ende(out);
    let w = &d["weatherActions"];
    if w.is_object() {
        bindung(d, w)?;
        let _ = write!(
            out,
            "<h3>Gebäudehülle und Wetterfälle</h3><p>{}</p>",
            txt(&w["input"]["umfang"])
        );
        for k in ["wind", "schnee"] {
            let z = &w["input"][k];
            if z["quelle"].as_str().is_some_and(|x| !x.is_empty()) {
                let _ = write!(
                    out,
                    "<p>{k} · {} · {} · {}</p>",
                    txt(&z["ausgabe"]),
                    txt(&z["abschnitt"]),
                    txt(&z["quelle"])
                );
            }
        }
        tabelle(
            out,
            "Lastbild|Ansatz|Winkel und Luv / Lee / Seite|Zweiter Innendruck|Beleg und Ausschlüsse",
        );
        for p in seq(&w["input"]["bilder"]) {
            zeile(
                out,
                &[
                    txt(&p["fall"]),
                    txt(&p["last"]),
                    format!(
                        "{} · {} / {} / {}",
                        txt(&p["winkel"]),
                        txt(&p["luv"]),
                        txt(&p["lee"]),
                        txt(&p["seite"])
                    ),
                    txt(&p["innen"]),
                    format!("{} · {}", txt(&p["beleg"]), txt(&p["ausschluss"])),
                ],
            );
        }
        ende(out);
        tabelle(out, "Fall|Geometrisch|Im Netz|Δ Netz − Geometrie");
        if let Some(a) = w["meshAudit"].as_object() {
            for (f, z) in a {
                zeile(
                    out,
                    &[
                        esc(f),
                        txt(&z["expected"]),
                        txt(&z["applied"]),
                        txt(&z["difference"]),
                    ],
                );
            }
        }
        ende(out);
        tabelle(
            out,
            "Fall|Bauteil|Lasteinleitung|Öffnung · Randlasten|Wirkung|Begründung",
        );
        if let Some(a) = w["derivation"]["cases"].as_object() {
            for (f, c) in a {
                if let Some(m) = c["members"].as_object() {
                    for (id, z) in m {
                        let loch = seq(&z["openings"])
                            .iter()
                            .map(|g| {
                                format!(
                                    "{} · {} · Δ {}",
                                    txt(&g["opening"]),
                                    txt(&g["bearing"]),
                                    txt(&g["difference"])
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("<br>");
                        zeile(
                            out,
                            &[
                                esc(f),
                                esc(id),
                                if z["excluded"] == true {
                                    "ausgelassen".into()
                                } else {
                                    txt(&z["application"])
                                },
                                loch,
                                txt(&z["forceMoment"]),
                                format!(
                                    "{} · {}",
                                    txt(&w["input"]["empfaenger"][id]["begruendung"]),
                                    txt(&z["reason"])
                                ),
                            ],
                        );
                        begrenzen(out)?;
                    }
                }
            }
        }
        ende(out);
    }
    for (tag, art) in [
        ("seismicDesign", "Spektrum"),
        ("seismicLateral", "Ersatzkräfte"),
    ] {
        let quellen = seq(&d[tag][if tag == "seismicDesign" {
            "massSources"
        } else {
            "sources"
        }]);
        if quellen.is_empty() {
            continue;
        }
        let _ = write!(out, "<h3>Massenherkunft · {art}</h3>");
        tabelle(
            out,
            "Basisfall · ψ₂|Ebene · z [m]|Gewicht [kN]|Schwere [kN]|φ|ψE|Masse [t]|Fest|Beleg",
        );
        for c in quellen {
            if c["excluded"] == true {
                zeile(
                    out,
                    &[
                        txt(&c["case"]),
                        "ausgenommen".into(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        txt(&c["reason"]),
                    ],
                );
            }
            for z in seq(&c["levels"]) {
                zeile(
                    out,
                    &[
                        format!("{} · {}", txt(&c["case"]), txt(&c["psi2"])),
                        format!("{} · {}", txt(&z["level"]), txt(&z["elevationM"])),
                        txt(&z["weightKn"]),
                        txt(&z["staticGravityKn"]),
                        txt(&z["phi"]),
                        txt(&z["psiE"]),
                        txt(&z["massT"]),
                        txt(&z["fixed"]),
                        format!("{} · {}", txt(&c["reason"]), txt(&z["reason"])),
                    ],
                );
            }
        }
        ende(out);
    }
    begrenzen(out)
}

fn schwingungen(d: &V, out: &mut String) -> R<()> {
    let b = &d["modalComparison"];
    if b.is_null() {
        return Ok(());
    }
    bindung(d, b)?;
    let v = &b["input"];
    titel(out, "messformen", "Schwingungsvergleich");
    let _ = write!(
        out,
        "<p>{} {}</p><p>{} {}</p>",
        txt(&b["method"]),
        txt(&b["block"]),
        txt(&v["quelle"]),
        txt(&v["vereinfachung"])
    );
    if v["relativ"] == true {
        out.push_str(
            "<p>Relative Gewichte. Absolute Frequenzen im Modell sind nicht bestimmt.</p>",
        );
    }
    let _=write!(out,"<p>{} Gesamt-Schwerpunkt {} m. Drehbeteiligung bezüglich der senkrechten Achse durch den Gesamt-Schwerpunkt. Die Vertikalkomponente der effektiven Masse ist bei rein horizontalem Ansatz unbesetzt.</p>",txt(&b["inertia"]),txt(&b["centerM"]));
    tabelle(
        out,
        "Schwerpunkt XYZ [m]|Anteil|Masse [t]|Jz um Ebenenschwerpunkt [t m²]|i² [m²]",
    );
    for z in seq(&b["levels"]) {
        zeile(
            out,
            &[
                txt(&z["centerM"]),
                txt(&z["fraction"]),
                txt(&z["massT"]),
                txt(&z["polarTm2"]),
                txt(&z["meanSquareRadiusM2"]),
            ],
        );
    }
    ende(out);
    if !seq(&b["open"]).is_empty() {
        let _ = write!(out, "<p>Offen · {}</p>", txt(&b["open"]));
    }
    tabelle(
        out,
        "Punkt|FE-Knoten|XYZ [m]|Masse in t oder relatives Gewicht",
    );
    for (i, p) in seq(&v["massen"]).iter().enumerate() {
        zeile(
            out,
            &[
                txt(&p["name"]),
                txt(&b["nodes"][i]),
                txt(&p["ort"]),
                txt(&p["wert"]),
            ],
        );
    }
    ende(out);
    tabelle(
        out,
        "Nr.|f [Hz]|f/f₁|Rest|Formanteil XYZ|Effektiver Massenanteil XYZ|Drehbeteiligung Z",
    );
    for (i, p) in seq(&b["modes"]).iter().enumerate() {
        zeile(
            out,
            &[
                (i + 1).to_string(),
                txt(&p["frequencyHz"]),
                txt(&p["relativeToFirst"]),
                txt(&p["residual"]),
                txt(&p["directionFraction"]),
                txt(&p["participationFraction"]),
                txt(&p["polarParticipationZ"]),
            ],
        );
    }
    ende(out);
    let _ = write!(
        out,
        "<p>Erfasster Massenanteil XYZ {} · Orthogonalitätsfehler {} · Iterationen {}</p>",
        txt(&b["coverage"]),
        txt(&b["orthogonality"]),
        txt(&b["iterationCount"])
    );
    tabelle(out,"Kanal und Beleg|Referenz [Hz]|Bezug|Modellformen|Einheit|Vergleichswert|STRUCT|Abweichung [%]|MAC|Anteil XY [%] und Δ [Punkte]");
    for a in seq(&v["formen"]) {
        let q = seq(&b["rows"])
            .iter()
            .find(|r| r["channel"] == a["kanal"])
            .unwrap_or(&V::Null);
        let art = if a["aus_rechnung"] == true {
            "Fremdrechnung"
        } else {
            "Messung"
        };
        zeile(
            out,
            &[
                format!("{art} · {} · {}", txt(&a["kanal"]), txt(&a["beleg"])),
                txt(&a["hz"]),
                txt(&a["bezug"]),
                format!("{} / {}", txt(&q["mode"]), txt(&q["relativeToMode"])),
                txt(&q["unit"]),
                txt(&q["expected"]),
                txt(&q["value"]),
                txt(&q["deviationPercent"]),
                txt(&q["mac"]),
                format!(
                    "{} · {}",
                    txt(&a["referenz_prozent_xy"]),
                    txt(&q["differencePercentagePointsXY"])
                ),
            ],
        );
    }
    ende(out);
    if seq(&b["rows"])
        .iter()
        .any(|r| !seq(&r["sample"]).is_empty())
    {
        tabelle(
            out,
            "Kanal|FE-Knoten|Achse 0/1/2 = X/Y/Z|Massennormierte Form|Gemessene Ordinate",
        );
        for r in seq(&b["rows"]) {
            for a in seq(&r["sample"]) {
                zeile(
                    out,
                    &[
                        txt(&r["channel"]),
                        txt(&a["node"]),
                        txt(&a["axis"]),
                        txt(&a["model"]),
                        txt(&a["observed"]),
                    ],
                );
            }
        }
        ende(out);
    }
    begrenzen(out)
}
