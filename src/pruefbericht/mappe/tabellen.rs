use super::*;
fn name(k: &str) -> V {
    V::String(k.into())
}
fn anzahl(row: &V, n: usize, kontext: &str) -> R<()> {
    if seq(row).len() == n {
        Ok(())
    } else {
        Err(format!("Unvollständige {} im Bericht.", kontext))
    }
}
pub(super) fn erstellen(p: &Path, d: &V, f: &mut Vec<Datei>) -> R<()> {
    let b = &d["loadManager"]["verification"];
    anzahl(&b["cases"], seq(&d["cases"]).len(), "Lastkontrollen")?;
    let mut t=Tabelle::neu(p,f,"01-Faelle","Index;Fall;Familie;Fuehrend;Faktoren;Fx_kN;Fy_kN;Fz_kN;Mx_kNm;My_kNm;Mz_kNm;Rx_kN;Ry_kN;Rz_kN;MRx_kNm;MRy_kNm;MRz_kNm;Delta_Fx_kN;Delta_Fy_kN;Delta_Fz_kN;Delta_Mx_kNm;Delta_My_kNm;Delta_Mz_kNm");
    for (i, c) in seq(&b["cases"]).iter().enumerate() {
        if c["case"] != d["cases"][i] {
            return Err("Reihenfolge der Lastkontrollen abweichend.".into());
        }
        let typ = seq(&d["designBasis"]["combinations"])
            .iter()
            .find(|q| q["case"] == c["case"])
            .map(|q| &q["kind"])
            .unwrap_or(&V::Null);
        t.zeile(
            &[
                &V::from(i),
                &c["case"],
                typ,
                &c["leadingGroup"],
                &c["factors"],
            ],
            &[(&c["applied"], 6), (&c["reaction"], 6), (&c["residual"], 6)],
        )?;
    }
    t.ende()?;
    let mut t = Tabelle::neu(
        p,
        f,
        "02-Knoten",
        "Fall;Knoten;X_m;Y_m;Z_m;ux_mm;uy_mm;uz_mm;rx_rad;ry_rad;rz_rad",
    );
    for (k, c) in seq(&d["results"]).iter().enumerate() {
        for g in ["u", "drehung"] {
            anzahl(&c[g], seq(&d["pointsM"]).len(), "Knotenwerte")?;
        }
        for (i, p) in seq(&d["pointsM"]).iter().enumerate() {
            t.zeile(
                &[&d["cases"][k], &V::from(i)],
                &[(p, 3), (&c["u"][i], 3), (&c["drehung"][i], 3)],
            )?;
        }
    }
    t.ende()?;
    let mut t = Tabelle::neu(
        p,
        f,
        "03-Auflager",
        "Fall;Knoten;X_m;Y_m;Z_m;Rx_kN;Ry_kN;Rz_kN;Mx_kNm;My_kNm;Mz_kNm",
    );
    for (k, c) in seq(&d["results"]).iter().enumerate() {
        anzahl(&c["lager"], seq(&d["supportNodes"]).len(), "Lagerwerte")?;
        for (i, j) in seq(&d["supportNodes"]).iter().enumerate() {
            let n = j.as_u64().ok_or("Lagerindex fehlt.")? as usize;
            t.zeile(
                &[&d["cases"][k], j],
                &[(&d["pointsM"][n], 3), (&c["lager"][i], 6)],
            )?;
        }
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"04-Stabenden","Fall;Bauteil;Element;Knoten_A;Knoten_B;N_A_kN;Vy_A_kN;Vz_A_kN;Mt_A_kNm;My_A_kNm;Mz_A_kNm;N_B_kN;Vy_B_kN;Vz_B_kN;Mt_B_kNm;My_B_kNm;Mz_B_kNm");
    for (k, c) in seq(&d["results"]).iter().enumerate() {
        anzahl(&c["enden"], seq(&d["bars"]).len(), "Stabenden")?;
        for (i, x) in seq(&c["enden"]).iter().enumerate() {
            let bar = &d["bars"][i];
            t.zeile(
                &[&d["cases"][k], &bar[4], &V::from(i), &bar[0], &bar[1]],
                &[(x, 12)],
            )?;
        }
    }
    t.ende()?;
    let mut t = Tabelle::neu(
        p,
        f,
        "05-Stabschnitte",
        "Fall;Bauteil;Element;Station_m;Seite;N_kN;Vy_kN;Vz_kN;Mt_kNm;My_kNm;Mz_kNm",
    );
    for a in seq(&d["memberResults"]) {
        for c in seq(&a["sectionForces"]["cases"]) {
            for q in seq(&c["samples"]) {
                t.zeile(
                    &[
                        &c["case"],
                        &a["memberId"],
                        &q["elementIndex"],
                        &q["xM"],
                        &q["side"],
                    ],
                    &[(&q["values"], 6)],
                )?;
            }
        }
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"06-Schalenmitten","Fall;Bauteil;Element;Knoten;Nx_kN_m;Ny_kN_m;Nxy_kN_m;Mx_kNm_m;My_kNm_m;Mxy_kNm_m;Qx_kN_m;Qy_kN_m");
    for (k, c) in seq(&d["results"]).iter().enumerate() {
        anzahl(&c["mitte"], seq(&d["faces"]).len(), "Schalenwerte")?;
        for (i, x) in seq(&c["mitte"]).iter().enumerate() {
            let face = &d["faces"][i];
            t.zeile(
                &[&d["cases"][k], &face[2], &V::from(i), &face[0]],
                &[(x, 8)],
            )?;
        }
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"07-Huellen","Bauteil;Geschoss;Familie;Ort;Groesse;Grenze;Wert;Fall;XYZ_m;Station_m;Seite;Vollstaendiger_Vektor;Achsen_xyz");
    if let Some(m) = d["memberEnvelopes"]["members"].as_object() {
        for (id, a) in m {
            let Some(familien) = a["response"]["familien"].as_object() else {
                continue;
            };
            for (g, w) in familien {
                for art in [
                    "stab",
                    "schale",
                    "schalenrand",
                    "verschiebung",
                    "sehne",
                    "auflager",
                ] {
                    let Some(werte) = w[art].as_object() else {
                        continue;
                    };
                    for (n, p) in werte {
                        for k in ["min", "max"] {
                            let h = &p[k]["ort"];
                            let i =
                                h["fall"].as_u64().ok_or("Hüllenwert ohne Fallnummer.")? as usize;
                            if h["bauteil"] != id.as_str() || d["cases"][i] != h["name"] {
                                return Err(format!(
                                    "Hüllenwert für {id} nicht eindeutig zuordenbar."
                                ));
                            }
                            t.zeile(
                                &[
                                    &name(id),
                                    &a["storey"],
                                    &name(g),
                                    &name(art),
                                    &name(n),
                                    &name(k),
                                    &p[k]["wert"],
                                    &h["name"],
                                    &h["punkt_m"],
                                    &h["x_m"],
                                    &h["seite"],
                                    &h["gleichzeitig"],
                                    &h["achsen"],
                                ],
                                &[],
                            )?;
                        }
                    }
                }
            }
        }
    }
    t.ende()?;
    let mut t = Tabelle::neu(
        p,
        f,
        "08-Lasten",
        "Index;Fall;Art;Bauteil;Geschoss;Beleg;Fx_kN;Fy_kN;Fz_kN;Mx_kNm;My_kNm;Mz_kNm",
    );
    for a in seq(&b["rows"]) {
        t.zeile(
            &[
                &a["index"],
                &a["case"],
                &a["kind"],
                &a["recipient"],
                &a["storey"],
                &a["source"],
            ],
            &[(&a["actions"], 6)],
        )?
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"09-Anschluesse","Anschluss;Fall;Bauteile;Arme;Knoten;Bezug_m;Bauteilbeitraege;Armbeitraege;Einwirkung;Auflager;Rest;Max_Knotenreste;Gleichgewicht");
    for (i, x) in seq(&d["loadPaths"]["topology"]["joints"])
        .iter()
        .enumerate()
    {
        for v in seq(&x["cases"]) {
            t.zeile(
                &[
                    &V::from(i),
                    &v["case"],
                    &x["members"],
                    &x["arms"],
                    &x["nodes"],
                    &x["pointM"],
                    &v["fromMembers"],
                    &v["fromArms"],
                    &v["applied"],
                    &v["support"],
                    &v["residual"],
                    &v["maxNodalResidual"],
                    &v["balanced"],
                ],
                &[],
            )?;
        }
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"10-Gegenrechnung","Serie;Art;Kennung;Fall;Ort;Bezugsname;Groesse;Einheit;XYZ_m;Bezug;STRUCT;Differenz;Grenze;Innerhalb;Offen;Vektor;Zuordnung_bestaetigt");
    for a in seq(&d["referenceComparison"]["series"]) {
        let s = &a["input"];
        let q = &a["comparison"];
        for (i, p) in seq(&s["punkte"]).iter().enumerate() {
            let v = &q["rows"][i];
            let h = &v["sample"];
            t.zeile(
                &[
                    &s["name"],
                    &s["art"],
                    &p["zeichen"],
                    &p["fall"],
                    &p["ort"],
                    &p["name"],
                    &p["komponente"],
                    &p["einheit"],
                    &h["pointM"],
                    &p["wert"],
                    &h["value"],
                    &v["difference"],
                    &v["tolerance"],
                    &v["within"],
                    if v.is_null() { &q["open"] } else { &v["open"] },
                    &h["components"],
                    &q["reviewedMapping"],
                ],
                &[],
            )?;
        }
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"11-Schnitte","Schnitt;Fall;Familie;Bezug_m;Aeussere_Lasten;Auflager;Knotenschnitt;Lasteinzug_geometrisch;Geometrischer_Schnitt;Rest;Abgrenzung_offen");
    for z in seq(&d["sectionBalance"]["cuts"]) {
        for c in seq(&z["cases"]) {
            t.zeile(
                &[
                    &z["plane"]["name"],
                    &c["case"],
                    &c["family"],
                    &z["plane"]["punkt"],
                    &c["external"],
                    &c["supports"],
                    &c["internal"],
                    &c["geometric"]["loadCorrection"],
                    &c["geometric"]["internal"],
                    &c["residual"],
                    &z["loadBoundaryOpen"],
                ],
                &[],
            )?;
        }
    }
    t.ende()?;
    let b = &d["modalComparison"];
    let mut t=Tabelle::neu(p,f,"12-Eigenformen","Form;Hz;Verhaeltnis_zu_f1;Rest;Norm_X;Norm_Y;Norm_Z;Effektiv_X;Effektiv_Y;Effektiv_Z;Drehung_Z;Traegheit");
    for (i, u) in seq(&b["modes"]).iter().enumerate() {
        let a = &u["directionFraction"];
        let g = &u["participationFraction"];
        t.zeile(
            &[
                &V::from(i + 1),
                &u["frequencyHz"],
                &u["relativeToFirst"],
                &u["residual"],
                &a[0],
                &a[1],
                &a[2],
                &g[0],
                &g[1],
                &g[2],
                &u["polarParticipationZ"],
                &b["inertia"],
            ],
            &[],
        )?;
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"13-Frequenzvergleich","Kanal;Fremdrechnung;Beleg;Bezug_Hz;Form;Bezugsform;Vergleichswert;STRUCT;Einheit;Differenz_Prozent;MAC;Effektiv_XY_Prozent;Differenz_XY_Prozentpunkte;Offen");
    for a in seq(&b["input"]["formen"]) {
        let u = seq(&b["rows"])
            .iter()
            .find(|r| r["channel"] == a["kanal"])
            .unwrap_or(&V::Null);
        let offen = if u.is_null() {
            if b["block"].is_null() {
                &b["open"]
            } else {
                &b["block"]
            }
        } else {
            &V::Null
        };
        t.zeile(
            &[
                &a["kanal"],
                &V::Bool(a["aus_rechnung"] == true),
                &a["beleg"],
                &a["hz"],
                &u["mode"],
                &u["relativeToMode"],
                &u["expected"],
                &u["value"],
                &u["unit"],
                &u["deviationPercent"],
                &u["mac"],
                &a["referenz_prozent_xy"],
                &u["differencePercentagePointsXY"],
                offen,
            ],
            &[],
        )?;
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"14-Relativwege","Messpaar;Fall;Familie;Bezug;Ziel;Laenge_m;Richtung;Weg_mm;Grenze_mm;Ausnutzung;Horizontal_mm;Drift_mrad;Rotation;ux_A_mm;uy_A_mm;uz_A_mm;ux_B_mm;uy_B_mm;uz_B_mm;dx_mm;dy_mm;dz_mm");
    for z in seq(&d["sectionBalance"]["movementPairs"]) {
        for c in seq(&z["cases"]) {
            let a = &z["pair"];
            t.zeile(
                &[
                    &a["name"],
                    &c["case"],
                    &c["family"],
                    &a["a"],
                    &a["b"],
                    &z["lengthM"],
                    &a["richtung"],
                    &c["selectedMm"],
                    &c["limitMm"],
                    &c["utilization"],
                    &c["horizontalMm"],
                    &c["relativeHorizontalMrad"],
                    &c["rotation"],
                ],
                &[(&c["aMm"], 3), (&c["bMm"], 3), (&c["relativeMm"], 3)],
            )?;
        }
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"15-Anschlussraeume","Schnitt;Fall;Familie;Bezug_m;Bauteil;Laenge_m;Knotenbilanz;Direkt;Mit_Q_Stern;Gleichgewichtsfeld;Q_Bilanz_kN;Q_direkt_kN;Q_Stern_kN;Ecke;Projektion;Feldkontrolle;Offen");
    for z in seq(&d["sectionBalance"]["cuts"]) {
        for c in seq(&z["cases"]) {
            let j = &c["boundaryField"];
            if let Some(b) = j["members"].as_object() {
                for (id, m) in b {
                    t.zeile(
                        &[
                            &z["plane"]["name"],
                            &c["case"],
                            &c["family"],
                            &z["plane"]["punkt"],
                            &name(id),
                            &m["lengthM"],
                            &m["balance"],
                            &m["raw"],
                            &m["recovered"],
                            &m["equilibrated"],
                            &m["balanceShearKn"],
                            &m["rawShearKn"],
                            &m["recoveredShearKn"],
                            &m["corner"],
                            &m["projection"],
                            &m["fluxBalance"]["equilibrated"]["residual"],
                            &j["open"],
                        ],
                        &[],
                    )?;
                }
            }
        }
    }
    t.ende()?;
    material(p, d, f)
}

