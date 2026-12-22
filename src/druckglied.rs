//! Rechteckige Einzelstütze im ausgesteiften Hochbau, EC2 erste Generation.
//! Die Stütze bleibt Teil des globalen Systems. Die Zusatzmomente beziehen
//! sich ausschließlich auf die Querschnittsprüfung, nicht auf Lastumlagerung.
use crate::{
    fem::{Lauf, Netz},
    stabschnitt,
    system::{Körper, System, R},
};
use eframe::egui::{self, DragValue, Ui};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod korbwechsel;
mod schief;
pub(crate) use korbwechsel::{rueckgabe, Belege};

pub type Liste = BTreeMap<String, Eingabe>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    land: String,
    region: String,
    regel: String,
    quelle: String,
    annahmen: String,
    fck: f64,
    fyk: f64,
    gamma_c: f64,
    gamma_s: f64,
    alpha: f64,
    l0: [f64; 2],
    phi: [f64; 2],
    imperfektion: [f64; 2],
    korb: Korb,
    grenzen: Grenzen,
    braced: bool,
    bestaetigt: String,
    // Im manuellen Modus enthält jede Zeile einen untrennbaren Schnittgrößensatz.
    manuell: bool,
    werte: Vec<Satz>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Korb {
    ny: usize,
    nz: usize,
    d: f64,
    c: f64,
    buegel: f64,
    s: f64,
    s_ende: f64,
    abstand_min: f64,
    // Nach den bisherigen Feldern belassen. Alte Bestätigungen bleiben bei 0 gültig.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "korbwechsel::einrueckung"
    )]
    innen: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Grenzen {
    seite: f64,
    d_min: f64,
    as_n: f64,
    as_ac: f64,
    rho_max: f64,
    stab_max: f64,
    s_faktor: f64,
    s_max: f64,
    buegel_min: f64,
}
impl Grenzen {
    fn de() -> Self {
        Self {
            seite: 200.,
            d_min: 12.,
            as_n: 0.15,
            as_ac: 0.,
            rho_max: 0.09,
            stab_max: 300.,
            s_faktor: 12.,
            s_max: 300.,
            buegel_min: 6.,
        }
    }
    fn pruefen(&self) -> R<()> {
        if !legal(self.seite, 50., 2000.)
            || !legal(self.d_min, 6., 40.)
            || !legal(self.as_n, 0., 1.)
            || !legal(self.as_ac, 0., 0.1)
            || self.as_n + self.as_ac <= 0.
            || !legal(self.rho_max, 0.001, 0.15)
            || self.rho_max <= self.as_ac
            || !legal(self.stab_max, 10., 600.)
            || !legal(self.s_faktor, 1., 40.)
            || !legal(self.s_max, 20., 800.)
            || !legal(self.buegel_min, 4., 32.)
        {
            return Err("Nationale Mindestmaße und Bewehrungsgrenzen vollständig angeben.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Satz {
    name: String,
    n: f64,
    my: f64,
    mz: f64,
}
#[derive(Clone, Copy, Debug, Serialize)]
struct Stab {
    y: f64,
    z: f64,
}
#[derive(Clone, Debug, Serialize)]
struct Geometrie {
    b_mm: f64,
    h_mm: f64,
    stahl_mm2: f64,
    fcd_mpa: f64,
    fyd_mpa: f64,
    staebe_ab_ecke_mm: Vec<Stab>,
    min_licht_mm: f64,
    max_buegel_mm: f64,
    verdichtung_laenge_mm: f64,
    hinweise: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
struct Achse {
    lambda: f64,
    d_mm: f64,
    kr: f64,
    k_phi: f64,
    kruemmung_pro_m: f64,
    e_i_mm: f64,
    e_2_mm: f64,
    e_min_mm: f64,
    m_rd_knm: f64,
    druckzone_mm: f64,
    eps_rand_promille: f64,
    eps_gegenrand_promille: f64,
}
#[derive(Clone, Debug, Serialize)]
struct Zeile {
    fall: String,
    n_ed_kn: f64,
    omega: f64,
    n_rel: f64,
    n_rd_kn: f64,
    exponent: f64,
    as_min_mm2: f64,
    y: Achse,
    z: Achse,
    massgebend: Ort,
    obere_grenze: f64,
    status: String,
    #[serde(skip_serializing)]
    schief: Option<schief::Pruefung>,
}
#[derive(Clone, Debug, Default, Serialize)]
struct Ort {
    station_m: Option<f64>,
    seite: String,
    my_knm: f64,
    mz_knm: f64,
    my_ed_abs_knm: f64,
    mz_ed_abs_knm: f64,
    interaktion: f64,
}
#[derive(Debug, Serialize)]
struct Nachweis {
    geometrie: Geometrie,
    faelle: Vec<Zeile>,
    offen: Vec<String>,
    stand: String,
}
fn legal(x: f64, min: f64, max: f64) -> bool {
    x.is_finite() && (min..=max).contains(&x)
}
fn klar(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= 1024
}
fn deutsch(x: f64) -> String {
    format!("{:.3}", if x.abs() < 0.0005 { 0. } else { x }).replace('.', ",")
}
fn stahl(d: f64) -> f64 {
    std::f64::consts::PI * d * d / 4.
}
impl Eingabe {
    pub(crate) fn entwurfskopie(&self) -> Option<Self> {
        if self.manuell {
            return None;
        }
        let mut v = self.clone();
        v.bestaetigt.clear();
        v.werte.clear();
        v.braced = false;
        v.annahmen.clear();
        Some(v)
    }
    fn schluessel(&self, run: &str, id: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        crate::system::hash(&("ec2-column-1", run, id, v))
    }
    fn geometrie(&self, t: &Körper) -> R<Geometrie> {
        if t.flaeche
            || t.bogen.is_some()
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.beton_gurt.is_some()
            || t.verhalten.is_some()
            || t.rolle != crate::bilanz::Rolle::Tragend
        {
            return Err(
                "Gerade tragende Stabachse erster Ordnung mit konstantem Rechteck erforderlich."
                    .into(),
            );
        }
        if !self.braced || !klar(&self.annahmen) {
            return Err("Aussteifung, Lagerung, Knicklängen, Kriechen und Imperfektionen fachlich begründen.".into());
        }
        if !matches!(self.land.as_str(), "DE" | "AT")
            || !klar(&self.region)
            || !klar(&self.regel)
            || !klar(&self.quelle)
        {
            return Err(
                "Land, Bundesland, anwendbare EC2-Ausgabe und nationale Parameterquellen fehlen."
                    .into(),
            );
        }
        let de = self.land == "DE";
        let [b, h] = [1000. * t.b, 1000. * t.h];
        let k = &self.korb;
        let g = &self.grenzen;
        g.pruefen()?;
        if de
            && (*g != Grenzen::de()
                || self.alpha != 0.85
                || self.gamma_c != 1.5
                || self.gamma_s != 1.15
                || self.fyk != 500.)
        {
            return Err(
                "DE-Profil für Ortbeton und B500 im ständigen oder vorübergehenden GZT prüfen."
                    .into(),
            );
        }
        if !legal(self.fck, 12., 50.)
            || !legal(self.fyk, 400., 600.)
            || !legal(self.alpha, 0.5, 1.)
            || !legal(self.gamma_c, 1., 3.)
            || !legal(self.gamma_s, 1., 2.)
        {
            return Err(
                "Festigkeiten und Sicherheitsbeiwerte für Normalbeton bis C50/60 prüfen.".into(),
            );
        }
        if ![b, h].into_iter().all(|v| legal(v, g.seite, 5000.)) || b.max(h) > 4. * b.min(h) {
            return Err("Stützenabmessungen und Abgrenzung zur Wand überprüfen.".into());
        }
        if !(2..=32).contains(&k.ny)
            || !(2..=32).contains(&k.nz)
            || !legal(k.c, 1., 300.)
            || !legal(k.buegel, g.buegel_min.max(k.d / 4.).max(6.), 32.)
            || !legal(k.d, g.d_min, 32.)
            || !legal(k.s, 1., 1000.)
            || !legal(k.s_ende, 1., 1000.)
            || !legal(k.abstand_min, 1., 300.)
            || k.innen.is_some_and(|x| !(x > 0. && x <= 300.))
        {
            return Err(
                "Stabzahl, Durchmesser, Deckung, Abstände und Projektvorgaben prüfen.".into(),
            );
        }
        let rand = k.rand();
        let dy = (b - 2. * rand) / (k.ny - 1) as f64;
        let dz = (h - 2. * rand) / (k.nz - 1) as f64;
        let licht = dy.min(dz) - k.d;
        let s_max = (g.s_faktor * k.d).min(g.s_max).min(b.min(h));
        let mut meldungen = Vec::new();
        if licht < k.abstand_min.max(k.d).max(20.) {
            return Err(
                "Bewehrung passt mit dem geforderten lichten Abstand nicht in die Stütze.".into(),
            );
        }
        if dy.max(dz) > g.stab_max && !(de && b.max(h) <= 400.) {
            meldungen.push("Längsstababstand zu groß.".into())
        }
        if k.s > s_max || k.s_ende > 0.6 * s_max {
            meldungen.push("Bügelabstand in Feld oder Endbereich zu groß.".into())
        }
        if k.ny > 2 || k.nz > 2 {
            meldungen.push(
                "Halterung der Zwischenstäbe und zusätzliche Querbewehrung gesondert nachweisen."
                    .into(),
            )
        }
        let bars = k.achsen(rand, dy, dz);
        let area = stahl(k.d) * bars.len() as f64;
        if area > g.rho_max * b * h {
            meldungen.push("Höchstbewehrung überschritten.".into())
        }
        if area >= 0.15 * b * h {
            return Err("Bewehrungsanteil außerhalb des Rechenbereichs.".into());
        }
        if !self.l0.iter().all(|&x| legal(x, 0.05, 100.))
            || !self.phi.iter().all(|&x| legal(x, 0., 20.))
            || !self.imperfektion.iter().all(|&x| legal(x, 0., 2000.))
        {
            return Err(
                "Beide Knicklängen, effektive Kriechzahlen und Zusatzexzentrizitäten prüfen."
                    .into(),
            );
        }
        Ok(Geometrie {
            b_mm: b,
            h_mm: h,
            stahl_mm2: area,
            fcd_mpa: self.fck * self.alpha / self.gamma_c,
            fyd_mpa: self.fyk / self.gamma_s,
            staebe_ab_ecke_mm: bars,
            min_licht_mm: licht,
            max_buegel_mm: s_max,
            verdichtung_laenge_mm: h.max(b),
            hinweise: meldungen,
        })
    }
}

// N in N, M in Nmm, Druck positiv. Für konstantes Moment um y läuft die
// Integrationsrichtung entlang z. Der bewehrte Querschnitt ist doppelt symmetrisch.
#[derive(Clone, Copy, Debug)]
struct Zustand {
    n: f64,
    m: f64,
    x: f64,
    oben: f64,
    unten: f64,
}
impl Geometrie {
    fn abmessung(&self, i: usize) -> f64 {
        if i == 0 {
            self.h_mm
        } else {
            self.b_mm
        }
    }
    fn lagen(&self, i: usize) -> impl Iterator<Item = f64> + '_ {
        self.staebe_ab_ecke_mm
            .iter()
            .map(move |s| if i == 0 { s.z } else { s.y })
    }
    fn zustand(&self, i: usize, r: f64) -> Zustand {
        let h = self.abmessung(i);
        let b = self.abmessung(1 - i);
        // r = x/(x+h). Der Dehnungsdrehpunkt wandert bei vollständiger Überdrückung
        // auf 3/7 der Höhe. Parabel-Rechteck bis fck = 50 N/mm².
        let x = h * r / (1. - r);
        let oben = if x <= h {
            3.5
        } else {
            2. * x / (x - 3. * h / 7.)
        };
        let unten = oben * (1. - h / x);
        let plateau = (x * (1. - 2. / oben)).clamp(0., h);
        let u = x.min(h) - plateau;
        let v = u / (x - plateau);
        // ∫ σ(t)/fcd dt und ∫ t σ(t)/fcd dt ab dem Druckrand.
        let tiefe = plateau + u * (1. - v * v / 3.);
        let first =
            plateau * plateau / 2. + plateau * u * (1. - v * v / 3.) + u * u * (0.5 - v * v / 4.);
        let mut n = b * self.fcd_mpa * tiefe;
        let mut m = b * self.fcd_mpa * (h * tiefe / 2. - first);
        let a = self.stahl_mm2 / self.staebe_ab_ecke_mm.len() as f64;
        for t in self.lagen(i) {
            let eps = oben * (1. - t / x);
            let f_s = (200. * eps).clamp(-self.fyd_mpa, self.fyd_mpa);
            let f_c = self.fcd_mpa * (1. - (1. - eps.clamp(0., 2.) / 2.).powi(2));
            let force = (f_s - f_c) * a;
            n += force;
            m += force * (h / 2. - t);
        }
        Zustand {
            n,
            m,
            x,
            oben,
            unten,
        }
    }
    fn widerstand(&self, i: usize, n: f64) -> R<Zustand> {
        let (mut lo, mut hi) = (1e-8, 1. - 1e-10);
        if self.zustand(i, hi).n <= n {
            return Err("Druckkraft erreicht die Grenze des Dehnungsmodells.".into());
        }
        for _ in 0..68 {
            let r = (lo + hi) / 2.;
            if self.zustand(i, r).n < n {
                lo = r
            } else {
                hi = r
            }
        }
        let z = self.zustand(i, (lo + hi) / 2.);
        if (z.n - n).abs() > 1e-7 * n.max(1000.) || !z.m.is_finite() || z.m <= 0. {
            return Err(
                "Für die Druckkraft wurde kein belastbarer Biegewiderstand gefunden.".into(),
            );
        }
        Ok(z)
    }
}
impl Eingabe {
    fn achse(&self, g: &Geometrie, i: usize, n: f64, kr: f64) -> R<Achse> {
        let zw = g.widerstand(i, n)?;
        let h = g.abmessung(i);
        let l = self.l0[i] * 1000.;
        let lambda = l * 12f64.sqrt() / h;
        let is = (g.lagen(i).map(|p| (h * 0.5 - p).powi(2)).sum::<f64>()
            / g.staebe_ab_ecke_mm.len() as f64)
            .sqrt();
        let d = h / 2. + is;
        // Wir setzen beide Zusatzmomente an. Keine Abminderung bei kleiner
        // Schlankheit, keine günstige Momentenumlagerung.
        let k_phi = (1. + (0.35 + self.fck / 200. - lambda / 150.) * self.phi[i]).max(1.);
        let kurve = kr * k_phi * g.fyd_mpa / (200000. * 0.45 * d);
        let ei = l / 400. + self.imperfektion[i];
        let e2 = kurve * l * l / 8.;
        Ok(Achse {
            lambda,
            d_mm: d,
            kr,
            k_phi,
            kruemmung_pro_m: kurve * 1000.,
            e_i_mm: ei,
            e_2_mm: e2,
            e_min_mm: (h / 30.).max(20.),
            m_rd_knm: zw.m * 1e-6,
            druckzone_mm: zw.x,
            eps_rand_promille: zw.oben,
            eps_gegenrand_promille: zw.unten,
        })
    }
    fn fall(&self, g: &Geometrie, name: &str, n_kn: f64) -> R<Zeile> {
        if !legal(n_kn, 0.001, 1e8) {
            return Err("Positive Bemessungsdruckkraft in kN erforderlich.".into());
        }
        let n = n_kn * 1000.;
        let beton = g.b_mm * g.h_mm * g.fcd_mpa;
        let omega = g.stahl_mm2 * g.fyd_mpa / beton;
        let n_rel = n / beton;
        let nu = 1. + omega;
        let nr = nu * beton;
        if n >= nr {
            return Err("Zentrische Grenzdruckkraft erreicht oder überschritten.".into());
        }
        let kr = ((nu - n_rel) / (nu - 0.4)).min(1.);
        let [y, z] = [self.achse(g, 0, n, kr)?, self.achse(g, 1, n, kr)?];
        let a = n / nr;
        let exponent = if a <= 0.1 {
            1.
        } else if a <= 0.7 {
            1. + (a - 0.1) * 0.5 / 0.6
        } else {
            1.5 + (a - 0.7) * 0.5 / 0.3
        };
        let as_min = (self.grenzen.as_n * n / g.fyd_mpa).max(self.grenzen.as_ac * g.b_mm * g.h_mm);
        Ok(Zeile {
            fall: name.into(),
            n_ed_kn: n_kn,
            omega,
            n_rel,
            n_rd_kn: nr * 0.001,
            exponent,
            as_min_mm2: as_min,
            y,
            z,
            massgebend: Ort::default(),
            obere_grenze: 0.,
            status: String::new(),
            schief: None,
        })
    }
}
impl Achse {
    fn momentenbetrag(&self, n: f64, m: f64) -> f64 {
        (m.abs() + n * (self.e_i_mm + self.e_2_mm) * 0.001).max(n * self.e_min_mm * 0.001)
    }
}
impl Zeile {
    fn ort(&self, x: Option<f64>, seite: &str, my: f64, mz: f64) -> Ort {
        let ay = self.y.momentenbetrag(self.n_ed_kn, my);
        let az = self.z.momentenbetrag(self.n_ed_kn, mz);
        Ort {
            station_m: x,
            seite: seite.into(),
            my_knm: my,
            mz_knm: mz,
            my_ed_abs_knm: ay,
            mz_ed_abs_knm: az,
            interaktion: (ay / self.y.m_rd_knm).powf(self.exponent)
                + (az / self.z.m_rd_knm).powf(self.exponent),
        }
    }
    fn merke(&mut self, ort: Ort) {
        if ort.interaktion > self.massgebend.interaktion {
            self.massgebend = ort
        }
    }
    fn schliessen(&mut self, g: &Geometrie) {
        self.obere_grenze = self.obere_grenze.max(self.massgebend.interaktion);
        self.status = if g.stahl_mm2 < self.as_min_mm2 || self.massgebend.interaktion > 1. {
            "überschritten"
        } else if self.obere_grenze > 1. {
            "Grenzbereich · Stationen verfeinern"
        } else {
            "N–My–Mz rechnerisch eingehalten"
        }
        .into();
    }
}
// Momentengleichgewicht im Intervall mit konstanter Linienlast. Die
// Interaktionsspitze liegt nicht zwingend bei einem einachsigen Extremum.
#[derive(Clone, Copy)]
struct Bogen {
    a: f64,
    b: f64,
    c: f64,
}
impl Bogen {
    fn wert(self, x: f64) -> f64 {
        self.a + x * (self.b + x * self.c)
    }
    fn grenze(self, von: f64, bis: f64) -> f64 {
        let rand = self.wert(von).abs().max(self.wert(bis).abs());
        if self.c == 0. {
            return rand;
        }
        let x = -self.b / (2. * self.c);
        if x > von && x < bis {
            rand.max(self.wert(x).abs())
        } else {
            rand
        }
    }
}
impl Zeile {
    fn intervall(
        &mut self,
        origin: f64,
        [y, z]: [Bogen; 2],
        von: f64,
        bis: f64,
        tiefe: u8,
        budget: &mut usize,
    ) {
        let max = self
            .ort(None, "", y.grenze(von, bis), z.grenze(von, bis))
            .interaktion;
        if max <= self.massgebend.interaktion + 1e-6 || tiefe == 0 || *budget == 0 {
            // Nur eine Schranke, nie als gemeinsam auftretender Schnitt ausgeben.
            self.obere_grenze = self.obere_grenze.max(max);
            return;
        }
        *budget -= 1;
        let x = (von + bis) * 0.5;
        self.merke(self.ort(Some(origin + x), "innen", y.wert(x), z.wert(x)));
        self.intervall(origin, [y, z], von, x, tiefe - 1, budget);
        self.intervall(origin, [y, z], x, bis, tiefe - 1, budget);
    }
}
fn momentenboegen(a: &stabschnitt::Probe, b: &stabschnitt::Probe) -> [Bogen; 2] {
    let dx = b.x_m - a.x_m;
    [
        Bogen {
            a: a.values[4],
            b: a.values[2],
            c: (b.values[2] - a.values[2]) / (2. * dx),
        },
        Bogen {
            a: a.values[5],
            b: -a.values[1],
            c: (a.values[1] - b.values[1]) / (2. * dx),
        },
    ]
}
fn automatische_zeile(v: &Eingabe, g: &Geometrie, f: &stabschnitt::Fall) -> R<Zeile> {
    let p = f.samples.first().ok_or("Keine Schnittstationen")?;
    let n = -p.values[0];
    if f.samples
        .iter()
        .any(|a| (a.values[0] + n).abs() > 1e-7 * n.abs().max(1.))
    {
        return Err("Veränderliche Längskraft. Nennkrümmung mit konstanter Druckkraft hier nicht anwendbar.".into());
    }
    let mut zeile = v.fall(g, &f.case, n)?;
    for s in &f.samples {
        let side = match s.side {
            "left" => "links",
            "right" => "rechts",
            _ => "innen",
        };
        zeile.merke(zeile.ort(Some(s.x_m), side, s.values[4], s.values[5]));
    }
    let mut budget = 4096;
    for paar in f.samples.windows(2) {
        let (a, b) = (&paar[0], &paar[1]);
        if a.element_index != b.element_index {
            continue;
        }
        let dx = b.x_m - a.x_m;
        if dx <= 0. {
            return Err("Stationsfolge ungültig.".into());
        }
        zeile.intervall(a.x_m, momentenboegen(a, b), 0., dx, 14, &mut budget);
    }
    zeile.schliessen(g);
    zeile.schief = Some(schief::pruefen(g, &zeile, Some(f)));
    Ok(zeile)
}

fn rechnen(
    v: &Eingabe,
    t: &Körper,
    run: &str,
    system: &System,
    fem: Option<(&Netz, &Lauf)>,
) -> R<Nachweis> {
    let key = v.schluessel(run, &t.id);
    if v.bestaetigt != key {
        return Err("Stützenannahmen für diesen Systemstand bestätigen.".into());
    }
    berechnen(v, t, system, fem, key)
}

// Für die ausdrücklich unbestätigte Vorschau gilt dieselbe Fachrechnung.
fn berechnen(
    v: &Eingabe,
    t: &Körper,
    system: &System,
    fem: Option<(&Netz, &Lauf)>,
    key: String,
) -> R<Nachweis> {
    let g = v.geometrie(t)?;
    let mut offen = g.hinweise.clone();
    if let Some(b) = &system.norm {
        if b.generation != 1 || b.country != v.land || b.region.trim() != v.region.trim() {
            return Err(
                "Land, Bundesland oder Normgeneration weichen vom Tragwerksmodell ab.".into(),
            );
        }
        if b.probe {
            offen.push("Synthetische Einwirkungen. Keine Projektfreigabe.".into())
        }
    }
    let mut faelle = Vec::new();
    if v.manuell {
        if v.werte.is_empty() || v.werte.len() > 512 {
            return Err("1 bis 512 eindeutige STR-Sätze eingeben.".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        for f in &v.werte {
            if !klar(&f.name)
                || !ids.insert(f.name.trim())
                || !legal(f.my, -1e8, 1e8)
                || !legal(f.mz, -1e8, 1e8)
            {
                return Err("Kennungen und Momente prüfen.".into());
            }
            match v.fall(&g, &f.name, f.n) {
                Ok(mut z) => {
                    z.merke(z.ort(None, "manuell", f.my, f.mz));
                    z.schliessen(&g);
                    z.schief = Some(schief::pruefen(&g, &z, None));
                    faelle.push(z)
                }
                Err(e) => offen.push(format!("{} · {e}", f.name)),
            }
        }
        offen.push("Manuelle Schnittauswahl · Abdeckung des Gesamtsystems fachlich prüfen.".into());
    } else {
        let (m, l) = fem.ok_or("Unter Netz und Lauf das gesamte Gebäude neu berechnen.")?;
        if system.norm.is_none()
            || system.iteration.is_some()
            || !l.faelle.iter().all(|f| f.schritte.is_empty())
        {
            return Err("Für automatische Nennkrümmung ist ein linearer Lauf mit klassifizierten STR-Kombinationen erforderlich.".into());
        }
        let idx = m
            .staebe
            .iter()
            .enumerate()
            .filter_map(|(i, b)| (b.4 == t.id).then_some(i))
            .collect::<Vec<_>>();
        let schnitte = stabschnitt::auswerten(t, m, l, &idx)?;
        let mut count = 0;
        for (i, f) in schnitte.cases.iter().enumerate() {
            if m.familie(i) != "ULS_STR" {
                continue;
            }
            count += 1;
            match automatische_zeile(v, &g, f) {
                Ok(w) => faelle.push(w),
                Err(e) => offen.push(format!("{} · {e}", f.case)),
            }
        }
        if count == 0 {
            return Err("Keine STR-Kombination vorhanden.".into());
        }
    }
    Ok(Nachweis {
        geometrie: g,
        faelle,
        offen,
        stand: key,
    })
}
pub fn ausgabe(liste: &Liste, s: &System, run: &str, m: &Netz, l: &Lauf) -> serde_json::Value {
    use serde_json::json;
    let items = liste
        .iter()
        .map(|(id, v)| {
            let r = s
                .teile
                .iter()
                .find(|t| t.id == *id)
                .ok_or_else(|| "Stab fehlt".to_string())
                .and_then(|t| rechnen(v, t, run, s, Some((m, l))));
            match r {
                Ok(result) => json!({"memberId":id,"input":v,"result":result,"biaxialSection":schief::vergleich(&result)}),
                Err(err) => json!({"memberId":id,"input":v,"blocked":err}),
            }
        })
        .collect::<Vec<_>>();
    json!({"schema":"kionov.column-design/1","run":run,"designApproved":false,"members":items,
       "method":"EC2 5.8.8 / 5.39 / 6.1 · Nennkrümmung mit c = 8, εc2 = 2 ‰, εcu2 = 3,5 ‰, Es = 200 GPa",
       "scope":"GZT N–My–Mz · ausgesteifte symmetrische Einzelstütze · Druck positiv · Querkraft, Brand, Anschlüsse und GZG separat nachweisen"})
}
fn zahl(ui: &mut Ui, name: &str, val: &mut f64, schritt: f64) {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.add(DragValue::new(val).speed(schritt).max_decimals(5));
    });
}
fn text(ui: &mut Ui, label: &str, val: &mut String) {
    ui.label(label);
    ui.add(
        egui::TextEdit::singleline(val)
            .char_limit(1024)
            .desired_width(f32::INFINITY),
    );
}
fn eingaben(ui: &mut Ui, v: &mut Eingabe) {
    ui.horizontal_wrapped(|ui| {
        ui.label("EC2 · Generation 1");
        for land in ["DE", "AT"] {
            if ui.selectable_label(v.land == land, land).clicked() && v.land != land {
                v.land = land.into();
                v.grenzen = Grenzen::default();
                v.region.clear();
                v.regel.clear();
                v.quelle.clear();
                v.bestaetigt.clear();
                v.gamma_c = 0.;
                v.gamma_s = 0.;
                v.alpha = 0.;
                v.fyk = 0.;
            }
        }
        if v.land == "DE" && ui.button("DE · Ortbeton und B500 einsetzen").clicked() {
            v.grenzen = Grenzen::de();
            v.gamma_c = 1.5;
            v.gamma_s = 1.15;
            v.alpha = 0.85;
            v.fyk = 500.;
            v.regel =
                "DIN EN 1992-1-1:2011-01 mit A1 und NA:2013-04 mit A1 · GZT ständig/vorübergehend"
                    .into();
        }
    });
    text(ui, "Bundesland", &mut v.region);
    text(
        ui,
        "EC2 mit Ausgabe, nationalen Ergänzungen und Projektstand",
        &mut v.regel,
    );
    text(
        ui,
        "Belege für Materialwerte und konstruktive Regeln mit Abschnitt und Ausgabe",
        &mut v.quelle,
    );
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "fck [MPa]", &mut v.fck, 1.);
        zahl(ui, "fyk [MPa]", &mut v.fyk, 1.);
        zahl(ui, "αcc", &mut v.alpha, 0.01);
        zahl(ui, "γC", &mut v.gamma_c, 0.01);
        zahl(ui, "γS", &mut v.gamma_s, 0.01);
    });
    if v.land == "AT" {
        ui.label("Nationale Werte aus der gültigen ÖNORM und dem Projekt übernehmen. Unbelegte Eingaben bleiben offen.");
    }
    egui::CollapsingHeader::new("Konstruktive Grenzen · Abschnitt 9.5")
        .default_open(v.land == "AT")
        .show(ui, |ui| {
            let g = &mut v.grenzen;
            ui.add_enabled_ui(v.land == "AT", |ui| {
                ui.horizontal_wrapped(|ui| {
                    zahl(ui, "Seite min. [mm]", &mut g.seite, 1.);
                    zahl(ui, "Ø min. [mm]", &mut g.d_min, 1.);
                    zahl(ui, "Faktor N/fyd", &mut g.as_n, 0.005);
                    zahl(ui, "As,min/Ac", &mut g.as_ac, 0.0001);
                    zahl(ui, "As,max/Ac", &mut g.rho_max, 0.001);
                    zahl(ui, "Stababstand max. [mm]", &mut g.stab_max, 1.);
                    zahl(ui, "Bügel s/Øl max.", &mut g.s_faktor, 0.1);
                    zahl(ui, "Bügel s max. [mm]", &mut g.s_max, 1.);
                    zahl(ui, "Bügel Ø min. [mm]", &mut g.buegel_min, 1.);
                })
            });
        });
    ui.separator();
    ui.strong("Symmetrischer Bewehrungskorb");
    ui.label("Anzahl je Rand einschließlich beider Eckstäbe. Alle Maße in mm.");
    let k = &mut v.korb;
    ui.horizontal_wrapped(|ui| {
        ui.label("entlang y");
        ui.add(DragValue::new(&mut k.ny).range(2..=32));
        ui.label("entlang z");
        ui.add(DragValue::new(&mut k.nz).range(2..=32));
        zahl(ui, "Ø längs", &mut k.d, 1.);
        zahl(ui, "Ø Bügel", &mut k.buegel, 1.);
        zahl(ui, "Deckung außen", &mut k.c, 1.);
        let mut innen = k.innen.unwrap_or_default();
        zahl(ui, "Einrückung innen", &mut innen, 0.1);
        k.innen = (innen != 0.).then_some(innen);
        zahl(ui, "Licht min.", &mut k.abstand_min, 1.);
        zahl(ui, "Bügelabstand Feld", &mut k.s, 1.);
        zahl(ui, "Endbereich", &mut k.s_ende, 1.);
    });
    ui.small("Die Einrückung verschiebt die Achsen der Längsstäbe auf allen Seiten nach innen, etwa für den Bügelbogen. Die Bügellage und die nominelle Betondeckung bleiben unverändert.");
    ui.separator();
    ui.strong("Nennkrümmung um beide Hauptachsen");
    ui.label("l₀/400 und Zusatzmomente aus Nennkrümmung werden angesetzt. Nur Momente erster Ordnung ohne eingerechnete Imperfektion verwenden.");
    for i in 0..2 {
        ui.horizontal_wrapped(|ui| {
            ui.label(if i == 0 { "um y" } else { "um z" });
            zahl(ui, "l₀ [m]", &mut v.l0[i], 0.01);
            zahl(ui, "φeff", &mut v.phi[i], 0.01);
            zahl(ui, "zusätzliches e [mm]", &mut v.imperfektion[i], 0.1);
        });
    }
    ui.checkbox(&mut v.braced,"Ausgesteifte Einzelstütze mit konstantem Querschnitt und konstanter Druckkraft, ohne Stöße");
    text(
        ui,
        "Begründung für Aussteifung, Lagerung, l₀, φeff, Deckung und Imperfektion",
        &mut v.annahmen,
    );
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut v.manuell, false, "STR aus Gesamtmodell");
        ui.selectable_value(&mut v.manuell, true, "Manuelle STR-Schnitte");
    });
    if v.manuell {
        ui.label(
            "Je Zeile ein gleichzeitiger Bemessungssatz erster Ordnung mit positiver Druckkraft.",
        );
        let mut weg = None;
        for (i, f) in v.werte.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut f.name)
                            .char_limit(128)
                            .desired_width(100.)
                            .hint_text("Fall / Ort"),
                    );
                    zahl(ui, "N [kN]", &mut f.n, 1.);
                    zahl(ui, "My [kNm]", &mut f.my, 0.1);
                    zahl(ui, "Mz [kNm]", &mut f.mz, 0.1);
                    if ui.button("Entfernen").clicked() {
                        weg = Some(i)
                    }
                });
            });
        }
        if let Some(i) = weg {
            v.werte.remove(i);
        }
        if v.werte.len() < 512 && ui.button("Schnitt ergänzen").clicked() {
            v.werte.push(Satz::default())
        }
    }
}

