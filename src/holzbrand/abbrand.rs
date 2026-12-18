//! EC5-1-2, 3.4 und 4.2.2. Jede Seite hat eine eigene Zeitachse.
//! β0 dient der Verankerung, βn dem ideellen Rechteck mit Eckabbrand.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Beflammung {
    #[default]
    Offen,
    Abgewandt,
    Direkt,
    Geschuetzt,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum ArtSchutz {
    #[default]
    Offen,
    GipsAH,
    GipsF,
    Holz,
    Sperrholz,
    Steinwolle,
    Versuch,
}
impl ArtSchutz {
    pub fn text(self) -> &'static str {
        match self {
            Self::Offen => "Offen",
            Self::GipsAH => "Gipsplatte A oder H",
            Self::GipsF => "Gipsplatte F",
            Self::Holz => "Holzbekleidung oder Holzwerkstoff",
            Self::Sperrholz => "Sperrholz",
            Self::Steinwolle => "Steinwolle",
            Self::Versuch => "Geprüftes Bekleidungssystem",
        }
    }
    pub fn holz(self) -> bool {
        matches!(self, Self::Holz | Self::Sperrholz)
    }
    pub fn gips(self) -> bool {
        matches!(self, Self::GipsAH | Self::GipsF)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Schicht {
    pub art: ArtSchutz,
    pub aussen_mm: f64,
    pub innen_mm: f64,
    pub fuge_mm: f64,
    pub versatz_mm: f64,
    pub rho: f64,
    pub schmelze_c: f64,
    pub tch_min: f64,
    pub tf_min: f64,
    pub k2: f64,
    /// Jede Lage ist direkt am Holz befestigt.
    pub lf_mm: f64,
    pub lf_innen_mm: f64,
    pub ecke_mm: f64,
    pub raster_mm: f64,
    pub raster_innen_mm: f64,
    pub rand_mm: f64,
    pub d_mm: f64,
    pub beleg: String,
    pub montage: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seite {
    pub art: Beflammung,
    pub begruendung: String,
    pub schicht: Schicht,
}
#[derive(Clone, Copy, Default, Debug, Serialize)]
pub(super) struct Verlauf {
    pub art: Beflammung,
    pub schutz: ArtSchutz,
    pub tch_min: f64,
    pub tf_min: f64,
    pub ta_min: f64,
    pub k2: f64,
    pub k3: f64,
    pub dicke_mm: f64,
    pub lf_min_mm: f64,
    pub lf_innen_min_mm: f64,
}
#[derive(Clone, Copy, Default, Debug, Serialize)]
pub(super) struct Tiefe {
    pub dchar_0_mm: f64,
    pub dchar_n_mm: f64,
    pub k0: f64,
    pub deff_mm: f64,
    pub phase: &'static str,
}

impl Verlauf {
    pub fn aus(u: &Seite, p: &Parameter, dauer: f64) -> R<Self> {
        match u.art {
            Beflammung::Offen => {
                Err("Oberfläche als beflammt, geschützt oder abgewandt zuordnen.".into())
            }
            Beflammung::Abgewandt if !belegt(&u.begruendung) => {
                Err("Abschirmung über die ganze Branddauer belegen.".into())
            }
            Beflammung::Geschuetzt => Self::schutz(&u.schicht, p, dauer),
            _ => Ok(Self {
                art: u.art,
                ..Default::default()
            }),
        }
    }
    pub fn schutz(s: &Schicht, p: &Parameter, dauer: f64) -> R<Self> {
        use ArtSchutz::*;
        let (a, i) = (s.aussen_mm, s.innen_mm);
        if !belegt(&s.beleg)
            || !belegt(&s.montage)
            || !gueltig(a, 0.1, 1000.)
            || !gueltig(i, 0., 1000.)
            || !gueltig(s.fuge_mm, 0., 100.)
            || !gueltig(s.ecke_mm, 0., 1000.)
            || (!s.art.gips() && i > 0.)
        {
            return Err(
                "Bekleidung, Dicken, Fugen, Eckabbrand und Montage mit Quellen angeben.".into(),
            );
        }
        let (tch, tf, k2) = match s.art {
            Offen => return Err("Schutzsystem auswählen.".into()),
            GipsAH | GipsF => {
                let f = s.art == GipsF;
                if !gueltig(a, 5., 50.)
                    || i > 0.
                        && (!gueltig(i, 5., 50.)
                            || !gueltig(s.versatz_mm, 60., 1e4)
                            || !gueltig(s.raster_innen_mm, 1., s.raster_mm)
                            || s.fuge_mm > 2.)
                {
                    return Err("Bei zwei Gipslagen Stoßversatz ab 60 mm, enge Fugen und innere Befestigung höchstens im äußeren Raster vorsehen.".into());
                }
                let hp = a + i * if f { 0.8 } else { 0.5 };
                let start = 2.8 * hp - if s.fuge_mm > 2. { 23. } else { 14. };
                if start < 0. {
                    return Err("Für diese Gipslage ergibt sich keine belegte Schutzzeit. Beflammung direkt oder geprüftes System wählen.".into());
                }
                if f && s.fuge_mm > 2. {
                    return Err("Bei Gips F mit weiter Fuge zusätzlich Abbrandrate vor dem Abfallen durch Versuch nachweisen.".into());
                }
                if f {
                    (start, s.tf_min, 1. - 0.018 * if i > 0. { i } else { a })
                } else {
                    (start, start, 1.)
                }
            }
            Holz | Sperrholz => {
                if !gueltig(s.rho, 350., 1200.)
                    || a > 20.
                    || s.fuge_mm > 1.
                    || !gueltig(s.raster_mm, 1., (17. * a).min(200.))
                    || !gueltig(s.rand_mm, (1.5 * a).min(15.), 3. * a)
                    || !gueltig(s.d_mm, 1., 20.)
                {
                    return Err("Einlagige Holzbekleidung bis 20 mm mit Schrauben. Rohdichte, dichte Stöße, Raster und Randabstand nach 7.2 prüfen.".into());
                }
                let beta = if s.art == Sperrholz { 1. } else { 0.9 }
                    * (450. / s.rho).sqrt()
                    * (20. / a).sqrt();
                let start = a / beta;
                (start, start, 1.)
            }
            Steinwolle => {
                if a < 20.
                    || !gueltig(s.rho, 26., 1000.)
                    || !gueltig(s.schmelze_c, 1000., 5000.)
                    || s.fuge_mm > 0.
                {
                    return Err("Steinwolle dicht einpassen. Mindestens 20 mm, 26 kg/m³ und Schmelzpunkt ab 1 000 °C vorsehen.".into());
                }
                let k2 = 1. - 0.4 * ((a - 20.) / 25.).min(1.);
                (0.07 * (a - 20.) * s.rho.sqrt(), s.tf_min, k2)
            }
            Versuch => (s.tch_min, s.tf_min, s.k2),
        };
        if !gueltig(tch, 0., 1440.)
            || !gueltig(tf, tch - EPS, 1440.)
            || tf <= 0.
            || !gueltig(k2, 0., 1.)
        {
            return Err("Beginn, nicht früheres Versagen und Restabbrandrate der Bekleidung prüfen. Bei Gips F und Steinwolle tf aus Prüfung angeben.".into());
        }
        let mut r = Self {
            art: Beflammung::Geschuetzt,
            schutz: s.art,
            tch_min: tch,
            tf_min: tf.max(tch),
            k2,
            k3: 2.,
            dicke_mm: a + i,
            ..Default::default()
        };
        r.ta_min = r.ta(p.beta_n);
        let da = r.tiefe(dauer.min(r.tf_min), p.beta_0);
        let rest = (10. + da + s.ecke_mm).max(if s.art.holz() { 6. * s.d_mm } else { 0. });
        r.lf_min_mm = a + i + rest;
        if i > 0. {
            r.lf_innen_min_mm = i + rest
        }
        if !gueltig(s.lf_mm, r.lf_min_mm - EPS, 5000.)
            || i > 0. && !gueltig(s.lf_innen_mm, r.lf_innen_min_mm - EPS, 5000.)
            || !gueltig(s.raster_mm, 1., 1e4)
        {
            return Err(format!("Verankerung und Raster prüfen. Erforderliche Länge außen {:.2} mm, innen {:.2} mm.",r.lf_min_mm,r.lf_innen_min_mm));
        }
        Ok(r)
    }
    fn ta(&self, beta: f64) -> f64 {
        let (tf, tc) = (self.tf_min, self.tch_min);
        if (tf - tc).abs() <= EPS {
            (2. * tf).min(tf + 25. / (self.k3 * beta))
        } else {
            // Bei bereits 25 mm tiefem Abbrand entfällt die beschleunigte Phase.
            tf + (25. - (tf - tc) * self.k2 * beta).max(0.) / (self.k3 * beta)
        }
    }
    fn tiefe(&self, t: f64, beta: f64) -> f64 {
        match self.art {
            Beflammung::Abgewandt | Beflammung::Offen => 0.,
            Beflammung::Direkt => beta * t,
            Beflammung::Geschuetzt => {
                let ta = self.ta(beta);
                let reduziert = (t.min(self.tf_min) - self.tch_min).max(0.);
                let beschleunigt = (t.min(ta) - self.tf_min).max(0.);
                beta * (reduziert * self.k2 + beschleunigt * self.k3 + (t - ta).max(0.))
            }
        }
    }
    pub fn bei(&self, t: f64, p: &Parameter) -> Tiefe {
        let dchar_n_mm = self.tiefe(t, p.beta_n);
        let k0 = if self.art == Beflammung::Abgewandt {
            0.
        } else {
            (t / self.tch_min.max(20.)).min(1.)
        };
        let phase = match self.art {
            Beflammung::Abgewandt => "abgewandt",
            Beflammung::Direkt => "direkt",
            _ if t < self.tch_min => "geschützt",
            _ if t < self.tf_min => "reduziert",
            _ if t < self.ta_min => "beschleunigt",
            _ => "Regelabbrand",
        };
        Tiefe {
            dchar_0_mm: self.tiefe(t, p.beta_0),
            dchar_n_mm,
            k0,
            deff_mm: dchar_n_mm + p.d0_mm * k0,
            phase,
        }
    }
}
