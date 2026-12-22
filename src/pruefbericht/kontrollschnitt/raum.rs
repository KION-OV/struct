use super::*;

fn aufloesung(u: &V, out: &mut String) -> R<()> {
    let zeilen = seq(&u["meshResolution"]);
    if zeilen.is_empty() {
        return Ok(());
    }
    out.push_str("<h5>Netz am Schnittrand</h5><p>Für jedes Dreieck wird die Breite längs und quer zur Schnittlinie in der Schalenebene gemessen. Nur eine Verkleinerung in beiden Richtungen zählt als feiner. Die kritische Stelle zeigt das größte Verhältnis Kontrollnetz zu Grundnetz. Auf unveränderten Abschnitten belegt eine kleine Wertänderung keine Konvergenz.</p>");
    tabelle(out,"Schale|Kastenseite|Stücke vorher und nachher|Länge [m]|Feiner [m]|Gleiche Breiten [m]|Sonstige [m]|In beiden Richtungen feiner|Elemente vorher und nachher|Vorher längs und quer [m]|Nachher längs und quer [m]|Größtes Verhältnis|Von XYZ [m]|Bis XYZ [m]");
    for r in zeilen {
        let zahl = |n: &str| {
            r[n].as_f64()
                .filter(|x| *x >= 0. && x.is_finite())
                .ok_or_else(|| format!("Ungültiger Wert der Schnittauflösung bei {n}."))
        };
        let l = zahl("lengthM")?;
        let f = zahl("finerM")?;
        let gleich = zahl("sameM")?;
        let rest = zahl("otherM")?;
        let p = &r["critical"];
        if l <= 0.
            || (l - f - gleich - rest).abs() > 1e-8 * (1. + l)
            || (zahl("finerShare")? - f / l).abs() > 1e-9
            || r["fullyFiner"].as_bool() != Some(gleich == 0. && rest == 0.)
            || seq(&p["faces"]).len() != 2
            || seq(&p["referenceM"]).len() != 2
            || seq(&p["refinedM"]).len() != 2
            || seq(&p["fromM"]).len() != 3
            || seq(&p["toM"]).len() != 3
        {
            return Err(
                "Angaben zur Netzauflösung am Schnittrand unvollständig oder widersprüchlich."
                    .into(),
            );
        }
        let info = if r["fullyFiner"] == true {
            "ganze Länge".into()
        } else {
            format!("{:.3} % · offen", 100. * f / l)
        };
        zeile(
            out,
            &[
                txt(&r["member"]),
                txt(&r["side"]),
                txt(&r["pieces"]),
                txt(&r["lengthM"]),
                txt(&r["finerM"]),
                txt(&r["sameM"]),
                txt(&r["otherM"]),
                info,
                txt(&p["faces"]),
                txt(&p["referenceM"]),
                txt(&p["refinedM"]),
                txt(&p["largestRatio"]),
                txt(&p["fromM"]),
                txt(&p["toM"]),
            ],
        );
    }
    ende(out);
    Ok(())
}

