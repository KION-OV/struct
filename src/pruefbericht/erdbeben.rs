//! Nachvollziehbare Eingangs- und Ergebnisgrößen der gerichteten Erdbebenfälle.
use super::*;

pub(super) fn zeigen(d: &V, out: &mut String) -> R<()> {
    let b = &d["seismicLateral"];
    if b.is_null() {
        return Ok(());
    }
    if b["run"] != d["run"] || b["designApproved"] != false || seq(&b["cases"]).len() != 32 {
        return Err("Stand oder Fallzahl der gerichteten Erdbebenrechnung stimmt nicht.".into());
    }
    let a = &b["input"];
    let v = &a["eingabe"];
    titel(
        out,
        "ersatzkraft",
        "EC8 · horizontale Ersatzkräfte im Gesamtmodell",
    );
    write!(
        out,
        "<p>{} · {} · {} · {}</p><p>{}</p>",
        txt(&v["land"]),
        txt(&v["region"]),
        txt(&v["ort"]),
        txt(&v["ausgabe"]),
        txt(&b["method"])
    )
    .unwrap();
    tabelle(out, "Annahme|Eingabe und Herkunft");
    for (name, w) in [
        ("Entscheidung", &v["grund"]),
        ("Boden", &v["boden"]),
        ("Bedeutung", &v["bedeutung"]),
        ("Gefährdung", &v["gefahr"]),
        ("Regeln und Fundstellen", &v["fundstelle"]),
        ("Steifigkeiten", &v["steifigkeit"]),
        ("Anwendbarkeit", &a["nachweis"]),
        ("Grundperioden", &a["periode"]),
        ("T₁ X/Y [s]", &a["t1"]),
        ("Spektrum [s, m/s²]", &v["spektrum"]),
        ("Dämpfung", &v["daempfung"]),
        ("λ X/Y", &b["lambda"]),
        ("Sd X/Y [m/s²]", &b["sd"]),
        ("Masse über der Basis [t]", &b["movingMassT"]),
        ("Ruhende Masse [t]", &b["baseMassT"]),
        ("Fb = Sd · m · λ [kN]", &b["baseShearKn"]),
        ("e/L", &v["exz"]),
        ("qd", &v["qd"]),
        ("ν", &v["nu"]),
        ("Driftgrenze", &v["grenze"]),
    ] {
        zeile(out, &[name.into(), txt(w)]);
    }
    if !seq(&v["spektrum"]["tabelle"]).is_empty() {
        zeile(
            out,
            &["TC für Tabellenkurve [s]".into(), txt(&a["tc_tabelle"])],
        );
    }
    ende(out);
    for o in seq(&b["open"]) {
        write!(out, "<p><b>Offen · {}</b></p>", txt(o)).unwrap();
    }
    tabelle(
        out,
        "Gewichtsfall|Gewicht kN|ψ₂|φ|Masse t|Ausgeschlossen|Grund",
    );
    for q in seq(&b["sources"]) {
        zeile(
            out,
            &[
                "case", "weightKN", "psi2", "phi", "massT", "excluded", "reason",
            ]
            .map(|k| txt(&q[k])),
        );
    }
    ende(out);
    tabelle(out,"Geschoss|z [m]|m [t]|Bandschwerpunkt [m]|Deckenzentrum [m]|Fi X/Y [kN]|e Y/X [m]|±Mz [kNm]|Zusatz zur Zentrierung [kNm]");
    for q in seq(&b["levels"]) {
        zeile(
            out,
            &[
                "name",
                "zM",
                "masseT",
                "bandmitteM",
                "deckenzentrumM",
                "fiKn",
                "armM",
                "mzKnm",
                "korrekturKnm",
            ]
            .map(|k| txt(&q[k])),
        );
    }
    ende(out);
    out.push_str("<p>Die Kombinationsfaktoren beziehen sich auf FX, FY, MZX und MZY. Pro Geschoss gilt Fi = Fb mi zi / Σ mj zj mit zi ab Basis. Mz = x Fy − y Fx. Das Korrekturpaar verlagert die Kraft von der Deckenmitte auf die horizontale Lage der Bandmasse.</p>");
    tabelle(out,"Fall|Richtungsfaktoren|Knoten max. ds|ds [mm]|Geschoss|Ptot [kN]|Vtot X/Y [kN]|Mittlere Drift X/Y [mm]|θ|ν dr/h paarweise|Schranke|Fehlende Paare");
    for q in seq(&b["cases"]) {
        for e in seq(&q["floors"]) {
            let mut z = ["case", "factors", "maxNode", "maxDsMm"]
                .map(|k| txt(&q[k]))
                .to_vec();
            z.extend(
                [
                    "name",
                    "pTotKn",
                    "vTotKn",
                    "meanDriftMm",
                    "theta",
                    "pairedReducedRatio",
                    "upperReducedRatio",
                    "unpaired",
                ]
                .map(|k| txt(&e[k])),
            );
            zeile(out, &z);
        }
    }
    ende(out);
    out.push_str("<h4>Stabilität je Richtung</h4><p>θ = Ptot · |dr| / (h · |Vtot|). Für die Einzelrichtung zählen die Kräfte mit der zugehörigen Torsion vor 100/30. Die Werte nach Kombination je Achse und die Resultierende oben sind zusätzliche Empfindlichkeitskontrollen. Der größte Kennwert löst die Warnung aus.</p>");
    tabelle(out,"Fall|Geschoss|h [m]|V einzeln X/Y [kN]|Drift einzeln X/Y [mm]|θ einzeln X/Y|θ kombiniert X/Y|θ max");
    for q in seq(&b["cases"]) {
        for e in seq(&q["floors"]) {
            let mut zeilen = vec![txt(&q["case"])];
            zeilen.extend(
                [
                    "name",
                    "hM",
                    "separateShearKn",
                    "separateDriftMm",
                    "thetaSeparate",
                    "thetaPerAxis",
                    "thetaMax",
                ]
                .map(|k| txt(&e[k])),
            );
            zeile(out, &zeilen)
        }
    }
    ende(out);
    out.push_str("<p>Bei θ &gt; 0,10 ist eine weitergehende Untersuchung erforderlich. Knotenwege und Schnittgrößen im Gesamtfall gehören zur linearen Rechnung der jeweiligen Kombination. Die seismischen Wege ds sind um die Schwerelasten bereinigt und mit qd skaliert. Die modalen Intervalle einer zusätzlichen Spektralrechnung dürfen nicht addiert werden.</p>");
    begrenzen(out)
}
