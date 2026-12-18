use super::*;
use geometrie::{dachfelder, laenge, mitte, nah};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Daten {
    pub beleg: String,
    pub zone: String,
    pub sk: Option<f64>,
    pub ce: Option<f64>,
    pub ct: Option<f64>,
    pub faktoren: Faktoren,
    pub daecher: BTreeMap<String, Form>,
    pub sprung: BTreeMap<String, Drift>,
    pub aussergewoehnlich: bool,
    pub cesl: Option<f64>,
    pub haeufig: Option<bool>,
    pub behoerde: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Form {
    pub halt: bool,
    pub mu: Option<f64>,
    pub asym: Option<f64>,
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Drift {
    pub wichte: Option<f64>,
    pub gleiten: Option<f64>,
    pub alpin: bool,
    pub spitze: Option<f64>,
    pub laenge: Option<f64>,
    pub beleg: String,
}
#[derive(Clone, Debug)]
pub(super) struct Sprung {
    pub oben: usize,
    pub unten: usize,
    pub a: usize,
    pub linie: f64,
    pub sign: f64,
    pub bereich: XY,
    pub h: f64,
    pub b1: f64,
    pub b2: f64,
    pub neigung: f64,
}
impl Sprung {
    pub fn kennung(&self, e: &Eingabe) -> String {
        format!("{} → {}", e.daecher[self.oben].id, e.daecher[self.unten].id)
    }
    fn abstand(&self, p: f64) -> f64 {
        (p - self.linie) * self.sign
    }
    fn trifft(&self, p: XY) -> bool {
        let y = p[1 - self.a];
        y > self.bereich[0] && y < self.bereich[1] && self.abstand(p[self.a]) >= -EPS
    }
}
pub(super) fn spruenge(e: &Eingabe, h: &Haus) -> R<Vec<Sprung>> {
    let mut out = vec![];
    let mut benutzt = BTreeSet::new();
    for (i, u) in h.schnitt.iter().enumerate() {
        for (j, v) in h.schnitt.iter().enumerate() {
            if i == j || u.z < v.z - EPS {
                continue;
            }
            for (ui, a) in u.kanten.iter().enumerate() {
                for (vi, b) in v.kanten.iter().enumerate() {
                    if a.a != b.a || !nah(a.ort_fest, b.ort_fest) {
                        continue;
                    }
                    let bereich = [a.u[0].max(b.u[0]), a.u[1].min(b.u[1])];
                    if laenge(bereich) <= EPS {
                        continue;
                    }
                    let k = 1 - a.a;
                    let sign = u.normal(ui)[k];
                    fordern(
                        sign * v.normal(vi)[k] < -0.5,
                        "Wandnormalen am Dachanschluss prüfen.",
                    )?;
                    let oben = &e.daecher[i];
                    let unten = &e.daecher[j];
                    let sn = |x: f64| oben.hoehe(a.ort(x)) - unten.hoehe(a.ort(x));
                    let h = sn(mitte(bereich));
                    fordern(h>EPS&&nah(h,sn(bereich[0]))&&nah(h,sn(bereich[1]))
                && unten.form==Typ::Flach && (!oben.form.sattel()||oben.form.achse()==k),
                "Höhensprung braucht eine horizontale Anschlusslinie und ein flaches unteres Dach.")?;
                    fordern(benutzt.insert(j),"Mehrere Sprünge an einem Dach. Überlagerung projektspezifisch untersuchen.")?;
                    let b2 = unten.groesse(k);
                    let linie = a.ort_fest;
                    fordern(
                        nah(unten.mass(k)[usize::from(sign < 0.)], linie),
                        "Unteres Dach muss an der Achse der höheren Wand beginnen.",
                    )?;
                    let b1 = oben.groesse(k);
                    let neigung = if oben.form.achse() == k
                        && oben.gefaelle(a.ort(mitte(bereich))) * sign < 0.
                    {
                        oben.alpha.abs()
                    } else {
                        0.
                    };
                    out.push(Sprung {
                        oben: i,
                        unten: j,
                        a: k,
                        linie,
                        sign,
                        bereich,
                        h,
                        b1,
                        b2,
                        neigung,
                    });
                }
            }
        }
    }
    Ok(out)
}

fn standort(e: &Eingabe, w: &Daten) -> R<(f64, f64, f64)> {
    beleg(
        &w.beleg,
        &e.land,
        "Schneelastkarte, örtliche Vorgaben und Geltung",
    )?;
    let de = e.land == "DE";
    let _ = zahl(
        e.hoehe,
        "Standorthöhe [m] für den normalen Anwendungsbereich",
        -500.,
        1500.,
    )?;
    fordern(
        w.zone.is_empty() || de && w.sk.is_none(),
        "Schneezone nur DE. Entweder Zonenformel oder belegtes sk verwenden.",
    )?;
    let sk = Schnee {
        ort: e.ort.clone(),
        hoehe: e.hoehe,
        zone: w.zone.clone(),
        sk: w.sk.unwrap_or_default(),
        ..Default::default()
    }
    .boden(&e.land)?;
    let (ce, ct) = if de {
        fordern(
            w.ce.is_none() && w.ct.is_none(),
            "DE-Regelfall mit Ce = Ct = 1. Sonderregelung separat belegen.",
        )?;
        (1., 1.)
    } else {
        (
            positiv(w.ce, "Ce nach ÖNORM")?,
            positiv(w.ct, "Ct nach ÖNORM")?,
        )
    };
    if w.aussergewoehnlich {
        fordern(
            de && w.haeufig.is_some(),
            "Außergewöhnlicher Schnee nur DE mit belegter Begleitregel nach 6.11b.",
        )?;
        zahl(w.cesl, "Cesl", 1., 100.)?;
        beleg(
            &w.behoerde,
            &e.land,
            "Örtliche Festlegung für außergewöhnlichen Schnee",
        )?;
    }
    Ok((sk, ce, ct))
}

pub(super) fn bilder(e: &Eingabe, h: &Haus, w: &Daten) -> R<Vec<Bild>> {
    let (sk, ce, ct) = standort(e, w)?;
    let de = e.land == "DE";
    let jumps = spruenge(e, h)?;
    let mut asym = vec![];
    let mut formen = vec![];
    for (i, d) in e.daecher.iter().enumerate() {
        let f = w
            .daecher
            .get(&d.id)
            .ok_or_else(|| format!("{} · Schneeansatz ergänzen.", d.name))?;
        beleg(
            &f.beleg,
            &e.land,
            "Dachform, Gleitbehinderung und Laststellungen",
        )?;
        fordern(
            !de || f.mu.is_none() && f.asym.is_none(),
            "Formbeiwerte des deutschen Regelfalls nicht überschreiben.",
        )?;
        let mu = Schnee {
            dach: if d.form.pult() {
                "Pult"
            } else if d.form.sattel() {
                "Sattel"
            } else {
                "Flach"
            }
            .into(),
            halt: f.halt,
            kleinste_seite: d.groesse(0).min(d.groesse(1)),
            mu: f.mu,
            stellung: "Gleichmäßig".into(),
            ..Default::default()
        }
        .form(&e.land, d.alpha.abs())?;
        let reduktion = if d.form.sattel() {
            asym.push(i);
            if de {
                0.5
            } else {
                zahl(
                    f.asym,
                    "Faktor der entlasteten Dachseite nach ÖNORM",
                    0.,
                    1.,
                )?
            }
        } else {
            1.
        };
        formen.push((mu, reduktion));
    }
    fordern(
        w.daecher.len() == e.daecher.len() && w.sprung.len() == jumps.len(),
        "Schneeansätze mit der Dachliste und den Höhensprüngen abgleichen.",
    )?;
    let n = 3_usize.pow(asym.len() as u32);
    let anzahl = n * (1 << jumps.len()) * (1 + usize::from(w.aussergewoehnlich));
    fordern(
        anzahl <= 48,
        "Mehr als 48 Schneestellungen. Gesonderte Einwirkungskonzeption erforderlich.",
    )?;
    let mut out = vec![];
    for ad in [false, true]
        .into_iter()
        .take(1 + usize::from(w.aussergewoehnlich))
    {
        let basis = sk * if ad { w.cesl.unwrap() } else { 1. };
        let prefix = if ad { "SA" } else { "S" };
        let mut spitzen = vec![];
        for j in &jumps {
            let key = j.kennung(e);
            let f = w
                .sprung
                .get(&key)
                .ok_or_else(|| format!("Höhensprung {key} belegen."))?;
            beleg(
                &f.beleg,
                &e.land,
                "Sprunghöhe, Einzugsbreiten, Grenze und Gleitanteil",
            )?;
            let (peak, ls, weg) = if de {
                fordern(j.h>0.5&&f.spitze.is_none()&&f.laenge.is_none(),"Regulärer deutscher Höhensprung benötigt h > 0,50 m, ohne Überschreiben des Ergebnisses.")?;
                let g = positiv(f.wichte, "Schneewichte [kN/m³]")?;
                let halt = w.daecher[&e.daecher[j.oben].id].halt;
                let glei = if j.neigung <= 15. || halt {
                    fordern(
                        f.gleiten.unwrap_or(0.) == 0.,
                        "Gleitanteil beim angegebenen Schneerückhalt oder α ≤ 15° prüfen.",
                    )?;
                    0.
                } else {
                    positiv(
                        f.gleiten,
                        "μs aus 50 % der maßgebenden angrenzenden Schneelast",
                    )?
                };
                let (peak, ls) = Verwehung {
                    h: j.h,
                    gamma: g,
                    sprung: true,
                    b1: j.b1,
                    b2: j.b2,
                    gleiten: Some(glei),
                    alpin: f.alpin && sk >= 3.,
                    ..Default::default()
                }
                .kennwerte(basis)?;
                fordern(!ad||!f.alpin||basis==sk,"Außergewöhnlicher Ansatz und alpine Sonderbegrenzung sind gemeinsam nicht abgedeckt.")?;
                let mu_w = ((j.b1 + j.b2) / (2. * j.h)).min(g * j.h / basis);
                (peak,ls,format!("EN 5.3.6 und NA.8–11 · μw = min((b1+b2)/(2h),γh/s) = {mu_w:.5} · μs = {glei:.5} · anschließend Begrenzung"))
            } else {
                fordern(
                    !f.alpin && f.wichte.is_none() && f.gleiten.is_none(),
                    "DE-Verwehungsparameter in Österreich unzulässig.",
                )?;
                (
                    positiv(f.spitze, "Belegtes μ einschließlich Gleitanteil nach ÖNORM")?,
                    positiv(f.laenge, "Verwehungslänge nach ÖNORM")?,
                    "ÖNORM-Projektansatz inklusive Verwehung und Gleiten".into(),
                )
            };
            let mu = formen[j.unten].0;
            fordern(
                peak + EPS >= mu,
                "Spitzenbeiwert kleiner als die ungestörte Dachlast. Projektregel prüfen.",
            )?;
            let text=format!("{key} · h = {:.4} m · b1/b2 = {:.4}/{:.4} m · {weg} · μmax = {peak:.5} · ls = {ls:.4} m · μ am Dachende = {:.5}",j.h,j.b1,j.b2,mu+(peak-mu)*(1.-j.b2/ls).max(0.));
            spitzen.push((peak, ls, text));
        }
        for state in 0..n {
            for mask in 0..(1usize << jumps.len()) {
                let mut bild = Bild::neu(
                    format!("{prefix}-{:02}", out.len() + 1),
                    if ad {
                        "Außergewöhnlicher Schnee"
                    } else {
                        "Schnee"
                    }
                    .into(),
                    false,
                );
                bild.rechenweg.push(format!("{} · {} · s = μ Ce Ct s(Grund) vertikal je m² Horizontalprojektion. sk = {sk:.5} kN/m² · Ce = {ce:.4} · Ct = {ct:.4} · s(Grund) = {basis:.5} kN/m²",
                quelle(&e.land,false)?,if w.zone.is_empty(){"Standortwert".to_string()}else{format!("Zone {} nach NA.1–3",w.zone)}));
                for (i, d) in e.daecher.iter().enumerate() {
                    let (mu, red) = formen[i];
                    let stellung = asym
                        .iter()
                        .position(|k| *k == i)
                        .map(|k| state / 3usize.pow(k as u32) % 3)
                        .unwrap_or(0);
                    let mut extra = [vec![], vec![]];
                    let sprung = jumps
                        .iter()
                        .enumerate()
                        .find(|(k, r)| r.unten == i && mask & (1 << k) != 0);
                    let a = if let Some((k, j)) = sprung {
                        let (_, ls, ref text) = spitzen[k];
                        bild.rechenweg.push(text.clone());
                        extra[j.a].extend([j.linie, j.linie + j.sign * ls]);
                        extra[1 - j.a].extend(j.bereich);
                        j.a
                    } else {
                        d.form.achse()
                    };
                    let label = if sprung.is_some() {
                        "Verwehung"
                    } else {
                        ["voll", "links vermindert", "rechts vermindert"][stellung]
                    };
                    bild.titel += &format!(" · {} {label}", d.name);
                    bild.rechenweg.push(format!("{} · α = {:.3}° · μ = {mu:.5} · {label} · Faktor bei asymmetrischer Belastung = {red:.5}",d.name,d.alpha));
                    dachfelder(d, &h.schnitt[i], &extra, a, |p, ecken, transfer| {
                        let seite = if p[d.form.achse()] < d.first { 1 } else { 2 };
                        let mut werte = [mu * if stellung == seite { red } else { 1. }; 2];
                        let mut bereich = if d.form.sattel() {
                            format!("{} · Seite {seite}", d.name)
                        } else {
                            d.name.clone()
                        };
                        if let Some((k, j)) = sprung.filter(|(_, j)| j.trifft(p)) {
                            let (peak, ls, _) = spitzen[k];
                            if j.abstand(p[a]) < ls {
                                bereich += " · Verwehung";
                                for b in 0..2 {
                                    werte[b] = mu
                                        + (peak - mu)
                                            * (1. - j.abstand(ecken[b][a]) / ls).clamp(0., 1.)
                                }
                            }
                        }
                        bild.ergaenzen(Feld {
                            dach: d.id.clone(),
                            bereich,
                            bezug: "Grundriss".into(),
                            ecken,
                            werte: werte.map(|x| x * ce * ct * basis),
                            richtung: [0., 0., -1.],
                            transfer,
                            aussen: None,
                            flaeche: 0.,
                        })
                    })?;
                }
                fordern(
                    bild.druck_max > EPS,
                    "Alle Schneelasten null. Zulässige Entlastung gesondert dokumentieren.",
                )?;
                out.push(bild)
            }
        }
    }
    Ok(out)
}
