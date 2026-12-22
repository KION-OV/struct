//! Rechteckträger. Lokale Achsen und alle Maße außer dem Eingabetext in mm.
use crate::plan::Plan;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
type Ergebnis<T> = Result<T, String>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Auftrag {
    pub schema_version: String,
    pub source: String,
    pub app_id: String,
    pub project_id: String,
    pub model_id: String,
    pub revision_id: String,
    pub snapshot_hash: String,
    pub scope: String,
    pub focus: Vec<String>,
    pub tool: String,
    pub operation_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Traeger {
    pub model_id: String,
    pub snapshot_hash: String,
    pub revision_digest: Option<String>,
    pub can_draft: bool,
    pub member_id: String,
    pub object_version: String,
    pub release: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ffb_versatz_mm: Option<[i32; 2]>,
    pub axis_mm: [[i32; 3]; 2],
    pub section_mm: [i32; 2],
    #[serde(default)]
    pub sections_mm: Vec<[i32; 3]>,
    pub cover_mm: [i32; 6],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclusions_mm: Vec<(String, i32, i32)>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Zone {
    pub name: String,
    pub support: bool,
    pub distribution: Vorgabe,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Vorgabe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub haken: Option<crate::bogen::Haken>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lagerform: Option<Box<Vorgabe>>,
    #[serde(default)]
    pub zones: Vec<Zone>,
    #[serde(default)]
    pub anchorage: Option<[i32; 2]>,
    pub start: i32,
    pub end: i32,
    pub spacing: String,
    pub maximum: bool,
    pub diameter: i32,
    pub radius: Option<i32>,
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zugabe: Option<i32>,
    pub steel: String,
    pub shift: i32,
    pub locks: Vec<i32>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bemessung {
    pub member_id: String,
    pub model_id: String,
    pub revision_id: String,
    pub snapshot_hash: String,
    pub design_revision: String,
    pub result_type: String,
    pub status: String,
    pub axis_m: [[f64; 3]; 2],
    pub section_m: [f64; 2],
    #[serde(default)]
    pub sections_m: Vec<[f64; 3]>,
    pub release: Option<String>,
    pub mark: String,
    pub longitudinal_mm: Vec<(String, i32, i32, i32)>,
    pub supports_mm: Vec<i32>,
    pub initial: Vorgabe,
    pub proposal: Vorgabe,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Quelle {
    pub fixture_only: bool,
    pub request: Auftrag,
    pub plan: Traeger,
    pub structure: Bemessung,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Feld {
    #[serde(default)]
    pub wahl: crate::schnittkraft::Wahl,
    #[serde(default)]
    pub aussparungen: String,
    #[serde(default)]
    pub einbau: crate::kollision::Einbau,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lauf: Option<crate::rechenlauf::Lauf>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kontext: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laengs: Option<crate::laengs::Detail>,
    pub quelle: Quelle,
    pub entwurf: Vorgabe,
    pub eingabe: Vorgabe,
    pub vorher: Option<Vorgabe>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Fach {
    pub feld: Option<Feld>,
    #[serde(default)]
    pub weitere: Vec<Feld>,
    #[serde(default)]
    pub formular: Option<crate::projekt::Formular>,
}

impl Fach {
    pub fn beispiel() -> Self {
        let q = serde_json::from_str(include_str!("../beispiele/Feld.json")).expect("Testträger");
        Self::neu(q)
    }
    pub fn neu(q: Quelle) -> Self {
        Self {
            feld: Some(Feld {
                wahl: Default::default(),
                aussparungen: String::new(),
                einbau: Default::default(),
                lauf: None,
                kontext: String::new(),
                laengs: None,
                entwurf: q.structure.initial.clone(),
                eingabe: q.structure.proposal.clone(),
                quelle: q,
                vorher: None,
            }),
            ..Default::default()
        }
    }
    pub fn pruefen(&self, p: &Plan) -> Ergebnis<()> {
        let mut ids = BTreeSet::new();
        if self.weitere.len() > 255 || (!self.weitere.is_empty() && self.feld.is_none()) {
            return Err("Ungültige Trägerauswahl oder mehr als 256 Träger.".into());
        }
        for f in self.alle() {
            if !ids.insert(&f.quelle.plan.member_id) {
                return Err("Doppelte Trägerkennung.".into());
            }
            f.quelle.pruefen(p)?;
            if let Some(l) = &f.lauf {
                l.abgleich(p, &f.quelle)?;
            }
            if p.bezug.beispiel
                && Some(&f.quelle) != Self::beispiel().feld.as_ref().map(|x| &x.quelle)
            {
                return Err("Testquelle weicht von P27 ab.".into());
            }
            f.layout(&f.entwurf)?;
            if let Some(v) = &f.vorher {
                f.layout(v)?;
            }
            f.layout(&f.quelle.structure.initial)?;
        }
        Ok(())
    }
}
impl Quelle {
    pub fn schnitt(&self, x: i32) -> [i32; 2] {
        let [w, h] = self.plan.section_mm;
        let mut last = [0, w, h];
        for &[a, b, c] in &self.plan.sections_mm {
            if x <= a {
                let t = (x - last[0]) as f64 / (a - last[0]) as f64;
                let wert = |u: i32, v: i32| (u as f64 + t * (v - u) as f64).round() as i32;
                return [wert(last[1], b), wert(last[2], c)];
            }
            last = [a, b, c]
        }
        [last[1], last[2]]
    }
    pub fn laenge(&self) -> i32 {
        let [a, b] = self.plan.axis_mm;
        (b[0] as f64 - a[0] as f64)
            .hypot(b[1] as f64 - a[1] as f64)
            .hypot(b[2] as f64 - a[2] as f64)
            .round() as i32
    }
    pub fn pruefen(&self, p: &Plan) -> Ergebnis<()> {
        let (r, t, s) = (&self.request, &self.plan, &self.structure);
        let hash = t.snapshot_hash.clone();
        let lokal = self.manuell();
        if lokal {
            if p.bezug.beispiel
                || self.fixture_only
                || s.release.is_some()
                || s.result_type != "manual"
                || s.status != "draft"
                || !t.release.is_empty()
                || t.can_draft
                || r.project_id != p.bezug.projekt_id
                || r.model_id != p.bezug.projekt_id
                || r.revision_id != p.revision_id
                || t.revision_digest.as_ref() != Some(&p.bezug.digest)
                || r.focus != [t.member_id.clone()]
                || t.member_id.trim().is_empty()
                || t.member_id.len() > 128
                || t.model_id != r.model_id
                || !hash.is_empty()
                || !r.snapshot_hash.is_empty()
            {
                return Err("Lokaler Träger hat keine passende Projektbindung.".into());
            }
        } else if p.eigen()
            || r.focus.len() > 4096
            || self.fixture_only != p.bezug.beispiel
            || r.schema_version != "kionov.plan-handoff/1"
            || r.source != "KIONOV.plan"
            || r.app_id != "rebar"
            || r.scope != "selectionWithContext"
            || r.tool != "layoutLinks"
            || r.project_id != p.bezug.projekt_id
            || r.revision_id != p.revision_id
            || r.model_id != t.model_id
            || !t.can_draft
            || (if self.fixture_only {
                hash != p.bezug.digest
            } else {
                t.revision_digest.as_ref() != Some(&p.bezug.digest)
            })
            || r.snapshot_hash != hash
            || !hash.starts_with("sha256:")
            || hash.len() != 71
            || !hash[7..]
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
            || r.focus.iter().collect::<BTreeSet<_>>().len() != r.focus.len()
            || !r.focus.contains(&t.member_id)
            || r.focus
                .iter()
                .any(|id| id.trim().is_empty() || (!self.fixture_only && !p.kontext(id)))
        {
            return Err("Auftrag, Auswahl oder PLAN-Stand stimmen nicht überein.".into());
        }
        if [
            &r.project_id,
            &r.revision_id,
            &r.model_id,
            &r.operation_id,
            &t.object_version,
            &t.member_id,
            &s.mark,
            &s.design_revision,
        ]
        .iter()
        .any(|x| x.trim().is_empty() || x.len() > 200)
            || (!lokal && t.release.trim().is_empty())
            || s.model_id != r.model_id
            || s.member_id != t.member_id
            || s.revision_id != r.revision_id
            || s.snapshot_hash != hash
        {
            return Err(
                "PLAN- oder STRUCT-Freigabereferenz fehlt oder gehört zu einem anderen Stand."
                    .into(),
            );
        }

        let [a, b] = t.axis_mm;
        if let Some([x, y]) = t.ffb_versatz_mm {
            let z = p
                .niveau(&t.member_id)
                .and_then(|(_, e)| e.ffb_mm)
                .ok_or("PLAN-Kote für den Versatz fehlt.")?;
            if !lokal || z.checked_add(x) != Some(a[2]) || z.checked_add(y) != Some(b[2]) {
                return Err("Lokaler Versatz stimmt nicht mit PLAN und Achshöhen überein.".into());
            }
        }
        let mm = |m: f64| m * 1000.;
        let achse = s.axis_m.map(|punkt| punkt.map(mm));
        let schnitt = s.section_m.map(mm);
        if achse
            .iter()
            .flatten()
            .chain(&schnitt)
            .zip(t.axis_mm.iter().flatten().chain(&t.section_mm))
            .any(|(m, n)| !m.is_finite() || (*m - *n as f64).abs() > 1e-6)
        {
            return Err(
                "STRUCT-Achse oder Querschnitt weicht nach Umrechnung von m in mm von PLAN ab."
                    .into(),
            );
        }
        let mut last = 0;
        if t.sections_mm.len() > 128 || s.sections_m.len() != t.sections_mm.len() {
            return Err("PLAN- und STRUCT-Querschnittsstationen abgleichen.".into());
        }
        for (station, metres) in t.sections_mm.iter().zip(&s.sections_m) {
            let [x, w, h] = *station;
            if x <= last
                || x > self.laenge()
                || !(1..=10000).contains(&w)
                || !(1..=10000).contains(&h)
                || station
                    .iter()
                    .zip(metres)
                    .any(|(n, m)| (*n as f64 - m * 1000.).abs() > 1e-6)
            {
                return Err("Querschnittsstationen oder STRUCT-Bezug ungültig.".into());
            }
            last = x;
        }
        let [w, h] = t.section_mm;
        if !p.eigen() {
            let obj = &p.teile[p.index(&t.member_id).ok_or("Träger fehlt im Modell.")?];
            if !matches!(obj.art.as_str(), "Träger" | "Linie")
                || [
                    (a[0], obj.a.x),
                    (a[1], obj.a.y),
                    (b[0], obj.b.x),
                    (b[1], obj.b.y),
                ]
                .iter()
                .any(|(x, m)| (*x as f64 - m * 1000.).abs() > 0.50001)
                || (obj.laenge() * 1000.
                    - (b[0] as f64 - a[0] as f64).hypot(b[1] as f64 - a[1] as f64))
                .abs()
                    > 0.50001
                || (obj.art == "Träger"
                    && ((obj.dicke * 1000. - w as f64).abs() > 0.5
                        || (obj.hoehe * 1000. - h as f64).abs() > 0.5))
            {
                return Err("Achse oder Querschnitt weicht von PLAN ab.".into());
            }
        }
        if a.iter().chain(&b).any(|x| x.unsigned_abs() > 100_000_000)
            || a[..2] == b[..2]
            || !(1..=100_000).contains(&self.laenge())
            || ![w, h].iter().all(|x| (1..=10000).contains(x))
            || t.cover_mm.iter().any(|x| !(0..=10000).contains(x))
        {
            return Err("Lokale Trägerachse, Rechteckquerschnitt oder Deckung prüfen.".into());
        }
        if t.exclusions_mm.len() > 256
            || t.exclusions_mm.iter().any(|(id, a, b)| {
                id.trim().is_empty() || id.len() > 100 || *a < 0 || a >= b || *b > self.laenge()
            })
        {
            return Err("Sperrbereich außerhalb der Bauteilachse oder ohne Kennung.".into());
        }
        let mut ids = BTreeSet::new();
        if s.longitudinal_mm.is_empty()
            || s.longitudinal_mm.len() > 64
            || s.longitudinal_mm.iter().any(|(id, x, y, d)| {
                id.trim().is_empty()
                    || id.len() > 80
                    || !ids.insert(id)
                    || !(1..=100).contains(d)
                    || !(0..=w).contains(x)
                    || !(0..=h).contains(y)
                    || 2 * (*x).min(w - x) < *d
                    || 2 * (*y).min(h - y) < *d
            })
            || s.supports_mm.len() > 256
            || s.supports_mm.iter().collect::<BTreeSet<_>>().len() != s.supports_mm.len()
        {
            return Err(
                "Längsstäbe oder Auflagerpositionen fehlen, sind doppelt oder ungültig.".into(),
            );
        }
        Ok(())
    }
}
impl Vorgabe {
    pub(crate) fn schritt(&self) -> Ergebnis<i32> {
        let text = self.spacing.trim();
        let (n, faktor) = if let Some(n) = text.strip_suffix("mm") {
            (n, 1)
        } else if let Some(n) = text.strip_suffix("cm") {
            (n, 10)
        } else {
            return Err("Abstand mit Einheit eingeben, etwa 150 mm oder 15 cm.".into());
        };
        n.trim()
            .parse::<i32>()
            .ok()
            .and_then(|v| v.checked_mul(faktor))
            .filter(|n| (1..=100000).contains(n))
            .ok_or_else(|| "Positiven ganzzahligen Abstand mit Einheit angeben.".into())
    }
    pub fn form(&self) -> String {
        let bytes = serde_json::to_vec(&(
            self.diameter,
            self.radius,
            &self.hook,
            &self.steel,
            &self.haken,
            if self.haken.is_none() {
                self.zugabe
            } else {
                None
            },
            self.anchorage,
        ))
        .unwrap();
        format!("{:x}", Sha256::digest(bytes))
    }
}
#[derive(Debug)]
pub struct Layout {
    pub achsen: Vec<i32>,
    pub rechteck: [f32; 4],
    pub stellen: std::collections::BTreeMap<i32, (usize, [f32; 4])>,
    pub konflikte: Vec<String>,
}
impl Feld {
    fn teilen(&self, v: &Vorgabe) -> Ergebnis<Vec<i32>> {
        let q = &self.quelle;

        let [_, _, _, _, a, b] = q.plan.cover_mm;
        let d = v.diameter;
        if !(1..=100).contains(&d)
            || !(-10000..=10000).contains(&v.shift)
            || v.steel.trim().is_empty()
            || v.steel.len() > 80
            || v.zugabe.is_some_and(|x| !(0..=100000).contains(&x))
            || v.hook.as_ref().is_some_and(|s| s.len() > 120)
        {
            return Err("Durchmesser, Verschiebung, Stahl oder Hakenangabe prüfen.".into());
        }
        let grenze = q.laenge() - b - (d + 1) / 2;
        if v.end > grenze {
            return Err(format!("Endachse {} mm liegt außerhalb des zulässigen Bereichs bis {grenze} mm am Trägerende {} mm.",v.end,q.laenge()));
        }
        if v.start < a + (d + 1) / 2 || v.start >= v.end {
            return Err("Startachse oder Reihenfolge der Endachsen prüfen.".into());
        }
        let schritt = v.schritt()?;
        let mut fix = BTreeSet::from([v.start, v.end]);
        for &x in &v.locks {
            if x <= v.start || x >= v.end || !fix.insert(x) {
                return Err(format!(
                    "Fixierung bei {x} mm liegt außerhalb des Feldinneren oder ist doppelt."
                ));
            }
        }
        let mut achsen = vec![v.start];
        for &ende in fix.iter().skip(1) {
            let start = *achsen.last().unwrap();
            let span = ende - start;
            let rest = span % schritt;
            if !v.maximum && rest != 0 {
                return Err(format!("{rest} mm Rest bis zur Endachse {ende} mm. Endmaß korrigieren oder ausdrücklich einen Höchstabstand wählen."));
            }
            let n = (span + schritt - 1) / schritt;
            if achsen.len() + n as usize > 2000 {
                return Err("Mehr als 2.000 Bügel im Feld.".into());
            }
            achsen.extend((1..=n).map(|i| start + (i as i64 * span as i64 / n as i64) as i32));
        }
        if achsen.windows(2).any(|p| p[1] - p[0] < d) {
            return Err("Bügel im Feld überschneiden sich.".into());
        }
        Ok(achsen)
    }
    fn schnitt(&self, v: &Vorgabe, station: i32) -> Ergebnis<Layout> {
        let q = &self.quelle;
        let [w, h] = q.schnitt(station);
        let [l, r, o, u, _, _] = q.plan.cover_mm;
        let d = v.diameter;
        let achsen = vec![station];
        let half = d as f32 / 2.;
        let [x0, y0, x1, y1] = [
            (l + v.shift) as f32 + half,
            o as f32 + half,
            (w - r + v.shift) as f32 - half,
            (h - u) as f32 - half,
        ];
        let radius = v.radius.unwrap_or(0) as f32;
        if x1 <= x0
            || y1 <= y0
            || v.radius
                .is_some_and(|n| n as f32 <= half || 2. * radius > (x1 - x0).min(y1 - y0))
        {
            return Err("Biegeachsenradius oder Querschnitt passt nicht zur Deckung.".into());
        }
        let mut konflikte = vec![];
        for (kennung, von, bis) in &q.plan.exclusions_mm {
            for (achsen, durchmesser, zone) in [(&achsen, d, "Bügel")] {
                let mut hit = achsen
                    .iter()
                    .filter(|&&x| 2 * x + durchmesser > 2 * von && 2 * x - durchmesser < 2 * bis);
                if let Some(x) = hit.next() {
                    konflikte.push(format!(
                        "{} ↔ {kennung} · {zone} bei {x} mm · {} Treffer",
                        q.structure.mark,
                        1 + hit.count()
                    ))
                }
            }
        }
        if x0 < half || x1 + half > w as f32 {
            konflikte.push(format!(
                "{} · Bauteilgrenze überschritten",
                q.structure.mark
            ))
        }
        if v.shift != 0 {
            konflikte.push(format!(
                "{} · seitliche Deckung unterschritten",
                q.structure.mark
            ))
        }
        for (i, (id, x, y, diam)) in q.structure.longitudinal_mm.iter().enumerate() {
            if !self.vorhanden(id, station) {
                continue;
            }
            if [x - l, w - r - x, y - o, h - u - y]
                .into_iter()
                .any(|n| 2 * n < *diam)
            {
                konflikte.push(format!("{id} · Deckung unterschritten"))
            }
            for (other, a, b, d2) in &q.structure.longitudinal_mm[..i] {
                if !self.vorhanden(other, station) {
                    continue;
                }
                if 4 * ((x - a).pow(2) + (y - b).pow(2)) < (diam + d2).pow(2) {
                    konflikte.push(format!("{id} ↔ {other} · Längsstäbe überschneiden sich"))
                }
            }
        }
        let kurve = v
            .haken
            .as_ref()
            .map(|_| v.kurve([x0, y0, x1, y1]))
            .transpose()?;
        // Abstand zur Mittellinie des abgerundeten Rechtecks im Schnitt.
        for (id, x, y, diam) in &q.structure.longitudinal_mm {
            let dx = (x0 - *x as f32).max(*x as f32 - x1) + radius;
            let dy = (y0 - *y as f32).max(*y as f32 - y1) + radius;
            let dist = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius;
            let (von, bis) = self.grenzen(id);
            if von >= bis {
                continue;
            }
            let axial = (von - station).max(station - bis).max(0) as f64;
            if axial >= half as f64 {
                continue;
            }
            let abstand = kurve
                .as_ref()
                .map_or(dist.abs() as f64, |k| k.abstand([*x as f64, *y as f64]));
            if axial.hypot((abstand - *diam as f64 / 2.).max(0.)) < half as f64 - 1e-8 {
                konflikte.push(format!(
                    "{} ↔ {id} · Kollision bei {} mm",
                    q.structure.mark, station
                ))
            }
        }
        Ok(Layout {
            achsen,
            stellen: Default::default(),
            rechteck: [x0, y0, x1, y1],
            konflikte,
        })
    }
    pub fn layout(&self, v: &Vorgabe) -> Ergebnis<Layout> {
        let q = &self.quelle;
        let mut z = Layout {
            achsen: vec![],
            konflikte: vec![],
            rechteck: [0.; 4],
            stellen: Default::default(),
        };
        if v.zones.len() > 64 {
            return Err("Maximal 64 zusätzliche Bereiche.".into());
        }
        let mut ranges = vec![];
        let mut namen = BTreeSet::from(["Feld", "Auflager"]);
        for i in 0..=v.zones.len() {
            let (name, _, form) = self.bereich(v, i);
            if i > 0
                && (!form.zones.is_empty()
                    || name.trim().is_empty()
                    || name.len() > 80
                    || !namen.insert(name))
            {
                return Err("Eindeutigen Bereichsnamen ohne Unterbereiche wählen.".into());
            }
            if form
                .anchorage
                .is_some_and(|a| a.iter().any(|n| !(0..=100000).contains(n)))
            {
                return Err("Verankerungslängen prüfen.".into());
            }
            let xs = self.teilen(form).map_err(|e| format!("{name} · {e}"))?;
            if ranges.iter().any(|&(a, b)| form.start < b && form.end > a) {
                return Err(format!("{name} überlappt einen anderen Bereich."));
            }
            ranges.push((form.start, form.end));
            for x in xs {
                if let Some(&(j, _)) = z.stellen.get(&x) {
                    if self.bereich(v, j).2.form() != form.form()
                        || self.bereich(v, j).2.shift != form.shift
                    {
                        return Err(format!("Unterschiedliche Randbügel bei {x} mm."));
                    }
                    if !self.bereich(v, i).1 {
                        continue;
                    }
                }
                z.stellen.insert(x, (i, [0.; 4]));
            }
            if z.stellen.len() > 5000 {
                return Err("Mehr als 5000 Positionen.".into());
            }
        }
        let lagerform = self.bereich(v, usize::MAX).2;
        if let Some(lager) = &v.lagerform {
            let mut original = q.structure.initial.clone();
            original.zones.clear();
            original.lagerform = None;
            original.haken = lager.haken.clone();
            if lager.hook.as_deref() == Some("Doppelhaken") && lager.haken.is_some() {
                original.hook = lager.hook.clone();
            }
            original.radius = lager.radius;
            if original != **lager {
                return Err("Nur die Hakenführung und der Radius der festen Auflager dürfen ergänzt werden.".into());
            }
        }
        let d = lagerform.diameter;
        if !(1..=100).contains(&d) || q.structure.initial.shift.unsigned_abs() > 10000 {
            return Err("Auflagerdurchmesser oder Versatz prüfen.".into());
        }
        for &x in &q.structure.supports_mm {
            if x < q.plan.cover_mm[4] + (d + 1) / 2
                || x > q.laenge() - q.plan.cover_mm[5] - (d + 1) / 2
                || ranges.iter().any(|&(a, b)| x >= a && x <= b)
            {
                return Err(format!(
                    "Auflagerachse {x} mm liegt im Verlegebereich oder außerhalb der Deckung."
                ));
            }
            z.stellen.insert(x, (usize::MAX, [0.; 4]));
        }
        let mut ende = 0;
        for station in q
            .plan
            .sections_mm
            .iter()
            .map(|n| n[0])
            .chain([0, q.laenge()])
        {
            let [w, h] = q.schnitt(station);
            let [l, r, o, u, _, _] = q.plan.cover_mm;
            for (id, x, y, d) in &q.structure.longitudinal_mm {
                if !self.vorhanden(id, station) {
                    continue;
                }
                if [x - l, w - r - x, y - o, h - u - y]
                    .iter()
                    .any(|n| 2 * n < *d)
                {
                    z.konflikte.push(format!(
                        "Station {station} mm · Deckung {id} unterschritten"
                    ));
                    break;
                }
            }
        }
        for (&x, (i, rect)) in &mut z.stellen {
            let (name, lager, form) = self.bereich(v, *i);
            if 2 * x - form.diameter < ende {
                return Err(format!("Bügel überschneiden sich bei {x} mm."));
            }
            ende = 2 * x + form.diameter;
            let einzel = self
                .schnitt(form, x)
                .map_err(|e| format!("{name} bei {x} mm · {e}"))?;
            *rect = einzel.rechteck;
            if !lager {
                z.achsen.push(x)
            }
            for k in einzel.konflikte {
                if z.konflikte.len() < 12 {
                    z.konflikte.push(format!("{name} · {x} mm · {k}"))
                }
            }
        }
        let konflikte = self.bogenkonflikte(v, &z);
        z.konflikte.extend(konflikte);
        if z.achsen.is_empty() {
            return Err("Keine freie Feldachse.".into());
        }
        z.rechteck = z.stellen[&v.start].1;
        Ok(z)
    }
    pub fn bereich<'a>(&'a self, v: &'a Vorgabe, i: usize) -> (&'a str, bool, &'a Vorgabe) {
        match i {
            0 => ("Feld", false, v),
            usize::MAX => (
                "Auflager",
                true,
                v.lagerform
                    .as_deref()
                    .unwrap_or(&self.quelle.structure.initial),
            ),
            _ => {
                let b = &v.zones[i - 1];
                (&b.name, b.support, &b.distribution)
            }
        }
    }
    pub fn empfehlung(&self) -> String {
        let v = &self.eingabe;
        match self.layout(v){
            Err(e)=>e,
            Ok(z) if !z.konflikte.is_empty()=>z.konflikte.join("\n"),
            Ok(z) if !v.zones.is_empty()=>format!("{} · {} Bereiche, {} Feldbügel, {} Auflagerbügel. Gemeinsame Randachsen zählen einmal.",self.quelle.plan.member_id,1+v.zones.len(),z.achsen.len(),z.stellen.len()-z.achsen.len()),
            Ok(z)=>format!("{} · {}–{} mm, {} {}. Mit beiden Randbügeln ergeben {} Abstände {} Bügel. {} Fixierungen und {} Auflagerbügel bleiben erhalten.",self.quelle.plan.member_id,v.start,v.end,if v.maximum{"höchstens"}else{"exakt"},v.spacing,z.achsen.len()-1,z.achsen.len(),v.locks.len(),self.quelle.structure.supports_mm.len())
        }
    }
    pub fn anwenden(&mut self) -> Ergebnis<()> {
        let z = self.layout(&self.eingabe)?;
        if !z.konflikte.is_empty() {
            return Err(z.konflikte.join("\n"));
        }
        if self.entwurf == self.eingabe {
            return Err("Diese Vorgabe ist bereits übernommen.".into());
        }
        self.vorher = Some(std::mem::replace(&mut self.entwurf, self.eingabe.clone()));
        Ok(())
    }
}
pub fn pruefe(p: &Plan) -> String {
    format!("PLAN · Wände {} · Träger {} · Stützen {} · Linien {} · Kreise {}. Für die Bemessung die Bauteile mit dem zugehörigen STRUCT-Bericht abgleichen.",p.anzahl("Wand"),p.anzahl("Träger"),p.anzahl("Stütze"),p.anzahl("Linie"),p.anzahl("Kreis"))
}

impl Fach {
    pub fn aktuell(&self, p: &Plan) -> Ergebnis<()> {
        self.pruefen(p)?;
        if let Some(path) = &p.pfad {
            let neu = Plan::oeffnen(path, &std::sync::atomic::AtomicBool::new(false))?;
            if neu.koerper != p.koerper
                || neu.bezug != p.bezug
                || neu.hoehen != p.hoehen
                || neu.ebenen != p.ebenen
            {
                return Err("PLAN-Stand geändert. Bitte neu öffnen.".into());
            }
            if self.alle().any(|f| !f.quelle.manuell()) {
                let quellen = pakete(p)?;
                if self
                    .alle()
                    .filter(|f| !f.quelle.manuell())
                    .any(|f| !quellen.contains(&f.quelle))
                {
                    return Err(
                        "PLAN oder Fachauftrag hat sich geändert. Modell und Vorgabe neu öffnen."
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
}
pub fn pakete(p: &Plan) -> Ergebnis<Vec<Quelle>> {
    if p.bezug.beispiel {
        return Ok(vec![Fach::beispiel().feld.unwrap().quelle]);
    }
    let datei = p
        .pfad
        .as_ref()
        .ok_or("PLAN-Dateipfad fehlt.")?
        .with_extension("rebar.json");
    let file = std::fs::File::open(datei).map_err(|_| {
        "Zugehöriges PLAN-/STRUCT-Paket (.rebar.json) fehlt. Modell und Freigabe bleiben offen."
    })?;
    use std::io::Read;
    if file.metadata().map_err(|e| e.to_string())?.len() > 8 * 1024 * 1024 {
        return Err("Fachpaket größer als 8 MiB.".into());
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Pakete {
        Einzeln(Quelle),
        Mehrere(Vec<Quelle>),
    }
    let quellen = match serde_json::from_reader(file.take(8 * 1024 * 1024 + 1))
        .map_err(|e| format!("Fachpaket prüfen. {e}"))?
    {
        Pakete::Einzeln(q) => vec![q],
        Pakete::Mehrere(q) => q,
    };
    let mut ids = BTreeSet::new();
    if quellen.is_empty()
        || quellen.len() > 256
        || quellen
            .iter()
            .any(|q| q.manuell() || !ids.insert(&q.request.operation_id))
    {
        return Err("Fehlender oder mehrdeutiger PLAN-Auftrag.".into());
    }
    Ok(quellen)
}
impl Feld {
    pub fn id(&self, x: i32, lager: bool) -> String {
        let q = &self.quelle;
        format!(
            "{}/{}/{}/{}{}",
            q.request.model_id,
            q.plan.member_id,
            q.structure.mark,
            if lager { "A" } else { "F" },
            x
        )
    }
    pub fn form_id(&self, v: &Vorgabe, z: &Layout) -> String {
        let [a, b, c, d] = z.rechteck;
        format!("{}-{}x{}", v.form(), c - a, d - b)
    }
    pub fn freigegeben(&self) -> bool {
        let s = &self.quelle.structure;
        !self.quelle.manuell()
            && s.result_type == "designResult"
            && s.status == "released"
            && s.release.as_ref().is_some_and(|x| !x.trim().is_empty())
    }
    pub fn auszug(&self) -> Ergebnis<serde_json::Value> {
        use serde_json::json;
        if !self.freigegeben() {
            return Err(
                "Kein freigegebenes STRUCT-Bemessungsergebnis. Nur lokaler Detailentwurf.".into(),
            );
        }
        let r = &self.quelle.request;
        Ok(
            json!({"request":r,"result":{"type":"rebar.layoutDraft","baseRevision":r.revision_id,"undoRef":r.operation_id,"automaticApproval":false,"automaticPublication":false,"payload":self.payload()?}}),
        )
    }
    pub fn payload(&self) -> Ergebnis<serde_json::Value> {
        if let Some(l) = &self.lauf {
            l.validieren()?;
        }
        use serde_json::json;
        let q = &self.quelle;
        let r = &q.request;
        let s = &q.structure;
        let v = &self.entwurf;
        if v != &self.eingabe {
            return Err("Erst die korrigierte Vorschau übernehmen oder verwerfen.".into());
        }
        let z = self.layout(v)?;
        if !z.konflikte.is_empty() {
            return Err(z.konflikte.join("\n"));
        }
        if let Some(msg) = self.schlussfehler(v, &z) {
            return Err(msg);
        }
        let geo = self.deckung(v, &z);
        if let Some(e) = geo.fehler.first() {
            return Err(e.clone());
        }
        let detail = self.laengs.as_ref().map(|l| l.bilanz(q));
        if let Some(e) = detail.as_ref().and_then(|d| d.fehler.first()) {
            return Err(e.clone());
        }
        let mut bars = vec![];
        let mut rows = vec![];
        let mut gruppen = std::collections::BTreeMap::new();
        for (&x, &(i, rect)) in &z.stellen {
            let laengs = s
                .longitudinal_mm
                .iter()
                .enumerate()
                .fold(0u64, |maske, (j, (id, ..))| {
                    maske | ((self.vorhanden(id, x) as u64) << j)
                });
            let key = (i, rect.map(|a| (a * 2.) as i32), laengs);
            gruppen.entry(key).or_insert_with(Vec::new).push(x);
        }
        let mut formen = std::collections::BTreeMap::new();
        let verschieden = gruppen
            .keys()
            .map(|(i, rect, _)| (*rect, self.bereich(v, *i).2.form()))
            .collect::<BTreeSet<_>>()
            .len()
            > 1;
        for ((i, rect, _), xs) in gruppen {
            let (name, lager, form) = self.bereich(v, i);
            let mut form = form.clone();
            form.zones.clear();
            let layout = Layout {
                rechteck: rect.map(|a| a as f32 / 2.),
                achsen: xs,
                stellen: Default::default(),
                konflikte: vec![],
            };
            let shape = self.form_id(&form, &layout);
            let nr = formen.len() + 1;
            let index = formen.entry(shape.clone()).or_insert(nr);
            let mark = if verschieden {
                format!("{}.{:02}", s.mark, *index)
            } else {
                s.mark.clone()
            };
            let mut ids = vec![];
            for &x in &layout.achsen {
                let id = self.id(x, lager);
                let [a, b] = self.welt();
                let norm = ((b[0] - a[0]) as f64)
                    .hypot((b[1] - a[1]) as f64)
                    .hypot((b[2] - a[2]) as f64);
                let xyz: [f64; 3] =
                    std::array::from_fn(|k| a[k] as f64 + (b[k] - a[k]) as f64 * x as f64 / norm);
                bars.push(json!({"guid":id,"mark":mark,"anchorMm":xyz,"projectId":r.project_id,"modelId":r.model_id,"axisMm":x,"shapeId":shape,"memberId":q.plan.member_id,"objectVersion":q.plan.object_version,"revision":r.revision_id,"snapshotHash":r.snapshot_hash,"designRevision":s.design_revision,"sourceDistribution":r.operation_id,"locked":lager||form.locks.contains(&x)||x==form.start||x==form.end}));
                ids.push(id)
            }
            rows.push(json!({"axisCurveMm":form.kurve(layout.rechteck).ok(),"mark":mark,"area":name,"zone":if lager{"support"}else{"field"},"shapeHash":shape,"barIds":ids,"count":layout.achsen.len(),"sectionAxisMm":layout.rechteck,"form":form,"status":"review","cutLength":form.laenge(&layout),"lengthUnit":"mm"}))
        }
        Ok(
            json!({"worldAxisMm":self.welt(),"sectionSelection":self.wahl,"sectionReview":self.krafttext(v),"coverReview":geo,"localOpenings":self.aussparungen,"analysisReference":self.lauf,"geometryReview":self.kontext,"longitudinalInput":self.laengs,"longitudinalSchedule":detail,"fixtureOnly":q.fixture_only,"plan":q.plan,"structure":s,"origin":r.source,"bars":bars,"schedule":rows,"distribution":v,"previous":s.initial,"reviewRequired":true,"fabricationReady":false,"contextOnly":r.focus.iter().filter(|x|*x!=&q.plan.member_id).collect::<Vec<_>>()}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grenzen_rest_und_kollision() {
        let mut f = Fach::beispiel().feld.unwrap();
        let mut v = f.eingabe.clone();
        v.end = 6001;
        assert!(f.layout(&v).unwrap_err().contains("Endachse"));
        v.end = 4850;
        assert!(f.layout(&v).unwrap_err().contains("50 mm Rest"));
        v.maximum = true;
        let z = f.layout(&v).unwrap();
        assert_eq!(z.achsen.len(), 26);
        assert!(z.achsen.windows(2).all(|a| a[1] - a[0] <= 150));
        v.spacing = "150".into();
        assert!(f.layout(&v).unwrap_err().contains("Einheit"));
        f.eingabe.shift = 26;
        let msg = f.anwenden().unwrap_err();
        assert!(msg.contains("B-12 ↔ L-01"));
        assert_eq!(f.entwurf, f.quelle.structure.initial);
    }
    #[test]
    fn quelle_und_liste() {
        let plan = Plan::beispiel();
        let mut f = crate::entwurf::lesen(std::path::Path::new("beispiele/uebergabe.json"), &plan)
            .unwrap()
            .fach
            .feld
            .unwrap();
        let mut q = f.quelle.clone();
        q.structure.section_m[1] = 0.60;
        assert!(q.pruefen(&plan).is_err());
        f.eingabe.locks.push(2400);
        f.anwenden().unwrap();
        assert!(f.auszug().is_err());
        f.eingabe.haken = Some(crate::bogen::Haken {
            abstand: 70,
            links: [135, 25, 60],
            rechts: [135, 25, 60],
            seitlich: false,
            unten: false,
        });
        let mut lager = f.quelle.structure.initial.clone();
        lager.haken = f.eingabe.haken.clone();
        f.eingabe.lagerform = Some(Box::new(lager));
        f.anwenden().unwrap();
        let result = f.auszug().unwrap();
        let payload = &result["result"]["payload"];
        assert_eq!(
            result["result"]["undoRef"],
            result["request"]["operationId"]
        );
        let ids = payload["schedule"][0]["barIds"].as_array().unwrap();
        assert_eq!(ids.len(), 25);
        assert_eq!(payload["bars"].as_array().unwrap().len(), 29);
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(&payload["bars"][i]["guid"], id);
        }
        assert!(payload["schedule"][0]["cutLength"].as_f64().unwrap() > 0.);
        f.quelle.structure.result_type = "structure.proposal".into();
        assert!(f.auszug().is_err());
        f.quelle.structure.result_type = "designResult".into();
        f.quelle.structure.release = None;
        assert!(f.auszug().is_err());
        f.quelle.pruefen(&plan).unwrap();
    }
}
