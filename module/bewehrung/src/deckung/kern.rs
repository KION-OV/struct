use super::*;

pub(super) struct Lauf<'a> {
    pub name: &'a str,
    pub wert: Seitenergebnis,
    pub offen: &'a mut Vec<String>,
    pub fehler: &'a mut Vec<String>,
}
impl Lauf<'_> {
    pub fn zeile(&mut self, text: impl Into<String>) {
        self.wert.protokoll.push(text.into());
    }
    pub fn offen(&mut self, text: impl AsRef<str>) {
        self.offen
            .push(format!("{} · {}", self.name, text.as_ref()));
    }
    pub fn fehler(&mut self, text: impl AsRef<str>) {
        self.fehler
            .push(format!("{} · {}", self.name, text.as_ref()));
    }
    pub fn grenze(&mut self, name: &str, ist: Option<f64>, soll: Option<f64>, min: bool) {
        if let Some(s) = soll {
            if let Some(i) = ist {
                if (min && i < s) || (!min && i > s) {
                    self.fehler(format!(
                        "{name} · {} {} {}.",
                        mm(i),
                        if min { "<" } else { ">" },
                        mm(s)
                    ));
                }
            } else {
                self.offen(format!(
                    "{name} · Istwert für den Grenzwert {} fehlt.",
                    mm(s)
                ))
            }
        }
    }
}

fn eingaben(v: &Eingabe, k: &Kontext<'_>) -> R<()> {
    if !matches!(k.land, "DE" | "AT") || k.region.trim().is_empty() || k.name.trim().is_empty() {
        return Err("Land, Bundesland und Bauteil für die Deckung angeben.".into());
    }
    if !v.passt(k) {
        return Err("Standort, Bauteil oder Stabliste wurde geändert. Deckung den aktuellen Seiten und Stäben zuordnen.".into());
    }
    if k.seiten.is_empty() || k.seiten.len() > 128 {
        return Err("Eine bis 128 Seiten für die Deckung übergeben.".into());
    }
    let mut namen = BTreeSet::new();
    for s in k.seiten {
        if s.name.trim().is_empty()
            || !namen.insert(s.name.trim())
            || s.staebe_mm.is_empty()
            || s.staebe_mm.len() > 1024
        {
            return Err("Eindeutige Seiten mit je einem bis 1024 Stäben übergeben.".into());
        }
        grenze(s.ist_mm, 0.0, 10000.0, "Planabstand zum äußersten Stahl")?;
        optional(s.achsabstand_mm, 0.0, 10000.0, "Achsabstand")?;
        if s.achsabstand_mm.is_some_and(|a| a <= s.ist_mm) {
            return Err(format!(
                "{} · Die Brandachse muss hinter der äußeren Stahlkante liegen.",
                s.name
            ));
        }
        for &phi in &s.staebe_mm {
            grenze(phi, 0.1, 1000.0, "Stabdurchmesser oder Hüllrohrbreite")?;
        }
    }
    if !(1..=1000).contains(&v.jahre) {
        return Err("Eine positive Nutzungsdauer bis 1000 Jahre angeben.".into());
    }
    if !beton::festigkeiten(v.leicht)
        .iter()
        .any(|&(f, _)| f64::from(f) == v.fck)
    {
        return Err("Eine Druckfestigkeitsklasse für den gewählten Beton festlegen.".into());
    }
    grenze(v.dg_mm, 0.1, 200.0, "Größtkorn in mm")?;
    optional(v.wz, 0.01, 2.0, "w/z-Wert")?;
    optional(v.zement, 1.0, 1500.0, "Zementgehalt")?;
    optional(v.luft, 0.0, 50.0, "Luftgehalt")?;
    optional(v.r, 0.0, 2.0, "Festigkeitsverhältnis r")?;
    optional(
        v.luft_einzel,
        0.0,
        50.0,
        "Luftgehalt der ungünstigsten Einzelprobe",
    )?;
    if v.din_f && (!v.de() || v.leicht) {
        return Err(
            "Der Rechenweg DIN 1045-2:2008-08 ist hier nur für deutschen Normalbeton verfügbar."
                .into(),
        );
    }
    if v.abzug_dg63 && (!v.din_f || v.dg_mm != 63.0) {
        return Err(
            "Die Zementminderung nach DIN 1045-2:2008-08 setzt Größtkorn 63 mm voraus.".into(),
        );
    }
    if !v.de() && (v.xf4 != Frost::Regel || v.langsam) {
        return Err(
            "Die DIN-Sonderregeln nach E.1DE gehören nicht zum österreichischen Profil.".into(),
        );
    }
    Ok(())
}

