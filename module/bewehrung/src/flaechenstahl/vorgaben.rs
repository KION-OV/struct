use super::*;
use sha2::{Digest, Sha256};

fn bereich(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && (lo..=hi).contains(&v)
}
fn text(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 4096
        && !s.chars().any(|c| c.is_control() && !c.is_whitespace())
}

impl Regeln {
    fn de(wand: bool, dg: f64) -> Self {
        Self {
            gamma_c: 1.5,
            gamma_s: 1.15,
            alpha_cc: 0.85,
            // Gerissene Druckstreben. Unterer Wert für starke Rissbildung.
            nu_strut: 0.875,
            crdc: 0.15 / 1.5,
            schub_k1: 0.12,
            v_600: 0.0525 / 1.5,
            v_800: 0.0375 / 1.5,
            c_char: 0.6,
            c_qp: 0.45,
            s_char: 0.8,
            kt: 0.4,
            riss_k3: 0.,
            riss_k14: 1. / 3.6,
            licht_k1: 1.,
            licht_k2: if dg > 16. { 5. } else { 0. },
            max_bewehrung: if wand { 0.04 } else { 0.08 },
            platte_quer: 0.2,
            platte_s: 250.,
            platte_sh: 1.,
            wand_v: 0.0015,
            wand_v_n: 0.15,
            wand_h: 0.,
            wand_h_v: 0.20,
            wand_h_phi: 0.25,
            wand_s_v: 300.,
            wand_ks_v: 2.,
            wand_s_h: 350.,
            wand_ks_h: 0.,
            ..Self::default()
        }
    }

    fn pruefen(&self, v: &Eingabe) -> R<()> {
        let de = v.land == "DE";
        if de && self != &Self::de(v.wand, v.korndurchmesser) {
            return Err("Deutsches Ortbetonprofil nach Änderung von Bauteilart oder Größtkorn erneut einsetzen.".into());
        }
        let grenzen = &[
            (self.gamma_c, 1., 2.5, "γC"),
            (self.gamma_s, 1., 2., "γS"),
            (self.alpha_cc, 0.5, 1., "αcc"),
            (self.nu_strut, 0.2, 1.25, "ν′"),
            (self.crdc, 0.025, 0.3, "CRd,c"),
            (self.schub_k1, 0., 0.4, "k1 für Schub"),
            (self.v_600, 0.005, 0.1, "vmin bis 600 mm"),
            (self.v_800, 0.005, 0.1, "vmin ab 800 mm"),
            (self.c_char, 0.1, 1., "σc / fck charakteristisch"),
            (self.c_qp, 0.1, self.c_char, "σc / fck quasi-ständig"),
            (self.s_char, 0.1, 1., "σs / fyk"),
            (self.kt, 0.1, 0.6, "kt"),
            (self.riss_k3, 0., 10., "k3"),
            (self.riss_k14, 0.02, 1.5, "Produkt k1 k2 k4"),
            (self.licht_k1, 0.5, 3., "k1 für Stababstand"),
            (self.licht_k2, 0., 32., "k2 für Stababstand"),
            (self.max_bewehrung, 0.001, 0.1, "As,max/Ac"),
        ];
        for &(x, a, b, t) in grenzen {
            if !bereich(x, a, b) {
                return Err(format!(
                    "Beiwert {t} prüfen. Bereich {} bis {}.",
                    dez(a),
                    dez(b)
                ));
            }
        }
        if v.wand {
            if !bereich(self.wand_v, 0.0001, self.max_bewehrung)
                || !bereich(self.wand_v_n, 0., 1.)
                || !bereich(self.wand_h, 0., self.max_bewehrung)
                || !bereich(self.wand_h_v, 0., 1.)
                || self.wand_h + self.wand_h_v <= 0.
                || !bereich(self.wand_h_phi, 0., 1.)
                || !bereich(self.wand_s_v, 30., 600.)
                || !bereich(self.wand_ks_v, 0., 10.)
                || !bereich(self.wand_s_h, 30., 600.)
                || !bereich(self.wand_ks_h, 0., 10.)
            {
                return Err("Grenzen für vertikale und horizontale Wandbewehrung prüfen.".into());
            }
        } else if !bereich(self.platte_quer, 0.05, 1.)
            || !bereich(self.platte_s, 50., 600.)
            || !bereich(self.platte_sh, 0., 10.)
            || (!de
                && (!bereich(self.platte_min, 0., 0.02)
                    || !bereich(self.platte_fct, 0., 1.)
                    || self.platte_min + self.platte_fct <= 0.))
        {
            return Err("Grenzen für die Plattenbewehrung prüfen.".into());
        }
        Ok(())
    }
}

