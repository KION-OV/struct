//! Auswertung am unveränderten Tragwerksmodell. Nur ausgewählte
//! außergewöhnliche EN-1990-Kombinationen dürfen Brandfälle werden.
use super::*;
use tragwerk::Spitze;

struct Belastung {
    fall: String,
    verteilung: Vec<Segment>,
}
#[derive(Serialize)]
pub(super) struct Fallwert {
    pub fall: String,
    pub formel: String,
    pub ereignisse: Vec<String>,
    pub nachweis: Option<Nachweis>,
}
#[derive(Serialize)]
pub(super) struct Schritt {
    pub profil: Querschnitt,
    pub werte: Option<Kapazitaet>,
    pub fall: Option<usize>,
    pub spitze: Option<Spitze>,
    pub hinweis: Option<String>,
}
#[derive(Serialize)]
pub(super) struct Ergebnis {
    pub stand: String,
    pub parameter: Parameter,
    pub seiten: [Verlauf; 4],
    pub zeitreihe: Vec<Schritt>,
    pub ziel: Vec<Fallwert>,
    pub anschluesse: Vec<Anschlusswert>,
    pub offen: BTreeSet<String>,
    pub gesperrt: BTreeSet<String>,
    pub ueberschritten: BTreeSet<String>,
    pub erste_ueberschreitung_min: Option<f64>,
    pub querschnittsverlust_min: Option<f64>,
    pub spitze: Option<usize>,
}
/// Die vier Abträge nehmen monoton zu. Der erste vollständige Verlust
/// einer Seite ist deshalb auch abseits des Zeitrasters bestimmbar.
fn verlust(t: &Körper, v: &Eingabe, p: &Parameter, seiten: &[Verlauf; 4]) -> Option<f64> {
    let vorhanden = |x| {
        Querschnitt::bei(t, v, p, seiten, x)
            .wirksam_mm
            .iter()
            .all(|&y| y > 0.)
    };
    let (mut l, mut r) = (0., v.dauer_min);
    if vorhanden(r) {
        return None;
    }
    for _ in 0..55 {
        let m = (l + r) * 0.5;
        if vorhanden(m) {
            l = m
        } else {
            r = m
        }
    }
    Some(r)
}
fn zeiten(v: &Eingabe, seiten: &[Verlauf; 4], verlust: Option<f64>) -> Vec<f64> {
    let d = v.dauer_min;
    let dt = v.schritt_s as f64 / 60.;
    let mut t = (0..=(d / dt).floor() as usize)
        .map(|i| i as f64 * dt)
        .collect::<Vec<_>>();
    t.push(d);
    let mut hinzufuegen = |x: f64| {
        if x > EPS && x < d - EPS {
            t.push(x)
        }
    };
    hinzufuegen(20.);
    if let Some(q) = verlust {
        hinzufuegen(q)
    }
    for s in seiten {
        hinzufuegen(s.tch_min);
        hinzufuegen(s.tf_min);
        hinzufuegen(s.ta_min);
    }
    if let Some(x) = v.stabil.ausfall_min {
        hinzufuegen(x - 1e-6);
        hinzufuegen(x)
    }
    t.sort_by(f64::total_cmp);
    t.dedup_by(|a, b| (*a - *b).abs() < EPS);
    if let Some(x) = t.last_mut() {
        *x = d
    }
    t
}