pub fn rechnen(v: &Eingabe, k: &Kontext<'_>) -> R<Ergebnis> {
    eingaben(v, k)?;
    let hash = v.hash(k)?;
    let mut e = Ergebnis {
        offen: vec![],
        fehler: vec![],
        seiten: BTreeMap::new(),
        eingabe: v.clone(),
        stand: STAND.into(),
        hash,
    };
    if !belegt(&v.normen) {
        e.offen.push("Gültige Normausgaben, Einführung im Bundesland und Projektgrundlage mit Fundstelle belegen.".into())
    }
    if !belegt(&v.beton) {
        e.offen.push("Mischungsnachweis, Gesteinskörnung, Bindemittel, Ausführung und Nachbehandlung fehlen.".into())
    }
    if v.wz.is_none() || v.zement.is_none() {
        e.offen
            .push("w/z-Wert und Zementgehalt der gewählten Mischung ergänzen.".into())
    }
    if v.luftporen && v.luft.is_none() {
        e.offen
            .push("Mittleren Luftgehalt unmittelbar vor dem Einbau angeben.".into())
    }
    if v.langsam && !v.r.is_some_and(|r| r < 0.30) {
        e.offen
            .push("Langsame Erhärtung erfordert r < 0,30 mit Prüfung im Alter von 28 Tagen.".into())
    }
    if v.pruefer.trim().chars().count() < 2 || !datum_ok(&v.datum) || e.hash != v.bestaetigung {
        e.offen.push("Quellen, Betonspezifikation und Zuordnung zur aktuellen Bewehrung fachlich prüfen und datiert bestätigen.".into())
    }
    for s in k.seiten {
        let mut l = Lauf {
            name: &s.name,
            offen: &mut e.offen,
            fehler: &mut e.fehler,
            wert: Seitenergebnis {
                ist_mm: s.ist_mm,
                c_min_mm: 0.0,
                c_nom_mm: 0.0,
                cv_mm: 0.0,
                fck_min: 0.0,
                massgebend: String::new(),
                brand_ist_mm: s.achsabstand_mm,
                protokoll: vec![],
            },
        };
        seite(v, s, &v.seiten[&s.name], &mut l).map_err(|m| format!("{} · {m}", s.name))?;
        e.seiten.insert(s.name.clone(), l.wert);
    }
    Ok(e)
}

