//! Werte an den tatsächlich gelagerten FE-Knoten. Die Farbsegmente stellen
//! genau die Drittelflächen des Dreiecks dar, aus denen das Netz k_z bildet.
use super::*;
use crate::{bettung::Bettung, system::R};
use std::collections::{BTreeMap, BTreeSet};

/// Eine fast konstante Lösung erhält eine einheitliche Farbe. Die Skalierung
/// kommt immer aus allen gebetteten Platten des Falls, vor jeder Sichtfilterung.
pub(super) fn konstant([lo, hi]: [f64; 2]) -> bool {
    hi - lo <= 1e-7 * lo.abs().max(hi.abs()).max(1.)
}
pub(super) fn farbe(v: f64, [lo, hi]: [f64; 2]) -> Rgb {
    let gleich = konstant([lo, hi]);
    if gleich && v.abs() < 1e-7 {
        return [206, 217, 225];
    }
    let t = if gleich {
        0.64
    } else if v < 0. {
        ((hi.min(0.) - v) / (hi.min(0.) - lo).max(1e-15)).clamp(0., 1.) as f32
    } else {
        ((v - lo.max(0.)) / (hi - lo.max(0.)).max(1e-15)).clamp(0., 1.) as f32
    };
    if v < 0. {
        return mix([253, 230, 200], [191, 63, 59], t);
    }
    if t < 0.5 {
        mix([212, 242, 241], [25, 179, 187], 2. * t)
    } else {
        mix([25, 179, 187], [28, 59, 132], 2. * t - 1.)
    }
}
pub(super) struct Knoten<'a> {
    pub name: &'a str,
    b: &'a Bettung,
    pub i: usize,
    lager: usize,
    a: f64,
}
pub(super) struct Wert {
    pub wert: f64,
    druck: f64,
    setzung: f64,
    r: f64,
    limit: Option<f64>,
    familie: &'static str,
    pub(super) zug: bool,
}
impl Knoten<'_> {
    pub fn wert(&self, f: &Fall, modus: Modus, familie: &'static str) -> Option<Wert> {
        let r = f.lager.get(self.lager)?[2];
        let (druck, setzung) = self.b.knotenwerte(self.a, r, f.u.get(self.i)?[2])?;
        let limit = match (modus, familie) {
            (Modus::Sohldruck, "SLS_CHAR") => self.b.grenze_kpa,
            (Modus::Setzung, "SLS_QP") => self.b.setzung_mm,
            _ => None,
        };
        let wert = if modus == Modus::Sohldruck {
            druck
        } else {
            setzung
        };
        Some(Wert {
            wert,
            druck,
            setzung,
            r,
            limit,
            familie,
            zug: r < -1e-7,
        })
    }
    pub fn info(&self, w: &Wert, modus: Modus) -> String {
        let zustand = if w.zug {
            "Zug · Kontakt prüfen"
        } else if w.r > 1e-7 {
            "Druck"
        } else if self.b.nur_druck && w.setzung < -1e-7 {
            "Abgehoben"
        } else {
            "Nahezu reaktionsfrei"
        };
        let grenze = if let Some(g) = w.limit {
            format!(
                "Projektgrenze {g:.5} · {}{}",
                modus.text(),
                if w.wert > g { " · überschritten" } else { "" }
            )
        } else if matches!(
            (modus, w.familie),
            (Modus::Sohldruck, "SLS_CHAR") | (Modus::Setzung, "SLS_QP")
        ) {
            "Projektgrenze fehlt".to_owned()
        } else {
            "Kein Einzelgrenzwert aus der Bettung".to_owned()
        };
        format!("{} · K{} · {} · {zustand}\nRz {:.6} kN / {:.6} m² = {:.6} kPa\n−uz {:.6} mm · ks {:.4} MN/m³ · {}\n{grenze}\n{}",
            self.name,self.i,w.familie,w.r,self.a,w.druck,w.setzung,self.b.ks,
            if self.b.nur_druck{"nur Druck"}else{"linear"},self.b.quelle)
    }
}
pub(super) fn netz<'a>(s: &'a System, m: &Netz) -> R<BTreeMap<usize, Knoten<'a>>> {
    let lager = m
        .lager
        .iter()
        .enumerate()
        .map(|(i, &k)| (k, i))
        .collect::<BTreeMap<_, _>>();
    let mut daten = BTreeMap::new();
    for t in s.teile.iter().filter(|t| t.bettung.is_some()) {
        let b = t.bettung.as_ref().unwrap();
        let anteile = crate::bettung::koeffizienten(m, &t.id);
        if anteile.is_empty()
            || m.schalen
                .iter()
                .any(|(q, _, id)| *id == t.id && q.len() != 3)
        {
            return Err(format!(
                "{} · Keine eindeutige dreieckige Bettungsfläche im Netz.",
                t.id
            ));
        }
        for (i, a) in anteile {
            let j = *lager.get(&i).ok_or("Bettungsknoten ohne Lagerbezug")?;
            if !a.is_finite()
                || a <= 0.
                || !m
                    .federn
                    .get(&i)
                    .is_some_and(|k| (k[2] - a * b.ks * 1000.).abs() <= 1e-6 * (1. + k[2].abs()))
                || m.kontakt.get(&(i, 2)).copied() != b.nur_druck.then_some(1)
                || daten
                    .insert(
                        i,
                        Knoten {
                            name: &t.id,
                            b,
                            i,
                            lager: j,
                            a,
                        },
                    )
                    .is_some()
            {
                return Err(format!(
                    "{} · K{i} ist nicht eindeutig an diese Bettung gebunden.",
                    t.id
                ));
            }
        }
    }
    if daten.is_empty() {
        return Err("Keine Platte mit Flächenbettung im Modell.".into());
    }
    Ok(daten)
}
impl Szene {
    pub(super) fn boden(
        &mut self,
        k: &Raum,
        d: &Daten,
        m: &Netz,
        f: &Fall,
        wahl: Option<&str>,
        punkt: impl Fn(usize) -> Punkt,
    ) -> R<()> {
        let gruppe = m.familie(d.fall);
        let lager = netz(d.system, m)?;
        let sichtbar = d
            .system
            .teile
            .iter()
            .filter(|t| k.sichtbar(t, wahl))
            .map(|t| t.id.as_str())
            .collect::<BTreeSet<_>>();
        let mut daten = BTreeMap::new();
        let (mut unten, mut oben) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut zug = BTreeSet::new();
        let mut darueber = BTreeSet::new();
        let mut grenzwert = false;
        for (&i, l) in &lager {
            let w = l.wert(f, k.modus, gruppe).ok_or_else(|| {
                format!(
                    "{} · Feder und Auflagerreaktion an K{i} widersprechen sich.",
                    l.name
                )
            })?;
            unten = unten.min(w.wert);
            oben = oben.max(w.wert);
            if w.zug {
                zug.insert(l.name);
            }
            if w.limit.is_some_and(|g| w.wert > g) {
                darueber.insert(l.name);
            }
            if w.limit.is_some() {
                grenzwert = true;
            }
            daten.insert(i, w);
        }
        let mut info = if k.modus == Modus::Sohldruck {
            "Rz / Nettofläche · Druck positiv"
        } else {
            "−uz · Senkung positiv"
        }
        .to_owned();
        if !zug.is_empty() {
            info.push_str(" · Zug im Baugrund");
            self.offen.push(format!(
                "Zugreaktion · Kontakt prüfen · {}",
                zug.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
        if !darueber.is_empty() {
            info.push_str(" · Projektgrenze überschritten");
            self.offen.push(format!(
                "Projektgrenze im Fall überschritten · {}",
                darueber.into_iter().collect::<Vec<_>>().join(", ")
            ));
        } else if !grenzwert {
            info.push_str(" · ohne Einzelgrenze aus der Bettung");
        }
        self.lastinfo = Some(info);
        self.bereich = Some([unten, oben]);
        let skala = [unten, oben];
        let mut id = BTreeMap::new();
        let mut namen = BTreeSet::new();
        for (&i, l) in &lager {
            if !sichtbar.contains(l.name) {
                continue;
            }
            let w = &daten[&i];
            let text = format!("{} · {}", m.faelle[d.fall], l.info(w, k.modus));
            let key = self.teil(l.name, text, None);
            self.probe(key, messung::Stelle::Boden(i));
            id.insert(i, key);
            let u = punkt(i);
            self.zahlen.push((u, w.wert, key));
            self.marke(u, key, None, farbe(w.wert, skala), "·");
            if w.zug || w.limit.is_some_and(|v| w.wert > v) {
                self.marke(u, key, None, [184, 52, 55], "○");
            }
        }
        if id.is_empty() {
            self.offen
                .push("Die sichtbare Auswahl enthält keine gebettete Fläche.".into());
            return Ok(());
        }
        for (j, (q, _, name)) in m.schalen.iter().enumerate() {
            if !sichtbar.contains(name.as_str()) {
                continue;
            }
            if !lager.get(&q[0]).is_some_and(|e| e.name == name) {
                let teil = self.teil(
                    name,
                    format!("{name} · Schale {j} · ohne Bettungswert"),
                    None,
                );
                for (a, b) in q.iter().zip(q.iter().cycle().skip(1)) {
                    self.linie(punkt(*a), punkt(*b), [185, 196, 209], teil, 0.65);
                }
                continue;
            }
            if q.len() != 3
                || q.iter()
                    .any(|i| !id.contains_key(i) || lager[i].name != name)
            {
                return Err(format!("Schale {j} · Bettung unvollständig."));
            }
            let p = [punkt(q[0]), punkt(q[1]), punkt(q[2])];
            let c = mal(p.into_iter().fold([0.; 3], plus), 1. / 3.);
            if namen.insert(name) {
                self.namen.push((c, name.clone()));
            }
            if k.achsen {
                if let Some(b) = m.basis(j, name) {
                    self.basis(c, *b, id[&q[0]]);
                }
            }
            for a in 0..3 {
                let b = (a + 1) % 3;
                let v = (a + 2) % 3;
                let i = q[a];
                let key = id[&i];
                let farbe = farbe(daten[&i].wert, skala);
                self.vier([p[a], mitte(p[a], p[b]), c, mitte(p[a], p[v])], farbe, key);
                // Auch die Kanten gehören zur jeweils nächsten Messstelle.
                self.linie(p[a], mitte(p[a], p[b]), [87, 103, 127], key, 0.75);
                self.linie(p[a], mitte(p[a], p[v]), [87, 103, 127], key, 0.75);
            }
        }
        if let Some(stand) = d.stand {
            use crate::sohllinie::Ort;
            let aktuell = d.lauf.filter(|lauf| {
                !stand.sohllinien.is_empty()
                    && d.probe.is_none()
                    && !d.vorschau
                    && lauf.faelle.get(d.fall).is_some_and(|q| std::ptr::eq(q, f))
                    && d.system.bestaetigt == d.system.stand(d.p)
            });
            let mut spitze = None::<(f64, String)>;
            for l in &stand.sohllinien {
                if !sichtbar.contains(l.id()) {
                    continue;
                }
                match l.spur(m, &punkt) {
                    Ok((name, orte)) => {
                        let mut text =
                            format!("Setzungslinie {name} · {} · A → B", m.faelle[d.fall]);
                        let vergleich = aktuell.and_then(|lauf| {
                            let erg = if stand
                                .sohllinien
                                .iter()
                                .filter(|x| x.name() == name.trim())
                                .count()
                                != 1
                            {
                                Err("Linienbezeichnung mehrfach verwendet.".to_owned())
                            } else {
                                l.vergleich(d.system, m, lauf, d.fall)
                            };
                            match erg {
                                Ok(q) => q,
                                Err(e) => {
                                    self.offen.push(format!("{} · {name} · {e}", l.id()));
                                    text.push_str(&format!("\n{e}"));
                                    None
                                }
                            }
                        });
                        let warnung = vergleich.as_ref().is_some_and(|q| q.anteil > 1.);
                        if let Some(q) = &vergleich {
                            let meldung = format!(
                                "{} · {}{} · {name}",
                                l.id(),
                                if warnung { "Überschritten · " } else { "" },
                                q.detail
                            );
                            if warnung {
                                self.offen.push(meldung.clone());
                            }
                            if spitze.as_ref().is_none_or(|(a, _)| *a < q.anteil) {
                                spitze = Some((q.anteil, meldung.clone()));
                            }
                            text.push_str(&format!("\n{meldung}"));
                        }
                        let key = self.teil(l.id(), text, None);
                        let mut farbe = [254, 180, 69];
                        let rot = [184, 40, 45];
                        if let Some(q) = vergleich.filter(|_| warnung) {
                            match q.ort {
                                Ort::Knoten(i) => {
                                    let ort = punkt(i);
                                    self.marke(ort, key, None, rot, "◎");
                                    self.beschriftung.push((
                                        ort,
                                        format!("K{i} · {:.1} %", 100. * q.anteil),
                                        key,
                                    ));
                                }
                                Ort::Station(i) => self.marke(orte[i], key, None, rot, "◎"),
                                Ort::Segment(i) => self.linie(orte[i], orte[i + 1], rot, key, 6.),
                                Ort::Enden => farbe = rot,
                            }
                        }
                        for paar in orte.windows(2) {
                            self.linie(paar[0], paar[1], farbe, key, 3.);
                        }
                        self.marke(orte[0], key, None, farbe, "A");
                        self.marke(*orte.last().unwrap(), key, None, farbe, "B");
                        self.namen.push((orte[orte.len() / 2], name.to_owned()));
                    }
                    Err(x) => self.offen.push(format!("{} · {x}", l.id())),
                }
            }
            if let Some((_, meldung)) = spitze {
                self.lastinfo = Some(format!(
                    "{meldung} · {}",
                    self.lastinfo.as_deref().unwrap_or_default()
                ));
            }
        }
        for (a, b, _, _, name) in &m.staebe {
            if sichtbar.contains(name.as_str()) {
                let key = self.teil(
                    name,
                    format!("{name} · Bezugsachse ohne Bettungswert"),
                    None,
                );
                self.linie(punkt(*a), punkt(*b), [158, 175, 194], key, 1.3);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn raumwerte_aus_plan_stimmen_mit_dem_bericht_ueberein() {
    let Some(basis) = std::env::var_os("STRUCT_3D_ABGLEICH") else {
        return;
    };
    for land in ["DE", "AT"] {
        let ordner = std::path::Path::new(&basis).join("Bettung").join(land);
        let plan = Plan::oeffnen(
            &ordner.join("Platte.kplan"),
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        let s = crate::entwurf::lesen(&ordner.join("Tragwerk.json"), &plan).unwrap();
        assert_eq!(s.system.stand(&plan), s.system.bestaetigt);
        let bericht: serde_json::Value =
            serde_json::from_slice(&std::fs::read(ordner.join("Bericht.json")).unwrap()).unwrap();
        let platte = &bericht["plateBedding"]["plates"][0];
        let m = s.system.netz(&plan).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let einzug = netz(&s.system, &m).unwrap();
        assert!(
            (einzug.values().map(|q| q.a).sum::<f64>() - platte["areaM2"].as_f64().unwrap()).abs()
                < 1e-8
        );
        for (i, titel) in m.faelle.iter().enumerate() {
            let referenz = &platte["cases"][i];
            assert_eq!(referenz["case"].as_str(), Some(titel.as_str()));
            let d = Daten {
                gesamt: None,
                stand: Some(&s),
                p: &plan,
                system: &s.system,
                netz: Some(&m),
                lauf: Some(&l),
                probe: None,
                fall: i,
                formen: vec![],
                vorschau: false,
            };
            for (modus, spalte) in [
                (Modus::Sohldruck, "pressureKPa"),
                (Modus::Setzung, "settlementMm"),
            ] {
                let k = Raum {
                    modus,
                    ..Default::default()
                };
                let z = Szene::neu(&k, &d, None, titel);
                let bereich = z.bereich.unwrap_or_else(|| panic!("{:?}", z.offen));
                if i == 0 {
                    for modus in [modus, Modus::Schale(3), Modus::Reaktion, Modus::U(3)] {
                        let mut h = Raum {
                            modus,
                            ..Default::default()
                        };
                        h.huellenstart(&m, &s.system.bestaetigt, "betrag", None)
                            .unwrap();
                        let bild = Szene::neu(&h, &d, None, "");
                        assert!(!bild.zahlen.is_empty(), "{:?}", bild.offen);
                        for &(_, wert, id) in bild.zahlen.iter().take(6) {
                            let t = bild.objekt(id).unwrap();
                            let fall = t.massgebend.unwrap();
                            let liste = t.stelle.unwrap().lesen(&d, modus, 2).unwrap();
                            assert!(liste.iter().all(|e| e.wert.abs() <= wert.abs()));
                            assert_eq!(liste[fall].wert, wert);
                        }
                    }
                }
                let spitzen = k.spitzen.suche(&d, &m, &l, modus, i, None, false);
                let grenzen = [spitzen.min.unwrap(), spitzen.max.unwrap()];
                for j in 0..2 {
                    assert!(
                        (bereich[j] - referenz[spalte][j].as_f64().unwrap()).abs() < 1e-5,
                        "{land} · {titel} · {spalte}"
                    );
                    assert_eq!(grenzen[j].fall, i);
                    assert_eq!(grenzen[j].wert, bereich[j]);
                }
            }
        }
    }
}