pub(super) fn rechnen(
    v: &Eingabe,
    t: &Körper,
    run: &str,
    s: &System,
    m: &Netz,
    l: &Lauf,
) -> R<Ergebnis> {
    let (p, seiten) = v.pruefen(t, s)?;
    let stand = v.schluessel(run, &t.id);
    if stand != v.bestaetigt || s.bestaetigt != run || run.is_empty() {
        return Err(
            "Holzbrand oder System geändert. Angaben am aktuellen Stand erneut bestätigen.".into(),
        );
    }
    let n = s.norm.as_ref().ok_or("Normgrundlage fehlt.")?;
    if m.design.is_empty()
        || m.iteration.is_some()
        || s.iteration.is_some()
        || m.faelle.len() != l.faelle.len()
        || l.faelle.iter().any(|fall| !fall.schritte.is_empty())
    {
        return Err(
            "Es ist ein linearer Gebäudelauf mit außergewöhnlichen Kombinationen erforderlich."
                .into(),
        );
    }
    let indices = m
        .staebe
        .iter()
        .enumerate()
        .filter_map(|(i, a)| (a.4 == t.id).then_some(i))
        .collect::<Vec<_>>();
    let schnitt = stabschnitt::auswerten(t, m, l, &indices)?;
    let mut lasten = Vec::new();
    let mut ziel = Vec::new();
    let mut anschluesse = Vec::new();
    let mut enthalten = BTreeSet::new();
    let mut wind = BTreeSet::new();
    let mut gesperrt = BTreeSet::new();
    let mut offen = BTreeSet::new();
    let mut ueberschritten = BTreeSet::new();
    if n.probe {
        offen.insert("Synthetische Einwirkungen. Keine Projektgeltung.".into());
    }
    if v.land == "AT" {
        offen.insert("Österreichische Anwendung und Projektparameter sind anhand der geltenden Normfassung zu prüfen.".into());
    }
    if v.anschluesse.len() != 2 {
        offen.insert(
            "Feuerwiderstand nicht erfasster Verbindungen und Auflager separat prüfen.".into(),
        );
    }
    if !s.kombinationen.is_empty() {
        offen.insert("Freie Kombinationen sind separat zu prüfen.".into());
    }
    if v.verfahren == Verfahren::Eigenschaften {
        offen.insert("Rechteckquerschnitt · Schub aus Querkräften nach 4.3.1(2) vernachlässigt. Für Torsion ist ein eigener Nachweis erforderlich.".into());
    }
    if v.seiten.iter().any(|u| u.art == Beflammung::Geschuetzt) {
        offen.insert("Befestigung, Eckausbildung, Fugen und tatsächliches Abfallen der Bekleidung anhand des Systemnachweises prüfen.".into());
    }
    for f in &m.design {
        if f.kind != "ULS_ACC" || !v.brand.iter().any(|x| f.factors.get(x) == Some(&1.)) {
            continue;
        }
        let mut ereignisse = Vec::new();
        let mut mechanisch = false;
        for (name, &k) in &f.factors {
            if k == 0. {
                continue;
            }
            let art = n
                .aktionen
                .get(name)
                .ok_or("Kombinationsgrundlage stimmt nicht mit dem Modell überein.")?
                .art;
            if art == Art::Ad {
                if !v.brand.contains(name) || k != 1. {
                    return Err(format!("{} · Die aktive Ad-Gruppe enthält weitere Ereignisse. Bestandteile des Brandszenarios gemeinsam prüfen.",f.case));
                }
                enthalten.insert(name.clone());
                ereignisse.push(name.clone());
            } else if matches!(art, Art::G | Art::Q) {
                mechanisch = true
            }
        }
        if !mechanisch {
            return Err(format!(
                "{} · Mechanische G/Q-Einwirkung im Brandfall fehlt.",
                f.case
            ));
        }
        if let Some(name) = &f.leading {
            if let Some(a) = n.aktionen.get(name) {
                if v.q.get(name) == Some(&QArt::Wind) {
                    for event in &ereignisse {
                        wind.insert((
                            event.clone(),
                            if a.gruppe.is_empty() {
                                name.clone()
                            } else {
                                a.gruppe.clone()
                            },
                        ));
                    }
                }
            }
        }
        let fall = schnitt
            .cases
            .iter()
            .find(|k| k.case == f.case)
            .ok_or("Zuordnung der Brandkombination zum Stab fehlt.")?;
        let verteilung = Segment::aus_fem(fall)?;
        for a in &v.anschluesse {
            let wert = a.werten(&p, v.dauer_min, &f.case, &verteilung)?;
            for e in &wert.sperren {
                gesperrt.insert(format!("{} · Anschluss {:?} · {e}", f.case, a.ende));
            }
            for e in &wert.verletzungen {
                ueberschritten.insert(format!("{} · Anschluss {:?} · {e}", f.case, a.ende));
            }
            anschluesse.push(wert)
        }
        if lasten.iter().any(|k: &Belastung| k.fall == f.case) {
            return Err("Mehrdeutige Bezeichnung einer Brandkombination.".into());
        }
        lasten.push(Belastung {
            fall: f.case.clone(),
            verteilung,
        });
        ziel.push(Fallwert {
            fall: f.case.clone(),
            formel: f.text(),
            ereignisse,
            nachweis: None,
        })
    }
    if lasten.is_empty() || v.brand != enthalten {
        return Err("Zu jedem gewählten Brandereignis wird eine ULS_ACC-Kombination im aktuellen FEM-Lauf benötigt.".into());
    }
    if v.land == "DE" {
        for event in &v.brand {
            for (id, art) in &v.q {
                if *art != QArt::Wind {
                    continue;
                }
                let a = &n.aktionen[id];
                let key = if a.gruppe.is_empty() { id } else { &a.gruppe };
                if !wind.contains(&(event.clone(), key.clone())) {
                    gesperrt.insert(format!("{event} · Kein führender Wind aus Gruppe {key} im Brandfall. Einwirkungsausschluss und ψ₁ prüfen."));
                }
            }
        }
    }
    let mut erste_ueberschreitung_min = None;
    let mut spitze = None;
    let mut maximal = -1.;
    let mut zeitreihe = Vec::new();
    let nach_20 = Querschnitt::bei(t, v, &p, &seiten, 20.);
    let querschnittsverlust_min = verlust(t, v, &p, &seiten);
    for zeit in zeiten(v, &seiten, querschnittsverlust_min) {
        let profil = Querschnitt::bei(t, v, &p, &seiten, zeit);
        let mut schritt = Schritt {
            profil,
            werte: None,
            fall: None,
            spitze: None,
            hinweis: None,
        };
        let c = match Kapazitaet::aus(v, &p, &schritt.profil, &nach_20) {
            Ok(c) => c,
            Err(e) => {
                if !schritt.profil.vorhanden() {
                    erste_ueberschreitung_min.get_or_insert(zeit);
                    ueberschritten.insert(e.clone());
                } else {
                    gesperrt.insert(e.clone());
                }
                schritt.hinweis = Some(e);
                zeitreihe.push(schritt);
                continue;
            }
        };
        for (index, last) in lasten.iter().enumerate() {
            let nw = Nachweis::neu(v, &p, &schritt.profil, &c, &last.verteilung);
            for &e in &nw.sperren {
                gesperrt.insert(format!("{} · {e}", last.fall));
            }
            let wert = nw.spitze().ok_or("Leer ausgefallener Stabnachweis.")?;
            if !wert.eta.is_finite() {
                return Err(format!(
                    "{} · Nicht endliche Ausnutzung des Restquerschnitts.",
                    last.fall
                ));
            }
            if schritt.spitze.as_ref().is_none_or(|x| x.eta < wert.eta) {
                schritt.spitze = Some(wert.clone());
                schritt.fall = Some(index);
            }
            if wert.eta > maximal {
                maximal = wert.eta;
                spitze = Some(zeitreihe.len())
            }
            if wert.eta > 1. {
                erste_ueberschreitung_min.get_or_insert(zeit);
                ueberschritten.insert(format!("{} · {}", last.fall, wert.regel));
            }
            if zeit == v.dauer_min {
                ziel[index].nachweis = Some(nw);
            }
        }
        schritt.werte = Some(c);
        zeitreihe.push(schritt);
    }
    if maximal <= EPS {
        offen.insert(
            "Keine maßgebende mechanische Beanspruchung am Holzstab. Lastpfad und Auflager prüfen."
                .into(),
        );
    }
    if !gesperrt.is_empty() || zeitreihe.last().is_none_or(|x| x.werte.is_none()) {
        spitze = None
    }
    Ok(Ergebnis {
        stand,
        parameter: p,
        seiten,
        zeitreihe,
        ziel,
        anschluesse,
        offen,
        gesperrt,
        ueberschritten,
        erste_ueberschreitung_min,
        querschnittsverlust_min,
        spitze,
    })
}
