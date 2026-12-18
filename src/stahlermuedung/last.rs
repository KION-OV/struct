//! Verknüpfung von Betriebsfolgen mit den realen Basisfällen.
//! Jeder Zustand hat einen vollständigen Schnittkraftvektor am selben Ufer.
use super::*;

pub(super) const DE: &str = "DIN EN 1993-1-9:2010-12 + DIN EN 1993-1-9/NA:2010-12";
pub(super) const AT: &str = "ÖNORM EN 1993-1-9:2013-04-01 + ÖNORM B 1993-1-9:2017-03-15";
pub(super) fn quellen(s: &System) -> Value {
    let de = s.norm.as_ref().is_some_and(|n| n.country == "DE");
    json!({
        "eurocode":"EN 1993-1-9:2005 + AC:2009, 3 und Tabelle 3.1, 4 bis 8, Tabellen 8.1 bis 8.6 und Anhang A",
        "text":"https://www.niedersachsen.de/download/80810/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37i.pdf",
        "basis":if de{DE}else{AT},
        "national":if de{"https://www.dinmedia.de/de/norm/din-en-1993-1-9-na/132951096"}else{"https://www.austrian-standards.at/de/shop/onorm-b-1993-1-9-2017-03-15~p2291949"},
        "nationalScope":if de{"NA zu 1.1(2), 2(2), 3(2), 3(7), 5(2) und 8(4). Vorrang von Anwendungsnorm und zugehörigem Inspektionsprogramm prüfen."}
            else{"Ausgabe belegt. Anwendbarkeit und nationale Parameter anhand des österreichischen Volltexts und der Anwendungsnorm projektbezogen prüfen. Keine automatisch gesetzten österreichischen Faktoren."},
    })
}
#[derive(Debug, Serialize)]
pub(super) struct Station {
    pub ufer: &'static str,
    pub element: usize,
    pub x_m: f64,
    pub basis: BTreeMap<String, Kraefte>,
    pub haeufig: BTreeMap<String, Kraefte>,
    pub konstant: Kraefte,
    pub g: Vec<String>,
}
#[derive(Debug, Serialize)]
pub(super) struct Punkt {
    pub phase: usize,
    pub schritt: usize,
    pub name: String,
    pub kraft: Kraefte,
    pub spannung_mpa: Spannung,
}
#[derive(Debug, Serialize)]
pub(super) struct Verlauf {
    pub punkte: Vec<Punkt>,
    pub haeufig: BTreeMap<String, Spannung>,
    pub betrieb_min: Spannung,
    pub betrieb_max: Spannung,
    pub haeufig_min: Spannung,
    pub haeufig_max: Spannung,
}
fn bild_pruefen(n: &Ansatz, b: &Bild) -> R<BTreeMap<String, f64>> {
    if b.name.trim().is_empty() || !bereich(b.dynamik, 1., 100.) {
        return Err(
            "Schritt benennen und dynamischen Beiwert ab 1 für den veränderlichen Anteil belegen."
                .into(),
        );
    }
    let mut aktiv = BTreeMap::new();
    for (name, &f) in &b.anteile {
        let a = n
            .aktionen
            .get(name)
            .ok_or_else(|| format!("{} · Basisfall {name} fehlt.", b.name))?;
        if a.art != Art::Q || !bereich(f, 0., 1e4) {
            return Err(format!("{} · {name} muss ein veränderlicher Basisfall mit nichtnegativem Faktor sein. Für Richtungswechsel einen eigenen Gegenlastfall anlegen.",b.name));
        }
        if f == 0. {
            continue;
        }
        for (k, c) in &n.aktionen {
            if k == name {
                continue;
            }
            let gleich = !a.gruppe.trim().is_empty() && c.gruppe.trim() == a.gruppe.trim();
            let fc = b.anteile.get(k).copied().unwrap_or_default();
            if fc > 0.
                && (a.ausschluss.contains(k)
                    || c.ausschluss.contains(name)
                    || gleich && a.muster == Muster::Alternativ)
            {
                return Err(format!("{} · {name} und {k} schließen sich aus.", b.name));
            }
            if gleich && a.muster == Muster::Zusammen && fc != f {
                return Err(format!(
                    "{} · {name} und {k} gemeinsam mit gleichem Faktor ansetzen.",
                    b.name
                ));
            }
        }
        aktiv.insert(name.clone(), f * b.dynamik);
    }
    Ok(aktiv)
}

