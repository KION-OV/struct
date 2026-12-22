//! Prüffähiger, falltreuer Vergleich ohne Übernahme eines zweiten
//! Schnittgrößenvektors in die Nachweise des Ausgangsmodells.
use super::*;
mod lager;

fn ort(p: &V) -> String {
    let mut name = if p["id"].as_str().is_some_and(|x| !x.is_empty()) {
        format!("{} · ", txt(&p["id"]))
    } else {
        String::new()
    };
    let _ = write!(
        name,
        "{} {} · ({}) m",
        txt(&p["element"]),
        txt(&p["index"]),
        txt(&p["xyzM"])
    );
    if p["xM"].is_number() {
        let _ = write!(
            name,
            " · x {} m {}",
            txt(&p["xM"]),
            match p["side"].as_str() {
                Some("right") => "rechts",
                Some("left") => "links",
                _ => "im Feld",
            }
        );
    }
    name
}
fn spitze(p: &V) -> String {
    format!(
        "<b>{}</b><br><span class='klein'>{}</span>",
        txt(&p["value"]),
        ort(p)
    )
}
fn auszug(d: &V, z: &V, out: &mut String) -> R<()> {
    let eintraege = seq(&z["cases"]);
    if eintraege.len() != seq(&d["cases"]).len() || eintraege.is_empty() {
        return Err("Unvollständige Fälle im Netzvergleich.".into());
    }
    let bereich = if z["id"].is_string() {
        format!("Bauteil {}", txt(&z["id"]))
    } else {
        String::from("Gesamtmodell")
    };
    let _ = write!(
        out,
        "<h3>{bereich}</h3><p>{} identische Knoten · {} verglichene Ausgangsdreiecke</p>",
        txt(&z["commonNodes"]),
        txt(&z["patches"])
    );
    for (i, f) in eintraege.iter().enumerate() {
        if f["case"] != d["cases"][i] {
            return Err("Reihenfolge der Kontrollfälle stimmt nicht.".into());
        }
        let typ = esc(crate::bauwerkslauf::titel(
            f["family"].as_str().unwrap_or(""),
        ));
        let _=write!(out,"<h4>{typ} · {}</h4><p class='klein'>Maximaler Restfehler im Gesamtmodell {} → {} · äußere Kräfte XYZ [kN] und Momente XYZ [kNm] {} → {}</p>",txt(&f["case"]),txt(&f["referenceError"]),txt(&f["refinedError"]),txt(&f["referenceLoad"]),txt(&f["refinedLoad"]));
        if let Some(felder) = f["displacementFields"].as_object() {
            out.push_str("<details><summary>Verformungsunterschiede je Schale</summary><p>Die Rechnung zieht am selben Ort den Verschiebungsvektor des Grundnetzes vom Vektor des Kontrollnetzes ab. Die größte Länge dieses Differenzvektors liegt an einer Ecke der überlagerten Teilflächen. Der quadratische Mittelwert (RMS) bezieht sich auf die tatsächliche Materialfläche. Für die numerischen Ziele wird je Schale der größere der beiden jeweiligen Netzwerte herangezogen. Alle Wege in globalem XYZ in mm. Eine zulässige Durchbiegung ist damit nicht festgelegt.</p>");
            tabelle(out,"Bauteil|m²|RMS je Netz|RMS der Differenz|Ziel RMS|Spitzen je Netz|Max. Vektordifferenz|Ziel Maximum|FE und XYZ [m]|Beide Wege am selben Ort|Änderung XYZ");
            for (id, h) in felder {
                let grenze = |k: &str, ueber: &str| match h[k].as_f64() {
                    Some(wert) => format!(
                        "{wert:.6}{}",
                        if h[ueber] == true {
                            " · überschritten"
                        } else {
                            ""
                        }
                    ),
                    None => "offen".into(),
                };
                zeile(
                    out,
                    &[
                        esc(id),
                        txt(&h["areaM2"]),
                        format!(
                            "{} → {}",
                            txt(&h["referenceRmsMm"]),
                            txt(&h["refinedRmsMm"])
                        ),
                        txt(&h["differenceRmsMm"]),
                        grenze("rmsLimitMm", "rmsExceeded"),
                        format!(
                            "{} → {}",
                            txt(&h["referencePeakMm"]),
                            txt(&h["refinedPeakMm"])
                        ),
                        txt(&h["maxDifferenceMm"]),
                        grenze("maxLimitMm", "maxExceeded"),
                        format!("{} · {}", txt(&h["elements"]), txt(&h["atM"])),
                        format!("{} → {}", txt(&h["referenceMm"]), txt(&h["refinedMm"])),
                        txt(&h["differenceMm"]),
                    ],
                );
            }
            ende(out);
            out.push_str("</details>");
        }
        if let Some(felder) = f["shearFields"].as_object() {
            out.push_str("<details><summary>Querkraftfeld je Bauteil</summary><p>Quadratischer Mittelwert (RMS) je Netz und für die örtliche Vektordifferenz, über alle Schnittdreiecke exakt integriert. Maximum der Differenz einschließlich einseitiger Grenzwerte an den Kanten. Alle Querkräfte in kN/m.</p>");
            tabelle(out,"Bauteil|m²|RMS je Netz|RMS der Differenz|Ziel RMS|max. Differenz und Ziel|Elemente und XYZ [m]|Qx, Qy je Netz");
            for (id, h) in felder {
                zeile(
                    out,
                    &[
                        esc(id),
                        txt(&h["areaM2"]),
                        format!("{} → {}", txt(&h["referenceRms"]), txt(&h["refinedRms"])),
                        txt(&h["differenceRms"]),
                        if h["limit"].is_null() {
                            "offen".into()
                        } else {
                            format!(
                                "{}{}",
                                txt(&h["limit"]),
                                if h["exceeded"] == true {
                                    " · überschritten"
                                } else {
                                    ""
                                }
                            )
                        },
                        if h["maxLimit"].is_number() {
                            format!(
                                "{} · Ziel {}{}",
                                txt(&h["maxDifference"]),
                                txt(&h["maxLimit"]),
                                if h["maxExceeded"] == true {
                                    " · überschritten"
                                } else {
                                    ""
                                }
                            )
                        } else {
                            format!("{} · Ziel offen", txt(&h["maxDifference"]))
                        },
                        format!("{} · {}", txt(&h["elements"]), txt(&h["xyzM"])),
                        format!("{} → {}", txt(&h["referenceQ"]), txt(&h["refinedQ"])),
                    ],
                );
            }
            ende(out);
            out.push_str("</details>");
        }
        let q = &f["shearDiagnosis"];
        if q.is_object() {
            let _=write!(out,"<p><b>Querkraftbetrag in den Elementmitten</b> · Abstand {} m · {}. Änderung der Spitzen Δ {} kN/m. Auf der ursprünglichen Fläche Δ {} kN/m. Wechsel zur neuen Spitzenfläche Δ {} kN/m. Die Differenzen beschreiben die Rechenergebnisse. Die örtliche Tragfähigkeit ist gesondert zu prüfen.</p>",txt(&q["distanceM"]),if q["sameMember"]==true{"gleiches Bauteil"}else{"anderes Bauteil"},txt(&q["peakChangeKnM"]),txt(&q["fixedAreaChangeKnM"]),txt(&q["changeOfFootprintKnM"]));
            out.push_str("<details><summary>Kräfte der beiden Spitzenelemente</summary><p>Knotenanteil in Richtung der Schalennormalen. Die doppelte Elementkraft geteilt durch die Länge der gegenüberliegenden Kante ergibt Q senkrecht zu dieser Kante, zur Ecke hin. Die Kraftrichtung in der Ebene folgt den lokalen Achsen.</p>");
            tabelle(out,"Netz|Fläche [m²]|Knoten und Ort [m]|Anschlüsse|Einzelkraft [kN]|Kante [m]|Q senkrecht und parallel [kN/m]|Rest [kN]");
            for (name, k) in [("Ausgang", "reference"), ("Kontrolle", "refined")] {
                for n in seq(&q[k]["nodes"]) {
                    zeile(
                        out,
                        &[
                            name.into(),
                            txt(&q[k]["areaM2"]),
                            format!("K{} · {}", txt(&n["index"]), txt(&n["positionM"])),
                            txt(&n["connected"]),
                            txt(&n["elementKn"]),
                            txt(&n["oppositeM"]),
                            format!(
                                "{} / {}",
                                txt(&n["perpendicularKnM"]),
                                txt(&n["parallelKnM"])
                            ),
                            txt(&n["reconstructionErrorKn"]),
                        ],
                    );
                }
            }
            ende(out);
            out.push_str("</details>");
        }
        tabelle(out,"Größe|Spitze im Ausgangsnetz|Spitze im Kontrollnetz|Kontrolle auf ursprünglicher Spitzenfläche|Größte Änderung am selben Ort|Differenz");
        for (name, row) in f["rows"].as_object().ok_or("Vergleichswerte fehlen.")? {
            let p = &row["largestChange"];
            let (a, b) = (&p["reference"], &p["refined"]);
            let mut fund = format!(
                "<b>{} → {}</b><br><span class='klein'>{}",
                txt(&a["value"]),
                txt(&b["value"]),
                ort(a)
            );
            if b["element"] == "Flächenmittel" {
                let _ = write!(fund, " · {} Teilflächen", seq(&b["weights"]).len());
            } else {
                let _ = write!(
                    fund,
                    " · Kontrolle {} {}",
                    txt(&b["element"]),
                    txt(&b["index"])
                );
            }
            fund.push_str("</span>");
            zeile(
                out,
                &[
                    format!("{}<br>{}", esc(name), txt(&row["unit"])),
                    spitze(&row["reference"]),
                    spitze(&row["refined"]),
                    txt(&row["atReferencePeak"]["value"]),
                    fund,
                    txt(&p["delta"]),
                ],
            );
        }
        ende(out);
        begrenzen(out)?;
    }
    Ok(())
}
pub(super) fn abschnitt(d: &V, out: &mut String) -> R<()> {
    let z = &d["meshStudy"];
    if z.is_null() && d["system"]["kontrollnetz"].is_null() {
        return Ok(());
    }
    if z["run"] != d["run"]
        || z["schema"] != "kionov.mesh-study/1"
        || !d["system"]["kontrollnetz"].is_object()
    {
        return Err("Netzvergleich ohne zugehörigen Auftrag oder mit falschem Rechenstand.".into());
    }
    titel(out, "netzstudie", "Gegenrechnung mit feinerem Netz");
    netzfolge(d, z, out)?;
    out.push_str("<p>Das Kontrollnetz verwendet dieselben Modellannahmen und Kombinationen. Die Nachweise beziehen sich weiterhin auf das Ausgangsnetz. Bei starken Abweichungen sind unter anderem Lager, Anschlüsse, Öffnungen und Lasteinleitung gesondert zu untersuchen.</p>");
    tabelle(out,"Netz|Teilung|Zielweite [m]|Knoten|Stäbe|Schalen|Lagerknoten|Kleinster Winkel|Größte Formzahl");
    for (label, k) in [("Ausgang", "reference"), ("Kontrolle", "refined")] {
        let m = &z[k];
        let q = &m["quality"];
        let winkel = if q["triangles"] == 0 {
            "–".into()
        } else {
            format!("{}°", txt(&q["minAngleDeg"]))
        };
        let form = if q["triangles"] == 0 {
            "–".into()
        } else {
            txt(&q["maxAspect"])
        };
        zeile(
            out,
            &[
                label.into(),
                txt(&m["subdivisions"]),
                txt(&m["targetM"]),
                txt(&m["nodes"]),
                txt(&m["bars"]),
                txt(&m["shells"]),
                txt(&m["supports"]),
                winkel,
                form,
            ],
        );
    }
    ende(out);
    let _ = write!(
        out,
        "<p class='klein'>Kennung des Vergleichsmodells <code>{}</code></p>",
        txt(&z["comparisonRun"])
    );
    out.push_str("<p>Die vorzeichenbehafteten Betragsspitzen werden für jedes Netz an den tatsächlich ausgewerteten Orten bestimmt. Sie können an anderen Stellen auftreten. Die letzten beiden Spalten vergleichen ausschließlich einander entsprechende Orte im selben Fall. Die Differenz ist Kontrollwert minus Ausgangswert.</p><ul><li>Wege in globalen Achsen. Die Ortsdifferenz berücksichtigt gemeinsame FE-Knoten und interpolierte Verschiebungen an allen Ecken der Schnittzellen. Die Spitzen enthalten zusätzlich rekonstruierbare Stabfeldwerte.</li><li>Stabkräfte in lokalen Achsen am positiven x-Ufer. Bei einem Sprung bleiben die Grenzwerte links und rechts getrennt.</li><li>Schalen in lokalen Achsen. Für den Vergleich auf gleicher Fläche werden die acht Komponenten des Kontrollnetzes in den Schwerpunkten der Teilflächen ausgewertet und mit den Flächenanteilen integriert. Hauptmoment und Querkraftbetrag folgen erst danach. Das JSON enthält die Anteile, die Stützstellen und die Einzelvektoren.</li></ul>");
    if let Some(v) = z["unsupportedMembers"]
        .as_object()
        .filter(|v| !v.is_empty())
    {
        out.push_str("<p>Offene Stabvergleiche</p><ul>");
        for (id, m) in v {
            let _ = write!(out, "<li>{} · {}</li>", esc(id), txt(m));
        }
        out.push_str("</ul>");
    }
    lager::ausgabe(d, z, out)?;
    auszug(d, z, out)?;
    if z["member"].is_object() {
        auszug(d, &z["member"], out)?;
    }
    Ok(())
}