pub(super) fn ausgabe(d: &V, v: &V, out: &mut String) -> R<()> {
    let p = &v["plane"];
    let k = &p["kasten"];
    let u = &v["boundary"];
    if u["schema"] != "kionov.joint-volume/1"
        || u["designApproved"] != false
        || seq(&v["cases"]).len() != seq(&d["cases"]).len()
        || !seq(&d["system"]["schnitte"]["ebenen"]).contains(p)
    {
        return Err("Anschlussraum und Prüfvorgabe stimmen nicht überein.".into());
    }
    let _=write!(out,"<h4>Anschlussraum · {}</h4><p>Mitte {} m · halbe Abmessungen {} m · Achsen {} · Randknoten innen {} · {} Knoten · {} Feldabschnitte</p><p>{}</p><p>{}</p>",
        txt(&p["name"]),txt(&p["punkt"]),txt(&k["halb_m"]),txt(&v["axes"]),txt(&p["einschliessen"]),txt(&v["negativeNodes"]),
        seq(&u["segments"]).len(),txt(&k["grundlage"]),txt(&u["method"]));
    for q in seq(&u["open"]) {
        let _ = write!(out, "<p><b>Offen</b> · {}</p>", txt(q));
    }
    out.push_str("<p>Q zeigt in die jeweils angegebene Schalennormale. Maßgeblich für die Bilanz ist der gemeinsame Freischnitt im FE-Modell. Beim Feldrest sind die geschnittenen Schalen durch ihre integrierten Spannungsresultierenden ersetzt. Der Feldrest macht die Abweichung sichtbar. Er ist keine zusätzliche Last.</p>");
    tabelle(out,"Fall|Geometrische Lastgrenze|Weg Mitte XYZ [mm]|Knotenrest F und M|Rest direktes Feld|Rest mit Q*|Rest nach Ausgleich F und M|Offen");
    for (j, a) in seq(&v["cases"]).iter().enumerate() {
        let b = &a["boundaryField"];
        if !b["members"].is_object()
            || a["case"] != d["cases"][j]
            || seq(&b["rawResidual"]).len() != 6
            || b["geometricLoads"].as_bool() != Some(a["geometric"].is_object())
        {
            return Err("Unvollständige Fälle im Anschlussraum.".into());
        }
        zeile(
            out,
            &[
                txt(&a["case"]),
                txt(&b["geometricLoads"]),
                txt(&b["centreUMm"]),
                txt(&a["residual"]),
                txt(&b["rawResidual"]),
                txt(&b["recoveredResidual"]),
                txt(&b["equilibratedResidual"]),
                txt(&b["open"]),
            ],
        );
    }
    ende(out);
    if seq(&u["segments"]).is_empty() {
        return Ok(());
    }
    aufloesung(u, out)?;
    out.push_str("<details><summary>Bilanz und Feld im selben Netz</summary><p>Feldintegration minus Freischnitt aus Knotenkräften und korrigierten Lasten. Reihenfolge Fx, Fy, Fz in kN und Mx, My, Mz in kNm. Die skalare Querkraft Q bezieht sich auf die jeweilige Schalennormale. In der Schalensumme werden nur XYZ-Komponenten addiert. Die Einzelkontrolle bleibt auch bei gegenläufigen Abweichungen erforderlich. Ohne geometrische Lastgrenze oder Projektziele bleibt die Bewertung offen.</p>");
    tabelle(out,"Fall|Schale|Feld|F und M aus Bilanz|F und M aus Feld|Differenz|Ziele ±|ΔQ [kN]|Ziel Q ± [kN]|Über Ziel");
    for a in seq(&v["cases"]) {
        let b = &a["boundaryField"];
        let werte = seq(&b["pathComparison"]);
        if werte.is_empty() || werte.len() < b["members"].as_object().unwrap().len() {
            return Err("Vergleich der Schnittwirkungen fehlt im Anschlussraum.".into());
        }
        for (z, voll) in werte
            .iter()
            .map(|z| (z, false))
            .chain(seq(&b["fluxComparison"]).iter().map(|z| (z, true)))
        {
            let einzeln = z["member"].is_string();
            if ["balance", "field", "difference"]
                .iter()
                .any(|k| seq(&z[*k]).len() != 6)
                || z["exceeded"].is_array() != (seq(&z["limits"]).len() == 6)
                || z["exceeded"].is_array() && b["geometricLoads"] != true
                || !z["recovered"].is_boolean()
                || (einzeln && !voll) != z["shearDifferenceKn"].is_number()
            {
                return Err("Unvollständige Prüfung von Bilanz und Feld.".into());
            }
            let ueber = match z["exceeded"].as_array() {
                Some(e) if e.is_empty() => "keine".into(),
                Some(_) => txt(&z["exceeded"]),
                None => "offen".into(),
            };
            zeile(
                out,
                &[
                    txt(&a["case"]),
                    if einzeln {
                        txt(&z["member"])
                    } else {
                        "Schalensumme".into()
                    },
                    if voll {
                        "F und M".into()
                    } else if z["recovered"] == true {
                        "mit Q*".into()
                    } else {
                        "direkt".into()
                    },
                    txt(&z["balance"]),
                    txt(&z["field"]),
                    txt(&z["difference"]),
                    txt(&z["limits"]),
                    txt(&z["shearDifferenceKn"]),
                    txt(&z["shearLimitKn"]),
                    ueber,
                ],
            );
        }
    }
    ende(out);
    out.push_str("</details>");
    herkunft(v, out)?;
    tabelle(out,"Fall|Schale|Normale XYZ|Länge [m]|Q Bilanz [kN]|Q Feld [kN]|Q* [kN]|Mittlerer Weg XYZ [mm]|Weg am größten Betrag [mm]|Ort XYZ [m]");
    for a in seq(&v["cases"]) {
        for (id, m) in a["boundaryField"]["members"].as_object().unwrap() {
            if seq(&m["balance"]).len() != 6
                || seq(&m["raw"]).len() != 6
                || m["lengthM"].as_f64().is_none_or(|x| x <= 0.)
            {
                return Err("Unvollständige Feldresultierende im Anschlussraum.".into());
            }
            zeile(
                out,
                &[
                    txt(&a["case"]),
                    esc(id),
                    txt(&m["normal"]),
                    txt(&m["lengthM"]),
                    txt(&m["balanceShearKn"]),
                    txt(&m["rawShearKn"]),
                    txt(&m["recoveredShearKn"]),
                    txt(&m["meanUMm"]),
                    txt(&m["peakUMm"]),
                    txt(&m["atM"]),
                ],
            );
        }
    }
    ende(out);
    if seq(&v["cases"]).iter().any(|a| {
        a["boundaryField"]["members"]
            .as_object()
            .is_some_and(|o| o.values().any(|m| m["shearBalance"].is_object()))
    }) {
        out.push_str("<details><summary>Ursache der Querkraftdifferenz in kN</summary><p>ΔQ ist der Feldwert abzüglich der Bilanz. Die Kantenanteile vergleichen die lineare Knotengewichtung mit der tatsächlichen Länge im Raum. Bei ΔQ* kommen die Beiträge aus verteilten Lasten und projizierten Knotenkräften hinzu. Die Lastgrenze gleicht die Anteile verteilter Einwirkungen und Drücke zwischen der diskreten und der geometrischen Bilanz aus. Weitere Anteile kommen etwa aus mit erfassten Versatzarmen. Ein kleiner Rechenrest bestätigt die Zerlegung. Die Abweichung selbst bleibt bestehen.</p>");
        tabelle(out,"Fall|Schale|Schale am Knoten|Lastgrenze|Weitere Anteile|ΔQ|Kanten Q|Rechenrest Q|ΔQ*|Kanten Q*|Fläche|Projektion|Rechenrest Q*");
        for a in seq(&v["cases"]) {
            for (id, m) in a["boundaryField"]["members"].as_object().unwrap() {
                let z = &m["shearBalance"];
                let mut row = vec![txt(&a["case"]), esc(id)];
                for k in [
                    "nodalKn",
                    "loadCorrectionKn",
                    "otherKn",
                    "rawDifferenceKn",
                    "rawEdgeKn",
                    "rawResidualKn",
                    "differenceKn",
                    "edgeKn",
                    "distributedKn",
                    "projectedKn",
                    "residualKn",
                ] {
                    if !z[k].is_number() && (m["recoveredShearKn"].is_number() || row.len() < 8) {
                        return Err(
                            "Unvollständige Zerlegung der Querkraft im Anschlussraum.".into()
                        );
                    }
                    row.push(txt(&z[k]));
                }
                zeile(out, &row);
            }
        }
        ende(out);
        out.push_str("<details><summary>Stärkste Kantenbeiträge je Schale</summary><p>Angabe der Endpunkte im Gesamtsystem. Zuerst bis zu vier Kanten mit dem größten absoluten Anteil an ΔQ*, dann bis zu vier weitere mit dem größten verbleibenden Anteil an ΔQ. Knotenindizes beginnen bei null und gelten jeweils für dieses Netz.</p>");
        tabelle(
            out,
            "Fall|Schale|Knoten|Von [m]|Bis [m]|Anliegende FE|Anteil ΔQ [kN]|Anteil ΔQ* [kN]",
        );
        for a in seq(&v["cases"]) {
            for (id, m) in a["boundaryField"]["members"].as_object().unwrap() {
                let z = &m["shearBalance"];
                for e in seq(&z["largestEdges"]) {
                    zeile(
                        out,
                        &[
                            txt(&a["case"]),
                            esc(id),
                            txt(&e["nodes"]),
                            txt(&e["aM"]),
                            txt(&e["bM"]),
                            txt(&e["faces"]),
                            txt(&e["rawKn"]),
                            txt(&e["recoveredKn"]),
                        ],
                    );
                }
                zeile(
                    out,
                    &[
                        txt(&a["case"]),
                        esc(id),
                        "Übrige".into(),
                        String::new(),
                        String::new(),
                        String::new(),
                        txt(&z["remainingRawKn"]),
                        txt(&z["remainingKn"]),
                    ],
                );
            }
        }
        ende(out);
        out.push_str("</details></details>");
    }
    out.push_str("<details><summary>Alle Kräfte und Momente um die Mitte</summary><p>Reihenfolge Fx, Fy, Fz in kN und Mx, My, Mz in kNm. Die Einzelbeiträge jeder Seite gelten für das direkte Feld.</p>");
    tabelle(
        out,
        "Fall|Schale|Bilanz|Feld|Feld mit Q*|Längstes Stück [m]|Projektion|Ecke",
    );
    for a in seq(&v["cases"]) {
        for (id, m) in a["boundaryField"]["members"].as_object().unwrap() {
            zeile(
                out,
                &[
                    txt(&a["case"]),
                    esc(id),
                    txt(&m["balance"]),
                    txt(&m["raw"]),
                    txt(&m["recovered"]),
                    txt(&m["maxPieceM"]),
                    txt(&m["projection"]),
                    txt(&m["corner"]),
                ],
            );
        }
    }
    ende(out);
    tabelle(
        out,
        "Fall|Schale|Seite|Länge [m]|Teilstücke|Q [kN]|Q* [kN]|Feld XYZ [kN, kNm]",
    );
    for a in seq(&v["cases"]) {
        for (id, m) in a["boundaryField"]["members"].as_object().unwrap() {
            for (name, t) in m["sides"]
                .as_object()
                .ok_or("Seitenangaben im Anschlussraum fehlen.")?
            {
                zeile(
                    out,
                    &[
                        txt(&a["case"]),
                        esc(id),
                        esc(name),
                        txt(&t["lengthM"]),
                        txt(&t["pieces"]),
                        txt(&t["rawShearKn"]),
                        txt(&t["recoveredShearKn"]),
                        txt(&t["raw"]),
                    ],
                );
            }
        }
        begrenzen(out)?;
    }
    ende(out);
    out.push_str("</details>");
    Ok(())
}