pub(super) fn pruefen<'a>(
    p: &Programm,
    s: &'a System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<&'a Ansatz> {
    if run.is_empty() || run != s.bestaetigt {
        return Err("Aktuellen Gebäudestand bestätigen und rechnen.".into());
    }
    let n = s
        .norm
        .as_ref()
        .ok_or("Lastfälle im Gesamtmodell nach EN 1990 einordnen.")?;
    let design = n.bilden(s)?;
    if m.regelstand != hash(&(n, &design, &s.kombinationen))
        || hash(&m.design) != hash(&design)
        || m.faelle.len() != l.faelle.len()
        || m.faelle.iter().collect::<BTreeSet<_>>().len() != m.faelle.len()
        || n.aktionen.keys().any(|k| !m.faelle.contains(k))
        || design.iter().any(|f| !m.faelle.contains(&f.case))
    {
        return Err(
            "Fallliste, Normkombinationen oder FEM-Zuordnung veraltet. Neu rechnen.".into(),
        );
    }
    if m.iteration.is_some()
        || !m.kontakt.is_empty()
        || !m.verhalten.is_empty()
        || l.faelle
            .iter()
            .any(|f| !f.schritte.is_empty() || !bereich(f.fehler, 0., 1e-5) || f.fehler >= 1e-5)
    {
        return Err("Linearer, im Gleichgewicht stehender Gebäudelauf ohne Kontaktwechsel oder Iteration erforderlich.".into());
    }
    if p.land != n.country
        || p.grundlage != if p.land == "DE" { DE } else { AT }
        || !belegt(&p.geltung)
        || !belegt(&p.national)
        || !belegt(&p.ausfuehrung)
    {
        return Err(
            "Passende erste Normgeneration, Land, Projektgeltung und Ausführungsgrundlage belegen."
                .into(),
        );
    }
    if !n.probe && !p.regelabgleich {
        return Err("Nationale Teilsicherheitsbeiwerte, Ausführung und Überwachung anhand der geltenden Anwendungsnorm und des nationalen Volltexts abgleichen.".into());
    }
    if !bereich(p.gamma_ff, 1., 3.)
        || !belegt(&p.einwirkung)
        || !belegt(&p.dynamik)
        || !belegt(&p.betrieb)
        || !p.vollstaendig
        || !bereich(p.jahre, 0.001, 1000.)
        || !(1..=1_000_000_000_000).contains(&p.anzahl)
    {
        return Err("γFf, Betriebsbedingungen, Dynamik, Zeitraum und Anzahl der Programme belegen. Vollständigkeit des Kollektivs prüfen.".into());
    }
    if p.folge.is_empty()
        || p.folge.len() > 128
        || p.folge.iter().map(|f| f.schritte.len()).sum::<usize>() > 4096
    {
        return Err(
            "Ein bis 128 Phasen mit zusammen höchstens 4096 verschiedenen Schritten angeben."
                .into(),
        );
    }
    let mut vorher = None;
    let mut wechsel = false;
    let mut anzahl = 0u128;
    for f in &p.folge {
        if f.name.trim().is_empty()
            || !(1..=1_000_000_000_000).contains(&f.anzahl)
            || f.schritte.is_empty()
        {
            return Err("Jede Phase benennen und mit mindestens einem Schritt sowie einer positiven Wiederholungszahl belegen.".into());
        }
        anzahl += u128::from(f.anzahl) * f.schritte.len() as u128;
        for schritt in &f.schritte {
            let bild = bild_pruefen(n, schritt)?;
            wechsel |= vorher.as_ref().is_some_and(|alt| alt != &bild);
            vorher = Some(bild)
        }
    }
    if !wechsel {
        return Err("Keine veränderliche Betriebseinwirkung. Mindestens zwei unterschiedliche Lastzustände anlegen.".into());
    }
    if anzahl * u128::from(p.anzahl) > 1u128 << 52 {
        return Err(
            "Anzahl der Momentaufnahmen übersteigt den exakt darstellbaren Zählbereich.".into(),
        );
    }
    Ok(n)
}
fn beleg(t: &Körper, x: f64, m: &Netz, l: &Lauf) -> R<stabschnitt::Reihe> {
    if m.querschnitte.get(&t.id) != Some(&t.stabwerte()?)
        || m.material.get(&t.id) != Some(&[t.e_gpa * 1e6, t.nu.ok_or("Querdehnzahl fehlt.")?])
    {
        return Err("Querschnitt oder Werkstoff weicht vom FEM-Modell ab.".into());
    }
    let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
    let len = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt();
    if !bereich(x, 0., len + 1e-10) {
        return Err(format!(
            "x muss auf der Stabachse zwischen 0 und {len:.6} m ab A liegen."
        ));
    }
    let indices = m
        .staebe
        .iter()
        .enumerate()
        .filter_map(|(i, f)| (f.4 == t.id).then_some(i))
        .collect::<Vec<_>>();
    let mut mit_ort = t.clone();
    if x > TOL && x < len - TOL {
        let raster = mit_ort.raster.get_or_insert_with(Default::default);
        raster.stationen.push(x);
        raster.stationen.sort_by(f64::total_cmp);
        raster.stationen.dedup_by(|a, b| (*a - *b).abs() < TOL)
    }
    stabschnitt::auswerten(&mit_ort, m, l, &indices)
}

