use super::feld::{toleranz, Gebiet, Platte};
use super::*;
use crate::{
    norm::Muster,
    polygon::{ringe, Rand},
    system::{minus, plus},
};

pub(super) fn katalog(land: &str) -> Vec<crate::einwirkung::katalog::Zeile> {
    if !matches!(land, "DE" | "AT") {
        return vec![];
    }
    crate::einwirkung::katalog::liste(land == "DE")
        .into_iter()
        .filter(|z| {
            !matches!(z.code, "G" | "W" | "S" | "T" | "Q" | "H" | "Gv")
                && !z.code.starts_with('F')
                && !z.code.starts_with("E2.2")
                && !z.code.starts_with("E2.3")
                && !z.code.starts_with("E2.4")
                && !z.code.starts_with("E2.5")
        })
        .collect()
}
impl Nutzung {
    pub(super) fn pruefen(&self, land: &str) -> R<f64> {
        let q = self
            .qk
            .filter(|x| pos(*x))
            .ok_or("Flächenlast qk in kN/m² ergänzen.")?;
        if !name(&self.kategorie)
            || !beleg(&self.beleg)
            || !beleg(&self.bedingungen)
            || self.einzelkn.is_some_and(|x| !pos(x))
        {
            return Err(
                "Nutzungskategorie, Lastquelle, Geltungsbereich und ggf. Einzellast prüfen.".into(),
            );
        }
        if !self.tabelle.is_empty() {
            let zeile = katalog(land)
                .into_iter()
                .find(|z| z.code == self.tabelle)
                .ok_or("Tabelle passt nicht zum Land. Klasse neu wählen.")?;
            if self.herkunft != zeile.quelle
                || zeile.q.is_some_and(|v| q < v)
                || zeile
                    .punkt
                    .is_some_and(|v| self.einzelkn.is_none_or(|x| x < v))
                || (land == "DE" && self.kategorie != zeile.code)
            {
                return Err(
                    "Klasse oder Lastwert weicht unzulässig von der gewählten Tabellenzeile ab."
                        .into(),
                );
            }
            if land == "DE"
                && ((zeile.code == "A1" && self.grenze.is_none_or(|a| !pos(a) || a > 1.8))
                    || (zeile.code == "D1" && self.grenze.is_none_or(|a| !pos(a) || a > 50.)))
            {
                return Err("Anwendungsgrenze prüfen. A1 bis 1,80 m lichte Höhe, D1 bis 50 m² Verkaufsfläche.".into());
            }
            if land == "AT" && self.kategorie == zeile.name {
                return Err(
                    "Österreichische Unterklasse und Fundstelle projektbezogen ergänzen.".into(),
                );
            }
        }
        pruefe_land(land, &self.beleg)?;
        Ok(q)
    }
}
fn pruefe_land(land: &str, text: &str) -> R<()> {
    if (land == "DE" && text.to_uppercase().contains("ÖNORM"))
        || (land == "AT" && text.to_uppercase().contains("DIN EN"))
    {
        return Err("Land der Lastquelle passt nicht zur Projektgrundlage.".into());
    }
    Ok(())
}
fn schwerpunkt(t: &Körper) -> R<(f64, Punkt)> {
    if let Some(b) = &t.bogen {
        let mut a = 0.;
        let mut m = [0.; 3];
        for teil in b.zerlegen(t)? {
            let (x, q) = schwerpunkt(&teil)?;
            a += x;
            m = plus(m, q.map(|v| v * x));
        }
        if a <= 0. {
            return Err("Kurve ohne Volumen.".into());
        }
        return Ok((a, m.map(|x| x / a)));
    }
    if t.flaeche {
        let r = Rand::neu(&ringe(t)?, &[], &[])?;
        let mut m = [0.; 3];
        for d in &r.dreiecke {
            let [a, b, c] = d.map(|i| r.punkte[i]);
            let f = crate::fem::norm(crate::system::kreuz(minus(b, a), minus(c, a))) / 6.;
            m = plus(m, plus(plus(a, b), c).map(|v| v * f));
        }
        Ok((r.netto * t.b, m.map(|x| x / r.netto)))
    } else {
        let [a, b] = t.punkte.ok_or("Stabachse fehlt")?;
        Ok((
            crate::fem::norm(minus(b, a)) * t.stabwerte()?[0],
            plus(plus(a, b).map(|x| x / 2.), t.versatz.unwrap_or_default()),
        ))
    }
}
fn gruppe<'a, T>(werte: &'a [T], id: &str, typ: &str, f: impl Fn(&T) -> &str) -> R<&'a T> {
    let mut v = werte.iter().filter(|x| f(*x) == id);
    v.next()
        .filter(|_| v.next().is_none())
        .ok_or_else(|| format!("{typ} „{id}“ fehlt oder ist nicht eindeutig."))
}
#[derive(Clone)]
struct Ansatz<'a> {
    quelle: String,
    schichten: Option<&'a planbezug::Vorlage>,
    rechnung: String,
    name: String,
    fall: &'a str,
    art: Art,
    klasse: &'a str,
    lokal: bool,
    last: f64,
    punkt: Option<XY>,
    rand: &'a [XY],
    geneigt: bool,
    aufstand: bool,
    nutzanteil: bool,
}
impl Bilanz {
    fn buchen(&mut self, l: Last, klasse: &str, lokal: bool) -> R<()> {
        if self.zeilen.len() >= 4096 {
            return Err("Lastmanager · mehr als 4.096 Lastzeilen.".into());
        }
        if !name(&l.fall) {
            return Err("Basisfall mit eindeutiger Kennung angeben.".into());
        }
        let a = l.raum.as_ref().unwrap();
        if !pos(a.gesamt_kn) || !matches!(a.art, Art::G | Art::Q) || !beleg(&a.quelle) {
            return Err(format!(
                "{} · Lastwert, Herkunft und G oder Q prüfen.",
                l.fall
            ));
        }
        let e = self
            .faelle
            .entry(l.fall.clone())
            .or_insert_with(|| Eintrag {
                art: a.art,
                klasse: klasse.into(),
                lokal,
                ..Default::default()
            });
        if a.art != e.art
            || e.lokal != lokal
            || (!klasse.is_empty() && !e.klasse.is_empty() && a.art == Art::Q && e.klasse != klasse)
        {
            return Err(format!("{} · unterschiedliche Kategorien, G/Q oder örtliche und verteilte Nutzlasten in getrennte Basisfälle legen.",l.fall));
        }
        if e.klasse.is_empty() {
            e.klasse = klasse.into()
        }
        e.summe_kn += a.gesamt_kn;
        e.positionen += 1;
        if let Some(k) = a.index {
            let platte = self
                .decken
                .get_mut(&l.id)
                .ok_or("Raumlast ohne Lastempfänger.")?;
            *platte.raum_kn.entry(l.fall.clone()).or_default() += a.gesamt_kn;
            *self.raeume[k].faelle.entry(l.fall.clone()).or_default() += a.gesamt_kn;
        }
        self.zeilen.push(l);
        Ok(())
    }
    fn eigengewicht(&mut self, b: &Buch, t: &Körper) -> R<()> {
        if t.rolle != Rolle::Tragend || !beleg(&b.eigenbeleg) || t.versatz.is_none() {
            return Err(format!("{} · automatisches Eigengewicht nur für tragendes Bauteil mit Lage und Gewichtsbeleg.",t.id));
        }
        let gamma = t
            .wichte
            .filter(|x| pos(*x))
            .ok_or_else(|| format!("{} · Wichte in kN/m³ ergänzen.", t.id))?;
        let (volumen, ort) = schwerpunkt(t)?;
        let q = Stempel {
            raum: t.id.clone(),
            geschoss: t.geschoss.clone(),
            herkunft: "Eigengewicht".into(),
            art: Art::G,
            lage: Pos {
                flaeche: 0.,
                schwerpunkt: ort,
            },
            quelle: b.eigenbeleg.clone(),
            rechnung: format!("{volumen:.6} m³ × {gamma:.4} kN/m³"),
            gesamt_kn: volumen * gamma,
            ..Default::default()
        };
        self.buchen(
            Last {
                fall: b.eigenfall.clone(),
                id: t.id.clone(),
                eigengewicht: true,
                raum: Some(Box::new(q)),
                ..Default::default()
            },
            "Eigengewicht",
            false,
        )
    }
}
impl Extra {
    pub(super) fn rechteck(&self) -> R<Vec<XY>> {
        let [b, h] = self.abmessung;
        if !pos(b) || !pos(h) || !self.winkel.is_finite() {
            return Err("Lasteinleitung · Breite, Länge und Winkel prüfen.".into());
        }
        let (s, c) = self.winkel.to_radians().sin_cos();
        Ok([[-b, -h], [b, -h], [b, h], [-b, h]]
            .map(|[x, y]| {
                [
                    self.ort[0] + (c * x - s * y) * 0.5,
                    self.ort[1] + (s * x + c * y) * 0.5,
                ]
            })
            .to_vec())
    }
}
struct Verteilung<'a> {
    raum: &'a Raum,
    index: usize,
    rand: Gebiet,
    platten: Vec<(&'a str, &'a Platte)>,
}
impl Verteilung<'_> {
    fn last(&self, bilanz: &mut Bilanz, a: Ansatz<'_>) -> R<()> {
        let u = self.raum;
        if !pos(a.last) || !beleg(&a.quelle) || !name(a.fall) {
            return Err(format!(
                "{} · Basisfall, Lastbetrag und Beleg angeben.",
                a.name
            ));
        }
        let punkt = a.punkt;
        let flaeche = if let Some(p) = punkt {
            if !self.rand.enthaelt(p)
                || self.platten.iter().filter(|(_, t)| t.punkt(p)).count() != 1
            {
                return Err(format!("{} · Angriffspunkt muss im Raum und auf genau einer tragenden Nettofläche liegen.",a.name));
            }
            None
        } else {
            let z = Gebiet::neu(a.rand)?;
            if a.rand != u.rand && (z.gemeinsam(&self.rand) - z.flaeche).abs() > toleranz(z.flaeche)
            {
                return Err(format!(
                    "{} · Zusatz- oder Aufstandsfläche überschreitet die Raumgrenze.",
                    a.name
                ));
            }
            Some(z)
        };
        let mut total = 0.;
        let kraft = a.aufstand;
        for &(id, t) in &self.platten {
            let lage = if let Some(p) = punkt {
                if !t.punkt(p) {
                    continue;
                }
                Pos {
                    flaeche: 0.,
                    schwerpunkt: t.heben(p),
                }
            } else {
                let Some((_, lage)) = t.schnitt(flaeche.as_ref().unwrap()) else {
                    continue;
                };
                total += lage.flaeche;
                lage
            };
            let wert = if kraft {
                a.last / flaeche.as_ref().unwrap().flaeche
            } else if a.geneigt {
                a.last / t.neigung()
            } else {
                a.last
            };
            let gesamt_kn = if punkt.is_some() {
                wert
            } else {
                wert * lage.flaeche
            };
            let rechnung = if punkt.is_some() {
                format!("{} · Einzelkraft {wert:.4} kN", a.rechnung)
            } else {
                format!(
                    "{}{} · {wert:.6} kN/m² × {:.6} m² Grundriss",
                    a.rechnung,
                    if a.geneigt {
                        format!(" ÷ |nz| {:.6}", t.neigung())
                    } else {
                        String::new()
                    },
                    lage.flaeche
                )
            };
            let st = Stempel {
                raum: u.nummer.clone(),
                geschoss: u.geschoss.clone(),
                index: Some(self.index),
                herkunft: a.name.clone(),
                art: a.art,
                nutzanteil: a.nutzanteil,
                einzelpruefung: a.lokal,
                kontur: a.rand.to_vec(),
                quelle: a.quelle.clone(),
                rechnung,
                gesamt_kn,
                lage,
            };
            bilanz.buchen(
                Last {
                    fall: a.fall.to_string(),
                    id: id.to_owned(),
                    // Eine abweichende Platte darf dieselbe Vorlage benutzen.
                    // Der physische PLAN-Körper gehört nur zur Originalplatte.
                    quelle: a
                        .schichten
                        .filter(|v| v.platte == id)
                        .map_or_else(String::new, |v| v.id.clone()),
                    v: [0., 0., -wert],
                    punkt: punkt.map(|p| t.heben(p)),
                    raum: Some(Box::new(st)),
                    ..Default::default()
                },
                a.klasse,
                a.lokal,
            )?;
        }
        if let Some(z) = flaeche {
            if total < 1e-8
                || (a.rand != u.rand || kraft) && (total - z.flaeche).abs() > toleranz(z.flaeche)
            {
                return Err(format!("{} · Zusatzfläche wird durch Öffnungen, Überlagerungen oder fehlende Empfänger geändert. Aufstandsfläche prüfen.",a.name));
            }
        }
        Ok(())
    }
}
impl Verteilung<'_> {
    fn belegung(&self, b: &Buch, x: &mut Bilanz) -> R<()> {
        let r = self.raum;
        if !r.aufbau.is_empty() {
            let g = gruppe(&b.aufbauten, &r.aufbau, "Aufbau", |a| &a.name)?;
            if !beleg(&g.beleg) {
                return Err("Schichten mit Herkunft belegen.".into());
            }
            pruefe_land(&b.land, &g.beleg)?;
            let q = g.berechnen()?;
            let weg = g
                .lagen
                .iter()
                .map(|l| match l.direkt {
                    Some(x) => format!("{} {x:.5} kN/m²", l.material),
                    None => format!(
                        "{} {:.4} mm × {:.5} kN/m³ / 1000",
                        l.material, l.dicke_mm, l.wichte
                    ),
                })
                .collect::<Vec<_>>()
                .join(" + ");
            self.last(
                x,
                Ansatz {
                    quelle: g.beleg.clone(),
                    schichten: g.plan.as_ref(),
                    rechnung: format!("{weg} = {q:.6} kN/m²"),
                    name: format!("Aufbau · {}", g.name),
                    fall: &g.fall,
                    art: Art::G,
                    klasse: "Aufbau",
                    lokal: false,
                    last: q,
                    punkt: None,
                    rand: &r.rand,
                    geneigt: g.geneigt,
                    aufstand: false,
                    nutzanteil: false,
                },
            )?;
        }
        let k = if !r.klasse.is_empty() {
            let k = gruppe(&b.klassen, &r.klasse, "Nutzung", |v| &v.name)?;
            let q = k.pruefen(&b.land)?;
            let fall = if r.stellung.is_empty() {
                &k.fall
            } else {
                &r.stellung
            };
            if k.tabelle == "D1"
                && k.grenze
                    .is_some_and(|a| self.rand.flaeche > a + toleranz(a))
            {
                return Err("Raumfläche übersteigt die angegebene Verkaufsfläche.".into());
            }
            self.last(
                x,
                Ansatz {
                    quelle: format!("{} · {} · {}", k.herkunft, k.beleg, k.bedingungen),
                    schichten: None,
                    rechnung: format!("{} · qk {q:.4} kN/m²", k.kategorie),
                    name: format!("Nutzung · {}", k.name),
                    fall,
                    art: Art::Q,
                    klasse: &k.kategorie,
                    lokal: false,
                    last: q,
                    punkt: None,
                    rand: &r.rand,
                    geneigt: false,
                    aufstand: false,
                    nutzanteil: true,
                },
            )?;
            if k.einzelkn.is_some() && !r.ergaenzung.iter().any(|e| e.form == Form::Kategorie) {
                x.hinweise.push(format!(
                    "{} · separate Qk-Stellungen und lokale Lasteinleitung noch offen.",
                    r.titel()
                ));
            }
            Some((k, fall))
        } else {
            None
        };
        let mut namen = BTreeSet::new();
        let mut lokal = BTreeSet::new();
        for a in &r.ergaenzung {
            if !name(&a.name)
                || !namen.insert(&a.name)
                || !beleg(&a.quelle)
                || !matches!(a.art, Art::G | Art::Q)
            {
                return Err("Zusatzlast eindeutig benennen und G/Q sowie Herkunft angeben.".into());
            }
            pruefe_land(&b.land, &a.quelle)?;
            let ist_lokal = a.form == Form::Kategorie;
            let einzel = a.form == Form::Einzelkraft;
            let aufstand = matches!(a.form, Form::Rechteck | Form::Kategorie);
            let ecken = if aufstand { a.rechteck()? } else { Vec::new() };
            let rand = match a.form {
                Form::Raum => r.rand.as_slice(),
                Form::Teilflaeche => a.rand.as_slice(),
                Form::Einzelkraft => &[],
                _ => &ecken,
            };
            let (last, klasse, quelle) = if ist_lokal {
                let (k, f) = k.ok_or("Einzellast Qk braucht eine Nutzungskategorie.")?;
                let q = k
                    .einzelkn
                    .ok_or("Einzellast Qk in der Kategorie belegen.")?;
                if !lokal.insert(a.fall.clone()) || a.art != Art::Q || *f == a.fall {
                    return Err("Jede örtliche Qk-Stellung als eigene veränderliche Alternative zu qk erfassen.".into());
                }
                if b.land == "DE"
                    && !k.tabelle.is_empty()
                    && (a.abmessung[0] - 0.05)
                        .abs()
                        .max((a.abmessung[1] - 0.05).abs())
                        > 1e-8
                {
                    return Err("Qk aus dem deutschen Raumkatalog · Aufstandsfläche 0,05 × 0,05 m wählen. Abweichenden Lastansatz gesondert belegen.".into());
                }
                x.alternativ.insert((f.to_string(), a.fall.clone()));
                (
                    q,
                    k.kategorie.as_str(),
                    format!(
                        "{} · {} · {} · {}",
                        k.herkunft, k.beleg, k.bedingungen, a.quelle
                    ),
                )
            } else {
                (a.wert, "", a.quelle.clone())
            };
            let rechnung = if aufstand {
                format!(
                    "Einleitung {} {last:.5} kN / ({:.4} × {:.4} m)",
                    if ist_lokal { "Qk" } else { "F" },
                    a.abmessung[0],
                    a.abmessung[1]
                )
            } else if einzel {
                x.hinweise.push(format!("{} · {} · Punktlast dient der globalen Wirkung. Netzabhängige Spitzen am Lastpunkt nicht lokal bemessen.",r.titel(),a.name));
                "Idealisierte Last am FE-Knoten".to_owned()
            } else {
                format!("Zusatzlast {last:.4} kN/m²")
            };
            self.last(
                x,
                Ansatz {
                    quelle,
                    schichten: None,
                    rechnung,
                    name: a.name.clone(),
                    fall: &a.fall,
                    art: a.art,
                    klasse,
                    lokal: ist_lokal,
                    last,
                    punkt: einzel.then_some(a.ort),
                    rand,
                    geneigt: false,
                    aufstand,
                    nutzanteil: ist_lokal,
                },
            )?;
        }
        if x.raeume[self.index].faelle.is_empty() {
            return Err("Keine Lasten angesetzt. Raum belegen oder Ausschluss begründen.".into());
        }
        if r.klasse.is_empty() || r.aufbau.is_empty() {
            x.hinweise.push(format!(
                "{} · {} fehlt. Im Lastabgleich begründen.",
                r.titel(),
                match (r.klasse.is_empty(), r.aufbau.is_empty()) {
                    (true, true) => "Aufbau und Nutzung",
                    (true, _) => "Nutzung",
                    _ => "Aufbau",
                }
            ));
            if !beleg(&r.begruendung)
                && (!beleg(&b.abgrenzung) || b.vorgaben.as_ref().is_some_and(|v| v.raumweise))
            {
                x.konflikt.push(format!(
                    "{} · Abgrenzung für fehlende Nutzlast oder Aufbau ergänzen.",
                    r.titel()
                ))
            }
        }
        Ok(())
    }
}
impl Buch {
    pub fn vorschau(&self, s: &System, p: &Plan) -> R<Bilanz> {
        if !matches!(self.land.as_str(), "DE" | "AT") || !beleg(&self.beleg) {
            return Err(
                "DE oder AT und die geltende Projektgrundlage mit Ausgabe und Abschnitt angeben."
                    .into(),
            );
        }
        pruefe_land(&self.land, &self.beleg)?;
        if s.norm
            .as_ref()
            .is_some_and(|a| a.country != self.land || a.generation != 1)
            || s.lasten
                .iter()
                .flat_map(|l| &l.modell)
                .any(|m| m.land != self.land)
        {
            return Err("Länderzuordnung mit den Einwirkungen und Generation 1 abgleichen.".into());
        }
        if self.raeume.len() > 1024
            || self.umfang_ueberschritten()
            || self.ersetzt.len() > 4096
            || self.klassen.len() > 256
            || self.aufbauten.len() > 256
        {
            return Err("Lastmanager · Umfang der Raum- oder Lastliste prüfen.".into());
        }
        for (art, werte) in [
            (
                "Aufbau",
                self.aufbauten
                    .iter()
                    .map(|g| g.name.as_str())
                    .collect::<Vec<_>>(),
            ),
            (
                "Nutzung",
                self.klassen.iter().map(|k| k.name.as_str()).collect(),
            ),
        ] {
            let mut was = BTreeSet::new();
            for wert in werte {
                if !name(wert) || !was.insert(wert.to_lowercase()) {
                    return Err(format!("{art} · eindeutige Bezeichnung ergänzen."));
                }
            }
        }
        self.schichten_pruefen(p)?;
        let mut x = Bilanz::default();
        let mut decken = BTreeMap::new();
        let mut kennung = BTreeSet::new();
        let mut planids = BTreeSet::new();
        let mut belegung = BTreeMap::<&str, Vec<(usize, Gebiet)>>::new();
        let mut traeger = BTreeSet::new();
        for name in &self.eigen {
            let t = gruppe(&s.teile, name, "Eigengewicht", |t| &t.id)?;
            traeger.insert(t.id.as_str());
            x.eigengewicht(self, t)?;
        }
        let mut pruefarbeit = 0_usize;
        for (i, u) in self.raeume.iter().enumerate() {
            let titel = u.titel();
            if !name(&u.geschoss)
                || !name(&u.nummer)
                || !kennung.insert((u.geschoss.to_lowercase(), u.nummer.to_lowercase()))
            {
                return Err(format!(
                    "Raum {} · Geschoss und eindeutige Nummer eingeben.",
                    i + 1
                ));
            }
            if let Some(q) = &u.plan {
                if !planids.insert(q.key.as_str()) {
                    return Err(format!("{titel} · Raum aus PLAN doppelt."));
                }
                u.pruefe_quelle(p).map_err(|e| format!("{titel} · {e}"))?;
                if self.land == "DE"
                    && !u.ausgenommen
                    && self
                        .klassen
                        .iter()
                        .any(|k| k.name == u.klasse && k.tabelle == "A1")
                {
                    if let Some(raum) = p.raeume.iter().find(|r| r.key == q.key) {
                        if p.geschosse
                            .get(raum.geschoss)
                            .is_some_and(|g| g.licht > 1.8 + 1e-8)
                            && !beleg(&u.begruendung)
                        {
                            return Err(format!("{titel} · A1 widerspricht der lichten Geschosshöhe. Kategorie ändern oder eine tatsächlich abweichende, höchstens 1,80 m hohe Teilfläche belegen."));
                        }
                    }
                }
            }
            let mut saldo = Saldo {
                raum: u.nummer.clone(),
                geschoss: u.geschoss.clone(),
                ausgeschlossen: u.ausgenommen,
                ..Default::default()
            };
            if u.ausgenommen {
                if !beleg(&u.begruendung) {
                    return Err(format!("{titel} · Ausschluss begründen."));
                }
                x.raeume.push(saldo);
                continue;
            }
            let g = Gebiet::neu(&u.rand).map_err(|e| format!("{titel} · {e}"))?;
            saldo.brutto = g.flaeche;
            if u.traeger.is_empty() {
                return Err(format!("{titel} · Lastempfänger festlegen."));
            }
            let mut teile: Vec<Gebiet> = Vec::new();
            for id in &u.traeger {
                let t = gruppe(&s.teile, id, "Lastempfänger", |t| &t.id)?;
                traeger.insert(t.id.as_str());
                if !decken.contains_key(id.as_str()) {
                    decken.insert(id.as_str(), Platte::neu(t)?);
                }
                let pl = &decken[id.as_str()];
                let (z, pos) = pl
                    .schnitt(&g)
                    .ok_or_else(|| format!("{titel} · keine wirksame Fläche auf {id}."))?;
                if t.geschoss != u.geschoss && !beleg(&u.begruendung) {
                    return Err(format!(
                        "{titel} · Empfänger in {} liegt in anderem Geschoss. Zuordnung begründen.",
                        t.geschoss
                    ));
                }
                let schicht = belegung.entry(id).or_default();
                for (j, a) in schicht
                    .iter()
                    .map(|(j, o)| (*j, o))
                    .chain(teile.iter().map(|g| (i, g)))
                {
                    pruefarbeit = pruefarbeit.saturating_add(a.aufwand(&z));
                    if pruefarbeit > 80_000_000 {
                        return Err(
                            "Räume zu komplex für eine sichere Überschneidungsprüfung.".into()
                        );
                    }
                    if a.gemeinsam(&z) > toleranz(a.flaeche.min(z.flaeche)) {
                        return Err(if j == i {
                            format!("{titel} · mehrere Platten überdecken dieselbe Lastfläche. Einen Empfänger je Teilfläche wählen.")
                        } else {
                            format!(
                                "{titel} und {} · Raumlastflächen auf {id} überschneiden sich.",
                                self.raeume[j].titel()
                            )
                        });
                    }
                }
                schicht.push((i, z.clone()));
                teile.push(z);
                saldo.netto += pos.flaeche;
                let deckung = x.decken.entry(id.clone()).or_default();
                deckung.platte = pl.netto();
                deckung.oberflaeche = pl.netto() / pl.neigung();
                deckung.zugeordnet += pos.flaeche;
            }
            saldo.abzug = (saldo.brutto - saldo.netto).max(0.);
            if saldo.abzug > toleranz(saldo.brutto) {
                x.hinweise.push(format!(
                    "{titel} · {:.3} m² entfallen durch Öffnungen oder fehlende Auflage.",
                    saldo.abzug
                ));
                if !beleg(&u.begruendung) && !beleg(&self.abgrenzung) {
                    x.konflikt.push(format!(
                        "{titel} · Abzug von der Raumkontur im Lastabgleich begründen."
                    ))
                }
            }
            x.raeume.push(saldo);
            let v = Verteilung {
                raum: u,
                index: i,
                rand: g,
                platten: u
                    .traeger
                    .iter()
                    .map(|id| (id.as_str(), &decken[id.as_str()]))
                    .collect(),
            };
            v.belegung(self, &mut x)
                .map_err(|e| format!("{titel} · {e}"))?;
        }
        for (id, z) in &mut x.decken {
            z.frei = (z.platte - z.zugeordnet).max(0.);
            if z.frei > toleranz(z.platte) && !beleg(&self.abgrenzung) {
                x.konflikt.push(format!(
                    "{id} · {:.3} m² außerhalb der Räume. Lasten der Restfläche dokumentieren.",
                    z.frei
                ));
            }
        }
        if !self.raeume.is_empty() {
            let fehlend = p
                .raeume
                .iter()
                .filter(|v| !planids.contains(v.key.as_str()))
                .count();
            if fehlend > 0 {
                x.hinweise.push(format!(
                    "{fehlend} Raumbezüge aus PLAN außerhalb der Zuweisung."
                ));
                if !beleg(&self.abgrenzung) {
                    x.konflikt
                        .push("Umgang mit nicht übernommenen PLAN-Räumen dokumentieren.".into())
                }
            }
        }
        if x.zeilen.is_empty() {
            return Err("Mindestens eine wirksame Last anlegen.".into());
        }
        x.abgleich(s, self)?;
        let mut eingabe = self.clone();
        eingabe.stand.clear();
        let ziele = s
            .teile
            .iter()
            .filter(|t| traeger.contains(t.id.as_str()))
            .collect::<Vec<_>>();
        let fremd = s
            .lasten
            .iter()
            .filter(|l| l.raum.is_none() && traeger.contains(l.id.as_str()))
            .collect::<Vec<_>>();
        x.stand = hash(&(
            "struct-raumlast/1",
            &p.bezug,
            eingabe,
            ziele,
            fremd,
            &x.zeilen,
        ));
        Ok(x)
    }
    fn umfang_ueberschritten(&self) -> bool {
        self.raeume
            .iter()
            .any(|r| r.ergaenzung.len() > 256 || r.traeger.len() > 64)
    }
}
pub(super) fn flaechenansatz(l: &Last) -> bool {
    l.raum.is_none()
        && !l.eigengewicht
        && !l.manuelles_gewicht
        && !l.thermisch
        && l.punkt.is_none()
        && l.linie.is_none()
        && (l.v[2].abs() > 1e-10 || l.lokal)
        && !l.modell.as_ref().is_some_and(|v| {
            matches!(
                v.ansatz,
                crate::lastmodelle::Ansatz::Schnee(_) | crate::lastmodelle::Ansatz::Wind(_)
            )
        })
}
/// Nur globale, vertikale und vollständig verteilte Ansätze können
/// durch die vertikalen Raumlasten ersetzt werden.
pub(super) fn ersetzbar(l: &Last) -> bool {
    flaechenansatz(l)
        && !l.lokal
        && l.v[0] == 0.
        && l.v[1] == 0.
        && l.v[2] < 0.
        && l.moment.is_none()
        && l.gewichtshoehe.is_none()
}
fn paar(a: &str, b: &str) -> (String, String) {
    if a < b {
        (a.into(), b.into())
    } else {
        (b.into(), a.into())
    }
}
impl Bilanz {
    fn abgleich(&mut self, s: &System, b: &Buch) -> R<()> {
        let alt = s
            .lasten
            .iter()
            .filter(|l| l.raum.is_none())
            .collect::<Vec<_>>();
        if alt.len() + self.zeilen.len() > 4096 {
            return Err(
                "Bisherige und neue Lasten überschreiten die Grenze von 4.096 Zeilen.".into(),
            );
        }
        // Eine zurückgestellte Last ist weiterhin Teil des Entwurfs.
        // Ein neuer Abgleich ist nötig, wenn die zugehörigen Räume entfallen.
        for l in &b.ersetzt {
            if !flaechenansatz(l) {
                return Err(format!(
                    "{} · {} · nur freie Flächenlasten dürfen zurückgestellt werden.",
                    l.fall, l.id
                ));
            }
            let ziel = self.decken.get(&l.id);
            let ganz = ersetzbar(l);
            let v = ziel.filter(|_| ganz).map(|d| -l.v[2] * d.oberflaeche);
            self.zurueckgestellt_kn.push(v);
            if ziel.is_none() || !ganz {
                self.konflikt.push(format!("{} · {} · zurückgestellte Flächenlast ohne passende Raumzuweisung oder mit weiterer Lastkomponente. Wieder einsetzen und einzeln prüfen.",l.fall,l.id));
            } else if !beleg(&b.abgleich) {
                let text="Ersatz der bisherigen Flächenlasten begründen. Abgegrenzte Ansätze und Laststellungen angeben.".to_string();
                if !self.konflikt.contains(&text) {
                    self.konflikt.push(text)
                }
            }
        }
        let mut konflikte = vec![];
        for l in &alt {
            if b.eigen.contains(&l.id) && (l.eigengewicht || l.manuelles_gewicht) {
                self.konflikt.push(format!(
                    "{} · Eigengewicht wird bereits in {} erfasst.",
                    l.id, l.fall
                ))
            }
            if self.decken.contains_key(&l.id) && flaechenansatz(l) {
                if !l.quelle.is_empty()
                    && l.quelle != l.id
                    && self
                        .zeilen
                        .iter()
                        .any(|q| q.id == l.id && q.quelle == l.quelle)
                {
                    self.konflikt.push(format!("{} · {} · PLAN-Aufbau {} ist schon als Raumlast angesetzt. Doppelte Quelle auflösen.",l.id,l.fall,l.quelle));
                }
                konflikte.push(format!(
                    "{} · vorhandener Flächenansatz {} · {:?}.",
                    l.id, l.fall, l.v
                ));
            }
            if self.faelle.get(&l.fall).is_some_and(|f| f.lokal) {
                self.konflikt.push(format!(
                    "{} · eigene Qk-Stellung ohne weitere Lasten wählen.",
                    l.fall
                ))
            }
        }
        if !konflikte.is_empty() {
            if !beleg(&b.abgleich) {
                self.konflikt.push("Verbleibende Flächenansätze mit den Raumlasten abgleichen. Bisherige Lasten einzeln ersetzen oder getrennte Herkunft belegen.".into())
            }
            self.hinweise.extend(konflikte)
        }
        let mut einzel = BTreeSet::new();
        let mut lokal = BTreeSet::new();
        for l in &self.zeilen {
            let a = l.raum.as_ref().unwrap();
            if let Some(q) = l.punkt {
                let key = (
                    l.fall.clone(),
                    l.id.clone(),
                    q.map(|v| (v * 1e6).round() as i64),
                );
                if !einzel.insert(key)
                    || alt.iter().any(|m| {
                        m.fall == l.fall && m.id == l.id && m.punkt == l.punkt && m.v == l.v
                    })
                {
                    self.konflikt.push(format!("{} · {} · mögliche doppelte Punktlast am selben Ort. Prüfen und zusammenfassen.",l.fall,a.raum));
                }
            }
            if self.faelle[&l.fall].lokal && !lokal.insert(l.fall.clone()) {
                self.konflikt.push(format!(
                    "{} · mehrere Lasteinleitungen in einer Qk-Stellung. Eigene Fälle zuweisen.",
                    l.fall
                ))
            }
        }
        let mut paare = BTreeSet::new();
        // Auch getrennte Raumkategorien derselben Platte können denselben
        // örtlichen Nachweis betreffen. Freie Zusatzlasten nicht umdeuten.
        for l in self.zeilen.iter().filter(|l| lokal.contains(&l.fall)) {
            for q in self.zeilen.iter().filter(|q| {
                q.id == l.id && q.fall != l.fall && q.raum.as_ref().is_some_and(|a| a.nutzanteil)
            }) {
                paare.insert(paar(&q.fall, &l.fall));
            }
        }
        for (f, l) in &self.alternativ {
            paare.insert(paar(f, l));
            for a in &lokal {
                if a != l {
                    paare.insert(paar(a, l));
                }
            }
        }
        self.alternativ = paare;
        for (a, b) in &self.alternativ {
            if let Some(f) = s.kombinationen.iter().find(|f| {
                [a, b]
                    .iter()
                    .all(|n| f.faktoren.get(*n).is_some_and(|v| *v != 0.))
            }) {
                self.konflikt.push(format!(
                    "{} · {} und {} dürfen nicht gemeinsam wirken.",
                    f.name, a, b
                ))
            }
        }
        if let Some(n) = &s.norm {
            for (key, f) in &self.faelle {
                let Some(v) = n.aktionen.get(key) else {
                    continue;
                };
                if v.art != Art::Offen && v.art != f.art {
                    self.konflikt.push(format!(
                        "{key} · vorhandene Einwirkung {:?} passt nicht zu {:?}.",
                        v.art, f.art
                    ));
                }
                if f.lokal && v.alpha != 0. && v.alpha != 1. {
                    self.konflikt
                        .push(format!("{key} · keine Flächenreduktion auf örtliche Qk."));
                }
                if let Err(e) = crate::einwirkung::raumwert(
                    v,
                    &f.klasse,
                    f.lokal,
                    self.zeilen
                        .iter()
                        .filter(|l| &l.fall == key)
                        .filter_map(|l| {
                            let a = l.raum.as_ref()?;
                            if f.lokal {
                                Some(a.gesamt_kn)
                            } else if a.nutzanteil {
                                Some(-l.v[2])
                            } else {
                                None
                            }
                        }),
                ) {
                    self.konflikt.push(format!("{key} · {e}"))
                }
            }
        }
        Ok(())
    }
    fn passt(&self) -> R<()> {
        if let Some(k) = self.konflikt.first() {
            return Err(format!("Lastmanager · {k}"));
        }
        Ok(())
    }
    pub(crate) fn fallbildung(&self, faelle: &[crate::norm::Fall]) -> R<()> {
        for (a, b) in &self.alternativ {
            if let Some(z) = faelle.iter().find(|f| {
                [a, b]
                    .iter()
                    .all(|q| f.factors.get(*q).is_some_and(|v| *v != 0.))
            }) {
                return Err(format!("{} · keine gemeinsame Wirkung aus {a} und {b}. Gruppen und Ausschlüsse prüfen.",z.case));
            }
        }
        for name in self.faelle.keys() {
            if !faelle
                .iter()
                .any(|f| f.kind == "ULS_STR" && f.factors.get(name).is_some_and(|v| *v != 0.))
            {
                return Err(format!("{name} · keine wirksame STR-Kombination. Gruppen, Stellungen und Ausschlüsse prüfen."));
            }
        }
        Ok(())
    }
    pub fn kombinieren(&self, n: &mut crate::norm::Ansatz) {
        for (key, f) in &self.faelle {
            let a = n.aktionen.entry(key.clone()).or_default();
            if a.art == Art::Offen {
                a.art = f.art;
                a.kategorie = f.klasse.clone();
                if a.art == Art::Q {
                    a.alpha = 1.
                }
            }
        }
        for (a, b) in &self.alternativ {
            if let Some(v) = n.aktionen.get_mut(a) {
                v.ausschluss.insert(b.clone());
            }
            if let Some(v) = n.aktionen.get_mut(b) {
                v.ausschluss.insert(a.clone());
            }
        }
    }
}
impl Buch {
    pub(crate) fn pruefen(&self, s: &System, p: &Plan) -> R<Bilanz> {
        let x = self.vorschau(s, p)?;
        x.passt()?;
        if self.stand.is_empty()
            || x.stand != self.stand
            || s.lasten
                .iter()
                .filter(|l| l.raum.is_some())
                .ne(x.zeilen.iter())
        {
            return Err("Raumlasten, Lastempfänger oder Ausgangsstand geändert. Lastbilanz erneut prüfen und übernehmen.".into());
        }
        if let Some(n) = &s.norm {
            for (key, f) in &x.faelle {
                if n.aktionen.get(key).is_none_or(|v| v.art != f.art) {
                    return Err(format!("{key} · G/Q-Einwirkung im Lastmanager abgleichen."));
                }
            }
            for (a, b) in &x.alternativ {
                let u = &n.aktionen[a];
                let v = &n.aktionen[b];
                if !u.ausschluss.contains(b)
                    && !v.ausschluss.contains(a)
                    && !(u.muster == Muster::Alternativ
                        && v.muster == Muster::Alternativ
                        && !u.gruppe.is_empty()
                        && u.gruppe == v.gruppe)
                {
                    return Err(format!(
                        "Qk getrennt führen. Ausschluss zwischen {a} und {b} fehlt."
                    ));
                }
            }
        }
        Ok(x)
    }
}
pub(super) fn anwenden(s: &mut System, p: &Plan, stand: &str) -> R<Bilanz> {
    p.aktuell()?;
    let b = s.raumlasten.as_ref().ok_or("Kein Lastbuch geöffnet.")?;
    let x = b.vorschau(s, p)?;
    x.passt()?;
    if x.stand != stand {
        return Err("Vorschau nicht mehr aktuell.".into());
    }
    let mut neu = s.clone();
    neu.lasten.retain(|l| l.raum.is_none());
    neu.lasten.extend(x.zeilen.iter().cloned());
    neu.raumlasten.as_mut().unwrap().stand = x.stand.clone();
    if let Some(n) = &mut neu.norm {
        x.kombinieren(n)
    }
    neu.bestaetigt.clear();
    neu.raumlasten.as_ref().unwrap().pruefen(&neu, p)?;
    *s = neu;
    Ok(x)
}
