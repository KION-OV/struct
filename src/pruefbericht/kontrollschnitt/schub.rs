use super::*;

fn ziel(a: &V, ueber: &V) -> String {
    match (a.as_f64(), ueber.as_bool()) {
        (Some(t), Some(true)) => format!("<b class='warn'>über {}</b>", dez(t)),
        (Some(t), Some(false)) => format!("Ziel {}", dez(t)),
        _ => "offen".into(),
    }
}
fn rest(v: &V) -> String {
    v.as_f64()
        .map(|x| format!("{x:.2e}"))
        .unwrap_or_else(|| "offen".into())
}
fn spitze(v: &V) -> String {
    format!(
        "{} · E{} K{}<br>{} m",
        txt(&v["valueKnM"]),
        txt(&v["face"]),
        txt(&v["node"]),
        txt(&v["xyzM"])
    )
}
pub(in crate::pruefbericht) fn felder(
    d: &V,
    z: &V,
    run: &V,
    out: &mut String,
    label: &str,
) -> R<()> {
    let aktiv = d["system"]["schubkontrolle"] == true || d["system"]["innenrotation"] == true;
    if z.is_null() && !aktiv {
        return Ok(());
    }
    let faelle = seq(&z["cases"]);
    if !aktiv
        || z["schema"] != "kionov.shell-equilibrium/1"
        || &z["run"] != run
        || z["designApproved"] != false
        || faelle.len() != seq(&d["cases"]).len()
        || faelle.is_empty()
    {
        return Err(
            "Örtliche Schubkontrolle ist unvollständig oder gehört nicht zum gewählten Lauf."
                .into(),
        );
    }
    let _=write!(out,"<h4>{label} · Örtliche Schubkontrolle</h4><p>Q ist die ungemittelte FEM-Querkraft. Q* beschreibt ein zusätzliches Gleichgewichtsfeld je Bauteil. Beide Felder stammen aus derselben Rechnung. Ihr Abstand dient als Warnsignal, die Konvergenz ist getrennt zu prüfen. {} </p><p>Bei jedem Dreieck wird die Summe der Kantenschnittkräfte mit dem Lastanteil verglichen. An jeder gemeinsamen Kante sind die beiden linearen Anteile der Normalspur bis auf eingeprägte Aktionen ausgeglichen. Nicht einzeln aufgelöste Punkt- und Linienwirkungen, Lager und Nachbarbauteile sind in der Restaktion enthalten. Einzelne Lastspitzen an Ecken oder im Inneren benötigen ein eigenes Lasteinleitungsmodell.</p>",txt(&z["method"]));
    if let Some(q) = z["open"].as_object() {
        for (teil, e) in q {
            let _ = write!(out, "<p class='warn'>{} · {}</p>", esc(teil), txt(e));
        }
    }
    for (j, f) in faelle.iter().enumerate() {
        if f["case"] != d["cases"][j] || !f["members"].is_object() {
            return Err("Schubkontrolle · Fallzuordnung fehlt.".into());
        }
        let m = f["members"].as_object().unwrap();
        let anzahl = m
            .values()
            .filter(|v| v["rmsExceeded"] == true || v["peakExceeded"] == true)
            .count();
        let _ = write!(
            out,
            "<details><summary>{} · {} · {} Bauteile · {} mit Überschreitung Q gegen Q*</summary>",
            txt(&f["case"]),
            txt(&f["family"]),
            m.len(),
            anzahl
        );
        tabelle(out,"Bauteil|RMS Q / Q* · kN/m|RMS Abstand · kN/m|Größtes Q · kN/m|Größtes Q* · kN/m|Größter Vektorabstand · kN/m|Vektoren Q und Q* an dieser Stelle|Q* im Netzvergleich · kN/m");
        for (id, a) in m {
            if a["areaM2"].as_f64().is_none_or(|v| v <= 0.)
                || a["discrepancyRmsKnM"].as_f64().is_none()
            {
                return Err("Schubkontrolle · Fläche oder Vektordifferenz fehlt.".into());
            }
            let s = &a["discrepancyPeak"];
            let v = &a["mesh"];
            let vergleich = if v.is_object() {
                format!(
                    "RMS {} · {}<br>Max {} · {}<br>{} m",
                    txt(&v["differenceRmsKnM"]),
                    ziel(&v["rmsLimitKnM"], &v["rmsExceeded"]),
                    txt(&v["maxDifferenceKnM"]),
                    ziel(&v["maxLimitKnM"], &v["maxExceeded"]),
                    txt(&v["atM"])
                )
            } else {
                "–".into()
            };
            zeile(
                out,
                &[
                    format!(
                        "{} · {} m²<br>{} Dreiecke",
                        esc(id),
                        txt(&a["areaM2"]),
                        txt(&a["faces"])
                    ),
                    format!("{} / {}", txt(&a["rawRmsKnM"]), txt(&a["recoveredRmsKnM"])),
                    format!(
                        "{} · {}",
                        txt(&a["discrepancyRmsKnM"]),
                        ziel(&a["limitKnM"], &a["rmsExceeded"])
                    ),
                    spitze(&a["rawPeak"]),
                    spitze(&a["recoveredPeak"]),
                    format!(
                        "{}<br>{}",
                        spitze(s),
                        ziel(&a["peakLimitKnM"], &a["peakExceeded"])
                    ),
                    format!(
                        "{} / {}{}{}",
                        txt(&s["raw"]),
                        txt(&s["recovered"]),
                        if s["affectedByCorner"] == true {
                            " · Ecke"
                        } else {
                            ""
                        },
                        if s["interiorProjection"] == true {
                            " · projizierte Last"
                        } else {
                            ""
                        }
                    ),
                    vergleich,
                ],
            );
        }
        ende(out);
        tabelle(out,"Bauteil|Flächenlasten · Indizes ab 0|Fläche / Bettung / Auflager · kN|Projizierte Innenlast · Summe / Betragssumme · kN|Kanteneinleitung · Summe / Betragssumme · kN|Eckanteil absolut · kN und Knoten|Reste Bauteil / Element / Kante / Knoten / FE-Arbeit · kN");
        for (id, v) in m {
            let reihe = |keys: &[&str]| {
                keys.iter()
                    .map(|k| txt(&v[*k]))
                    .collect::<Vec<_>>()
                    .join(" / ")
            };
            let reste = [
                "forceResidualKn",
                "maxCellResidualKn",
                "maxTraceResidualKn",
                "maxVertexResidualKn",
                "maxFemResidualKn",
            ];
            if reste.iter().any(|k| v[*k].as_f64().is_none()) {
                return Err("Reste der Schubkontrolle fehlen.".into());
            }
            zeile(
                out,
                &[
                    esc(id),
                    format!(
                        "{}<br>Rand {} · {} kN<br>Projizierte Linien {}",
                        txt(&v["loadIndices"]),
                        txt(&v["edgeLoadIndices"]),
                        txt(&v["edgeLoadKn"]),
                        txt(&v["projectedLineIndices"])
                    ),
                    reihe(&["faceLoadKn", "bedKn", "padKn"]),
                    reihe(&["interiorKn", "interiorAbsKn"]),
                    reihe(&["traceKn", "traceAbsKn"]),
                    reihe(&["cornerAbsKn", "cornerNodes"]),
                    reste
                        .iter()
                        .map(|k| rest(&v[*k]))
                        .collect::<Vec<_>>()
                        .join(" / "),
                ],
            );
        }
        ende(out);
        out.push_str("</details>");
        begrenzen(out)?;
    }
    Ok(())
}