pub(super) fn stationen(
    t: &Körper, d: &Detail, n: &Ansatz, m: &Netz, l: &Lauf
) -> R<Vec<Station>> {
    let reihe = beleg(t, d.x_m, m, l)?;
    let f0 = reihe.cases.first().ok_or("Schnittkräfte fehlen.")?;
    let mut stationen = vec![];
    for (i, p) in f0.samples.iter().enumerate() {
        if (p.x_m - d.x_m).abs() > TOL
            || matches!(
                (p.side, d.ufer),
                ("left", Ufer::Rechts) | ("right", Ufer::Links)
            )
        {
            continue;
        }
        let mut st = Station {
            ufer: p.side,
            element: p.element_index,
            x_m: p.x_m,
            basis: BTreeMap::new(),
            haeufig: BTreeMap::new(),
            konstant: [0.; 6],
            g: vec![],
        };
        for f in &reihe.cases {
            let w = f
                .samples
                .get(i)
                .ok_or("Abweichendes Stationsraster im Basisfall.")?;
            if w.element_index != p.element_index
                || w.side != p.side
                || w.x_m != p.x_m
                || w.values.iter().any(|&v| !bereich(v, -1e10, 1e10))
            {
                return Err("Ungültige Schnittkräfte oder abweichende Station im Lastfall.".into());
            }
            if let Some(a) = n.aktionen.get(&f.case) {
                if a.art == Art::G {
                    st.konstant = add(st.konstant, w.values, 1.);
                    st.g.push(f.case.clone());
                }
                if matches!(a.art, Art::G | Art::Q) {
                    st.basis.insert(f.case.clone(), w.values);
                }
            }
        }
        for f in m.design.iter().filter(|x| x.kind == "SLS_FREQ") {
            let wirklich = reihe
                .cases
                .iter()
                .find(|c| c.case == f.case)
                .ok_or("Häufige Kombination fehlt.")?
                .samples[i]
                .values;
            let mut direkt = [0.; 6];
            for (name, &faktor) in &f.factors {
                direkt = add(
                    direkt,
                    *st.basis
                        .get(name)
                        .ok_or("SLS_FREQ enthält eine ungültige Einwirkung.")?,
                    faktor,
                );
            }
            if (0..6).any(|j| (direkt[j] - wirklich[j]).abs() > 1e-6 + 1e-7 * wirklich[j].abs()) {
                return Err(format!("{} · Basisfallüberlagerung und FEM-Ergebnis der häufigen Kombination weichen ab.",f.case));
            }
            st.haeufig.insert(f.case.clone(), wirklich);
        }
        if st.haeufig.is_empty() {
            return Err(
                "Häufige Gebrauchslastkombination (SLS_FREQ) für die Bereichsgrenze fehlt.".into(),
            );
        }
        stationen.push(st)
    }
    if stationen.is_empty() || stationen.len() > 2 {
        return Err(
            "Prüfort und Schnittufer sind an dieser Station nicht eindeutig vorhanden.".into(),
        );
    }
    Ok(stationen)
}

