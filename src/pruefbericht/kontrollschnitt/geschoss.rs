use super::*;

// Gleiche Messstellen in beiden Netzen. Sämtliche Zeilen tragen ihren
// Lastfall, auch wenn der maßgebende Fall nach der Halbierung wechselt.
pub(super) fn ausgabe(d: &V, z: &V, out: &mut String) -> R<()> {
    let paare = seq(&z["movementPairs"]);
    let vorgabe = seq(&d["system"]["schnitte"]["wege"]);
    if paare.len() != vorgabe.len() {
        return Err("Messauftrag oder Wegauswertung unvollständig.".into());
    }
    if paare.is_empty() {
        return Ok(());
    }
    let code = if z["run"] == d["run"] {
        "messpaare"
    } else {
        "messpaare-kontrolle"
    };
    let _ = write!(
        out,
        "<h4 id='{code}'>Messpunktpaare · Geschosswege und Setzungen</h4>"
    );
    out.push_str("<p>Δu = u(B) − u(A) aus einem vollständigen Fall. Vektoren in globalem XYZ, Koordinaten in m, Wege in mm. Horizontal gilt der Betrag der beiden Komponenten in XY. Die Längenänderung ist die Projektion auf AB in erster Ordnung. Nur lotrechte Paare haben einen Wert für den Horizontalweg geteilt durch die Höhe. Eine Messlinie hat keine Steifigkeit.</p>");
    for (p, soll) in paare.iter().zip(vorgabe) {
        let s = &p["pair"];
        if s != soll
            || p["designApproved"] != false
            || seq(&p["cases"]).len() != seq(&d["cases"]).len()
        {
            return Err("Abweichende Messpunkte oder unvollständiger Vergleich.".into());
        }
        let _=write!(out,"<h4>{} · {}</h4><p>A {} in {} m<br>B {} in {} m<br>Länge {} m · Richtungseinheitsvektor {} · lotrecht {}<br>{}</p>",txt(&s["name"]),txt(&s["richtung"]),txt(&s["a"]["id"]),txt(&s["a"]["punkt"]),txt(&s["b"]["id"]),txt(&s["b"]["punkt"]),txt(&p["lengthM"]),txt(&p["axis"]),txt(&p["vertical"]),txt(&s["grundlage"]));
        let _=write!(out,"<p>Ansatz im Netz {}. Bei Stäben ist der Parameter der relative Ort im angegebenen Element. Bei Dreiecken sind die Gewichte den aufgeführten FE-Knoten zugeordnet.</p>",txt(&p["endpoints"]));
        out.push_str("<p>Für die Projektgrenze zählt der Betrag des gewählten Relativwegs vor jeder Zerlegung. Die kleinere von zwei positiven Vorgaben zählt. 0 bedeutet keine Vorgabe. Ein Überschreiten oder eine offene Netzprüfung erfordert eine gesonderte Beurteilung.</p>");
        tabelle(
            out,
            "GZG|Vorgabe mm|L geteilt durch|Maßgebender Fall|Weg mm|Grenze mm|Betrag / Grenze",
        );
        for (i, k) in ["SLS_CHAR", "SLS_FREQ", "SLS_QP"].iter().enumerate() {
            let wert = |q: &V| q["selectedMm"].as_f64().unwrap_or_default().abs();
            let fall = seq(&p["cases"])
                .iter()
                .filter(|q| q["family"] == *k)
                .max_by(|a, b| wert(a).total_cmp(&wert(b)));
            let q = fall.unwrap_or(&V::Null);
            let u = q["utilization"].as_f64().map_or_else(
                || "offen".into(),
                |u| {
                    if u > 1. {
                        format!("<strong>{} · überschritten</strong>", dez(u))
                    } else {
                        dez(u)
                    }
                },
            );
            zeile(
                out,
                &[
                    k.to_string(),
                    txt(&s["grenze_mm"][i]),
                    txt(&s["laenge_durch"][i]),
                    if fall.is_some() {
                        txt(&q["case"])
                    } else {
                        "Fälle fehlen".into()
                    },
                    txt(&q["selectedMm"]),
                    txt(&q["limitMm"]),
                    u,
                ],
            );
        }
        ende(out);
        out.push_str("<details><summary>Alle Messwerte im selben Lastfall</summary>");
        tabelle(out,"Fall und Gruppe|A absolut|B absolut|Δu XYZ|Betrag XY|Längs|Auswahl|Horizontal / Höhe ‰");
        for (i, q) in seq(&p["cases"]).iter().enumerate() {
            if q["case"] != d["cases"][i]
                || !q["selectedMm"].is_number()
                || q["rotation"].is_object() != p["reference"].is_object()
            {
                return Err("Zuordnung der Wegmessung fehlt.".into());
            }
            zeile(
                out,
                &[
                    format!("{} · {}", txt(&q["case"]), txt(&q["family"])),
                    txt(&q["aMm"]),
                    txt(&q["bMm"]),
                    txt(&q["relativeMm"]),
                    txt(&q["horizontalMm"]),
                    txt(&q["lengthChangeMm"]),
                    txt(&q["selectedMm"]),
                    txt(&q["relativeHorizontalMrad"]),
                ],
            );
        }
        ende(out);
        out.push_str("</details>");
        if let Some(t) = p["reference"].as_object() {
            let _=write!(out,"<p>Bezugsplatte {} · Schwerpunkt {} m · Nettofläche {} m² · {} Knoten und {} Dreiecke</p>",txt(&t["memberId"]),txt(&t["centreM"]),txt(&t["areaM2"]),txt(&t["nodeCount"]),txt(&t["faceCount"]));
            out.push_str("<details><summary>Kleine Starrkörperdrehung der Bezugsplatte</summary><p>Anteilige Flächen je Knoten, ein Drittel pro Dreieck. Ausgleich von u durch mittlere Verschiebung und ω × Radius vom Schwerpunkt. Drehanteil am Messpaar = ω × (B − A), Rest = Δu − Drehanteil. Große Abweichungen der Bezugsknoten stellen diese Idealisierung in Frage. Die Drehung beschreibt die Bewegung und liefert keine Ursache. Kein Abzug von der Prüfung.</p>");
            tabelle(out,"Fall|Mittel mm|ω XYZ mrad|Drehanteil mm|Restweg mm|Abweichung RMS und max. mm|Ort max. m");
            for q in seq(&p["cases"]) {
                let a = &q["rotation"];
                let f = &a["fit"];
                zeile(
                    out,
                    &[
                        txt(&q["case"]),
                        txt(&f["meanMm"]),
                        txt(&f["rotationMrad"]),
                        txt(&a["movementMm"]),
                        txt(&a["remainingMm"]),
                        format!(
                            "{} / {}",
                            txt(&f["rmsResidualMm"]),
                            txt(&f["largestResidualMm"])
                        ),
                        txt(&f["largestResidualAtM"]),
                    ],
                );
            }
            ende(out);
            out.push_str("</details>");
        }
        begrenzen(out)?;
    }
    Ok(())
}
