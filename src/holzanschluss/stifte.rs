//! EC5 8.2.2 und 8.2.3. Johansen-Werte in N je Stift und Scherfuge.
//! Tabellenwerte werden weder bei Stahlblechen interpoliert noch bei
//! Seilwirkung addiert, bevor jeder einzelne Modus ermittelt wurde.
use super::*;

#[derive(Serialize)]
pub(super) struct Stift {
    pub d_eff_mm: f64,
    pub my_rk_nmm: f64,
    pub klein: bool,
    pub t_haupt_mm: f64,
    pub t_seite_mm: Option<f64>,
    pub blechanteil: Option<f64>,
    pub axiale_grenzen_kn: BTreeMap<&'static str, f64>,
    pub fax_rk_kn: f64,
    pub axialfaktor: f64,
    pub seil_max: f64,
    pub einzel_faktor: f64,
}
impl Stift {
    pub fn aus(v: &Eingabe, b: &Bild) -> R<Self> {
        let c = &v.stift;
        let d = c.d;
        let n = b.haupt.punkte_mm.len();
        let anzahl_fugen = b.fugen * n;
        if !quelle(&c.quelle)
            || c.art == Mittel::Offen
            || !gueltig(d, 6., 30.)
            || c.art.passung() && (d <= 6. || d >= 30.)
        {
            return Err("Verbindungsmittel mit Produktbeleg und gültigem Durchmesser angeben. Für Stabdübel und Passbolzen gilt 6 < d < 30 mm.".into());
        }
        let schraube = c.art == Mittel::Schraube;
        if v.de() {
            if c.art == Mittel::Bolzen && !c.bolzen_geeignet {
                return Err("Bei Bolzen zuerst die Eignung im Hinblick auf Steifigkeit und Formbeständigkeit belegen.".into());
            }
            if c.art == Mittel::Stabduebel
                && matches!(v.aufbau, Aufbau::BlechEin | Aufbau::BlechAussen)
            {
                return Err("DIN-NA zu 8.6 · Für äußere Stahlbleche sind anstelle von Stabdübeln Passbolzen mit vollem Schaft erforderlich.".into());
            }
            if !schraube && n != 1 && anzahl_fugen < 4 {
                return Err(
                    "DIN-NA zu 8.5 und 8.6 · Die Gruppe benötigt mindestens vier Scherflächen."
                        .into(),
                );
            }
        }
        if let Some(p) = &v.at {
            if n < p.min_stifte || anzahl_fugen < p.min_fugen {
                return Err(
                    "Österreichische Mindestzahl der Stifte oder Scherflächen unterschritten."
                        .into(),
                );
            }
        }
        let mut st = Self {
            d_eff_mm: d,
            my_rk_nmm: 0.,
            klein: false,
            t_haupt_mm: b.haupt.t_mm,
            t_seite_mm: b.lasche.as_ref().map(|t| t.t_mm),
            blechanteil: None,
            axiale_grenzen_kn: BTreeMap::new(),
            fax_rk_kn: 0.,
            axialfaktor: 1.,
            seil_max: 0.,
            einzel_faktor: if v.de() && !schraube && n == 1 {
                0.5
            } else {
                1.
            },
        };
        if schraube {
            st.schraube(v, b)?
        } else {
            if !gueltig(c.fu, 100., 2000.)
                || !gueltig(c.loch_holz_mm, d, d + if c.art.passung() { 0. } else { 1. })
            {
                return Err("Stahlzugfestigkeit und Bohrung im Holz prüfen. Stabdübel und Passbolzen verlangen eine passgenaue Bohrung.".into());
            }
            st.my_rk_nmm = 0.3 * c.fu * d.powf(2.6);
            if c.art.scheibe()
                && (!gueltig(c.scheibe_mm, 3. * d, 500.)
                    || !gueltig(c.scheibendicke_mm, 0.3 * d, 100.)
                    || !gueltig(c.scheibenloch_mm, d, c.scheibe_mm - EPS))
            {
                return Err("Unterlegscheibe mit mindestens 3 d Außendurchmesser und 0,3 d Dicke und passender Bohrung angeben.".into());
            }
            if c.seil {
                if c.art != Mittel::Bolzen {
                    return Err(
                        "Hier wird Seilwirkung nur bei Bolzen und Holzschrauben angesetzt.".into(),
                    );
                }
                if !gueltig(c.zug_rk_kn, 0.01, 1e5) {
                    return Err("Für die Seilwirkung den charakteristischen Zugwiderstand des Bolzens belegen.".into());
                }
                let washer = |a: f64, loch: f64, fc: f64| {
                    PI / 4. * (a * a - loch * loch).max(0.) * 3. * fc * 0.001
                };
                let scheibe =
                    |h: &Holz| washer(c.scheibe_mm, c.scheibenloch_mm.max(c.loch_holz_mm), h.fc90);
                st.axiale_grenzen_kn.insert("Bolzenzug", c.zug_rk_kn);
                if !matches!(v.aufbau, Aufbau::BlechAussen | Aufbau::HolzZwei) {
                    st.axiale_grenzen_kn
                        .insert("Scheibe am Hauptholz", scheibe(&v.haupt));
                }
                if v.aufbau.holz() {
                    st.axiale_grenzen_kn
                        .insert("Scheibe an Holzlasche", scheibe(&v.lasche.holz));
                } else if v.aufbau != Aufbau::BlechInnen {
                    let wirksam = (12. * v.lasche.t_mm).min(4. * d);
                    let ring = washer(wirksam, c.loch_stahl_mm.max(c.loch_holz_mm), v.haupt.fc90);
                    st.axiale_grenzen_kn.insert("Stahlblech am Holz", ring);
                }
                st.seil_max = 0.25
            }
        }
        if !v.aufbau.holz() {
            let luft = c.loch_stahl_mm - d;
            let max = if c.art.passung() && v.de() {
                1.
            } else {
                (0.1 * d).max(2.)
            };
            if !gueltig(luft, 0., max) {
                return Err("Stahlbohrung und zulässiges Lochspiel prüfen.".into());
            }
            if v.aufbau != Aufbau::BlechInnen {
                let verh = v.lasche.t_mm / d;
                if verh > 0.5 && luft + EPS >= 0.1 * d {
                    return Err("Außenblech über 0,5 d · Für den Dickblechanteil muss das Lochspiel kleiner als 0,1 d sein.".into());
                }
                st.blechanteil = Some((2. * verh - 1.).clamp(0., 1.));
            }
        }
        if let Some(p) = &v.at {
            st.seil_max = st.seil_max.min(p.max_seil)
        }
        if !st.axiale_grenzen_kn.is_empty() {
            st.fax_rk_kn = st
                .axiale_grenzen_kn
                .values()
                .copied()
                .fold(f64::INFINITY, f64::min)
                * st.axialfaktor;
        }
        Ok(st)
    }
    fn schraube(&mut self, v: &Eingabe, b: &Bild) -> R<()> {
        let c = &v.stift;
        let z = &c.schraube;
        let d = c.d;
        let n = b.haupt.punkte_mm.len();
        if b.fugen != 1
            || n < 2
            || d > 12.
            || !gueltig(z.kern_mm / d, 0.6 - 1e-10, 0.75 + 1e-10)
            || !gueltig(z.eindringung_mm, 6. * d, b.haupt.t_mm)
            || !gueltig(z.gewinde_mm, 6. * d, z.eindringung_mm)
            || !gueltig(
                z.glatter_anteil_mm,
                0.,
                z.eindringung_mm - z.gewinde_mm + EPS,
            )
            || !gueltig(z.my_rk_nmm, 1., 1e8)
            || !gueltig(z.kopf_mm, d, 100.)
        {
            return Err("Einschnittig mindestens zwei Schrauben nach EN 14592 mit d = 6 bis 12 mm angeben. Kern, Schaft, Gewinde ab 6 d, Kopfdurchmesser und charakteristisches Fließmoment prüfen.".into());
        }
        if !z.vorgebohrt
            || !quelle(&z.bohrbeleg)
            || z.quer_blech_rd_kn.is_some_and(|x| !gueltig(x, 0.001, 1e8))
            || !gueltig(z.fuehrung_mm, 0.1, d)
            || z.selbstbohrend && z.fuehrung_mm > z.kern_mm + EPS
        {
            return Err("Dieses Verfahren setzt vorgebohrte Schrauben voraus. Führungsloch im Gewindebereich nach 10.4.5 bzw. Produktbeleg prüfen.".into());
        }
        if (!v.aufbau.holz() && z.kopf_mm <= c.loch_stahl_mm) || z.kopf_mm < d {
            return Err("Der Schraubenkopf muss die Bohrung überdecken.".into());
        }
        self.d_eff_mm = if z.gleich_d && z.glatter_anteil_mm >= 4. * d {
            d
        } else {
            1.1 * z.kern_mm
        };
        self.klein = self.d_eff_mm <= 6.;
        self.my_rk_nmm = z.my_rk_nmm;
        self.t_haupt_mm = z.eindringung_mm;
        if !(c.seil || z.zug) {
            return Ok(());
        }
        if b.haupt.t_mm < 12. * d || b.lasche.as_ref().is_some_and(|x| x.t_mm < 12. * d) {
            return Err("Für axial beanspruchte Schrauben setzt Tabelle 8.6 hier mindestens 12 d Holzdicke voraus.".into());
        }
        if !gueltig(c.zug_rk_kn, 0.01, 1e5) || z.zug && !gueltig(z.stahl_rd_kn, 0.001, c.zug_rk_kn)
        {
            return Err("Zugwiderstand der Schraube und bei Zugbeanspruchung auch den belegten Bemessungswiderstand des Stahlteils angeben.".into());
        }
        let l = z.gewinde_mm;
        let fax = 0.52 * d.powf(-0.5) * l.powf(-0.1) * v.haupt.rho.powf(0.8);
        let auszug = fax * d * l * (d / 8.).min(1.);
        self.axiale_grenzen_kn
            .insert("Gewindeauszug", auszug * 0.001);
        self.axiale_grenzen_kn.insert("Schaftzug", c.zug_rk_kn);
        if v.aufbau.holz() {
            if !gueltig(z.fhead, 0.01, 1000.) || !gueltig(z.rho_a, 100., 1000.) {
                return Err("Kopfdurchziehparameter und Bezugsrohdichte aus der Leistungserklärung angeben.".into());
            }
            let kopf = z.fhead * z.kopf_mm.powi(2) * (v.lasche.holz.rho / z.rho_a).powf(0.8);
            self.axiale_grenzen_kn
                .insert("Kopfdurchziehen", kopf * 0.001);
        } else {
            if !gueltig(z.kopfabriss_rk_kn, c.zug_rk_kn + EPS, 1e5) {
                return Err(
                    "Stahlblech · Kopfabreißwiderstand oberhalb des Schaftzugwiderstands belegen."
                        .into(),
                );
            }
            self.axiale_grenzen_kn
                .insert("Kopfabriss", z.kopfabriss_rk_kn);
        }
        self.axialfaktor = (n as f64).powf(-0.1);
        self.seil_max = if c.seil { 1. } else { 0. };
        Ok(())
    }