#[derive(Default)]
struct Zuschlag {
    min: f64,
    nom: f64,
    dauer: f64,
    dev_b: f64,
    qa: Guete,
    dev_plus: f64,
}
impl Zuschlag {
    fn dev(&self, basis: f64) -> f64 {
        (match self.qa {
            Guete::Normal => basis,
            Guete::Kontrolle => (basis - 5.0).max(5.0),
            Guete::Werk => 5.0,
        }) + self.dev_plus
    }
}
fn zuschlag(v: &Eingabe, d: &Detail, l: &mut Lauf<'_>) -> R<Zuschlag> {
    optional(d.rh, 0.0, 100.0, "Feuchte")?;
    optional(d.dauer_plus, 0.0, 500.0, "Zuschlag für Nutzungsdauer")?;
    optional(d.at_dev_b, 0.0, 200.0, "Vorhaltemaß für Verbund")?;
    optional(d.at_xm, 0.0, 500.0, "Opferbeton")?;
    optional(d.rau_plus, 5.0, 500.0, "Strukturzuschlag")?;
    optional(d.dicke, 1.0, 100000.0, "Bauteildicke")?;
    optional(d.at_k, 0.0, 500.0, "Mindestzuschlag für Untergrund")?;
    grenze(d.uneben, 0.0, 1000.0, "Unebenheit")?;
    grenze(d.dev_plus, 0.0, 500.0, "Erweiterte Ausführungstoleranz")?;
    grenze(d.deckung_plus, 0.0, 500.0, "Zusätzliche Mindestdeckung")?;
    if v.de()
        && (d.at_dev_b.is_some()
            || d.at_xm.is_some()
            || d.at_k.is_some()
            || d.tirol != Tirol::Aus
            || d.ooe != Ooe::Aus
            || d.at_faktor.is_some()
            || d.zone != Zone::Aus)
    {
        return Err("Österreichische Projektregeln sind im deutschen Profil unzulässig.".into());
    }
    if !v.de() && d.guete != Guete::Normal {
        return Err(
            "In Österreich sind die Vorhaltemaße direkt nach dem Projekt festzulegen.".into(),
        );
    }
    let mut a = Zuschlag {
        dev_plus: d.dev_plus,
        ..Default::default()
    };
    if (!v.de() || v.jahre > 50 || d.dauer_plus.is_some())
        && (!belegt(&d.lebensdauer) || d.dauer_plus.is_none())
    {
        l.offen(format!("{} Jahre · Nutzungsdauer, Einstufung und Zuschlag nachweisen. Auch 0 mm ist bewusst anzugeben.",v.jahre));
    }
    a.dauer = d.dauer_plus.unwrap_or_default();
    if v.de() {
        a.dev_b = 10.0;
        if d.guete != Guete::Normal && !belegt(&d.qualitaet) {
            l.offen("Abminderung des Vorhaltemaßes ausgesetzt. Qualitätssicherung bzw. Endmessung und Aussortieren belegen.");
        } else {
            a.qa = d.guete
        }
    } else if let Some(b) = d.at_dev_b {
        if !belegt(&d.qualitaet) {
            l.offen(
                "Österreichische Vorhaltemaße und Ausführungsbedingungen mit Fundstelle belegen.",
            );
        }
        a.dev_b = b
    } else {
        l.offen("Österreichisches Vorhaltemaß für Verbund angeben.")
    }
    l.zeile(format!(
        "{} Jahre · {}. Zusatz für Dauerhaftigkeit {} mm. {}",
        v.jahre,
        if v.de() && v.jahre <= 50 {
            "S3, Ansatz für 50 Jahre"
        } else if v.de() {
            "Basis S3 mit Projektregel"
        } else {
            "Einstufung nach Projekt"
        },
        wert(d.dauer_plus),
        d.lebensdauer
    ));
    l.zeile(format!(
        "{} · Δcdev,b {} mm, zusätzlicher Toleranzbedarf {} mm. {}",
        if v.de() {
            a.qa.text()
        } else {
            "Österreichische Projektvorgaben"
        },
        mm(a.dev(a.dev_b)),
        mm(a.dev_plus),
        d.qualitaet
    ));
    let rau = if d.rau {
        d.rau_plus.unwrap_or(5.0)
    } else {
        0.0
    };
    let k = match d.untergrund {
        Untergrund::Glatt => 0.0,
        Untergrund::Uneben if v.de() => 20.0,
        Untergrund::Boden if v.de() => 50.0,
        _ => d.at_k.unwrap_or_else(|| {
            l.offen("Projektwert k für unebenen Untergrund nach ÖNORM angeben.");
            0.0
        }),
    };
    let xm =
        d.x.keys()
            .map(|x| match x.as_str() {
                "XM1" => 5,
                "XM2" => 10,
                "XM3" => 15,
                _ => 0,
            })
            .max()
            .unwrap_or_default();
    let abrieb = if xm == 0 {
        0.0
    } else if d.verschleiss == Verschleiss::Nachweis && belegt(&d.sonderfall) {
        0.0
    } else {
        if d.verschleiss == Verschleiss::Nachweis {
            l.offen("Verschleißwiderstand der Gesteinskörnung belegen. Verzicht auf Opferbeton ausgesetzt.")
        }
        if v.de() {
            f64::from(xm)
        } else {
            d.at_xm.filter(|&x| x > 0.0).unwrap_or_else(|| {
                l.offen("Dicke des Opferbetons nach ÖNORM angeben.");
                0.0
            })
        }
    };
    a.min = rau + abrieb + d.deckung_plus;
    a.nom = d.uneben.max(k);
    l.zeile(format!(
        "cmin-Zuschläge · Struktur {} mm, Opferbeton {} mm, Projekt {} mm. {}",
        mm(rau),
        mm(abrieb),
        mm(d.deckung_plus),
        d.sonderfall
    ));
    l.zeile(format!(
        "{} · Aufschlag auf cnom = max({} mm Unebenheit, {} mm Mindestwert) = {} mm.",
        d.untergrund.text(),
        mm(d.uneben),
        mm(k),
        mm(a.nom)
    ));
    Ok(a)
}

