//! Zuordnung über die tatsächlich enthaltene außergewöhnliche Einwirkung.
//! Die Leiteinwirkung eines Falls ist niemals die Kennung des Brandes.
use super::{belegt, im_bereich, Brandprofil, Körper, Lauf, Netz, System, R};
use crate::{
    norm::{Art, Fall},
    stabschnitt::{self, Probe},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Handwert {
    pub fall: String,
    pub station_m: f64,
    pub werte: [f64; 6],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Kombination {
    pub ad: String,
    pub beleg: String,
    pub brand: bool,
    pub haeufig: Option<bool>,
    pub wind_fuehrt: Option<bool>,
    pub windkennung: String,
    pub manuell: bool,
    pub handbeleg: String,
    pub schnitte: Vec<Handwert>,
}
pub(super) struct Zuordnung {
    pub ereignisse: Vec<String>,
    pub fall: Fall,
    pub schnitte: Vec<Probe>,
}

pub(super) fn aus_modell(
    t: &Körper, s: &System, fem: Option<(&Netz, &Lauf)>
) -> R<Vec<Zuordnung>> {
    let (m, l) = fem.ok_or("Das Gesamtmodell mit klassifizierten Brandkombinationen berechnen.")?;
    let b = s
        .norm
        .as_ref()
        .ok_or("Im Einwirkungsmodell eine außergewöhnliche Einwirkung Ad als Brand anlegen.")?;
    if m.iteration.is_some()
        || s.iteration.is_some()
        || l.faelle.iter().any(|f| !f.schritte.is_empty())
    {
        return Err("Für die automatische Übernahme wird ein linearer Rechenlauf benötigt. Ergebnisse eines weitergehenden Verfahrens mit ihrem Beleg manuell übernehmen.".into());
    }
    if m.querschnitte.get(&t.id) != Some(&t.stabwerte()?)
        || m.material.get(&t.id) != Some(&[t.e_gpa * 1e6, t.nu.unwrap_or_default()])
    {
        return Err("Profil oder Material passen nicht zum FEM-Lauf.".into());
    }
    let indices = m
        .staebe
        .iter()
        .enumerate()
        .filter_map(|(i, x)| (x.4 == t.id).then_some(i))
        .collect::<Vec<_>>();
    let reihe = stabschnitt::auswerten(t, m, l, &indices)?;
    let aktuell = b
        .bilden(s)?
        .into_iter()
        .filter(|f| f.kind == "ULS_ACC")
        .map(|f| (f.case.clone(), f))
        .collect::<BTreeMap<_, _>>();
    let mut vorhanden = BTreeSet::new();
    let mut auswahl = Vec::new();
    for (i, c) in reihe.cases.into_iter().enumerate() {
        if m.faelle.get(i) != Some(&c.case) {
            return Err("Reihenfolge der Lastfälle und Freischnitte stimmt nicht überein.".into());
        }
        if m.familie(i) != "ULS_ACC" {
            continue;
        }
        let f = m
            .design
            .iter()
            .find(|f| f.case == m.faelle[i])
            .ok_or("Kombinationsbeleg im Rechenlauf fehlt.")?;
        let original = aktuell
            .get(&c.case)
            .ok_or("Außergewöhnliche Kombination ist nicht mehr aktuell.")?;
        if f.factors != original.factors
            || f.leading != original.leading
            || !vorhanden.insert(c.case.clone())
        {
            return Err("Kombination doppelt oder gegenüber dem bestätigten Modellstand verändert. Gesamtmodell neu berechnen.".into());
        }
        let ads = f
            .factors
            .iter()
            .filter(|(k, _)| b.aktionen.get(*k).is_some_and(|a| a.art == Art::Ad))
            .map(|(k, _)| k.clone())
            .collect::<Vec<_>>();
        if ads.is_empty() {
            return Err(format!("{} · Außergewöhnliche Einwirkung fehlt.", c.case));
        }
        auswahl.push(Zuordnung {
            ereignisse: ads,
            fall: original.clone(),
            schnitte: c.samples,
        });
    }
    if vorhanden.len() != aktuell.len() {
        return Err("Die außergewöhnlichen Kombinationen im Rechenlauf sind unvollständig.".into());
    }
    Ok(auswahl)
}

#[derive(Serialize)]
pub(super) struct Schnitt {
    pub fall: String,
    pub leitet: Option<String>,
    pub faktoren: BTreeMap<String, f64>,
    pub anzahl_proben: usize,
    pub massgebend: Probe,
    pub sigma_v_mpa: f64,
    pub obere_grenze_mpa: f64,
    pub tau_max_mpa: f64,
    pub druck_kn: f64,
    pub zug_kn: f64,
    pub max_abs: [f64; 6],
    pub orte_m: [f64; 6],
}

impl Kombination {
    pub fn bestimmen(
        &self,
        q: &Brandprofil,
        s: &System,
        laenge: f64,
        zuordnungen: &R<Vec<Zuordnung>>,
    ) -> R<Vec<Schnitt>> {
        let id = self.ad.trim();
        if id.is_empty() || id.len() > 240 || !belegt(&self.beleg) || !self.brand {
            return Err("Die gewählte Ad-Kennung, ihre Brandbeanspruchung, die Begleiteinwirkungen und den Umgang mit thermischem Zwang ausdrücklich belegen und bestätigen.".into());
        }
        let haeufig = self
            .haeufig
            .ok_or("Begleitregel für den Brandfall nach dem nationalen Anhang wählen.")?;
        if self.wind_fuehrt == Some(true) && (!haeufig || self.windkennung.trim().is_empty()) {
            return Err("Für Wind als Leiteinwirkung im deutschen Brandfall sind ψ₁ und die zugehörige Windkennung erforderlich.".into());
        }
        let aktion = s.norm.as_ref().and_then(|b| b.aktionen.get(id));
        if aktion.is_some_and(|a| a.art != Art::Ad) {
            return Err(
                "Die Brandkennung verweist im Modell auf eine andere Einwirkungsart.".into(),
            );
        }
        if self.manuell {
            if self.schnitte.is_empty() || self.schnitte.len() > 512 || !belegt(&self.handbeleg) {
                return Err("Manuelle Brandkombinationen mit Quelle, stationierten Schnittgrößen und dokumentierter Zuordnung zum Ereignis eingeben.".into());
            }
            let mut gruppen = BTreeMap::<String, Vec<Probe>>::new();
            for r in &self.schnitte {
                if r.fall.trim().is_empty()
                    || r.fall.len() > 240
                    || !im_bereich(r.station_m, 0., laenge + 1e-8)
                    || !r.werte.iter().all(|&x| im_bereich(x, -1e9, 1e9))
                {
                    return Err("Je ULS_ACC-Schnitt sind ein Kombinationsname, eine Station innerhalb des Stabs und sechs gleichzeitige Schnittgrößen erforderlich.".into());
                }
                gruppen
                    .entry(r.fall.trim().into())
                    .or_default()
                    .push(Probe {
                        x_m: r.station_m,
                        element_index: 0,
                        side: "manuell",
                        values: r.werte,
                    });
            }
            return gruppen
                .into_iter()
                .map(|(name, v)| Schnitt::ermitteln(q, name, None, BTreeMap::new(), &v, true))
                .collect();
        }
        let a = aktion.ok_or("Die Ad-Kennung fehlt im Einwirkungsmodell.")?;
        if a.unfall != Some(haeufig) {
            return Err("Die gewählte Begleitregel ψ₁ bzw. ψ₂ weicht von der Kombination im Gesamtmodell ab.".into());
        }
        let mut r = Vec::new();
        for z in zuordnungen
            .as_ref()
            .map_err(Clone::clone)?
            .iter()
            .filter(|z| z.ereignisse.iter().any(|e| e == id))
        {
            let f = &z.fall;
            if z.ereignisse.len() != 1 || f.factors.get(id) != Some(&1.) {
                return Err(format!("{} · Genau eine außergewöhnliche Einwirkung mit Faktor 1 ist für die eindeutige Brandzuordnung erforderlich.",f.case));
            }
            r.push(Schnitt::ermitteln(
                q,
                f.case.clone(),
                f.leading.clone(),
                f.factors.clone(),
                &z.schnitte,
                false,
            )?);
        }
        if r.is_empty() {
            return Err(format!("Keine ULS_ACC-Kombination für {id} im Rechenlauf."));
        }
        if self.wind_fuehrt == Some(true)
            && !r
                .iter()
                .any(|x| x.leitet.as_deref() == Some(self.windkennung.trim()))
        {
            return Err(
                "Im Rechenlauf fehlt eine Brandkombination mit der gewählten Wind-Leiteinwirkung."
                    .into(),
            );
        }
        Ok(r)
    }
}

fn spannungen(q: &Brandprofil, v: [f64; 6]) -> (f64, f64) {
    let [n, vy, vz, t, my, mz] = v.map(f64::abs);
    let sigma = n * 1000. / q.a_mm2 + 1e6 * (my / q.wy_mm3 + mz / q.wz_mm3);
    let tau = 1000. * (vy / q.av_el_y_mm2 + vz / q.av_el_z_mm2) + t * 1e6 / q.wt_mm3;
    (sigma.hypot(3_f64.sqrt() * tau), tau)
}
fn mitte(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    std::array::from_fn(|i| (a[i] + b[i]) / 2.)
}

impl Schnitt {
    fn ermitteln(
        q: &Brandprofil,
        fall: String,
        leitet: Option<String>,
        faktoren: BTreeMap<String, f64>,
        proben: &[Probe],
        manuell: bool,
    ) -> R<Self> {
        let mut r = Self {
            fall,
            leitet,
            faktoren,
            anzahl_proben: proben.len(),
            massgebend: *proben
                .first()
                .ok_or("Der Brandfall enthält keine Stabschnittgrößen.")?,
            sigma_v_mpa: 0.,
            obere_grenze_mpa: 0.,
            tau_max_mpa: 0.,
            druck_kn: 0.,
            zug_kn: 0.,
            max_abs: [0.; 6],
            orte_m: [0.; 6],
        };
        for &p in proben {
            if !p.values.iter().all(|&x| im_bereich(x, -1e9, 1e9)) {
                return Err("Unzulässige Stabschnittgrößen.".into());
            }
            r.punkt(q, p);
        }
        if !manuell {
            for w in proben.windows(2) {
                let (a, b) = (w[0], w[1]);
                let dx = b.x_m - a.x_m;
                if dx <= 0. || a.element_index != b.element_index {
                    continue;
                }
                let mut k = mitte(a.values, b.values);
                k[4] = a.values[4] + 0.5 * dx * a.values[2];
                k[5] = a.values[5] - 0.5 * dx * a.values[1];
                for j in [1, 2] {
                    let dv = b.values[j] - a.values[j];
                    if dv == 0. {
                        continue;
                    }
                    let t = -a.values[j] / dv;
                    if t > 0. && t < 1. {
                        let values = std::array::from_fn(|i| {
                            (1. - t).powi(2) * a.values[i]
                                + 2. * t * (1. - t) * k[i]
                                + t * t * b.values[i]
                        });
                        r.punkt(
                            q,
                            Probe {
                                x_m: a.x_m + t * dx,
                                side: "inside",
                                values,
                                ..a
                            },
                        );
                    }
                }
                r.verfeinern(q, a, k, b, 0);
            }
        }
        Ok(r)
    }
    fn punkt(&mut self, q: &Brandprofil, p: Probe) {
        let (sigma, tau) = spannungen(q, p.values);
        if sigma > self.sigma_v_mpa {
            self.sigma_v_mpa = sigma;
            self.massgebend = p;
        }
        self.obere_grenze_mpa = self.obere_grenze_mpa.max(sigma);
        self.tau_max_mpa = self.tau_max_mpa.max(tau);
        self.druck_kn = self.druck_kn.max(-p.values[0]);
        self.zug_kn = self.zug_kn.max(p.values[0]);
        for (i, x) in p.values.iter().enumerate() {
            if x.abs() > self.max_abs[i] {
                self.max_abs[i] = x.abs();
                self.orte_m[i] = p.x_m;
            }
        }
    }
    // Der quadratische Momentenverlauf hat einen Kontrollpunkt außerhalb
    // der Kurve. Dessen Spannung bildet mit den Endpunkten eine obere
    // Schranke. Nur echte Stationen werden als maßgebender Schnitt gemeldet.
    fn verfeinern(&mut self, q: &Brandprofil, a: Probe, k: [f64; 6], b: Probe, tiefe: u8) {
        let (oben, _) = spannungen(q, k);
        if tiefe >= 18 || oben <= self.sigma_v_mpa + 1e-6 {
            self.obere_grenze_mpa = self.obere_grenze_mpa.max(oben);
            return;
        }
        let (u, w) = (mitte(a.values, k), mitte(k, b.values));
        let m = Probe {
            x_m: (a.x_m + b.x_m) * 0.5,
            side: "inside",
            values: mitte(u, w),
            ..a
        };
        self.punkt(q, m);
        self.verfeinern(q, a, u, m, tiefe + 1);
        self.verfeinern(q, m, w, b, tiefe + 1);
    }
}