/// Je Lage [Stabdurchmesser, Teilung, Stabachse von der eigenen Außenseite].
/// Die beiden Richtungen berühren sich nur an ihren Kreuzungspunkten.
pub fn lagen(v: &Eingabe, dicke_mm: f64) -> R<[[f64; 3]; 4]> {
    if !bereich(dicke_mm, 60., 2000.) {
        return Err("Bauteildicke in mm prüfen. Rechenbereich 60 bis 2.000 mm.".into());
    }
    if !bereich(v.rand_mm, 1., 500.) || v.deckung_mm.iter().any(|&d| !bereich(d, 1., 500.)) {
        return Err("Deckungen unten, oben und am Rand in mm ergänzen.".into());
    }
    let mut result = [[0.; 3]; 4];
    let mut platz = dicke_mm;
    for seite in 0..2 {
        let mut a = v.deckung_mm[seite];
        for reihe in 0..2 {
            let i = seite * 2 + (reihe + usize::from(v.aussen_y[seite])) % 2;
            let phi = v.stab_mm[i];
            let s = v.teilung_mm[i];
            if !bereich(phi, 5., 32.) || !bereich(s, phi + 20., 1000.) {
                return Err(format!(
                    "{} · Durchmesser 5 bis 32 mm und lichte Teilung mindestens 20 mm prüfen.",
                    LAGEN[i]
                ));
            }
            result[i] = [phi, s, a + phi / 2.];
            a += phi;
        }
        if a > dicke_mm / 2. {
            return Err("Die Bewehrung einer Seite reicht über die Mittelebene hinaus.".into());
        }
        platz -= a;
    }
    if platz < 20. - 1e-8 {
        return Err(
            "Zwischen den beiden Bewehrungspaketen fehlen mindestens 20 mm lichter Abstand.".into(),
        );
    }
    Ok(result)
}

/// Mindestbewehrung für das Rissmoment eines 1-m-Streifens mit dem
/// Mittelwert der Betonzugfestigkeit. Zustand II bei σs = fyk.
/// Dreieckförmige elastische Druckzone. Je nach Betonsorte können
/// zusätzliche projektbezogene Untergrenzen maßgebend werden.
fn rissmoment(h: f64, d: f64, fctm: f64, fy: f64, ec: f64) -> f64 {
    let m = fctm * 1000. * h * h / 6.;
    let mut a = 0.;
    let mut b = d;
    for _ in 0..52 {
        let x = (a + b) * 0.5;
        let druck = 0.5 * 1000. * x * ec * (fy / 200000.) * x / (d - x);
        if druck * (d - x / 3.) < m {
            a = x;
        } else {
            b = x;
        }
    }
    m / ((d - (a + b) / 6.) * fy)
}

impl Eingabe {
    /// Ungünstigster lichter Abstand für das ganze Paket, auch zwischen
    /// den beiden einander gegenüberliegenden Bewehrungslagen.
    pub fn min_licht_mm(&self) -> f64 {
        self.min_licht_fuer_mm(self.stab_mm.into_iter().fold(0., f64::max))
    }

    /// Gleiche Regeln wie für den Paketabstand, mit dem tatsächlichen
    /// Durchmesser der parallel verlaufenden Stäbe dieser Lage.
    pub fn min_licht_fuer_mm(&self, durchmesser_mm: f64) -> f64 {
        let (k1, k2) = if self.land == "DE" {
            (1., if self.korndurchmesser > 16. { 5. } else { 0. })
        } else {
            (self.regeln.licht_k1, self.regeln.licht_k2)
        };
        20f64
            .max(self.korndurchmesser + k2)
            .max(k1 * durchmesser_mm)
    }
    pub(super) fn zuordnen(&mut self, land: &str, region: &str) {
        let wechsel = self.land != land || self.region.trim() != region.trim();
        self.regeln = if land == "DE" {
            Regeln::de(self.wand, self.korndurchmesser)
        } else {
            Regeln::default()
        };
        if wechsel {
            self.verbundgrenze_de = None;
            self.rissfaelle.clear();
            self.norm.clear();
            self.quelle.clear();
            self.nachweis.clear();
            self.zwang.clear();
            self.verankerung.clear();
        }
        self.land = land.into();
        self.region = region.trim().into();
        self.stand.clear();
        if land == "DE" {
            self.fyk = 500.;
            if self.norm.is_empty() {
                self.norm =
                    "DIN EN 1992-1-1:2011-01 und DIN EN 1992-1-1/NA:2013-04 mit NA/A1:2015-12 · Generation 1".into();
            }
        }
    }