fn verbund(
    v: &Eingabe,
    d: &Detail,
    i: usize,
    phi: f64,
    b: &Stab,
    l: &mut Lauf<'_>,
) -> R<(f64, f64, bool)> {
    grenze(b.innen, 0.0, 10000.0, "Rücksprung")?;
    optional(b.zweite, 0.1, 1000.0, "Hüllrohrhöhe")?;
    optional(b.st, 0.0, 200.0, "Abzug bei nichtrostendem Stahl")?;
    optional(b.at_b, 0.0, 500.0, "Projektanforderung an Verbund")?;
    let spann = matches!(b.art, Stahl::Litze | Stahl::Rund | Stahl::Rechteck);
    if b.buendel.len() > 3
        || (spann && !b.buendel.is_empty())
        || (b.art != Stahl::Rostfrei && b.st.is_some())
        || (b.art != Stahl::Rechteck && b.zweite.is_some())
        || (v.de() && b.at_b.is_some())
    {
        return Err(format!(
            "Stab {i} · Bündel, Querschnitt oder Abzug passt nicht zum gewählten Stahl bzw. Land."
        ));
    }
    let nachweis = belegt(&b.nachweis);
    if b.art == Stahl::Rechteck && b.zweite.is_none() {
        return Err(format!("Stab {i} · Zweite Hüllrohrabmessung angeben."));
    }
    if let Some(modell) = b.modell {
        if modell != b.innen {
            return Err(format!(
                "Stab {i} · Rücksprung stimmt nicht mit dem eingelesenen Modellwert überein."
            ));
        }
        l.zeile(format!(
            "Stab {i} · Rücksprung {} mm aus der Bewehrungsgeometrie.",
            mm(modell)
        ));
    }
    if !nachweis
        && (b.innen > 0.0 && b.modell.is_none()
            || b.art != Stahl::Stab
            || !b.buendel.is_empty()
            || !v.de())
    {
        l.offen(format!("Stab {i} · Rücksprung, Zulassung, Projektwert oder Bündelanordnung mit einheitlicher Stahlgüte nachweisen."))
    }
    let mut abzug = 0.0;
    if b.art == Stahl::Rostfrei && nachweis {
        abzug = b.st.unwrap_or_default()
    }
    let mut beleg = String::new();
    let mut basis = if spann {
        if !v.de() {
            0.0
        } else {
            match b.art {
                Stahl::Litze => 2.5 * phi,
                Stahl::Rund => phi.min(80.0),
                Stahl::Rechteck => {
                    let h = b
                        .zweite
                        .ok_or_else(|| format!("Stab {i} · Zweite Hüllrohrabmessung angeben."))?;
                    phi.min(h).max(phi.max(h) / 2.0).min(80.0)
                }
                _ => unreachable!(),
            }
        }
    } else if b.buendel.is_empty() {
        if v.de() && phi > 32.0 {
            if !nachweis {
                l.offen(format!(
                    "Stab {i} · Sonderregeln für große Stäbe nach 8.8{} belegen.",
                    if phi > 40.0 { " samt Zulassung" } else { "" }
                ))
            }
            if d.dicke.is_none() {
                l.offen(format!("Stab {i} · Bauteildicke für 15φ angeben."))
            }
            if d.dicke.is_some_and(|t| t < 15.0 * phi)
                || !(20.0..=80.0).contains(&v.fck)
                || v.leicht
            {
                l.offen(format!("Stab {i} · Außerhalb des Regelbereichs von 8.8 mit 15φ und C20/25 bis C80/95. Sondernachweis für Druckbauteil erforderlich."))
            }
        }
        phi
    } else {
        let (mut klein, mut gross, mut summe) = (phi, phi, phi * phi);
        for &p in &b.buendel {
            grenze(p, 0.1, 1000.0, "Bündelstab")?;
            klein = klein.min(p);
            gross = gross.max(p);
            summe += p * p;
        }
        let ersatz = summe.sqrt();
        let zahl = 1 + b.buendel.len();
        if zahl == 4 && b.vier == Vier::Normal {
            l.fehler(format!(
                "Stab {i} · Vier Stäbe nur für vertikale Druckstäbe oder im Übergreifungsstoß."
            ))
        }
        if gross > 1.7 * klein + 1e-10 {
            l.fehler(format!(
                "Stab {i} · Durchmesserverhältnis im Bündel über 1,70."
            ))
        }
        if ersatz > 55.0 {
            l.fehler(format!(
                "Stab {i} · Vergleichsdurchmesser {} mm überschreitet 55 mm.",
                mm(ersatz)
            ))
        }
        if v.de() && gross > 28.0 {
            l.fehler(format!(
                "Stab {i} · Bündel enthält einen Einzelstab über 28 mm."
            ))
        }
        if v.de() && v.fck >= 70.0 && ersatz > 28.0 {
            l.offen(format!("Stab {i} · Vergleichsdurchmesser über 28 mm bei hochfestem Beton erfordert eine gesonderte Untersuchung nach NA 8.9.1."))
        }
        let werte = std::iter::once(phi)
            .chain(b.buendel.iter().copied())
            .map(mm)
            .collect::<Vec<_>>()
            .join(" / ");
        beleg = format!(
            "Bündel aus {werte} mm, {}. φn = √Σφ² = {} mm ab Bündelumfang. ",
            b.vier.text(),
            mm(ersatz)
        );
        ersatz
    };
    if !spann {
        if v.dg_mm > 32.0 {
            basis += 5.0
        }
        if v.leicht {
            basis += 5.0;
            if v.de() && d.x.keys().any(|x| x != "XC1") {
                basis = basis.max(v.dg_mm + 5.0)
            }
        }
    }
    if !v.de() {
        if b.at_b.is_none() {
            l.offen(format!("Stab {i} · Nationalen Verbundwert einschließlich Größtkorn und Material eintragen."))
        }
        basis = basis.max(b.at_b.unwrap_or_default());
    }
    l.zeile(format!(
        "Stab {i} · {} {}{} mm, Rücksprung {} mm. {beleg}cmin,b = {} mm{}{}{}.",
        b.art.text(),
        mm(phi),
        b.zweite
            .map_or_else(String::new, |h| format!(" × {}", mm(h))),
        mm(b.innen),
        mm(basis),
        if v.dg_mm > 32.0 && !spann {
            " · Korn > 32 mm (+5 mm)"
        } else {
            ""
        },
        if v.leicht && !spann {
            " · Leichtbeton (+5 mm und ggf. Korngrenze)"
        } else {
            ""
        },
        if v.de() {
            String::new()
        } else {
            format!(" · ÖNORM-Vorgabe {} mm", wert(b.at_b))
        }
    ));
    if !b.nachweis.trim().is_empty() {
        l.zeile(format!("Stab {i} · {}", b.nachweis))
    }
    Ok((basis, abzug, spann))
}

