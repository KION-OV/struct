//! Feste Anschlussräume als endliche Auswertegrößen. Ein kleiner
//! Unterschied zweier Integrale entkräftet keine punktuelle Singularität.
use super::*;
use schnitte::Kraft;
const KOMPO: [&str; 6] = ["Fx", "Fy", "Fz", "Mx", "My", "Mz"];

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Fallpunkt {
    pub case: String,
    pub member: String,
    pub measure: String,
    pub component: &'static str,
    pub unit: &'static str,
    pub xyz_m: Punkt,
    pub a: f64,
    pub b: f64,
    pub limit: f64,
    pub ratio: f64,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Satz {
    member: String,
    case: String,
    balance: [Kraft; 2],
    equilibrated: [Kraft; 2],
    direct: [Kraft; 2],
    mean_u_mm: [Punkt; 2],
    sides: BTreeMap<&'static str, [Kraft; 2]>,
    exceeded: usize,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Raum {
    pub fully_finer: bool,
    pub least_finer_share: f64,
    pub comparisons: usize,
    pub exceeded: usize,
    pub direct_exceeded: usize,
    pub critical: Fallpunkt,
    pub open: BTreeSet<String>,
    cases: Vec<Satz>,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Raeume {
    pub rooms: BTreeMap<String, Raum>,
    pub warnings: BTreeSet<String>,
    pub complete: bool,
    pub direct_exceeded: usize,
}

impl Raum {
    #[allow(clippy::too_many_arguments)]
    fn vergleichen(
        &mut self,
        case: &str,
        id: &str,
        name: &str,
        a: &[f64],
        b: &[f64],
        p: Punkt,
        g: &schnitte::Grenzen,
    ) -> R<()> {
        for (j, (&x, &y)) in a.iter().zip(b).enumerate() {
            let (unit, komp) = if a.len() == 3 {
                ("mm", ["ux", "uy", "uz"][j])
            } else {
                (if j < 3 { "kN" } else { "kNm" }, KOMPO[j])
            };
            let limit = g.limit(x, y, unit);
            let ratio = (y - x).abs() / limit;
            if !ratio.is_finite() {
                return Err(format!("{id} · {case} · Unzulässiger Wert am Anschluss."));
            }
            if self.comparisons == 0 || ratio > self.critical.ratio {
                self.critical = Fallpunkt {
                    case: case.into(),
                    member: id.into(),
                    measure: name.into(),
                    component: komp,
                    unit,
                    xyz_m: p,
                    a: x,
                    b: y,
                    limit,
                    ratio,
                };
            }
            self.comparisons += 1;
            self.exceeded += usize::from(ratio > 1.);
        }
        Ok(())
    }
}
pub(super) fn auswerten(
    vor: Sichtlauf<'_>,
    neu: Sichtlauf<'_>,
    g: &schnitte::Grenzen,
) -> R<Raeume> {
    let mut erg = Raeume {
        complete: true,
        ..Default::default()
    };
    for (a, b) in vor.schnitte.cuts.iter().zip(&neu.schnitte.cuts) {
        let Some(f) = &b.boundary else { continue };
        let u = a
            .boundary
            .as_ref()
            .ok_or("Anschlussraum in der Vorstufe fehlt.")?;
        let name = &a.plane.name;
        if a.plane != b.plane
            || a.cases.len() != b.cases.len()
            || a.cases.len() != neu.m.faelle.len()
        {
            return Err(format!(
                "{name} · Lage oder Lastfälle des Anschlussraums geändert."
            ));
        }
        let mut r = Raum {
            fully_finer: !f.mesh_resolution.is_empty()
                && f.mesh_resolution.iter().all(|d| d.fully_finer),
            least_finer_share: if f.mesh_resolution.is_empty() {
                0.
            } else {
                f.mesh_resolution
                    .iter()
                    .map(|d| d.finer_share)
                    .fold(1., f64::min)
            },
            ..Default::default()
        };
        r.open.extend(f.open.iter().chain(&u.open).cloned());
        for (x, y) in a.cases.iter().zip(&b.cases) {
            let case = &x.case;
            let mitte = a.plane.punkt;
            let sa = x
                .boundary_field
                .as_ref()
                .ok_or("Feldbezug der Vorstufe fehlt.")?;
            let sb = y
                .boundary_field
                .as_ref()
                .ok_or("Feldbezug der neuen Stufe fehlt.")?;
            if !sa.geometric_loads || !sb.geometric_loads {
                r.open.insert("Kontinuierliche Lastgrenze fehlt.".into());
            }
            if sa.members.keys().ne(sb.members.keys()) || sa.members.is_empty() || x.case != y.case
            {
                return Err(format!(
                    "{name} · {case} · Schalen oder Fallbezug im Anschlussraum unvollständig."
                ));
            }
            if let (Some(a), Some(b)) = (&sa.centre_u_mm, &sb.centre_u_mm) {
                r.vergleichen(case, "Mitte", "Verschiebung", a, b, mitte, g)?;
            }
            for (p, s) in [("vorher", sa), ("nachher", sb)] {
                for h in &s.open {
                    erg.warnings.insert(format!("{name} · {p} · {h}"));
                }
                for x in &s.path_comparison {
                    r.direct_exceeded += x.exceeded.as_ref().map_or(0, Vec::len);
                }
                if s.flux_comparison.is_empty() {
                    r.open
                        .insert("Keine vollständige Kraft- und Momentenkontrolle.".into());
                }
                for v in &s.flux_comparison {
                    r.vergleichen(
                        case,
                        v.member.as_deref().unwrap_or("Schalensumme"),
                        if p == "vorher" {
                            "Bilanz gegen Ausgleich im früheren Netz"
                        } else {
                            "Bilanz gegen Ausgleich im folgenden Netz"
                        },
                        &v.balance,
                        &v.field,
                        mitte,
                        g,
                    )?;
                }
            }
            let mut gesamt = [[0.; 6]; 2];
            let mut ausgleich = [[0.; 6]; 2];
            for (id, m) in &sa.members {
                let n = &sb.members[id];
                let (Some(e), Some(f)) = (m.equilibrated, n.equilibrated) else {
                    r.open
                        .insert(format!("{id} · Kraft- und Momentenausgleich fehlt."));
                    continue;
                };
                if m.flux_projected || n.flux_projected || m.flux_corner || n.flux_corner {
                    r.open.insert(format!("{id} · Rand durch eine projizierte Last oder einen verzweigten Eckanschluss. Lage prüfen."));
                }
                let mut v = Satz {
                    member: id.clone(),
                    case: case.clone(),
                    balance: [m.balance, n.balance],
                    equilibrated: [e, f],
                    direct: [m.raw, n.raw],
                    mean_u_mm: [m.mean_u_mm, n.mean_u_mm],
                    ..Default::default()
                };
                let start = r.exceeded;
                r.vergleichen(case, id, "Bilanz", &m.balance, &n.balance, mitte, g)?;
                r.vergleichen(case, id, "Kraft- und Momentenausgleich", &e, &f, mitte, g)?;
                r.vergleichen(
                    case,
                    id,
                    "Verschiebungsmittel",
                    &m.mean_u_mm,
                    &n.mean_u_mm,
                    mitte,
                    g,
                )?;
                if m.sides.keys().ne(n.sides.keys()) {
                    return Err(format!("{name} · {id} · Schnittseiten geändert."));
                }
                for (&seite, y) in &m.sides {
                    let z = &n.sides[seite];
                    if y.pieces < 2 || z.pieces < 2 {
                        r.open
                            .insert(format!("{id} · Zu wenige Teilstücke an {seite}."));
                    }
                    let (Some(u), Some(t)) = (y.equilibrated, z.equilibrated) else {
                        r.open
                            .insert(format!("{id} · Seite {seite} ohne gesicherten Feldbezug."));
                        continue;
                    };
                    r.vergleichen(case, id, seite, &u, &t, mitte, g)?;
                    v.sides.insert(seite, [u, t]);
                }
                v.exceeded = r.exceeded - start;
                for i in 0..2 {
                    for j in 0..6 {
                        gesamt[i][j] += v.balance[i][j];
                        ausgleich[i][j] += v.equilibrated[i][j];
                    }
                }
                r.cases.push(v);
            }
            if sa.members.len() > 1 {
                r.vergleichen(
                    case,
                    "Schalensumme",
                    "Bilanz",
                    &gesamt[0],
                    &gesamt[1],
                    mitte,
                    g,
                )?;
                r.vergleichen(
                    case,
                    "Schalensumme",
                    "Ausgleich",
                    &ausgleich[0],
                    &ausgleich[1],
                    mitte,
                    g,
                )?;
            }
        }
        erg.direct_exceeded += r.direct_exceeded;
        erg.complete &= r.open.is_empty() && r.fully_finer && r.comparisons > 0 && r.exceeded == 0;
        if erg.rooms.insert(name.clone(), r).is_some() {
            return Err(format!("Anschlussraum {name} doppelt."));
        }
    }
    Ok(erg)
}
