//! Zuordnung zum Gesamtmodell. Die Freigabe eines veralteten
//! Profil- oder Laststands wird weder aus alten Resultaten noch aus
//! der bloßen Übereinstimmung der Stabkennung abgeleitet.
use super::*;

#[derive(Debug, Serialize)]
pub(super) struct Bezug {
    pub id: String,
    pub run: String,
    pub land: String,
    pub region: String,
    pub probe: bool,
    pub material: String,
    pub profil: Profil,
    pub steifigkeit: [f64; 5],
    pub laenge_m: f64,
    pub elemente: Vec<usize>,
    pub eingabehash: String,
    pub schnitthash: String,
    pub gzg_hash: String,
    pub gzt: usize,
    pub gzg: usize,
}
#[derive(Debug, Serialize)]
pub(super) struct Ergebnis {
    pub bezug: Bezug,
    pub geometrie: Geometrie,
    pub wirksam: Breiten,
    pub stabilitaet: Stabilitaet,
    pub widerstand: schnitt::Widerstand,
    pub tragfaehigkeit: Vec<schnitt::Nachweis>,
    pub gebrauch: Vec<gebrauch::Nachweis>,
    pub steifigkeiten: BTreeMap<String, gebrauch::Reduktion>,
    pub iterationen: usize,
    pub gzt_index: usize,
    pub gzg_index: Option<usize>,
    pub eta: f64,
    pub fall: String,
    pub kriterium: &'static str,
    pub offen: BTreeSet<String>,
    pub unvollstaendig: BTreeSet<String>,
}
pub(super) fn indizes(t: &Körper, m: &Netz) -> Vec<usize> {
    m.staebe
        .iter()
        .enumerate()
        .filter_map(|(i, f)| (f.4 == t.id).then_some(i))
        .collect()
}
pub(super) fn ids(e: &Eingabe, s: &System) -> BTreeSet<String> {
    s.teile
        .iter()
        .filter(|t| t.kaltprofil.is_some() && t.rolle == Rolle::Tragend)
        .map(|t| t.id.clone())
        .chain(e.staebe.keys().cloned())
        .collect()
}
pub(super) fn profil(t: &Körper, v: &Stab, n: &National) -> R<Geometrie> {
    if t.flaeche
        || t.bogen.is_some()
        || t.rolle != Rolle::Tragend
        || t.stahlprofil.is_some()
        || t.beton_gurt.is_some()
        || t.planpunkt.is_some()
        || t.verhalten.is_some()
        || t.punkte.is_none()
        || t.versatz.is_none()
        || t.material.trim().is_empty()
    {
        return Err("Geraden, tragenden Stahlstab mit eindeutigem Kaltprofil ohne Stahlbeton- oder weitere Profilzuordnung wählen.".into());
    }
    let p = t
        .kaltprofil
        .as_ref()
        .ok_or("Am Stab fehlt die U- oder C-Geometrie. Im Bauteil ein Kaltprofil anlegen.")?;
    let g = p.geometrie(t.b, t.h)?;
    if !beleg(&p.quelle)
        || !gueltig(g.t_cor, n.t_min_mm, n.t_max_mm)
        || g.r > 0.04 * g.t * E / v.fy_mpa
    {
        return Err("Profilblatt, Kerndickenbereich und Radius nach 3.2.4 und 5.1(6) prüfen. Gegebenenfalls Versuche erforderlich.".into());
    }
    if (t.e_gpa * 1000. - E).abs() > 1e-5
        || t.nu.is_none_or(|x| !x.is_finite() || (x - NU).abs() > EPS)
        || t.g_gpa
            .is_some_and(|x| !x.is_finite() || (x * 1000. - G).abs() > 1e-3 * G)
    {
        return Err("Kaltprofil mit E = 210 GPa, ν = 0,3 und dazu passendem isotropem Schubmodul modellieren.".into());
    }
    if !gueltig(v.fy_mpa, 140., 460.)
        || !gueltig(v.fu_mpa, v.fy_mpa, 900.)
        || v.stahl.trim().is_empty()
        || !beleg(&v.werkstoff)
        || !v.unverstaerkt
        || !v.ohne_loch
        || !beleg(&v.ausfuehrung)
    {
        return Err("Werkstoff, Grundstreckgrenze fyb, fu, Duktilität und Ausführung nachweisen. Nur volle, ungelochte Profile ohne Zwischensteifen.".into());
    }
    Ok(g)
}