fn figur(ui: &mut Ui, g: &Geometrie, v: &Eingabe, z: &Zeile) {
    use egui::{pos2, vec2, Color32, Rect, Stroke, StrokeKind};
    let w = ui.available_width().min(660.);
    if w < 200. {
        return;
    }
    let (a, p) = ui.allocate_painter(vec2(w, (w * 0.41).min(225.)), egui::Sense::hover());
    let accent = Color32::from_rgb(0, 125, 144);
    let st = Stroke::new(1.7f32, accent);
    let frame = a.rect.shrink(8.);
    let size = frame.height().min(frame.width() * 0.43);
    let scale = size / g.h_mm.max(g.b_mm) as f32;
    let rect = Rect::from_center_size(
        pos2(frame.left() + size / 2., frame.center().y),
        vec2(scale * g.b_mm as f32, scale * g.h_mm as f32),
    );
    p.rect_filled(rect, 1., ui.visuals().faint_bg_color);
    p.rect_stroke(
        rect,
        1.,
        Stroke::new(1f32, ui.visuals().text_color()),
        StrokeKind::Inside,
    );
    p.rect_stroke(
        rect.shrink((v.korb.c + v.korb.buegel * 0.5) as f32 * scale),
        4.,
        st,
        StrokeKind::Inside,
    );
    for s in &g.staebe_ab_ecke_mm {
        p.circle_filled(
            rect.min + vec2(s.y as f32, s.z as f32) * scale,
            (v.korb.d as f32 * scale / 2.).max(1.7),
            ui.visuals().text_color(),
        );
    }
    let y = z.massgebend.my_ed_abs_knm / z.y.m_rd_knm;
    let x = z.massgebend.mz_ed_abs_knm / z.z.m_rd_knm;
    let feet = pos2(frame.right() - size, frame.bottom());
    let sc = size / (y.max(x).max(1.) * 1.1) as f32;
    let pt = |xx: f64, yy: f64| feet + vec2(xx as f32, -(yy as f32)) * sc;
    p.line_segment(
        [feet, feet + vec2(0., -size)],
        Stroke::new(1f32, ui.visuals().text_color()),
    );
    p.line_segment(
        [feet, feet + vec2(size, 0.)],
        Stroke::new(1f32, ui.visuals().text_color()),
    );
    let mut prev = pt(0., 1.);
    for n in 1..=64 {
        let xx = n as f64 / 64.;
        let q = pt(xx, (1. - xx.powf(z.exponent)).powf(1. / z.exponent));
        p.line_segment([prev, q], st);
        prev = q;
    }
    p.circle_filled(
        pt(x, y),
        4.,
        if z.massgebend.interaktion > 1. {
            ui.visuals().error_fg_color
        } else {
            accent
        },
    );
}
fn ergebnis(ui: &mut Ui, v: &Eingabe, n: &Nachweis) {
    let g = &n.geometrie;
    ui.label(format!(
        "{} Längsstäbe · As {} mm² · Licht {} mm",
        g.staebe_ab_ecke_mm.len(),
        deutsch(g.stahl_mm2),
        deutsch(g.min_licht_mm)
    ));
    ui.label(format!(
        "fcd {} MPa · fyd {} MPa · Bügelabstand höchstens {} mm, auf {} mm am Ende {} mm",
        deutsch(g.fcd_mpa),
        deutsch(g.fyd_mpa),
        deutsch(g.max_buegel_mm),
        deutsch(g.verdichtung_laenge_mm),
        deutsch(g.max_buegel_mm * 0.6)
    ));
    for m in &n.offen {
        ui.colored_label(ui.visuals().warn_fg_color, m);
    }
    let Some(z) = n
        .faelle
        .iter()
        .max_by(|a, b| a.obere_grenze.total_cmp(&b.obere_grenze))
    else {
        ui.label("Kein auswertbarer STR-Druckfall.");
        return;
    };
    ui.strong(format!(
        "{} · höchste obere Schranke {}",
        z.fall,
        deutsch(z.obere_grenze)
    ));
    figur(ui, g, v, z);
    ui.small("Stäbe im Querschnitt und Interaktion · horizontal |Mz|/MRdz, vertikal |My|/MRdy. Der Punkt zeigt die maßgebende gemeinsame Beanspruchung.");
    for (i, f) in n.faelle.iter().enumerate() {
        let o = &f.massgebend;
        let x = o
            .station_m
            .map_or_else(String::new, |x| format!("{} m ab A · ", deutsch(x)));
        egui::CollapsingHeader::new(format!(
            "{} · η {} · {}",
            f.fall,
            deutsch(o.interaktion),
            f.status
        ))
        .id_salt(("nmm", i))
        .default_open(f.fall == z.fall)
        .show(ui, |ui| {
            ui.label(format!(
                "{x}{} · N {} kN · My {} kNm · Mz {} kNm",
                o.seite,
                deutsch(f.n_ed_kn),
                deutsch(o.my_knm),
                deutsch(o.mz_knm)
            ));
            ui.label(format!(
                "n {} · ω {} · As,min {} mm² · NRd {} kN · a {}",
                deutsch(f.n_rel),
                deutsch(f.omega),
                deutsch(f.as_min_mm2),
                deutsch(f.n_rd_kn),
                deutsch(f.exponent)
            ));
            for (name, k, ed) in [("y", &f.y, o.my_ed_abs_knm), ("z", &f.z, o.mz_ed_abs_knm)] {
                ui.strong(format!(
                    "Um {name} · |MEd| {} kNm · MRd {} kNm",
                    deutsch(ed),
                    deutsch(k.m_rd_knm)
                ));
                ui.label(format!(
                    "λ {} · d {} mm · Kr {} · Kφ {} · 1/r {:.6} m⁻¹",
                    deutsch(k.lambda),
                    deutsch(k.d_mm),
                    deutsch(k.kr),
                    deutsch(k.k_phi),
                    k.kruemmung_pro_m
                ));
                ui.label(format!(
                    "ei {} mm · e₂ {} mm · emin {} mm · x {} mm · ε {} / {} ‰",
                    deutsch(k.e_i_mm),
                    deutsch(k.e_2_mm),
                    deutsch(k.e_min_mm),
                    deutsch(k.druckzone_mm),
                    deutsch(k.eps_rand_promille),
                    deutsch(k.eps_gegenrand_promille)
                ));
            }
            ui.label(format!(
                "η = (|My,Ed|/My,Rd)ᵃ + (|Mz,Ed|/Mz,Rd)ᵃ · obere Schranke {:.6}",
                f.obere_grenze
            ));
            ui.push_id(("schief", i), |ui| schief::anzeigen(ui, g, v, f));
        });
    }
}
#[derive(Default)]
pub struct Sicht {
    auswahl: String,
    cache: Option<(String, R<Nachweis>)>,
    wechsel: korbwechsel::Dialog,
}
impl Sicht {
    pub(crate) fn waehlen(&mut self, id: &str) {
        if self.auswahl != id {
            *self = Default::default();
            self.auswahl = id.into();
        }
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        plan: (
            &crate::plan::Plan,
            Option<&str>,
            &mut Belege,
            Option<&crate::module::Eisen>,
        ),
        liste: &mut Liste,
        wahl: &mut Option<String>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Stahlbetonstützen");
        ui.label("EC2 · Generation 1 · GZT mit Normalkraft und Biegung um beide Achsen");
        ui.label("Rechteckstützen in ausgesteiften Gebäuden. Bemessungsdruck positiv. Querkraft, Stöße, Brand und Gebrauchstauglichkeit gesondert nachweisen.");
        let ids = s
            .teile
            .iter()
            .filter(|t| !t.flaeche && t.rolle == crate::bilanz::Rolle::Tragend)
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>();
        let mut weg = None;
        for id in liste.keys().filter(|id| !ids.contains(&id.as_str())) {
            if ui
                .button(format!("{id} · verwaiste Zuordnung entfernen"))
                .clicked()
            {
                weg = Some(id.clone())
            }
        }
        if let Some(id) = weg {
            liste.remove(&id);
        }
        if ids.is_empty() {
            ui.label("Zuerst eine tragende Stabachse anlegen oder zuordnen.");
            return;
        }
        if let Some(key) = wahl.as_ref().filter(|id| ids.contains(&id.as_str())) {
            self.auswahl = key.clone()
        }
        if !ids.contains(&self.auswahl.as_str()) {
            self.auswahl = ids[0].to_owned()
        }
        egui::ComboBox::from_id_salt("druckglied")
            .selected_text(&self.auswahl)
            .show_ui(ui, |ui| {
                for &id in &ids {
                    if ui
                        .selectable_value(&mut self.auswahl, id.to_string(), id)
                        .clicked()
                    {
                        *wahl = Some(id.into());
                    }
                }
            });
        let id = self.auswahl.clone();
        let Some(t) = s.teile.iter().find(|t| t.id == id) else {
            return;
        };
        ui.label(format!(
            "{} · {} · b × h = {} × {} mm · {}",
            t.id,
            t.geschoss,
            deutsch(t.b * 1000.),
            deutsch(t.h * 1000.),
            t.material
        ));
        if !liste.contains_key(&id) {
            if ui.button("Stütze bemessen").clicked() {
                let mut v = Eingabe::default();
                if let Some(a) = &s.norm {
                    v.land = a.country.clone();
                    v.region = a.region.clone()
                }
                v.korb.ny = 2;
                v.korb.nz = 2;
                liste.insert(id.clone(), v);
            }
            let mut kopie = None;
            for (quelle, v) in liste.iter() {
                if ui
                    .button(format!("Eingaben von {quelle} kopieren"))
                    .clicked()
                {
                    let mut k = v.clone();
                    k.bestaetigt.clear();
                    k.werte.clear();
                    kopie = Some(k);
                }
            }
            if let Some(v) = kopie {
                liste.insert(id, v);
            }
            return;
        }
        if ui.button("Stützennachweis entfernen").clicked() {
            liste.remove(&id);
            plan.2.remove(&id);
            self.cache = None;
            return;
        }
        let v = liste.get_mut(&id).unwrap();
        if self.wechsel.anzeigen(
            ui,
            v,
            plan.2,
            plan.3,
            korbwechsel::Kontext {
                p: plan.0,
                modell: plan.1,
                t,
                s,
                run,
                fem,
            },
        ) {
            self.cache = None;
        }
        ui.push_id(&id, |ui| eingaben(ui, v));
        let key = v.schluessel(run, &id);
        if v.bestaetigt != key {
            v.bestaetigt.clear();
            self.cache = None;
            if let Err(e) = v.geometrie(t) {
                ui.colored_label(ui.visuals().warn_fg_color, e);
                return;
            }
            if ui.button("Annahmen für diesen Stand bestätigen").clicked() {
                v.bestaetigt = key.clone();
            }
        }
        if v.bestaetigt != key {
            return;
        }
        if !v.manuell && fem.is_none() {
            ui.label(
                "Unter Netz und Lauf das gesamte Gebäude berechnen. Danach die Stütze öffnen.",
            );
            return;
        }
        if self.cache.as_ref().is_none_or(|(k, _)| k != &key) {
            self.cache = Some((key, rechnen(v, t, run, s, fem)));
        }
        if let Some((_, r)) = &self.cache {
            match r {
                Ok(n) => ergebnis(ui, v, n),
                Err(e) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
            }
        }
        ui.small("Der Rechenbericht unter Ergebnis enthält die Stützen und offene Punkte. Eine Prüfung ist keine Ausführungsfreigabe.");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        entwurf::{self, Stand},
        norm::{Aktion, Ansatz, Art},
        plan::Plan,
        system::{Lager, Last},
    };
    fn daten() -> (Eingabe, Körper) {
        let t = Körper {
            id: "S1".into(),
            rolle: crate::bilanz::Rolle::Tragend,
            punkte: Some([[0.; 3], [0., 0., 3.2]]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.4,
            h: 0.4,
            material: "C30/37 · Test".into(),
            e_gpa: 33.,
            nu: Some(0.2),
            ..Default::default()
        };
        let v = Eingabe {
            land: "DE".into(),
            region: "Bayern".into(),
            regel: "EC2 1 · DE, Test".into(),
            quelle: "Softwarevergleich, 5.8.8 und 9.5".into(),
            annahmen: "Braced · l0=3.2 m, phi=1.5 und Deckung 35 mm als synthetische Eingaben"
                .into(),
            braced: true,
            fck: 30.,
            fyk: 500.,
            gamma_c: 1.5,
            gamma_s: 1.15,
            alpha: 0.85,
            l0: [3.2; 2],
            phi: [1.5; 2],
            korb: Korb {
                ny: 2,
                nz: 2,
                d: 20.,
                c: 35.,
                buegel: 8.,
                s: 180.,
                s_ende: 120.,
                abstand_min: 25.,
                innen: None,
            },
            grenzen: Grenzen::de(),
            ..Default::default()
        };
        (v, t)
    }
    pub(crate) fn fuer_plan(land: &str, region: &str, run: &str) -> Eingabe {
        let mut v = daten().0;
        v.land = land.into();
        v.region = region.into();
        v.korb.ny = 3;
        v.korb.nz = 3;
        v.korb.s = 150.;
        v.korb.s_ende = 100.;
        v.regel = if land == "AT" {
            "ÖNORM EN 1992-1-1 und ÖNORM B 1992-1-1:2018-01-01 · Test"
        } else {
            "DIN EN 1992-1-1 und NA:2013-04 mit NA/A1:2015-12 · Test"
        }
        .into();
        v.quelle="Synthetische Eingaben zur Prüfung der Datenübertragung. Keine Länderwerte oder Projektnachweise.".into();
        if land == "AT" {
            v.alpha = 0.90;
            v.grenzen = Grenzen {
                seite: 200.,
                d_min: 12.,
                as_n: 0.1,
                as_ac: 0.002,
                rho_max: 0.04,
                stab_max: 280.,
                s_faktor: 15.,
                s_max: 250.,
                buegel_min: 6.,
            };
        }
        v.bestaetigt = v.schluessel(run, "S1");
        v
    }
    #[test]
    fn spannungsintegral_und_grenzen() {
        let (mut v, t) = daten();
        let g = v.geometrie(&t).unwrap();
        let z = v.fall(&g, "C", 650.).unwrap();
        // Unabhängige Rechteckintegration mit 50 000 Streifen, Staborte 53 und 347 mm.
        assert!((z.y.druckzone_mm - 123.920).abs() < 0.001);
        assert!((z.y.m_rd_knm - 176.857).abs() < 0.001);
        assert!((z.y.m_rd_knm - z.z.m_rd_knm).abs() < 1e-10);
        assert!(z.ort(None, "a", 60., 25.).interaktion < 1.);
        assert!(z.ort(None, "b", 160., 130.).interaktion > 1.);
        assert!(v.fall(&g, "Überlast", 4000.).is_err());
        assert!(v.fall(&g, "Zug", -10.).is_err());
        v.korb.c = 170.;
        assert!(v.geometrie(&t).is_err());
    }
    #[test]
    fn stuetze_im_gesamtmodell() {
        let (mut v, t) = daten();
        let p = Plan::neu();
        let mut stand = Stand::neu(&p);
        let s = &mut stand.system;
        s.name = "Stütze S1 · synthetischer Softwaretest".into();
        s.revision = "C1".into();
        s.teilung = 2;
        s.teile.push(t);
        s.lager.push(Lager {
            fix: [true; 6],
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: [0., 0., 3.2],
            fix: [true, true, false, false, false, false],
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "G".into(),
            id: "S1".into(),
            punkt: Some([0., 0., 3.2]),
            v: [0., 0., -500.],
            moment: Some([20., 50., 0.]),
            ..Default::default()
        });
        s.norm = Some(Ansatz {
            country: "DE".into(),
            region: "Bayern".into(),
            basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05".into(),
            generation: 1,
            geltung: "Synthetischer Vergleich, keine Projektgeltung".into(),
            probe: true,
            aktionen: BTreeMap::from([(
                "G".into(),
                Aktion {
                    art: Art::G,
                    kategorie: "ständig".into(),
                    quelle: "Prüfwert 6.10".into(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            )]),
            ..Default::default()
        });
        s.pruefer = "Softwaretest".into();
        s.bestaetigt = s.stand(&p);
        v.bestaetigt = v.schluessel(&s.bestaetigt, "S1");
        stand.stuetzen.insert("S1".into(), v);
        let dir = std::env::temp_dir().join(&p.bezug.projekt_id);
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("Stuetzen.json");
        entwurf::speichern(&file, &p, &stand).unwrap();
        let mut wieder = entwurf::lesen(&file, &p).unwrap();
        assert_eq!(stand, wieder);
        let b = crate::arbeit::erneut(&p, &wieder).unwrap();
        let proof = &b["columnDesign"]["members"][0];
        let cases = proof["result"]["faelle"]
            .as_array()
            .unwrap_or_else(|| panic!("{proof}"));
        assert!(cases
            .iter()
            .any(|z| (z["n_ed_kn"].as_f64().unwrap() - 675.).abs() < 1e-6));
        assert!(cases
            .iter()
            .all(|z| z["obere_grenze"].as_f64().unwrap() > 0.));
        assert_eq!(b["columnDesign"]["designApproved"], false);
        if let Some(out) = std::env::var_os("STRUCT_STUETZE_ORDNER") {
            let o = std::path::Path::new(&out);
            assert!(o.is_absolute() && o.is_dir() && !o.join("Stuetzen.json").exists());
            entwurf::speichern(&o.join("Stuetzen.json"), &p, &stand).unwrap();
        }
        wieder.stuetzen.get_mut("S1").unwrap().l0[1] = 5.;
        let bad = crate::arbeit::erneut(&p, &wieder).unwrap();
        assert!(bad["columnDesign"]["members"][0]["blocked"].is_string());
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}

impl Eingabe {
    /// Dieselben Achsen ab Ecke wie in der Querschnittsintegration, hier in
    /// Bezug auf den Schwerpunkt. Überstände erfordern den Bewehrungsplan.
    pub(crate) fn raumkorb(&self, t: &Körper, run: &str) -> R<crate::raum::stahl::Korb> {
        use crate::raum::stahl::{Korb, Rahmen};
        let r = Rahmen::neu(t)?;
        let k = &self.korb;
        let [b, h] = [t.b * 1000., t.h * 1000.];
        if t.beton_gurt.is_some()
            || !(2..=32).contains(&k.ny)
            || !(2..=32).contains(&k.nz)
            || k.c <= 0.
            || k.d <= 0.
        {
            return Err("Stützenkorb · Rechteck, Anzahl, Deckung und Ø prüfen".into());
        }
        let rand = k.rand();
        let dy = (b - 2. * rand) / (k.ny - 1) as f64;
        let dz = (h - 2. * rand) / (k.nz - 1) as f64;
        if dy.min(dz) <= k.d {
            return Err("Stützenstäbe überlappen sich".into());
        }
        let mut korb = Korb::neu(
            &t.id,
            "Stütze",
            !run.is_empty() && self.bestaetigt == self.schluessel(run, &t.id),
        );
        for stab in k.achsen(rand, dy, dz) {
            r.laengs(
                &mut korb,
                "Stütze · Längsstab",
                k.d,
                stab.y - b / 2.,
                stab.z - h / 2.,
            )?;
        }
        r.buegel(
            &mut korb,
            "Stützenbügel",
            [0., 0.],
            [b, h],
            k.c,
            k.buegel,
            k.s,
            Some((b.max(h), k.s_ende)),
        )?;
        Ok(korb)
    }
}

impl Korb {
    fn achsen(&self, rand: f64, dy: f64, dz: f64) -> Vec<Stab> {
        let mut bars = Vec::new();
        for j in 0..self.nz {
            for i in 0..self.ny {
                if j == 0 || j + 1 == self.nz || i == 0 || i + 1 == self.ny {
                    bars.push(Stab {
                        y: rand + dy * i as f64,
                        z: rand + dz * j as f64,
                    })
                }
            }
        }
        bars
    }
}
