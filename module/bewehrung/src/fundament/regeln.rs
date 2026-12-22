use super::*;
fn k(a: f64) -> f64 {
    if a <= 0.5 {
        0.45
    } else if a <= 1. {
        0.45 + 0.30 * (a - 0.5)
    } else if a <= 3. {
        0.60 + 0.10 * (a - 1.)
    } else {
        0.8
    }
}
impl National {
    pub fn v_min(&self, d: f64, fck: f64) -> f64 {
        let k = (1. + (200. / d).sqrt()).min(2.);
        (self.v600 + (self.v800 - self.v600) * ((d - 600.) / 200.).clamp(0., 1.))
            * k.powf(1.5)
            * fck.sqrt()
    }
    pub fn min_licht(&self, phi: f64, dg: f64) -> f64 {
        (self.k1 * phi).max(dg + self.k2).max(20.)
    }
    fn pruefen(&self, f: &Fundament) -> R<()> {
        for (t, x, a, b) in [
            ("γC", self.gamma_c, 1., 2.5),
            ("γS", self.gamma_s, 1., 2.),
            ("αcc", self.acc, 0.3, 1.),
            ("αct für Verbund", self.act_b, 0.3, 1.),
            ("guter Verbundbereich", self.verbund_unten, 1., 1000.),
            ("Dickenuntergrenze", self.mindestdicke, 1., 5000.),
            ("Mindestdurchmesser", self.phi_min, 4., 32.),
            ("Höchstteilung", self.abstand, 20., 500.),
            ("k1", self.k1, 0.5, 4.),
            ("k2", self.k2, 0., 50.),
            ("As,max", self.as_max, 0.001, 0.12),
            ("Queranteil", self.quer_min, 0., 1.),
            ("x/d", self.xi, 0.1, 0.60),
            ("CRd,c für Querkraft", self.c_schub, 0.02, 0.25),
            ("CRd,c für Durchstanzen", self.c_stanz, 0.02, 0.25),
            ("vmin bis 600 mm", self.v600, 0.001, 0.15),
            ("vmin ab 800 mm", self.v800, 0.001, 0.15),
            ("ρ-Grenze", self.rho_max, 0.0001, 0.02),
            ("βmin", self.beta_min, 1., 5.),
            ("kx", self.k_stanz[0], 0.01, 2.),
            ("ky", self.k_stanz[1], 0.01, 2.),
            ("vRd,max / vRd,c", self.vmax, 0., 5.),
            ("vRd,max am Rand", self.vmax_rand, 0., 100.),
            ("Anteil abziehbarer Sohldruck", self.entlastung, 0., 1.),
            ("k3", self.riss_k3, 0., 10.),
            ("k1 k2 k4", self.riss_k14, 0.01, 2.),
            ("kt", self.kt, 0.01, 0.6),
            ("σc kurz", self.char_c, 0.1, 1.),
            ("σs kurz", self.char_s, 0.1, 1.),
            ("σc dauerhaft", self.qp_c, 0.1, self.char_c),
            ("lb,min / φ", self.lb_min_phi, 1., 100.),
            ("lb,min in mm", self.lb_min_mm, 0., 1000.),
            ("lb,min / lb,rqd", self.lb_min_faktor, 0.01, 1.),
            ("Querzugfaktor", self.faktor_querzug, 1., 5.),
            ("As,min / bd", self.as_min, 0., 0.1),
            ("As-Faktor für fctm/fyk", self.as_fct, 0., 2.),
        ] {
            pruefe(
                bereich(x, a, b),
                format!("{t} im nationalen Profil prüfen."),
            )?
        }
        pruefe(
            beleg(&self.beleg)
                && (f.de() || self.as_min + self.as_fct > 0.)
                && (self.vmax >= 1. || self.vmax_rand > 0.),
            "Mindestbewehrung, Druckstrebengrenze oder Quellenbeleg fehlt.",
        )?;
        if !f.ringe.is_empty() {
            for (t, x, a, b) in [
                ("fywd,ef", self.fyd_eff, 1., f.fyk / self.gamma_s),
                ("φ/d", self.phi_d, 0.001, 0.5),
                ("k,out", self.out, 0.1, 2.0),
                ("1. Reihe", self.erste, 0.1, 0.5),
                ("2. Reihe", self.zweite, self.erste + 0.1, self.erste + 0.75),
                ("Reihenabstand", self.weitere, 0.1, 0.75),
                ("Anteil Folgereihen", self.anteil_weitere, 0.01, 1.),
                ("Mindestbügel", self.asw_min, 0.001, 0.5),
                ("Tangentialabstand", self.tangential, 0.1, 2.),
            ] {
                pruefe(
                    bereich(x, a, b),
                    format!("Durchstanzbewehrung · {t} prüfen."),
                )?
            }
            pruefe(self.zwei_reihen,"Gewähltes Kraftmodell mit zwei Reihen ohne Betonanteil nachweisen. Abweichende Anker- oder Zulassungssysteme erfordern einen getrennten Nachweis.")?;
        }
        Ok(())
    }
}

