//! Druckbare Sicht auf denselben Berechnungsstand wie die JSON-Übergabe.
//! Weder die Anzeige noch der Dateiexport erteilen eine Freigabe.
use serde_json::Value as V;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    io::Write as _,
    path::Path,
};
mod bauteile;
mod bauwerk;
mod beleg;
mod diagramm;
mod erdbeben;
mod fach;
mod feld;
mod kontrollschnitt;
mod lastplan;
pub(crate) mod mappe;
mod material;
mod vergleich;
type R<T> = Result<T, String>;
const LIMIT: usize = 128 * 1024 * 1024;
fn esc(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn dez(x: f64) -> String {
    if x == 0. {
        return "0".into();
    }
    if x.abs() < 1e-10 {
        return if x > 0. {
            "&lt;1e−10"
        } else {
            "&gt;−1e−10"
        }
        .into();
    }
    if !(0.0001..1e8).contains(&x.abs()) {
        return format!("{x:.4e}").replace('.', ",");
    }
    format!("{x:.5}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn txt(v: &V) -> String {
    match v {
        V::String(y) if !y.is_empty() => esc(y),
        V::Bool(true) => "ja".into(),
        V::Bool(false) => "nein".into(),
        V::Number(y) => y.as_f64().map(dez).unwrap_or_default(),
        V::Array(a) if !a.is_empty() => a.iter().map(txt).collect::<Vec<_>>().join(" · "),
        V::Object(m) if !m.is_empty() => m
            .iter()
            .map(|(k, y)| format!("{} {}", esc(k), txt(y)))
            .collect::<Vec<_>>()
            .join(" · "),
        _ => "–".into(),
    }
}
fn seq(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn titel(out: &mut String, id: &str, name: &str) {
    let _ = write!(out, "<h2 id='{id}'>{name}</h2>");
}
fn tabelle(out: &mut String, titel: &str) {
    out.push_str("<div class='table'><table><thead><tr>");
    for t in titel.split('|') {
        let _ = write!(out, "<th>{}</th>", esc(t));
    }
    out.push_str("</tr></thead><tbody>");
}
fn zeile(out: &mut String, werte: &[String]) {
    out.push_str("<tr>");
    for w in werte {
        let _ = write!(out, "<td>{w}</td>");
    }
    out.push_str("</tr>");
}
fn ende(out: &mut String) {
    out.push_str("</tbody></table></div>");
}
fn begrenzen(out: &str) -> R<()> {
    if out.len() > LIMIT {
        Err("Der Druckbericht überschreitet 128 MiB. Bitte den vollständigen JSON-Bericht verwenden oder die Modellaufteilung prüfen.".into())
    } else {
        Ok(())
    }
}
fn kopf(d: &V, out: &mut String) -> R<()> {
    let s = &d["system"];
    let b = &d["designBasis"];
    let probe = d["fixtureOnly"] == true
        || d["syntheticAssumptions"] == true
        || s["norm"]["probe"] == true
        || d["source"]["beispiel"] == true;
    let status = if d["referenceOnly"] == true {
        "Rechenvergleich · idealisiertes Referenzmodell"
    } else if probe {
        "Synthetischer Rechenfall"
    } else if d["reviewed"] == true {
        "Ergebnis als geprüft markiert"
    } else {
        "Ergebnis ungeprüft"
    };
    let _=write!(out,"<!doctype html><html lang='de'><head><meta charset='utf-8'><meta name='viewport' content='width=device-width, initial-scale=1'><meta http-equiv='Content-Security-Policy' content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>{} · KIONOV.struct</title><style>{}</style></head><body><main id='anfang'><header><strong>KIONOV<span>.struct</span></strong><b>{status} · Keine Ausführungsfreigabe</b></header>",txt(&s["name"]),include_str!("pruefbericht/bericht.css"));
    let _=write!(out,"<p class='kicker'>Tragwerksplanung · Rechenbericht</p><h1>{}</h1><p>Projekt {} · Quelle {} · Fachrevision {} · Bearbeitung {}</p>",txt(&s["name"]),txt(&d["source"]["projekt_id"]),txt(&d["source"]["revision"]),txt(&s["revision"]),txt(&s["pruefer"]));
    if b.is_object() {
        let _ = write!(
            out,
            "<p class='basis'><strong>{} · {} · Generation {}</strong><br>{}<br>{}</p>",
            txt(&b["country"]),
            txt(&b["region"]),
            txt(&b["generation"]),
            txt(&b["basis"]),
            txt(&s["norm"]["geltung"])
        );
    } else {
        out.push_str("<p class='warn'>Keine klassifizierten Bemessungskombinationen. Freie Lastfälle und Kombinationen separat einordnen.</p>")
    }
    let _ = write!(out, "<p>{}</p>", txt(&s["annahmen"]));
    if s["innenrotation"] == true {
        out.push_str("<p><b>Isotrope Dreiecksschalen mit inneren Rotationen</b> · zwei eliminierte Drehungen je Element, Schubansatz nach Lee, Lee und Bathe (2014), Gl. 13–17, δ = 0,0001. N konstant, Q affin, M quadratisch. Mittelpunktwerte sind Flächenmittel, keine örtlichen Momentenextrema. Modell- und Netzabhängigkeit gesondert beurteilen.</p>");
    } else if !seq(&d["faces"]).is_empty() {
        out.push_str("<p>Standard-Schalenansatz mit Kantenschub. Konzentrierte Lasteinleitungen und einspringende Ecken gesondert prüfen.</p>");
    }
    out.push_str("<div class='zahlen'>");
    for (name, k) in [
        ("Knoten", "pointsM"),
        ("Stabelemente", "bars"),
        ("Schalenelemente", "faces"),
        ("Lager", "supportNodes"),
        ("Fälle", "cases"),
    ] {
        let _ = write!(
            out,
            "<div><strong>{}</strong>{name}</div>",
            seq(&d[k]).len()
        );
    }
    out.push_str("</div><nav><a href='#nachweise'>Nachweise</a><a href='#modell'>Modell</a><a href='#lastbuch'>Lastmanager</a><a href='#last'>Einwirkungen</a><a href='#kombi'>Kombinationen</a><a href='#kennwerte'>GZT und GZG</a><a href='#fem'>Gebäudelauf</a><a href='#reaktionen'>Lager</a><a href='#schnitt'>Schnittgrößen</a><a href='#details'>Fachberechnungen</a></nav>");
    if d["meshStudy"].is_object() {
        out.push_str("<p><a href='#netzstudie'>Gegenrechnung mit feinerem Netz</a></p>");
    }
    if d["memberEnvelopes"].is_object() {
        out.push_str(
            "<p><a href='#bauteilwerte'>Schnittgrößen und Verformungen je Bauteil</a></p>",
        );
    }
    if d["referenceComparison"].is_object() {
        out.push_str("<p><a href='#nachvollzug'>Systemableitung und Lastwege</a> · <a href='#lastbelege'>Lastquellen</a> · <a href='#referenzen'>Vergleich mit Berechnung oder Messung</a></p>");
    }
    if d["sectionBalance"].is_object() {
        out.push_str(
            "<p><a href='#kontrollschnitt'>Gebäudeschnitte, Verformung und Rechenziele</a></p>",
        );
    }
    diagramm::modell(d, out)?;
    let art = match d["analysis"].as_str() {
        Some("linear") => "Lineare Elastizität".to_string(),
        _ => txt(&d["analysis"]),
    };
    let _=write!(out,"<p class='klein'>{art} · {} Gleichungen · Rechenstand <code>{}</code><br>Quellstand <code>{}</code></p>",txt(&d["equations"]),txt(&d["run"]),txt(&d["source"]["digest"]));
    Ok(())
}
fn modell(d: &V, out: &mut String) -> R<()> {
    let s = &d["system"];
    titel(out, "modell", "Tragmodell und Lagerung");
    let q = &d["meshQuality"]["gesamt"];
    if q["triangles"].as_u64().unwrap_or_default() > 0 {
        tabelle(
            out,
            "Dreiecke|Netto m²|Kanten min. / max. m|Winkel min. °|Element|Formzahl max.|Element",
        );
        zeile(
            out,
            &[
                txt(&q["triangles"]),
                txt(&q["areaM2"]),
                format!("{} / {}", txt(&q["minEdgeM"]), txt(&q["maxEdgeM"])),
                txt(&q["minAngleDeg"]),
                txt(&q["smallestAngleFace"]),
                txt(&q["maxAspect"]),
                txt(&q["worstFace"]),
            ],
        );
        ende(out);
        out.push_str("<p>Formzahl = längste Kante geteilt durch die zugehörige Höhe. Elementnummern beginnen bei null. Die Netzangaben belegen keine Konvergenz. Last- und Lagerspitzen sind lokal zu untersuchen.</p>");
    }
    out.push_str("<p>Abmessungen in m, E in GPa, Wichte in kN/m³. Die Ausgangsgeometrie und die Zuordnung aller Knoten sind im JSON-Bericht enthalten.</p>");
    tabelle(
        out,
        "Kennung|Ebene|Rolle|Material|Typ|b · h oder t|E|ν|Wichte|Grund und Ersatz",
    );
    for v in seq(&s["teile"]) {
        let shell = v["flaeche"] == true;
        let abmessung = if shell {
            txt(&v["b"])
        } else {
            format!("{} · {}", txt(&v["b"]), txt(&v["h"]))
        };
        zeile(
            out,
            &[
                txt(&v["id"]),
                txt(&v["geschoss"]),
                txt(&v["rolle"]),
                txt(&v["material"]),
                if shell { "Schale" } else { "Stab" }.into(),
                abmessung,
                txt(&v["e_gpa"]),
                txt(&v["nu"]),
                txt(&v["wichte"]),
                ["grund", "ersatz", "offen"]
                    .iter()
                    .filter_map(|k| v[*k].as_str().filter(|x| !x.is_empty()).map(esc))
                    .collect::<Vec<_>>()
                    .join("<br>"),
            ],
        );
        begrenzen(out)?;
    }
    ende(out);
    if seq(&d["memberResults"])
        .iter()
        .any(|m| m["stiffness"].is_object())
    {
        out.push_str("<h3>Profilsteifigkeiten im Modell</h3>");
        tabelle(out, "Stab|A [m²]|Iy [m⁴]|Iz [m⁴]|J [m⁴]|G [kN/m²]");
        for v in seq(&d["memberResults"]) {
            let t = &v["stiffness"];
            if t.is_object() {
                zeile(
                    out,
                    &[
                        txt(&v["memberId"]),
                        txt(&t["areaM2"]),
                        txt(&t["IyM4"]),
                        txt(&t["IzM4"]),
                        txt(&t["torsionConstantM4"]),
                        txt(&t["shearModulusKNM2"]),
                    ],
                );
            }
        }
        ende(out);
    }
    out.push_str("<h3>Lager im globalen Koordinatensystem</h3><p>Freiheitsgrade in der Reihenfolge X, Y, Z, RX, RY, RZ. Federn in kN/m und kNm/rad.</p>");
    tabelle(
        out,
        "Ort XYZ [m]|Gehaltene Freiheitsgrade|Federsteifigkeiten",
    );
    for v in seq(&s["lager"]) {
        let gehalten = ["X", "Y", "Z", "RX", "RY", "RZ"]
            .iter()
            .zip(seq(&v["fix"]))
            .filter_map(|(a, b)| (*b == true).then_some(*a))
            .collect::<Vec<_>>()
            .join(", ");
        zeile(out, &[txt(&v["ort"]), gehalten, txt(&v["feder"])]);
    }
    ende(out);
    Ok(())
}
fn einwirkungen(d: &V, out: &mut String) -> R<()> {
    let s = &d["system"];
    titel(out, "last", "Einwirkungen und Lastansätze");
    out.push_str("<p>Einzellast in kN, Linienlast in kN/m, Flächenlast in kN/m². Einzelmomente in kNm. Eigengewicht entsteht aus Geometrie und Wichte.</p>");
    tabelle(
        out,
        "Fall|Ziel|Ansatz|Bezug|Kraftkomponenten|Moment|Angabe zur Herkunft",
    );
    let flaechen = seq(&s["teile"])
        .iter()
        .filter_map(|t| {
            if t["flaeche"] == true {
                t["id"].as_str()
            } else {
                None
            }
        })
        .collect::<BTreeSet<_>>();
    for v in seq(&s["lasten"]) {
        let eigen = v["eigengewicht"] == true;
        let brand = v["thermisch"] == true;
        let typ = if brand {
            "Temperaturbrand".into()
        } else if eigen && v["gewichtshoehe"].is_array() {
            format!("Eigengewicht · Höhenbereich {} m", txt(&v["gewichtshoehe"]))
        } else if eigen {
            "Eigengewicht".into()
        } else if !v["punkt"].is_null() {
            format!("Einzellast bei XYZ {} m", txt(&v["punkt"]))
        } else if let Some(q) = v.get("raum").filter(|q| !seq(&q["kontur"]).is_empty()) {
            format!(
                "{} · {} · Grundriss {} m²",
                txt(&q["raum"]),
                txt(&q["herkunft"]),
                txt(&q["lage"]["flaeche"])
            )
        } else if v["linie"].is_object() {
            let q = &v["linie"];
            format!(
                "Streckenlast in kN/m · von {} m nach {} m · Endfaktor {}",
                txt(&q["a"]),
                txt(&q["b"]),
                txt(&q["faktor_b"])
            )
        } else if flaechen.contains(v["id"].as_str().unwrap_or_default()) {
            "Flächenlast".into()
        } else {
            "Linienlast".into()
        };
        let wert = if brand || eigen {
            "–".into()
        } else {
            txt(&v["v"])
        };
        zeile(
            out,
            &[
                txt(&v["fall"]),
                txt(&v["id"]),
                typ,
                if brand {
                    "–"
                } else if v["lokal"] == true {
                    "lokal"
                } else {
                    "global"
                }
                .into(),
                wert,
                txt(&v["moment"]),
                txt(if brand {
                    &v["brandbeleg"]
                } else if v["raum"].is_object() {
                    &v["raum"]["quelle"]
                } else {
                    &v["quelle"]
                }),
            ],
        );
        begrenzen(out)?;
    }
    ende(out);
    if let Some(a) = s["norm"]["aktionen"].as_object() {
        out.push_str("<h3>Faktoren der Einwirkungen</h3><p>Maßgebend sind die in jeder Kombination tatsächlich verwendeten Faktoren. Die Eingaben gelten nur für das angegebene Regelwerk.</p>");
        tabelle(
            out,
            "Fall|Art|Kategorie|γ günstig · ungünstig|ψ₀ · ψ₁ · ψ₂|Gruppe|Quelle",
        );
        for (k, v) in a {
            zeile(
                out,
                &[
                    esc(k),
                    txt(&v["art"]),
                    txt(&v["kategorie"]),
                    if v["art"] == "Ad" {
                        "–".into()
                    } else {
                        txt(&v["gamma"])
                    },
                    txt(&v["psi"]),
                    txt(&v["gruppe"]),
                    txt(&v["quelle"]),
                ],
            );
        }
        ende(out);
    }
    titel(out, "kombi", "Einwirkungskombinationen");
    tabelle(
        out,
        "Fall|Gruppe|Gleichung|Leiteinwirkung|Gewichtete Grundfälle",
    );
    for v in seq(&d["designBasis"]["combinations"]) {
        let id = v["case"].as_str().ok_or("Kombinationskennung fehlt.")?;
        let werte = faktoren(&v["factors"]);
        zeile(
            out,
            &[
                esc(id),
                txt(&v["kind"]),
                txt(&d["combinationRules"][id]),
                txt(&v["leading"]),
                werte,
            ],
        );
        begrenzen(out)?;
    }
    for v in seq(&s["kombinationen"]) {
        zeile(
            out,
            &[
                txt(&v["name"]),
                "frei".into(),
                "–".into(),
                "–".into(),
                faktoren(&v["faktoren"]),
            ],
        );
    }
    ende(out);
    Ok(())
}
fn faktoren(v: &V) -> String {
    v.as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| format!("{} × {}", txt(v), esc(k)))
        .collect::<Vec<_>>()
        .join(" + ")
}

fn familie<'a>(d: &'a V) -> BTreeMap<&'a str, &'a str> {
    seq(&d["loadManager"]["cases"])
        .iter()
        .filter_map(|v| {
            Some((
                v["case"].as_str()?,
                crate::bauwerkslauf::titel(v["family"].as_str()?),
            ))
        })
        .chain(
            seq(&d["designBasis"]["combinations"])
                .iter()
                .filter_map(|v| Some((v["case"].as_str()?, v["kind"].as_str()?))),
        )
        .collect()
}
fn lauf(d: &V, out: &mut String) -> R<()> {
    titel(out, "fem", "Gleichgewicht und Verschiebungen");
    out.push_str("<p>Last- und Reaktionssummen in XYZ, Kräfte in kN, Momente in kNm. Die Knotenverschiebung ist der räumliche Betrag in mm. Knoten und Elemente sind wie in den Rechendaten ab null nummeriert.</p>");
    tabelle(out,"Fall|Einwirkungen XYZ|Momente XYZ|Reaktionen XYZ|Momente XYZ|Fehler im Rechenkern|max. Verschiebung [mm] · Knoten");
    let namen = seq(&d["cases"]);
    let daten = seq(&d["results"]);
    if namen.len() != daten.len() || namen.is_empty() {
        return Err("Rechenfälle sind unvollständig.".into());
    }
    for (name, r) in namen.iter().zip(daten) {
        let max = seq(&r["u"])
            .iter()
            .enumerate()
            .map(|(i, u)| {
                let wert = seq(u)
                    .iter()
                    .filter_map(V::as_f64)
                    .fold(0.0_f64, |sum, v| sum.hypot(v));
                (i, wert)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .ok_or("Knotenverschiebungen fehlen.")?;
        let tripel = |k: &str, start: usize| {
            (start..start + 3)
                .map(|i| txt(&r[k][i]))
                .collect::<Vec<_>>()
                .join(" · ")
        };
        zeile(
            out,
            &[
                txt(name),
                tripel("last", 0),
                tripel("last", 3),
                tripel("reaktion", 0),
                tripel("reaktion", 3),
                txt(&r["fehler"]),
                format!("{} · K{}", dez(max.1), max.0),
            ],
        );
        begrenzen(out)?;
    }
    ende(out);
    titel(out, "reaktionen", "Auflagerreaktionen");
    out.push_str("<p>Je Lager und Lastfall stehen die sechs gleichzeitigen globalen Reaktionskomponenten. Maßgebende Werte für die Gründung mit umgekehrtem Vorzeichen übernehmen und die Bezugshöhe berücksichtigen.</p>");
    tabelle(
        out,
        "Fall|Knoten|Ort XYZ [m]|Fx [kN]|Fy [kN]|Fz [kN]|Mx [kNm]|My [kNm]|Mz [kNm]",
    );
    for (name, r) in namen.iter().zip(daten) {
        if seq(&d["supportNodes"]).len() != seq(&r["lager"]).len() {
            return Err("Reaktionen und Auflageranzahl widersprechen sich.".into());
        }
        for (i, v) in seq(&d["supportNodes"]).iter().zip(seq(&r["lager"])) {
            let j = i.as_u64().ok_or("Auflagerknoten fehlt.")? as usize;
            if seq(v).len() != 6 {
                return Err("Reaktionswerte unvollständig.".into());
            }
            zeile(
                out,
                &[
                    txt(name),
                    format!("K{j}"),
                    txt(&d["pointsM"][j]),
                    txt(&v[0]),
                    txt(&v[1]),
                    txt(&v[2]),
                    txt(&v[3]),
                    txt(&v[4]),
                    txt(&v[5]),
                ],
            );
            begrenzen(out)?;
        }
    }
    ende(out);
    Ok(())
}
fn schnitt(d: &V, out: &mut String) -> R<()> {
    titel(out, "schnitt", "Schnittgrößen");
    let stab = seq(&d["memberResults"]);
    if !stab.is_empty() {
        out.push_str("<p>Jede Zeile enthält einen vollständigen Schnitt mit der angegebenen maßgebenden Komponente. Getrennte Minima und Maxima dürfen nicht zu einem künstlichen Lastvektor zusammengesetzt werden. Lokale Achsen, x ab Stabanfang in m, N und V in kN, Momente in kNm.</p>");
        for m in stab {
            let _ = write!(
                out,
                "<h3>Stab {} · Achse XYZ in m</h3><p>{} · Versatz {}</p>",
                txt(&m["memberId"]),
                txt(&m["axisM"]),
                txt(&m["offsetM"])
            );
            if let Some(h) = m["sectionExtremesByFamily"].as_object() {
                tabelle(out, "Gruppe|Extremum|Fall|x [m]|Seite|N|Vy|Vz|Mt|My|Mz");
                for (g, t) in h {
                    for k in ["N", "Vy", "Vz", "Mt", "My", "Mz"] {
                        for art in ["min", "max"] {
                            let extrem = &t[k][art];
                            let q = &extrem["sample"];
                            let v = &q["values"];
                            if seq(v).len() != 6 {
                                continue;
                            }
                            let seite = match q["side"].as_str() {
                                Some("right") => "rechts",
                                Some("left") => "links",
                                Some("inside") => "innen",
                                _ => "–",
                            };
                            zeile(
                                out,
                                &[
                                    esc(g),
                                    format!("{k} {art}"),
                                    txt(&extrem["case"]),
                                    txt(&q["xM"]),
                                    seite.into(),
                                    txt(&v[0]),
                                    txt(&v[1]),
                                    txt(&v[2]),
                                    txt(&v[3]),
                                    txt(&v[4]),
                                    txt(&v[5]),
                                ],
                            );
                        }
                    }
                    begrenzen(out)?;
                }
                ende(out);
            } else {
                out.push_str("<p class='warn'>Keine Schnitthülle entlang der Achse verfügbar. Endkräfte und Einzelergebnisse im JSON-Bericht prüfen.</p>")
            }
        }
    }
    let faces = seq(&d["faces"]);
    if !faces.is_empty() {
        out.push_str("<h3>Schalenmitten</h3><p>Je Teilfläche und Fallgruppe sind die größten Beträge der acht Komponenten mit ihrem Vorzeichen ausgewiesen. Jede Zeile enthält nur gleichzeitig auftretende Werte am selben Dreieck. Positive Momente ziehen im lokalen FEM-System an +Z. In der Bewehrungsplanung gilt für die Verlegung die umgekehrte Momentenkonvention. Membran- und Querkräfte in kN/m, Biege- und Drillmomente in kNm/m.</p>");
        let gruppen = familie(d);
        let mut zuordnung: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, t) in faces.iter().enumerate() {
            zuordnung
                .entry(t[2].as_str().ok_or("Flächenkennung fehlt.")?)
                .or_default()
                .push(i)
        }
        let komponente = ["Nx", "Ny", "Nxy", "Mx", "My", "Mxy", "Qx", "Qy"];
        for (k, ids) in zuordnung {
            let _=write!(out,"<h3>{} · {} Dreiecke</h3><p>Lokale Achsen x, y und z im Gebäudesystem XYZ<br>{}</p>",esc(k),ids.len(),seq(&d["surfaceAxesXYZ"][k]).iter().map(txt).collect::<Vec<_>>().join(" &nbsp; / &nbsp; "));
            let mut max = BTreeMap::<(&str, usize), (f64, usize, usize)>::new();
            for (j, (name, r)) in seq(&d["cases"]).iter().zip(seq(&d["results"])).enumerate() {
                let gruppe = gruppen
                    .get(name.as_str().unwrap_or_default())
                    .copied()
                    .unwrap_or("Freie Fälle");
                for &i in &ids {
                    let v = &r["mitte"][i];
                    for n in 0..8 {
                        let wert = v[n].as_f64().ok_or("Schalenresultate unvollständig.")?;
                        let alt = max.entry((gruppe, n)).or_insert((wert, j, i));
                        if wert.abs() > alt.0.abs() {
                            *alt = (wert, j, i)
                        }
                    }
                }
            }
            tabelle(
                out,
                "Gruppe|Betragsspitze|Fall|Element|Nx|Ny|Nxy|Mx|My|Mxy|Qx|Qy",
            );
            for ((g, n), (_, j, i)) in max {
                let mut werte = vec![
                    esc(g),
                    komponente[n].into(),
                    txt(&d["cases"][j]),
                    i.to_string(),
                ];
                werte.extend(seq(&d["results"][j]["mitte"][i]).iter().map(txt));
                zeile(out, &werte);
            }
            ende(out);
            begrenzen(out)?;
        }
    }
    Ok(())
}
fn html(d: &V) -> R<String> {
    if d["run"].as_str().is_none_or(str::is_empty)
        || d["run"] != d["system"]["bestaetigt"]
        || d["designApproved"] != false
    {
        return Err("Zum System fehlt der aktuelle, bestätigte Lauf.".into());
    }
    let mut out = String::new();
    kopf(d, &mut out)?;
    fach::uebersicht(d, &mut out)?;
    material::abschnitt(d, &mut out)?;
    bauwerk::kennwerte(d, &mut out)?;
    bauteile::ausgabe(d, &mut out)?;
    modell(d, &mut out)?;
    bauwerk::system(d, &mut out)?;
    beleg::system(d, &mut out)?;
    bauwerk::lastbuch(d, &mut out)?;
    einwirkungen(d, &mut out)?;
    beleg::lasten(d, &mut out)?;
    erdbeben::zeigen(d, &mut out)?;
    lauf(d, &mut out)?;
    schnitt(d, &mut out)?;
    kontrollschnitt::abschnitt(d, &mut out)?;
    vergleich::abschnitt(d, &mut out)?;
    beleg::referenz(d, &mut out)?;
    feld::abschnitt(d, &mut out)?;
    fach::details(d, &mut out)?;
    detailplanung(d, &mut out)?;
    let _=write!(out,"<footer><a href='#anfang'>KIONOV.struct · Nach oben</a><p>Rechenstand <code>{}</code></p><p>Der Druckbericht fasst den Modellstand und die Fachberechnungen zusammen. Die vollständigen numerischen Ausgangsdaten und alle Stützstellen sind im zugehörigen JSON-Bericht verfügbar. Änderungen am Modell oder an den Bemessungsdaten erfordern eine neue Auswertung.</p></footer></main></body></html>",txt(&d["run"]));
    begrenzen(&out)?;
    Ok(out)
}
pub fn speichern(path: &Path, d: &V) -> R<()> {
    if !path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("html"))
    {
        return Err("Neuen Dateinamen mit .html angeben.".into());
    }
    let data = html(d)?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{} · {e}", path.display()))?;
    file.write_all(data.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    if std::fs::read(path).map_err(|e| e.to_string())? != data.as_bytes() {
        return Err("Die HTML-Datei weicht beim Wiederlesen ab.".into());
    }
    Ok(())
}
fn detailplanung(d: &V, out: &mut String) -> R<()> {
    let f = &d["detailing"];
    if f.is_null() {
        return Ok(());
    }
    if f["schema"] != "kionov.struct-detailing/1"
        || f["run"] != d["run"]
        || f["designApproved"] != false
        || !f["release"].is_null()
    {
        return Err("Stand der Ausführungsplanung abweichend.".into());
    }
    titel(out, "ausfuehrung", "Ausführungsplanung");
    out.push_str("<p>Das Tragwerk enthält Fachentwürfe. Der Laufbezug beschreibt die Herkunft der Schnittgrößen. Für die Ausführung sind die Detailprüfungen und gesonderten Freigaben erforderlich.</p>");
    let e = &f["reinforcement"];
    if !e.is_null() {
        let _ = write!(
            out,
            "<h3>Bewehrung</h3><p>{} Zuordnungen · Entwurfsstand <code>{}</code></p>",
            txt(&e["items"]),
            txt(&e["digest"])
        );
        tabelle(out, "Bereich|Laufbezug|Rechenstände|Abgleich der Bemessung");
        for x in seq(&e["assignments"]) {
            let mut quellen = seq(&x["references"]).iter().map(txt).collect::<Vec<_>>();
            quellen.sort();
            quellen.dedup();
            let zustand = match x["state"].as_str() {
                Some("linked") => "Zugeordnet",
                Some("outdated") => "Veraltet · Ausgabe gesperrt",
                _ => "Kein Laufbezug",
            };
            zeile(
                out,
                &[
                    txt(&x["area"]),
                    zustand.into(),
                    quellen.join("<br>"),
                    txt(&x["basis"]["anlass"]),
                ],
            );
        }
        ende(out);
    }
    let h = &f["workshop"];
    if !h.is_null() {
        let _ = write!(
            out,
            "<h3>Holzwerkplanung und Abbund</h3><p>Entwurfsstand <code>{}</code></p>",
            txt(&h["digest"])
        );
        for z in seq(&h["outdated"]) {
            let _ = write!(out, "<p>Abgleich erforderlich · {}</p>", txt(z));
        }
        for g in seq(&h["assemblies"]) {
            let _ = write!(
                out,
                "<h4>{} · Revision {} · {} Stifte</h4>",
                txt(&g["group"]),
                txt(&g["revision"]),
                txt(&g["fasteners"])
            );
            tabelle(out,"Werkteil|Bauteil|Einbauort XYZ [mm]|Maße [mm]|Winkel [°]|Bohrungen|Geometrie bestätigt");
            for x in seq(&g["parts"]) {
                zeile(
                    out,
                    &[
                        "part",
                        "source",
                        "originMm",
                        "sizeMm",
                        "rotationDeg",
                        "drillings",
                        "geometryConfirmed",
                    ]
                    .map(|k| txt(&x[k])),
                );
            }
            ende(out);
            let _=write!(out,"<p>{} Prüfbefunde zu den Verbindungen. Details im JSON-Bericht und in der Werkplanung.</p>",seq(&g["findings"]).len());
            begrenzen(out)?;
        }
    }
    Ok(())
}