fn seite(v: &Eingabe, s: &Seite, d: &Detail, l: &mut Lauf<'_>) -> R<()> {
    let dur = beton::anforderungen(v, d, l)?;
    let a = zuschlag(v, d, l)?;
    if d.staebe.iter().all(|b| b.innen > 0.0) {
        return Err("Mindestens eine Bewehrung muss in der Außenlage liegen.".into());
    }
    for (j, (&phi, b)) in s.staebe_mm.iter().zip(&d.staebe).enumerate() {
        let i = j + 1;
        let (bond, st, spann) = verbund(v, d, i, phi, b, l)?;
        if let Some(h) = d.dicke {
            let quer = b.zweite.map_or(phi, |breite| breite.min(phi));
            if s.ist_mm + b.innen + quer > h {
                l.fehler(format!(
                    "Stab {i} liegt bei {} mm Dicke außerhalb des Bauteils.",
                    mm(h)
                ));
            }
        }
        let mut min = bond.max(10.0);
        let mut nom = min + a.dev(a.dev_b);
        let mut grund = if bond < 10.0 {
            "Untergrenze".to_string()
        } else {
            "Verbund".to_string()
        };
        for t in &dur {
            let plus = if spann { t.spann_plus } else { 0.0 };
            let dur_min = t.basis + plus + t.gamma - t.abzug + a.dauer - st;
            let dev = a.dev(t.dev);
            let soll = dur_min.max(10.0) + dev;
            l.zeile(format!("Stab {i} · {} · Dauerhaftigkeit {} mm inkl. Spannstahlzuschlag {} mm und Δcdur,st {} mm. Mit Untergrenze und Δcdev,dur {} mm folgt {} mm vor Oberflächenzuschlägen.",t.x,mm(dur_min),mm(plus),mm(st),mm(dev),mm(soll)));
            min = min.max(dur_min);
            if soll > nom {
                nom = soll;
                grund = t.x.clone();
            }
        }
        min += a.min;
        nom += a.min + a.nom;
        let aussen = nom - b.innen;
        l.wert.c_min_mm = l.wert.c_min_mm.max(min - b.innen);
        if aussen > l.wert.c_nom_mm {
            l.wert.c_nom_mm = aussen;
            l.wert.massgebend = format!("Stab {i} · {grund}");
        }
        l.zeile(format!("Stab {i} · cmin {} mm, cnom {} mm, vorhanden {} mm. Außen erforderlich {} mm ({grund}).",mm(min),mm(nom),mm(s.ist_mm+b.innen),mm(aussen.max(0.0))));
    }
    optional(d.brand, 0.1, 10000.0, "Brandachsabstand")?;
    optional(d.raster, 0.01, 1000.0, "Verlegeraster")?;
    let mut cv = l.wert.c_nom_mm;
    if !v.de() {
        optional(d.at_faktor, 0.01, 100.0, "Faktor für das Größtkorn")?;
        if let Some(faktor) = d.at_faktor {
            let c = v.dg_mm / faktor;
            l.zeile(format!(
                "Projektregel für Größtkorn · dg ≤ {} × Deckung, mindestens {} mm.",
                mm(faktor),
                mm(c)
            ));
            if c > cv {
                cv = c;
                l.wert.massgebend = "Größtkorn nach Projektregel".into()
            }
        } else if d.tirol == Tirol::Aus {
            l.offen("Österreichische Begrenzung des Größtkorns für die gewählte Lagenzahl mit Fundstelle belegen.");
        }
    }
    if d.tirol != Tirol::Aus || d.zone != Zone::Aus {
        if !v.region.to_lowercase().contains("tirol")
            && !matches!(v.region.trim(), "AT-7" | "7" | "T")
        {
            l.offen("Anwendbarkeit der Tiroler Brückenbauvorgabe außerhalb Tirols überprüfen.");
        }
        let k = match d.tirol {
            Tirol::Aus => None,
            Tirol::Einlagig => Some(1.25),
            Tirol::Mehrlagig => Some(0.8),
        };
        let c_k = k.map_or(0.0, |f| v.dg_mm / f);
        let c_z: f64 = match d.zone {
            Zone::Aus => 0.0,
            Zone::Fahrbahn | Zone::Erde => 50.0,
            Zone::Sonst => 40.0,
        };
        if d.zone == Zone::Fahrbahn
            && !matches!(v.at_sorte.trim().to_ascii_uppercase().as_str(), "B5" | "B7")
        {
            l.offen("Fahrbahnseite der Tiroler Spritzwasserzone · Betonsorte B5 oder B7 in der Spezifikation belegen.");
        }
        if c_k > cv {
            cv = c_k;
            l.wert.massgebend = "Größtkorn nach Tiroler Brückenbauvorgabe 3.2".into()
        }
        if c_z > cv {
            cv = c_z;
            l.wert.massgebend = "Tiroler Spritzwasserzone 3.1".into()
        }
        l.zeile(format!(
            "{TIROL} · {}. Faktor {} für dg, daraus {} mm. Abschnitt 3.1 · {}. Vorgabe {} mm.",
            d.tirol.text(),
            wert(k),
            mm(c_k),
            d.zone.text(),
            mm(c_z)
        ));
    }
    if d.ooe != Ooe::Aus {
        if d.tirol != Tirol::Aus || d.zone != Zone::Aus {
            return Err("Die Auftraggeberregeln für Tirol und Oberösterreich sind getrennte Projekteinstellungen.".into());
        }
        if !v.region.to_lowercase().contains("oberösterreich")
            && !matches!(v.region.trim(), "AT-4" | "4" | "O" | "OÖ")
        {
            l.offen("Anwendbarkeit der oberösterreichischen Brückenvorgabe außerhalb Oberösterreichs prüfen.");
        }
        let (c, sorte) = if d.ooe == Ooe::Vertikal {
            (50.0, "B5")
        } else {
            if v.jahre != 50 {
                l.offen("Horizontale Bauteile nach Abschnitt 2.6.1 sind hier nur für 50 Jahre geregelt.")
            }
            (45.0, "B7")
        };
        if v.at_sorte.trim().is_empty() {
            l.offen(format!(
                "Kurzbezeichnung {sorte} nach oberösterreichischer Bauherrenvorgabe belegen."
            ));
        } else if !v.at_sorte.trim().eq_ignore_ascii_case(sorte) {
            l.fehler(format!(
                "Erforderliche Kurzbezeichnung {sorte} weicht von {} ab.",
                v.at_sorte
            ));
        }
        if c > cv {
            cv = c;
            l.wert.massgebend = "Spritzwasserzone Oberösterreich 2.6.1".into()
        }
        l.zeile(format!(
            "{OOE} · {}. Spritzwasserzone, Betonsorte {sorte}, Deckung {} mm.",
            d.ooe.text(),
            mm(c)
        ));
    }
    if let Some(brand) = d.brand {
        if !belegt(&d.brandquelle) {
            l.offen("Fundstelle und Anwendbarkeit des erforderlichen Brandachsabstands belegen.")
        }
        if let Some(ist) = s.achsabstand_mm {
            let erforderlich = brand - (ist - s.ist_mm);
            if ist < brand {
                l.fehler(format!(
                    "Brandachsabstand {} mm unterschreitet {} mm.",
                    mm(ist),
                    mm(brand)
                ))
            }
            if erforderlich > cv {
                cv = erforderlich;
                l.wert.massgebend = "Brandachsabstand".into()
            }
            l.zeile(format!("Achsabstand · {} mm gefordert, {} mm geplant. Bei gleicher Stablage mindestens {} mm Deckung. {}. Kein Feuerwiderstandsnachweis.",mm(brand),mm(ist),mm(erforderlich.max(0.0)),d.brandquelle));
        } else {
            l.offen(format!(
                "Brandachsabstand von {} mm gefordert. Bezugsachse aus dem Bauteil fehlt.",
                mm(brand)
            ))
        }
    }
    l.wert.cv_mm = if let Some(r) = d.raster {
        let anzahl = cv / r;
        if (anzahl - anzahl.round()).abs() < 1e-10 {
            cv
        } else {
            (anzahl.ceil() * r).max(cv)
        }
    } else {
        cv
    };
    l.zeile(format!("Planmaß · Außen cmin {} mm, cnom {} mm, Projektraster {} mm, cv mindestens {} mm, vorgesehen {} mm.",mm(l.wert.c_min_mm),mm(l.wert.c_nom_mm),wert(d.raster),mm(l.wert.cv_mm),mm(s.ist_mm)));
    if s.ist_mm + 1e-9 < l.wert.cv_mm {
        l.fehler(format!(
            "Deckung {} mm statt mindestens {} mm. Es fehlen {} mm für {}.",
            mm(s.ist_mm),
            mm(l.wert.cv_mm),
            mm(l.wert.cv_mm - s.ist_mm),
            l.wert.massgebend
        ));
    }
    Ok(())
}
