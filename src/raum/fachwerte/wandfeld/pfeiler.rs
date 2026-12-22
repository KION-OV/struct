//! EC6 im gemeinsamen Gebäudebezug. Ein Strich liegt an der wirklichen
//! Schnitthöhe. Trifft er zwei Ufer, hat derselbe Treffer zwei Wertzeilen.
use super::*;

pub(super) struct Gebiet {
    index: usize,
    rechteck: [Punkt; 4],
}
pub(super) struct Streifen {
    pub hinweis: String,
    info: String,
    status: Status,
    linien: Vec<Ufer>,
}
struct Ufer {
    von: Punkt,
    bis: Punkt,
    eintraege: Vec<String>,
    kraefte: Vec<String>,
    status: Status,
}
fn lese<T: serde::de::DeserializeOwned>(v: &Value) -> R<T> {
    serde_json::from_value(v.clone())
        .map_err(|_| "Pfeilergeometrie oder Schnittangaben fehlen.".to_owned())
}
fn array(v: &Value) -> R<&Vec<Value>> {
    v.as_array()
        .ok_or_else(|| "Wandschnitte im FEM-Bericht fehlen.".into())
}
fn zahl(v: &Value) -> R<f64> {
    v.as_f64()
        .filter(|z| z.is_finite())
        .ok_or_else(|| "Schnittwert fehlt.".into())
}
fn zeichne_kontur(z: &mut Szene, r: &[Punkt; 4], key: u32, c: Rgb) {
    for (&a, &b) in r.iter().zip(r.iter().cycle().skip(1)) {
        z.linie(a, b, c, key, 1.3);
    }
}

