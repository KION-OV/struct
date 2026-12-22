//! Lesbare Nachverfolgung der Lasten, der Idealisierung und der gleichzeitig
//! auftretenden Antwort aus den unveränderten Daten des Gesamtberichts.
use super::*;

fn punkte(l: &V) -> String {
    if seq(l).is_empty() {
        return "–".to_owned();
    }
    seq(l)
        .iter()
        .map(|p| format!("({})", txt(p)))
        .collect::<Vec<_>>()
        .join(" → ")
}
fn liste(out: &mut String, bez: &str, v: &V) {
    if !seq(v).is_empty() {
        let _ = write!(out, "<p><b>{}</b></p><ul>", esc(bez));
        for z in seq(v) {
            let _ = write!(out, "<li>{}</li>", txt(z));
        }
        out.push_str("</ul>");
    }
}
pub(super) fn system(d: &V, out: &mut String) -> R<()> {
    let s = &d["system"];
    let _ = write!(
        out,
        "<p>Netz · Teilung {} · Zielweite {} · {} Knoten · {} Stäbe · {} Schalen</p>",
        txt(&s["teilung"]),
        if s["zielweite"].is_number() {
            format!("{} m", txt(&s["zielweite"]))
        } else {
            "ohne Vorgabe".into()
        },
        seq(&d["pointsM"]).len(),
        seq(&d["bars"]).len(),
        seq(&d["faces"]).len()
    );
    if !seq(&s["verdichtung"]).is_empty() {
        tabelle(out,"Lokale Verdichtung|Bereich im Gebäude oder Strecke A–B in XYZ [m]|Radius oder Zugabe [m]|Halbierungen|Zusätzliche Halbierungen im Kontrollnetz");
        for b in seq(&s["verdichtung"]) {
            zeile(
                out,
                &[
                    txt(&b["id"]),
                    if b["raumzugabe_m"].is_number() {
                        "Alle Schalen im benannten Anschlussraum einschließlich Zugabe je Seite. Mitte und Achsen wie im Freischnitt.".into()
                    } else if b["kreis"].is_object() {
                        let k = &b["kreis"];
                        format!(
                            "{}{} · {}",
                            txt(&k["mitte"]),
                            if k["ende"].is_array() {
                                format!(" bis {}", txt(&k["ende"]))
                            } else {
                                String::new()
                            },
                            if k["raeumlich"] == true {
                                "alle Schalen im Abstand"
                            } else {
                                "nur diese Schale"
                            }
                        )
                    } else {
                        "Ganze Fläche".into()
                    },
                    txt(if b["raumzugabe_m"].is_number() {
                        &b["raumzugabe_m"]
                    } else {
                        &b["kreis"]["radius_m"]
                    }),
                    txt(&b["stufen"]),
                    if s["kontrollnetz"].is_object() {
                        txt(&b["zusaetzlich"])
                    } else {
                        "ohne Kontrollnetz".into()
                    },
                ],
            )
        }
        ende(out);
    }
    out.push_str("<h3>Statisches System und Anschlüsse</h3><p>Alle Geschosse werden gemeinsam gerechnet. Stäbe und Schalen sind über gemeinsame Freiheitsgrade des Netzes und ausdrücklich angesetzte Verbindungen gekoppelt. Achsen und Konturen in XYZ vor dem angegebenen Versatz, alle Längen in m. Die Übereinstimmung der idealisierten Anschlüsse mit der Ausführung ist am Projekt zu belegen.</p>");
    tabelle(
        out,
        "Kennung|Achse oder Rand|Öffnungen|Versatz XYZ|Stabgelenk A / B oder Bettung|Ansatz",
    );
    for t in seq(&s["teile"]).iter().filter(|v| v["rolle"] == "Tragend") {
        let mut rand = if !seq(&t["kontur"]).is_empty() {
            punkte(&t["kontur"])
        } else {
            punkte(&t["punkte"])
        };
        if t["bogen"].is_object() {
            let _ = write!(rand, "<br>Bogen {}", txt(&t["bogen"]));
        }
        let mut loch = seq(&t["loecher"])
            .iter()
            .chain(seq(&t["aussparungen"]))
            .map(punkte)
            .collect::<Vec<_>>()
            .join("<br>");
        if loch.is_empty() {
            loch = "–".into()
        }
        let frei = if t["flaeche"] == true {
            txt(&t["bettung"])
        } else {
            txt(&t["gelenke"])
        };
        zeile(
            out,
            &[
                txt(&t["id"]),
                rand,
                loch,
                txt(&t["versatz"]),
                frei,
                if t["verhalten"].is_null() {
                    "linear".into()
                } else {
                    txt(&t["verhalten"])
                },
            ],
        );
        begrenzen(out)?;
    }
    ende(out);
    if !seq(&d["rigidLinks"]).is_empty() {
        out.push_str("<h3>Starre Versatzarme</h3><p>Vektor vom Bezug zum Ende. Die Momentenübertragung enthält das Kreuzprodukt r × F.</p>");
        tabelle(
            out,
            "Bauteil|Bezug|Knoten am Bezug|Knoten am Ende|r XYZ [m]",
        );
        for v in seq(&d["rigidLinks"]) {
            zeile(
                out,
                &[
                    txt(&v["id"]),
                    txt(&v["ziel"]),
                    txt(&v["bezug"]),
                    txt(&v["ende"]),
                    txt(&v["vektor"]),
                ],
            );
        }
        ende(out);
    }
    if !seq(&s["linienlager"]).is_empty() {
        out.push_str("<h3>Linienlager</h3>");
        tabelle(
            out,
            "Name|Schale|Von / bis XYZ [m]|Gehalten XYZ|Feder pro Länge [kN/m²]|Gehalten φXYZ|Drehfeder pro Länge [kNm/(rad·m)]|Beleg",
        );
        for v in seq(&s["linienlager"]) {
            zeile(
                out,
                &[
                    txt(&v["name"]),
                    txt(&v["id"]),
                    format!("{} / {}", txt(&v["a"]), txt(&v["b"])),
                    txt(&v["fix"]),
                    txt(&v["feder"]),
                    if v["drehung"].is_object() {
                        txt(&v["drehung"]["fix"])
                    } else {
                        "frei".into()
                    },
                    if v["drehung"].is_object() {
                        txt(&v["drehung"]["feder"])
                    } else {
                        "–".into()
                    },
                    txt(&v["beleg"]),
                ],
            );
        }
        ende(out);
    }
    let lager = &d["lineSupports"];
    if !seq(&lager["cases"]).is_empty() {
        out.push_str("<h3>Reaktionen der Linienlager</h3><p>Die Summe enthält gemeinsame Fixierungen einmal. Sie sind getrennt von den eindeutig zugeordneten Linienanteilen ausgewiesen. Momente um den globalen Nullpunkt enthalten den Hebelarm der Kräfte. Die Zahlen beziehen sich ausschließlich auf die Linienlager.</p>");
        tabelle(
            out,
            "Fall|Linie|Kraft XYZ [kN]|Reines Reaktionsmoment XYZ [kNm]|Moment um Null XYZ [kNm]",
        );
        for fall in seq(&lager["cases"]) {
            for (i, l) in seq(&lager["lines"]).iter().enumerate() {
                zeile(
                    out,
                    &[
                        txt(&fall["fall"]),
                        txt(&l["name"]),
                        txt(&fall["anteile_kn"][i]),
                        txt(&fall["drehanteile_knm"][i]),
                        txt(&fall["moment_je_linie_um_null_knm"][i]),
                    ],
                );
            }
            zeile(
                out,
                &[
                    txt(&fall["fall"]),
                    "Summe inkl. gemeinsamer Knoten".into(),
                    txt(&fall["kraft_kn"]),
                    "–".into(),
                    txt(&fall["moment_um_null_knm"]),
                ],
            );
        }
        ende(out);
        if seq(&lager["cases"])
            .iter()
            .any(|f| !seq(&f["gemeinsam_gehalten"]).is_empty())
        {
            tabelle(
                out,
                "Fall|Gemeinsam gehaltener Knoten ab 0|Achse|Reaktion [kN bzw. kNm]",
            );
            for f in seq(&lager["cases"]) {
                for g in seq(&f["gemeinsam_gehalten"]) {
                    let achse = g[1]
                        .as_u64()
                        .and_then(|i| ["X", "Y", "Z", "φx", "φy", "φz"].get(i as usize).copied())
                        .unwrap_or("offen");
                    zeile(
                        out,
                        &[txt(&f["fall"]), txt(&g[0]), achse.into(), txt(&g[2])],
                    );
                }
            }
            ende(out);
        }
    }
    liste(out, "Änderungen und Revisionsabgleich", &s["aenderungen"]);
    begrenzen(out)
}

