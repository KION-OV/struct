//! EN 1992-1-1 8.3 bis 8.7. Einzelstäbe, keine angeschweißten Querstäbe.
//! Keine günstige Abminderung durch Deckung, Lagerpressung oder Umschnürung.
use super::*;
#[derive(Default, Debug, Serialize)]
pub(crate) struct Regeln {
    pub fctk05: f64,
    pub fctd: f64,
    pub fcd: f64,
    pub fyd: f64,
    pub eta_1: P,
    pub fbd: P,
    pub alpha5: f64,
    pub alpha6_at: Option<f64>,
    pub rolle_at: Option<f64>,
    pub querbedarf: f64,
    pub ende_faktor: f64,
    pub ende_min: f64,
    pub beleg: String,
}
#[derive(Clone, Default, Debug, Serialize)]
pub(crate) struct Anker {
    pub d: f64,
    pub fbd: f64,
    pub sigma: f64,
    pub lb_rqd: f64,
    pub lb_voll: f64,
    pub lb_min: f64,
    pub lbd: f64,
    pub druck: bool,
}
impl Regeln {
    pub(super) fn neu(v: &Eingabe, k: &Kontext<'_>) -> R<Self> {
        let [fck, fyk, gc, gs, acc] = k.stahl.material();
        let fctk05 = match fck {
            16. => 1.3,
            20. => 1.5,
            25. => 1.8,
            30. => 2.,
            35. => 2.2,
            40. => 2.5,
            45. => 2.7,
            50. => 2.9,
            _ => return Err("Tabelle 3.1 · Normalbeton C16/20 bis C50/60 wählen.".into()),
        };
        gilt(
            pruefe_wert(gc, 1., 2.5)
                && pruefe_wert(gs, 1., 2.)
                && pruefe_wert(acc, 0.5, 1.)
                && pruefe_wert(fyk, 400., 600.),
            "Material und Teilsicherheiten prüfen.",
        )?;
        let mut r = Self {
            fctk05,
            fcd: acc * fck / gc,
            fyd: fyk / gs,
            ..Default::default()
        };
        let faktor = if v.land == "DE" {
            gilt(
                v.national.is_none(),
                "Für Deutschland die österreichische Zuordnung entfernen.",
            )?;
            r.beleg="DIN EN 1992-1-1/NA:2013-04 mit NA/A1:2015-12 · 8.3, 8.4.2, 8.4.4, 8.5, 8.7.3 und 8.7.4".into();
            r.fctd = fctk05 / gc;
            r.eta_1 = [0.7, 1.];
            r.alpha5 = if v.zug_quer { 1.5 } else { 1. };
            r.ende_faktor = 5.;
            r.ende_min = 50.;
            r.querbedarf = 1.;
            2.25
        } else {
            let q = v
                .national
                .as_ref()
                .ok_or("Österreichische Festlegungen fehlen.")?;
            gilt(belegt(&q.beleg)&&q.beleg.contains(AT)&&!q.beleg.contains("DIN EN")
            &&pruefe_wert(q.alpha_ct,0.5,1.)&&pruefe_wert(q.verbund,1.,3.)&&q.eta.iter().all(|n|pruefe_wert(*n,0.1,1.))
            &&pruefe_wert(q.alpha5,1.,2.5)&&pruefe_wert(q.alpha6,1.,2.5)&&pruefe_wert(q.rolle,1.,30.)
            &&pruefe_wert(q.ende_faktor,1.,30.)&&pruefe_wert(q.ende_min,10.,300.)&&pruefe_wert(q.querbedarf,0.1,5.),
            "AT · Österreichische Werte für Verbund, Übergreifung, Biegerolle, Hakenenden und Querbewehrung mit Ausgabe und Abschnitt belegen.")?;
            r.beleg = q.beleg.clone();
            r.fctd = q.alpha_ct * fctk05 / gc;
            r.eta_1 = q.eta;
            r.alpha5 = q.alpha5;
            r.alpha6_at = Some(q.alpha6);
            r.rolle_at = Some(q.rolle);
            r.ende_faktor = q.ende_faktor;
            r.ende_min = q.ende_min;
            r.querbedarf = q.querbedarf;
            q.verbund
        };
        r.fbd = r.eta_1.map(|e| faktor * e * r.fctd);
        for (i, p) in v.profile.iter().enumerate() {
            gilt(
                pruefe_wert(p.spannung_zug, 0., r.fyd)
                    && pruefe_wert(p.spannung_druck, 0., r.fyd)
                    && pruefe_wert(p.schnitt_mm, 1., 10000.)
                    && pruefe_wert(p.versatz_mm, 0., p.schnitt_mm),
                format!(
                    "{} · Endspannungen, Schnitttiefe und Versatzmaß prüfen.",
                    ["Horizontal", "Vertikal"][i]
                ),
            )?;
        }
        gilt(
            k.lagen.iter().all(|a| pruefe_wert(a[0], 6., 32.)),
            "Einzelstäbe Ø 6 bis 32 mm erforderlich.",
        )?;
        Ok(r)
    }
    pub(super) fn anker(&self, d: f64, j: usize, sigma: f64, druck: bool) -> R<Anker> {
        gilt(
            pruefe_wert(d, 5., 32.) && pruefe_wert(sigma, 0., self.fyd + EPS),
            "Stabspannung außerhalb der Streckgrenze oder Durchmesser außerhalb 5 bis 32 mm.",
        )?;
        let fbd = if j < 2 {
            self.fbd[j]
        } else {
            self.fbd[0].min(self.fbd[1])
        };
        let lb_rqd = d * sigma / (4. * fbd);
        let lb_voll = d * self.fyd / (4. * fbd);
        // Voller Bemessungswert im Minimum nach DIN NA. Für AT wird keine
        // Verkürzung mit einem Teilausnutzungsgrad im Minimum angesetzt.
        let lb_min = (lb_voll * if druck { 0.6 } else { 0.3 })
            .max(10. * d)
            .max(100.);
        Ok(Anker {
            d,
            fbd,
            sigma,
            lb_rqd,
            lb_voll,
            lb_min,
            lbd: (self.alpha5 * lb_rqd).max(lb_min),
            druck,
        })
    }
    pub(super) fn alpha6(&self, d: f64) -> f64 {
        // Ungünstigere Spalte der Tabelle 8.3DE, keine Abminderung bei
        // großen lichten Abständen. Anteil des Steckbügels zusätzlich prüfen.
        self.alpha6_at.unwrap_or(if d < 16. { 1.4 } else { 2. })
    }
    pub(super) fn l0(&self, a: &Anker, alpha6: f64) -> f64 {
        (self.alpha5 * alpha6 * a.lb_rqd)
            .max(0.3 * alpha6 * a.lb_voll)
            .max(15. * a.d)
            .max(200.)
    }
    /// Mindestrolle und Grenzkraft für die tatsächlich gewählte Rolle
    /// nach 8.3, einschl. Nachweis der Betondruckbeanspruchung im Bogen.
    pub(super) fn bogen(&self, d: f64, rolle: f64, ab: f64, kraft: f64) -> R<(f64, f64)> {
        gilt(
            pruefe_wert(d, 6., 32.)
                && pruefe_wert(rolle, d, 1000.)
                && pruefe_wert(ab, d / 2., 1e5)
                && pruefe_wert(kraft, 0.001, 1e4),
            "Ø, Rolle, Abstand und Bemessungskraft je Bogen belegen.",
        )?;
        let k = (1. / ab + 0.5 / d) / self.fcd;
        let d_min =
            (1000. * kraft * k).max(d * self.rolle_at.unwrap_or(if d < 20. { 4. } else { 7. }));
        let f_max = (rolle / k).min(as_mm2(d) * self.fyd) / 1000.;
        Ok((d_min, f_max))
    }
}
