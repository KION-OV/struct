use super::*;
mod geschoss;
mod raum;
pub(super) mod schub;
pub(super) fn polster(d: &V, z: &V, inputs: &V, out: &mut String, label: &str) -> R<()> {
    let daten = seq(z);
    if daten.len() != seq(inputs).len() {
        return Err("Auflagerflächen und Bemessungseingabe stimmen nicht überein.".into());
    }
    if daten.is_empty() {
        return Ok(());
    }
    let _=write!(out,"<h4>{label} · Auflagerflächen</h4><p>Positive Pressung ist Druck. Die Federwirkung folgt der Plattenverschiebung. Integration über den tatsächlichen Kontakt jedes Dreiecks. Zug erfordert eine Rückhaltung. Die Knotenwerte sind FE-Anteile der Fläche. Ein Anschluss- oder Durchstanznachweis steht gesondert aus.</p>");
    for (p, a) in daten.iter().zip(seq(inputs)) {
        if p["pad"] != *a
            || p["designApproved"] != false
            || seq(&p["cases"]).len() != seq(&d["cases"]).len()
            || p["areaM2"].as_f64().is_none_or(|x| x <= 0.)
            || seq(&p["cells"]).is_empty()
        {
            return Err("Auflager und Druckauswertung unvollständig oder abweichend.".into());
        }
        let art = match a["wirkung"].as_str() {
            Some("NurDruck") => "nur Druck",
            Some("ZugUndDruck") => "Zug und Druck",
            _ => return Err("Wirkung der Auflagerfläche fehlt.".into()),
        };
        let _=write!(out,"<h5>{} · {}</h5><p>{} × {} m · Mitte {} m · {}° · {} MN/m³ · {art} · {}<br>{} m² · {} Einflussknoten · größter Dreiecksanteil {} %</p>",txt(&a["name"]),txt(&a["id"]),txt(&a["laenge_m"]),txt(&a["breite_m"]),txt(&a["mitte"]),txt(&a["winkel_grad"]),txt(&a["ks_mn_m3"]),txt(&a["beleg"]),txt(&p["areaM2"]),txt(&p["influenceNodes"]),dez(100.*p["maxFaceRatio"].as_f64().ok_or("Flächenanteil fehlt.")?));
        tabelle(out,"Fall|Z, Mx, My um Mitte · kN, kNm|Angriff XYZ · m|Druck / Zug · kN|Druck / Zug / abgehoben · m²|Min. / max. kPa und Ort · m|Abhebung · mm|Größter Knotenrest · kN");
        for (f, n) in seq(&p["cases"]).iter().zip(seq(&d["cases"])) {
            let t = &f["atCentre"];
            if &f["case"] != n
                || seq(t).len() != 6
                || f["maxNodeResidualKn"]
                    .as_f64()
                    .is_none_or(|r| !(0.0..=1e-5).contains(&r))
            {
                return Err("Auflagerreaktion ohne gültigen Fall oder Knotenbilanz.".into());
            }
            zeile(
                out,
                &[
                    format!("{} · {}", txt(n), txt(&f["family"])),
                    format!("{} · {} · {}", txt(&t[2]), txt(&t[3]), txt(&t[4])),
                    txt(&f["centroidM"]),
                    format!("{} / {}", txt(&f["compressionKn"]), txt(&f["tensionKn"])),
                    format!(
                        "{} / {} / {}",
                        txt(&f["compressionM2"]),
                        txt(&f["tensionM2"]),
                        txt(&f["separationM2"])
                    ),
                    format!(
                        "{} bei {}<br>{} bei {}",
                        txt(&f["minPressureKpa"]),
                        txt(&f["minAtM"]),
                        txt(&f["maxPressureKpa"]),
                        txt(&f["maxAtM"])
                    ),
                    txt(&f["peakLiftMm"]),
                    format!("{:.3e}", f["maxNodeResidualKn"].as_f64().unwrap()),
                ],
            );
        }
        ende(out);
        begrenzen(out)?;
    }
    Ok(())
}
fn gruppe(d: &V, z: &V, out: &mut String, label: &str) -> R<()> {
    if z["schema"] != "kionov.section-balance/1"
        || z["run"] != d["run"] && z["run"] != d["meshStudy"]["comparisonRun"]
    {
        return Err("Schnittbilanz gehört zu einem anderen Rechenstand.".into());
    }
    let _ = write!(out, "<h3>{label} · <code>{}</code></h3>", txt(&z["run"]));
    geschoss::ausgabe(d, z, out)?;
    polster(d, &z["pads"], &d["system"]["auflagerflaechen"], out, label)?;
    schub::felder(d, &z["shearRecovery"], &z["run"], out, label)?;
    for v in seq(&z["cuts"]) {
        let e = &v["plane"];
        if e["kasten"].is_object() {
            raum::ausgabe(d, v, out)?;
        } else {
            let _=write!(out,"<h4>{}</h4><p>Bezugspunkt {} m · lokale Achsen {} · Knoten auf der Ebene im negativen Bereich enthalten {} · {} Knoten</p>",txt(&e["name"]),txt(&e["punkt"]),txt(&v["axes"]),txt(&e["einschliessen"]),txt(&v["negativeNodes"]));
        }
        if seq(&v["cases"]).len() != seq(&d["cases"]).len() {
            return Err("Schnittfälle unvollständig.".into());
        }
        if v["loadBoundaryOpen"].is_string() {
            let _ = write!(
                out,
                "<p><b>Geometrische Lastgrenze offen</b> · {}</p>",
                txt(&v["loadBoundaryOpen"])
            );
        } else if seq(&v["cases"]).iter().any(|a| a["geometric"].is_object()) {
            out.push_str("<h5>Geometrische Lastgrenze</h5><p>Linienlasten, Flächenlasten und die Pressung der Auflagerflächen sind bis zur Schnittgrenze integriert. Die Änderung gegenüber der Knotenbilanz geht mit umgekehrtem Vorzeichen in die Schnittwirkung ein. Einzelkräfte und übrige Lager und Federn bleiben an den FE-Knoten. Der Gesamtlauf bleibt unverändert.</p>");
            tabelle(
                out,
                "Fall|Laständerung XYZ|Lasten XYZ|Lager XYZ|Schnitt XYZ|Schnitt lokal|Rest XYZ",
            );
            for a in seq(&v["cases"]) {
                let c = &a["geometric"];
                if !c.is_object() {
                    return Err("Geometrische Lastgrenze unvollständig.".into());
                }
                zeile(
                    out,
                    &[
                        txt(&a["case"]),
                        txt(&c["loadCorrection"]),
                        txt(&c["external"]),
                        txt(if c["correctedSupports"].is_array() {
                            &c["correctedSupports"]
                        } else {
                            &a["supports"]
                        }),
                        txt(&c["internal"]),
                        txt(&c["local"]),
                        txt(&c["residual"]),
                    ],
                )
            }
            ende(out);
            if !seq(&v["corrections"]).is_empty() {
                out.push_str("<details><summary>Lastanteile vor Kombination</summary>");
                tabelle(out, "Index ab 0|Bauteil|Basisfall|Änderung der Lasten XYZ");
                for a in seq(&v["corrections"]) {
                    zeile(
                        out,
                        &[
                            txt(&a["loadIndex"]),
                            txt(&a["member"]),
                            txt(&a["case"]),
                            txt(&a["delta"]),
                        ],
                    )
                }
                ende(out);
                out.push_str("</details>");
            }
        }
        out.push_str("<h5>Diskrete Knotenbilanz</h5>");
        tabelle(
            out,
            "Fall|Lasten XYZ|Lager XYZ|Schnitt XYZ|Schnitt lokal|Rest XYZ",
        );
        for (i, c) in seq(&v["cases"]).iter().enumerate() {
            if d["cases"][i] != c["case"] {
                return Err("Falscher Lastfall im Gebäudeschnitt.".into());
            }
            zeile(
                out,
                &[
                    format!("{} · {}", txt(&c["family"]), txt(&c["case"])),
                    txt(&c["external"]),
                    txt(&c["supports"]),
                    txt(&c["internal"]),
                    txt(&c["local"]),
                    txt(&c["residual"]),
                ],
            );
        }
        ende(out);
        out.push_str("<details><summary>Beiträge pro Bauteil in globalen Achsen</summary>");
        tabelle(out, "Fall|Bauteil|Kräfte und Momente XYZ");
        for c in seq(&v["cases"]) {
            for (id, w) in c["contributions"]
                .as_object()
                .ok_or("Fehlender Schnittbeitrag.")?
            {
                zeile(out, &[txt(&c["case"]), esc(id), txt(w)]);
            }
            begrenzen(out)?;
        }
        ende(out);
        out.push_str("</details>");
    }
    for v in seq(&z["lines"]) {
        let p = &v["line"];
        let _=write!(out,"<h4>{} · {}</h4><p>A {} m · B {} m · lokale Achsen n, −AB, z {} · Feldseite {} · Materiallänge {} m · belegte Intervalle ab A {} m · Streifen −n / +n {} m · Nettofläche {} m²</p>",txt(&p["name"]),txt(&p["id"]),txt(&p["a"]),txt(&p["b"]),txt(&v["axes"]),if p["positive_seite"]==true{"+"}else{"−"},txt(&v["solidM"]),txt(&v["spansM"]),txt(&p["band"]),txt(&v["stripAreaM2"]));
        if seq(&v["cases"]).len() != seq(&d["cases"]).len() {
            return Err("Linienfälle unvollständig.".into());
        }
        tabelle(
            out,
            "Fall|Integral XYZ|Integral lokal|Innere Randknotenkräfte XYZ|Streifenmittel N, M, Q",
        );
        for (i, c) in seq(&v["cases"]).iter().enumerate() {
            if d["cases"][i] != c["case"] {
                return Err("Falscher Lastfall in der Verformungslinie.".into());
            }
            zeile(
                out,
                &[
                    txt(&c["case"]),
                    txt(&c["global"]),
                    txt(&c["local"]),
                    txt(&c["edgeInternal"]),
                    txt(&c["stripsMean"]),
                ],
            );
        }
        ende(out);
        schub::linie(d, v, out)?;
        let u = &v["sectionReference"];
        if u["open"].is_string() {
            let _ = write!(out, "<p>{}</p>", txt(&u["open"]));
        }
        if u["fullWidth"] == true {
            let _=write!(out,"<h5>Gegenrechnung über die ganze Schale</h5><p>{} · {} Knoten auf der Linie. Knotenkräfte auf der negativen Seite mit umgekehrtem Vorzeichen, abzüglich der abgegrenzten Lastanteile. Einfluss von Punktlasten, Randknoten und Anschlüssen berücksichtigen. Die Differenz zum Spannungsintegral ist kein Gleichgewichtsrest.</p>",if u["followsEdges"]==true{"Durchgehende Netzkanten"}else{"Linie quert Elemente"},seq(&u["cutNodes"]).len());
            tabelle(out,"Fall|Knotenansatz XYZ|Lastkorrektur XYZ|Schnitt XYZ|Schnitt lokal|Spannungsintegral abzüglich Schnitt lokal");
            for h in seq(&v["cases"]) {
                let a = &h["sectionForce"];
                if !a.is_object() {
                    return Err("Schalenbeitrag fehlt.".into());
                }
                zeile(
                    out,
                    &[
                        txt(&h["case"]),
                        txt(&a["nodal"]),
                        txt(&a["loadCorrection"]),
                        txt(&a["global"]),
                        txt(&a["local"]),
                        txt(&a["stressMinusLocal"]),
                    ],
                );
            }
            ende(out);
        }
        if seq(&v["cases"])
            .iter()
            .any(|a| a["jointBalance"].is_object())
        {
            out.push_str("<h5>Lastübertragung an der Knotenreihe</h5><p>Beide Seiten in denselben Schnittachsen am Mittelpunkt, kN und kNm. Negativ abzüglich positiv entspricht den Lasten auf der Reihe plus Lager-, Nachbar- und Armkräften. Die Lastabgrenzung bezieht sich auf die geschnittene Schale. Das JSON enthält alle Knoten mit Hebelarmen aus den Weltpunkten.</p>");
            tabelle(out,"Fall|Feldseite +|Feldseite −|Sprung − abzüglich +|Last und Lager|Nachbarn und Arme|Rest lokal");
            for h in seq(&v["cases"]) {
                let a = &h["jointBalance"];
                if !a.is_object() {
                    return Err("Unvollständige Knotenreihe.".into());
                }
                let g = &a["geometric"];
                let (t, rest) = if g.is_object() {
                    (g, txt(&g["remainingLoad"]))
                } else {
                    (a, format!("diskret · {}", txt(&a["external"])))
                };
                zeile(
                    out,
                    &[
                        txt(&h["case"]),
                        txt(&t["positive"]),
                        txt(&t["negative"]),
                        txt(&t["negativeMinusPositive"]),
                        format!("{}<br>{}", rest, txt(&a["supports"])),
                        format!("{}<br>{}", txt(&a["adjacent"]), txt(&a["arms"])),
                        txt(&a["residual"]),
                    ],
                );
            }
            ende(out);
        }
        tabelle(out,"Fall|von bis [m]|Integral lokal um Linienmitte|Abschnittsmitte [m] · Integral lokal|Bilanz um Abschnittsmitte · Differenz Feld|Q Spitze [kN/m] bei x [m]|u normal [mm] bei x [m]|Relativ normal [mm] bei x [m]|Relativ Z [mm] bei x [m]");
        for c in seq(&v["cases"]) {
            for (i, h) in seq(&c["spans"]).iter().enumerate() {
                let pos = |n: &str, x: &str| format!("{} bei {}", txt(&h[n]), txt(&h[x]));
                zeile(
                    out,
                    &[
                        txt(&c["case"]),
                        txt(&v["spansM"][i]),
                        txt(&h["local"]),
                        format!("{}<br>{}", txt(&h["centerM"]), txt(&h["localAtCenter"])),
                        if h["balance"]["loadCorrection"].is_array() {
                            format!(
                                "{}<br>{}",
                                txt(&h["balance"]["local"]),
                                txt(&h["balance"]["stressMinusLocal"])
                            )
                        } else {
                            txt(&v["spanReferences"][i]["open"])
                        },
                        pos("shearKnM", "shearAtM"),
                        pos("normalMm", "normalAtM"),
                        pos("chordNormalMm", "chordAtM"),
                        pos("chordZMm", "chordZAtM"),
                    ],
                );
            }
        }
        ende(out);
        begrenzen(out)?;
    }
    Ok(())
}
pub(super) fn abschnitt(d: &V, out: &mut String) -> R<()> {
    let z = &d["sectionBalance"];
    let t = &d["meshStudy"]["ziel"];
    if z.is_null() && t.is_null() {
        return Ok(());
    }
    titel(
        out,
        "kontrollschnitt",
        "Gebäudeschnitte, Verformung und Rechenziele",
    );
    if t.is_object() {
        let _ = write!(
            out,
            "<p>{} Vergleichspaare. {}. Unvollständige Vergleiche {}.</p>",
            txt(&t["comparisons"]),
            if t["limits"].is_object() {
                format!("{} außerhalb der Projektvorgaben", txt(&t["exceeded"]))
            } else {
                "Toleranzen offen".into()
            },
            txt(&t["offen"])
        );
        if t["limits"].is_object() {
            let _=write!(out,"<p>Grenze = absoluter Anteil + relativer Anteil am größeren Betrag. Projektangaben {}.</p>",txt(&t["limits"]));
        }
        out.push_str("<p>Je Gruppe das Paar mit der größten Differenz abzüglich Toleranz, ohne Ziel die größte absolute Differenz. Zwei Netze liefern eine Empfindlichkeitskontrolle. Die Eignung des Modells und örtliche Spannungsspitzen sind gesondert zu beurteilen.</p>");
        if let Some(deckung) = t["coverage"].as_object().filter(|v| !v.is_empty()) {
            out.push_str("<h4>Verfeinerung am Bauteil</h4><p>Gezählt werden Ausgangselemente. Nur wenn alle überlappenden Zellen im Kontrollnetz eine kleinere Fläche oder Länge haben, zählt der Bereich als durchgehend verfeinert. Am unveränderten Netz wird nur die Wirkung von Änderungen im übrigen Modell gemessen. Der Anteil ist kein Genauigkeitswert.</p>");
            tabelle(out,"Bauteil|Elemente|Durchgehend feiner|Unverändert|Anders geteilt|Anteil an Länge oder Fläche");
            for (id, x) in deckung {
                zeile(
                    out,
                    &[
                        esc(id),
                        format!(
                            "{} → {}",
                            txt(&x["referenceElements"]),
                            txt(&x["refinedElements"])
                        ),
                        txt(&x["directlyRefined"]),
                        txt(&x["unchanged"]),
                        txt(&x["other"]),
                        format!(
                            "{:.2} % von {} {}",
                            x["shareByMeasure"]
                                .as_f64()
                                .ok_or("Anteil der Verfeinerung fehlt.")?
                                * 100.,
                            txt(&x["measure"]),
                            txt(&x["unit"])
                        ),
                    ],
                );
            }
            ende(out);
        }
        if let Some(familien) = t["families"].as_object().filter(|v| !v.is_empty()) {
            out.push_str("<h4>Netzempfindlichkeit nach Kombinationstyp</h4><p>Je Gruppe das Wertepaar mit dem größten Betrag der Abweichung abzüglich Toleranz. Beim Schubfeld gilt der quadratische Mittelwert der Differenzvektoren.</p>");
            tabelle(
                out,
                "Typ|Größe|Paare|Darüber|Bauteil oder Schnitt|Fall|Betrag Δ|Grenze",
            );
            for (name, werte) in familien {
                for (typ, w) in werte
                    .as_object()
                    .ok_or("Unklare Gruppe im Netzvergleich.")?
                {
                    let ziel = w["limit"].is_number();
                    zeile(
                        out,
                        &[
                            esc(name),
                            format!("{} · {}", esc(typ), txt(&w["component"])),
                            txt(&w["comparisons"]),
                            if ziel {
                                txt(&w["exceeded"])
                            } else {
                                "offen".into()
                            },
                            txt(&w["subject"]),
                            txt(&w["case"]),
                            format!("{} {}", txt(&w["absoluteDifference"]), txt(&w["unit"])),
                            if ziel {
                                txt(&w["limit"])
                            } else {
                                "offen".into()
                            },
                        ],
                    );
                }
                begrenzen(out)?;
            }
            ende(out);
        }
        for k in ["sections", "members"] {
            let Some(m) = t[k].as_object().filter(|v| !v.is_empty()) else {
                continue;
            };
            tabelle(
                out,
                "Bezug|Größe|Fall|Ort XYZ [m]|Ausgang → Kontrolle|Δ|Ziel|Bewertung",
            );
            for (id, werte) in m {
                for (art, h) in werte.as_object().ok_or("Leere Zielprüfung.")? {
                    let status = if h["limit"].is_null() {
                        "offen"
                    } else if h["exceeded"] == true {
                        "<b>überschritten</b>"
                    } else {
                        "im Zielbereich"
                    };
                    zeile(
                        out,
                        &[
                            esc(id),
                            format!(
                                "{} · {} · {}",
                                esc(art),
                                txt(&h["component"]),
                                txt(&h["side"])
                            ),
                            txt(&h["case"]),
                            txt(&h["xyzM"]),
                            format!(
                                "{} → {} {}",
                                txt(&h["reference"]),
                                txt(&h["refined"]),
                                txt(&h["unit"])
                            ),
                            txt(&h["delta"]),
                            txt(&h["limit"]),
                            status.into(),
                        ],
                    );
                }
                begrenzen(out)?;
            }
            ende(out);
        }
    } else if d["system"]["schnitte"]["grenzen"].is_object() {
        out.push_str("<p><b>Vorgegebene Ziele offen. Das Kontrollnetz fehlt.</b></p>");
    }
    if z.is_object() {
        out.push_str("<p>Je sechs Komponenten in kN und kNm. Die räumliche Ebene zeigt die Wirkung auf den negativen Teil. Lasten der Schalen folgen ihren diskreten FE-Knoten. Die Linienlasten der Stäbe werden am Schnitt aufgeteilt. Die Momentensumme gilt am gewählten Punkt.</p><p>Die Schalenlinie integriert die Schubkräfte affin und bei inneren Rotationen die Biegemomente quadratisch je Element. Bezug ist die Mitte A–B für alle Abschnitte. Am Rand steht zusätzlich die Summe innerer Elementkräfte einschließlich Eckknoten, ohne Abzug dort angreifender Lasten. Streifenmittel in Schalenachsen als Nx, Ny, Nxy, Mx, My, Mxy, Qx, Qy in kN/m und kNm/m. Die Verformung bezieht sich abschnittsweise auf die Sehne. Das JSON enthält sämtliche Stationen und Grenzwerte.</p>");
        if z["run"] != d["run"] {
            return Err("Abweichende Schnittprüfung.".into());
        }
        gruppe(d, z, out, "Ausgangsnetz")?;
        if d["meshStudy"].is_object() {
            let v = &d["meshStudy"]["sectionBalance"];
            if v["run"] != d["meshStudy"]["comparisonRun"] {
                return Err("Abweichende Gegenrechnung der Schnitte.".into());
            }
            gruppe(d, v, out, "Kontrollnetz")?;
        }
    }
    Ok(())
}