    pub(super) fn signatur(&self, h: f64) -> String {
        let mut e = self.clone();
        e.stand.clear();
        format!(
            "sha256:{:x}",
            Sha256::digest(serde_json::to_vec(&("flaechenstahl/1", e, h)).unwrap_or_default())
        )
    }

    pub(super) fn daten(&self, h: f64, land: &str, region: &str) -> R<Querschnitt> {
        if !matches!(land, "DE" | "AT")
            || !text(region)
            || self.land != land
            || self.region != region.trim()
        {
            return Err(
                "Land und Bundesland aus dem Fachstand übernehmen und Regeln zuordnen.".into(),
            );
        }
        if self
            .verbundgrenze_de
            .as_ref()
            .is_some_and(|s| land != "DE" || !text(s) || !text(&self.verankerung))
        {
            return Err("Für die Begrenzung nach DIN NA 7.3.4 (3) Einzelstäbe im Verbund sowie Verankerung belegen. Nur beim deutschen Ansatz zulässig.".into());
        }
        if !text(&self.norm)
            || !text(&self.quelle)
            || !text(&self.nachweis)
            || !text(&self.zwang)
            || !text(&self.exposition)
        {
            return Err("Normausgaben, Quellen der Kennwerte, Geltung, Exposition und Angaben zum Zwang belegen.".into());
        }
        if self.verankerung.len() > 4096 {
            return Err("Beleg zur Zugkraftdeckung kürzen.".into());
        }
        let de = land == "DE";
        let geo = lagen(self, h)?;
        let r = &self.regeln;
        r.pruefen(self)?;
        if !bereich(self.fck, 12., 50.)
            || !bereich(self.fctm, 0.5, 6.)
            || !bereich(self.fct_eff, 0.1, 6.)
            || !bereich(self.ecm, 12000., 50000.)
            || !bereich(self.fyk, 400., 600.)
            || (de && self.fyk != 500.)
            || !bereich(self.eps_ud, 1000. * self.fyk / (200000. * r.gamma_s), 50.)
        {
            return Err("Baustoffe prüfen. Normalbeton mit fck zwischen 12 und 50 MPa, Es = 200 GPa. Deutsches Profil nur für B500.".into());
        }
        if de {
            let tab = [
                (12., 1.6),
                (16., 1.9),
                (20., 2.2),
                (25., 2.6),
                (30., 2.9),
                (35., 3.2),
                (40., 3.5),
                (45., 3.8),
                (50., 4.1),
            ];
            if !tab.contains(&(self.fck, self.fctm)) {
                return Err("DE · fck und fctm stimmen nicht mit der gewählten Normalbetonklasse in Tabelle 3.1 überein.".into());
            }
        }
        if !bereich(self.phi_eff, 0., 12.)
            || !bereich(self.w_max, 0.01, if de { 0.4 } else { 0.6 })
            || !bereich(self.c_soll, 5., 200.)
            || !bereich(self.korndurchmesser, 1., 90.)
            || self.zusatzprofil.iter().any(|&x| !bereich(x, 0., 100000.))
        {
            return Err("Effektive Kriechzahl, Rissgrenze, Deckung, Größtkorn oder Mindeststahl je Lage prüfen.".into());
        }
        if !de && !bereich(self.mindestdicke, 60., 2000.) {
            return Err("AT · Anzuwendende Mindestbauteildicke in mm angeben.".into());
        }
        let a = geo.map(|[phi, s, _]| stahlflaeche(phi, s));
        let achse = geo.map(|g| g[2]);
        let d = achse.map(|x| h - x);
        let z = std::array::from_fn(|i| {
            if i < 2 {
                1. - 2. * achse[i] / h
            } else {
                2. * achse[i] / h - 1.
            }
        });
        let s_max = std::array::from_fn(|i| {
            let (abs, k) = if self.wand {
                if i % 2 == 1 {
                    (r.wand_s_v, r.wand_ks_v)
                } else {
                    (r.wand_s_h, r.wand_ks_h)
                }
            } else if de {
                // Für beide Richtungen wird der engere Hauptstabwert angesetzt.
                return h.clamp(150., 250.);
            } else {
                (r.platte_s, r.platte_sh)
            };
            if k > 0. {
                abs.min(k * h)
            } else {
                abs
            }
        });
        let licht = h - self.deckung_mm.iter().sum::<f64>() - self.stab_mm.iter().sum::<f64>();
        let fcd = self.fck * r.alpha_cc / r.gamma_c;
        let as_biegung = std::array::from_fn(|i| {
            if self.wand {
                0.
            } else if de {
                rissmoment(h, d[i], self.fctm, self.fyk, self.ecm)
            } else {
                r.platte_min.max(r.platte_fct * self.fctm / self.fyk) * 1000. * d[i]
            }
        });
        let (rissfaelle, untergrenze) = zwang::rechnen(self, h)?;
        Ok(Querschnitt {
            h,
            fyd: self.fyk / r.gamma_s,
            fcd,
            fcd_feld: 0.6 * r.nu_strut * fcd,
            a,
            d,
            r: z,
            achse,
            s_max,
            a_max: h * 1000. * r.max_bewehrung,
            licht,
            as_biegung,
            untergrenze,
            rissfaelle,
        })
    }

