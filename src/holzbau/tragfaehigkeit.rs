//! EC5 6.1 bis 6.3. Normalkraft, Querkräfte und Momente stammen stets
//! aus derselben Kombination und demselben Ort im Stab.
use super::*;

#[derive(Serialize)]
pub(super) struct Profil {
    pub b_mm: f64,
    pub h_mm: f64,
    pub laenge_m: f64,
    pub flaeche_mm2: f64,
    pub i_mm4: [f64; 2],
    pub w_mm3: [f64; 2],
    pub it_mm4: f64,
    pub wt_mm3: f64,
    pub kshape: f64,
    pub starke_achse: usize,
}
impl Profil {
    pub fn neu(t: &Körper) -> Self {
        let (b, h) = (t.b * 1000., t.h * 1000.);
        let (d, a) = (h.min(b), h.max(b));
        // Saint-Venant, Rechteck. Die maximale Torsionsschubspannung
        // tritt in der Mitte der längeren Rechteckseite auf.
        let mut j = 0.;
        let mut tau = 0.;
        for k in (1..=201).step_by(2) {
            let n = k as f64;
            let u = n * PI * a / (2. * d);
            j += u.tanh() / n.powi(5);
            if u < 40. {
                tau += 1. / (n * n * u.cosh())
            }
        }
        let it = a * d.powi(3) / 3. * (1. - 192. * d / (PI.powi(5) * a) * j);
        let wt = it / d / (1. - 8. / PI.powi(2) * tau);
        Self {
            b_mm: b,
            h_mm: h,
            laenge_m: laenge(t),
            flaeche_mm2: b * h,
            i_mm4: [b * h.powi(3) / 12., h * b.powi(3) / 12.],
            w_mm3: [b * h * h / 6., h * b * b / 6.],
            it_mm4: it,
            wt_mm3: wt,
            kshape: (1. + 0.05 * a / d).min(1.3), // A2:2014-07, Gl. (6.15)
            starke_achse: usize::from(b > h),
        }
    }
}