pub(in crate::pruefbericht) fn linie(d: &V, v: &V, out: &mut String) -> R<()> {
    if !seq(&v["cases"]).iter().any(|c| c["shearCheck"].is_object()) {
        if d["system"]["schubkontrolle"] == true || d["system"]["innenrotation"] == true {
            out.push_str("<p class='warn'>Schubkontrolle der Schnittlinie offen. Fehlende Zuordnung beim Bauteil prüfen.</p>");
        }
        return Ok(());
    }
    let _=write!(out,"<h5>Querkraft je Messabschnitt · {}</h5><p>Q und Q* sind über die tatsächliche Materiallänge integriert. A und B begrenzen die Linie. Die Zwischenstationen {} m ab A legen die Auswerteabschnitte unabhängig vom Netz fest. Momente beziehen sich auf die jeweilige Abschnittsmitte. Der Mittelwert der Sehnenabweichung folgt dem verbleibenden Material.</p>",txt(&v["line"]["name"]),txt(&v["line"]["stationen_m"]));
    tabelle(out,"Fall|FEM Q · kN|Gleichgewicht Q* · kN|Anschluss Q · kN|Q* gegen Anschluss über Ziel|Kraft- und Momentenrest der Teilung|Hinweise");
    for (k, c) in seq(&v["cases"]).iter().enumerate() {
        let a = &c["shearCheck"];
        if c["case"] != d["cases"][k]
            || seq(&a["windows"]).len() != 1 + seq(&v["line"]["stationen_m"]).len()
            || seq(&a["closure"]).len() != 6
        {
            return Err("Unvollständige Stationsauswertung.".into());
        }
        zeile(
            out,
            &[
                txt(&c["case"]),
                txt(&a["rawShearKn"]),
                txt(&a["recoveredShearKn"]),
                txt(&a["jointShearKn"]),
                txt(&a["edgeCriterion"]),
                seq(&a["closure"])
                    .iter()
                    .map(rest)
                    .collect::<Vec<_>>()
                    .join(" · "),
                txt(&a["open"]),
            ],
        );
    }
    ende(out);
    for c in seq(&v["cases"]) {
        let a = &c["shearCheck"];
        let _ = write!(
            out,
            "<details><summary>{} · Messabschnitte und Anschlussstationen</summary>",
            txt(&c["case"])
        );
        tabelle(out,"Von / bis · m|Netto / längstes Elementstück · m|FEM lokal F / M · kN, kNm|Q* / Δ · kN|Spitzen Q / Q* · kN/m|RMS Abstand · kN/m|Weg XYZ / relativ normal · mm|Band · m² · Q / Q* / RMS Abstand · kN/m");
        for w in seq(&a["windows"]) {
            let h = &w["strip"];
            let band = if h.is_object() {
                format!(
                    "{} · {} / {} / {}<br>{} % größter Anteil",
                    txt(&h["areaM2"]),
                    txt(&h["mean"]),
                    txt(&h["recoveredMean"]),
                    txt(&h["differenceRmsKnM"]),
                    dez(100. * h["largestShare"].as_f64().ok_or("Flächenanteil fehlt.")?)
                )
            } else {
                "–".into()
            };
            let leer = w["solidM"].as_f64() == Some(0.);
            let werte = |s: String| if leer { "–".into() } else { s };
            zeile(
                out,
                &[
                    format!(
                        "{} / {}{}{}",
                        txt(&w["fromM"]),
                        txt(&w["toM"]),
                        if w["corner"] == true { " · Ecke" } else { "" },
                        if w["projection"] == true {
                            " · projiziert"
                        } else {
                            ""
                        }
                    ),
                    format!("{} / {}", txt(&w["solidM"]), txt(&w["maxSegmentM"])),
                    werte(txt(&w["rawLocal"])),
                    werte(format!(
                        "{} / {} · {}",
                        txt(&w["recoveredShearKn"]),
                        txt(&w["differenceKn"]),
                        ziel(&w["limitKn"], &w["exceeded"])
                    )),
                    werte(format!(
                        "{} / {}<br>bei {} m",
                        txt(&w["rawPeakSignedKnM"]),
                        txt(&w["recoveredPeakSignedKnM"]),
                        txt(&w["peakXM"])
                    )),
                    txt(&w["differenceRmsKnM"]),
                    format!("{} / {}", txt(&w["uMeanMm"]), txt(&w["chordNormalMeanMm"])),
                    band,
                ],
            );
        }
        ende(out);
        if seq(&a["windows"]).iter().any(|w| w["mesh"].is_object()) {
            out.push_str("<details><summary>Ortstreuer Feldvergleich der Messabschnitte</summary><p>Beide Netze werden an denselben Orten ausgewertet. Q / Q* vergleicht im genannten Netz die direkte und die rekonstruierte Spur. Der größte Abstand kann an einer anderen Stelle liegen als die größte Abweichung vom Projektziel.</p>");
            tabelle(out,"Abschnitt m · Hinweise|Größe|RMS links / rechts / Δ · Ziel|Größter Abstand|Größte Zielabweichung bei m · Elemente|Links / rechts / Δ · Ziel|Über Ziel");
            for w in seq(&a["windows"]) {
                let Some(t) = w["mesh"].as_object() else {
                    continue;
                };
                for (i, p) in seq(&t["measures"]).iter().enumerate() {
                    let r = &p["governing"];
                    let z = |v: &V, k: &str| {
                        format!(
                            "{} / {} / {} · {}",
                            txt(&v[format!("reference{k}")]),
                            txt(&v[format!("control{k}")]),
                            txt(&v[format!("difference{k}")]),
                            txt(&v[if k.is_empty() { "limit" } else { "rmsLimit" }])
                        )
                    };
                    zeile(
                        out,
                        &[
                            if i == 0 {
                                format!(
                                    "{} bis {} m · {} gemeinsame Teile<br>{}",
                                    txt(&w["fromM"]),
                                    txt(&w["toM"]),
                                    txt(&t["pieces"]),
                                    txt(&t["open"])
                                )
                            } else {
                                String::new()
                            },
                            format!("{} · {}", txt(&p["component"]), txt(&p["unit"])),
                            z(p, "Rms"),
                            txt(&p["maxAbsoluteDifference"]),
                            format!("{} m · {}", txt(&r["xM"]), txt(&r["faces"])),
                            z(r, ""),
                            txt(&p["exceeded"]),
                        ],
                    );
                }
            }
            ende(out);
            out.push_str("</details>");
        }
        if a["transfer"].is_object() {
            let t = &a["transfer"];
            out.push_str("<h5>Querkraft am Anschluss</h5><p>Die Knotenreihe erfasst auch die übrigen Kanten des betrachteten Ufers. Die Aufteilung einer Eckkraft auf Kanten ist eine Modellannahme der Rekonstruktion. Positive und negative Anteile können sich in der Summe aufheben.</p>");
            tabelle(out,"Anteil|Q* auf der Linie · kN|Weitere Kanten · kN|Projektion · kN|Anschluss · kN|Größter Rest · kN");
            zeile(
                out,
                &[
                    "Ganze Reihe".into(),
                    txt(&t["traceKn"]),
                    txt(&t["branchKn"]),
                    txt(&t["projectedKn"]),
                    txt(&t["sideKn"]),
                    rest(&t["maxResidualKn"]),
                ],
            );
            zeile(
                out,
                &[
                    "Summe der Beträge".into(),
                    "–".into(),
                    txt(&t["branchAbsKn"]),
                    txt(&t["projectedAbsKn"]),
                    "–".into(),
                    "–".into(),
                ],
            );
            ende(out);
            out.push_str("<details><summary>Bilanz an jeder Kante</summary><p>Eine innere Kante ist mit der Summe beider Normalspuren erfasst. Eine Kante am Rand des Feldes hat nur einen Beitrag. Die Wirkung der gewählten Seite enthält ihre Flächenlasten.</p>");
            tabelle(out,"Knoten · m ab A|Q* · kN|Weitere Kanten · kN|Projektion · kN|Anschluss · kN|Rest · kN|Kante, Lage des zweiten Knotens in m und Anteil in kN");
            for k in seq(&t["nodes"]) {
                let seg = seq(&k["branches"])
                    .iter()
                    .map(|r| {
                        format!(
                            "{} K{} · {} · {}",
                            if r["contributions"] == 2 {
                                "Sprung bis"
                            } else {
                                "Rand bis"
                            },
                            txt(&r["toNode"]),
                            txt(&r["toM"]),
                            txt(&r["shearKn"])
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("<br>");
                zeile(
                    out,
                    &[
                        format!("K{} · {}", txt(&k["node"]), txt(&k["xM"])),
                        txt(&k["traceKn"]),
                        txt(&k["branchKn"]),
                        txt(&k["projectedKn"]),
                        txt(&k["sideKn"]),
                        rest(&k["residualKn"]),
                        seg,
                    ],
                );
            }
            ende(out);
            out.push_str("<p>Das Gewicht einer Station wird auf der Kante und an den Netzknoten angesetzt. Gibt es dazwischen einen Knick, weichen beide Gewichtungen lokal ab. Über die ganze Reihe müssen Kraft und erstes Moment unverändert bleiben.</p>");
            tabelle(out,"m ab A|Q* direkt gewichtet · kN|Differenz durch Gewichtung · kN|Q* an Knoten gewichtet · kN|Weitere Kanten · kN|Projektion · kN|Anschluss · kN|Rest · kN");
            for w in seq(&a["weightedJoint"]) {
                let z = &w["transfer"];
                zeile(
                    out,
                    &[
                        txt(&w["xM"]),
                        txt(&w["recoveredWeightedKn"]),
                        txt(&z["interpolationKn"]),
                        txt(&z["nodalTraceKn"]),
                        txt(&z["branchKn"]),
                        txt(&z["projectedKn"]),
                        txt(&w["correctedSideShearKn"]),
                        rest(&z["residualKn"]),
                    ],
                );
            }
            ende(out);
            write!(
                out,
                "<p>Differenz der Summe {} kN · erstes Moment um A {} kNm.</p></details>",
                rest(&t["interpolationSumKn"]),
                rest(&t["interpolationFirstMomentKnm"])
            )
            .unwrap();
        }
        if !seq(&a["weightedJoint"]).is_empty() {
            out.push_str("<p>Virtuelle lineare Einflussfunktion je Anschlussstation, bis zu den Nachbarstationen auf null abfallend. Die gewichtete Querwirkung der gewählten Seite berücksichtigt ihre Flächenlasten. Die übrigen Kraftvektoren zeigen die diskrete Aufteilung, um die jeweilige Station transportiert. Eine Station ist keine einzelne Auflagerstelle.</p>");
            tabelle(out,"Station / Gewichtslänge · m|Q / Q* / Anschluss · kN|Feld + / Feld −|Lasten / Lager|Anliegende Elemente und Starrarme|Knoten und Gewichte|Reste");
            for w in seq(&a["weightedJoint"]) {
                zeile(
                    out,
                    &[
                        format!("{} / {}", txt(&w["xM"]), txt(&w["weightLengthM"])),
                        format!(
                            "{} / {} / {} · {}",
                            txt(&w["rawWeightedKn"]),
                            txt(&w["recoveredWeightedKn"]),
                            txt(&w["correctedSideShearKn"]),
                            ziel(&w["limitKn"], &w["exceeded"])
                        ),
                        format!("{}<br>{}", txt(&w["positive"]), txt(&w["negative"])),
                        format!("{}<br>{}", txt(&w["external"]), txt(&w["supports"])),
                        format!("{}<br>{}", txt(&w["adjacent"]), txt(&w["arms"])),
                        txt(&w["nodes"]),
                        seq(&w["residual"])
                            .iter()
                            .map(rest)
                            .collect::<Vec<_>>()
                            .join(" · "),
                    ],
                );
            }
            ende(out);
        }
        out.push_str("</details>");
        begrenzen(out)?;
    }
    Ok(())
}
