//! Lokale Widerstände und durchgehende Gleichgewichtskette der Einzeltafeln.
use super::*;
use befestigung::Daten;
use modell::{Horizontal, Sammler, Verbund};
use netz::Last;

#[derive(Clone, Debug, Serialize)]
pub(super) struct Wert {
    pub ort: String,
    pub art: &'static str,
    pub regel: &'static str,
    pub ist: f64,
    pub grenze: f64,
    pub einheit: &'static str,
    pub eta: f64,
}
#[derive(Default, Debug)]
pub(super) struct Pruefung {
    pub werte: Vec<Wert>,
    pub offen: BTreeSet<String>,
    pub maximum: f64,
}
impl Pruefung {
    pub fn wert(
        &mut self,
        ort: &str,
        art: &'static str,
        regel: &'static str,
        ist: f64,
        grenze: f64,
        einheit: &'static str,
    ) -> R<()> {
        if !ist.is_finite() || ist < 0. || !pos(grenze) || !(ist / grenze).is_finite() {
            return Err(format!("{ort} · {art} ohne auswertbaren Grenzwert."));
        }
        let eta = ist / grenze;
        self.maximum = self.maximum.max(eta);
        self.werte.push(Wert {
            ort: ort.into(),
            art,
            regel,
            ist,
            grenze,
            einheit,
            eta,
        });
        Ok(())
    }
    fn kn(
        &mut self,
        ort: &str,
        art: &'static str,
        regel: &'static str,
        ist: f64,
        grenze: f64,
    ) -> R<()> {
        self.wert(ort, art, regel, ist, grenze, "kN")
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
struct Knicken {
    lambda_rel: [f64; 2],
    kc: [f64; 2],
    n_rd_kn: f64,
}
fn druck(h: &Holz, b: f64, a: f64, l: [f64; 2], netto: f64, fcd: f64) -> Knicken {
    let beta = if h.bsh { 0.1 } else { 0.2 };
    let lambda_rel =
        std::array::from_fn(|i| l[i] * 12_f64.sqrt() / ([b, a][i] * PI) * (h.fc / h.e05).sqrt());
    let kc = lambda_rel.map(|x| {
        if x <= 0.3 {
            return 1.;
        }
        let k = 0.5 * (1. + beta * (x - 0.3) + x * x);
        1. / (k + (k * k - x * x).max(0.).sqrt())
    });
    let n_rd_kn = kc[0].min(kc[1]) * netto * a * b * fcd * 0.001;
    Knicken {
        lambda_rel,
        kc,
        n_rd_kn,
    }
}

pub(super) struct Ansatz<'a> {
    pub w: &'a Wand,
    pub n: &'a National,
    pub d: &'a [Daten],
    pub de: bool,
    pub dauer: Dauer,
    pub k: &'a Verbund,
    pub kraft: &'a Horizontal,
    pub vert: &'a Sammler,
    pub last: &'a Last,
}
impl Ansatz<'_> {
    pub fn tragend(&self, z: &mut Pruefung) -> R<Value> {
        let w = self.w;
        let n = self.n;
        let holz = &w.holz;
        let s = self.vert;
        let h = self.kraft;
        let km = self.dauer.wert(n.holz.kmod);
        let norm = km / n.gamma_h;
        let ftd = norm * holz.ft;
        let fcd = norm * holz.fc;
        let f90 = norm * holz.fc90;
        let fmd = norm * holz.fm;
        let fvd = norm * holz.fv;
        let q = w.tiefe_mm;
        let mut rahmen = vec![];
        z.kn(
            "Wandkopf",
            "Lasteinleitung je Knoten",
            "Beleg · Anschluss des Sammlers",
            h.kopf_max_kn,
            w.kopf_rd_kn,
        )?;
        z.kn(
            "Wandkopf",
            "Längskraft im Sammler und über Öffnungen",
            "9.2.4.2 (10), (13)",
            h.n_gurt_kn,
            w.sammler_rd_kn,
        )?;
        let f = self
            .last
            .oben()
            .map(|p| (-p.n_kn).max(0.))
            .fold(0., f64::max);
        z.kn(
            "Wandkopf",
            "Querdruck am Lastangriff",
            "6.1.5 · wirksame Kontaktlänge",
            f,
            w.kontakt_kopf_mm * q * f90 * 0.001,
        )?;
        // Die Normalkraft wird für beide Vorzeichen geprüft. Der Schub
        // in der Schwelle aus den winkelnahen Lagern ist gesondert belegt.
        for (i, &r) in w.rahmen_mm.iter().enumerate() {
            let name = ["Rähm", "Schwelle"][i];
            let a = r * q * w.netto_rahmen;
            let knicken = druck(holz, r, q, w.halt_rahmen_mm, w.netto_rahmen, fcd);
            let m_rd_knm = fmd * a * r / 6e6;
            let v_rd_kn = n.kcr * fvd * a / 1500.;
            let n_rd_kn = ftd * a * 0.001;
            let n_ed = if i == 0 {
                h.n_gurt_kn
            } else {
                h.fussfuge_max_kn
            };
            let m_ed = if i == 0 { s.m_knm } else { 0. };
            let v_ed = if i == 0 { s.v_kn } else { 0. };
            let eta_m = m_ed / m_rd_knm;
            z.wert(
                name,
                "Zug und Biegung",
                "6.2.3",
                n_ed / n_rd_kn + eta_m,
                1.,
                "–",
            )?;
            z.wert(
                name,
                "Druck, Knicken und Biegung",
                "6.2.4, 6.3.2 · lineare Interaktion",
                n_ed / knicken.n_rd_kn + eta_m,
                1.,
                "–",
            )?;
            z.kn(
                name,
                "Querkraft",
                "6.1.7 · Rechteck, wirksame Breite",
                v_ed,
                v_rd_kn,
            )?;
            rahmen.push(json!({"name":name,"knicken":knicken,"n_zug_rd_kn":n_rd_kn,"n_ed_kn":n_ed,"v_rd_kn":v_rd_kn,"m_rd_knm":m_rd_knm,"v_ed_kn":v_ed,"m_ed_knm":m_ed}));
        }
        let mut tafeln = vec![];
        let mut offset = 0;
        let mut summe = 0.;
        let mut vertraeglich = f64::INFINITY;
        for (i, (t, d)) in w.tafeln.iter().zip(self.d).enumerate() {
            let f = h.schub_kn[i];
            let vorzeichen = modell::index(f);
            let r = &self.k.tafel[i];
            let mut seiten = vec![];
            let mut rd = vec![];
            let mut elastisch = f64::INFINITY;
            for (p, &anteil) in d.seiten.iter().zip(&r.seitenanteile) {
                let ort = format!("{} · {}", t.name, ["−n", "+n"][p.seite]);
                let kp = self.dauer.wert(p.feuchte.kmod);
                let kv = (km * kp).sqrt();
                // Keine Erhöhung 1,2 und keine Seilwirkung.
                let ff = p.f_rk_kn * kv / n.gamma_v;
                let v = ff * d.b_mm * d.c_i / p.s_mm;
                let n_ed = f * anteil;
                let bef = n_ed.abs() * p.s_mm / (d.b_mm * d.c_i);
                let tau = 1000. * n_ed.abs() / (d.b_mm * d.c_i * p.t_mm);
                let fluss = 1000. * ff / (p.s_mm * p.t_mm);
                let fv = p.fv_mpa.min(p.ft_min_mpa) * kp / n.gamma_p * p.k_schub * p.beul_faktor;
                let regel = if self.de {
                    "DIN-NA (NA.138) · Fluss bei voller Verbindungstragfähigkeit"
                } else {
                    "Projektbeleg AT · Fluss bei voller Verbindungstragfähigkeit"
                };
                z.kn(
                    &ort,
                    "Abscheren je Befestiger",
                    "8.2.2 oder Produktwert, 9.2.4.2 (4)",
                    bef,
                    ff,
                )?;
                z.kn(
                    &ort,
                    "Lastanteil der Beplankung",
                    "9.21 und IHBV III.17–18",
                    n_ed.abs(),
                    v,
                )?;
                z.wert(
                    &ort,
                    "Scheibenschub aus Last",
                    "9.2.4.2 (11) und Plattenfestigkeit",
                    tau,
                    fv,
                    "N/mm²",
                )?;
                z.wert(
                    &ort,
                    "Scheibenschub aus Verbindung",
                    regel,
                    fluss,
                    fv,
                    "N/mm²",
                )?;
                let v_platte = fv * d.b_mm * d.c_i * p.t_mm * 0.001;
                elastisch = elastisch.min(v.min(v_platte) / anteil);
                seiten.push(json!({"seite":p.seite,"kmod_platte":kp,"kmod_verbindung":kv,"anteil":anteil,
                    "f_ed_kn":n_ed,"f_f_rd_kn":ff,"v_rd_kn":v,"v_platte_rd_kn":v_platte,
                    "fluss_n_mm":1000.*ff/p.s_mm,"fv_d_mpa":fv,"tau_ed_mpa":tau,"tau_kapazitaet_mpa":fluss}));
                rd.push(v)
            }
            rd.sort_by(f64::total_cmp);
            let widerstand = rd[rd.len() - 1] + if rd.len() == 2 { d.additiv * rd[0] } else { 0. };
            summe += widerstand;
            vertraeglich = vertraeglich.min(widerstand.min(elastisch) * self.k.k_kn_mm / r.k_kn_mm);
            z.kn(
                &t.name,
                "Scheibentragfähigkeit",
                "9.2.4.2 (4), (7)",
                f.abs(),
                widerstand,
            )?;
            z.kn(
                &t.name,
                "Kopfschub",
                "9.2.4.2 (13) · Anschluss",
                f.abs(),
                t.kopf_rd_kn,
            )?;
            z.kn(
                &t.name,
                "Schubwinkel der belasteten Richtung",
                "9.2.4.2 (1) · Anschlussgruppe",
                f.abs(),
                t.winkel.rd_kn[vorzeichen] * t.winkel.anzahl as f64,
            )?;
            let paar = h.momentenpaar_kn[i];
            let mut staender = vec![];
            for (j, &x) in d.x_mm.iter().enumerate() {
                let ende = if j == 0 {
                    Some(0)
                } else if j + 1 == d.x_mm.len() {
                    Some(1)
                } else {
                    None
                };
                let ort = format!("{} · Ständer {}", t.name, j + 1);
                let (breite, l) = if ende.is_some() {
                    (t.rand_mm, t.knick_rand_mm)
                } else {
                    (t.innen_mm, t.knick_innen_mm)
                };
                let k = druck(holz, breite, q, l, t.netto_pfosten, fcd);
                let eintrag = offset + j;
                let zusatz = match ende {
                    Some(0) => paar,
                    Some(_) => -paar,
                    None => 0.,
                };
                let n_ed = s.vertikal_kn[eintrag] + zusatz;
                let zug = if w.ohne_auftriebsgutschrift {
                    (s.auflagerzug_kn[eintrag] + zusatz).max(0.)
                } else {
                    n_ed.max(0.)
                };
                let druck = (-n_ed).max(0.);
                let a = breite * q;
                let nt_rd = ftd * a * t.netto_pfosten * 0.001;
                let nc90_rd = f90 * a * 0.001;
                z.kn(&ort, "Zug parallel zur Faser", "6.1.2 · Netto", zug, nt_rd)?;
                z.kn(
                    &ort,
                    "Druck und Knicken in beiden Achsen",
                    "6.1.4, 6.3.2",
                    druck,
                    k.n_rd_kn,
                )?;
                z.kn(
                    &ort,
                    "Kontakt zum Rähm",
                    "6.1.5 · tatsächliche Fläche, kc,90 = 1",
                    s.auflagerdruck_kn[eintrag].max(druck),
                    nc90_rd,
                )?;
                z.kn(
                    &ort,
                    "Kontakt zur Schwelle",
                    "6.1.5, 9.2.4.2 (14) · tatsächliche Fläche",
                    druck,
                    nc90_rd,
                )?;
                z.kn(
                    &ort,
                    "Weiterleitung in den Unterbau",
                    "Beleg · lokale Auflagerpressung",
                    druck,
                    w.boden_rd_mpa * a * 0.001,
                )?;
                if let Some(q) = ende {
                    let anker = &t.enden[q];
                    z.kn(
                        &ort,
                        "Zuganker",
                        "9.2.4.2 (1), (8)–(9)",
                        zug,
                        anker.zug_rd_kn,
                    )?;
                    z.kn(
                        &ort,
                        "Druckauflager",
                        "9.2.4.2 (9)",
                        druck,
                        anker.druck_rd_kn,
                    )?;
                } else if let Some(rd) = t.innen_zug_rd_kn {
                    z.kn(
                        &ort,
                        "Zuganker Zwischenständer",
                        "Direkter Lastabtrag · Produktwiderstand",
                        zug,
                        rd,
                    )?;
                } else if zug > EPS {
                    return Err(format!("{ort} · Abhebekraft {zug:.4} kN ohne belegte Zugverankerung am Zwischenständer."));
                }
                staender.push(json!({"x_mm":x,"ende":ende,"knicken":k,"n_vertikal_kn":s.vertikal_kn[eintrag],
                    "n_paar_kn":zusatz,"n_ed_kn":n_ed,"zug_kn":zug,"druck_kn":druck,"nt_rd_kn":nt_rd,"nc90_rd_kn":nc90_rd}));
            }
            offset += d.x_mm.len();
            tafeln.push(json!({"name":t.name,"v_ed_kn":f,"v_rd_kn":widerstand,"elastisch_rd_kn":elastisch,"seiten":seiten,
                "paar_9_23_kn":f*d.h_mm/d.b_mm,"paar_achse_kn":paar,"skala_schubwinkel":vorzeichen,
                "zugseite":if f.abs()<EPS{"–"}else if f>0.{"links"}else{"rechts"},"staender":staender,
                "u_anteile_mm":r.nachgiebig_mm_kn.map(|c|c*f)}))
        }
        let gesamt = h.schub_kn.iter().sum::<f64>().abs();
        z.kn("Wand", "Summe der Tafeln", "9.20", gesamt, summe)?;
        z.kn(
            "Wand",
            "Verträgliche Lastaufteilung",
            "IHBV III.2 · ohne plastische Umlagerung",
            gesamt,
            vertraeglich,
        )?;
        Ok(
            json!({"kmod_holz":km,"ft0d":ftd,"fc0d":fcd,"fc90d":f90,"fmd":fmd,"fvd":fvd,
            "rahmen":rahmen,"tafeln":tafeln,"summe_rd_kn":summe,"vertraeglich_rd_kn":vertraeglich}),
        )
    }
}