impl Felder {
    pub(in crate::raum::fachwerte) fn mauerwerk(wert: &Value, m: &Netz) -> R<Self> {
        let mut res = Self::default();
        for (index, w) in array(&wert["walls"])?.iter().enumerate() {
            let (Some(id), Some(faelle)) = (
                w["memberId"].as_str(),
                w["cases"].as_array().filter(|v| !v.is_empty()),
            ) else {
                continue;
            };
            let netz = &w["mesh"];
            if !netz.is_object() {
                continue;
            }
            let [x0, x1, z0, z1]: [f64; 4] = lese(&netz["boundsM"])?;
            let start: Punkt = lese(&netz["grossOrigin"])?;
            let achsen: [Punkt; 3] = [
                lese(&netz["horizontal"])?,
                lese(&netz["vertical"])?,
                lese(&netz["basis"][2])?,
            ];
            let welt = |[x, y]: [f64; 2]| plus(start, plus(mal(achsen[0], x), mal(achsen[1], y)));
            let rechteck = [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(welt);
            let ringe: Vec<Vec<[f64; 2]>> = lese(&netz["contoursM"])?;
            let rand = ringe
                .into_iter()
                .map(|r| r.into_iter().map(welt).collect())
                .collect();
            let refs = array(&netz["references"])?;
            let mut teil = Abschnitt {
                id: id.to_string(),
                name: lese(&w["id"])?,
                rand,
                achsen,
                felder: Vec::new(),
                faelle: Vec::new(),
                spitze: 0,
                pfeiler: Some(Gebiet { index, rechteck }),
            };
            let mut max = -1.;
            for c in faelle {
                let quelle = &c["source"];
                let i: usize = lese(&quelle["index"])?;
                let name: String = lese(&c["case"])?;
                if m.faelle.get(i) != Some(&name)
                    || quelle["combination"]["case"] != name
                    || m.familie(i) != c["kind"].as_str().unwrap_or_default()
                {
                    return Err(format!(
                        "{id} · {name} · Wandschnitt und globaler Lastfall widersprechen sich."
                    ));
                }
                let feld = Streifen::lesen(refs, c, w["reviewCurrent"] == true)?;
                let mut maximum = array(&c["sections"])?
                    .iter()
                    .filter_map(|s| s["governing"].as_f64())
                    .max_by(f64::total_cmp);
                for wert in quelle["movement"]["ratios"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_f64)
                {
                    maximum = Some(maximum.unwrap_or_default().max(wert));
                }
                if let Some(q) = maximum.filter(|x| *x > max) {
                    teil.spitze = teil.faelle.len();
                    max = q;
                }
                teil.faelle.push(Lastfall {
                    index: i,
                    name,
                    art: lese(&c["kind"])?,
                    werte: Vec::new(),
                    maximum,
                    schnitte: Some(feld),
                });
            }
            res.liste.insert(index, teil);
        }
        Ok(res)
    }

    pub(super) fn streifen(
        &self,
        z: &mut Szene,
        a: &Abschnitt,
        l: &Lastfall,
        b: &Gebiet,
        q: &Streifen,
        achsen: bool,
    ) {
        let key = z.detail(
            &a.id,
            format!("{} · {} · {}\n{}", a.id, a.name, l.name, q.info),
            13,
            b.index,
        );
        // Nur dieser zusammenhängende Wandabschnitt ist Gegenstand der Prüfung.
        z.vier(b.rechteck, [210, 228, 235], key);
        zeichne_kontur(z, &b.rechteck, key, q.status.farbe());
        let p = mitte(b.rechteck[0], b.rechteck[2]);
        if achsen {
            z.basis(p, a.achsen, key);
        }
        for u in &q.linien {
            let info = format!(
                "{} · {} · {}\n{}\n{}",
                a.id,
                a.name,
                l.name,
                u.eintraege.join("\n"),
                q.hinweis
            );
            let nr = z.detail(&a.id, info, 13, b.index);
            let farbe = u.status.farbe();
            z.linie(u.von, u.bis, farbe, nr, 4.);
            let ort = mitte(u.von, u.bis);
            z.marke(ort, nr, None, farbe, "·");
            z.beschriftung
                .push((ort, format!("N {} kN", u.kraefte.join(" / ")), nr));
        }
        // Nachbarpfeiler nur als Kontur im selben globalen Fall zeichnen.
        for t in self.liste.values().filter(|x| x.id == a.id) {
            let Some(g) = t.pfeiler.as_ref().filter(|g| g.index != b.index) else {
                continue;
            };
            let Some(v) = t
                .faelle
                .iter()
                .find(|f| f.index == l.index && f.name == l.name)
            else {
                continue;
            };
            let Some(f) = &v.schnitte else { continue };
            let info = format!(
                "{} · {} · {}\nNachbarabschnitt · {}",
                a.id, t.name, v.name, f.info
            );
            let nr = z.detail(&a.id, info, 13, g.index);
            zeichne_kontur(z, &g.rechteck, nr, [120, 139, 159]);
        }
    }
}

impl Streifen {
    fn lesen(refs: &[Value], c: &Value, aktuell: bool) -> R<Self> {
        let quelle = &c["source"];
        let stellen = array(&quelle["sectionControl"])?;
        let resultate = array(&c["sections"])?;
        if refs.len() < 4 || refs.len() != stellen.len() || stellen.len() != resultate.len() {
            return Err("Schnittumfang des Wandabschnitts widersprüchlich.".into());
        }
        let bewegung = &quelle["movement"];
        let [h, n, s]: Punkt = lese(&bewegung["horizontalNormalShorteningMm"])?;
        let mut status = if aktuell { Status::Wert } else { Status::Offen };
        let mut info = format!(
            "Kopf minus Fuß · horizontal {h:+.4} mm · normal {n:+.4} mm · Verkürzung {s:+.4} mm"
        );
        if !aktuell {
            info.push_str("\nEingabe unbestätigt.");
        }
        if bewegung["exceeded"] == true {
            status = Status::Grenze;
            info.push_str("\nWeggrenze überschritten.");
        }
        let mut aus = Self {
            hinweis: String::new(),
            info,
            status,
            linien: vec![],
        };
        let mut roh = 0;
        for ((r, p), e) in refs.iter().zip(stellen).zip(resultate) {
            let von: Punkt = lese(&r["aM"])?;
            let bis: Punkt = lese(&r["bM"])?;
            let oben: bool = lese(&p["above"])?;
            if r["above"] != oben || norm(minus(bis, von)) < 1e-8 {
                return Err("Lage oder Ufer des Wandstreifens ungültig.".into());
            }
            let z = zahl(&p["heightM"])?;
            let art = if oben { "oben" } else { "unten" };
            let kontroll = &p["control"];
            let feld: [f64; 6] = lese(&kontroll["raw"])?;
            let bilanz: Option<[f64; 6]> = lese(&kontroll["balanced"])?;
            let druck = zahl(&p["compressionPositive"]["n"])?;
            let aktiv = if let Some(b) = bilanz {
                if p["used"] != "nodalCorrected" {
                    return Err("Bilanzzuordnung im Wandstreifen fehlt.".into());
                }
                b
            } else {
                if p["used"] != "rawOnly" {
                    return Err("Feldbezug im Wandstreifen fehlt.".into());
                }
                roh += 1;
                feld
            };
            if (druck + aktiv[0]).abs() > 1e-7 * druck.abs().max(1.) {
                return Err("Druckkraft und Schnittufer stimmen nicht überein.".into());
            }
            let eta = e["governing"].as_f64();
            let vergleich = eta.map_or_else(|| String::new(), |x| format!(" · η {x:.4}"));
            let bereich = e["location"].as_str().unwrap_or(art);
            let mut s=format!("{bereich} · z {z:.4} m · N Druck {druck:.3} kN{vergleich}\nNv, Vh, Qv [kN] · Mv, Mt, Mplane [kNm]\nFeld {feld:.3?}");
            if let Some(b) = bilanz {
                s.push_str(&format!("\nBilanz {b:.3?}"));
            } else {
                s.push_str("\nTeilabschnitt · nur Feldintegral");
            }
            let mut st = if aktuell && bilanz.is_some() {
                Status::Wert
            } else {
                Status::Offen
            };
            for t in kontroll["open"]
                .as_str()
                .into_iter()
                .chain(r["balance"]["open"].as_str())
                .chain(
                    e["issues"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str),
                )
            {
                s.push_str(&format!("\n{t}"));
                st = Status::Offen;
            }
            if eta.is_some_and(|x| x > 1.) {
                st = Status::Grenze;
            }
            let j = aus
                .linien
                .iter()
                .position(|k| norm(minus(von, k.von)) <= 1e-9 && norm(minus(bis, k.bis)) <= 1e-9)
                .unwrap_or_else(|| {
                    aus.linien.push(Ufer {
                        von,
                        bis,
                        eintraege: vec![],
                        kraefte: vec![],
                        status: Status::Wert,
                    });
                    aus.linien.len() - 1
                });
            let u = &mut aus.linien[j];
            u.eintraege.push(s);
            u.kraefte.push(format!("{art} {druck:.2}"));
            u.status = u.status.max(st);
            aus.status = aus.status.max(st);
        }
        aus.hinweis = format!(
            "N positiv auf Druck · {} Ufer · {roh} nur Feld · Randbereiche gesondert prüfen",
            stellen.len()
        );
        Ok(aus)
    }
}
