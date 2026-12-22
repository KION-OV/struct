//! Projektbezogene numerische Ziele. Kein pauschaler Prozentwert und keine
//! Umdeutung eines Vergleichs zweier Netze in eine Tragfähigkeitsfreigabe.
use super::*;
type Gruppen = BTreeMap<&'static str, BTreeMap<&'static str, Reihe>>;

use schnitte::schub::vergleich::innenstellen;

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Pruefung {
    pub(crate) limits: Option<schnitte::Grenzen>,
    pub(crate) coverage: BTreeMap<String, Deckung>,
    pub(crate) families: Gruppen,
    pub(crate) member_families: BTreeMap<String, Gruppen>,
    pub(crate) members: BTreeMap<String, BTreeMap<&'static str, Fund>>,
    pub(crate) sections: BTreeMap<String, BTreeMap<&'static str, Fund>>,
    pub(crate) offen: BTreeMap<String, String>,
    pub(crate) exceeded: usize,
    pub(crate) comparisons: usize,
}
/// Klassifizierung am **Ausgangselement**. Mehr Elemente im Gebäude sagen
/// noch nichts über die untersuchte Wand oder den Einzelstab aus.
#[derive(Serialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Deckung {
    pub unit: &'static str,
    pub reference_elements: usize,
    pub refined_elements: usize,
    pub directly_refined: usize,
    pub unchanged: usize,
    pub other: usize,
    pub measure: f64,
    pub refined_measure: f64,
    pub share_by_measure: f64,
}
impl Deckung {
    pub(super) fn element(&mut self, mass: f64, gleich: bool, kleiner: bool) {
        self.reference_elements += 1;
        self.measure += mass;
        if gleich {
            self.unchanged += 1
        } else if kleiner {
            self.directly_refined += 1;
            self.refined_measure += mass;
        } else {
            self.other += 1
        }
        self.share_by_measure = self.refined_measure / self.measure;
    }
    pub fn voll(&self) -> bool {
        self.directly_refined > 0 && self.directly_refined == self.reference_elements
    }
    pub fn beschreibung(&self) -> String {
        format!("{} → {} Elemente · {:.2} % von {:.3} {} durchgehend kleiner belegt · {} unverändert · {} anders geteilt",
            self.reference_elements,self.refined_elements,self.share_by_measure*100.,self.measure,self.unit,self.unchanged,self.other)
    }
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Reihe {
    pub comparisons: usize,
    pub exceeded: usize,
    pub unit: &'static str,
    pub case: String,
    pub subject: String,
    pub component: &'static str,
    pub absolute_difference: f64,
    pub limit: Option<f64>,
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Fund {
    pub case: String,
    pub family: &'static str,
    pub reference: f64,
    pub refined: f64,
    pub delta: f64,
    pub limit: Option<f64>,
    pub unit: &'static str,
    pub xyz_m: Punkt,
    pub exceeded: bool,
    pub component: &'static str,
    pub side: &'static str,
}
impl Pruefung {
    pub(super) fn deckung(
        &mut self,
        id: &str,
        einheit: &'static str,
        anzahl: usize,
    ) -> R<&mut Deckung> {
        if !self.coverage.contains_key(id) {
            self.coverage.insert(
                id.into(),
                Deckung {
                    unit: einheit,
                    refined_elements: anzahl,
                    ..Default::default()
                },
            );
        }
        let d = self.coverage.get_mut(id).unwrap();
        if d.unit != einheit || d.refined_elements != anzahl || anzahl == 0 {
            return Err(format!(
                "{id} · Bauteilbezug für die Verfeinerung nicht eindeutig."
            ));
        }
        Ok(d)
    }
    pub(super) fn abschliessen(&mut self) {
        for id in self.members.keys() {
            if self.coverage.get(id).is_some_and(Deckung::voll) {
                continue;
            }
            let grund=match self.coverage.get(id) {
                None=>"Geometrische Verfeinerung nicht ermittelt.".to_owned(),
                Some(d) if d.unchanged==d.reference_elements=>"Unverändertes Bauteilnetz. Hier wird nur die Wirkung von Änderungen im übrigen Modell gemessen.".to_owned(),
                Some(d)=>format!("Nur {:.2} % des Bauteils durchgehend feiner belegt. Örtlichen Einfluss prüfen.",100.*d.share_by_measure),
            };
            if let Some(q) = self.offen.get_mut(id) {
                q.push(' ');
                q.push_str(&grund);
            } else {
                self.offen.insert(id.clone(), grund);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn zaehlen(
        &mut self,
        schnitt: bool,
        familienname: &'static str,
        typ: &'static str,
        einheit: &'static str,
        id: &str,
        fall: &str,
        komponente: &'static str,
        differenz: f64,
        grenze: Option<f64>,
    ) {
        let a = differenz.abs();
        let ueber = usize::from(grenze.is_some_and(|g| a > g));
        self.exceeded += ueber;
        self.comparisons += 1;
        let buchen = |gruppen: &mut Gruppen| {
            let z = gruppen
                .entry(familienname)
                .or_default()
                .entry(typ)
                .or_default();
            if z.comparisons == 0
                || a - grenze.unwrap_or(0.) > z.absolute_difference - z.limit.unwrap_or(0.)
            {
                z.unit = einheit;
                z.case = fall.to_owned();
                z.subject = id.to_owned();
                z.component = komponente;
                z.absolute_difference = a;
                z.limit = grenze;
            }
            z.comparisons += 1;
            z.exceeded += ueber;
        };
        buchen(&mut self.families);
        if !schnitt {
            if !self.member_families.contains_key(id) {
                self.member_families.insert(id.into(), Gruppen::new());
            }
            buchen(self.member_families.get_mut(id).unwrap());
        }
    }
    pub fn neu(s: &System) -> Self {
        Self {
            limits: s.schnitte.as_ref().and_then(|v| v.grenzen.clone()),
            ..Default::default()
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paar(
        &mut self,
        teil: &str,
        typ: &'static str,
        unit: &'static str,
        case: &str,
        family: &'static str,
        component: &'static str,
        side: &'static str,
        reference: f64,
        refined: f64,
        ort: impl FnOnce() -> Punkt,
    ) {
        self.buchen(
            false, teil, typ, unit, case, family, component, side, reference, refined, ort,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn buchen(
        &mut self,
        schnitt: bool,
        teil: &str,
        typ: &'static str,
        unit: &'static str,
        case: &str,
        family: &'static str,
        component: &'static str,
        side: &'static str,
        reference: f64,
        refined: f64,
        ort: impl FnOnce() -> Punkt,
    ) {
        if !reference.is_finite() || !refined.is_finite() {
            self.offen
                .insert(teil.into(), "Nicht endlicher Vergleichswert.".into());
            return;
        }
        let limit = self
            .limits
            .as_ref()
            .map(|g| g.limit(reference, refined, unit));
        let delta = refined - reference;
        let exceeded = limit.is_some_and(|l| delta.abs() > l);
        self.zaehlen(
            schnitt, family, typ, unit, teil, case, component, delta, limit,
        );
        let map = if schnitt {
            &mut self.sections
        } else {
            &mut self.members
        };
        let id = teil;
        if !map.contains_key(id) {
            map.insert(id.into(), BTreeMap::new());
        }
        let v = map.get_mut(id).unwrap();
        if v.get(typ).is_none_or(|z| {
            delta.abs() - limit.unwrap_or(0.) > z.delta.abs() - z.limit.unwrap_or(0.)
        }) {
            v.insert(
                typ,
                Fund {
                    case: case.into(),
                    family,
                    component,
                    side,
                    unit,
                    xyz_m: ort(),
                    reference,
                    refined,
                    delta,
                    limit,
                    exceeded,
                },
            );
        }
    }
    pub(crate) fn offen_fuer(&self, id: &str) -> bool {
        self.limits.is_none()
            || self.offen.contains_key(id)
            || !self.coverage.get(id).is_some_and(Deckung::voll)
            || self
                .members
                .get(id)
                .is_none_or(|m| m.values().any(|f| f.exceeded))
    }
    pub(super) fn schnitte(&mut self, a: &schnitte::Bericht, b: &schnitte::Bericht) -> R<()> {
        if a.cuts.len() != b.cuts.len()
            || a.lines.len() != b.lines.len()
            || a.movement_pairs.len() != b.movement_pairs.len()
        {
            return Err("Kontrollschnitte stimmen nicht überein.".into());
        }
        for (u, v) in a.movement_pairs.iter().zip(&b.movement_pairs) {
            if u.pair != v.pair || u.cases.len() != v.cases.len() {
                return Err("Messbereiche in den beiden Netzen nicht identisch.".into());
            }
            if let (Some(x), Some(y)) = (&u.reference, &v.reference) {
                if (x.area_m2 - y.area_m2).abs() > 1e-7 * x.area_m2
                    || norm(minus(x.centre_m, y.centre_m)) > 1e-7
                {
                    return Err(format!(
                        "{} · Abweichende Fläche oder Schwerpunktlage der Bezugsplatte.",
                        u.pair.name
                    ));
                }
            }
            let id = u.pair.name.as_str();
            for (p, q) in u.cases.iter().zip(&v.cases) {
                if p.case != q.case || p.family != q.family || p.limit_mm != q.limit_mm {
                    return Err(format!(
                        "{id} · Fälle oder Grenzen der Relativbewegung ungleich."
                    ));
                }
                for (typ, x, y, ort) in [
                    ("Messpunkt A", p.a_mm, q.a_mm, u.pair.a.punkt),
                    ("Messpunkt B", p.b_mm, q.b_mm, u.pair.b.punkt),
                    ("Relativweg", p.relative_mm, q.relative_mm, u.pair.b.punkt),
                ] {
                    for j in 0..3 {
                        self.buchen(
                            true,
                            id,
                            typ,
                            "mm",
                            &p.case,
                            p.family,
                            ["ux", "uy", "uz"][j],
                            "global",
                            x[j],
                            y[j],
                            || ort,
                        );
                    }
                }
                self.buchen(
                    true,
                    id,
                    "Messrichtung",
                    "mm",
                    &p.case,
                    p.family,
                    "Weg",
                    "B minus A",
                    p.selected_mm,
                    q.selected_mm,
                    || u.pair.b.punkt,
                );
                if let (Some(x), Some(y)) = (&p.rotation, &q.rotation) {
                    for j in 0..3 {
                        for (typ, m, n) in [
                            ("Plattendrehung", x.movement_mm, y.movement_mm),
                            ("Rest zur Plattendrehung", x.remaining_mm, y.remaining_mm),
                        ] {
                            self.buchen(
                                true,
                                id,
                                typ,
                                "mm",
                                &p.case,
                                p.family,
                                ["ux", "uy", "uz"][j],
                                "Diagnose",
                                m[j],
                                n[j],
                                || u.pair.b.punkt,
                            );
                        }
                    }
                }
            }
        }
        if a.pads.len() != b.pads.len() {
            return Err("Kontrolle der Auflagerflächen unvollständig.".into());
        }
        for (u, v) in a.pads.iter().zip(&b.pads) {
            if u.pad != v.pad
                || u.cases.len() != v.cases.len()
                || (u.area_m2 - v.area_m2).abs() > 1e-7 * u.area_m2
            {
                return Err(
                    "Abweichende Geometrie, Steifigkeit oder Fälle der Auflagerfläche.".into(),
                );
            }
            for (p, q) in u.cases.iter().zip(&v.cases) {
                if p.case != q.case || p.family != q.family {
                    return Err("Fall der Auflagerfläche stimmt nicht überein.".into());
                }
                for (j, w) in [
                    ("Druckanteil", [p.compression_kn, q.compression_kn]),
                    ("Zuganteil", [p.tension_kn, q.tension_kn]),
                    ("Abhebung", [p.peak_lift_mm, q.peak_lift_mm]),
                ] {
                    self.buchen(
                        true,
                        &u.pad.name,
                        if j == "Abhebung" {
                            "Auflagerfläche · Weg"
                        } else {
                            "Auflagerfläche · Kraft"
                        },
                        if j == "Abhebung" { "mm" } else { "kN" },
                        &p.case,
                        p.family,
                        j,
                        "Fläche",
                        w[0],
                        w[1],
                        || u.pad.mitte,
                    );
                }
            }
        }
        let komponente = ["Fx", "Fy", "Fz", "Mx", "My", "Mz"];
        for (u, v) in a.cuts.iter().zip(&b.cuts) {
            let id = u.plane.name.as_str();
            if u.plane != v.plane || u.cases.len() != v.cases.len() {
                return Err("Kontrollebene abweichend.".into());
            }
            for (p, q) in u.cases.iter().zip(&v.cases) {
                if p.case != q.case {
                    return Err("Lastfall im Gebäudeschnitt abweichend.".into());
                }
                if let (Some(x), Some(y)) = (&p.boundary_field, &q.boundary_field) {
                    if x.members.keys().ne(y.members.keys()) {
                        return Err(format!("{id} · Der Anschlussraum schneidet in den beiden Netzen unterschiedliche Schalen. Geometrie und Abmessungen prüfen."));
                    }
                    for msg in x.open.iter().chain(&y.open).chain(
                        u.boundary
                            .iter()
                            .chain(&v.boundary)
                            .flat_map(|b| b.open.iter()),
                    ) {
                        self.offen
                            .entry(id.to_owned())
                            .or_insert_with(|| msg.clone());
                    }
                    for (member, l) in &x.members {
                        let r = &y.members[member];
                        let key = format!("{id} · {member}");
                        if (l.length_m - r.length_m).abs() > 1e-6 * (1. + l.length_m)
                            || l.sides.keys().ne(r.sides.keys())
                            || l.sides.iter().any(|(n, h)| {
                                (h.length_m - r.sides[n].length_m).abs() > 1e-6 * (1. + h.length_m)
                            })
                        {
                            return Err(format!(
                                "{key} · Schnittlängen im Anschlussraum sind unterschiedlich."
                            ));
                        }
                        if r.max_piece_m >= l.max_piece_m - 1e-9 {
                            self.offen.entry(key.clone()).or_insert_with(|| {
                                "Längste Teilstrecke im Anschlussraum nicht feiner aufgelöst."
                                    .into()
                            });
                        }
                        let mut check = |typ, einheit, komponente, seite, a, b| {
                            self.buchen(
                                true,
                                &key,
                                typ,
                                einheit,
                                &p.case,
                                p.family,
                                komponente,
                                seite,
                                a,
                                b,
                                || u.plane.punkt,
                            )
                        };
                        for (j, h) in komponente.iter().enumerate() {
                            let e = if j < 3 { "kN" } else { "kNm" };
                            check(
                                if j < 3 {
                                    "Raum · Bilanz F"
                                } else {
                                    "Raum · Bilanz M"
                                },
                                e,
                                *h,
                                "XYZ",
                                l.balance[j],
                                r.balance[j],
                            );
                            check(
                                if j < 3 {
                                    "Raum · Feld F"
                                } else {
                                    "Raum · Feld M"
                                },
                                e,
                                *h,
                                "XYZ",
                                l.raw[j],
                                r.raw[j],
                            );
                            if let (Some(g), Some(t)) = (l.recovered, r.recovered) {
                                check(
                                    if j < 3 {
                                        "Raum · Feld mit Q* F"
                                    } else {
                                        "Raum · Feld mit Q* M"
                                    },
                                    e,
                                    *h,
                                    "XYZ",
                                    g[j],
                                    t[j],
                                );
                            }
                            if let (Some(g), Some(t)) = (l.equilibrated, r.equilibrated) {
                                check(
                                    if j < 3 {
                                        "Raum · Gleichgewicht F"
                                    } else {
                                        "Raum · Gleichgewicht M"
                                    },
                                    e,
                                    *h,
                                    "XYZ",
                                    g[j],
                                    t[j],
                                );
                            }
                            if j < 3 {
                                check(
                                    "Raum · Wegmittel",
                                    "mm",
                                    ["Ux", "Uy", "Uz"][j],
                                    "XYZ",
                                    l.mean_u_mm[j],
                                    r.mean_u_mm[j],
                                );
                            }
                        }
                        check(
                            "Raum · Q Bilanz",
                            "kN",
                            "Q",
                            "Normal",
                            l.balance_shear_kn,
                            r.balance_shear_kn,
                        );
                        check(
                            "Raum · Q direkt",
                            "kN",
                            "Q",
                            "Normal",
                            l.raw_shear_kn,
                            r.raw_shear_kn,
                        );
                        if let (Some(a), Some(b)) = (l.recovered_shear_kn, r.recovered_shear_kn) {
                            check("Raum · Q*", "kN", "Q*", "Normal", a, b);
                        }
                        for (n, x) in &l.sides {
                            let y = &r.sides[n];
                            check(
                                "Raum · Seiten Q",
                                "kN",
                                "Q",
                                *n,
                                x.raw_shear_kn,
                                y.raw_shear_kn,
                            );
                            if let (Some(a), Some(b)) = (x.recovered_shear_kn, y.recovered_shear_kn)
                            {
                                check("Raum · Seiten Q*", "kN", "Q*", *n, a, b);
                            }
                        }
                    }
                } else if u.plane.kasten.is_some() {
                    return Err(format!("{id} · Feldkontrolle fehlt in einem Netz."));
                }
                for j in 0..6 {
                    self.buchen(
                        true,
                        id,
                        if j < 3 {
                            "Schnittkräfte"
                        } else {
                            "Schnittmomente"
                        },
                        if j < 3 { "kN" } else { "kNm" },
                        &p.case,
                        p.family,
                        komponente[j],
                        "global",
                        p.internal[j],
                        q.internal[j],
                        || u.plane.punkt,
                    );
                    match (&p.geometric, &q.geometric) {
                        (Some(a), Some(b)) => self.buchen(
                            true,
                            id,
                            if j < 3 {
                                "Geometrischer Schnitt F"
                            } else {
                                "Geometrischer Schnitt M"
                            },
                            if j < 3 { "kN" } else { "kNm" },
                            &p.case,
                            p.family,
                            komponente[j],
                            "Lastgrenze",
                            a.internal[j],
                            b.internal[j],
                            || u.plane.punkt,
                        ),
                        (None, None) => {
                            self.offen.entry(id.to_owned()).or_insert_with(|| {
                                "Nur diskretes Gleichgewicht. Geometrische Lastgrenze prüfen."
                                    .into()
                            });
                        }
                        _ => {
                            return Err(format!(
                                "{id} · Lastabgrenzung nur in einem Netz vorhanden."
                            ))
                        }
                    }
                }
            }
        }
        for (u, v) in a.lines.iter().zip(&b.lines) {
            if u.line != v.line
                || u.cases.len() != v.cases.len()
                || u.spans_m.len() != v.spans_m.len()
                || u.spans_m
                    .iter()
                    .flatten()
                    .zip(v.spans_m.iter().flatten())
                    .any(|(x, y)| (x - y).abs() > 1e-7)
                || (u.strip_area_m2 - v.strip_area_m2).abs() > 1e-7 * (1. + u.strip_area_m2)
            {
                return Err(format!(
                    "{} · Querschnitt oder Streifen im Vergleichsnetz abweichend.",
                    u.line.name
                ));
            }
            let id = u.line.name.as_str();
            for (p, q) in u.cases.iter().zip(&v.cases) {
                if p.case != q.case {
                    return Err("Lastfall im Schalenstreifen abweichend.".into());
                }
                if let (Some(a), Some(b)) = (&p.shear_check, &q.shear_check) {
                    if a.windows.len() != b.windows.len() {
                        return Err(format!("{id} · Messstationen im Kontrollnetz abweichend."));
                    }
                    for (x, y) in a.windows.iter().zip(&b.windows) {
                        if x.from_m != y.from_m
                            || x.to_m != y.to_m
                            || (x.solid_m - y.solid_m).abs() > 1e-7 * (1. + x.solid_m)
                        {
                            return Err(format!(
                                "{id} · Materialabschnitt im Kontrollnetz abweichend."
                            ));
                        }
                        if x.solid_m > 1e-8 && y.solid_m > 1e-8 {
                            if let Some(qm) = &y.mesh {
                                for e in &qm.measures {
                                    let (rms, spitze) = match e.unit {
                                        "mm" => (
                                            "Weg · RMS im Messabschnitt",
                                            "Weg · örtlicher Vergleich im Messabschnitt",
                                        ),
                                        "kNm/m" => (
                                            "Moment · RMS im Messabschnitt",
                                            "Moment · örtlicher Vergleich im Messabschnitt",
                                        ),
                                        _ => (
                                            "Kraft · RMS im Messabschnitt",
                                            "Kraft · örtlicher Vergleich im Messabschnitt",
                                        ),
                                    };
                                    self.zaehlen(
                                        true,
                                        p.family,
                                        rms,
                                        e.unit,
                                        id,
                                        &p.case,
                                        e.component,
                                        e.difference_rms,
                                        e.rms_limit,
                                    );
                                    self.zaehlen(
                                        true,
                                        p.family,
                                        spitze,
                                        e.unit,
                                        id,
                                        &p.case,
                                        e.component,
                                        e.governing.difference,
                                        e.governing.limit,
                                    );
                                    if e.exceeded == Some(true) {
                                        self.offen.entry(id.to_owned()).or_insert_with(||format!("{} · {} zwischen {:.3} und {:.3} m über Ziel. Örtlichen Verlauf prüfen.",p.case,e.component,x.from_m,x.to_m));
                                    }
                                }
                                if !qm.open.is_empty() {
                                    self.offen.entry(id.to_owned()).or_insert_with(|| {
                                        format!(
                                            "{} · {:.3}–{:.3} m · {}",
                                            p.case,
                                            x.from_m,
                                            x.to_m,
                                            qm.open.join(" ")
                                        )
                                    });
                                }
                            }
                            for j in 0..6 {
                                self.buchen(
                                    true,
                                    id,
                                    if j < 3 {
                                        "Messabschnitt F"
                                    } else {
                                        "Messabschnitt M"
                                    },
                                    if j < 3 { "kN" } else { "kNm" },
                                    &p.case,
                                    p.family,
                                    komponente[j],
                                    "lokal",
                                    x.raw_local[j],
                                    y.raw_local[j],
                                    || x.centre_m,
                                );
                            }
                            self.buchen(
                                true,
                                id,
                                "Messabschnitt Q*",
                                "kN",
                                &p.case,
                                p.family,
                                "Q*",
                                "Integral",
                                x.recovered_shear_kn,
                                y.recovered_shear_kn,
                                || x.centre_m,
                            );
                            self.buchen(
                                true,
                                id,
                                "Messabschnitt Weg",
                                "mm",
                                &p.case,
                                p.family,
                                "w",
                                "zur Sehne",
                                x.chord_normal_mean_mm.unwrap(),
                                y.chord_normal_mean_mm.unwrap(),
                                || x.centre_m,
                            );
                            for (name, w) in [
                                ("Feldvergleich im Grundnetz", x),
                                ("Feldvergleich im Kontrollnetz", y),
                            ] {
                                self.buchen(
                                    true,
                                    id,
                                    name,
                                    "kN",
                                    &p.case,
                                    p.family,
                                    "Q / Q*",
                                    "Integral",
                                    w.raw_local[2],
                                    w.recovered_shear_kn,
                                    || w.centre_m,
                                );
                            }
                        }
                        if let (Some(u), Some(v)) = (&x.strip, &y.strip) {
                            if (u.area_m2 - v.area_m2).abs() > 1e-7 * (1. + u.area_m2) {
                                return Err(format!(
                                    "{id} · Teilstreifen ist im Kontrollnetz unterschiedlich."
                                ));
                            }
                            for (name, r, t) in [
                                ("Qx", u.mean[0], v.mean[0]),
                                ("Qy", u.mean[1], v.mean[1]),
                                ("Qx*", u.recovered_mean[0], v.recovered_mean[0]),
                                ("Qy*", u.recovered_mean[1], v.recovered_mean[1]),
                                ("Q RMS", u.rms_kn_m, v.rms_kn_m),
                                ("Q* RMS", u.recovered_rms_kn_m, v.recovered_rms_kn_m),
                            ] {
                                self.buchen(
                                    true,
                                    id,
                                    "Teilstreifen",
                                    "kN/m",
                                    &p.case,
                                    p.family,
                                    name,
                                    "Fläche",
                                    r,
                                    t,
                                    || x.centre_m,
                                );
                            }
                        } else if x.strip.is_some() != y.strip.is_some() {
                            return Err(format!("{id} · Teilstreifen fehlt auf einer Netzstufe."));
                        }
                    }
                    if a.weighted_joint.len() != b.weighted_joint.len() {
                        self.offen.insert(
                            id.into(),
                            "Anschlussreihe nur in einem der Netze vorhanden.".into(),
                        );
                    } else {
                        for (x, y) in a.weighted_joint.iter().zip(&b.weighted_joint) {
                            if x.x_m != y.x_m {
                                return Err(format!(
                                    "{id} · Stationslage in den Netzen verschieden."
                                ));
                            }
                            for j in 0..6 {
                                for (name, r, t) in [
                                    ("Feld +", x.positive[j], y.positive[j]),
                                    ("Feld −", x.negative[j], y.negative[j]),
                                    ("Lager", x.supports[j], y.supports[j]),
                                    ("Äußere Last", x.external[j], y.external[j]),
                                ] {
                                    self.buchen(
                                        true,
                                        id,
                                        if j < 3 {
                                            "Stationskraft"
                                        } else {
                                            "Stationsmoment"
                                        },
                                        if j < 3 { "kN" } else { "kNm" },
                                        &p.case,
                                        p.family,
                                        komponente[j],
                                        name,
                                        r,
                                        t,
                                        || x.xyz_m,
                                    );
                                }
                                // Die Summe aller Nachbarn kann kleine Differenzen
                                // vortäuschen. Jedes beteiligte Bauteil einzeln
                                // am selben Stationspunkt und im selben Fall prüfen.
                                for (teil, u, v) in [
                                    ("Nachbar", &x.adjacent, &y.adjacent),
                                    ("Versatzarm", &x.arms, &y.arms),
                                ] {
                                    for k in
                                        u.keys().chain(v.keys().filter(|k| !u.contains_key(*k)))
                                    {
                                        self.buchen(
                                            true,
                                            &format!("{id} · {teil} {k}"),
                                            if j < 3 {
                                                "Umlenkung · Kraft"
                                            } else {
                                                "Umlenkung · Moment"
                                            },
                                            if j < 3 { "kN" } else { "kNm" },
                                            &p.case,
                                            p.family,
                                            komponente[j],
                                            teil,
                                            u.get(k).map_or(0., |z| z[j]),
                                            v.get(k).map_or(0., |z| z[j]),
                                            || x.xyz_m,
                                        );
                                    }
                                }
                            }
                            if let (Some(u), Some(v)) =
                                (x.corrected_side_shear_kn, y.corrected_side_shear_kn)
                            {
                                for (name, r, t) in [
                                    ("Anschlusskraft", u, v),
                                    (
                                        "Anschluss · Q* an Knoten",
                                        x.transfer.nodal_trace_kn,
                                        y.transfer.nodal_trace_kn,
                                    ),
                                    (
                                        "Anschluss · weitere Kanten",
                                        x.transfer.branch_kn,
                                        y.transfer.branch_kn,
                                    ),
                                    (
                                        "Anschluss · Projektion",
                                        x.transfer.projected_kn,
                                        y.transfer.projected_kn,
                                    ),
                                    (
                                        "Anschluss · Stationsgewichtung",
                                        x.transfer.interpolation_kn,
                                        y.transfer.interpolation_kn,
                                    ),
                                    (
                                        "Anschluss gegen Q* im Grundnetz",
                                        u,
                                        x.recovered_weighted_kn,
                                    ),
                                    (
                                        "Anschluss gegen Q* im Kontrollnetz",
                                        v,
                                        y.recovered_weighted_kn,
                                    ),
                                ] {
                                    self.buchen(
                                        true,
                                        id,
                                        name,
                                        "kN",
                                        &p.case,
                                        p.family,
                                        "Q",
                                        "Station",
                                        r,
                                        t,
                                        || x.xyz_m,
                                    );
                                }
                            }
                        }
                    }
                } else if p.shear_check.is_some() != q.shear_check.is_some() {
                    self.offen.insert(
                        id.into(),
                        "Schubkontrolle nur auf einer Netzstufe möglich.".into(),
                    );
                }
                match (
                    p.joint_balance.as_ref().and_then(|a| a.geometric.as_ref()),
                    q.joint_balance.as_ref().and_then(|a| a.geometric.as_ref()),
                ) {
                    (Some(a), Some(b)) => {
                        for j in 0..6 {
                            for (seite, x, y) in [
                                ("positive Feldseite", a.positive[j], b.positive[j]),
                                ("negative Feldseite", a.negative[j], b.negative[j]),
                                (
                                    "Sprung",
                                    a.negative_minus_positive[j],
                                    b.negative_minus_positive[j],
                                ),
                            ] {
                                self.buchen(
                                    true,
                                    id,
                                    if j < 3 {
                                        "Knotenreihe F"
                                    } else {
                                        "Knotenreihe M"
                                    },
                                    if j < 3 { "kN" } else { "kNm" },
                                    &p.case,
                                    p.family,
                                    ["Fn", "Ft", "Fz", "Mn", "Mt", "Mz"][j],
                                    seite,
                                    x,
                                    y,
                                    || u.origin_m,
                                );
                            }
                        }
                    }
                    (None, None) if !u.line.netzkante && !u.line.anschluss => {}
                    _ => {
                        self.offen.entry(id.to_owned()).or_insert_with(||"Knotenreihe mit beiden Feldseiten nicht in beiden Netzen ausgewertet.".into());
                    }
                }
                for j in 0..6 {
                    let unit = if j < 3 { "kN" } else { "kNm" };
                    match (&p.section_force, &q.section_force) {
                        (Some(r), Some(t))
                            if r.load_correction.is_some() == t.load_correction.is_some() =>
                        {
                            self.buchen(
                                true,
                                id,
                                if j < 3 {
                                    "Knotenschnitt F"
                                } else {
                                    "Knotenschnitt M"
                                },
                                unit,
                                &p.case,
                                p.family,
                                komponente[j],
                                "global",
                                r.global[j],
                                t.global[j],
                                || u.origin_m,
                            );
                            if r.load_correction.is_none() {
                                self.offen.entry(id.to_owned()).or_insert_with(|| {
                                    "Nur Knotenabgrenzung der Lasten im Schalenstreifen.".into()
                                });
                            }
                        }
                        (None, None) => {}
                        _ => {
                            self.offen.entry(id.to_owned()).or_insert_with(|| {
                                "Knotenbilanz der ganzen Schale nur auf einem Netz verfügbar."
                                    .into()
                            });
                        }
                    }
                    self.buchen(
                        true,
                        id,
                        if j < 3 {
                            "Linienintegral F"
                        } else {
                            "Linienintegral M"
                        },
                        unit,
                        &p.case,
                        p.family,
                        komponente[j],
                        "global",
                        p.global[j],
                        q.global[j],
                        || u.origin_m,
                    );
                    if let (Some(k), Some(l)) = (p.edge_internal, q.edge_internal) {
                        self.buchen(
                            true,
                            id,
                            if j < 3 {
                                "Randknoten F"
                            } else {
                                "Randknoten M"
                            },
                            unit,
                            &p.case,
                            p.family,
                            komponente[j],
                            "global",
                            k[j],
                            l[j],
                            || u.origin_m,
                        );
                    }
                }
                if let (Some(k), Some(l)) = (p.strips_mean, q.strips_mean) {
                    for j in 0..8 {
                        let (name, unit) = if (3..6).contains(&j) {
                            ("Band M", "kNm/m")
                        } else if j >= 6 {
                            ("Band Q", "kN/m")
                        } else {
                            ("Band N", "kN/m")
                        };
                        self.buchen(
                            true,
                            id,
                            name,
                            unit,
                            &p.case,
                            p.family,
                            bauwerkslauf::SCHALEN[j],
                            "lokal",
                            k[j],
                            l[j],
                            || u.origin_m,
                        );
                    }
                }
                for ((a, b), span) in p.spans.iter().zip(&q.spans).zip(&u.spans_m) {
                    for j in 0..6 {
                        self.buchen(
                            true,
                            id,
                            if j < 3 { "Abschnitt F" } else { "Abschnitt M" },
                            if j < 3 { "kN" } else { "kNm" },
                            &p.case,
                            p.family,
                            komponente[j],
                            "global",
                            a.global[j],
                            b.global[j],
                            || {
                                std::array::from_fn(|r| {
                                    u.line.a[r] - u.axes[1][r] * (span[0] + span[1]) / 2.
                                })
                            },
                        );
                    }
                }
                // Schnittgrößen sind einseitig. An einem Elementrand
                // gehören x- und x+ zu unterschiedlichen Schnitten.
                let (mut i, mut j) = (0, 0);
                let mut laenge = 0.;
                let quad = !p.midpoints.is_empty() || !q.midpoints.is_empty();
                if quad
                    && (2 * p.midpoints.len() != p.samples.len()
                        || 2 * q.midpoints.len() != q.samples.len())
                {
                    return Err("Für den quadratischen Schnitt fehlen Zwischenwerte.".into());
                }
                let rho = self
                    .limits
                    .as_ref()
                    .map_or(0., |v| v.relativ_prozent / 100.);
                while i + 1 < p.samples.len() && j + 1 < q.samples.len() {
                    let a = &p.samples[i..i + 2];
                    let b = &q.samples[j..j + 2];
                    let l = a[0].x_m.max(b[0].x_m);
                    let h = a[1].x_m.min(b[1].x_m);
                    if h > l + 1e-10 {
                        laenge += h - l;
                        let interp = |x: f64, neu: bool, k: usize| {
                            let v = if neu { b } else { a };
                            let t = (x - v[0].x_m) / (v[1].x_m - v[0].x_m);
                            let z = |e: usize| match k {
                                0..=5 => v[e].local_per_m[k],
                                6..=8 => v[e].chord_mm[k - 6],
                                9..=11 => v[e].transverse_per_m[k - 9],
                                _ => v[e].u_mm[k - 12],
                            };
                            let mut a = z(0) * (1. - t) + z(1) * t;
                            if quad && matches!(k, 3..=5 | 10) {
                                let m = if neu {
                                    &q.midpoints[j / 2]
                                } else {
                                    &p.midpoints[i / 2]
                                };
                                let c = if k == 10 {
                                    m.transverse_per_m[1]
                                } else {
                                    m.local_per_m[k]
                                };
                                a += 4. * t * (1. - t) * (c - 0.5 * (z(0) + z(1)));
                            }
                            a
                        };
                        for k in 0..15 {
                            let (art, unit) = match k {
                                0 | 1 | 9 => ("Linie N", "kN/m"),
                                2 | 11 => ("Linie Q", "kN/m"),
                                3..=5 | 10 => ("Linie M", "kNm/m"),
                                6..=8 => ("Sehnenabweichung", "mm"),
                                _ => ("Linie u", "mm"),
                            };
                            let name = [
                                "Nnn", "Nnt", "Qn", "−Mnt", "Mnn", "Mz", "ux", "uy", "uz", "Ntt",
                                "Mtt", "Qt", "ux", "uy", "uz",
                            ][k];
                            let mut messen = |x: f64, seite| {
                                self.buchen(
                                    true,
                                    id,
                                    art,
                                    unit,
                                    &p.case,
                                    p.family,
                                    name,
                                    seite,
                                    interp(x, false, k),
                                    interp(x, true, k),
                                    || std::array::from_fn(|r| u.line.a[r] - u.axes[1][r] * x),
                                );
                            };
                            messen(l, "x+");
                            messen(h, "x−");
                            if quad && matches!(k, 3..=5 | 10) {
                                let werte = |neu| [l, 0.5 * (l + h), h].map(|x| interp(x, neu, k));
                                for t in innenstellen(werte(false), werte(true), rho) {
                                    messen(l + t * (h - l), "innen");
                                }
                                continue;
                            }
                            // Bei Relativtoleranz kann der größte Überstand
                            // auch bei a = −b innerhalb des Abschnitts liegen.
                            let r = interp(l, false, k) + interp(l, true, k);
                            let t = interp(h, false, k) + interp(h, true, k);
                            if r * t < 0. {
                                messen(l + (h - l) * r / (r - t), "innen")
                            }
                        }
                    }
                    if a[1].x_m <= b[1].x_m {
                        i += 2;
                    }
                    if a[1].x_m >= b[1].x_m {
                        j += 2;
                    }
                }
                if (laenge - u.solid_m).abs() > 1e-7 * (1. + u.solid_m) {
                    return Err("Kontrollnetz deckt nicht alle Schnittstrecken ab.".into());
                }
            }
        }
        Ok(())
    }
}
