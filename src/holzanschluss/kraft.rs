//! Stabendlasten aus dem positiven x-Schnittufer. Umrechnung auf die
//! Wirkung am Hauptholz und Transfer in den Gruppenschwerpunkt.
use super::*;

#[derive(Clone, Debug, Serialize)]
pub(super) struct Last {
    pub fall: String,
    pub kled: Zeit,
    pub beleg: String,
    pub endwerte: Option<[f64; 6]>,
    pub fu_kn: f64,
    pub fv_kn: f64,
    pub m_knm: f64,
    pub zug_kn: f64,
    pub m_ursprung_knm: f64,
    pub sperre: Option<String>,
}
impl Last {
    fn aus_fem(
        v: &Eingabe,
        b: &Bild,
        fall: &str,
        kled: Zeit,
        beleg: String,
        werte: [f64; 6],
    ) -> Self {
        let innen = if v.ende == Ende::A { 1. } else { -1. };
        let (quer, andere, w) = if v.ebene == Ebene::XZ {
            (2, 1, -innen)
        } else {
            (1, 2, innen)
        };
        let endlast = werte.map(|x| -innen * x);
        let fu_kn = innen * endlast[0];
        let fv_kn = endlast[quer];
        let axial = w * endlast[andere];
        let m_ursprung_knm = w * endlast[3 + andere];
        let dx = (b.achse_mm[0] - b.schwerpunkt_mm[0]) * 0.001;
        let dy = (b.achse_mm[1] - b.schwerpunkt_mm[1]) * 0.001;
        let m_knm = m_ursprung_knm + dx * fv_kn - dy * fu_kn;
        let mu = innen * endlast[3] + dy * axial;
        let mv = endlast[3 + quer] - dx * axial;
        let sperre = if mu.abs() > EPS || mv.abs() > EPS {
            Some(format!("Momente außerhalb der ebenen Gruppe · Mu {mu:.5} kNm, Mv {mv:.5} kNm. Räumlichen Kraftpfad gesondert untersuchen."))
        } else if axial.abs() > EPS
            && !(v.stift.art == Mittel::Schraube && v.stift.schraube.zug && axial > 0.)
        {
            Some(format!("Kraft in Stiftachse {axial:.5} kN. Nur zentrischer Schraubenzug zum Kopf in +w ist hier abgedeckt."))
        } else {
            None
        };
        Self {
            fall: fall.into(),
            kled,
            beleg,
            endwerte: Some(werte),
            fu_kn,
            fv_kn,
            m_knm,
            m_ursprung_knm,
            zug_kn: if axial > EPS { axial } else { 0. },
            sperre,
        }
    }
}
pub(super) fn faelle(
    v: &Eingabe,
    t: &Körper,
    b: &Bild,
    fem: Option<(&Netz, &Lauf)>,
    offen: &mut BTreeSet<String>,
) -> R<Vec<Last>> {
    let mut lasten = Vec::new();
    if v.manuell {
        for f in &v.saetze {
            lasten.push(Last {
                fall: f.name.clone(),
                kled: f.kled,
                beleg: f.beleg.clone(),
                endwerte: None,
                fu_kn: f.fu_kn,
                fv_kn: f.fv_kn,
                m_knm: f.m_knm,
                m_ursprung_knm: f.m_knm,
                zug_kn: f.zug_kn,
                sperre: None,
            })
        }
        offen.insert("Manuelle, bereits gewichtete STR-Sätze am Gruppenschwerpunkt · Vollständigkeit mit dem Gesamtmodell abgleichen.".into());
    } else {
        let (m, l) = fem.ok_or("Unter Netz und Lauf das gesamte Tragwerk linear rechnen.")?;
        if m.iteration.is_some()
            || m.faelle.len() != l.faelle.len()
            || l.faelle.iter().any(|a| !a.schritte.is_empty())
        {
            return Err("Für automatische Endkräfte einen linearen Lauf mit klassifizierten STR-Kombinationen wählen.".into());
        }
        let idx = m
            .staebe
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (a.4 == t.id).then_some(i))
            .collect::<Vec<_>>();
        let schnitt = stabschnitt::auswerten(t, m, l, &idx)?;
        for f in &m.design {
            if f.kind != "ULS_STR" {
                if f.kind.starts_with("ULS_") {
                    offen.insert(format!("{} ist gesondert nachzuweisen.", f.kind));
                }
                continue;
            }
            let reihe = schnitt
                .cases
                .iter()
                .find(|k| k.case == f.case)
                .ok_or("Fehlender Schnittgrößensatz.")?;
            let a = match v.ende {
                Ende::A => reihe.samples.first(),
                Ende::B => reihe.samples.last(),
            }
            .ok_or("Stabende fehlt.")?;
            let mut kled = Zeit::Offen;
            let mut namen = Vec::new();
            for (name, &faktor) in &f.factors {
                if faktor == 0. {
                    continue;
                }
                let d = v
                    .dauer
                    .get(name)
                    .ok_or_else(|| format!("{name} · Dauer nicht zugeordnet."))?
                    .kled;
                if d > kled {
                    kled = d;
                    namen.clear();
                }
                if d == kled {
                    namen.push(name.as_str());
                }
            }
            if kled == Zeit::Offen {
                return Err(format!("{} · Keine aktive Grundlast.", f.case));
            }
            lasten.push(Last::aus_fem(
                v,
                b,
                &f.case,
                kled,
                format!("{} · kürzeste Dauer aus {}", f.text(), namen.join(", ")),
                a.values,
            ));
        }
    }
    if lasten.is_empty() {
        return Err("Keine STR-Bemessungssätze verfügbar.".into());
    }
    wechsel(&mut lasten, offen);
    Ok(lasten)
}
fn wechsel(lasten: &mut Vec<Last>, offen: &mut BTreeSet<String>) {
    let relevant = |f: &&Last| f.kled <= Zeit::Mittel && f.sperre.is_none();
    let mut plus = None;
    let mut minus = None;
    for f in lasten.iter().filter(relevant) {
        if f.fu_kn > EPS && plus.as_ref().is_none_or(|a: &&Last| a.fu_kn < f.fu_kn) {
            plus = Some(f)
        }
        if f.fu_kn < -EPS && minus.as_ref().is_none_or(|a: &&Last| a.fu_kn > f.fu_kn) {
            minus = Some(f)
        }
    }
    let (Some(a), Some(b)) = (plus, minus) else {
        return;
    };
    if lasten
        .iter()
        .filter(relevant)
        .all(|f| f.kled == Zeit::Staendig)
    {
        return;
    }
    if lasten
        .iter()
        .filter(relevant)
        .any(|f| f.fv_kn.abs() > EPS || f.m_knm.abs() > EPS || f.zug_kn > EPS)
    {
        offen.insert("Wechselnde Kraftrichtung mit Querkraft oder Moment · Wechselbeanspruchung nach EC5 8.1.5 separat nachweisen.".into());
        return;
    }
    let lang = lasten
        .iter()
        .filter(relevant)
        .filter(|f| f.kled > Zeit::Staendig)
        .map(|a| a.kled)
        .min()
        .unwrap_or(Zeit::Mittel);
    let zusatz = [(a, b), (b, a)].map(|(f, g)| Last {
        fall: format!("Wechsel · {}", f.fall),
        kled: lang,
        beleg: format!("EC5 8.1.5 · {} mit halbem Gegenwert aus {}", f.fall, g.fall),
        endwerte: None,
        fu_kn: f.fu_kn - 0.5 * g.fu_kn,
        fv_kn: 0.,
        m_knm: 0.,
        m_ursprung_knm: 0.,
        zug_kn: 0.,
        sperre: None,
    });
    lasten.extend(zusatz);
}