pub(super) fn rotation(t: &Körper, m: &Netz, f: &fem::Fall, indizes: &[usize]) -> R<Ort> {
    let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
    let ex = stabschnitt::achsen(crate::system::minus(b, a))[0];
    let (a, b) = (
        indizes.first().ok_or("Stabanfang fehlt.")?,
        indizes.last().ok_or("Stabende fehlt.")?,
    );
    let ort = |i: usize| {
        f.drehung
            .get(i)
            .map(|p| crate::polygon::dot(*p, ex))
            .ok_or_else(|| "Knotendrehung des Stabes fehlt.".to_string())
    };
    Ok([ort(m.staebe[*a].0)?, ort(m.staebe[*b].1)?])
}
pub(super) fn laststand(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> R<()> {
    if run.is_empty() || s.bestaetigt != run {
        return Err("Modellstand bestätigen und den Gebäudelauf erneuern.".into());
    }
    let n = s
        .norm
        .as_ref()
        .ok_or("Einwirkungen und Klassifikation nach EN 1990 fehlen.")?;
    e.national.pruefen(&n.country, n.probe)?;
    let design = n.bilden(s)?;
    if m.regelstand != hash(&(n, &design, &s.kombinationen))
        || hash(&m.design) != hash(&design)
        || m.faelle.len() != l.faelle.len()
        || m.faelle.iter().collect::<BTreeSet<_>>().len() != m.faelle.len()
        || design.iter().any(|d| !m.faelle.contains(&d.case))
        || n.aktionen.keys().any(|k| !m.faelle.contains(k))
    {
        return Err("Basisfälle, Regelstand oder Kombinationen weichen vom Gebäudelauf ab.".into());
    }
    if m.iteration.is_some()
        || !m.kontakt.is_empty()
        || !m.verhalten.is_empty()
        || l.faelle
            .iter()
            .any(|f| !f.schritte.is_empty() || !gueltig(f.fehler, 0., 1e-5))
    {
        return Err(
            "Linearer, im Gleichgewicht stehender Gebäudelauf ohne Kontaktwechsel erforderlich."
                .into(),
        );
    }
    if !design.iter().any(|d| d.kind == "ULS_STR")
        || !design.iter().any(|d| gebrauch::NAMEN.contains(&d.kind))
    {
        return Err(
            "Klassifizierte STR- und Gebrauchslastkombinationen im Gesamtmodell fehlen.".into(),
        );
    }
    Ok(())
}
pub(super) fn pruefen(
    e: &Eingabe,
    t: &Körper,
    v: &Stab,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Bezug> {
    laststand(e, s, run, m, l)?;
    let n = s.norm.as_ref().ok_or("Nationale Zuordnung fehlt.")?;
    let g = profil(t, v, &e.national)?;
    let q = t.stabwerte()?;
    if m.material.get(&t.id) != Some(&[t.e_gpa * 1e6, NU])
        || m.querschnitte.get(&t.id) != Some(&q)
        || q[..4] != g.fem
    {
        return Err(
            "Die tatsächlichen Querschnittswerte oder das Material fehlen im Gebäudelauf.".into(),
        );
    }
    if !beleg(&v.lastweg)
        || !beleg(&v.schnittstelle)
        || !beleg(&v.nutzung)
        || !v.gzg.iter().any(|g| g.aktiv)
        || v.gzg.iter().filter(|d| d.aktiv).any(|g| {
            let min = if g.relativ { 1. } else { 1e-5 };
            !gueltig(g.y, min, 1e6) || !gueltig(g.z, min, 1e6) || !gueltig(g.drill_mrad, 1e-5, 500.)
        })
    {
        return Err("Lastweg, Stabanschlüsse und mindestens eine GZG-Familie mit positiven Projektgrenzen und Fundstelle belegen.".into());
    }
    let elemente = indizes(t, m);
    let f = stabschnitt::auswerten(t, m, l, &elemente)?;
    let laenge_m = f
        .cases
        .first()
        .and_then(|a| a.samples.last())
        .ok_or("Keine eindeutigen Stabschnittkräfte.")?
        .x_m;
    let mut gzt = 0;
    let mut gzg = 0;
    for (i, c) in f.cases.iter().enumerate() {
        let art = m.familie(i);
        if art == "ULS_STR" {
            gzt += 1
        } else if gebrauch::NAMEN.contains(&art) {
            gzg += 1
        } else {
            continue;
        }
        let kombi = m
            .design
            .iter()
            .find(|f| f.case == c.case)
            .ok_or("FEM-Fall ohne Normkombination.")?;
        let basis = kombi
            .factors
            .iter()
            .map(|(name, &a)| {
                f.cases
                    .iter()
                    .find(|b| b.case == *name)
                    .map(|b| (b, a))
                    .ok_or_else(|| format!("{name} · Basisfall fehlt."))
            })
            .collect::<R<Vec<_>>>()?;
        for (j, p) in c.samples.iter().enumerate() {
            let mut sum = [0.; 6];
            for &(b, faktor) in &basis {
                let x = b
                    .samples
                    .get(j)
                    .ok_or("Unvollständiges Schnittufer im Basisfall.")?;
                if x.side != p.side || x.x_m != p.x_m || x.element_index != p.element_index {
                    return Err("Schnittufer oder Stationen weichen zwischen Lastfällen ab.".into());
                }
                for k in 0..6 {
                    sum[k] += faktor * x.values[k]
                }
            }
            if (0..6).any(|k| {
                !sum[k].is_finite()
                    || !gueltig(p.values[k], -1e10, 1e10)
                    || (sum[k] - p.values[k]).abs() > 2e-6 + 1e-7 * p.values[k].abs()
            }) {
                return Err(format!(
                    "{} · Gleichzeitige Kräfte passen nicht zur Basisfallüberlagerung.",
                    c.case
                ));
            }
        }
    }
    for (i, z) in v.lager.iter().enumerate() {
        if !gueltig(z.x_m, 0., laenge_m + EPS)
            || v.lager[..i].iter().any(|a| (a.x_m - z.x_m).abs() < 1e-6)
        {
            return Err(
                "Lasteinleitungen innerhalb des Stabes und je Ort nur einmal zuordnen.".into(),
            );
        }
    }
    let beteiligte = e
        .staebe
        .iter()
        .map(|(id, k)| (id, k.fy_mpa, k.fu_mpa, &k.werkstoff))
        .collect::<Vec<_>>();
    Ok(Bezug {
        id: t.id.clone(),
        run: run.into(),
        land: n.country.clone(),
        region: n.region.clone(),
        probe: n.probe,
        material: t.material.clone(),
        profil: t.kaltprofil.clone().unwrap(),
        steifigkeit: q,
        laenge_m,
        elemente,
        eingabehash: hash(&(s, t, &m.design, &m.faelle, &m.lasten, &m.punkte, &m.staebe)),
        schnitthash: hash(&f.cases),
        gzg_hash: hash(&beteiligte),
        gzt,
        gzg,
    })
}
pub(super) fn lastorte(t: &Körper, m: &Netz, l: &Lauf) -> R<Vec<(f64, f64)>> {
    let f = stabschnitt::auswerten(t, m, l, &indizes(t, m))?;
    let mut lasten: Vec<(f64, f64)> = vec![];
    for (i, c) in f.cases.iter().enumerate() {
        if m.familie(i) != "ULS_STR" {
            continue;
        }
        for (x, kraft, _) in schnitt::kraefte(c)? {
            if let Some(w) = lasten.iter_mut().find(|w| (w.0 - x).abs() < 1e-6) {
                w.1 = w.1.max(kraft.abs())
            } else {
                lasten.push((x, kraft.abs()))
            }
        }
    }
    lasten.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(lasten)
}

pub(super) fn rechnen(
    e: &Eingabe,
    t: &Körper,
    v: &Stab,
    b: Bezug,
    m: &Netz,
    l: &Lauf,
    global: &R<gebrauch::Global>,
) -> R<Ergebnis> {
    if v.bestaetigt.is_empty() || v.bestaetigt != v.stand(&e.national, &b) {
        return Err(
            "Profil, Lasten, Steifigkeiten oder Eingaben für diesen Gebäudestand nicht bestätigt."
                .into(),
        );
    }
    let g = profil(t, v, &e.national)?;
    let w = Breiten::neu(&g, v.fy_mpa)?;
    let k = Stabilitaet::neu(&g, &w, v, &e.national)?;
    let r = schnitt::Widerstand::neu(&g, &w, v, &e.national)?;
    let daten = schnitt::Daten {
        g: &g,
        w: &w,
        r: &r,
        k: &k,
        v,
        n: &e.national,
    };
    let f = stabschnitt::auswerten(t, m, l, &b.elemente)?;
    let mut offen = BTreeSet::new();
    let mut unvollstaendig = BTreeSet::new();
    if b.probe {
        offen.insert(
            "Synthetische Rechenkontrolle. Keine Projektgeltung oder nationale Freigabe.".into(),
        );
    }
    if b.land == "AT" {
        offen.insert("Österreichische Festlegungen einschließlich Werkstoff, Kerndicken und Teilsicherheitsbeiwerten anhand der angegebenen Volltextstellen prüfen.".into());
    }
    offen.insert("Anschlüsse, Halterungen, Toleranzen, Korrosionsschutz, Werkstoff und tatsächliche Lastangriffslinie fachlich prüfen. Keine Bemessung der Verbindungsmittel oder der Dachhaut.".into());
    offen.insert("Der Gesamtmodellstab besitzt sechs Freiheitsgrade je Knoten. Die Wölbkrafttorsion wird ergänzend am Einzelstab untersucht. Kopplung mit Querträgern und Zwischenhalterungen gesondert beurteilen.".into());
    let mut tragfaehigkeit = vec![];
    for (i, c) in f.cases.iter().enumerate() {
        if m.familie(i) != "ULS_STR" {
            continue;
        }
        let dreh = rotation(t, m, &l.faelle[i], &b.elemente)?;
        let z = daten
            .fall(c, dreh, &mut offen)
            .map_err(|x| format!("{} · {x}", c.case))?;
        tragfaehigkeit.push(z)
    }
    if offen.iter().any(|x| x.starts_with("Zweiachsige")) {
        unvollstaendig.insert("Zweiachsige Stabilität gesondert nachweisen.".into());
    }
    if offen
        .iter()
        .any(|x| x.starts_with("Querkräfte in Flanschrichtung"))
    {
        unvollstaendig.insert(
            "Stabilität und örtliche Einleitung der schwachen Querlastkomponente ergänzen.".into(),
        );
    }
    if w.my
        .iter()
        .chain(&w.mz)
        .flat_map(|x| &x.teile)
        .any(|p| p.psi != p.psi_ansatz)
    {
        offen.insert("Bei stärkerem Zuggradienten wurde die Druckzone bis an die Grenze der Beulwerttabelle vergrößert. Die tatsächlichen und verwendeten Spannungsverhältnisse sind ausgewiesen.".into());
    }
    let mut steifigkeiten = BTreeMap::new();
    let mut iterationen = 0;
    let gebrauch = match global {
        Err(x) => {
            unvollstaendig.insert(format!("GZG offen · {x}"));
            vec![]
        }
        Ok(ges) => {
            steifigkeiten = ges.werte.clone();
            iterationen = ges.schritte;
            match ges.auswerten(t, v, &e.national, &g, &b.elemente) {
                Ok(result) => result,
                Err(x) => {
                    unvollstaendig.insert(format!("GZG offen · {x}"));
                    vec![]
                }
            }
        }
    };
    if v.gzg.iter().any(|z| !z.aktiv) {
        offen.insert(
            "Mindestens eine GZG-Familie ist ohne Grenzwert. Auswahl und Projektgrundlage prüfen."
                .into(),
        );
    }
    if gebrauch.iter().any(|a| a.sigma_gr_mpa > v.fy_mpa + EPS) {
        unvollstaendig.insert(
            "Druckspannung im GZG über fyb. Interpolation nach Gleichung 7.1 nicht anwendbar."
                .into(),
        );
    }
    let gzt_index = (0..tragfaehigkeit.len())
        .max_by(|&i, &j| tragfaehigkeit[i].eta.total_cmp(&tragfaehigkeit[j].eta))
        .ok_or("Kein auswertbarer STR-Fall.")?;
    let z = &tragfaehigkeit[gzt_index];
    let (mut eta, mut fall, mut kriterium) = (z.eta, z.fall.clone(), z.kriterium);
    let gzg_index = (0..gebrauch.len())
        .filter(|&i| gebrauch[i].aktiv)
        .max_by(|&i, &j| {
            gebrauch[i]
                .eta
                .unwrap()
                .total_cmp(&gebrauch[j].eta.unwrap())
        });
    if let Some(i) = gzg_index {
        let d = &gebrauch[i];
        if d.eta.unwrap() > eta {
            eta = d.eta.unwrap();
            fall = d.fall.clone();
            kriterium = d.grenzen[d.massgebend.unwrap()].kriterium
        }
    }
    Ok(Ergebnis {
        bezug: b,
        geometrie: g,
        wirksam: w,
        stabilitaet: k,
        widerstand: r,
        tragfaehigkeit,
        gebrauch,
        steifigkeiten,
        iterationen,
        gzt_index,
        gzg_index,
        eta,
        fall,
        kriterium,
        offen,
        unvollstaendig,
    })
}

pub(super) fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let mut mitglieder = vec![];
    let mut gemeinsam = None;
    let mut fehler = 0usize;
    let mut teile = 0usize;
    let mut ueber = 0usize;
    for id in ids(e, s) {
        let mut eintrag = json!({"memberId":id,"input":e.staebe.get(&id),"designApproved":false});
        let mut einzel = || -> R<Ergebnis> {
            let v = e
                .staebe
                .get(&id)
                .ok_or("Kaltprofil im Modell ohne Bemessungszuordnung.")?;
            let t = s
                .teile
                .iter()
                .find(|t| t.id == id)
                .ok_or("Zugeordneter Stab fehlt im Modell.")?;
            let b = pruefen(e, t, v, s, run, m, l)?;
            if v.bestaetigt != v.stand(&e.national, &b) {
                return Err(
                    "Eingaben oder Rechenlauf geändert. Zuordnung für diesen Stand erneut prüfen."
                        .into(),
                );
            }
            let global = gemeinsam.get_or_insert_with(|| gebrauch::system(e, s, m, l));
            rechnen(e, t, v, b, m, l, global)
        };
        match einzel() {
            Ok(r) => {
                if r.eta > 1. {
                    ueber += 1;
                }
                if r.unvollstaendig.is_empty() {
                    eintrag["utilization"] = json!(r.eta);
                } else {
                    teile += 1;
                    eintrag["additionalCheck"] = json!(r.unvollstaendig);
                    eintrag["partialUtilization"] = json!(r.eta)
                }
                eintrag["governingCase"] = json!(r.fall);
                eintrag["governingCriterion"] = json!(r.kriterium);
                eintrag["result"] = json!(r);
            }
            Err(x) => {
                fehler += 1;
                eintrag["blocked"] = json!(x);
            }
        }
        mitglieder.push(eintrag)
    }
    json!({"schema":SCHEMA,"run":run,"method":TITEL,"scope":UMFANG,"axes":ACHSEN,"national":e.national,
        "coverage":{"assigned":mitglieder.len(),"calculated":mitglieder.len()-fehler,"blockedCount":fehler,"partialCount":teile,"exceededCount":ueber},
        "members":mitglieder,"sources":quellen(),"review":"Offen","designApproved":false})
}
