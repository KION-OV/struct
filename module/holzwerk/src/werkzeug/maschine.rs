//! Feste Spindelrichtung. Linear bewegte Zylinder und konservative
//! Fräshüllen, keine Interpolation über einen Werkzeugwechsel hinweg.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub id: String,
    pub min: V,
    pub mass: V,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aufspannung {
    pub id: String,
    pub maschine: String,
    pub revision: String,
    pub beleg: String,
    pub nullpunkt: V,
    pub drehung: V,
    pub min: V,
    pub max: V,
    pub park: V,
    pub zustellung: V,
    pub kopf_d: f64,
    pub kopf_l: f64,
    pub zonen: Vec<Zone>,
    pub bestaetigt: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schritt {
    pub nummer: u32,
    pub aufspannung: String,
    pub rueckzug: f64,
    pub hin: Vec<V>,
    pub zurueck: Vec<V>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Fahrt {
    pub phase: String,
    pub von: V,
    pub bis: V,
    pub minimum: V,
    pub maximum: V,
}
#[derive(Clone, Debug, Serialize)]
pub struct Stelle {
    pub grund: String,
    pub maschine: V,
    pub lokal: V,
    pub projekt: V,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Ergebnis {
    pub fahrten: Vec<Fahrt>,
    pub stellen: Vec<Stelle>,
}
impl Aufspannung {
    pub fn projekt(&self, t: &Teil, p: V) -> V {
        t.ort(rotate(sub(p, self.nullpunkt), self.drehung, true))
    }
    fn maschinenort(&self, t: &Teil, p: V) -> V {
        add(self.nullpunkt, rotate(t.lokal(p), self.drehung, false))
    }
    fn plausibel(&self) -> Result<(), String> {
        if self.id.trim().is_empty()
            || self.maschine.trim().is_empty()
            || self.revision.trim().is_empty()
            || self.beleg.trim().is_empty()
            || !self.bestaetigt
        {
            return Err(
                "Maschine, Revision, Beleg und Bestätigung der Aufspannung erforderlich".into(),
            );
        }
        if ![
            self.nullpunkt,
            self.drehung,
            self.min,
            self.max,
            self.park,
            self.zustellung,
        ]
        .into_iter()
        .all(v_ok)
            || unit(self.zustellung).is_none()
            || !(0..3).all(|k| self.min[k] < self.max[k])
            || ![self.kopf_d, self.kopf_l]
                .iter()
                .all(|v| *v > EPS && *v <= 1e6)
        {
            return Err(
                "Werkstücklage, Zustellrichtung, Kopfmaße oder Verfahrgrenzen ungültig".into(),
            );
        }
        let mut ids = std::collections::BTreeSet::new();
        if self.zonen.is_empty()
            || self.zonen.iter().any(|z| {
                z.id.trim().is_empty()
                    || !ids.insert(z.id.trim())
                    || !v_ok(z.min)
                    || !v_ok(z.mass)
                    || z.mass.iter().any(|x| *x <= EPS)
            })
        {
            return Err(
                "Spannzonen mit eindeutiger Kennung und positiven Maßen erforderlich".into(),
            );
        }
        Ok(())
    }
}
impl Zone {
    pub fn ecken(&self, s: &Aufspannung, t: &Teil) -> [V; 8] {
        std::array::from_fn(|i| {
            s.projekt(
                t,
                add(
                    self.min,
                    std::array::from_fn(|k| if i & (1 << k) == 0 { 0. } else { self.mass[k] }),
                ),
            )
        })
    }
}
fn markiere(f: &mut Befund, s: &Aufspannung, t: &Teil, p: V, grund: String) {
    let projekt = s.projekt(t, p);
    f.offen.push(format!(
        "{grund} · Werkzeugspitze Maschine {p:.3?} mm · Teil {:.3?} mm",
        t.lokal(projekt)
    ));
    f.maschine.stellen.push(Stelle {
        grund,
        maschine: p,
        lokal: t.lokal(projekt),
        projekt,
    });
}
pub(super) fn folge(jobs: &[Arbeit], w: &Werkzeug) -> Result<(), String> {
    let a = w
        .schritt
        .as_ref()
        .ok_or("Arbeitsfolge und Rückzug fehlen")?;
    if a.nummer == 0
        || a.aufspannung.trim().is_empty()
        || !(EPS..=1e6).contains(&a.rueckzug)
        || !a.hin.iter().chain(&a.zurueck).copied().all(v_ok)
    {
        return Err("Schrittnummer, Aufspannung, Rückzug oder Wegpunkt prüfen".into());
    }
    let mut gleich = 0;
    for b in jobs.iter().filter_map(|j| j.w) {
        if let Some(q) = &b.schritt {
            if q.nummer == a.nummer {
                gleich += 1;
            }
            if q.nummer < a.nummer && b.vor_montage == Some(false) && w.vor_montage == Some(true) {
                return Err("Einzelteilbearbeitung nach Montage".into());
            }
            if a.aufspannung == q.aufspannung && w.vor_montage != b.vor_montage {
                return Err("Getrennte Aufspannungen für Einzelteil und Montage angeben".into());
            }
        }
    }
    if gleich != 1 {
        return Err(format!("Schritt {} am Teil mehrfach vergeben", a.nummer));
    }
    Ok(())
}
pub(super) fn pruefen(
    f: &mut Befund,
    t: &Teil,
    j: &Arbeit,
    w: &Werkzeug,
    b: &Bahn,
    eigen: &Form,
    nachbarn: &[(&Gruppe, &Teil, Form, bool)],
) -> Result<(), String> {
    let schritt = w.schritt.as_ref().unwrap();
    let mut setup = t
        .aufspannungen
        .iter()
        .filter(|s| s.id == schritt.aufspannung);
    let s = setup.next().ok_or("Aufspannung am Teil fehlt")?;
    if setup.next().is_some() {
        return Err("Aufspannung nicht eindeutig".into());
    }
    s.plausibel()?;
    let zu = unit(sub(b.ende, b.start)).ok_or("Zustellrichtung offen")?;
    let dir = unit(s.zustellung).unwrap();
    let start = s.maschinenort(t, b.start);
    let ende = s.maschinenort(t, b.ende);
    if norm(sub(
        unit(sub(ende, start)).ok_or("Maschinenachse offen")?,
        dir,
    )) > EPS
    {
        return Err("Zugang passt nicht zur festen Zustellrichtung der Maschine".into());
    }
    let aus = add(start, mul(dir, w.anfahrt - schritt.rueckzug));
    if schritt.hin.len() > 64 || schritt.zurueck.len() > 64 {
        return Err("Zu viele Wegpunkte".into());
    }
    let mut hinder = vec![("Werkstück".to_string(), eigen)];
    let mut zonen = vec![];
    let mut kontakt = false;
    for z in &s.zonen {
        let e = z.ecken(s, t);
        let h = Form::Hull(e.to_vec());
        // Die Mitte der Anlagefläche muss auf verbleibendem Material sitzen.
        // Eine Stützebene verhindert, dass die Spannzone ins Teil hineinragt.
        let mut liegt_an = false;
        for k in 0..3 {
            for sign in [-1., 1.] {
                let mut d = [0.; 3];
                d[k] = sign;
                let mut p = add(z.min, mul(z.mass, 0.5));
                p[k] += sign * z.mass[k] * 0.5;
                let o = s.projekt(t, p);
                let n = unit(sub(s.projekt(t, add(p, d)), o)).ok_or("Spannrichtung offen")?;
                if dot(sub(eigen.rand(mul(n, -1.)), o), n).abs() > EPS {
                    continue;
                }
                let a = Achse {
                    start: o,
                    richtung: n,
                    laenge: 1.,
                    durchmesser: 1.,
                };
                if t.segmente(&a)
                    .iter()
                    .any(|(l, r)| l.abs() < EPS && *r > EPS)
                {
                    liegt_an = true
                }
            }
        }
        kontakt |= liegt_an;
        if !liegt_an && abstand(&h, eigen, EPS).is_err() {
            f.offen.push(format!(
                "Spannzone {} · Durchdringung oder Anlagefläche ungeklärt",
                z.id
            ))
        }
        if w.vor_montage == Some(false) {
            for (g, nt, nh, _) in nachbarn {
                if !std::ptr::eq(t, *nt) {
                    pruefe(
                        f,
                        &h,
                        nh,
                        w.abstand,
                        &format!("Spannzone {} an {}/{}", z.id, g.id, nt.id),
                    );
                }
            }
        }
        zonen.push((format!("Spannzone {}", z.id), h));
    }
    if zonen.iter().enumerate().any(|(i, (_, a))| {
        zonen[i + 1..]
            .iter()
            .any(|(_, b)| abstand(a, b, EPS).is_err())
    }) {
        f.offen.push(
            "Spannzonen berühren oder überschneiden sich. Hüllen zusammenfassen oder korrigieren."
                .into(),
        )
    }
    if !kontakt {
        f.offen
            .push("Keine Spannzone mit nachgewiesener Anlage am Werkstück".into())
    }
    for (name, h) in &zonen {
        hinder.push((name.clone(), h));
    }
    if w.vor_montage == Some(false) {
        for (g, nt, h, _) in nachbarn {
            if !std::ptr::eq(t, *nt) {
                hinder.push((format!("{}/{}", g.id, nt.id), h));
            }
        }
    }
    // Fräsmittelpunkte füllen das Rechteck abzüglich Werkzeugradius.
    let mut offsets = vec![[0.; 3]];
    if let Some(r) = j.abtrag {
        let k = match w.zugang.as_bytes()[1] {
            b'X' => 0,
            b'Y' => 1,
            _ => 2,
        };
        for l in 0..3 {
            if l != k {
                let mut v = [0.; 3];
                v[l] = (r.mass[l] - w.durchmesser) / 2.;
                let delta = sub(t.ort(v), t.einbau());
                offsets = offsets
                    .into_iter()
                    .flat_map(|p| [add(p, delta), sub(p, delta)])
                    .collect();
            }
        }
    }
    let mut pfad = vec![(s.park, "Park", false)];
    pfad.extend(schritt.hin.iter().map(|&p| (p, "Anfahrt", false)));
    pfad.extend([
        (start, "Anfahrt", false),
        (ende, "Bearbeitung", true),
        (aus, "Rückzug", true),
    ]);
    pfad.extend(schritt.zurueck.iter().map(|&p| (p, "Rückfahrt", false)));
    pfad.push((s.park, "Rückfahrt", false));
    for (idx, paar) in pfad.windows(2).enumerate() {
        let von = paar[0].0;
        let (bis, phase, schnitt) = paar[1];
        let a = s.projekt(t, von);
        let delta = sub(s.projekt(t, bis), a);
        let mut lo: V = std::array::from_fn(|k| von[k].min(bis[k]));
        let mut hi: V = std::array::from_fn(|k| von[k].max(bis[k]));
        let breite = if schnitt {
            offsets.as_slice()
        } else {
            &[[0.; 3]][..]
        };
        for &v in breite {
            let u = rotate(t.lokal_richtung(v), s.drehung, false);
            for k in 0..3 {
                lo[k] = lo[k].min(von[k].min(bis[k]) + u[k]);
                hi[k] = hi[k].max(von[k].max(bis[k]) + u[k]);
            }
        }
        let label = format!("{} {}", phase, idx + 1);
        for k in 0..3 {
            if lo[k] < s.min[k] - EPS || hi[k] > s.max[k] + EPS {
                let mut p = if lo[k] < s.min[k] - EPS { lo } else { hi };
                let sign = if lo[k] < s.min[k] - EPS { -1. } else { 1. };
                let base = if sign * (von[k] - bis[k]) > 0. {
                    von
                } else {
                    bis
                };
                if let Some(v) = breite
                    .iter()
                    .map(|&v| rotate(t.lokal_richtung(v), s.drehung, false))
                    .max_by(|a, b| (sign * a[k]).total_cmp(&(sign * b[k])))
                {
                    p = add(base, v)
                }
                markiere(
                    f,
                    s,
                    t,
                    p,
                    format!(
                        "{label} · {} außerhalb [{:.3}, {:.3}] mm",
                        ["X", "Y", "Z"][k],
                        s.min[k],
                        s.max[k]
                    ),
                );
            }
        }
        f.maschine.fahrten.push(Fahrt {
            phase: label.clone(),
            von,
            bis,
            minimum: lo,
            maximum: hi,
        });
        for (name, ab, len, d) in [
            ("Werkzeug", 0., w.ausladung, w.durchmesser),
            ("Halter", w.ausladung, w.halter_l, w.halter_d),
            (
                "Maschinenkopf",
                w.ausladung + w.halter_l,
                s.kopf_l,
                s.kopf_d,
            ),
        ] {
            let basis = sub(a, mul(zu, ab));
            let sweep = |u: f64| Form::Fahrt {
                a: basis,
                b: sub(basis, mul(zu, len)),
                radius: d / 2.,
                weg: mul(delta, u),
                versatz: breite.to_vec(),
            };
            let huelle = sweep(1.);
            for (i, (ziel, obj)) in hinder.iter().enumerate() {
                if i == 0 && schnitt && ab == 0. {
                    continue;
                }
                if abstand(&huelle, obj, w.abstand).is_ok() {
                    continue;
                }
                // Erstes nicht mehr trennbares Präfix, auch bei freien Endpunkten.
                let (mut l, mut r) = (0., 1.);
                for _ in 0..28 {
                    let m = (l + r) / 2.;
                    if abstand(&sweep(m), obj, w.abstand).is_ok() {
                        l = m
                    } else {
                        r = m
                    }
                }
                let p = add(von, mul(sub(bis, von), r));
                markiere(
                    f,
                    s,
                    t,
                    p,
                    format!(
                        "{label} · {name} an {ziel} · Abstand {:.3} mm nicht nachgewiesen",
                        w.abstand
                    ),
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub fn muster() -> Aufspannung {
    Aufspannung {
        id: "A".into(),
        maschine: "XYZ".into(),
        revision: "1".into(),
        beleg: "Testblatt".into(),
        nullpunkt: [0.; 3],
        drehung: [0.; 3],
        min: [-200.; 3],
        max: [200.; 3],
        park: [10., 10., -50.],
        zustellung: [0., 0., 1.],
        kopf_d: 20.,
        kopf_l: 30.,
        zonen: vec![Zone {
            id: "Backe".into(),
            min: [-10., 10., 5.],
            mass: [10., 10., 10.],
        }],
        bestaetigt: true,
    }
}
#[cfg(test)]
pub fn schritt(nummer: u32) -> Option<Schritt> {
    Some(Schritt {
        nummer,
        aufspannung: "A".into(),
        rueckzug: 12.,
        ..Default::default()
    })
}