fn herkunft(v: &V, out: &mut String) -> R<()> {
    let mut aktiv = false;
    for a in seq(&v["cases"]) {
        let t = &a["boundaryField"];
        for (id, m) in t["members"].as_object().ok_or("Schalenbeiträge fehlen.")? {
            let z = &m["fluxBalance"];
            if z.is_null() && m["equilibrated"].is_null() {
                continue;
            }
            if !z.is_object()
                || seq(&m["equilibrated"]).len() != 6
                || !seq(&t["fluxComparison"])
                    .iter()
                    .any(|q| q["member"] == id.as_str() && q["field"] == m["equilibrated"])
            {
                return Err(
                    "Der Rechenweg des Kraft- und Momentenausgleichs ist unvollständig.".into(),
                );
            }
            if !aktiv {
                aktiv = true;
                out.push_str("<details><summary>Kräfte und Momente bis zur Netzkante zurückverfolgen</summary><p>Jeweils global Fx, Fy, Fz in kN und Mx, My, Mz in kNm um die Raummitte. Knotenarbeit, Divergenz und Kantenbeiträge ergeben mit Lastgrenze und weiteren Anteilen die Felddifferenz. Beim Ausgleich lassen sich Knotenarbeit und Divergenz gemeinsam aus den verteilten Lasten, der Projektion und dem Hebelarm der Randkräfte nachrechnen. Die Felder dienen der Gleichgewichtskontrolle. Sie liefern keine Bemessungsspannungen.</p>");
            }
            let _=write!(out,"<h5>{} · {}</h5><p>Lastgrenze {} · weitere Anteile {} · Eckverteilung {} · Knotenprojektion {}</p>",
                txt(&a["case"]),esc(id),txt(&z["loadBoundary"]),txt(&z["other"]),txt(&m["fluxCorner"]),txt(&m["fluxProjected"]));
            tabelle(
                out,
                "Verfahren|Δ zur Bilanz|Knotenarbeit|Divergenz|Kanten|Rechenrest|Übrige Kanten",
            );
            for (name, k) in [
                ("Direkt", "direct"),
                ("Mit Q*", "withShear"),
                ("Kraft und Moment", "equilibrated"),
            ] {
                let r = &z[k];
                let sp = [
                    "difference",
                    "localWork",
                    "divergence",
                    "edges",
                    "residual",
                    "unlistedEdges",
                ];
                if sp.iter().any(|h| seq(&r[*h]).len() != 6) {
                    return Err("Komponenten der Feldzerlegung fehlen.".into());
                }
                let mut reihe = vec![name.to_string()];
                reihe.extend(sp.map(|h| txt(&r[h])));
                zeile(out, &reihe);
            }
            ende(out);
            let _=write!(out,"<p>Verteilt {} · projiziert {} · Hebelarm {} · Rechenrest {}. Größte Kantenanteile jeder Komponente aus {} Kanten.</p>",txt(&z["distributed"]),txt(&z["projected"]),txt(&z["transfer"]),txt(&z["loadResidual"]),txt(&z["edgeCount"]));
            tabelle(out, "Knoten|Von und bis [m]|Direkt|Mit Q*|Mit Ausgleich");
            for e in seq(&z["dominant"]) {
                zeile(
                    out,
                    &[
                        txt(&e["nodes"]),
                        format!("{} → {}", txt(&e["aM"]), txt(&e["bM"])),
                        txt(&e["direct"]),
                        txt(&e["withShear"]),
                        txt(&e["equilibrated"]),
                    ],
                );
            }
            ende(out);
            tabelle(out, "Seite|Länge [m]|Direkt|Mit Ausgleich");
            for (k, y) in m["sides"].as_object().ok_or("Schnittseiten fehlen.")? {
                zeile(
                    out,
                    &[
                        esc(k),
                        txt(&y["lengthM"]),
                        txt(&y["raw"]),
                        txt(&y["equilibrated"]),
                    ],
                );
            }
            ende(out);
        }
    }
    if aktiv {
        out.push_str("</details>");
    }
    Ok(())
}