#[derive(Serialize)]
pub(super) struct Druckflaeche {
    pub laenge_eff_mm: f64,
    pub flaeche_eff_mm2: f64,
    pub kc90: f64,
}
impl Kontakt {
    pub(super) fn geometrie(&self, q: &Profil, art: Bauart, de: bool) -> R<Druckflaeche> {
        let (b, h) = if self.richtung.index() == 2 {
            (q.b_mm, q.h_mm)
        } else {
            (q.h_mm, q.b_mm)
        };
        let l = self.laenge_mm;
        if self.name.trim().is_empty()
            || !beleg(&self.beleg)
            || self.kraft == Lagerart::Offen
            || !(0.0..=q.laenge_m + 1e-8).contains(&self.station_m)
            || !(1.0..=b).contains(&self.breite_mm)
            || !(1.0..=10000.).contains(&l)
            || !self.rand_mm.iter().all(|v| (0.0..=200000.).contains(v))
            || !(0.0..=200000.).contains(&self.l1_mm)
        {
            return Err(format!("Kontakt {} · Lage, Druckrichtung, Abmessungen, Kraftquelle und Beleg vollständig angeben.",self.name));
        }
        // Ausbreitung je Seite höchstens 30 mm, l, a und l1/2.
        // Bei nicht nachgewiesenen Randabständen wird keine Ausbreitung angesetzt.
        let le = l + self
            .rand_mm
            .iter()
            .map(|a| a.min(30.).min(l).min(self.l1_mm * 0.5))
            .sum::<f64>();
        let kc90 = if de {
            match (self.fall_de,art){
                (Kc90::Grundwert,_)=>1.,
                (Kc90::Schwelle,Bauart::Vollholz) if self.l1_mm>=2.*h=>1.25,
                (Kc90::Schwelle,Bauart::Brettschichtholz) if self.l1_mm>=2.*h=>1.5,
                (Kc90::Einzellager,Bauart::Vollholz) if self.l1_mm>2.*h=>1.5,
                (Kc90::Einzellager,Bauart::Brettschichtholz) if self.l1_mm>2.*h=>1.75,
                _=>return Err(format!("{} · Für die Erhöhung des Querdruckbeiwerts die Abstände nach 6.1.5 und A2 belegen oder den Grundwert nehmen.",self.name)),
            }
        } else if (1.0..=1.75).contains(&self.kc_at) {
            self.kc_at
        } else {
            return Err(format!(
                "{} · Österreichischen Beiwert für Querdruck prüfen.",
                self.name
            ));
        };
        Ok(Druckflaeche {
            laenge_eff_mm: le,
            flaeche_eff_mm2: le * self.breite_mm,
            kc90,
        })
    }
    fn druck(
        &self,
        v: &Eingabe,
        q: &Profil,
        fd: f64,
        seg: &[Segment],
        m: &Netz,
        lager: &[[f64; 6]],
    ) -> R<Querdruck> {
        let geo = self.geometrie(q, v.holz.art, v.land == "DE")?;
        let i = self.richtung.index();
        let kle = (self.station_m - q.laenge_m).abs() < 1e-8;
        let pos = if kle {
            seg.len()
        } else {
            seg.iter()
                .position(|u| (u.a - self.station_m).abs() < 1e-8)
                .ok_or_else(|| {
                    format!(
                        "{} · Am gewählten Kontakt liegt kein FEM-Knoten.",
                        self.name
                    )
                })?
        };
        let node = if kle {
            m.staebe[seg[pos - 1].element].1
        } else {
            m.staebe[seg[pos].element].0
        };
        let links = if pos > 0 {
            seg[pos - 1].p[i].wert(1.)
        } else {
            0.
        };
        let rechts = if pos < seg.len() {
            seg[pos].p[i].wert(0.)
        } else {
            0.
        };
        let sprung = links - rechts;
        let kraft = match self.kraft {
            Lagerart::Sprung => sprung,
            Lagerart::Direkt => {
                let nr = m.lager.iter().position(|j| *j == node).ok_or_else(|| {
                    format!(
                        "{} · Kein direktes FEM-Auflager an der gewählten Stelle.",
                        self.name
                    )
                })?;
                let r = lager.get(nr).ok_or("Lagerreaktion im FEM-Lauf fehlt.")?;
                let (u, w, _, _, ref id) = m.staebe[seg[0].element];
                if m.staebe
                    .iter()
                    .any(|a| (&a.4 != id) && (a.0 == node || a.1 == node))
                    || m.schalen.iter().any(|a| a.0.contains(&node))
                    || m.arme.iter().any(|a| a.bezug == node || a.ende == node)
                {
                    return Err(format!("{} · Mehrere Lastpfade am Lager. Kraft am Stabschnitt zuordnen und belegen.",self.name));
                }
                let basis = stabschnitt::achsen(minus(m.punkte[w], m.punkte[u]));
                let f = basis[i].iter().zip(r).map(|(x, y)| x * y).sum::<f64>();
                if (f - sprung).abs() > 1e-5 * (1. + f.abs()) {
                    return Err(format!("{} · Lagerreaktion und Kraftsprung weichen ab. Zusätzliche Knotenlasten und Kraftpfad prüfen.",self.name));
                }
                f
            }
            Lagerart::Offen => return Err("Quelle der Kontaktkraft fehlt.".into()),
        } * self.richtung.vorzeichen();
        let sigma = 1000. * kraft.max(0.) / geo.flaeche_eff_mm2;
        let eta = sigma / (fd * geo.kc90);
        Ok(Querdruck {
            name: self.name.clone(),
            knoten: node,
            kraft_kn: kraft,
            sigma_mpa: sigma,
            eta,
            geo,
        })
    }
}

#[derive(Serialize)]
pub(super) struct Querdruck {
    pub name: String,
    pub knoten: usize,
    pub kraft_kn: f64,
    pub sigma_mpa: f64,
    pub eta: f64,
    pub geo: Druckflaeche,
}

