use super::*;
use crate::bauwerkslauf::schnitte::addiere;

fn projektion(ort: Punkt, kraft: Punkt) -> Wrench {
    let [x, y, z] = kraft;
    let [a, b, c] = kreuz(ort, kraft);
    [x, y, z, a, b, c]
}
pub(super) fn summe(x: &mut Wrench, y: Wrench) {
    for i in 0..6 {
        x[i] += y[i]
    }
}
fn punkt(v: &mut Wrench, x: Punkt, f: Punkt) {
    summe(v, projektion(x, f))
}
fn kontrolle(x: &Wrench, y: &Wrench, d: &Wrench) -> R<Wrench> {
    let delta = std::array::from_fn(|i| y[i] - x[i]);
    if (0..6).any(|i| {
        !delta[i].is_finite() || !d[i].is_finite() || delta[i].abs() > 1e-6 + 1e-8 * (1. + d[i])
    }) {
        return Err(format!("Kraft oder erstes Moment stimmt nicht. Geometrie {x:.7?}, verteilte Last {y:.7?}, Differenz {delta:.7?}."));
    }
    Ok(delta)
}
pub(super) fn druckdreieck(g: &Geometrie, e: &Ergebnis, p: [Punkt; 3]) -> Wrench {
    let a = norm(kreuz(minus(p[1], p[0]), minus(p[2], p[0]))) / 2.;
    let mut q = [a * e.grundwert / 3.; 3];
    for (z, w) in e.grenzen.iter().zip(&e.zonen) {
        let (_, v) = super::super::integriere(g, p, z, w.map(|a| a - e.grundwert));
        for j in 0..3 {
            q[j] += v[j];
        }
    }
    let mut v = [0.; 6];
    for (x, w) in p.into_iter().zip(q) {
        punkt(&mut v, x, e.richtung.map(|z| z * w));
    }
    v
}
pub(super) fn linie(v: &mut Wrench, a: Punkt, b: Punkt, x: Punkt, y: Punkt) {
    let h = norm(minus(b, a)) / 6.;
    punkt(v, a, std::array::from_fn(|i| h * (2. * x[i] + y[i])));
    punkt(v, b, std::array::from_fn(|i| h * (x[i] + 2. * y[i])));
}

