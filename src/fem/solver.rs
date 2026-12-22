//! Eine globale Matrix je Variante, gemeinsame Cholesky-Zerlegung für alle Lastfälle.
//! Profil für kleine Modelle und Eigenwertbasis. In größeren
//! Gebäudeläufen wird der tatsächliche Kopplungsgraph faktorisiert.
mod compliance;
mod duenn;
use super::{
    abzug,
    element::{self, Matrix},
    kreuz,
    netz::Netz,
    norm, Punkt,
};
pub(crate) use compliance::Nachgiebigkeit;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
type Ergebnis<T> = Result<T, String>;
#[derive(Clone)]
struct Teil {
    nr: Vec<usize>,
    k: Rc<Matrix>,
    lokal: Option<Rc<Matrix>>,
}
impl Teil {
    /// Erst nach der lokalen Gelenkkondensation werden die Freiheitsgrade
    /// auf die unabhängigen Bezugsknoten projiziert. Zur Auswertung bleibt
    /// die ursprüngliche Matrix am tatsächlichen Element erhalten.
    fn reduzieren(&self, b: &super::arm::Bindung) -> Teil {
        if !self.nr.iter().any(|i| b.abhaengig[i / 6]) {
            return self.clone();
        }
        let mut nr = Vec::new();
        let mut index = BTreeMap::new();
        let mut t = Vec::new();
        for &d in &self.nr {
            let mut zeile = vec![];
            for &(j, x) in &b.abbildung[d] {
                let p = *index.entry(j).or_insert_with(|| {
                    nr.push(j);
                    nr.len() - 1
                });
                zeile.push((p, x));
            }
            t.push(zeile);
        }
        let mut k = vec![vec![0.; nr.len()]; nr.len()];
        for (i, u) in t.iter().enumerate() {
            for (j, v) in t.iter().enumerate() {
                let wert = self.k[i][j];
                if wert == 0. {
                    continue;
                }
                for &(a, x) in u {
                    for &(b, y) in v {
                        k[a][b] += x * wert * y;
                    }
                }
            }
        }
        Teil {
            nr,
            k: Rc::new(k),
            lokal: None,
        }
    }
}
#[derive(Clone, serde::Serialize)]
pub struct Fall {
    /// Nur bei einem abgeschlossenen zweiten Gebäudelauf verknüpft.
    /// Ausgang, Kontrolle, Differenz jeweils als Querkraft-RMS [kN/m],
    /// anschließend maximale räumliche Wegdifferenz je Ausgangsdreieck [mm].
    /// Im Bericht unter meshStudy.cases, kein Teil des linearen Zustands.
    #[serde(skip)]
    pub(crate) netzvergleich: Option<std::sync::Arc<Vec<[f64; 4]>>>,
    #[serde(skip)]
    pub(crate) schubfeld:
        Option<std::sync::Arc<Vec<Option<crate::bauwerkslauf::schnitte::schub::Feld>>>>,
    pub schritte: Vec<Schritt>,
    pub zusatzmoment: Punkt,
    pub u: Vec<Punkt>,
    pub drehung: Vec<Punkt>,
    pub armkraefte: Vec<super::arm::Armkraft>,
    pub last: [f64; 6],
    pub reaktion: [f64; 6],
    pub enden: Vec<[f64; 12]>,
    pub schalen: Vec<Vec<f64>>,
    pub mitte: Vec<[f64; 8]>,
    pub my: Vec<[f64; 2]>,
    pub lager: Vec<[f64; 6]>,
    pub fehler: f64,
}
pub struct Lauf {
    pub faelle: Vec<Fall>,
    pub anzahl: usize,
}
impl Lauf {
    pub fn kombinieren(&self, a: f64, b: f64) -> Ergebnis<Fall> {
        if !(0.0..=2.).contains(&a) || !(-2.0..=2.).contains(&b) || a + b.abs() == 0. {
            return Err("Mindestens eine Testlast wählen.".into());
        }
        let [f, g] = self.faelle.as_slice() else {
            return Err("Zwei Referenzfälle erwartet".into());
        };
        if !f.schritte.is_empty() || !g.schritte.is_empty() {
            return Err("Nichtlineare Lastfälle dürfen nicht überlagert werden".into());
        }
        fn sum<const N: usize>(x: &[f64; N], y: &[f64; N], a: f64, b: f64) -> [f64; N] {
            std::array::from_fn(|i| a * x[i] + b * y[i])
        }
        Ok(Fall {
            netzvergleich: None,
            schubfeld: None,
            schritte: vec![],
            zusatzmoment: [0.; 3],
            u: f.u.iter().zip(&g.u).map(|(x, y)| sum(x, y, a, b)).collect(),
            drehung: f
                .drehung
                .iter()
                .zip(&g.drehung)
                .map(|(x, y)| sum(x, y, a, b))
                .collect(),
            armkraefte: f
                .armkraefte
                .iter()
                .zip(&g.armkraefte)
                .map(|(x, y)| super::arm::Armkraft {
                    am_bezug: sum(&x.am_bezug, &y.am_bezug, a, b),
                    am_ende: sum(&x.am_ende, &y.am_ende, a, b),
                })
                .collect(),
            last: sum(&f.last, &g.last, a, b),
            reaktion: sum(&f.reaktion, &g.reaktion, a, b),
            enden: f
                .enden
                .iter()
                .zip(&g.enden)
                .map(|(x, y)| sum(x, y, a, b))
                .collect(),
            mitte: f
                .mitte
                .iter()
                .zip(&g.mitte)
                .map(|(x, y)| sum(x, y, a, b))
                .collect(),
            schalen: f
                .schalen
                .iter()
                .zip(&g.schalen)
                .map(|(x, y)| x.iter().zip(y).map(|(v, w)| a * v + b * w).collect())
                .collect(),
            my: f
                .my
                .iter()
                .zip(&g.my)
                .map(|(x, y)| sum(x, y, a, b))
                .collect(),
            lager: f
                .lager
                .iter()
                .zip(&g.lager)
                .map(|(x, y)| sum(x, y, a, b))
                .collect(),
            fehler: a * f.fehler + b.abs() * g.fehler,
        })
    }
}
impl Fall {
    pub fn spitze(&self) -> (usize, f64) {
        self.u.iter().enumerate().fold((0, 0.), |(k, m), (i, p)| {
            let v = norm(*p);
            if v > m {
                (i, v)
            } else {
                (k, m)
            }
        })
    }
}
/// Cholesky im Profilspeicher. Kleinster relativer Pivot vor dem Wurzelziehen.
pub(crate) fn profilfaktor(rows: &mut Matrix, left: &[usize], stop: &AtomicBool) -> Ergebnis<f64> {
    let mut pivot = 1.0_f64;
    for i in 0..rows.len() {
        if stop.load(Ordering::Relaxed) {
            return Err("Rechnung abgebrochen.".into());
        }
        let (vorher, rest) = rows.split_at_mut(i);
        let s = left[i];
        let r = &mut rest[0];
        let diag = i - s;
        let mut d = r[diag];
        for j in s..i {
            let l = left[j];
            let q = &vorher[j];
            let start = s.max(l);
            let mut a = r[j - s];
            for (p, v) in r[start - s..j - s].iter().zip(&q[start - l..j - l]) {
                a -= p * v;
            }
            a /= q[j - l];
            r[j - s] = a;
            d -= a * a;
        }
        if !d.is_finite() || r[diag] <= 0. || d <= 1e-10 * r[diag] {
            return Err(format!(
                "System instabil oder schlecht konditioniert bei Gleichung {}.",
                i + 1
            ));
        }
        pivot = pivot.min(d / r[diag]);
        r[diag] = d.sqrt();
    }
    Ok(pivot)
}
fn loese(
    mut rows: Matrix,
    left: &[usize],
    lasten: &mut [Vec<f64>],
    stop: &AtomicBool,
) -> Ergebnis<()> {
    profilfaktor(&mut rows, left, stop)?;
    einsetzen(&rows, left, lasten, stop)
}
fn einsetzen(
    rows: &Matrix,
    left: &[usize],
    lasten: &mut [Vec<f64>],
    stop: &AtomicBool,
) -> Ergebnis<()> {
    for f in lasten {
        if stop.load(Ordering::Relaxed) {
            return Err("Rechnung abgebrochen.".into());
        }
        for (i, r) in rows.iter().enumerate() {
            let s = left[i];
            let mut v = f[i];
            for j in s..i {
                v -= r[j - s] * f[j];
            }
            f[i] = v / r[i - s];
        }
        for (i, r) in rows.iter().enumerate().rev() {
            let s = left[i];
            f[i] /= r[i - s];
            for j in s..i {
                f[j] -= r[j - s] * f[i];
            }
        }
    }
    Ok(())
}
const AUS: usize = usize::MAX;
pub fn rechnen(m: &Netz, gelenk: bool) -> Ergebnis<Lauf> {
    mit_abbruch(m, gelenk, &AtomicBool::new(false))
}
pub fn mit_abbruch(m: &Netz, gelenk: bool, stop: &AtomicBool) -> Ergebnis<Lauf> {
    m.pruefen()?;
    if let Some(it) = m.iteration {
        return iterieren(m, it, stop);
    }
    if m.polster.iter().any(|q| q.einseitig) {
        return Err("Für abhebende Auflagerflächen Lastschritte aktivieren.".into());
    }
    linear(m, gelenk, stop, &Zustand::default())
}
struct Aufbau {
    teile: Vec<Teil>,
    lasten: Vec<Vec<f64>>,
    stablast: Vec<Vec<[f64; 12]>>,
    bindung: super::arm::Bindung,
    ids: Vec<usize>,
    left: Vec<usize>,
    rows: Matrix,
    duenn: Option<duenn::Faktor>,
    f: Vec<Vec<f64>>,
}
fn materialdaten(m: &Netz, id: &str) -> Ergebnis<[f64; 2]> {
    if m.faelle.is_empty() {
        Ok([30e6, 0.2])
    } else {
        m.material
            .get(id)
            .copied()
            .ok_or_else(|| format!("{id} · Material fehlt"))
    }
}
fn assemblieren(
    m: &Netz,
    gelenk: bool,
    stop: &AtomicBool,
    z: &Zustand,
    profil: bool,
) -> Ergebnis<Aufbau> {
    let k = 6 * m.punkte.len();
    let referenz = m.faelle.is_empty();
    let mut lasten = vec![vec![0.; k]; if referenz { 2 } else { m.faelle.len() }];
    let material = |id: &str| materialdaten(m, id);
    let mut teile = Vec::new();
    let mut stablast = Vec::new();
    for (i, (a, b, w, h, id)) in m.staebe.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err("Rechnung abgebrochen".into());
        }
        let (kg, kt, lokal, global) = element::stab(
            m.punkte[*a],
            m.punkte[*b],
            *w,
            *h,
            material(id)?,
            m.frei.get(&i).copied().unwrap_or_default(),
            m.segmentlast
                .get(&i)
                .or_else(|| m.linien.get(id))
                .map(Vec::as_slice)
                .unwrap_or_default(),
            z.axial.get(&i).copied(),
            z.normal.get(&i).copied().unwrap_or_default(),
            m.querschnitte.get(id).copied(),
        );
        let nr: Vec<usize> = [*a, *b]
            .into_iter()
            .flat_map(|x| 6 * x..6 * x + 6)
            .collect();
        for (f, q) in lasten.iter_mut().zip(global) {
            for (j, v) in nr.iter().zip(q) {
                f[*j] += v;
            }
        }
        stablast.push(lokal);
        teile.push(Teil {
            nr,
            k: Rc::new(kg),
            lokal: Some(Rc::new(kt)),
        });
    }
    let mut cache = BTreeMap::new();
    if m.innenrotation
        && (!m.orthotrop.is_empty()
            || m.schalen.is_empty()
            || m.schalen.iter().any(|q| q.0.len() != 3))
    {
        return Err("Innere Rotationen erfordern homogene isotrope Dreiecksschalen.".into());
    }
    let mut normal = vec![None::<Punkt>; m.punkte.len()];
    let mut gekoppelt = vec![false; m.punkte.len()];
    for (a, b, ..) in &m.staebe {
        gekoppelt[*a] = true;
        gekoppelt[*b] = true;
    }
    for (index, (q, t, id)) in m.schalen.iter().enumerate() {
        if let &[a, b, c] = q.as_slice() {
            let basis = *m.basis(index, id).ok_or("Flächenachsen fehlen")?;
            for &i in q {
                if let Some(n) = normal[i] {
                    if norm(kreuz(n, basis[2])) > 1e-8 {
                        gekoppelt[i] = true
                    }
                } else {
                    normal[i] = Some(basis[2]);
                }
            }
            let k = super::dreieck::matrix(
                [a, b, c].map(|i| m.punkte[i]),
                basis,
                *t,
                material(id)?,
                m.orthotrop.get(id),
                m.innenrotation,
            );
            let nr = q.iter().flat_map(|i| 6 * i..6 * i + 6).collect();
            teile.push(Teil {
                nr,
                k: Rc::new(k),
                lokal: None,
            });
            continue;
        }
        if m.orthotrop.contains_key(id) {
            return Err(format!(
                "{id} · Schichtsteifigkeit erfordert ebene Dreieckselemente."
            ));
        }
        for &i in q {
            gekoppelt[i] = true;
        }
        let [p0, p1, p3] = [q[0], q[1], q[3]].map(|i| m.punkte[i]);
        let a = norm(abzug(p1, p0));
        let b = norm(abzug(p3, p0));
        let mat = material(id)?;
        let (richtung, wand) = if p0[2] == p3[2] {
            ([0, 1, 2, 3, 4], false)
        } else if p0[0] == p1[0] {
            ([1, 2, 0, 4, 5], false)
        } else {
            ([0, 2, 1, 3, 5], true)
        };
        let nr = q.iter().flat_map(|p| richtung.map(|x| 6 * p + x)).collect();
        let key = (
            a.to_bits(),
            b.to_bits(),
            t.to_bits(),
            wand,
            mat.map(f64::to_bits),
        );
        let k = cache
            .entry(key)
            .or_insert_with(|| Rc::new(element::schale(a, b, *t, wand, mat)))
            .clone();
        if referenz && !wand {
            for p in q {
                lasten[0][p * 6 + 2] -=
                    crate::last::flaeche(if id == "Decke-1" { 2. } else { 1. }, a, b);
            }
        }
        teile.push(Teil { nr, k, lokal: None });
    }
    for &(i, d, z, fall) in &m.lasten {
        lasten[fall][6 * i + d] += z;
    }
    let bindung = super::arm::Bindung::neu(m)?;
    let mut reduziert: Vec<_> = teile.iter().map(|t| t.reduzieren(&bindung)).collect();
    // Die Auflagerenergie gehört zur linken Seite. Zum Rückrechnen der
    // Reaktionen bleiben die inneren Kräfte des Tragwerks davon getrennt.
    for feld in &m.polster {
        for zelle in &feld.zellen {
            if zelle.knoten.iter().any(|&i| bindung.abhaengig[i]) {
                return Err("Auflagerfläche an einem abhängigen Starrarmende.".into());
            }
            reduziert.push(Teil {
                nr: zelle.knoten.map(|i| 6 * i + 2).to_vec(),
                k: Rc::new(zelle.k.iter().map(|r| r.to_vec()).collect()),
                lokal: None,
            });
        }
    }
    for a in &m.arme {
        gekoppelt[a.bezug] = true;
        gekoppelt[a.ende] = true;
    }
    let mut rechts = lasten.clone();
    for f in &mut rechts {
        bindung.kraefte(m, f);
    }
    let mut aktiv = vec![false; k];
    for teil in &reduziert {
        for (i, &j) in teil.nr.iter().enumerate() {
            aktiv[j] |= teil.k[i][i] != 0.;
        }
    }
    for i in 0..k {
        let j = i / 6;
        if bindung.abhaengig[j] {
            continue;
        }
        let fest = m.fix.get(&j).is_some_and(|x| x[i % 6]);
        if m.federn.get(&j).is_some_and(|c| c[i % 6] > 0.) {
            aktiv[i] = true;
        }
        if !fest && !aktiv[i] && (i % 6 < 3 || rechts.iter().any(|fall| fall[i].abs() > 1e-10)) {
            return Err(format!(
                "{} · Freiheitsgrad {} ohne Steifigkeit. Last, Versatzarm und Gelenke prüfen.",
                m.bezug(j),
                i % 6 + 1
            ));
        }
    }
    // Nur an reinen, ebenen Schalenknoten ist die Bohrrotation unbestimmt.
    // Die größte Normalkomponente liefert eine unabhängige Zweierbasis.
    for (i, n) in normal.into_iter().enumerate() {
        let Some(n) = n else { continue };
        if gekoppelt[i] {
            continue;
        }
        let fix = m.fix.get(&i).copied().unwrap_or_default();
        let feder = m.federn.get(&i).copied().unwrap_or_default();
        if (0..3).any(|j| n[j].abs() > 1e-10 && (fix[j + 3] || feder[j + 3] > 0.)) {
            continue;
        }
        let j = (0..3)
            .max_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs()))
            .unwrap();
        if rechts.iter().any(|fall| {
            (0..3)
                .map(|d| fall[6 * i + 3 + d] * n[d])
                .sum::<f64>()
                .abs()
                > 1e-9
        }) {
            return Err(format!("{} · Moment um die Flächennormale ohne Bohrsteifigkeit. Anschluss oder Lastverteilung prüfen.",m.bezug(i)));
        }
        aktiv[6 * i + 3 + j] = false;
    }
    let mut folge: Vec<_> = (0..m.punkte.len()).collect();
    folge.sort_by(|i, j| m.punkte[*i].partial_cmp(&m.punkte[*j]).unwrap());
    let ids: Vec<_> = folge
        .into_iter()
        .flat_map(|x| 6 * x..6 * x + 6)
        .filter(|i| {
            aktiv[*i]
                && !m.fix.get(&(i / 6)).map_or(
                    m.lager.contains(&(i / 6)) && (!gelenk || i % 6 < 3),
                    |fix| fix[i % 6],
                )
        })
        .collect();
    if ids.is_empty() && m.iteration.is_none() {
        return Err("Das Modell enthält keine freien Gleichungen.".into());
    }
    if !profil && !referenz && ids.len() > 768 {
        let (ids, matrix) = duenn::Faktor::aufbau(m, &reduziert, &ids, stop)?;
        let f = rechts
            .iter()
            .map(|v| ids.iter().map(|id| v[*id]).collect())
            .collect();
        return Ok(Aufbau {
            teile,
            lasten,
            stablast,
            bindung,
            ids,
            left: vec![],
            rows: vec![],
            duenn: Some(matrix),
            f,
        });
    }
    let mut index = vec![AUS; k];
    for (i, nr) in ids.iter().enumerate() {
        index[*nr] = i;
    }
    let mut left: Vec<_> = (0..ids.len()).collect();
    for t in &reduziert {
        let min = t.nr.iter().map(|n| index[*n]).min().unwrap();
        for nr in &t.nr {
            let i = index[*nr];
            if i != AUS {
                left[i] = left[i].min(min);
            }
        }
    }
    if left
        .iter()
        .enumerate()
        .map(|(i, l)| i + 1 - l)
        .sum::<usize>()
        > 32 * 1024 * 1024
    {
        return Err("Matrixprofil über 256 MiB.".into());
    }
    let mut rows: Matrix = left
        .iter()
        .enumerate()
        .map(|(i, l)| vec![0.; i + 1 - l])
        .collect();
    for t in &reduziert {
        for (i, nr) in t.nr.iter().enumerate() {
            let a = index[*nr];
            if a == AUS {
                continue;
            }
            for (j, mr) in t.nr.iter().enumerate() {
                let b = index[*mr];
                if b <= a {
                    rows[a][b - left[a]] += t.k[i][j];
                }
            }
        }
    }
    for (j, &i) in ids.iter().enumerate() {
        if let Some(c) = m.federn.get(&(i / 6)) {
            rows[j][j - left[j]] += c[i % 6];
        }
    }
    let f: Vec<Vec<f64>> = rechts
        .iter()
        .map(|v| ids.iter().map(|id| v[*id]).collect())
        .collect();
    Ok(Aufbau {
        teile,
        lasten,
        stablast,
        bindung,
        ids,
        left,
        rows,
        duenn: None,
        f,
    })
}
/// Unzerlegte lineare Steifigkeit und Transformation von den unabhängigen
/// Gleichungen auf alle physikalischen Knotenfreiheitsgrade des Netzes.
pub(crate) struct Knickbasis {
    pub links: Vec<usize>,
    pub elastisch: Matrix,
    pub abbildung: Vec<Vec<(usize, f64)>>,
}
pub(crate) fn knickbasis(
    m: &Netz,
    fall: usize,
    zustand: &Fall,
    stop: &AtomicBool,
) -> Ergebnis<Knickbasis> {
    m.pruefen()?;
    if m.faelle.is_empty()
        || m.iteration.is_some()
        || !m.verhalten.is_empty()
        || !m.kontakt.is_empty()
    {
        return Err(
            "Für die Eigenwertanalyse ein lineares Netz mit benannten Lastfällen wählen.".into(),
        );
    }
    let Aufbau {
        bindung,
        ids,
        left,
        rows,
        f,
        teile,
        stablast,
        ..
    } = assemblieren(m, false, stop, &Zustand::default(), true)?;
    let lasten = f.get(fall).ok_or("Bezugsfall fehlt im Netz.")?;
    if zustand.u.len() != m.punkte.len()
        || zustand.drehung.len() != m.punkte.len()
        || zustand.enden.len() != m.staebe.len()
    {
        return Err("Bezugsfall und Netz haben unterschiedliche Abmessungen.".into());
    }
    // Ein veralteter Zustand mit derselben Knotenzahl kann einem anderen
    // Lastmuster oder anderen Lagerbedingungen entsprechen.
    let wert = |j: usize| {
        if j % 6 < 3 {
            zustand.u[j / 6][j % 6] * 0.001
        } else {
            zustand.drehung[j / 6][j % 6 - 3]
        }
    };
    let mut u = vec![0.; 6 * m.punkte.len()];
    let mut rest = lasten.clone();
    for (i, &j) in ids.iter().enumerate() {
        u[j] = wert(j);
        for (k, &a) in rows[i].iter().enumerate() {
            let h = left[i] + k;
            rest[i] -= a * u[ids[h]];
            if h != i {
                rest[h] -= a * u[j];
            }
        }
    }
    bindung.ausdehnen(m, &mut u);
    if rest.iter().any(|r| !r.is_finite() || r.abs() >= 1e-5)
        || u.iter()
            .enumerate()
            .any(|(i, v)| !wert(i).is_finite() || (v - wert(i)).abs() > 1e-10 * (1. + v.abs()))
    {
        return Err("Gleichgewicht oder Bindungen des Bezugsfalls stimmen nicht mit dem linearen Netz überein.".into());
    }
    for (i, teil) in teile.iter().take(m.staebe.len()).enumerate() {
        let lokal = teil.lokal.as_ref().ok_or("Lokale Stabmatrix fehlt.")?;
        for j in [0, 6] {
            let n = lokal[j]
                .iter()
                .zip(&teil.nr)
                .map(|(a, k)| a * u[*k])
                .sum::<f64>()
                - stablast[i].get(fall).map_or(0., |p| p[j]);
            if !n.is_finite()
                || !zustand.enden[i][j].is_finite()
                || (n - zustand.enden[i][j]).abs() > 1e-5
            {
                return Err(format!(
                    "{} · Normalkraft und Bezugsfall stimmen nicht überein.",
                    m.staebe[i].4
                ));
            }
        }
    }
    let mut index = vec![AUS; 6 * m.punkte.len()];
    for (i, &nr) in ids.iter().enumerate() {
        index[nr] = i;
    }
    let abbildung = bindung
        .abbildung
        .into_iter()
        .map(|z| {
            z.into_iter()
                .filter_map(|(j, a)| (index[j] != AUS).then_some((index[j], a)))
                .collect()
        })
        .collect();
    Ok(Knickbasis {
        links: left,
        elastisch: rows,
        abbildung,
    })
}
fn linear(m: &Netz, gelenk: bool, stop: &AtomicBool, z: &Zustand) -> Ergebnis<Lauf> {
    let k = 6 * m.punkte.len();
    let material = |id: &str| materialdaten(m, id);
    let Aufbau {
        teile,
        lasten,
        stablast,
        bindung,
        ids,
        left,
        rows,
        mut f,
        duenn,
    } = assemblieren(m, gelenk, stop, z, false)?;
    match duenn {
        Some(mut matrix) => matrix
            .zerlegen(stop)
            .and_then(|_| matrix.einsetzen(&mut f, stop)),
        None => loese(rows, &left, &mut f, stop),
    }
    .map_err(|e| {
        if let Some(i) = e
            .trim_end_matches('.')
            .split_whitespace()
            .last()
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|j| ids.get(j - 1))
        {
            format!(
                "{e} {} · {}. Lager, Gelenke und Verbindungen dieses Lastpfades prüfen.",
                m.bezug(i / 6),
                [
                    "Translation X",
                    "Translation Y",
                    "Translation Z",
                    "Drehung X",
                    "Drehung Y",
                    "Drehung Z"
                ][i % 6]
            )
        } else {
            e
        }
    })?;
    let auswerten = |fall: usize| -> Ergebnis<Fall> {
        let mut u = vec![0.; k];
        let mut r: Vec<_> = lasten[fall].iter().map(|x| -*x).collect();
        let mut my = vec![];
        let mut enden = vec![];
        let mut schalen = vec![];
        let mut mitte = vec![];
        for (id, x) in ids.iter().zip(&f[fall]) {
            u[*id] = *x;
        }
        bindung.ausdehnen(m, &mut u);
        for t in &teile {
            let mul = |row: &[f64]| row.iter().zip(&t.nr).map(|(v, j)| v * u[*j]).sum::<f64>();
            for (i, nr) in t.nr.iter().enumerate() {
                r[*nr] += mul(&t.k[i]);
            }
            if let Some(loc) = &t.lokal {
                let q = stablast[enden.len()].get(fall);
                let v: [f64; 12] = std::array::from_fn(|i| mul(&loc[i]) - q.map_or(0., |f| f[i]));
                if m.staebe[enden.len()].4 == "UZ-04" {
                    my.push([-v[4], v[10]]);
                }
                enden.push(v);
            } else {
                let (q, d, id) = &m.schalen[schalen.len()];
                if let &[i, j, k] = q.as_slice() {
                    let basis = *m.basis(schalen.len(), id).ok_or("Flächenachsen fehlen")?;
                    mitte.push(super::dreieck::mitte(
                        [i, j, k].map(|r| m.punkte[r]),
                        basis,
                        *d,
                        material(id)?,
                        std::array::from_fn(|r| u[t.nr[r]]),
                        m.orthotrop.get(id),
                        m.innenrotation,
                    ));
                    schalen.push(
                        (0..3)
                            .map(|a| {
                                (0..3)
                                    .map(|j| mul(&t.k[6 * a + j]) * basis[2][j])
                                    .sum::<f64>()
                            })
                            .collect::<Vec<_>>(),
                    );
                    continue;
                }
                let [a, b, c] = [q[0], q[1], q[3]].map(|i| m.punkte[i]);
                let y_normal = a[2] != c[2] && a[0] != b[0];
                let lokal = std::array::from_fn(|i| {
                    std::array::from_fn(|j| {
                        u[t.nr[5 * i + j]] * if y_normal && j == 2 { -1. } else { 1. }
                    })
                });
                mitte.push(element::mitte(
                    norm(abzug(b, a)),
                    norm(abzug(c, a)),
                    *d,
                    material(id)?,
                    lokal,
                ));
                schalen.push((0..4).map(|i| mul(&t.k[5 * i + 2])).collect());
            }
        }
        let armkraefte = bindung.kraefte(m, &mut r);
        let mut polster = vec![0.; m.punkte.len()];
        for feld in &m.polster {
            for zelle in &feld.zellen {
                let uz = zelle.knoten.map(|j| u[6 * j + 2]);
                for (i, z) in zelle.knoten.into_iter().zip(zelle.k) {
                    polster[i] += crate::polygon::dot(z, uz)
                }
            }
        }
        let mut fehler = ids
            .iter()
            .map(|j| {
                (r[*j]
                    + m.federn.get(&(j / 6)).map_or(0., |c| c[j % 6] * u[*j])
                    + if j % 6 == 2 { polster[j / 6] } else { 0. })
                .abs()
            })
            .fold(0., f64::max);
        if r.iter().chain(&u).any(|x| !x.is_finite()) || fehler >= 1e-5 {
            return Err("Restkräfte sind zu groß oder nicht endlich.".into());
        }
        let mut last = [0.; 6];
        let mut reaktion = [0.; 6];
        let mut lager = vec![];
        for (i, p) in m.punkte.iter().enumerate() {
            let wert = |v: &[f64]| std::array::from_fn::<_, 6, _>(|j| v[i * 6 + j]);
            let sum = |a: [f64; 6], ziel: &mut [f64; 6]| {
                let mom = kreuz(*p, [a[0], a[1], a[2]]);
                for j in 0..3 {
                    ziel[j] += a[j];
                    ziel[j + 3] += a[j + 3] + mom[j];
                }
            };
            sum(wert(&lasten[fall]), &mut last);
            if m.lager.contains(&i) {
                let v = wert(&r);
                sum(v, &mut reaktion);
                lager.push(v);
            }
        }
        // Momentenbilanz am unverformten Bezug um die P-Delta-Anteile ergänzen.
        let mut zusatzmoment = [0.; 3];
        for (&idx, &n) in &z.normal {
            let (a, b, ..) = m.staebe[idx];
            let d = abzug(m.punkte[b], m.punkte[a]);
            let delta = std::array::from_fn(|j| u[6 * b + j] - u[6 * a + j]);
            let dm = kreuz(d.map(|x| x / norm(d)), delta);
            for j in 0..3 {
                zusatzmoment[j] -= n * dm[j];
            }
        }
        for i in 0..6 {
            let dm = if i >= 3 { zusatzmoment[i - 3] } else { 0. };
            fehler = fehler.max((last[i] + reaktion[i] + dm).abs());
        }
        if fehler >= 1e-5 {
            return Err("Kräfte oder Momente sind nicht im Gleichgewicht.".into());
        }
        let drehung = u.chunks_exact(6).map(|q| [q[3], q[4], q[5]]).collect();
        let u = u
            .chunks_exact(6)
            .map(|q| [q[0] * 1000., q[1] * 1000., q[2] * 1000.])
            .collect();
        Ok(Fall {
            netzvergleich: None,
            schubfeld: None,
            schritte: vec![],
            zusatzmoment,
            drehung,
            armkraefte,
            u,
            last,
            reaktion,
            enden,
            schalen,
            mitte,
            my,
            lager,
            fehler,
        })
    };
    Ok(Lauf {
        faelle: (0..lasten.len()).map(auswerten).collect::<Ergebnis<_>>()?,
        anzahl: ids.len(),
    })
}
#[path = "iteration.rs"]
mod iteration;
use iteration::{iterieren, Schritt, Zustand};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn singulaere_matrix() {
        let mut f = [vec![1., 0.]];
        assert!(loese(
            vec![vec![1.], vec![1., 1.]],
            &[0, 0],
            &mut f,
            &AtomicBool::new(false)
        )
        .is_err());
    }
    #[test]
    fn lager_lasten_und_steifigkeit() {
        let m = super::super::netz::aufbauen(2, false).unwrap();
        let k = rechnen(&m, false).unwrap();
        assert!(k.kombinieren(0., 0.).is_err());
        assert!(k.kombinieren(f64::NAN, 1.).is_err());
        let begrenzt = k.kombinieren(1., 0.).unwrap();
        assert!((begrenzt.last[2] + 780.).abs() < 1e-6);
        let seitlich = k.kombinieren(0., -1.).unwrap();
        assert!((seitlich.last[0] + 30.).abs() < 1e-6);
        let gelenk = rechnen(&m, true).unwrap();
        assert!(gelenk.anzahl > k.anzahl);
        let dick = super::super::netz::aufbauen(2, true).unwrap();
        let b = rechnen(&dick, false).unwrap().kombinieren(1., 0.).unwrap();
        assert!((b.spitze().1 - begrenzt.spitze().1).abs() > 1e-6);
    }
}
