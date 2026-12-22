use super::*;
fn add(q: &mut [P], i: usize, v: P) -> R<()> {
    let a = q.get_mut(i).ok_or("Lastknoten existiert nicht")?;
    if !v.iter().all(|x| x.is_finite() && x.abs() < 1e9) {
        return Err("Ungültige Last".into());
    }
    a[0] += v[0];
    a[1] += v[1];
    Ok(())
}
impl Modell {
    pub(super) fn verteilen(
        &self,
        q: &Quelle,
        ort: Punkt,
        w: [f64; 6],
        ziel: &mut [P],
    ) -> R<Value> {
        let n = kreuz(self.x, self.y);
        let p = minus(ort, self.null);
        let uv = [dot(p, self.x), dot(p, self.y)];
        let d = diff(uv, self.knoten.get(q.ziel).ok_or("Lastknoten fehlt")?.p);
        let f = [w[0], w[1], w[2]];
        let m = [w[3], w[4], w[5]];
        if dot(n, p).abs() > 1e-6
            || dot(n, f).abs() > 1e-6
            || dot(m, self.x).abs() > 1e-6
            || dot(m, self.y).abs() > 1e-6
        {
            return Err("Randlast, Moment oder Bezugspunkt liegt außerhalb der Stabwerksebene. Räumliches Modell erforderlich".into());
        }
        let a = [dot(f, self.x), dot(f, self.y)];
        let moment = dot(n, m) + d[0] * a[1] - d[1] * a[0];
        let mut paar = [0.; 2];
        if moment.abs() > 1e-7 {
            let j = q
                .paar
                .ok_or("Randmoment oder Versatz vorhanden. Zweiten Knoten für Kräftepaar wählen")?;
            let arm = diff(
                self.knoten.get(j).ok_or("Momentenknoten fehlt")?.p,
                self.knoten[q.ziel].p,
            );
            if len(arm) < 1e-5 {
                return Err("Kräftepaar ohne Hebelarm".into());
            }
            paar = [-arm[1], arm[0]].map(|x| x * moment / len(arm).powi(2));
            add(ziel, j, paar)?;
        }
        add(ziel, q.ziel, diff(a, paar))?;
        Ok(
            json!({"pointXYZ":ort,"signedXYZ":w,"pointUV":uv,"forceUV":a,"momentAtTarget":moment,"target":q.ziel,"coupleNode":q.paar,"coupleForce":paar}),
        )
    }
    pub(super) fn lesen(&self, s: &System, f: Fem) -> R<Vec<Fall>> {
        let mut out = vec![];
        if !self.fem {
            if self.faelle.is_empty() || self.faelle.len() > 512 {
                return Err("Manuelle ULS_STR-Sätze ergänzen".into());
            }
            for a in &self.faelle {
                if leer(&a.name)
                    || leer(&a.beleg)
                    || a.lasten.is_empty()
                    || self
                        .faelle
                        .iter()
                        .filter(|b| b.name.trim() == a.name.trim())
                        .count()
                        != 1
                {
                    return Err("Eindeutiger manueller Fall, gleichzeitige Lasten und Herleitung erforderlich".into());
                }
                let mut werte = vec![[0.; 2]; self.knoten.len()];
                for v in &a.lasten {
                    add(&mut werte, v.ziel, v.f)?
                }
                out.push(Fall {
                    name: a.name.clone(),
                    werte,
                    quelle: json!({"manual":true,"basis":a.beleg,"kind":"ULS_STR"}),
                })
            }
            return Ok(out);
        }
        let (m, l) = f.ok_or("Bestätigte FEM-Ergebnisse fehlen")?;
        if self.quellen.is_empty()
            || self.quellen.len() > 64
            || self.null.iter().any(|x| !x.is_finite())
            || ![self.x, self.y]
                .into_iter()
                .all(|a| (norm(a) - 1.).abs() < 1e-8)
            || dot(self.x, self.y).abs() > 1e-8
        {
            return Err("1–64 Quellen, Ursprung und orthonormale Ebenenachsen angeben".into());
        }
        if m.regelstand != hash(&(s.norm.as_ref().unwrap(), &m.design, &s.kombinationen))
            || l.faelle.len() != m.faelle.len()
        {
            return Err("Regelwerk oder Rechenlauf veraltet".into());
        }
        let mut daten = vec![];
        for d in m.design.iter().filter(|d| d.kind == "ULS_STR") {
            let j = m
                .faelle
                .iter()
                .position(|k| k == &d.case)
                .ok_or("STR-Fall fehlt")?;
            let r = &l.faelle[j];
            if !r.fehler.is_finite() || r.fehler > 1e-5 || r.lager.len() != m.lager.len() {
                return Err("Unvollständige oder unausgeglichene Lösung".into());
            }
            daten.push((j, d, vec![[0.; 2]; self.knoten.len()], Vec::<Value>::new()));
        }
        if daten.is_empty() {
            return Err("Keine klassifizierten ULS_STR-Fälle".into());
        }
        for (i, q) in self.quellen.iter().enumerate() {
            if leer(&q.beleg)
                || self.quellen[..i].iter().any(|a| {
                    a.schnitt == q.schnitt
                        && if q.schnitt {
                            a.id == q.id && (a.station - q.station).abs() < 1e-7
                        } else {
                            a.lager == q.lager
                        }
                })
            {
                return Err(format!("Quelle {} · Beleg fehlt oder doppelte Last", i + 1));
            }
            let vor = if q.umkehren { -1. } else { 1. };
            if !q.schnitt {
                crate::polster::einzelwert(m, q.lager)?;
                let idx = m
                    .lager
                    .iter()
                    .position(|&k| k == q.lager)
                    .ok_or("Gewähltes Auflager fehlt")?;
                if m.punkte.get(q.lager) != Some(&q.ort) {
                    return Err("Lagerposition geändert. Neu zuordnen".into());
                }
                for (j, _, last, zeilen) in &mut daten {
                    let original = l.faelle[*j].lager[idx];
                    let v = self.verteilen(q, q.ort, original.map(|x| x * vor), last)?;
                    zeilen.push(
                        json!({"support":q.lager,"reaction":original,"sign":vor,"applied":v}),
                    );
                }
            } else {
                let mut t = s
                    .teile
                    .iter()
                    .find(|t| t.id == q.id && !t.flaeche)
                    .ok_or("Stabquelle fehlt")?
                    .clone();
                let [a, b] = t.punkte.ok_or("Stabachse fehlt")?;
                let dx = minus(b, a);
                let ax = stabschnitt::achsen(dx);
                if !(0.0..=norm(dx)).contains(&q.station) {
                    return Err("Schnittstelle außerhalb der Achse".into());
                }
                let p = plus(
                    plus(a, t.versatz.ok_or("Versatz fehlt")?),
                    einheit(dx).map(|x| x * q.station),
                );
                t.raster = Some(stabschnitt::Raster {
                    teilung: 1,
                    stationen: vec![q.station],
                });
                let ids: Vec<_> = m
                    .staebe
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| (a.4 == q.id).then_some(i))
                    .collect();
                let reihe = stabschnitt::auswerten(&t, m, l, &ids)?;
                for (j, d, last, zeilen) in &mut daten {
                    let c = &reihe.cases[*j];
                    if c.case != d.case {
                        return Err("Falscher Schnittfall".into());
                    }
                    let probe = c
                        .samples
                        .iter()
                        .find(|p| {
                            (p.x_m - q.station).abs() < 1e-7
                                && (p.side == "inside"
                                    || p.side == if q.links { "left" } else { "right" })
                        })
                        .ok_or("Schnittseite fehlt. Anfang rechts und Ende links wählen")?;
                    let xyz = std::array::from_fn(|r| {
                        vor * (0..3)
                            .map(|k| probe.values[k + 3 * (r / 3)] * ax[k][r % 3])
                            .sum::<f64>()
                    });
                    let v = self.verteilen(q, p, xyz, last)?;
                    zeilen.push(
                        json!({"member":q.id,"axes":ax,"sample":probe,"sign":vor,"applied":v}),
                    );
                }
            }
        }
        for (j, d, werte, beitrag) in daten {
            out.push(Fall{name:d.case.clone(),werte,quelle:json!({"manual":false,"caseIndex":j,"combination":d,"contributions":beitrag})})
        }
        Ok(out)
    }
}
