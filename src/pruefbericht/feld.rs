use super::*;

pub(super) fn abschnitt(d: &V, out: &mut String) -> R<()> {
    let b = &d["responseChecks"];
    if b.is_null() {
        return Ok(());
    }
    if b["run"] != d["run"] || b["schema"] != "kionov.field-check/1" || b["designApproved"] != false
    {
        return Err("Numerische Beurteilung gehört zu einem anderen Gebäudelauf.".into());
    }
    out.push_str("<h2>Numerische Grundlage der Bauteilnachweise</h2>");
    let teile = seq(&b["members"]);
    let offen = teile
        .iter()
        .filter(|v| v["meshCriteriaMet"] != true)
        .count();
    let _ = write!(
        out,
        "<p>{} von {} tragenden Teilen mit offener Netzkontrolle. {}</p>",
        offen,
        teile.len(),
        txt(&b["scope"])
    );
    out.push_str("<details><summary>Zuordnung und Überschreitungen je Bauteil</summary>");
    tabelle(out, "FEM-Bauteil|Material|Numerische Beurteilung");
    for t in teile {
        zeile(
            out,
            &[
                txt(&t["memberId"]),
                txt(&t["material"]),
                if t["meshCriteriaMet"] == true {
                    "Innerhalb der angegebenen Toleranzen".into()
                } else {
                    txt(&t["meshOpen"])
                },
            ],
        );
    }
    ende(out);
    out.push_str("</details>");
    for r in seq(&b["fields"]) {
        let _ = write!(
            out,
            "<h3>{} · {}</h3>",
            txt(&r["name"]),
            txt(&r["memberId"])
        );
        if !r["blocked"].is_null() {
            let _ = write!(out, "<p class='warn'>Offen · {}</p>", txt(&r["blocked"]));
        }
        let p = &r["input"];
        let _ = write!(
            out,
            "<p>{} · {}<br>Grenzwerte aus {}<br>Modellannahmen {}</p>",
            txt(&p["art"]),
            txt(&p["grundlage"]),
            txt(&p["grenzbeleg"]),
            txt(&p["ansatz"])
        );
        let _ = write!(
            out,
            "<details><summary>Eingabewerte und Bestätigung</summary><p>{}</p></details>",
            txt(p)
        );
        if !r["blocked"].is_null() {
            continue;
        }
        let _=write!(out,"<p>Bestätigung der Eingaben aktuell {} · {} Fälle · {} Überschreitungen<br>{}</p><p>Achsen {}<br>{}</p>",txt(&r["reviewCurrent"]),txt(&r["completeCases"]),txt(&r["exceeded"]),txt(&r["open"]),txt(&r["axes"]),txt(&r["method"]));
        let flaeche = matches!(p["art"].as_str(), Some("Schale" | "Beton"));
        out.push_str(if flaeche{"<p>Vektoren Nnn, Nnt, Qn, −Mnt, Mnn, Mz in kN/m und kNm/m. Schnittufer in Richtung n, x ab A.</p>"}else{"<p>Vektoren N, Vy, Vz, Mt, My, Mz in kN und kNm. Positives x-Schnittufer. Station ab A.</p>"});
        for (k, name) in [("rows", "Grundnetz"), ("refinedRows", "Kontrollnetz")] {
            if seq(&r[k]).is_empty() {
                continue;
            }
            let _ = write!(out, "<h4>{name}</h4>");
            tabelle(out,"Fall und Begleiter|Kriterium|Element · x m · Seite|XYZ m|Gleichzeitig|Wert|Grenze|η");
            for w in seq(&r[k]) {
                let i = w["caseIndex"].as_u64().ok_or("Feld · Fallindex fehlt.")? as usize;
                if d["cases"][i] != w["case"] {
                    return Err("Feld und Fall stimmen nicht überein.".into());
                }
                zeile(
                    out,
                    &[
                        format!("{} {}", txt(&w["case"]), txt(&w["companion"])),
                        txt(&w["label"]),
                        format!(
                            "{} · {} · {}",
                            txt(&w["element"]),
                            txt(&w["xM"]),
                            txt(&w["side"])
                        ),
                        txt(&w["xyzM"]),
                        txt(&w["simultaneous"]),
                        format!("{} {}", txt(&w["value"]), txt(&w["unit"])),
                        txt(&w["limit"]),
                        txt(&w["utilization"]),
                    ],
                );
            }
            ende(out);
            out.push_str("<details><summary>Rechenweg je Fund</summary>");
            for w in seq(&r[k]) {
                let _ = write!(
                    out,
                    "<p><b>{} · {} · x {} m</b><br>{}</p>",
                    txt(&w["case"]),
                    txt(&w["label"]),
                    txt(&w["xM"]),
                    txt(&w["details"])
                );
                begrenzen(out)?;
            }
            out.push_str("</details>");
        }
    }
    for w in seq(&d["concreteWallDesign"]["walls"]) {
        let p = &w["fieldPeak"];
        if let (Some(i), Some(j)) = (
            p["governingCaseRow"][0].as_u64(),
            p["governingCaseRow"][1].as_u64(),
        ) {
            let k = &w["cases"][i as usize];
            let f = &k["rows"][j as usize];
            let g = &f["fieldPeak"];
            let _=write!(out,"<h3>Örtliche Wandprüfung · {} · {}</h3><p>{} ausgewertete Stellen · {} · Element {} · XYZ {} m<br>Gleichzeitige N, M, Q je m {} · η {} · veränderliche Biegung {}<br>{}</p>",
                txt(&w["memberId"]),txt(&w["section"]),txt(&p["stations"]),txt(&k["combination"]["case"]),txt(&f["element"]),txt(&g["xyzM"]),txt(&g["wall"]),txt(&g["eta"]),txt(&p["variableMoments"]),txt(&p["scope"]));
        }
        let q = &w["fieldShear"];
        if q.is_null() {
            continue;
        }
        let i = q["governingCaseRow"][0].as_u64().ok_or("Wandfall fehlt.")? as usize;
        let j = q["governingCaseRow"][1]
            .as_u64()
            .ok_or("Wandzeile fehlt.")? as usize;
        let c = &w["cases"][i];
        let r = &c["rows"][j];
        let v = &r["fieldShear"];
        let vertex = v["governingVertex"].as_u64().ok_or("Wandrand fehlt.")? as usize;
        let f = &v["vertices"][vertex];
        let _=write!(out,"<h3>Wandfeld · {} · {}</h3><p>Maßgebende Stelle im angeschnittenen Element {} · {}<br>XYZ {} m · Qh, Qv {} kN/m · untere Grenze VRd,c {} kN/m<br>Σ |Q|/VRd,c am Mittelpunkt {} · Obergrenze im Zuschnitt {} · fehlender Widerstand {}<br>{}</p>",
        txt(&w["memberId"]),txt(&w["section"]),txt(&r["element"]),txt(&c["combination"]["case"]),txt(&f["xyzM"]),txt(&f["QhQv"]),txt(&v["VRdc"]),txt(&r["check"]["etaShearSum"]),txt(&v["eta"]),txt(&v["capacityMissing"]),txt(&q["scope"]));
    }
    begrenzen(out)
}