fn netzfolge(d: &V, z: &V, out: &mut String) -> R<()> {
    let f = &z["adaptive"];
    let q = &d["system"]["netzfolge"];
    if f.is_null() && q.is_null() {
        return Ok(());
    }
    if !q.is_object()
        || f["schema"] != "kionov.adaptive-mesh/1"
        || f["designApproved"] != false
        || f["request"] != *q
        || f["cases"] != d["cases"]
        || f["run"] != d["run"]
        || seq(&f["steps"]).is_empty()
    {
        return Err(
            "Automatische Netzfolge ohne passenden Auftrag, Fälle oder Ausgangsstand.".into(),
        );
    }
    out.push_str("<h3>Automatische Verfeinerung</h3>");
    let _=write!(out,"<p>{} · {}</p><p>{}</p><p><b>{}</b> · Kontrolle des Gesamtgebäudes über zwei aufeinanderfolgende Paare {}</p>",
        if q["anschlussraeume"]==true{"Alle Anschlussräume"}else{"Gesamtes Tragwerk"},txt(&q["begruendung"]),txt(&f["method"]),
        txt(&f["termination"]),if f["wholeVerified"]==true{"innerhalb der numerischen Ziele"}else{"offen"});
    out.push_str("<p>Die Netzfolge ändert ausschließlich die Teilung. Die statischen Nachweise bleiben an das bestätigte Ausgangsnetz gebunden. Auch bei kleinen Differenzen der Raumresultierenden können einzelne Werte am Rand über den Vorgaben liegen.</p>");
    let mut vorher = &d["run"];
    let mut zielpaare = 0;
    let mut gesamt = 0;
    for (i, s) in seq(&f["steps"]).iter().enumerate() {
        if s["from"] != *vorher
            || s["to"].as_str().is_none_or(str::is_empty)
            || s["to"] == s["from"]
            || i == 0 && s["to"] != z["comparisonRun"]
            || s["number"].as_u64() != Some(i as u64 + 1)
            || seq(&s["loads"]).len() != seq(&d["cases"]).len()
            || seq(&s["loads"]).iter().enumerate().any(|(k, y)| {
                y["case"] != d["cases"][k]
                    || seq(&y["reference"]).len() != 6
                    || seq(&y["refined"]).len() != 6
            })
        {
            return Err("Stufen oder Lastfallfolge der Verfeinerung sind widersprüchlich.".into());
        }
        vorher = &s["to"];
        let voll = s["complete"] == true;
        let ok = if q["anschlussraeume"] == true {
            s["locallyConsistent"] == true
        } else {
            voll
        };
        zielpaare = if ok { zielpaare + 1 } else { 0 };
        gesamt = if voll { gesamt + 1 } else { 0 };
        if s["consecutive"].as_u64() != Some(zielpaare) {
            return Err("Zielpaare der Netzfolge widersprechen den Einzelstufen.".into());
        }
        let (g, w, r, m) = (&s["size"], &s["fields"], &s["joints"], &s["marked"]);
        let _=write!(out,"<h4>Netzvergleich {} · {}</h4><p>{} Knoten · {} Stäbe · {} Schalen · Teilung {} · {} von {} Überschreitungen · {} von 2 Zielpaaren</p><p>{} Feldvergleiche · {} über Ziel · {} unentschieden. Maßgebend ist der einseitige Vergleich am selben Ort. Der quadratische Mittelwert bezieht sich auf die tatsächliche überlagerte Fläche. {} zusätzliche Überschreitungen beim Vergleich der direkten Felder mit der Bilanz.</p>",
            i+1,txt(&s["reason"]),txt(&g["nodes"]),txt(&g["bars"]),txt(&g["shells"]),txt(&g["subdivisions"]),txt(&s["exceeded"]),txt(&s["comparisons"]),zielpaare,
            txt(&w["comparisons"]),txt(&w["exceeded"]),txt(&w["uncertain"]),txt(&r["directExceeded"]));
        if let Some(raeume) = r["rooms"].as_object().filter(|v| !v.is_empty()) {
            tabelle(out,"Anschlussraum|Anteil feiner min.|Über Ziel|Fall und Schale|Maßgebende Größe|Vorher → Nachher|Ziel ±|Offen");
            for (id, h) in raeume {
                let b = &h["critical"];
                zeile(
                    out,
                    &[
                        esc(id),
                        txt(&h["leastFinerShare"]),
                        txt(&h["exceeded"]),
                        format!("{} · {}", txt(&b["case"]), txt(&b["member"])),
                        format!(
                            "{} · {} [{}]",
                            txt(&b["measure"]),
                            txt(&b["component"]),
                            txt(&b["unit"])
                        ),
                        format!("{} → {}", txt(&b["a"]), txt(&b["b"])),
                        txt(&b["limit"]),
                        txt(&h["open"]),
                    ],
                );
            }
            ende(out);
        }
        if !seq(&m["peaks"]).is_empty() {
            tabelle(out,"Bauteil und Fall|Komponente|Stelle XYZ [m]|Vorher → Nachher|Ziel ±|Größte Kante [m]|Umgebung und Trend");
            for h in seq(&m["peaks"]) {
                let b = &h["point"];
                zeile(
                    out,
                    &[
                        format!("{} · {}", txt(&h["member"]), txt(&h["case"])),
                        format!("{} [{}]", txt(&h["component"]), txt(&h["unit"])),
                        txt(&b["xyzM"]),
                        format!("{} → {}", txt(&b["reference"]), txt(&b["refined"])),
                        txt(&b["limit"]),
                        txt(&h["diameterM"]),
                        format!("{} · {}", txt(&h["features"]), txt(&h["warning"])),
                    ],
                );
            }
            ende(out);
        }
        let _=write!(out,"<details><summary>Rechenstand, Markierung und offene Stellen</summary><p>{} → {}</p><p>Netz {} · nächste Stufe {} · markierte Bereiche {} · Anschlussräume {} · begrenzte Versuche {}</p><p>{} {}</p></details>",
            txt(&s["from"]),txt(&s["to"]),txt(&s["settings"]),txt(&s["next"]),txt(&m["areas"]),txt(&m["rooms"]),txt(&m["trials"]),txt(&s["open"]),txt(&r["warnings"]));
    }
    if f["targetMet"] != (zielpaare >= 2) || f["wholeVerified"] != (gesamt >= 2) {
        return Err("Zielbewertung der Netzfolge widerspricht dem Rechenweg.".into());
    }
    Ok(())
}
