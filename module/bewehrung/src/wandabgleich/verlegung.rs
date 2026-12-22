//! Tatsächliche Stäbe und zusammenhängende Betonschnitte. Koordinaten
//! relativ zum linken unteren STRUCT-Wandursprung in Millimetern.
use super::*;
#[derive(Debug, Serialize)]
pub(super) struct Lage {
    pub lage: String,
    pub d_mm: f64,
    pub achse_mm: f64,
    pub deckung_mm: f64,
    pub stirn_mm: f64,
    pub teilung_mm: Option<f64>,
    pub max_luecke_mm: Option<f64>,
    pub wirksam_mm: Option<f64>,
    pub vorhanden_mm2_m: Option<f64>,
    pub hoechste_dichte: f64,
    pub soll_mm2_m: f64,
    pub gzt_mm2_m: Option<f64>,
    pub konstruktiv: f64,
    pub risse: f64,
    pub erforderlich: f64,
    pub anzahl_teile: usize,
    pub positionen: Vec<usize>,
    pub laenge_m: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Streifen {
    pub lage: usize,
    pub stationen: P,
    pub beton: P,
    pub ausschnitt: P,
    pub staebe: usize,
    pub positionen: Vec<usize>,
    pub rand_mm: Option<P>,
    pub max_luecke_mm: Option<f64>,
    pub as_mittel: Option<f64>,
    pub verankerungszone: bool,
}
#[derive(Debug, Serialize)]
pub(super) struct Querschnitt {
    pub hoehe_mm: f64,
    pub von_oben: bool,
    pub grenzen_mm: P,
    pub staebe: [usize; 2],
    pub as_mm2: P,
    pub positionen: [Vec<usize>; 2],
}
#[derive(Debug, Serialize)]
pub(super) struct Rand {
    pub ring: usize,
    pub kante: usize,
    pub art: String,
    pub laenge_mm: f64,
    pub steckbuegel: usize,
    pub steck_erforderlich: bool,
    pub positionen: Vec<usize>,
    pub laengs: [usize; 2],
    pub diagonalen: usize,
    pub groesste_teilung_mm: Option<f64>,
    pub soll_teilung_mm: Option<f64>,
    pub as_soll_mm2: Option<f64>,
}
#[derive(Debug, Serialize)]
pub(super) struct Ersatz {
    pub ring: usize,
    pub lage: usize,
    pub achsen_mm: Vec<f64>,
    pub unterbrochen_mm2: f64,
    pub ersatz_mm2: P,
    pub positionen: Vec<usize>,
}
#[derive(Serialize, Clone, Debug)]
pub(super) struct Achse {
    pub lage: usize,
    pub pos: usize,
    pub d: f64,
    pub a: P,
    pub b: P,
    pub rand: f64,
}
impl Achse {
    pub fn richtung(&self) -> usize {
        self.lage % 2
    }
    pub fn ort(&self) -> f64 {
        self.a[self.richtung() ^ 1]
    }
    pub fn von(&self) -> f64 {
        self.a[self.richtung()]
    }
    pub fn bis(&self) -> f64 {
        self.b[self.richtung()]
    }
    pub fn trifft(&self, x: f64) -> bool {
        self.von() <= x + TOL && self.bis() >= x - TOL
    }
}
fn abs(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn punktabstand(p: P, a: P, b: P) -> f64 {
    let [x, y] = [b[0] - a[0], b[1] - a[1]];
    let q = (((p[0] - a[0]) * x + (p[1] - a[1]) * y) / (x * x + y * y)).clamp(0., 1.);
    abs(p, [a[0] + x * q, a[1] + y * q])
}
fn kreuzt(a: P, b: P, c: P, d: P) -> bool {
    let det = |a: P, b: P, c: P| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    det(a, b, c) * det(a, b, d) < 0. && det(c, d, a) * det(c, d, b) < 0.
}
fn abstand(a: P, b: P, c: P, d: P) -> f64 {
    if kreuzt(a, b, c, d) {
        0.
    } else {
        punktabstand(a, c, d)
            .min(punktabstand(b, c, d))
            .min(punktabstand(c, a, b))
            .min(punktabstand(d, a, b))
    }
}
pub(super) fn kanten(p: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
pub(super) fn bereiche(ringe: &[Vec<P>], j: usize, x: f64, oben: bool) -> Vec<P> {
    let k = j ^ 1;
    let groesser = |z: f64| if (z - x).abs() < TOL { !oben } else { z > x };
    let mut achsen = vec![];
    for (a, b) in ringe.iter().flat_map(|q| kanten(q)) {
        if groesser(a[j]) != groesser(b[j]) {
            achsen.push(a[k] + (b[k] - a[k]) * ((x - a[j]) / (b[j] - a[j])).clamp(0., 1.));
        }
    }
    achsen.sort_by(f64::total_cmp);
    achsen
        .chunks_exact(2)
        .filter_map(|u| (u[1] > u[0] + TOL).then_some([u[0], u[1]]))
        .collect()
}
pub(super) fn achsen(b: &Bezug<'_>, k: &Ausfuehrung<'_>, ringe: &[Vec<P>]) -> R<Vec<Achse>> {
    let v = b.versatz();
    let mut aus = vec![];
    let anzahl = ringe.iter().map(Vec::len).sum::<usize>();
    pruefe(
        k.staebe.len().saturating_mul(anzahl) <= 10_000_000,
        "Zu große Anzahl Stab- und Randvergleiche.",
    )?;
    for s in &k.staebe {
        let i = s.lage;
        pruefe(
            i < 4 && s.pos > 0 && nah(s.d, k.lagen[i][0]),
            "Durchmesser oder Positionsnummer passt nicht zur Lage.",
        )?;
        let z = if i < 2 {
            -b.h / 2. + k.lagen[i][2]
        } else {
            b.h / 2. - k.lagen[i][2]
        };
        for (p, w) in [(s.a, s.start_m), (s.b, s.ende_m)] {
            for j in 0..3 {
                let soll = b.nullpunkt_m[j]
                    + (p[0] * b.achsen[0][j] + p[1] * b.achsen[1][j] + z * b.achsen[2][j]) / 1000.;
                pruefe(
                    (soll - w[j]).abs() <= 1e-8,
                    "3D-Stabachse widerspricht dem Wandbezug.",
                )?;
            }
        }
        let [a, c] = [s.a, s.b].map(|p| [p[0] - v[0], p[1] - v[1]]);
        let j = i % 2;
        let ander = j ^ 1;
        pruefe(
            (a[ander] - c[ander]).abs() < TOL && a[j] + TOL < c[j],
            "Unplausible Stabrichtung.",
        )?;
        let rand = ringe
            .iter()
            .flat_map(|r| kanten(r))
            .map(|(p, q)| abstand(a, c, p, q))
            .fold(f64::INFINITY, f64::min)
            - s.d / 2.;
        pruefe(
            rand + TOL >= k.rand_mm,
            "Die tatsächliche Randdeckung widerspricht der bestätigten Verlegung.",
        )?;
        let mitte = (a[j] + c[j]) / 2.;
        pruefe(
            bereiche(ringe, j, mitte, true)
                .iter()
                .any(|q| a[ander] > q[0] && a[ander] < q[1]),
            "Stabachse liegt in einer Öffnung oder außerhalb des Betons.",
        )?;
        aus.push(Achse {
            lage: i,
            pos: s.pos,
            d: s.d,
            a,
            b: c,
            rand,
        });
    }
    aus.sort_by(|a, b| {
        a.lage
            .cmp(&b.lage)
            .then(a.ort().total_cmp(&b.ort()))
            .then(a.von().total_cmp(&b.von()))
    });
    pruefe(
        aus.windows(2).all(|p| {
            p[0].lage != p[1].lage
                || (p[0].ort() - p[1].ort()).abs() > TOL
                || p[0].bis() < p[1].von() - TOL
        }),
        "Doppelter oder überdeckter Stababschnitt.",
    )?;
    Ok(aus)
}
fn stationen(ringe: &[Vec<P>], axis: usize, low: f64, high: f64) -> Vec<f64> {
    let mut aus = vec![low, high];
    for p in ringe.iter().flatten() {
        if p[axis] > low && p[axis] < high {
            aus.push(p[axis]);
        }
    }
    aus
}
fn sort(v: &mut Vec<f64>) {
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < TOL);
}
fn maximum(s: &mut Option<f64>, v: f64) {
    *s = Some(s.map_or(v, |x| x.max(v)))
}
fn ist_d_zone(ringe: &[Vec<P>], x: f64, y: f64, j: usize, d: f64) -> bool {
    let p = if j == 0 { [x, y] } else { [y, x] };
    ringe
        .iter()
        .flat_map(|r| kanten(r))
        .any(|(a, b)| punktabstand(p, a, b) <= d + TOL)
}
/// Innerhalb der Stirndeckung endet eine ganze Stabgruppe vor der Öffnung.
/// Die verbleibende Betonbrücke ist ein Anschlussbereich, kein Abstand
/// zwischen den letzten Stäben der beiden voneinander getrennten Pfeiler.
fn zonen(ringe: &[Vec<P>], j: usize, x: f64, deckung: f64) -> Vec<P> {
    let k = j ^ 1;
    let mut schnitte = bereiche(ringe, j, x, true);
    for (a, b) in ringe.iter().skip(1).flat_map(|r| kanten(r)) {
        if (a[j] - b[j]).abs() > TOL || (x - a[j]).abs() > deckung + TOL {
            continue;
        }
        for ort in [a[k], b[k]] {
            if let Some(q) = schnitte
                .iter_mut()
                .find(|q| q[0] + TOL < ort && ort < q[1] - TOL)
            {
                let ende = q[1];
                q[1] = ort;
                schnitte.push([ort, ende]);
            }
        }
    }
    schnitte.sort_by(|a, b| a[0].total_cmp(&b[0]));
    schnitte
}
#[allow(clippy::too_many_arguments)]
fn lage(
    i: usize,
    k: &Ausfuehrung<'_>,
    g: &netz::Geometrie,
    w: &Wand,
    ringe: &[Vec<P>],
    achsen: &[Achse],
    a: &mut Abschnitt,
    rest: &mut usize,
) -> R<Lage> {
    let j = i % 2;
    let quer = j ^ 1;
    let [phi, _, zentrum] = k.lagen[i];
    let b = a.bereich_mm;
    let [lo, hi] = [b[j * 2], b[j * 2 + 1]];
    let [uv, ub] = [b[quer * 2], b[quer * 2 + 1]];
    let mut aktiv = vec![];
    let mut pos = BTreeSet::new();
    let mut xs = stationen(ringe, j, lo, hi);
    let mut laenge = 0.;
    let mut anzahl = 0;
    let mut stirn = f64::INFINITY;
    for s in achsen.iter().filter(|s| s.lage == i) {
        if s.bis() <= lo + TOL || s.von() >= hi - TOL {
            continue;
        }
        aktiv.push(s);
        if s.ort() >= uv - TOL && s.ort() <= ub + TOL {
            laenge += s.bis().min(hi) - s.von().max(lo);
            anzahl += 1;
            pos.insert(s.pos);
            stirn = stirn.min(s.rand);
        }
        xs.push(s.von().max(lo));
        xs.push(s.bis().min(hi));
    }
    sort(&mut xs);
    *rest = rest
        .checked_sub(
            xs.len()
                .saturating_mul(aktiv.len() + ringe.iter().map(Vec::len).sum::<usize>()),
        )
        .ok_or("Zu viele Wandstationen für den Schnittabgleich.")?;
    let mut max_luecke_mm = None;
    let mut s_eff = k.abstand[i];
    let mut hoechste = 0_f64;
    let mut n_ok = 0;
    let mut ohne = 0;
    let mut anschluss = 0;
    let mut einzel = 0;
    for q in xs.windows(2) {
        let x = (q[0] + q[1]) / 2.;
        for grenzen in zonen(ringe, j, x, k.rand_mm + phi / 2. + 1.) {
            let mitte = [grenzen[0].max(uv), grenzen[1].min(ub)];
            if mitte[1] <= mitte[0] + TOL {
                continue;
            }
            let traeger: Vec<_> = aktiv
                .iter()
                .copied()
                .filter(|s| s.trifft(x) && s.ort() > grenzen[0] && s.ort() < grenzen[1])
                .collect();
            let zone = traeger.is_empty()
                && ist_d_zone(
                    ringe,
                    x,
                    0.5 * (mitte[0] + mitte[1]),
                    j,
                    k.rand_mm + phi / 2. + 1.,
                );
            let mut luecke = None;
            let mut rand = None;
            let mut mittel = None;
            if traeger.is_empty() {
                if zone {
                    anschluss += 1;
                } else {
                    ohne += 1;
                }
            } else {
                n_ok += 1;
                // Die Gesamtbreite ist der durchlaufende Bewehrungsbereich,
                // nicht der vom Benutzer nur zu Auswertungszwecken gesetzte
                // Fensterausschnitt. Stäbe jenseits der Öffnung zählen nie mit.
                let laenge = grenzen[1] - grenzen[0];
                let as_ist = traeger.len() as f64 * as_mm2(phi) * 1000. / laenge;
                hoechste = hoechste.max(as_ist);
                mittel = Some(as_ist);
                maximum(&mut s_eff, laenge / traeger.len() as f64);
                rand = Some([
                    traeger[0].ort() - grenzen[0],
                    grenzen[1] - traeger.last().unwrap().ort(),
                ]);
                if traeger.len() == 1 {
                    einzel += 1;
                }
                for paar in traeger.windows(2) {
                    let delta = paar[1].ort() - paar[0].ort();
                    if delta - phi + TOL < k.licht[i] {
                        hinweis(
                            &mut a.fehler,
                            format!(
                                "{} · Lichter Stababstand unter {} mm.",
                                typ(i),
                                z(k.licht[i])
                            ),
                        );
                    }
                    maximum(&mut luecke, delta);
                    maximum(&mut max_luecke_mm, delta);
                    maximum(&mut s_eff, delta);
                }
            }
            if a.streifen.len() >= 20000 {
                return Err("Zu viele einzelne Wandstreifen.".into());
            }
            a.streifen.push(Streifen {
                lage: i,
                stationen: [q[0], q[1]],
                beton: grenzen,
                ausschnitt: mitte,
                staebe: traeger.len(),
                positionen: traeger
                    .iter()
                    .map(|s| s.pos)
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
                rand_mm: rand,
                max_luecke_mm: luecke,
                as_mittel: mittel,
                verankerungszone: zone,
            });
        }
    }
    if ohne > 0 {
        a.fehler.push(format!(
            "{} · {ohne} unbesetzte Betonschnitte außerhalb der Randdeckung.",
            typ(i)
        ));
    }
    if anschluss > 0 && !k.anschluss.is_some_and(|q| q.enden_geprueft[i]) {
        a.offen.push(format!("{} · {anschluss} Endbereiche innerhalb der Randdeckung ohne durchlaufenden Stab. Anschluss und Verankerung separat nachweisen.",typ(i)));
    }
    if einzel > 0 {
        a.offen.push(format!(
            "{} · {einzel} Bereiche mit nur einer Stabachse. Verteilung separat prüfen.",
            typ(i)
        ));
    }
    if anzahl == 0 || ohne > 0 || n_ok == 0 || k.abstand[i].is_none() {
        s_eff = None;
        hinweis(
            &mut a.offen,
            format!(
                "{} · Kein durchgängig belegbares Raster im gewählten Abschnitt.",
                typ(i)
            ),
        );
    }
    let vorhanden = s_eff.map(|s| 1000. * as_mm2(phi) / s);
    let soll = w.stahl[i / 2][j].a();
    let risse = w.riss_as[j].max(500. * k.h * w.fct / w.fyk);
    let mut gzt = Some(0_f64);
    for f in &g.felder {
        gzt = gzt.zip(k.bedarf.get(&f.index)).map(|(a, b)| a.max(b[i]));
    }
    if gzt.is_none() {
        a.offen.push(format!(
            "{} · Kein vollständiger elementweiser REBAR-Bedarf.",
            typ(i)
        ));
    }
    let geplant = w.stahl[i / 2][j];
    if !nah(phi, geplant.d) || !nah(zentrum, w.lage(i / 2, j)) {
        a.offen.push(format!("{} · Abweichender Durchmesser oder Lagenversatz gegenüber STRUCT. Verankerung und Modell aktualisieren.",typ(i)));
    }
    if vorhanden.is_some_and(|x| x + TOL < soll) {
        a.offen.push(format!("{} · Weniger verlegter Stahl als im STRUCT-Ansatz. Zuordnung und Rechenmodell aktualisieren.",typ(i)));
    }
    if !stirn.is_finite() {
        stirn = 0.;
    }
    if anzahl > 0 && (stirn + TOL < w.cmin || zentrum - phi / 2. + TOL < w.cmin) {
        a.fehler.push(format!(
            "{} · Profildeckung mindestens {} mm unterschritten.",
            typ(i),
            z(w.cmin)
        ));
    }
    Ok(Lage {
        lage: typ(i).into(),
        d_mm: phi,
        achse_mm: zentrum,
        deckung_mm: zentrum - phi / 2.,
        stirn_mm: stirn,
        teilung_mm: k.abstand[i],
        max_luecke_mm,
        wirksam_mm: s_eff,
        vorhanden_mm2_m: vorhanden,
        hoechste_dichte: hoechste,
        soll_mm2_m: soll,
        gzt_mm2_m: gzt,
        konstruktiv: 0.,
        risse,
        erforderlich: 0.,
        anzahl_teile: anzahl,
        positionen: pos.into_iter().collect(),
        laenge_m: laenge / 1000.,
    })
}

/// Menge an einer bestimmten Schnitthöhe aus echten, den Schnitt
/// erreichenden vertikalen Stäben, getrennt nach Pfeiler und Wandseite.
fn querschnitte(w: &Wand, ringe: &[Vec<P>], achsen: &[Achse], a: &mut Abschnitt) {
    let [l, r, u, o] = a.bereich_mm;
    let mut hoehen = vec![u, (u + o) / 2., o];
    hoehen.extend(w.schnitte.iter().map(|x| x * 1000.));
    sort(&mut hoehen);
    for y in hoehen {
        for von_oben in [false, true] {
            if y < u + TOL && !von_oben || y > o - TOL && von_oben {
                continue;
            }
            for p in bereiche(ringe, 1, y, von_oben) {
                let li = p[0].max(l);
                let re = p[1].min(r);
                if re - li <= TOL {
                    continue;
                }
                let mut staebe = [0; 2];
                let mut as_mm2 = [0.; 2];
                let mut pos: [BTreeSet<usize>; 2] = Default::default();
                for s in achsen.iter().filter(|s| {
                    s.richtung() == 1 && s.trifft(y) && s.ort() >= li - TOL && s.ort() <= re + TOL
                }) {
                    let i = s.lage / 2;
                    staebe[i] += 1;
                    pos[i].insert(s.pos);
                    let anteil = if (s.ort() - li).abs() < TOL || (s.ort() - re).abs() < TOL {
                        0.5
                    } else {
                        1.
                    };
                    as_mm2[i] += anteil * super::as_mm2(s.d);
                }
                a.schnitte.push(Querschnitt {
                    hoehe_mm: y,
                    von_oben,
                    grenzen_mm: [li, re],
                    staebe,
                    as_mm2,
                    positionen: pos.map(|q| q.into_iter().collect()),
                });
            }
        }
    }
}
pub(super) fn abschnitt(
    k: &Ausfuehrung<'_>,
    g: &netz::Geometrie,
    w: &Wand,
    ringe: &[Vec<P>],
    achsen: &[Achse],
    a: &mut Abschnitt,
    rest: &mut usize,
) -> R<()> {
    for i in 0..4 {
        let l = lage(i, k, g, w, ringe, achsen, a, rest)?;
        a.vergleich.push(l);
    }
    querschnitte(w, ringe, achsen, a);
    Ok(())
}
fn weg(p: P, a: P, c: P) -> f64 {
    let l = abs(c, a);
    ((p[0] - a[0]) * (c[0] - a[0]) + (p[1] - a[1]) * (c[1] - a[1])) / l
}
pub(super) fn raender(k: &Ausfuehrung<'_>, b: &Bezug<'_>, e: &mut Ergebnis) {
    let grenze = if b.land == "DE" {
        Some(0.003)
    } else {
        e.detail
            .at
            .as_ref()
            .and_then(|v| e.quer.grenze.map(|_| v.grenze_rand))
    };
    let gehalt = e
        .abschnitte
        .iter()
        .flat_map(|q| q.vergleich.iter())
        .map(|l| l.hoechste_dichte / (1000. * b.h))
        .fold(
            e.quer.belegung.anteile.into_iter().fold(0., f64::max),
            f64::max,
        );
    for (ring, p) in b.ringe_mm.iter().enumerate() {
        for (kante, (a, c)) in kanten(p).enumerate() {
            let bez = if ring == 0 {
                format!("Außenrand {}", kante + 1)
            } else {
                format!("Öffnung {ring} · Kante {}", kante + 1)
            };
            let wahl = k.kanten.iter().find(|q| q.ring == ring && q.kante == kante);
            let art = wahl.map(|q| q.art.as_str()).unwrap_or("Nicht angegeben");
            let frei = matches!(art, "Frei" | "Freier Rand nahe Last");
            let steck_erforderlich = frei && grenze.is_some_and(|g| gehalt >= g);
            let mut u = vec![];
            let mut pos = BTreeSet::new();
            let mut laengs = [0; 2];
            let mut diagonalen = 0;
            for x in k
                .zusatz
                .iter()
                .filter(|x| x.ring == ring && x.kante == kante)
            {
                let p = x.lokal[0];
                pos.insert(x.pos);
                if x.form == "Steckbügel" {
                    u.push(weg([p[0], p[1]], a, c));
                }
                if x.form == "Gerade" {
                    laengs[usize::from(p[2] > 0.)] += 1;
                }
                if x.form == "Eckdiagonale" {
                    diagonalen += 1;
                }
            }
            u.sort_by(f64::total_cmp);
            let groesste_teilung_mm = u.windows(2).map(|p| p[1] - p[0]).reduce(f64::max);
            if wahl.is_none_or(|q| !belegt(&q.beleg)) {
                e.offen
                    .push(format!("{bez} · Randbedingung und Beleg fehlen."));
            }
            if steck_erforderlich && u.is_empty() {
                e.fehler.push(format!(
                    "{bez} · Erforderliche Eckstabsicherung durch Steckbügel fehlt."
                ));
            }
            if frei && u.len() > 0 && laengs.contains(&0) {
                e.offen.push(format!(
                    "{bez} · Beidseitige Sicherung der Eckstäbe prüfen."
                ));
            }
            if frei
                && wahl.is_some_and(|q| groesste_teilung_mm.is_some_and(|s| s > q.teilung + TOL))
            {
                e.fehler
                    .push(format!("{bez} · Bügelabstand größer als im Randdetail."));
            }
            e.raender.push(Rand {
                ring,
                kante,
                art: art.into(),
                laenge_mm: abs(a, c),
                steckbuegel: u.len(),
                steck_erforderlich,
                positionen: pos.into_iter().collect(),
                laengs,
                diagonalen,
                groesste_teilung_mm,
                soll_teilung_mm: wahl.filter(|_| frei).map(|q| q.teilung),
                as_soll_mm2: wahl.filter(|_| frei).map(|q| q.as_seite),
            });
        }
    }
    for (ring, r) in e.ringe_mm.iter().enumerate().skip(1) {
        let gr = netz::grenze(r);
        let rechteck = r.len() == 4
            && kanten(r).all(|(p, q)| (p[0] - q[0]).abs().min((p[1] - q[1]).abs()) < TOL);
        if !rechteck {
            hinweis(&mut e.offen,format!("Öffnung {ring} · Freie Kontur. Lastumleitung und wirksame Zusatzstäbe entlang der tatsächlichen Ränder gesondert beurteilen."));
        }
        for i in 0..4 {
            let j = i % 2;
            let d = k.lagen[i][0];
            let t = j ^ 1;
            let [lo, hi] = [gr[2 * j], gr[2 * j + 1]];
            let [ul, ur] = [gr[2 * t], gr[2 * t + 1]];
            let mut achsen_mm = vec![];
            for s in e.achsen.iter().filter(|s| s.lage == i) {
                let ziel = k.rand_mm + d / 2.;
                if s.ort() <= ul - ziel + TOL || s.ort() >= ur + ziel - TOL {
                    continue;
                }
                // Ein Ende an der Laibung kennzeichnet die unterbrochene Achse.
                // Beide Reststücke bilden zusammen genau eine solche Achse.
                if kanten(r).any(|(a, b)| {
                    punktabstand(s.a, a, b).min(punktabstand(s.b, a, b)) <= ziel + 1. + TOL
                }) {
                    achsen_mm.push(s.ort());
                }
            }
            sort(&mut achsen_mm);
            let unterbrochen_mm2 = achsen_mm.len() as f64 * as_mm2(d);
            let mut ersatz = [0.; 2];
            let mut pos = BTreeSet::new();
            for st in k
                .zusatz
                .iter()
                .filter(|s| s.form == "Gerade" && s.ring == ring && s.lokal.len() == 2)
            {
                let [a, c] = [st.lokal[0], st.lokal[1]];
                let [u, v] = b.versatz();
                let von = [a[0] - u, a[1] - v];
                let bis = [c[0] - u, c[1] - v];
                let z = if i < 2 {
                    -k.h / 2. + k.lagen[i][2]
                } else {
                    k.h / 2. - k.lagen[i][2]
                };
                if !rechteck
                    || (von[t] - bis[t]).abs() > TOL
                    || von[j].min(bis[j]) > lo - st.lbd + TOL
                    || von[j].max(bis[j]) < hi + st.lbd - TOL
                    || a[2] * z <= 0.
                    || a[2].abs() + TOL < z.abs()
                {
                    continue;
                }
                let seite = if von[t] < ul && ul - von[t] <= k.ersatzbreite {
                    0
                } else if von[t] > ur && von[t] - ur <= k.ersatzbreite {
                    1
                } else {
                    continue;
                };
                ersatz[seite] += as_mm2(st.d);
                pos.insert(st.pos);
            }
            if unterbrochen_mm2 > 0. && ersatz.iter().any(|q| *q + TOL < unterbrochen_mm2 / 2.) {
                let t=format!("Öffnung {ring} · {} · Ersatz der tatsächlich unterbrochenen Achsen je Laibungsseite nach dem gewählten Umlenkmodell nicht vollständig belegt.",typ(i));
                if k.ersatzbreite > 0. && rechteck {
                    e.fehler.push(t)
                } else {
                    e.offen.push(t)
                }
            }
            e.unterbrechungen.push(Ersatz {
                ring,
                lage: i,
                achsen_mm,
                unterbrochen_mm2,
                ersatz_mm2: ersatz,
                positionen: pos.into_iter().collect(),
            });
        }
    }
}