impl Bild {
    pub(super) fn windbeitraege(
        &self,
        h: &Empfaenger,
        z: &Wind,
        k: &Korrektur,
        platte: bool,
    ) -> R<(String, f64)> {
        if let Some(q) = k.wert {
            return Ok(("Einzelwert".into(), q));
        }
        let außen = h.aussen.ok_or("Äußere Normale am Bauteil bestimmen.")?;
        if platte && außen[2].abs() > 1e-7 {
            return Ok((
                "Geneigtes Feld oder Dach".into(),
                z.cpe
                    .ok_or("cpe der Dachfläche oder Korrektur pro Feld eingeben.")?,
            ));
        }
        let winkel = self
            .winkel
            .filter(|x| x.is_finite() && x.abs() <= 360.)
            .ok_or("Strömungswinkel oder Feldwert festlegen.")?
            .to_radians();
        let k = dot(außen, [winkel.cos(), winkel.sin(), 0.]);
        let (seite, x) = if (1. + k).abs() < 1e-6 {
            ("Luv", self.luv)
        } else if (1. - k).abs() < 1e-6 {
            ("Lee", self.lee)
        } else if k.abs() < 1e-6 {
            ("Seite", self.seite)
        } else {
            return Err(format!(
                "Schräger Anstrom (n · v = {k:.4}) · cpe direkt am Empfänger festlegen."
            ));
        };
        Ok((
            seite.into(),
            x.ok_or_else(|| format!("{seite} · cpe oder Einzelwert angeben."))?,
        ))
    }
}
impl Stellung {
    fn wert(&mut self, v: Wrench) {
        summe(&mut self.expected, v);
        summe(&mut self.scale, v.map(f64::abs));
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn erfassen(
        &mut self,
        zeilen: &mut Vec<Last>,
        t: &Körper,
        p: &Plan,
        h: &Empfaenger,
        b: &Bild,
        fall: &str,
        cpi: Option<f64>,
        beleg: &Beleg,
        land: &str,
    ) -> R<()> {
        let id = t.id.as_str();
        let basis = Korrektur::default();
        let k = b.felder.get(id).unwrap_or(&basis);
        if k != &basis && !text(&k.grund) {
            return Err("Feldkorrektur, Zone oder begründeten Entfall belegen.".into());
        }
        if k.auslassen {
            if k.ze.is_some() || k.qp.is_some() || k.wert.is_some() || !k.zonen.is_empty() {
                return Err(
                    "Feld gleichzeitig ausgenommen und geändert. Korrekturen überprüfen.".into(),
                );
            }
            self.members
                .insert(id.into(), json!({"excluded":true,"reason":k.grund}));
            return Ok(());
        }
        let g = Geometrie::neu(t)?;
        let mut rechenweg = String::new();
        let (ansatz, breite) = match &b.last {
            Ansatz::Wind(v) => {
                let mut z = v.clone();
                z.aussen = h.aussen.ok_or("Äußere Einheitsnormale festlegen.")?;
                let (typ, pe) = b.windbeitraege(h, &z, k, t.flaeche)?;
                z.cpe = Some(pe);
                if let Some(a) = cpi {
                    z.cpi = Some(a);
                }
                if let Some(a) = k.ze {
                    z.ze = a;
                }
                if let Some(a) = k.qp {
                    if z.profil.is_some() {
                        return Err(
                            "Direkter Böendruck widerspricht aktivem Geschwindigkeitsprofil."
                                .into(),
                        );
                    }
                    z.qp[0] = a;
                }
                if z.profil.is_none() && k.ze.is_some() && k.qp.is_none() {
                    return Err(
                        "Für abweichende Bezugshöhe den zugehörigen qp-Wert belegen.".into(),
                    );
                }
                rechenweg = format!("{typ} · cpe {pe:.5} · äußere Normale {:.5?}", z.aussen);
                (Ansatz::Wind(z), h.band_w)
            }
            Ansatz::Schnee(v) => {
                if k.ze.is_some() || k.qp.is_some() {
                    return Err("Keine Windfelder in einer Schneestellung.".into());
                }
                let mut z = v.clone();
                if let Some(a) = k.wert {
                    z.mu = Some(a)
                }
                if !t.flaeche {
                    z.neigung = h.neigung;
                }
                (Ansatz::Schnee(z), h.band_s)
            }
            _ => return Err("Keine gültige Wettereinwirkung.".into()),
        };
        let mut l = Last {
            id: id.into(),
            fall: fall.into(),
            modell: Some(Box::new(Modell {
                land: land.into(),
                ausgabe: beleg.ausgabe.clone(),
                fundstelle: format!(
                    "{} · {} · {} · {}",
                    beleg.abschnitt, beleg.quelle, b.beleg, k.grund
                ),
                ursprung: format!("Wetterbild {fall} · {id}"),
                breite: if t.flaeche { 0. } else { breite },
                ansatz,
                zonen: k.zonen.clone(),
                stand: String::new(),
            })),
            ..Default::default()
        };
        uebernehmen(&mut l, t, p)?;
        let e = l.modell.as_ref().unwrap().berechnen(t)?;
        let mut glied = [0.; 6];
        let anfang = zeilen.len();
        zeilen.push(l);
        let mut oeffnungen = vec![];
        if let Some(rand) = &g.rand {
            for d in &rand.dreiecke {
                let v = druckdreieck(&g, &e, d.map(|j| rand.punkte[j]));
                self.wert(v);
                summe(&mut glied, v);
            }
            let r = ringe(t)?;
            if r.len() - 1 != h.oeffnungen.len() {
                return Err("Öffnungszahl geändert. Hülle neu prüfen.".into());
            }
            if !h.oeffnungen.is_empty() && !text(&h.begruendung) {
                return Err("Ansatz und Lastweg der Öffnungen belegen.".into());
            }
            for (j, (o, rand)) in h.oeffnungen.iter().zip(&r[1..]).enumerate() {
                match o {
                    Loch::Offen => {
                        return Err(format!(
                            "Öffnung {} · Füllung und Lastweg ungeklärt.",
                            j + 1
                        ))
                    }
                    Loch::Frei => oeffnungen
                        .push(json!({"opening":j,"bearing":"unloaded","reason":h.begruendung})),
                    _ => {
                        let aus = randlast::berechnen(rand, *o, &g, &e, id, fall, zeilen)
                            .map_err(|x| format!("Öffnung {} · {x}", j + 1))?;
                        let d = kontrolle(&aus.flaeche, &aus.rand, &aus.skala)?;
                        self.wert(aus.flaeche);
                        summe(&mut glied, aus.flaeche);
                        oeffnungen.push(json!({"opening":j,"bearing":o,"cornersM":rand,"areaKN":aus.flaeche,"fromEdgesKN":aus.rand,"difference":d,
                            "edgeLoads":&zeilen[aus.start..],"reason":h.begruendung}));
                    }
                }
            }
        } else {
            if !h.oeffnungen.is_empty() || !text(&h.begruendung) {
                return Err("Tragstab ohne Öffnungen verwenden und Einzugsbreite sowie Lastabgrenzung belegen.".into());
            }
            let [a, b]: [Punkt; 2] = t.eckpunkte().try_into().map_err(|_| "Stabachse fehlt.")?;
            linie(&mut glied, a, b, e.v(), e.v());
            self.wert(glied);
        }
        self.members.insert(
            id.into(),
            json!({"forceMoment":glied,"application":rechenweg,"derivation":e,
            "openings":oeffnungen,"rows":zeilen.len()-anfang,"reason":k.grund}),
        );
        Ok(())
    }
}
impl Nachweis {
    pub(crate) fn fallbildung(&self, f: &[crate::norm::Fall]) -> R<()> {
        for id in self.cases.keys() {
            if !f
                .iter()
                .any(|a| a.kind == "ULS_STR" && a.factors.get(id).is_some_and(|x| *x != 0.))
            {
                return Err(format!("{id} · Kein wirksamer STR-Fall im Gebäudemodell."));
            }
        }
        for a in f {
            let mut gruppen = BTreeSet::new();
            for (id, q) in &a.factors {
                if let Some(b) = self.cases.get(id).filter(|_| *q != 0.) {
                    if !gruppen.insert(b.kind) {
                        return Err(format!(
                            "{} · alternative Wetterstellungen vermischt.",
                            a.case
                        ));
                    }
                    if b.kind == "wind" && a.kind == "ULS_SEIS" {
                        return Err(format!(
                            "{id} · Windanteil in seismischer Gewichtskombination."
                        ));
                    }
                }
            }
        }
        Ok(())
    }
    pub(crate) fn vergleichen(&self, m: &Netz) -> R<BTreeMap<String, Value>> {
        let mut felder = BTreeMap::new();
        let mut bezug = BTreeMap::new();
        for (i, key) in m.faelle.iter().enumerate() {
            if self.cases.contains_key(key) {
                bezug.insert(i, [0.; 6]);
            }
        }
        for &(i, j, x, k) in &m.lasten {
            if let Some(v) = bezug.get_mut(&k) {
                let mut f = [0.; 6];
                f[j] = x;
                addiere(v, f, m.punkte[i], 1.);
            }
        }
        for (i, (a, b, _, _, id)) in m.staebe.iter().enumerate() {
            if let Some(q) = m.segmentlast.get(&i).or_else(|| m.linien.get(id)) {
                for (&k, v) in &mut bezug {
                    if let Some(&w) = q.get(k) {
                        linie(v, m.punkte[*a], m.punkte[*b], w, w);
                    }
                }
            }
        }
        if bezug.len() != self.cases.len() {
            return Err("Ein Wetterfall fehlt im Netz.".into());
        }
        for (i, v) in bezug {
            let id = &m.faelle[i];
            let soll = &self.cases[id];
            let d =
                kontrolle(&soll.expected, &v, &soll.scale).map_err(|x| format!("{id} · {x}"))?;
            felder.insert(
                id.clone(),
                json!({"expected":soll.expected,"applied":v,"difference":d}),
            );
        }
        Ok(felder)
    }
}