fn raumlasten(d: &V, out: &mut String) -> R<()> {
    let b = &d["system"]["raumlasten"];
    let l = &d["loadManager"];
    let x = &l["roomCheck"];
    if b.is_null() {
        out.push_str("<p>Der Entwurf enthält kein Lastbuch für Räume. Die einzeln angesetzten Lasten stehen bei den Einwirkungen.</p>");
        return Ok(());
    }
    if x["stand"] != b["stand"] || l["run"] != d["run"] {
        return Err("Lastbuch und Bericht haben verschiedene Stände.".into());
    }
    let _=write!(out,"<p>{} · {}<br>Raumbezüge in PLAN {} · Prüfwert <code>{}</code></p><p><b>Abgrenzung</b> {}<br><b>Andere Flächenansätze</b> {}<br><b>Eigengewicht</b> {}</p>",txt(&b["land"]),txt(&b["beleg"]),txt(&l["planRooms"]),txt(&b["stand"]),txt(&b["abgrenzung"]),txt(&b["abgleich"]),txt(&b["eigenbeleg"]));
    liste(
        out,
        "Offene Punkte und Hinweise zu den Lasten",
        &x["hinweise"],
    );
    super::lastplan::grundrisse(d, out)?;
    for a in seq(&l["assemblies"]) {
        let reflaeche = if a["perSlopeArea"] == true {
            "geneigte Fläche"
        } else {
            "Grundriss"
        };
        let _ = write!(
            out,
            "<h3>{} · G · {}</h3><p>{} · {} · angesetzt {}</p>",
            txt(&a["name"]),
            txt(&a["case"]),
            txt(&a["source"]),
            reflaeche,
            txt(&a["used"])
        );
        let quelle = &a["plan"];
        if quelle.is_object() {
            let _ = write!(
                out,
                "<p>PLAN · {} · {} · {}<br>Vorlage {} mm · Abweichungen {}</p>",
                txt(&quelle["revision"]),
                txt(&quelle["id"]),
                txt(&quelle["platte"]),
                txt(&quelle["lagen_mm"]),
                txt(&a["difference"])
            );
        }
        tabelle(
            out,
            "Schicht|Dicke mm|Wichte kN/m³|Direkt kN/m²|Anteil kN/m²|Beleg",
        );
        for q in seq(&a["layers"]) {
            let v = &q["input"];
            let direkt = v["direkt"].is_number();
            zeile(
                out,
                &[
                    txt(&v["material"]),
                    if direkt {
                        "–".into()
                    } else {
                        txt(&v["dicke_mm"])
                    },
                    if direkt {
                        "–".into()
                    } else {
                        txt(&v["wichte"])
                    },
                    txt(&v["direkt"]),
                    txt(&q["gkKNM2"]),
                    txt(&v["beleg"]),
                ],
            );
        }
        ende(out);
        let _ = write!(
            out,
            "<p>Dicke / 1000 × Wichte oder direktes Flächengewicht. Summe {} kN/m².</p>",
            txt(&a["gkKNM2"])
        );
        begrenzen(out)?;
    }
    if !seq(&b["klassen"]).is_empty() {
        out.push_str("<h3>Kategorien und Nutzlasten</h3><p>qk als Flächenlast, Qk als eigener örtlicher Lastfall. Die Klassenzuweisung belegt für sich keine örtliche Tragfähigkeit.</p>");
        tabelle(
            out,
            "Bezeichnung|Fall|Kategorie|qk kN/m²|Qk kN|Herkunft und Geltung",
        );
        for k in seq(&b["klassen"]) {
            let mut quelle = ["herkunft", "beleg", "bedingungen"]
                .iter()
                .filter(|&&key| k[key].as_str().is_some_and(|s| !s.is_empty()))
                .map(|&key| txt(&k[key]))
                .collect::<Vec<_>>()
                .join("<br>");
            if k["grenze"].is_number() {
                let _ = write!(
                    quelle,
                    "<br>Angabe zur Anwendungsgrenze {} {}",
                    txt(&k["grenze"]),
                    if k["tabelle"] == "A1" { "m" } else { "m²" }
                );
            }
            zeile(
                out,
                &[
                    txt(&k["name"]),
                    txt(&k["fall"]),
                    txt(&k["kategorie"]),
                    txt(&k["qk"]),
                    txt(&k["einzelkn"]),
                    quelle,
                ],
            );
        }
        ende(out);
    }
    if !seq(&x["raeume"]).is_empty() {
        out.push_str("<h3>Raumbuch und Flächenbilanz</h3><p>Grundriss in m². Raumkonturen werden mit den zugewiesenen Tragflächen geschnitten. Die Nettofläche lässt Öffnungen und Bereiche ohne tragende Auflage frei. Fallweise Kräfte nach unten positiv in kN. Getrennte Lastfälle nicht addieren.</p>");
        tabelle(
            out,
            "Geschoss / Raum|Zuordnung|Empfänger|Brutto|Abzug|Netto|Basisfälle kN|Abgrenzung",
        );
        for (i, q) in seq(&x["raeume"]).iter().enumerate() {
            let r = &b["raeume"][i];
            let zu = if q["ausgeschlossen"] == true {
                "Ausgenommen".into()
            } else {
                format!("G {}<br>Q {}", txt(&r["aufbau"]), txt(&r["klasse"]))
            };
            zeile(
                out,
                &[
                    format!(
                        "{} · {}<br>{} · {}",
                        txt(&r["geschoss"]),
                        txt(&r["nummer"]),
                        txt(&r["name"]),
                        txt(&r["nutzung"])
                    ),
                    zu,
                    txt(&r["traeger"]),
                    txt(&q["brutto"]),
                    txt(&q["abzug"]),
                    txt(&q["netto"]),
                    txt(&q["faelle"]),
                    format!("{}<br>{}", txt(&r["begruendung"]), txt(&r["lokal"])),
                ],
            );
            begrenzen(out)?;
        }
        ende(out);
        out.push_str("<h3>Ursprung und Grundrisse</h3>");
        tabelle(
            out,
            "Geschoss / Raum|Bezug|Quelle und Wände|Wirksame Eingabekontur XY [m]",
        );
        for v in seq(&b["raeume"]) {
            let p = &v["plan"];
            zeile(
                out,
                &[
                    format!("{} · {}", txt(&v["geschoss"]), txt(&v["nummer"])),
                    if p.is_object() {
                        format!("{} · {}", txt(&p["key"]), txt(&p["slot"]))
                    } else {
                        "Lokal".into()
                    },
                    if p.is_object() {
                        format!("{} · {}", txt(&p["revision"]), txt(&p["waende"]))
                    } else {
                        "–".into()
                    },
                    punkte(&v["rand"]),
                ],
            );
            begrenzen(out)?;
        }
        ende(out);
        tabelle(
            out,
            "Empfänger|Netto im Grundriss m²|Räumen zugewiesen m²|Rest m²|Reale Nettofläche m²|Raumlasten je Fall kN ohne Eigengewicht",
        );
        if let Some(decken) = x["decken"].as_object() {
            for (id, v) in decken {
                zeile(
                    out,
                    &[
                        esc(id),
                        txt(&v["platte"]),
                        txt(&v["zugeordnet"]),
                        txt(&v["frei"]),
                        txt(&v["oberflaeche"]),
                        txt(&v["raum_kn"]),
                    ],
                );
            }
        }
        ende(out);
    }
    out.push_str("<h3>Lastübertragung je Position</h3><p>Vertikale Kräfte nach unten positiv. Der Schwerpunkt liegt auf der Rechenfläche. Zusätzliche Teilflächen in XY sind beim jeweiligen Ansatz angegeben.</p>");
    tabelle(
        out,
        "Fall / Art|Position / Empfänger|Rechenweg|Schwerpunkt XYZ m|Kraft kN|Beleg",
    );
    for q in seq(&x["zeilen"]) {
        let z = &q["raum"];
        let mut weg = txt(&z["rechnung"]);
        if z["index"]
            .as_u64()
            .is_some_and(|i| z["kontur"] != b["raeume"][i as usize]["rand"])
            && !seq(&z["kontur"]).is_empty()
        {
            let _ = write!(weg, "<br>XY {} m", punkte(&z["kontur"]));
        }
        zeile(
            out,
            &[
                format!("{} · {}", txt(&q["fall"]), txt(&z["art"])),
                format!(
                    "{} · {}<br>{} → {}",
                    txt(&z["geschoss"]),
                    txt(&z["raum"]),
                    txt(&z["herkunft"]),
                    txt(&q["id"])
                ),
                weg,
                txt(&z["lage"]["schwerpunkt"]),
                txt(&z["gesamt_kn"]),
                if q["quelle"].as_str().is_some_and(|id| !id.is_empty()) {
                    format!("{}<br>Ursprung {}", txt(&z["quelle"]), txt(&q["quelle"]))
                } else {
                    txt(&z["quelle"])
                },
            ],
        );
        begrenzen(out)?;
    }
    ende(out);
    tabelle(out, "Geschoss|Basisfall|Lastbuch gesamt kN");
    for a in seq(&l["storeyLoads"]) {
        zeile(
            out,
            &[
                txt(&a["storey"]),
                txt(&a["case"]),
                txt(&a["managedGravityKN"]),
            ],
        );
    }
    ende(out);
    if !seq(&x["alternativ"]).is_empty() {
        liste(
            out,
            "Gegenseitig ausgeschlossene Laststellungen",
            &x["alternativ"],
        );
    }
    if !seq(&b["ersetzt"]).is_empty() {
        out.push_str("<h3>Ersetzte Lasten ohne Rechenanteil</h3>");
        out.push_str("<p>Der Vergleichswert ergibt sich aus der zurückgestellten Gleichlast und der heutigen realen Nettofläche der Platte. Er dient der Abgrenzung. Die Raumlasten je Fall stehen in der Empfängerbilanz. Eine andere Geometrie im Vorgängerstand kann zu abweichenden Werten geführt haben.</p>");
        tabelle(
            out,
            "Fall|Empfänger|Ursprung|XYZ kN/m²|Vergleich kN nach unten|Ansatz",
        );
        for (i, q) in seq(&b["ersetzt"]).iter().enumerate() {
            zeile(
                out,
                &[
                    txt(&q["fall"]),
                    txt(&q["id"]),
                    txt(&q["quelle"]),
                    txt(&q["v"]),
                    txt(&x["zurueckgestellt_kn"][i]),
                    txt(&q["modell"]),
                ],
            );
        }
        ende(out);
    }
    begrenzen(out)
}