    pub(super) fn querschnitt(&self, h: f64, land: &str, region: &str) -> R<Querschnitt> {
        let q = self.daten(h, land, region)?;
        if self.stand != self.signatur(h) {
            return Err(
                "Eingaben für die aktuelle Dicke und den geltenden Fachstand bestätigen.".into(),
            );
        }
        Ok(q)
    }

    pub(super) fn konstruktion(&self, q: &Querschnitt, out: &mut Ergebnis) {
        let de = self.land == "DE";
        let r = &self.regeln;
        let hmin = if !de {
            self.mindestdicke
        } else if !self.wand {
            70.
        } else if self.durchlaufend && self.fck >= 16. {
            100.
        } else {
            120.
        };
        if q.h < hmin {
            out.fehler
                .push(format!("Bauteildicke kleiner als {} mm.", dez(hmin)));
        }
        if self.synthetisch {
            out.offen
                .push("Synthetische Eingaben zur Softwareprüfung. Keine Projektwerte.".into())
        }
        if zwang::frueh(self) {
            out.offen.push("Früher Rissabschluss mit gesonderter Zugfestigkeit. Die rechtzeitige Mitteilung der Betonanforderungen an die Ausführenden fachlich prüfen.".into());
        }
        if self
            .deckung_mm
            .into_iter()
            .chain([self.rand_mm])
            .any(|x| x < self.c_soll)
        {
            out.fehler.push(format!(
                "Deckung kleiner als das geforderte Nennmaß von {} mm.",
                dez(self.c_soll)
            ));
        }
        if q.licht + 1e-8 < self.min_licht_mm() {
            out.fehler
                .push("Lichter Abstand zwischen den Bewehrungspaketen zu klein.".into());
        }
        for i in 0..4 {
            let d = self.stab_mm[i];
            if out.raster_mm[i].is_some()
                && self.teilung_mm[i] - d + 1e-8 < self.min_licht_fuer_mm(d)
            {
                out.fehler.push(format!(
                    "{} · Lichter Abstand {} mm. Erforderlich sind mindestens {} mm.",
                    LAGEN[i],
                    dez(self.teilung_mm[i] - d),
                    dez(self.min_licht_fuer_mm(d))
                ));
            }
            if out.raster_mm[i].is_some() && self.teilung_mm[i] > q.s_max[i] + 1e-8 {
                out.fehler.push(format!(
                    "{} · Stababstand über {} mm.",
                    LAGEN[i],
                    dez(q.s_max[i])
                ));
            }
            if self.wand && i % 2 == 0 && d < self.stab_mm[i + 1] * r.wand_h_phi {
                out.fehler.push(format!(
                    "{} · Durchmesser der Horizontalstäbe zu klein.",
                    LAGEN[i]
                ));
            }
        }
        for j in 0..2 {
            if out.vorhanden[j].is_some()
                && out.vorhanden[j + 2].is_some()
                && q.a[j] + q.a[j + 2] > q.a_max + 1e-8
            {
                out.fehler.push(format!(
                    "{} · Beide Seiten zusammen überschreiten As,max von {} mm²/m.",
                    ["x", "y"][j],
                    dez(q.a_max)
                ));
            }
        }
        if self.wand {
            if out.vorhanden[1].is_some()
                && out.vorhanden[3].is_some()
                && (q.a[1] - q.a[3]).abs() > 0.01
            {
                out.offen.push("Vertikalstahl auf beide Wandseiten unterschiedlich verteilt. Aufteilung begründen.".into());
            }
            if out.vorhanden[1].is_some()
                && out.vorhanden[3].is_some()
                && q.a[1] + q.a[3] >= 0.02 * 1000. * q.h
            {
                out.offen.push(
                    "Hoher vertikaler Bewehrungsgrad. Querbewehrung nach den Stützenregeln prüfen."
                        .into(),
                );
            } else if !de
                || [1, 3]
                    .iter()
                    .any(|&i| self.stab_mm[i] > 16. || q.achse[i] < 2.5 * self.stab_mm[i])
            {
                out.offen.push(
                    "Halterung durch Querbewehrung, S-Haken und Randsicherung nach 9.6.4 prüfen."
                        .into(),
                );
            }
            out.offen.push("Aussteifung, Imperfektionen, Schlankheit, Theorie II. Ordnung und Wandränder im Gebäudemodell nachweisen.".into());
        } else {
            out.offen.push("Auflager und Randstreifen, Eckverankerung, freie Ränder, Durchstanzen und Bewehrung an Öffnungen separat prüfen.".into());
        }
        if de && self.w_max > 0.3 {
            let code = self.exposition.trim().to_ascii_uppercase();
            if code != "X0" && code != "XC1" {
                out.fehler.push("DE · Für diese Exposition ist keine Rissgrenze über 0,3 mm im hinterlegten Profil vorgesehen.".into());
            }
        }
        out.offen.push("Globalen Verformungsnachweis, Deckungsbemessung, Lastabtrag, Singularitäten und Netzkonvergenz gesondert beurteilen.".into());
        out.offen.push("Die Rechnung gilt für orthogonale, durchlaufende Lagen außerhalb von Diskontinuitätsbereichen. Stöße, Verankerung und tatsächliche Stablage am Detail prüfen.".into());
    }
}