    pub fn axial_rd(&self, v: &Eingabe, dauer: Zeit) -> f64 {
        if v.stift.art != Mittel::Schraube || !v.stift.schraube.zug {
            return 0.;
        }
        let mut k = v.haupt.kmod(dauer, v.de());
        if v.aufbau.holz() {
            k = k.min(v.lasche.holz.kmod(dauer, v.de()))
        }
        (self.fax_rk_kn * k / v.gamma_v()).min(v.stift.schraube.stahl_rd_kn * self.axialfaktor)
    }
}

#[derive(Serialize, Clone)]
pub(super) struct Modus {
    pub gl: &'static str,
    pub johansen_kn: f64,
    pub seil_kn: f64,
    pub rk_kn: f64,
}
#[derive(Serialize, Clone)]
pub(super) struct Fuge {
    pub winkel_grad: [Option<f64>; 2],
    pub fh_mpa: [Option<f64>; 2],
    pub modi: Vec<Modus>,
    pub massgebend: Vec<&'static str>,
    pub rk_kn: f64,
}
fn winkel([x, y]: [f64; 2]) -> f64 {
    if x.abs() + y.abs() < 1e-10 {
        PI / 2.
    } else {
        y.abs().atan2(x.abs())
    }
}
impl Stift {
    fn lochleibung(&self, h: &Holz, alpha: f64) -> f64 {
        let d = self.d_eff_mm;
        let f0 = 0.082 * (1. - 0.01 * d) * h.rho;
        if self.klein {
            f0
        } else {
            f0 / ((1.35 + 0.015 * d) * alpha.sin().powi(2) + alpha.cos().powi(2))
        }
    }
    pub fn tragen(&self, v: &Eingabe, b: &Bild, f: [f64; 2], zug: bool) -> Fuge {
        let haupt = winkel(f);
        let seite = b.lasche.as_ref().map(|x| winkel(x.lokal(f)));
        let fh = self.lochleibung(&v.haupt, haupt);
        let fs = seite.map(|x| self.lochleibung(&v.lasche.holz, x));
        let mut modi = vec![];
        let d = self.d_eff_mm;
        let t = self.t_haupt_mm;
        let my = self.my_rk_nmm;
        let mut modus = |gl: &'static str, j: f64, seil: bool| {
            let johansen_kn = j * 0.001;
            // Die bereits für äußeren Zug verwendete Auszugskapazität
            // wird nicht ein zweites Mal als Seilwirkung verbraucht.
            let seil_kn = if seil && !zug {
                (0.25 * self.fax_rk_kn).min(self.seil_max * johansen_kn)
            } else {
                0.
            };
            modi.push(Modus {
                gl,
                johansen_kn,
                seil_kn,
                rk_kn: johansen_kn + seil_kn,
            });
        };
        let mut interpolation = None;
        if let (Some(t1), Some(f1)) = (self.t_seite_mm, fs) {
            let t2 = t;
            let f2 = fh;
            let beta = f2 / f1;
            let ein_gelenk = |a: f64, x: f64, y: f64| {
                let r = y / x;
                1.05 * x * a * d / (2. + r)
                    * ((2. * r * (1. + r) + 4. * r * (2. + r) * my / (x * d * a * a)).sqrt() - r)
            };
            let zwei_gelenke = 1.15 * (2. * beta / (1. + beta)).sqrt() * (2. * my * f1 * d).sqrt();
            if b.fugen == 1 {
                let r = t2 / t1;
                modus("8.6 a", f1 * t1 * d, false);
                modus("8.6 b", f2 * t2 * d, false);
                modus(
                    "8.6 c",
                    f1 * t1 * d / (1. + beta)
                        * ((beta + 2. * beta * beta * (1. + r + r * r) + beta.powi(3) * r * r)
                            .sqrt()
                            - beta * (1. + r)),
                    true,
                );
                modus("8.6 d", ein_gelenk(t1, f1, f2), true);
                modus("8.6 e", ein_gelenk(t2, f2, f1), true);
                modus("8.6 f", zwei_gelenke, true);
            } else {
                modus("8.7 g", f1 * t1 * d, false);
                modus("8.7 h", 0.5 * f2 * t2 * d, false);
                modus("8.7 j", ein_gelenk(t1, f1, f2), true);
                modus("8.7 k", zwei_gelenke, true);
            }
        } else {
            let x = fh * t * d;
            let gelenk = x * ((2. + 4. * my / (fh * d * t * t)).sqrt() - 1.);
            let duenn = 1.15 * (2. * my * fh * d).sqrt();
            let dick = 2.3 * (my * fh * d).sqrt();
            if v.aufbau == Aufbau::BlechInnen {
                modus("8.11 f", x, false);
                modus("8.11 g", gelenk, true);
                modus("8.11 h", dick, true);
            } else {
                let w = self.blechanteil.unwrap_or_default();
                if w < 1. {
                    if b.fugen == 1 {
                        modus("8.9 a", 0.4 * x, false);
                        modus("8.9 b", duenn, true)
                    } else {
                        modus("8.12 j", 0.5 * x, false);
                        modus("8.12 k", duenn, true)
                    }
                }
                if w > 0. {
                    if b.fugen == 1 {
                        modus("8.10 c", x, false);
                        modus("8.10 d", gelenk, true);
                        modus("8.10 e", dick, true)
                    } else {
                        modus("8.13 l", 0.5 * x, false);
                        modus("8.13 m", dick, true)
                    }
                }
                if w > 0. && w < 1. {
                    interpolation = Some(w)
                }
            }
        }
        let minimum = |m: &[Modus]| {
            let a = m
                .iter()
                .min_by(|a, b| a.rk_kn.total_cmp(&b.rk_kn))
                .expect("mindestens zwei Johansen-Modi");
            (a.gl, a.rk_kn)
        };
        let (massgebend, rk_kn) = if let Some(w) = interpolation {
            let (g1, r1) = minimum(&modi[..2]);
            let (g2, r2) = minimum(&modi[2..]);
            (vec![g1, g2], (1. - w) * r1 + w * r2)
        } else {
            let (g, r) = minimum(&modi);
            (vec![g], r)
        };
        Fuge {
            winkel_grad: [Some(haupt.to_degrees()), seite.map(f64::to_degrees)],
            fh_mpa: [Some(fh), fs],
            modi,
            massgebend,
            rk_kn,
        }
    }
}
