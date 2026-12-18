//! Lesbare Produktparameter. Anerkannte Ankertypen und rechnerische Annahmen bleiben getrennt.
use super::*;

pub(super) const HPM: &str =
    "PEIKKO HPM L · ETA-02/0006 vom 07.08.2026 · A2 bis A4, B1 bis B3, C1 und C2";
const URL: &str = "https://www.dibt.de/pdf_storage/2026/ETA-02%210006%288.06.01-273%2126%29.pdf";
pub(super) fn quellen(s: &System) -> Value {
    let de = s.norm.as_ref().is_some_and(|n| n.country == "DE");
    json!({
        "steel":"https://www.niedersachsen.de/download/80828/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37j.pdf#page=77",
        "bearing":"https://www.niedersachsen.de/download/80807/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37g.pdf#page=125",
        "anchors":"https://www.niedersachsen.de/download/170408/Nds._MBl._Nr._23a_2021_vom_21.06.2021_Anlagenband_1.pdf#page=76",
        "nationalAnnex":if de{"https://www.dinmedia.de/de/norm/din-en-1992-4-na/301820610"}else{"https://www.austrian-standards.at/de/shop/onorm-b-1992-4-2021-08-15~p2590178"},
        "steelAnnex":if de{"https://www.dinmedia.de/de/norm/din-en-1993-1-8-na/325675793"}else{"https://www.austrian-standards.at/de/shop/onorm-b-1993-1-8-2015-11-01~p2166052"},
        "catalogue":[{"product":HPM,"source":URL}],
        "scope":"Landesrecht, nationaler Anhang und tatsächliche Produktvariante je Projekt belegen. Die europäische Grundfassung ist keine nationale Festlegung."
    })
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Produkt {
    Hpm(u16),
    // Nicht kraftschlüssig angeklebte Einbauteile. Die ETA gilt für das konkrete
    // Paar aus gerissenem Beton und der gewählten Einbindetiefe.
    Spreiz(Box<Anker>),
}
impl Default for Produkt {
    fn default() -> Self {
        Self::Hpm(20)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Anker {
    pub name: String,
    pub beleg: String,
    pub d_mm: f64,
    pub as_mm2: f64,
    pub fyk_mpa: f64,
    pub fuk_mpa: f64,
    pub scheibe_mm: f64,
    pub scheibe_t_mm: f64,
    pub mutter_mm: f64,
    pub hef_mm: f64,
    pub lf_mm: f64,
    pub hmin_mm: f64,
    pub cmin_mm: f64,
    pub smin_mm: f64,
    pub hnom_mm: f64,
    pub ueberstand_mm: f64,
    pub max_nm: f64,
    pub kopf_mm2: f64,
    pub kopf_d_mm: f64,
    pub nrks_kn: f64,
    pub vrks0_kn: f64,
    pub mrks0_nm: f64,
    pub nrkp_kn: f64,
    pub nrksp0_kn: f64,
    pub ccr_n_mm: f64,
    pub ccr_sp_mm: f64,
    pub kcr_n: f64,
    pub k7: f64,
    pub k8: f64,
    pub gamma_inst: f64,
    // Werte der ETA als Grundlage der NDP-Prüfung. Bemessen wird mit den
    // bestätigten Projektwerten aus Fuss.werte.
    pub gamma_ms_n: f64,
    pub gamma_ms_v: f64,
    pub fck_mpa: f64,
    pub fix_mm: f64,
    pub df_mm: f64,
}
impl Anker {
    pub fn hpm(d: u16, v: &Fuss) -> R<Self> {
        // Reihenfolge der Daten wie in ETA-02/0006 vom 07.08.2026.
        // Tabellen 1, 2 und 5. Für die Mutter konservativ volle Nenndicke
        // d im Platzbedarf und eine halbe normübliche Höhe in Lb.
        let i = [16, 20, 24, 30, 39]
            .iter()
            .position(|x| *x == d)
            .ok_or("HPM L ist nur als 16, 20, 24, 30 oder 39 L hinterlegt.")?;
        let d = d as f64;
        let hef = [165., 223., 287., 335., 502.][i];
        let hnom = [175., 235., 300., 350., 520.][i];
        let b = &v.beton;
        let ah: f64 = [933., 1348., 1885., 3044., 5105.][i];
        let nrkp = [140., 202.2, 282.7, 456.6, 765.8][i] * b.fck_mpa / 20.;
        // (7.11) zusätzlich mit der aus dh und da bestimmten Auflagerfläche.
        let dh = [38., 46., 55., 70., 90.][i];
        let da = [16., 20., 25., 32., 40.][i];
        let ah = ah.min(std::f64::consts::FRAC_PI_4 * (dh * dh - da * da));
        let nrkp = nrkp.min(7.5 * ah * b.fck_mpa / 1000.);
        let nrks = [86.2, 134.6, 193.9, 308.3, 536.7][i];
        Ok(Self {
            name: format!("PEIKKO HPM {} L · unbeschichtet, trockener Innenraum", d),
            beleg: HPM.into(),
            d_mm: d,
            // As ISO-Regelgewinde. ETA-Tabellenwerte werden direkt verwendet.
            as_mm2: [157., 245., 353., 561., 976.][i],
            fyk_mpa: 500.,
            fuk_mpa: 550.,
            scheibe_mm: [40., 44., 56., 65., 90.][i],
            scheibe_t_mm: [6., 6., 6., 8., 10.][i],
            mutter_mm: [14., 18., 21.5, 25.6, 33.4][i],
            hef_mm: hef,
            lf_mm: [128., 160., 192., 240., 312.][i],
            hmin_mm: hnom + b.c_nom_mm,
            cmin_mm: [50., 70., 70., 100., 100.][i],
            smin_mm: [80., 100., 100., 130., 150.][i],
            hnom_mm: hnom,
            ueberstand_mm: [105., 115., 130., 150., 180.][i],
            max_nm: [20., 45., 75., 125., 290.][i],
            kopf_mm2: ah,
            kopf_d_mm: dh,
            nrks_kn: nrks,
            vrks0_kn: [43.1, 67.3, 96.9, 154.2, 268.3][i],
            mrks0_nm: [183., 356., 616., 1236., 2837.][i],
            nrkp_kn: nrkp,
            nrksp0_kn: 0.,
            ccr_n_mm: 1.5 * hef,
            ccr_sp_mm: 1.5 * hef,
            kcr_n: 8.9,
            k7: 1.,
            k8: 2.,
            gamma_inst: 1.,
            gamma_ms_n: 1.4,
            gamma_ms_v: 1.5,
            fck_mpa: b.fck_mpa,
            fix_mm: v.t_mm + b.t_moertel_mm,
            df_mm: v.loch_mm,
        })
    }
    pub fn aus(v: &Fuss) -> R<Self> {
        let a = match &v.produkt {
            Produkt::Hpm(d) => Self::hpm(*d, v)?,
            Produkt::Spreiz(x) => {
                if !belegt(&x.name)
                    || !belegt(&x.beleg)
                    || !x.beleg.to_uppercase().contains("ETA")
                    || x.kopf_mm2 != 0.
                    || x.kopf_d_mm != 0.
                    || x.fck_mpa != v.beton.fck_mpa
                    || x.df_mm != v.loch_mm
                    || (x.fix_mm - v.t_mm - v.beton.t_moertel_mm).abs() > TOL
                {
                    return Err("Für den drehmomentkontrollierten Spreizanker eine ETA mit Produkt, Ausgabe und Tabellen für genau diese Betongüte, Lochgröße und Klemmdicke angeben. Kopf-, Verbund- und Hinterschnittanker sind hier ausgeschlossen.".into());
                }
                (**x).clone()
            }
        };
        let d = a.d_mm;
        let df_max = d + if d <= 24. { 2. } else { 3. };
        if ![12., 16., 20., 24., 27., 30., 36., 39.].contains(&d)
            || !bereich(v.loch_mm, d, df_max)
            || !bereich(a.as_mm2, 0.3 * d * d, std::f64::consts::FRAC_PI_4 * d * d)
            || !bereich(a.fyk_mpa, 235., 640.)
            || !bereich(a.fuk_mpa, a.fyk_mpa, 1000.)
            || !bereich(a.scheibe_mm, v.loch_mm + 2., 5. * d)
            || !bereich(a.scheibe_t_mm, 1., d)
            || !bereich(a.mutter_mm, 0.5 * d, 2. * d)
        {
            return Err("Nenndurchmesser, Spannungsquerschnitt, Stahlkennwerte, normales Rundloch nach EN 1992-4 Tab. 6.1, Scheibe und Mutter des Ankers prüfen.".into());
        }
        let max_l = if d <= 24. {
            12. * d
        } else {
            (8. * d).max(300.)
        };
        if !bereich(a.hef_mm, 40., 1500.)
            || !bereich(a.lf_mm, 1., max_l.min(a.hef_mm))
            || !bereich(a.hnom_mm, a.hef_mm, 2000.)
            || !bereich(a.hmin_mm, a.hnom_mm, 4000.)
            || !bereich(a.ccr_n_mm, a.cmin_mm, 6000.)
            || !bereich(a.ccr_sp_mm, a.cmin_mm, 6000.)
            || !bereich(a.cmin_mm, d, 3000.)
            || !bereich(a.smin_mm, d, 3000.)
            || !bereich(a.max_nm, 1., 4000.)
            || !bereich(
                a.ueberstand_mm,
                a.fix_mm + a.scheibe_t_mm + a.mutter_mm + 0.2 * d,
                2500.,
            )
        {
            return Err("Einbindetiefe, wirksame Schaftlänge, Rand- und Achsabstände, Mindestdicke, Drehmoment oder Gewindeüberstand sind unzulässig. Platte, Mörtel, Mutter, Scheibe und Reserve berücksichtigen.".into());
        }
        if !bereich(a.kcr_n, 1., 16.)
            || !bereich(a.k7, 0.1, 1.)
            || !bereich(a.k8, 0.1, 6.)
            || !bereich(a.gamma_inst, 1., 3.)
            || !bereich(a.gamma_ms_n, 1., 3.)
            || !bereich(a.gamma_ms_v, 1., 3.)
            || !bereich(a.nrks_kn, 0.1, a.fuk_mpa * a.as_mm2 / 1000. * 1.01)
            || !bereich(a.vrks0_kn, 0.1, 1e4)
            || !bereich(a.mrks0_nm, 1., 1e5)
            || !bereich(a.nrkp_kn, 0.1, 1e5)
            || !bereich(a.nrksp0_kn, 0., 1e5)
        {
            return Err("Die ETA muss für gerissenen Beton Zug, Querlast, Biegung, Herausziehen und die zugehörigen Faktoren belegen.".into());
        }
        let b = &v.beton;
        if b.h_mm < a.hmin_mm
            || v.kanten()
                .iter()
                .any(|c| *c < a.cmin_mm || *c < a.kopf_d_mm / 2. + b.c_nom_mm)
        {
            return Err(format!("Betonrand oder Dicke zu klein. Mindestwerte c ≥ {:.1} mm und h ≥ {:.1} mm sowie nominelle Deckung am Kopf einhalten.",a.cmin_mm.max(a.kopf_d_mm/2.+b.c_nom_mm),a.hmin_mm));
        }
        let abstand = a.smin_mm.max(4. * d).max(a.kopf_d_mm).max(a.scheibe_mm);
        if v.raster_mm.iter().any(|s| *s < abstand) {
            return Err(format!("Ankerabstand mindestens {abstand:.1} mm. Berücksichtigt sind ETA, Köpfe und EN 1992-4 Abschnitt 7.2.2.5(4)."));
        }
        Ok(a)
    }
    pub fn hebel(&self, v: &Fuss) -> f64 {
        let b = &v.beton;
        if b.t_moertel_mm == 0.
            || (b.rau
                && b.t_moertel_mm <= 0.5 * self.d_mm
                && b.f_moertel_mpa >= 30_f64.max(b.fck_mpa))
        {
            return 0.;
        }
        // Starres Anbauteil mit Kontakt über die gesamte Blechdicke. Keine
        // günstige Einspannung. Die Oberkante des Betons ist die Bezugsebene.
        let a3 = if b.t_moertel_mm <= 0.5 * self.d_mm && b.f_moertel_mpa >= 30. {
            0.
        } else {
            0.5 * self.d_mm
        };
        b.t_moertel_mm + 0.5 * v.t_mm + a3
    }
}