#[cfg(test)]
pub(super) fn pruefeingabe(land: &str, wand: bool) -> Eingabe {
    let mut v = Eingabe {
        wand,
        rand_mm: 35.,
        stab_mm: [12.; 4],
        teilung_mm: [125.; 4],
        deckung_mm: [35.; 2],
        fck: 30.,
        fctm: 2.9,
        fct_eff: 2.9,
        ecm: 33000.,
        fyk: 500.,
        eps_ud: 25.,
        korndurchmesser: 16.,
        c_soll: 35.,
        exposition: "XC2".into(),
        w_max: 0.3,
        phi_eff: 1.5,
        mindestdicke: 120.,
        ..Eingabe::default()
    };
    v.zuordnen(land, if land == "DE" { "Bayern" } else { "Tirol" });
    v.synthetisch = true;
    v.norm = format!("EC2, erste Generation · {land} · synthetischer Prüfstand");
    v.quelle = "Testannahmen 3, 6, 7, 8 und 9. Keine verbindlichen nationalen Werte.".into();
    v.nachweis = "Reiner Softwarevergleich ohne baurechtliche Gültigkeit.".into();
    v.zwang = "Keine Zwangseinwirkungen im Kontrollmodell.".into();
    v.verankerung = "Testannahme. Alle Stäbe über den maßgebenden Schnitt hinaus geführt.".into();
    if land == "AT" {
        // Absichtlich synthetisch und ausschließlich für Tests kompiliert.
        v.regeln = Regeln {
            gamma_c: 1.5,
            gamma_s: 1.15,
            alpha_cc: 1.,
            nu_strut: 0.88,
            crdc: 0.12,
            schub_k1: 0.15,
            v_600: 0.035,
            v_800: 0.035,
            c_char: 0.6,
            c_qp: 0.45,
            s_char: 0.8,
            kt: 0.4,
            riss_k3: 3.4,
            riss_k14: 0.8 * 0.425,
            licht_k1: 1.,
            licht_k2: 5.,
            max_bewehrung: 0.04,
            platte_min: 0.0013,
            platte_fct: 0.26,
            platte_quer: 0.2,
            platte_s: 250.,
            platte_sh: 2.,
            wand_v: 0.002,
            wand_v_n: 0.,
            wand_h: 0.001,
            wand_h_v: 0.25,
            wand_h_phi: 0.25,
            wand_s_v: 300.,
            wand_ks_v: 3.,
            wand_s_h: 300.,
            wand_ks_h: 0.,
        };
    }
    v.stand = v.signatur(240.);
    v
}