#[derive(Serialize)]
pub(super) struct Stabilitaet {
    pub steifigkeitsfaktor: f64,
    pub lambda: [f64; 2],
    pub lambda_rel: [f64; 2],
    pub beta_c: f64,
    pub kc: [f64; 2],
    pub sigma_crit_mpa: Option<f64>,
    pub lambda_rel_m: Option<f64>,
    pub kcrit: f64,
}
fn knicken(bezogen: f64, beta: f64) -> f64 {
    if bezogen <= 0.3 {
        return 1.;
    }
    let k = 0.5 * (1. + beta * (bezogen - 0.3) + bezogen.powi(2));
    1. / (k + (k * k - bezogen.powi(2)).max(0.).sqrt())
}
fn kippen(bezogen: f64) -> f64 {
    if bezogen <= 0.75 {
        1.
    } else if bezogen <= 1.4 {
        1.56 - 0.75 * bezogen
    } else {
        1. / bezogen.powi(2)
    }
}
impl Stabilitaet {
    fn neu(v: &Eingabe, q: &Profil, p: &Parameter, druck: bool) -> Self {
        // Bei Druck und aktivierter Kriechregel wird die Steifigkeit immer
        // abgemindert, auch unterhalb der Schwelle der deutschen NCI NA.5.9.
        let steifigkeitsfaktor = if druck && p.kriechen_stabilitaet {
            1. / (1. + p.kdef)
        } else {
            1.
        };
        let holz = &v.holz;
        let (e, g) = (holz.e05 * steifigkeitsfaktor, holz.g05 * steifigkeitsfaktor);
        let lambda = std::array::from_fn(|i| {
            v.stabil.knicklaenge_m[i] * 1000. / (q.i_mm4[i] / q.flaeche_mm2).sqrt()
        });
        let lambda_rel = lambda.map(|k| k / PI * (holz.fc / e).sqrt());
        let beta_c = if holz.art == Bauart::Vollholz {
            0.2
        } else {
            0.1
        };
        let kc = lambda_rel.map(|k| knicken(k, beta_c));
        let (sigma_crit_mpa, lambda_rel_m, kcrit) = if v.stabil.kippen == Kippform::Gehalten {
            (None, None, 1.)
        } else {
            let l = v.stabil.kipp_laenge_m * 1000.;
            let i = q.starke_achse;
            let s31 = PI * (e * q.i_mm4[1 - i] * g * q.it_mm4).sqrt() / (l * q.w_mm3[i]);
            let s32 = 0.78 * q.b_mm.min(q.h_mm).powi(2) * e / (q.b_mm.max(q.h_mm) * l);
            let sigma = s31.min(s32);
            let bezogen = (holz.fm[i] / sigma).sqrt();
            (Some(sigma), Some(bezogen), kippen(bezogen))
        };
        Self {
            steifigkeitsfaktor,
            lambda,
            lambda_rel,
            beta_c,
            kc,
            sigma_crit_mpa,
            lambda_rel_m,
            kcrit,
        }
    }
}
#[derive(Serialize, Clone, Copy)]
pub(super) struct Festigkeiten {
    pub fm_mpa: [f64; 2],
    pub ft_mpa: f64,
    pub fc_mpa: f64,
    pub quer_mpa: f64,
    pub fv_mpa: f64,
}

#[derive(Serialize)]
pub(super) struct Spitze {
    pub eta: f64,
    pub station_m: f64,
    pub ufer: &'static str,
    pub element: usize,
    pub werte: [f64; 6],
    pub normal_mpa: f64,
    pub biegung_mpa: [f64; 2],
    pub querschub_mpa: [f64; 2],
    pub torsion_mpa: f64,
}

#[derive(Serialize)]
pub(super) struct Gzt {
    pub fall: String,
    pub dauer: Kled,
    pub kmod: f64,
    pub bestimmend: Vec<String>,
    pub festigkeiten: Festigkeiten,
    pub stabilitaet: Stabilitaet,
    pub vergleiche: BTreeMap<&'static str, Spitze>,
    pub querdruck: Vec<Querdruck>,
    pub massgebend: String,
    pub maximal: f64,
}