pub(super) fn lastbuch(d: &V, out: &mut String) -> R<()> {
    titel(out, "lastbuch", "Lastmanager und Lastbilanz");
    raumlasten(d, out)?;
    let l = &d["loadManager"];
    if !seq(&l["unmarkedWeight"]).is_empty() {
        let _=write!(out,"<p><b>Eigengewicht abgleichen</b> Für folgende Teile fehlt eine eigene Kennzeichnung als automatisch oder manuell angesetztes Gewicht. Andere Gewichtsansätze und Ausnahmen prüfen.</p><p>{}</p>",txt(&l["unmarkedWeight"]));
    }
    out.push_str("<h3>Lastkontrolle am Gesamtmodell</h3><p>Vektoren in der Reihenfolge Fx, Fy, Fz in kN und Mx, My, Mz in kNm um den globalen Ursprung. Das Gleichgewicht enthält Lagerreaktionen und gegebenenfalls das Zusatzmoment aus Theorie II. Ordnung. Lineare Basislasten werden zusätzlich aus dem FE-Eingangsvektor aufsummiert. Basisfälle und freie Kombinationen sind keine Nachweisklassen.</p>");
    tabelle(
        out,
        "Fall|Zuordnung|Beiträge|Eingang am Netz|Zusatzmoment kNm|Gleichgewichtsrest",
    );
    for q in seq(&l["cases"]) {
        let t = crate::bauwerkslauf::titel(q["family"].as_str().unwrap_or_default());
        let eingang = if q["input"].is_array() {
            txt(&q["input"])
        } else {
            "–".into()
        };
        zeile(
            out,
            &[
                txt(&q["case"]),
                format!("{} · {}", esc(t), txt(&q["action"])),
                if q["factors"].is_object() {
                    txt(&q["factors"])
                } else {
                    format!(
                        "{} Lastzeilen, davon {} aus Lastbuch",
                        seq(&q["loadIndices"]).len(),
                        seq(&q["managedIndices"]).len()
                    )
                },
                eingang,
                txt(&q["secondOrderMoment"]),
                txt(&q["residual"]),
            ],
        );
        begrenzen(out)?;
    }
    ende(out);
    Ok(())
}
pub(super) fn kennwerte(d: &V, out: &mut String) -> R<()> {
    titel(
        out,
        "kennwerte",
        "Maßgebende Schnittgrößen und Verformungen",
    );
    let r = &d["buildingResponse"];
    let Some(familien) = r["familien"].as_object() else {
        out.push_str("<p>Dieser Bericht enthält keine zusammengefasste Auswertung.</p>");
        return Ok(());
    };
    if r["run"] != d["run"] {
        return Err("Kennwerte und Rechenstand widersprechen sich.".into());
    }
    out.push_str("<p>Jede Zeile enthält einen gleichzeitig aufgetretenen Vektor aus genau einem Fall. Minima und Maxima aus verschiedenen Zeilen bilden keinen gemeinsamen Lastzustand. Normalkraft und Momente beziehen sich auf die lokalen Bauteilachsen. Schalenwerte sind nach Elementmitten und einseitigen Eckwerten getrennt. Unterschiedliche lokale Richtungen sind bei der Zuordnung am Bauteil zu beachten. Einzelfälle und freie Kombinationen begründen keine Bemessungsfreigabe.</p>");
    liste(out, "Grenzen der Auswertung", &r["offen"]);
    let mut ordnung: Vec<_> = familien.iter().collect();
    ordnung.sort_by_key(|(name, _)| match name.as_str() {
        "ULS_STR" => 0,
        "SLS_CHAR" => 1,
        "SLS_FREQ" => 2,
        "SLS_QP" => 3,
        "BASIS" => 5,
        "FREI" => 6,
        _ => 4,
    });
    for (name, g) in ordnung {
        let _ = write!(
            out,
            "<h3>{} · {} Fälle</h3>",
            esc(crate::bauwerkslauf::titel(name)),
            seq(&g["faelle"]).len()
        );
        liste(
            out,
            "Nur Endkräfte, keine durchgehende Stationsauswertung",
            &g["nur_endkraefte"],
        );
        liste(out, "Nur Knotenwege verfügbar", &g["ohne_feldweg"]);
        for (art, bezug, folge) in [
            (
                "stab",
                "Stabschnittgrößen am positiven x-Ufer",
                "N Vy Vz [kN] · Mt My Mz [kNm]",
            ),
            (
                "schale",
                "Schalen je Breite · Elementmitten",
                "Nx Ny Nxy [kN/m] · Mx My Mxy [kNm/m] · Qx Qy [kN/m]",
            ),
            ("schalenrand","Querkraft an den Dreiecksecken, bei inneren Rotationen auch Momente an Kantenmitten · Betragsminima nur unter den jeweiligen Randwerten","Nx Ny Nxy [kN/m] · Mx My Mxy [kNm/m] · Qx Qy [kN/m]"),
            (
                "verschiebung",
                "Absolute Verschiebung",
                "ux uy uz [mm] · global",
            ),
            (
                "sehne",
                "Abstand zur verschobenen Sehne A–B des geraden Stabs",
                "Δux Δuy Δuz [mm] · global",
            ),
            (
                "auflager",
                "Reaktion am Auflagerknoten",
                "Rx Ry Rz [kN] · Mx My Mz [kNm] · global",
            ),
        ] {
            let Some(v) = g[art].as_object().filter(|v| !v.is_empty()) else {
                continue;
            };
            let _ = write!(out, "<h4>{bezug}</h4>");
            tabelle(
                out,
                &format!("Größe|Wert|Fall|Bauteil / Ort|XYZ [m]|{folge}"),
            );
            for (komp, paar) in v {
                let einheit = match art {
                    "sehne" | "verschiebung" => "mm",
                    "schale" | "schalenrand" if komp.starts_with('M') || komp.starts_with("|M") => "kNm/m",
                    "schale" | "schalenrand" => "kN/m",
                    _ if komp.starts_with('M') => "kNm",
                    _ => "kN",
                };
                for rand in ["min", "max"] {
                    let v = &paar[rand];
                    let o = &v["ort"];
                    let i = o["fall"].as_u64().ok_or("Ergebnisfall fehlt.")? as usize;
                    if d["cases"][i] != o["name"] {
                        return Err("Kennwert hat keinen zugehörigen Ergebnisfall.".into());
                    }
                    let mut ort = format!(
                        "{}<br>{} {}",
                        txt(&o["bauteil"]),
                        txt(&o["art"]),
                        txt(&o["index"])
                    );
                    if o["x_m"].is_number() {
                        let _ = write!(ort, " · x {} m", txt(&o["x_m"]));
                    }
                    ort.push_str(match o["seite"].as_str() {
                        Some("left") => " · aus x−",
                        Some("right") => " · aus x+",
                        Some("inside") => " · Feld",
                        Some("Ecke A")=>" · Ecke A",
                        Some("Ecke B")=>" · Ecke B",
                        Some("Ecke C")=>" · Ecke C",
                        _ => "",
                    });
                    zeile(
                        out,
                        &[
                            format!("{} {rand}", esc(komp)),
                            format!("{} {einheit}", txt(&v["wert"])),
                            txt(&o["name"]),
                            ort,
                            txt(&o["punkt_m"]),
                            txt(&o["gleichzeitig"]),
                        ],
                    );
                }
            }
            ende(out);
            begrenzen(out)?;
        }
    }
    Ok(())
}
