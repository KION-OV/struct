//! DIN-NCI NA.6.8.1 bis NA.6.8.4. Die Verstärkung übernimmt die volle
//! Querzugkraft, ohne Anrechnung eines Traganteils des Holzes.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Zone {
    Kerbe {
        tiefe: f64,
    },
    Loch {
        a: f64,
        hd: f64,
        min: f64,
        max: f64,
        rund: bool,
    },
    Quer {
        he: f64,
    },
}
impl Zone {
    fn klebelaengen(self, h: f64) -> [f64; 2] {
        match self {
            Self::Kerbe { tiefe } => [tiefe, tiefe],
            Self::Loch {
                hd, min, max, rund, ..
            } => {
                let zusatz = if rund { 0.15 * hd } else { 0. };
                [min + zusatz, max + zusatz]
            }
            Self::Quer { he } => [he.min(h - he); 2],
        }
    }
    fn regel(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Kerbe { .. } => ("NA.78–79", "NA.80–81", "NA.82–83"),
            Self::Loch { .. } => ("NA.85–86", "NA.87–88", "NA.89–90"),
            Self::Quer { .. } => ("NA.70–71", "NA.72–73", "NA.74–75"),
        }
    }
}
/// NA.12. Keine Extrapolation oberhalb der tabellierten Einklebung.
pub(super) fn klebefuge(l: f64) -> R<f64> {
    if !(0.001..=1000.).contains(&l) {
        return Err("Tabelle NA.12 deckt die wirksame Einklebung bis 1000 mm ab.".into());
    }
    Ok(if l <= 250. {
        4.
    } else if l <= 500. {
        5.25 - 0.005 * l
    } else {
        3.5 - 0.0015 * l
    })
}
impl Verstaerkung {
    pub fn aktiv(&self) -> bool {
        self.art != Art::Keine
    }
    pub fn innen(&self) -> bool {
        matches!(self.art, Art::Klebestab | Art::Schraube)
    }
    /// Überstand ab Rand der Öffnung, der Ausklinkung oder des Anschlussfeldes.
    pub fn rand(&self) -> f64 {
        match self.art {
            Art::Keine => 0.,
            Art::Klebestab | Art::Schraube => self.a1c_mm + 0.5 * self.loch_mm,
            Art::Platte | Art::Extern => self.lr_mm,
        }
    }
    pub fn restbreite(&self, b: &Basis) -> f64 {
        b.b - if self.innen() {
            self.loch_mm * self.n as f64
        } else {
            0.
        }
    }
    pub fn pruefen(&self, b: &Basis, z: Zone) -> R<()> {
        if !self.aktiv() {
            return Ok(());
        }
        if self.produkt.trim().is_empty() || !beleg(&self.beleg) {
            return Err("Produkt und Bemessungsbeleg der Verstärkung ergänzen.".into());
        }
        if !b.de() {
            if self.art != Art::Extern || !gueltig(self.lr_mm) {
                return Err("Für Österreich die projektspezifische Verstärkung mit Beleg und erforderlichem Einbauraum je Seite wählen.".into());
            }
            return Ok(());
        }
        if self.art == Art::Extern {
            return Err("Unter DIN-NA eine konkrete innere oder äußere Verstärkung wählen.".into());
        }
        if self.art != Art::Schraube
            && (!(0.001..=1.5).contains(&self.kleber_faktor) || !beleg(&self.kleber_beleg))
        {
            return Err("Für geklebte Verstärkungen die Eignung des Klebesystems und den ungünstigsten Umrechnungsfaktor fd/fk belegen.".into());
        }
        let [lad, lang] = z.klebelaengen(b.h);
        if self.innen() {
            let d = self.dr_mm;
            let dn = self.betonstahl_dn_mm.unwrap_or(d);
            let max = if matches!(z, Zone::Quer { .. }) && self.art == Art::Klebestab {
                30.
            } else {
                20.
            };
            if self.art == Art::Klebestab {
                if !(6.0..=d).contains(&dn) {
                    return Err("NA.11.2.1 · Mindestens 6 mm Nenndurchmesser für Gewindebolzen und gerippten Betonstahl. Außendurchmesser prüfen.".into());
                }
                let min_laenge = (0.5 * dn * dn).max(10. * dn);
                if lad + TOL < min_laenge {
                    return Err(format!("NA.156 · Die wirksame Einklebung von {lad:.2} mm unterschreitet die Mindestlänge {min_laenge:.2} mm."));
                }
                if !self.gleichverteilung_beleg.is_empty() && !beleg(&self.gleichverteilung_beleg) {
                    return Err("Fundstelle für die gleichmäßige Beanspruchung vollständig angeben oder offen lassen.".into());
                }
            } else if self.betonstahl_dn_mm.is_some() {
                return Err(
                    "Nenndurchmesser von Betonstahl ist bei Vollgewindeschrauben nicht anwendbar."
                        .into(),
                );
            }
            if !(1..=512).contains(&self.n)
                || !(1.0..=max).contains(&d)
                || !(d..=b.b).contains(&self.loch_mm)
                || !gueltig(self.a1c_mm)
                || self.a1c_mm + TOL < 2.5 * d
                || matches!(z, Zone::Loch { .. }) && self.a1c_mm > 4. * d + TOL
            {
                return Err(format!("Innere Verstärkung · Anzahl, dr bis {max} mm, Lochabzug ≥ dr und a1,c ≥ 2,5 dr prüfen. An Durchbrüchen höchstens 4 dr."));
            }
            let quer = if self.n == 1 { 0. } else { self.a2_mm };
            let rand = (b.b - quer * (self.n - 1) as f64) / 2.;
            if self.n > 1 && (!gueltig(quer) || quer + TOL < 3. * d || quer <= self.loch_mm)
                || rand + TOL < 2.5 * d
                || 2. * rand <= self.loch_mm
                || self.a1c_mm <= self.loch_mm * 0.5
                || self.restbreite(b) <= 0.
            {
                return Err("NA.6.8.1 · Stäbe zentrisch anordnen. Achsabstand a2 ≥ 3 dr, Rand a2,c ≥ 2,5 dr und positive Restbreite einhalten.".into());
            }
            if !(0.001..=PI * dn * dn / 4. + TOL).contains(&self.as_mm2)
                || !normwert(self.stahl_fd)
                || !(0.001..=1.).contains(&self.wirksam)
            {
                return Err("Spannungsquerschnitt As, Bemessungszugfestigkeit des Stahls und belegte Gruppenwirksamkeit > 0 bis 1 angeben.".into());
            }
            if 2. * lang > b.h + TOL {
                return Err("Für die hier über die ganze Höhe durchgehenden Stäbe ist die beidseitige Länge 2 lad im Holz nicht verfügbar.".into());
            }
            if self.art == Art::Schraube {
                if !gueltig(self.auszug_nd_mm) || !(0.0..lad).contains(&self.gewindeabzug_mm) {
                    return Err("Ausziehwiderstand je wirksamem Millimeter und größten Abzug für ungenutzte Gewindelänge mit Produktbeleg eingeben.".into());
                }
            } else {
                klebefuge(lad)?;
                klebefuge(lang)?;
            }
        } else {
            if !gueltig(self.lr_mm) || !gueltig(self.tr_mm) || !normwert(self.platte_ft_d) {
                return Err("Abmessungen der beidseitigen Platten und Bemessungszugfestigkeit in Kraftrichtung angeben.".into());
            }
            if let Zone::Loch { a, hd, min, .. } = z {
                if !gueltig(self.h1_mm)
                    || self.h1_mm > min + TOL
                    || self.h1_mm + TOL < 0.25 * a
                    || self.lr_mm + TOL < 0.25 * a
                    || self.lr_mm > 0.3 * (hd + b.h) + TOL
                {
                    return Err("NA.91–92 · 0,25 a ≤ ar ≤ 0,3 (hd + h) sowie h1 ≥ 0,25 a in beiden Restgurten einhalten.".into());
                }
            } else if self.lr_mm + TOL < 0.25 * lad
                || self.lr_mm > 0.5 * lad + TOL
                || matches!(z, Zone::Kerbe { .. }) && 2. * lad > b.h + TOL
            {
                return Err("NA.76 bzw. NA.84 · Plattenbreite zwischen einem Viertel und der Hälfte der wirksamen Höhe und beidseitige Klebelänge einhalten.".into());
            }
        }
        Ok(())
    }
    pub fn nachweisen(&self, b: &Basis, z: Zone, ft: f64, o: &Ort, d: &mut Detail) -> R<()> {
        if !self.aktiv() || self.art == Art::Extern {
            return Err("Für diese Prüfung fehlt die DIN-Verstärkung.".into());
        }
        let (stab, kleben, platte) = z.regel();
        let [lad, lang] = z.klebelaengen(b.h);
        let quer = matches!(z, Zone::Quer { .. });
        if self.innen() {
            // Je Durchbruchsseite volle Kraft. Beim mittigen Queranschluss
            // wirkt eine Reihe links und eine rechts des Anschlussfelds.
            let reihen = if quer { 2 } else { 1 };
            let n = self.n as f64 * reihen as f64 * self.wirksam;
            let abstand = (b.b - self.a2_mm * (self.n - 1) as f64) * 0.5;
            let as_ges = n * self.as_mm2;
            d.pruefe("Stahlzug","NA.6.8.1 (NA.7) · Spannungsquerschnitt und Produktbeleg","N/mm²",ft*1000./as_ges,self.stahl_fd,o,
                json!({"Ft90_kN":ft,"n_eff":n,"reihen":reihen,"a2c_mm":abstand,"As_gesamt_mm2":as_ges,"laenge_mm":b.h}))?;
            if self.art == Art::Schraube {
                let leff = lad - self.gewindeabzug_mm;
                d.pruefe(
                    "Ausziehen",
                    "NA.6.8.1 (NA.6) und belegter Ausziehwiderstand der Vollgewindeschraube",
                    "kN",
                    ft,
                    n * leff * self.auszug_nd_mm * 0.001,
                    o,
                    json!({"n_eff":n,"lad_mm":lad,"leff_mm":leff,"auszug_N_mm":self.auszug_nd_mm}),
                )?;
            } else {
                // Für beide möglichen Risslagen auswerten. Auch an der
                // längeren Klebung verändert sich der Tabellenwert.
                for la in [lad, lang] {
                    let fk = klebefuge(la)?;
                    let flaeche = n * PI * self.dr_mm * la;
                    let dn = self.betonstahl_dn_mm.unwrap_or(self.dr_mm);
                    let stahl = self.as_mm2 * self.stahl_fd;
                    let klebfuge = PI * dn * la * fk * self.kleber_faktor;
                    if self.n * reihen > 1
                        && stahl > klebfuge
                        && !beleg(&self.gleichverteilung_beleg)
                    {
                        d.offen("NA.11.2.3 (NA.2) · Die Klebfuge ist maßgebend. Gleichmäßige Beanspruchung belegen oder eine stahlseitig maßgebende Lösung wählen.");
                    }
                    if self.n > 1 && self.a2_mm + TOL < 4. * dn {
                        d.offen("Abstand nach NA.6.8.1 eingehalten, 4 d nach Tabelle NA.23 unterschritten. Anwendbarkeit der Sonderregel für Verstärkungen prüfen.");
                    }
                    d.pruefe("Axialer Stabwiderstand","NA.155 · kleinster Wert aus Stahl und Einklebung","kN",ft,n*stahl.min(klebfuge)*0.001,o,
                       json!({"n_eff":n,"dn_mm":dn,"lad_mm":la,"stahl_je_Stab_N":stahl,"klebfuge_je_Stab_N":klebfuge,"lad_min_mm":(0.5*dn*dn).max(10.*dn)}))?;
                    d.pruefe("Einklebung",&format!("{stab} und Tabelle NA.12"),"N/mm²",ft*1000./flaeche,fk*self.kleber_faktor,o,
                       json!({"Ft90_kN":ft,"n_eff":n,"lad_mm":la,"flaeche_mm2":flaeche,"fk1_k":fk,"fd_durch_fk":self.kleber_faktor}))?;
                }
            }
        } else {
            let l = match z {
                Zone::Loch { hd, rund, .. } => self.h1_mm + if rund { 0.15 * hd } else { 0. },
                _ => lad,
            };
            let anzahl = if quer { 4. } else { 2. };
            let kk = if quer { 1.5 } else { 2. };
            let flaeche = anzahl * l * self.lr_mm;
            d.pruefe("Klebfuge Platte",&format!("{kleben} und Tabelle NA.12"),"N/mm²",ft*1000./flaeche,0.75*self.kleber_faktor,o,
              json!({"Ft90_kN":ft,"anzahl":anzahl,"had_mm":l,"flaeche_mm2":flaeche,"fk2_k":0.75,"fd_durch_fk":self.kleber_faktor}))?;
            let a = anzahl * self.tr_mm * self.lr_mm;
            d.pruefe(
                "Plattenzug",
                platte,
                "N/mm²",
                kk * ft * 1000. / a,
                self.platte_ft_d,
                o,
                json!({"Ft90_kN":ft,"kk":kk,"A_mm2":a}),
            )?;
        }
        Ok(())
    }
}
