//! EC5-1-2, Abschnitt 6. Symmetrische zweischnittige Gruppen mit
//! Seitenteilen aus Holz. Die Mindestgeometrie unter Normaltemperatur
//! und der richtungsbezogene Gruppenwiderstand sind externe Eingaben.
use super::*;
use abbrand::ArtSchutz;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Ende {
    #[default]
    A,
    B,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Ebene {
    #[default]
    XZ,
    XY,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Methode {
    #[default]
    Dauer,
    Widerstand,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Mittel {
    #[default]
    Offen,
    Nagel,
    Schraube,
    Bolzen,
    Stabduebel,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Anschluss {
    pub ende: Ende,
    pub ebene: Ebene,
    pub methode: Methode,
    pub art: Mittel,
    pub d_mm: f64,
    pub anzahl: usize,
    pub seite_mm: f64,
    pub ueberstand_mm: f64,
    pub zusatz_mm: [f64; 4],
    pub schutz: Option<Schicht>,
    pub rk_kn: f64,
    pub ku_n_mm: Option<f64>,
    pub bolzen: usize,
    pub d_bolzen_mm: f64,
    pub rk_bolzen_kn: f64,
    pub mittelblech: bool,
    pub blechdicke_mm: f64,
    pub blechbreite_mm: f64,
    pub bis_zwei_raender: bool,
    pub beleg: String,
    pub voraussetzungen: bool,
}
#[derive(Serialize)]
pub(super) struct Anschlusswert {
    pub ende: Ende,
    pub fall: String,
    pub schnitt: [f64; 6],
    pub kraft_kn: f64,
    pub grunddauer_min: Option<f64>,
    pub grenze_min: f64,
    pub zusatz_mm: f64,
    pub k: Option<f64>,
    pub k_bolzen: Option<f64>,
    pub schutz: Option<Verlauf>,
    pub kfi_n_mm: Option<f64>,
    pub rd_kn: Option<f64>,
    pub eta: Option<f64>,
    pub sperren: BTreeSet<String>,
    pub verletzungen: BTreeSet<String>,
}
impl Anschluss {
    pub fn pruefen(&self, p: &Parameter, dauer: f64) -> R<()> {
        use Mittel::*;
        let d = self.d_mm;
        let bolzen = matches!(self.art, Bolzen | Stabduebel);
        let dmin = match self.art {
            Offen => f64::INFINITY,
            Nagel => 2.8,
            Schraube => 3.5,
            _ => 6.,
        };
        if !self.voraussetzungen
            || !belegt(&self.beleg)
            || !gueltig(d, dmin, 30.)
            || self.art == Stabduebel && (d <= 6. || d >= 30.)
            || !(1..=10000).contains(&self.anzahl)
            || !gueltig(self.seite_mm, 1., 5000.)
            || !gueltig(self.ueberstand_mm, 0., 1000.)
            || self.ku_n_mm.is_some_and(|x| !gueltig(x, 1., 1e12))
        {
            return Err(format!("{:?} · Symmetrische, zweischnittige Schergruppe mit Produktbeleg und prüfbarer Geometrie angeben.",self.ende));
        }
        if self.methode == Methode::Dauer {
            if self.mittelblech
                || bolzen && self.seite_mm < 45.
                || !self.zusatz_mm.iter().all(|&x| gueltig(x, 0., 1e4))
            {
                return Err("Für Tabelle 6.1 Holz-Holz-Anschluss mit passenden Abmessungen vorsehen. Bei Bolzen oder Stabdübeln muss t₁ mindestens 45 mm betragen.".into());
            }
            if self.schutz.is_none() && self.zusatz_mm[0] >= self.seite_mm {
                return Err("Die Zugabe zur Seitenholzdicke muss kleiner als die tatsächlich vorhandene Dicke sein.".into());
            }
            if let Some(s) = &self.schutz {
                if !matches!(
                    s.art,
                    ArtSchutz::Holz | ArtSchutz::Sperrholz | ArtSchutz::GipsAH | ArtSchutz::GipsF
                ) || !gueltig(s.rand_mm, 0., 1000.)
                    || !gueltig(s.d_mm, 1., 20.)
                {
                    return Err("Zusatzbekleidung aus Holz, Holzwerkstoff oder Gips mit Befestigungsabstand und Durchmesser angeben.".into());
                }
                Verlauf::schutz(s, p, dauer)?;
            }
        } else {
            if self.schutz.is_some()
                || !gueltig(self.rk_kn, 0.001, 1e9)
                || bolzen && (d < 12. || self.seite_mm < 50. + 1.25 * (d - 12.))
            {
                return Err("Für 6.2.2.1 ungeschützte Gruppe und charakteristischen Widerstand eintragen. Bolzen und Stabdübel erfordern d ≥ 12 mm und t₁ ≥ 50 + 1,25 (d − 12) mm.".into());
            }
            if self.art == Stabduebel
                && (self.bolzen != self.anzahl.div_ceil(4)
                    || !gueltig(self.d_bolzen_mm, 12., 30.)
                    || !gueltig(self.rk_bolzen_kn, 0.001, 1e9)
                    || self.seite_mm < 50. + 1.25 * (self.d_bolzen_mm - 12.))
            {
                return Err("Für Tabelle 6.3 einen Bolzen je vier Stabdübel mit Durchmesser, Seitendicke und gesondertem Gruppenwiderstand angeben.".into());
            }
            if self.mittelblech
                && (!bolzen
                    || !gueltig(self.blechdicke_mm, 2., 1000.)
                    || !gueltig(self.blechbreite_mm, 1., 5000.))
            {
                return Err("Mittelblech mit mindestens 2 mm Dicke und belegter Breite nur für Bolzen oder Stabdübel einsetzen.".into());
            }
        }
        Ok(())
    }
    pub fn werten(
        &self,
        p: &Parameter,
        dauer: f64,
        fall: &str,
        seg: &[Segment],
    ) -> R<Anschlusswert> {
        use Mittel::*;
        let schnitt = if self.ende == Ende::A {
            seg[0].schnitt(0.)
        } else {
            seg[seg.len() - 1].schnitt(1.)
        };
        let (quer, normal) = if self.ebene == Ebene::XZ {
            (2, 1)
        } else {
            (1, 2)
        };
        let kraft_kn = schnitt[0].hypot(schnitt[quer]);
        let mut a = Anschlusswert {
            ende: self.ende,
            fall: fall.into(),
            schnitt,
            kraft_kn,
            grunddauer_min: None,
            grenze_min: 60.,
            zusatz_mm: 0.,
            k: None,
            k_bolzen: None,
            schutz: None,
            kfi_n_mm: self.ku_n_mm.map(|ku| {
                ku * if matches!(self.art, Schraube | Nagel) {
                    0.2
                } else {
                    0.67
                }
            }),
            rd_kn: None,
            eta: None,
            sperren: BTreeSet::new(),
            verletzungen: BTreeSet::new(),
        };
        if schnitt[normal].abs() > EPS || schnitt[3..].iter().any(|x| x.abs() > EPS) {
            a.sperren.insert("Die Endkräfte entsprechen keiner zentrischen Schergruppe. Moment und Kraft in Stiftachse separat nachweisen.".into());
            return Ok(a);
        }
        if self.methode == Methode::Dauer {
            let td = if self.art == Stabduebel { 20. } else { 15. };
            a.grunddauer_min = Some(td);
            let extra = p.beta_n * 1.5 * (dauer - td).max(0.);
            let mut pruefe = |ok: bool, hinweis: String| {
                if !ok {
                    a.verletzungen.insert(hinweis);
                }
            };
            if let Some(s) = &self.schutz {
                let b = Verlauf::schutz(s, p, dauer)?;
                let f = s.art == ArtSchutz::GipsF;
                let erforderlich = (dauer - td * if f { 1.2 } else { 0.5 }).max(0.);
                a.zusatz_mm = extra;
                pruefe(
                    b.tch_min + EPS >= erforderlich,
                    format!("Schutzdauer bis zum ersten Abbrand mindestens {erforderlich:.2} min."),
                );
                pruefe(
                    b.tf_min + EPS >= if f { dauer } else { b.tch_min },
                    "Bekleidung fällt zu früh ab.".into(),
                );
                pruefe(s.raster_mm<=100.&&s.rand_mm+EPS>=extra,format!("Befestigungsraster höchstens 100 mm und Randabstand mindestens {extra:.2} mm."));
                if !f {
                    pruefe(
                        s.lf_mm - b.dicke_mm + EPS >= 6. * s.d_mm
                            && (s.innen_mm <= 0.
                                || s.lf_innen_mm - s.innen_mm + EPS >= 6. * s.d_mm),
                        "Befestigung jeder Schutzlage mindestens 6 d verankern.".into(),
                    )
                }
                if self.art == Bolzen {
                    pruefe(
                        b.dicke_mm - self.ueberstand_mm + EPS >= extra,
                        format!("Über dem Bolzenkopf mindestens {extra:.2} mm Schutz vorsehen."),
                    )
                }
                a.schutz = Some(b);
            } else if dauer > td {
                if self.art == Bolzen || self.ueberstand_mm > EPS {
                    a.grenze_min = td;
                    a.sperren.insert("Ungeschützte Gruppe über der Grunddauer. Zusatzbekleidung oder anderes Verfahren erforderlich.".into());
                } else {
                    a.grenze_min = 30.;
                    a.zusatz_mm = extra;
                    if self.art == Stabduebel {
                        pruefe(self.seite_mm+EPS>=45.+extra,format!("Für Stabdübel muss die Seitendicke einschließlich Zugabe mindestens {:.2} mm betragen.",45.+extra));
                    }
                    for (name, x) in ["Seitendicke", "Seitenbreite", "Endabstand", "Randabstand"]
                        .into_iter()
                        .zip(self.zusatz_mm)
                    {
                        pruefe(
                            x + EPS >= extra,
                            format!("{name} gegenüber Mindestmaß um {extra:.2} mm erhöhen."),
                        )
                    }
                }
            } else {
                a.grenze_min = td
            }
        } else {
            let bolzen = if self.mittelblech { 0.085 } else { 0.065 };
            let (k, grenze) = match self.art {
                Nagel | Schraube => (0.08, 20.),
                Stabduebel if !self.mittelblech && self.ueberstand_mm <= 5. => (0.04, 40.),
                _ => (bolzen, 30.),
            };
            a.k = Some(k);
            a.grenze_min = grenze;
            let mut rk = self.rk_kn * (-k * dauer).exp();
            if self.art == Stabduebel {
                a.k_bolzen = Some(bolzen);
                // Der Bolzenanteil wird nur innerhalb seiner eigenen
                // nach Tabelle 6.3 gesicherten Zeit angerechnet.
                if dauer <= 30. {
                    rk += self.rk_bolzen_kn * (-bolzen * dauer).exp();
                }
            }
            if self.mittelblech {
                let notwendig = if dauer <= 30. {
                    if self.bis_zwei_raender {
                        120.
                    } else {
                        200.
                    }
                } else {
                    280.
                };
                if self.blechbreite_mm < notwendig {
                    a.verletzungen.insert(format!(
                        "Mittelblechbreite nach Tabelle 6.2 mindestens {notwendig:.0} mm."
                    ));
                }
            }
            if dauer <= grenze {
                let rd = rk * p.kfi_anschluss / p.gamma_v;
                a.rd_kn = Some(rd);
                a.eta = Some(kraft_kn / rd);
                if kraft_kn > rd {
                    a.verletzungen
                        .insert("Scherwiderstand der Gruppe im Brandfall überschritten.".into());
                }
            }
        }
        if dauer > a.grenze_min {
            a.sperren.insert(format!(
                "Zeitgrenze des Verfahrens von {:.1} Minuten überschritten.",
                a.grenze_min
            ));
        }
        Ok(a)
    }
}