fn material(p: &Path, d: &V, f: &mut Vec<Datei>) -> R<()> {
    let q = &d["materialSchedule"];
    let mut t=Tabelle::neu(p,f,"16-Nachweisplan","Bauteil;Quelle;Geschoss;Material;Elemente;Stand;Aufgabe;Beleg;Bearbeiter;Umfang_aktuell;Konflikte;Numerik;Offen;Verfahren;Tabelle;Index;Pruefung;Verhaeltnis;Fall;Familie;Faktoren;Faelle;Fehlen;Gesperrt;Teilpruefung_offen;Ueberschritten;Hinweise");
    for x in seq(&q["members"]) {
        let v = &q["assignments"][x["memberId"].as_str().unwrap_or_default()];
        for i in 0..seq(&x["checks"]).len().max(1) {
            let r = &x["checks"][i];
            t.zeile(
                &[
                    &x["memberId"],
                    &x["sourceId"],
                    &x["storey"],
                    &x["material"],
                    &x["elements"],
                    &x["state"],
                    &v["aufgabe"],
                    &v["quelle"],
                    &v["bearbeiter"],
                    &x["assignmentCurrent"],
                    &x["conflicts"],
                    &x["meshOpen"],
                    &x["open"],
                    &r["title"],
                    &r["source"],
                    &r["index"],
                    &r["label"],
                    &r["ratio"],
                    &r["case"],
                    &r["kind"],
                    &r["factors"],
                    &r["recordedCases"],
                    &r["missingCases"],
                    &r["blocked"],
                    &r["open"],
                    &r["exceeded"],
                    &r["notes"],
                ],
                &[],
            )?;
        }
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"17-Setzungslinien","Bauteil;Linie;Bestaetigt;Fall;Familie;Station;Abstand_m;X_m;Y_m;Knoten;Anteile;Setzung_mm;Sehne_mm;Neigung_rechts_rel_mrad;Druck_interpoliert_kPa;Druck_max_Platte_kPa;Knoten_p_max;Verhaeltnisse_GZG;Verhaeltnis_GEO;Offen");
    for z in seq(&d["plateSettlement"]["lines"]) {
        for c in seq(&z["cases"]) {
            let a = &c["profile"];
            let st = seq(&z["stations"]);
            for key in ["settlementMm", "chordMm", "pressureKPa"] {
                anzahl(&a[key], st.len(), "Linienwerte")?;
            }
            for (i, u) in st.iter().enumerate() {
                t.zeile(
                    &[
                        &z["memberId"],
                        &z["input"]["name"],
                        &z["confirmed"],
                        &c["case"],
                        &c["family"],
                        &V::from(i),
                        &u["distanceM"],
                        &u["xyM"][0],
                        &u["xyM"][1],
                        &u["nodes"],
                        &u["weights"],
                        &a["settlementMm"][i],
                        &a["chordMm"][i],
                        &a["relativeSlopesMrad"][i],
                        &a["pressureKPa"][i],
                        &c["maxPressureKPa"],
                        &c["node"],
                        &c["ratios"],
                        &c["pressureRatio"],
                        &z["warnings"],
                    ],
                    &[],
                )?;
            }
        }
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"18-Wandfelder","Bauteil;Abschnitt;Fall;Familie;Element;Stationen;Ort_m;Nh_kN_m;Nv_kN_m;Nhv_kN_m;Mh_kNm_m;Mv_kNm_m;Mhv_kNm_m;Qh_kN_m;Qv_kN_m;Verhaeltnis_Ort;Schub_Obergrenze;Schub_Widerstand_fehlt;Sperre;Offen");
    for w in seq(&d["concreteWallDesign"]["walls"]) {
        for c in seq(&w["cases"]) {
            for q in seq(&c["rows"]) {
                let a = &q["fieldPeak"];
                if a.is_null() {
                    continue;
                }
                t.zeile(
                    &[
                        &w["memberId"],
                        &w["section"],
                        &c["combination"]["case"],
                        &c["combination"]["kind"],
                        &q["element"],
                        &a["stations"],
                        &a["xyzM"],
                        &a["wall"][0],
                        &a["wall"][1],
                        &a["wall"][2],
                        &a["wall"][3],
                        &a["wall"][4],
                        &a["wall"][5],
                        &a["wall"][6],
                        &a["wall"][7],
                        &a["eta"],
                        &q["fieldShear"]["eta"],
                        &q["fieldShear"]["capacityMissing"],
                        &a["check"]["blocked"],
                        &a["check"]["unresolved"],
                    ],
                    &[],
                )?;
            }
        }
    }
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"19-Querweg","Bauteil;Fall;Quasi;Zeit;Bezug;Feld_m;Art;Element;xi;x_m;y_mm;z_mm;Betrag_mm;Verhaeltnis;Grenze_y_mm;Grenze_z_mm;Ellipse;Beleg;Abgleich_mm");
    crate::pruefbericht::material::querwege(d, |id, fall, zeit, r| {
        for (k, name) in [("betrag", "Betrag"), ("massgebend", "Verhältnis")] {
            let a = &r[k];
            if a.is_null() {
                continue;
            }
            t.zeile(
                &[
                    id,
                    &fall["fall"],
                    &fall["qp"],
                    &V::from(zeit),
                    &fall["bezug"],
                    &fall["feld_m"],
                    &V::from(name),
                    &a["element"],
                    &a["xi"],
                    &a["ort_m"],
                    &a["yz_mm"][0],
                    &a["yz_mm"][1],
                    &a["betrag_mm"],
                    &a["eta"],
                    &r["grenzen_mm"][0],
                    &r["grenzen_mm"][1],
                    &r["ziel"]["ellipse"],
                    &r["ziel"]["beleg"],
                    &r["abgleich_mm"],
                ],
                &[],
            )?;
        }
        Ok(())
    })?;
    t.ende()?;
    let mut t=Tabelle::neu(p,f,"20-Wandbilanz","Verfahren;Bauteil;Kennung;Abschnitt;Fall;Hoehe_m;Oberhalb;A_m;B_m;Mitte_m;Ansatz;Komponente;Einheit;Feld;Knoten;Lastabzug;Bilanz;Feld_minus_Bilanz;Vorgabe;Offen");
    crate::pruefbericht::material::wandufer(d, |art, w, fall, h, bezug| {
        let a = &h["control"];
        for (i, k) in crate::bauwerkslauf::schnitte::wandufer::KOMPONENTEN
            .iter()
            .enumerate()
        {
            t.zeile(
                &[
                    &V::from(art),
                    &w["memberId"],
                    &w["id"],
                    &w["section"],
                    fall,
                    &h["heightM"],
                    &h["above"],
                    &bezug["aM"],
                    &bezug["bM"],
                    &bezug["referenceM"],
                    &h["used"],
                    &V::from(*k),
                    &V::from(if i < 3 { "kN" } else { "kNm" }),
                    &a["raw"][i],
                    &a["nodal"][i],
                    &a["correction"][i],
                    &a["balanced"][i],
                    &a["difference"][i],
                    &a["targets"][i],
                    &a["open"],
                ],
                &[],
            )?;
        }
        Ok(())
    })?;
    t.ende()
}