fn spanne(werte: impl Iterator<Item = Spannung>) -> (Spannung, Spannung) {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for w in werte {
        for j in 0..2 {
            min[j] = min[j].min(w[j]);
            max[j] = max[j].max(w[j])
        }
    }
    (min, max)
}
pub(super) fn verlauf(p: &Programm, s: &Schnitt, st: &Station) -> R<Verlauf> {
    let spannung = |werte: Kraefte| -> R<Spannung> {
        for &j in &s.ungeprueft {
            if (werte[j] - st.konstant[j]).abs() > 1e-7 {
                let name = ["N", "Vy", "Vz", "Mt", "My", "Mz"][j];
                return Err(format!("Veränderliches {name} am Prüfort. Ein örtliches Übertragungsmodell für alle wirkenden Komponenten belegen."));
            }
        }
        let v: Spannung = std::array::from_fn(|j| s.kf[j] * skalar(werte, s.einfluss[j]));
        if v.iter().any(|&x| !bereich(x, -1e9, 1e9)) {
            return Err("Ungültige Detailspannung. Kraft- und Maßeinheiten prüfen.".into());
        }
        Ok(v)
    };
    let mut punkte = vec![];
    for (phase, f) in p.folge.iter().enumerate() {
        for (schritt, b) in f.schritte.iter().enumerate() {
            let mut kraft = st.konstant;
            for (name, &faktor) in &b.anteile {
                kraft = add(
                    kraft,
                    *st.basis.get(name).ok_or("Basisfall am Prüfort fehlt.")?,
                    faktor * b.dynamik,
                )
            }
            punkte.push(Punkt {
                phase,
                schritt,
                name: b.name.clone(),
                kraft,
                spannung_mpa: spannung(kraft)?,
            })
        }
    }
    let mut haeufig = BTreeMap::new();
    haeufig.insert("G · ohne veränderliche Last".into(), spannung(st.konstant)?);
    for (name, kraft) in &st.haeufig {
        haeufig.insert(name.clone(), spannung(*kraft)?);
    }
    let (haeufig_min, haeufig_max) = spanne(haeufig.values().copied());
    let (betrieb_min, betrieb_max) = spanne(punkte.iter().map(|x| x.spannung_mpa));
    for j in 0..2 {
        if s.klasse[j] == 0
            && (betrieb_max[j] - betrieb_min[j] > TOL || haeufig_max[j] - haeufig_min[j] > TOL)
        {
            let typ = if j == 0 {
                "Normalspannung"
            } else {
                "Schubspannung"
            };
            return Err(format!("Veränderliche {typ} am Rissort ohne zugeordneten Kerbfall. Belegte Klassen und örtliches Modell für beide Wirkungen angeben."));
        }
    }
    Ok(Verlauf {
        punkte,
        haeufig,
        betrieb_min,
        betrieb_max,
        haeufig_min,
        haeufig_max,
    })
}
