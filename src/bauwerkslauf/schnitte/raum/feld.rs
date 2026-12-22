//! Die Knotenbilanz ist die maßgebliche Gleichgewichtsaussage. Das Feld
//! wird davon unabhängig über die tatsächliche geschlossene Grenze der
//! Mittelflächen integriert. Kein Anteil wird auf die Bilanz skaliert.
use super::*;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Umfang {
    pub schema: &'static str,
    pub method: &'static str,
    pub segments: Vec<Segment>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mesh_resolution: Vec<aufloesung::Seite>,
    #[serde(skip)]
    pub(super) gewichte: Vec<anteile::Gewichte>,
    pub open: Vec<String>,
    pub centre_node: Option<usize>,
    pub design_approved: bool,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Seite {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equilibrated: Option<Kraft>,
    pub length_m: f64,
    pub pieces: usize,
    pub raw: Kraft,
    pub raw_shear_kn: f64,
    pub recovered_shear_kn: Option<f64>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Beitrag {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equilibrated: Option<Kraft>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flux_balance: Option<fluss::Abgleich>,
    pub flux_corner: bool,
    pub flux_projected: bool,
    pub length_m: f64,
    pub max_piece_m: f64,
    pub normal: Punkt,
    pub mean_u_mm: Punkt,
    pub peak_u_mm: Punkt,
    pub at_m: Punkt,
    pub balance: Kraft,
    pub raw: Kraft,
    pub recovered: Option<Kraft>,
    pub balance_shear_kn: f64,
    pub(in crate::bauwerkslauf::schnitte) shear_balance: Option<anteile::Zerlegung>,
    pub raw_shear_kn: f64,
    pub recovered_shear_kn: Option<f64>,
    pub sides: BTreeMap<&'static str, Seite>,
    pub projection: bool,
    pub corner: bool,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Feldbilanz {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flux_comparison: Vec<pfade::Vergleich>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equilibrated_residual: Option<Kraft>,
    pub path_comparison: Vec<pfade::Vergleich>,
    pub geometric_loads: bool,
    pub centre_u_mm: Option<Punkt>,
    pub members: BTreeMap<String, Beitrag>,
    pub raw_residual: Kraft,
    pub recovered_residual: Option<Kraft>,
    pub open: Vec<String>,
}

fn finite(v: Kraft) -> bool {
    v.iter().all(|w| w.is_finite())
}

impl Umfang {
    pub(crate) fn neu(raum: Raum, m: &Netz, teile: &[usize], stop: &AtomicBool) -> R<Self> {
        let mut segments = vec![];
        let mut gewichte = Vec::with_capacity(teile.len());
        let mut offen = BTreeSet::new();
        let mut laengen = BTreeMap::<&str, usize>::new();
        for &i in teile {
            abbrechen(stop)?;
            let id = m.schalen[i].2.as_str();
            laengen.entry(id).or_default();
            if m.segmentbasis.contains_key(&i) {
                return Err(format!("{id} · Anschlussraum auf ebene Teilflächen legen. Eine abschnittsweise wechselnde Schalennormale hat keine einheitliche Querkraft."));
            }
            raum.segmente(m, i, |t| {
                *laengen.entry(id).or_default() += 1;
                segments.push(t);
            })?;
            gewichte.push(anteile::Gewichte::neu(raum, m, i)?);
        }
        for (id, n) in laengen {
            if n == 0 {
                offen.insert(format!("{id} · Die Grenze berührt nur einen Rand oder eine Ecke. Kein auswertbarer Feldschnitt. Lage prüfen."));
            }
        }
        if segments.is_empty() {
            offen.insert(
                "Keine geschnittene Schale. Für Stäbe und Versatzarme zählt die Freischnittbilanz."
                    .into(),
            );
        }
        if !m.staebe.is_empty() || !m.arme.is_empty() {
            offen.insert("Stäbe und starre Arme sind über ihre Schnittbilanz enthalten. Der Feldvergleich betrifft nur Schalen.".into());
        }
        let centre_node = m
            .punkte
            .iter()
            .position(|&x| norm(minus(x, raum.mitte)) <= EPS);
        Ok(Self {
            schema:"kionov.joint-volume/1",
            method:"Schnittwirkung auf den Innenraum, global XYZ in kN und kNm um die Mitte. Seiten nach lokalen Achsen +X, −X, +Y, −Y, +Z, −Z. Das Feld ersetzt je geschnittener Schale den Knotenbeitrag. Bei Q* wird nur die Querkraft samt Hebelarm ersetzt. Die Normale des Bauteils bestimmt das Vorzeichen von Q. Keine Verteilung auf einzelne innere Anschlusskanten.",
            segments,mesh_resolution:Vec::new(),gewichte,open:offen.into_iter().collect(),centre_node,design_approved:false
        })
    }

    pub(crate) fn feld(
        &self,
        m: &Netz,
        f: &Fall,
        b: &bauwerk::Bilanz,
        schub: Option<&schub::Zeile>,
        raum: Raum,
        stop: &AtomicBool,
    ) -> R<Feldbilanz> {
        let (anteile, rest) = b
            .geometric
            .as_ref()
            .map_or((&b.contributions, b.residual), |g| {
                (&g.contributions, g.residual)
            });
        let mut v = Feldbilanz {
            path_comparison: Vec::new(),
            flux_comparison: Vec::new(),
            equilibrated_residual: (!self.segments.is_empty()).then_some(rest),
            geometric_loads: b.geometric.is_some(),
            centre_u_mm: self.centre_node.map(|i| f.u[i]),
            members: BTreeMap::new(),
            raw_residual: rest,
            recovered_residual: (!self.segments.is_empty()).then_some(rest),
            open: vec![],
        };
        if !v.geometric_loads {
            v.open
                .push("Verteilte Lasten nur diskret im Knotenbereich erfasst.".into());
        }
        for z in &self.segments {
            abbrechen(stop)?;
            let i = z.face;
            let (q, _, id) = &m.schalen[i];
            let h = Verlauf::neu(m, f, i)?;
            let bdm = schub.and_then(|s| s.feld.get(i)).and_then(Option::as_ref);
            let fluss = schub.and_then(|s| s.schnitt.get(&i));
            let d = minus(z.b_m, z.a_m);
            let l = norm(d);
            let a = v.members.entry(id.to_owned()).or_insert_with(|| Beitrag {
                normal: h.achsen[2],
                recovered: Some([0.; 6]),
                equilibrated: Some([0.; 6]),
                ..Default::default()
            });
            if norm(minus(a.normal, h.achsen[2])) > 1e-8 {
                return Err(format!(
                    "{id} · Wechselnde Schalenorientierung im Anschlussraum."
                ));
            }
            a.length_m += l;
            a.max_piece_m = a.max_piece_m.max(l);
            let seite = a
                .sides
                .entry(["+X", "-X", "+Y", "-Y", "+Z", "-Z"][z.side])
                .or_insert_with(|| Seite {
                    equilibrated: Some([0.; 6]),
                    recovered_shear_kn: Some(0.),
                    ..Default::default()
                });
            seite.length_m += l;
            seite.pieces += 1;
            if let Some(t) = fluss {
                a.flux_corner |= t.ecke;
                a.flux_projected |= t.innen;
            } else {
                a.equilibrated = None;
                seite.equilibrated = None;
            }
            if let Some(e) = bdm {
                a.corner |= e.eckanteil > 1e-7;
                a.projection |= e.sternlast > 1e-7;
            } else {
                a.recovered = None;
                seite.recovered_shear_kn = None;
            }
            let p = m.punkte[q[0]];
            let [u, w] = [1, 2].map(|j| minus(m.punkte[q[j]], p));
            let n = kreuz(u, w);
            // Die Verschiebung ist linear. Ihr Betragsmaximum liegt an
            // einem Segmentende. N und Q liefern höchstens quadratische
            // Momente um die Mitte, M ist höchstens quadratisch.
            for (j, gewicht) in [1., 4., 1.].into_iter().enumerate() {
                let x = plus(z.a_m, mal(d, 0.5 * j as f64));
                let hebel = minus(x, raum.mitte);
                let r = minus(x, p);
                let [r1, r2] = [kreuz(r, w), kreuz(u, r)].map(|y| dot(y, n) / dot(n, n));
                let e = [1. - r1 - r2, r1, r2];
                if e.iter().any(|t| !t.is_finite() || *t < -1e-6) {
                    return Err(format!(
                        "{id} · E{i} · Kontrollspur außerhalb des Elements."
                    ));
                }
                let weg = (0..3).fold([0.; 3], |v, k| plus(v, mal(f.u[q[k]], e[k])));
                if (a.length_m == l && j == 0) || norm(weg) > norm(a.peak_u_mm) {
                    a.peak_u_mm = weg;
                    a.at_m = x;
                }
                let gewicht = gewicht * l / 6.;
                a.mean_u_mm = plus(a.mean_u_mm, mal(weg, gewicht));
                let mut roh = h.bei(x);
                let [f, mom] = linie::wirkung(h.achsen, z.normal, roh);
                let wirkung = transport(f, mom, hebel).map(|p| p * gewicht);
                summe(&mut a.raw, wirkung);
                summe(&mut seite.raw, wirkung);
                if let Some(t) = fluss {
                    let [f, c] = t.schnitt(
                        e,
                        std::array::from_fn(|r| m.punkte[q[r]]),
                        h.achsen,
                        z.normal,
                    );
                    let kraft = transport(f, c, hebel).map(|p| p * gewicht);
                    if let Some(x) = &mut a.equilibrated {
                        summe(x, kraft);
                    }
                    if let Some(x) = &mut seite.equilibrated {
                        summe(x, kraft);
                    }
                }
                seite.raw_shear_kn += dot(f, a.normal) * gewicht;
                if let Some(bdm) = bdm {
                    [roh[6], roh[7]] = bdm.bei(e);
                    let [f, mom] = linie::wirkung(h.achsen, z.normal, roh);
                    if let Some(q) = &mut a.recovered {
                        summe(q, transport(f, mom, hebel).map(|p| p * gewicht));
                    }
                    if let Some(x) = &mut seite.recovered_shear_kn {
                        *x += dot(f, a.normal) * gewicht;
                    }
                }
            }
        }
        for (id, a) in &mut v.members {
            a.mean_u_mm = mal(a.mean_u_mm, 1. / a.length_m);
            a.balance = *anteile
                .get(id)
                .ok_or("Bauteil im Anschlussraum nicht bilanziert.")?;
            let kraft = |f: Kraft| dot([f[0], f[1], f[2]], a.normal);
            a.balance_shear_kn = kraft(a.balance);
            a.raw_shear_kn = kraft(a.raw);
            a.recovered_shear_kn = a.recovered.map(kraft);
            if a.projection || a.corner {
                v.open.push(format!("{id} · Projektion oder verzweigte Einleitung in einem geschnittenen Dreieck. Kanten und Abstände prüfen."));
            }
            if a.sides.values().any(|q| q.pieces < 2) {
                v.open.push(format!("{id} · Mindestens eine Schnittseite enthält nur ein Teilstück. Netz verfeinern."));
            }
            if !finite(a.raw)
                || a.equilibrated.is_some_and(|q| !finite(q))
                || a.recovered.is_some_and(|q| !finite(q))
                || !norm(a.mean_u_mm).is_finite()
                || !norm(a.peak_u_mm).is_finite()
            {
                return Err(format!("{id} · Nicht endlicher Wert im Anschlussraum."));
            }
            for j in 0..6 {
                v.raw_residual[j] += a.raw[j] - a.balance[j];
            }
            if a.flux_corner || a.flux_projected {
                v.open.push(format!("{id} · Rand des Anschlussraums berührt eine Eckverteilung oder eine projizierte Knotenaktion im Kraft- und Momentenfeld. Lastbreite und Lage kontrollieren."));
            }
            if let Some(g) = a.equilibrated {
                if let Some(r) = &mut v.equilibrated_residual {
                    for j in 0..6 {
                        r[j] += g[j] - a.balance[j];
                    }
                }
            } else {
                v.equilibrated_residual = None;
            }
            if let Some(g) = a.recovered {
                if let Some(r) = &mut v.recovered_residual {
                    for j in 0..6 {
                        r[j] += g[j] - a.balance[j];
                    }
                }
            } else {
                v.recovered_residual = None;
                v.open.push(format!(
                    "{id} · Q* fehlt. Schubkontrolle aktivieren und Rechenbereich prüfen."
                ));
            }
        }
        self.zerlegen(m, f, b, schub, &mut v, stop)?;
        if let Some(q) = schub {
            self.flussanteile(raum, m, f, b, q, &mut v, stop)?;
        }
        Ok(v)
    }
}