impl Gzt {
    /// An jedem Nulldurchgang von N, My, Mz, Vy und Vz die Betragsäste
    /// auftrennen. Dann sind auch die Interaktionen Polynome höchstens
    /// vierten Grades. Die Extremstellen folgen aus der Ableitung.
    fn abschnitt(
        &mut self,
        a: &Segment,
        q: &Profil,
        p: &Parameter,
        st: &Stabil,
        offen: &mut BTreeSet<String>,
    ) {
        let f = self.festigkeiten;
        let mut grenzen = vec![0., 1.];
        for pol in a.p {
            pol.nullen(0., 1., &mut grenzen)
        }
        grenzen.sort_by(f64::total_cmp);
        grenzen.dedup_by(|a, b| *a == *b);
        let sinngemaess = p.zweiachsig;
        let [ky, kz] = self.stabilitaet.kc;
        let knick = self.stabilitaet.lambda_rel.iter().any(|&v| v > 0.3);
        let i = q.starke_achse;
        let kcrit = self.stabilitaet.kcrit;
        let ratio = q.b_mm.max(q.h_mm) / q.b_mm.min(q.h_mm);
        for grenzen in grenzen.windows(2) {
            let (l, r) = (grenzen[0], grenzen[1]);
            let mitte = 0.5 * (l + r);
            let betrag = |p: Pol| if p.wert(mitte) < 0. { -p } else { p };
            let mut pruefe = |name: &'static str, eta: Pol| {
                let [x, e] = eta.maximum(l, r, false);
                if self.vergleiche.get(name).is_some_and(|o| o.eta >= e) {
                    return;
                }
                let u = a.schnitt(x);
                self.vergleiche.insert(
                    name,
                    Spitze {
                        eta: e.max(0.),
                        station_m: a.ort(x),
                        ufer: if x == 0. {
                            "rechts"
                        } else if x == 1. {
                            "links"
                        } else {
                            "innen"
                        },
                        element: a.element,
                        werte: u,
                        normal_mpa: u[0] * 1000. / q.flaeche_mm2,
                        biegung_mpa: std::array::from_fn(|j| u[4 + j] * 1e6 / q.w_mm3[j]),
                        querschub_mpa: std::array::from_fn(|j| {
                            u[1 + j] * 1500. / (p.kcr[j] * q.flaeche_mm2)
                        }),
                        torsion_mpa: u[3] * 1e6 / (q.wt_mm3 * p.kcr[2]),
                    },
                );
                if e > self.maximal || self.massgebend.is_empty() {
                    self.maximal = e.max(0.);
                    self.massgebend = name.into()
                }
            };
            let normal = a.p[0] * (1000. / q.flaeche_mm2);
            let druck = normal.wert(mitte) < 0.;
            let nc = if druck {
                -normal * (1. / f.fc_mpa)
            } else {
                Pol::default()
            };
            let nt = if druck {
                Pol::default()
            } else {
                normal * (1. / f.ft_mpa)
            };
            let m: [Pol; 2] =
                std::array::from_fn(|j| betrag(a.p[4 + j]) * (1e6 / (q.w_mm3[j] * f.fm_mpa[j])));
            let v: [Pol; 2] = std::array::from_fn(|j| {
                betrag(a.p[1 + j]) * (1500. / (p.kcr[j] * q.flaeche_mm2 * f.fv_mpa))
            });
            let mt = betrag(a.p[3]) * (1e6 / (q.wt_mm3 * p.kcr[2] * q.kshape * f.fv_mpa));
            let (my, mz) = (m[0], m[1]);
            if druck {
                pruefe("Druck parallel · 6.1.4", nc)
            } else {
                pruefe("Zug parallel · 6.1.2", nt)
            }
            let n = nt + nc.quadrat();
            pruefe("N und Biegung y · 6.1.6 und 6.2.3/4", n + my + mz * 0.7);
            pruefe("N und Biegung z · 6.1.6 und 6.2.3/4", n + my * 0.7 + mz);
            if druck && knick {
                pruefe("Knicken y · 6.23", nc * (1. / ky) + my + mz * 0.7);
                pruefe("Knicken z · 6.24", nc * (1. / kz) + my * 0.7 + mz);
            }
            let stark = m[i] * (1. / kcrit);
            let schwach = m[1 - i];
            let stark_druck = nc * (1. / self.stabilitaet.kc[i]);
            let schwach_druck = nc * (1. / self.stabilitaet.kc[1 - i]);
            // Reine Druckstäbe mit beiden λrel ≤ 0,3 folgen 6.2.4.
            // Bei Zug keine günstige Wirkung auf das Kippen ansetzen.
            pruefe("Kippen · 6.33", stark);
            let x = stark.maximum(l, r, false)[1] > 1e-10;
            let y = schwach.maximum(l, r, false)[1] > 1e-10;
            if druck && x {
                pruefe("Kippen und Druck · 6.35", stark.quadrat() + schwach_druck)
            }
            if x && y {
                match sinngemaess {
                    Zweiachsig::Doppelt if ratio <= 4. => {
                        pruefe(
                            "Zweiachsige Stabilität · stark",
                            stark_druck + stark + schwach.quadrat(),
                        );
                        pruefe(
                            "Zweiachsige Stabilität · schwach",
                            schwach_druck + stark.quadrat() + schwach,
                        );
                    }
                    Zweiachsig::Linear => pruefe(
                        "Stabilität · lineare Projektregel",
                        nc * (1. / ky.min(kz)) + stark + schwach,
                    ),
                    _ if st.kippen == Kippform::Gehalten => (),
                    _ => {
                        offen.insert(format!("{} · Zweiachsige Biegung ohne durchgehende Kipphalterung liegt außerhalb des belegten Interaktionsverfahrens. Stabilität gesondert nachweisen.",self.fall));
                    }
                }
            }
            pruefe("Schub y · 6.1.7", v[0]);
            pruefe("Schub z · 6.1.7", v[1]);
            pruefe("Torsion · 6.1.8 mit A2", mt);
            let interaktion = match p.schub {
                Schubregel::AlleLinear => v[0] + v[1] + mt,
                Schubregel::AlleQuadratisch => v[0].quadrat() + v[1].quadrat() + mt.quadrat(),
                Schubregel::TorsionLinear => v[0].quadrat() + v[1].quadrat() + mt,
                Schubregel::Offen => unreachable!("Regel ist vorab validiert"),
            };
            pruefe("Querkraft und Torsion", interaktion);
        }
    }
}