impl Fundament {
    pub fn profil(&self, d: f64) -> R<National> {
        pruefe(bereich(d, 1., 10000.), "Wirksame Nutzhöhe prüfen.")?;
        let n = if self.de() {
            pruefe(
                self.at.is_none(),
                "Österreichisches Profil aus dem deutschen Nachweis entfernen.",
            )?;
            let fyd = self.fyk / 1.15;
            let fcd = 0.85 * self.fck / 1.5;
            National {
                gamma_c: 1.5,
                gamma_s: 1.15,
                acc: 0.85,
                act_b: 1.,
                verbund_unten: 300.,
                mindestdicke: 70.,
                phi_min: 10.,
                abstand: self.h.clamp(150., 250.),
                k1: 1.,
                k2: if self.dg > 16. { 5. } else { 0. },
                as_min: 0.,
                as_fct: 0.,
                as_max: 0.08,
                quer_min: 0.20,
                xi: 0.45,
                c_schub: 0.15 / 1.5,
                c_stanz: 0.15 / 1.5,
                v600: 0.0525 / 1.5,
                v800: 0.0375 / 1.5,
                rho_max: (0.5 * fcd / fyd).min(0.02),
                beta_min: 1.10,
                k_stanz: [k(self.c[1] / self.c[0]), k(self.c[0] / self.c[1])],
                vmax: 1.4,
                vmax_rand: 0.,
                entlastung: 1.,
                fyd_eff: fyd.min(250. + 0.25 * d),
                phi_d: 0.05,
                out: 1.5,
                erste: 0.3,
                zweite: 0.8,
                weitere: 0.5,
                anteil_weitere: 0.33,
                asw_min: 0.08 / 1.5,
                tangential: 1.5,
                riss_k3: 0.,
                riss_k14: 1. / 3.6,
                kt: 0.4,
                char_c: 0.6,
                char_s: 0.8,
                qp_c: 0.45,
                lb_min_phi: 10.,
                lb_min_mm: 0.,
                lb_min_faktor: 0.3,
                anker_min_fyd: true,
                faktor_querzug: 1.5,
                zwei_reihen: true,
                beleg: DIN.into(),
            }
        } else {
            self.at
                .clone()
                .ok_or("Österreichische Projektwerte zum NA ergänzen.")?
        };
        n.pruefen(self)?;
        Ok(n)
    }
    pub fn geometrie(&self) -> R<()> {
        pruefe(
            matches!(self.land.as_str(), "DE" | "AT") && beleg(&self.region) && beleg(&self.id),
            "Fundament, Land und Bundesland angeben.",
        )?;
        pruefe(
            self.ort.iter().all(|v| bereich(*v, -1e9, 1e9)) && bereich(self.winkel, -360., 360.),
            "Sohlenmittelpunkt und Winkel prüfen.",
        )?;
        pruefe(
            bereich(self.h, 70., 10000.)
                && self.b.iter().all(|v| bereich(*v, 250., 100000.))
                && self.c.iter().all(|v| bereich(*v, 50., 50000.))
                && self.mitte.iter().all(|v| v.is_finite()),
            "Abmessungen von Fundament und rechteckiger Stütze in mm angeben.",
        )?;
        pruefe(
            (0..4).all(|i| self.arm(i) > 0.),
            "Die Lasteinleitungsfläche muss innerhalb des Fundaments liegen.",
        )?;
        pruefe(
            self.deck.iter().all(|v| bereich(*v, 1., 2000.)),
            "Betondeckung auf allen sechs Seiten angeben.",
        )?;
        pruefe(
            bereich(self.dg, 1., 100.) && bereich(self.dichte, 7000., 9000.),
            "Größtkorn und Stahldichte angeben.",
        )?;
        pruefe(
            [12., 16., 20., 25., 30., 35., 40., 45., 50.].contains(&self.fck)
                && bereich(self.fyk, 400., 600.)
                && (!self.de() || self.fyk == 500.),
            "Normalbeton C12/15 bis C50/60, in Deutschland B500, sonst geprüfte Stahlgüte angeben.",
        )?;
        pruefe(
            self.ringe.len() <= 40,
            "Maximal 40 Reihen Durchstanzbewehrung je Fundament.",
        )?;
        for l in &self.lagen {
            pruefe(
                bereich(l.phi, 4., 32.) && bereich(l.teilung, l.phi + 5., 1000.),
                "Für jede Ober- und Unterlage Ø und positive Teilung eingeben.",
            )?
        }
        for r in &self.ringe {
            pruefe(bereich(r.a_d,0.01,20.)&&bereich(r.phi,4.,32.)&&(2..=1024).contains(&r.zahl)&&bereich(r.dorn,2.*r.phi,500.)&&bereich(r.buegelbreite,r.dorn+r.phi+1.,2000.)&&bereich(r.auslauf,1.,1500.),"Bügelreihen mit Abstand a/d, Stückzahl, Durchmesser, Dorn, Breite und Hakenende prüfen.")?;
        }
        Ok(())
    }
    pub fn pruefen(&self) -> R<()> {
        self.geometrie()?;
        pruefe(beleg(&self.norm)&&beleg(&self.normbeleg)&&beleg(&self.verfahren)&&beleg(&self.boden),"EC2-Ausgabe, regionale Geltung, Berechnungsmodell und Annahmen zum Baugrund nachweisen.")?;
        pruefe(
            if self.de() {
                self.norm.contains("1992-1-1")
                    && self.norm.contains("NA/A1:2015-12")
                    && !self.norm.contains("ÖNORM")
            } else {
                self.norm.contains("B 1992-1-1:2018-01-01") && !self.norm.contains("DIN")
            },
            "Nur nationale Bemessungsregeln der ersten Generation passend zum Projekt verwenden.",
        )?;
        pruefe(self.ohne_gewicht,"Sohlenkräfte müssen ohne Fundamentgewicht, Erdauflast und Auftrieb eingegeben und belegt werden.")?;
        pruefe(
            [self.erde, self.satt, self.wasser]
                .iter()
                .all(|x| bereich(*x, 0., 50.)),
            "Wichten in kN/m³ prüfen.",
        )?;
        pruefe(
            bereich(self.wlim, 0.01, 1.)
                && bereich(self.kriechen, 0., 15.)
                && self.zwang.iter().all(|x| bereich(*x, 0., 100000.)),
            "Rissgrenze, Kriechbeiwert und Mindeststahl für Zwang prüfen.",
        )?;
        pruefe(
            !self.lasten.is_empty() && self.lasten.len() <= 2048,
            "Eine bis 2048 Bemessungskombinationen vorgeben.",
        )?;
        let mut namen = BTreeSet::new();
        for l in &self.lasten {
            pruefe(
                beleg(&l.name)
                    && namen.insert(l.name.trim())
                    && ART.contains(&l.art.as_str())
                    && beleg(&l.beleg),
                "Eindeutige Lastnamen, Bemessungsart und Kombinationsbeleg angeben.",
            )?;
            pruefe(
                l.beta.is_none_or(|x| bereich(x, 1., 100.)),
                "Zusätzlicher Lasterhöhungsfaktor muss mindestens 1 sein.",
            )?;
        }
        pruefe(self.lasten.iter().any(|l|l.art=="ULS_STR"),"Mindestens eine bemessene ULS_STR-Kombination vorgeben. GEO und EQU sind keine Ersatzlasten.")?;
        if let Some(q) = &self.herkunft {
            pruefe(q.bezug==self.quellstand(),"Importierte Geometrie, Gewichte oder Lasten wurden verändert. Den Bericht erneut einlesen oder die Zuordnung ausdrücklich lösen.")?;
        }
        Ok(())
    }
}