pub(super) fn bemessen(
    v: &Eingabe,
    q: &Profil,
    p: &Parameter,
    f: &Fall,
    seg: &[Segment],
    m: &Netz,
    lager: &[[f64; 6]],
    offen: &mut BTreeSet<String>,
) -> R<Gzt> {
    // Nur wirksame Grundlasten. Eine Aktion mit Faktor 0 darf die
    // Einwirkungsdauer weder verkürzen noch einen günstigeren kmod auslösen.
    let mut dauer = Kled::Offen;
    let mut bestimmend = Vec::new();
    for (name, &faktor) in &f.factors {
        if faktor == 0. {
            continue;
        }
        let d = v
            .dauer
            .get(name)
            .ok_or_else(|| format!("{name} · Dauerklasse fehlt."))?
            .kled;
        if d > dauer {
            dauer = d;
            bestimmend.clear()
        }
        if d == dauer {
            bestimmend.push(name.clone())
        }
    }
    let kmod = dauer.kmod(p.kmod, p.wind);
    if !kmod.is_finite() || kmod <= 0. {
        return Err(format!("{} · Kein wirksamer kmod.", f.case));
    }
    let faktor = kmod / p.gamma;
    let h = &v.holz;
    let festigkeiten = Festigkeiten {
        fm_mpa: h.fm.map(|v| v * faktor),
        ft_mpa: h.ft * faktor,
        fc_mpa: h.fc * faktor,
        quer_mpa: h.quer * faktor,
        fv_mpa: h.fv * faktor,
    };
    let druck = seg
        .iter()
        .any(|s| s.p[0].wert(0.).min(s.p[0].wert(1.)) < -1e-8);
    let mut z = Gzt {
        fall: f.case.clone(),
        dauer,
        kmod,
        bestimmend,
        festigkeiten,
        stabilitaet: Stabilitaet::neu(v, q, p, druck),
        vergleiche: BTreeMap::new(),
        querdruck: Vec::new(),
        massgebend: String::new(),
        maximal: 0.,
    };
    for a in seg {
        z.abschnitt(a, q, p, &v.stabil, offen)
    }
    for k in &v.kontakte {
        let d = k.druck(v, q, festigkeiten.quer_mpa, seg, m, lager)?;
        if d.kraft_kn < -1e-6 {
            offen.insert(format!("{} · {} hat Zug gegen die gewählte Auflagerseite. Abheben und Kraftübertragung prüfen.",f.case,k.name));
        }
        if d.eta > z.maximal {
            z.maximal = d.eta;
            z.massgebend = format!("Querdruck {} · 6.1.5", k.name);
        }
        z.querdruck.push(d)
    }
    if z.vergleiche.is_empty() || !z.maximal.is_finite() {
        return Err(format!("{} · Kein auswertbarer STR-Schnitt.", f.case));
    }
    Ok(z)
}
