//! Berechnung aus einzelnen, gleichzeitig wirkenden Sätzen. Für jeden Satz
//! wird zunächst die vollständige Biegelinie ermittelt. Erst danach wird
//! zwischen den Ergebnissen der einzelnen Lastkombinationen verglichen.
use super::{
    geometrie::Bereich,
    querschnitt::{Gedaechtnis, Querschnitt, Zustand},
    *,
};
const ANZ: usize = 7;
type Vektor = [f64; ANZ];
const VOR: usize = 1;
const ENDE: usize = 2;
const DANACH: usize = 3;
const ABSOLUT: usize = 5;
const ZUWACHS: usize = 6;
#[derive(Clone, Copy, Debug, Serialize, Default)]
pub(super) struct Spitze {
    pub x_mm: f64,
    pub w_mm: f64,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Punkt {
    pub x_mm: f64,
    pub w: Vektor,
}
#[derive(Debug, Serialize)]
pub(super) struct Fall {
    pub fall: String,
    pub art: String,
    pub n_max: f64,
    pub m_max: f64,
    pub quer_max: f64,
    pub drill_max: f64,
    pub zeta_max: f64,
    pub gerissen_mm: f64,
    pub kurve: Vec<Punkt>,
    pub schnitte: Vec<Schnitt>,
    pub extrem: Vec<Spitze>,
    pub ende_mm: Option<f64>,
    pub nach_ausbau_mm: Option<f64>,
    pub grenze_mm: Option<f64>,
    pub ausbaugrenze_mm: Option<f64>,
    pub eta: Option<f64>,
    pub eta_nach: Option<f64>,
    pub meldung: Option<String>,
    pub ausgewertet: usize,
}
#[derive(Debug, Serialize, Clone, Copy)]
pub(super) struct Schnitt {
    pub x_mm: f64,
    pub bereich: usize,
    pub werte: Werte,
    pub kurz: Zustand,
    pub dauer: Option<Langzeit>,
    pub k: [f64; 4],
}
#[derive(Debug, Serialize, Clone, Copy)]
pub(super) struct Langzeit {
    pub vor: P,
    pub spitze: Option<P>,
    pub erst: Zustand,
    pub ausbau: Zustand,
    pub ende: Zustand,
    pub k_alt_ende: f64,
    pub k_alt_ab_a: f64,
    pub k_neu_ab_a: f64,
    pub k_gesamt: f64,
    pub ks_ende: f64,
}
fn drehen(w: Werte, [c, s]: P) -> Werte {
    let mut r = [0.; 8];
    for j in [0, 3] {
        r[j] = w[j] * c * c + w[j + 1] * s * s + 2. * w[j + 2] * c * s;
        r[j + 1] = w[j] * s * s + w[j + 1] * c * c - 2. * w[j + 2] * c * s;
        r[j + 2] = (w[j + 1] - w[j]) * s * c + w[j + 2] * (c * c - s * s);
    }
    r[6] = w[6] * c + w[7] * s;
    r[7] = w[7] * c - w[6] * s;
    r
}
fn mix<const N: usize>(a: [f64; N], b: [f64; N], u: f64) -> [f64; N] {
    std::array::from_fn(|i| a[i] + u * (b[i] - a[i]))
}
// Ein quadratisches Schalenmoment über eine linear veränderliche
// Teilbreite liefert ein höchstens kubisches Streifenmoment.
type Verlauf = [Werte; 4];
fn bei(w: Verlauf, x: f64) -> Werte {
    let t = x * 3.;
    let n = [
        (1. - t) * (2. - t) * (3. - t) / 6.,
        t * (2. - t) * (3. - t) / 2.,
        t * (t - 1.) * (3. - t) / 2.,
        t * (t - 1.) * (t - 2.) / 6.,
    ];
    std::array::from_fn(|j| (0..4).map(|i| n[i] * w[i][j]).sum())
}
fn werte(
    fall: &str,
    map: &BTreeMap<usize, &Last>,
    s: &Streifen,
    b: &Bereich,
) -> R<(Verlauf, Werte, bool)> {
    let mut w = [[0.; 8]; 4];
    let mut max = [0_f64; 8];
    let (mut unten, mut oben) = (false, false);
    if let Some(q) = s.profil.iter().find(|q| q.fall == fall) {
        let idx = q
            .punkte
            .partition_point(|p| p.x_mm < (b.von_mm + b.bis_mm) * 0.5)
            .clamp(1, q.punkte.len() - 1);
        let (p, r) = (&q.punkte[idx - 1], &q.punkte[idx]);
        for i in 0..4 {
            let x = b.von_mm + (b.bis_mm - b.von_mm) * i as f64 / 3.;
            w[i] = drehen(
                mix(
                    p.werte,
                    r.werte,
                    ((x - p.x_mm) / (r.x_mm - p.x_mm)).clamp(0., 1.),
                ),
                s.richtung(),
            );
            for j in 0..8 {
                max[j] = max[j].max(w[i][j].abs())
            }
        }
    } else {
        for teil in &b.anteile {
            let l = map[&teil.element];
            let f = |uv| drehen(l.bei(uv), s.richtung());
            let [[a, c], [d, e]] = teil.rand_uv;
            let mut pruefen = |lokal: Werte| {
                unten |= lokal[3] > EPS;
                oben |= lokal[3] < -EPS;
                for j in 0..8 {
                    max[j] = max[j].max(lokal[j].abs());
                }
            };
            if l.feld.is_none() {
                pruefen(f(a));
            } else {
                for (_, v) in gleichungen::feld::stellen(&[a, d, e, c], f)? {
                    pruefen(v);
                }
            }
            for i in 0..4 {
                let u = i as f64 / 3.;
                let [p, q] = [mix(a, d, u), mix(c, e, u)];
                let [links, mitte, rechts] = [f(p), f(mix(p, q, 0.5)), f(q)];
                let breite = (1. - u) * teil.breite_mm[0] + u * teil.breite_mm[1];
                for j in 0..8 {
                    w[i][j] += (links[j] + 4. * mitte[j] + rechts[j]) * (breite / (6. * s.breite));
                }
            }
        }
    }
    Ok((w, max, unten && oben))
}
fn nm(w: Werte) -> P {
    [w[0], w[3]]
}
#[derive(Default)]
struct Befund {
    druck: bool,
    stahl: bool,
    axial: bool,
    wechsel: bool,
    entlastet: bool,
    genauigkeit: bool,
    max_zeta: f64,
}
struct Teil<'a> {
    k: &'a Kontext<'a>,
    zeit: &'a zeit::Zeit,
    s: &'a Streifen,
    b: &'a Bereich,
    idx: usize,
    qs: Querschnitt,
    w: Verlauf,
    vor: Verlauf,
    spitze: Option<Verlauf>,
    lang: bool,
}
impl Teil<'_> {
    fn punkt(&self, x: f64, m: &mut Befund, rest: &mut usize) -> R<Schnitt> {
        *rest = rest
            .checked_sub(1)
            .ok_or("Zu viele Integrationsstellen. Weniger Streifen gemeinsam auswerten.")?;
        let i = (x - self.b.von_mm) / (self.b.bis_mm - self.b.von_mm);
        let lesen = |f: Verlauf| bei(f, i);
        let werte = lesen(self.w);
        let aktuell = nm(werte);
        let q = &self.qs;
        let z = self.zeit;
        let [ecm, fct, ..] = self.k.gzg;
        let kurz = q.rechnen(aktuell, ecm, fct, false, 0., Gedaechtnis::default())?;
        m.axial |= kurz.axial;
        m.stahl |= kurz.sigma_s >= self.k.fyk;
        let mut schnitt = Schnitt {
            x_mm: x,
            bereich: self.idx,
            werte,
            kurz,
            dauer: None,
            k: [kurz.k(), 0., 0., 0.],
        };
        if !self.lang {
            m.max_zeta = m.max_zeta.max(kurz.zeta);
            return Ok(schnitt);
        }
        let vor = nm(lesen(self.vor));
        let spitze = self.spitze.map(|w| nm(lesen(w)));
        let mut h = Gedaechtnis::default();
        let erst = q.rechnen(vor, z.e_0, z.fct_0, false, 0., h)?;
        h.merken(erst);
        if let Some(p) = spitze {
            let e = q.rechnen(p, z.e_0, z.fct_0, false, 0., Gedaechtnis::default())?;
            h.merken(e);
            m.stahl |= e.sigma_s >= self.k.fyk;
        }
        let ausbau = q.rechnen(vor, z.e_eff[0], fct, true, z.schwinden[0], h)?;
        h.merken(ausbau);
        let alt = q.rechnen(vor, z.e_eff[1], fct, true, 0., h)?;
        h.merken(alt);
        let ende = q.rechnen(aktuell, z.e_eff[1], fct, true, z.schwinden[1], h)?;
        // Zeitversetzte Last: Differenz der mechanischen Krümmungen
        // unter P_end und P_vor mit demselben Modul des Zuwachses.
        // Schwinden als Gesamtzustand nur einmal berücksichtigen.
        let (k_alt_ab_a, k_neu_ab_a) = if aktuell == vor {
            (0., 0.)
        } else {
            let vorher = q.rechnen(vor, z.e_eff[2], fct, true, 0., h)?;
            let nachher = q.rechnen(aktuell, z.e_eff[2], fct, true, 0., h)?;
            m.stahl |= nachher.sigma_s >= self.k.fyk;
            m.max_zeta = m.max_zeta.max(nachher.zeta);
            (vorher.last, nachher.last)
        };
        let k_gesamt = alt.last + k_neu_ab_a - k_alt_ab_a + ende.schwinden;
        m.stahl |= [erst, ausbau, alt, ende]
            .iter()
            .any(|q| q.sigma_s >= self.k.fyk);
        m.axial |= ausbau.axial || ende.axial;
        m.druck |= erst.sigma_c > 0.45 * z.fck_0
            || ausbau.sigma_c > 0.45 * self.k.fck
            || ende.sigma_c > 0.45 * self.k.fck;
        m.wechsel |= (h.unten > 0. && ende.zugrand <= 0) || (h.oben > 0. && ende.zugrand >= 0);
        // Nur mit gleichem E-Modul vergleichen. Eine Veränderung allein
        // durch das Kriechen ist keine Entlastung des Tragwerks.
        m.entlastet |= alt.zeta > 0. && ende.sigma_zug_i + EPS < alt.sigma_zug_i;
        m.max_zeta = m.max_zeta.max(ende.zeta).max(ausbau.zeta);
        schnitt.dauer = Some(Langzeit {
            vor,
            spitze,
            erst,
            ausbau,
            ende,
            k_alt_ende: alt.last,
            k_alt_ab_a,
            k_neu_ab_a,
            k_gesamt,
            ks_ende: ende.schwinden,
        });
        schnitt.k = [kurz.k(), ausbau.k(), k_gesamt, ende.schwinden];
        Ok(schnitt)
    }
}
#[derive(Clone, Copy)]
struct Zelle {
    von: f64,
    bis: f64,
    links: [f64; 4],
    rechts: [f64; 4],
    gerissen: bool,
}
fn verfeinern(
    t: &Teil<'_>,
    a: Schnitt,
    b: Schnitt,
    m: &mut Befund,
    rest: &mut usize,
    tiefe: u8,
    netz: &mut Vec<Zelle>,
    protokoll: &mut Vec<Schnitt>,
) -> R<()> {
    let h = b.x_mm - a.x_mm;
    let l = t.s.laenge();
    let mitte = t.punkt((a.x_mm + b.x_mm) / 2., m, rest)?;
    let differenz = (0..4)
        .map(|i| (mitte.k[i] - 0.5 * (a.k[i] + b.k[i])).abs())
        .fold(0., f64::max);
    // Mittelpunktsfehler als lokale Verschiebungsschranke, zusätzlich
    // ein gleichmäßig aufgelöstes Grundnetz über die gesamte Spannweite.
    let fein = differenz * l * l > 0.001 && differenz * h * l > 1e-6;
    // Bei kubischer Änderung kann der Mittelpunktsfehler exakt null sein.
    let feld = t.b.anteile.iter().any(|a| a.rand_uv[0] != a.rand_uv[1]);
    if (fein || h > l / 64. + EPS || (tiefe == 0 && feld)) && tiefe < 19 {
        verfeinern(t, a, mitte, m, rest, tiefe + 1, netz, protokoll)?;
        verfeinern(t, mitte, b, m, rest, tiefe + 1, netz, protokoll)?;
    } else {
        if fein && differenz * h * l > 0.0001 {
            m.genauigkeit = true;
        }
        let gerissen = mitte
            .dauer
            .map_or(mitte.kurz.zeta > 0., |p| p.ende.zeta > 0.);
        netz.push(Zelle {
            von: a.x_mm,
            bis: b.x_mm,
            links: a.k,
            rechts: b.k,
            gerissen,
        });
        protokoll.push(mitte);
    }
    Ok(())
}

/// y nach unten positiv. y'' = -κ. Für linear veränderliche Krümmung
/// sind die Koordinaten kubisch. Extremstellen liegen bei y' = 0.
fn kappa(q: [f64; 4]) -> Vektor {
    [q[0], q[1], q[2], q[2] - q[1], q[3], q[2], q[2] - q[1]]
}
fn integrieren(s: &Streifen, netz: &[Zelle], lang: bool) -> (Vec<Punkt>, Vec<Spitze>) {
    let l = s.laenge();
    let mut achse = [0.; ANZ];
    let mut phi = [0.; ANZ];
    let mut k0 = [0.; ANZ];
    let mut spitzen = vec![Spitze::default(); if lang { ANZ } else { 1 }];
    if !s.krag() {
        for g in netz {
            let h = g.bis - g.von;
            let a = kappa(g.links);
            let b = kappa(g.rechts);
            for j in 0..ANZ {
                phi[j] += h * ((l - g.von) * (a[j] + b[j]) / 2. - h * (a[j] + 2. * b[j]) / 6.) / l;
            }
        }
        for j in [VOR, ENDE, ABSOLUT] {
            k0[j] = -8. * s.ueberhoehung / l.powi(2);
            phi[j] -= 4. * s.ueberhoehung / l;
        }
    } else {
        let [a, b] = s.verdrehung_mrad.map(|v| v / 1000.);
        for j in [VOR, ENDE, ABSOLUT] {
            k0[j] = 2. * s.ueberhoehung / l.powi(2);
        }
        phi[VOR] = a;
        phi[ENDE] = b;
        phi[ABSOLUT] = b;
        phi[DANACH] = b - a;
        phi[ZUWACHS] = b - a;
    }
    let [al, bl] = s.setzung_links;
    let [ar, br] = s.setzung_rechts;
    achse[ABSOLUT] = bl;
    achse[ZUWACHS] = bl - al;
    if !s.krag() {
        phi[ABSOLUT] += (br - bl) / l;
        phi[ZUWACHS] += (br - ar - bl + al) / l;
    }
    let mut kurve = vec![Punkt { x_mm: 0., w: achse }];
    for g in netz {
        let h = g.bis - g.von;
        let a = kappa(g.links);
        let b = kappa(g.rechts);
        for (j, sp) in spitzen.iter_mut().enumerate() {
            let start = achse[j];
            let p = phi[j];
            let k = a[j] + k0[j];
            let dk = (b[j] - a[j]) / h;
            let wert = |x: f64| start + x * (p - x * (0.5 * k + x * dk / 6.));
            let mut pruefen = |x: f64| {
                if zwischen(x, 0., h) {
                    let w = wert(x);
                    if w.abs() > sp.w_mm.abs() {
                        *sp = Spitze {
                            x_mm: g.von + x,
                            w_mm: w,
                        };
                    }
                }
            };
            pruefen(0.);
            pruefen(h);
            if (dk * h).abs() <= 1e-14 * k.abs() {
                if k != 0. {
                    pruefen(p / k)
                }
            } else {
                let d = k * k + 2. * dk * p;
                if d >= 0. {
                    let q = -(k + d.sqrt().copysign(k));
                    if q != 0. {
                        pruefen(q / dk);
                        pruefen(-2. * p / q);
                    }
                }
            }
            achse[j] = wert(h);
            phi[j] = p - h * (k + 0.5 * h * dk);
        }
        kurve.push(Punkt {
            x_mm: g.bis,
            w: achse,
        });
    }
    (kurve, spitzen)
}
fn regeln(s: &Streifen, de: bool, a: &mut Auswertung) {
    let l = s.laenge();
    if s.ueberhoehung > l / 250. + EPS {
        hinweis(&mut a.offen,"Die Schalungsüberhöhung überschreitet den Richtwert L/250. Ausführung und Begründung prüfen.");
    }
    if s.krag() && de && s.nachbar_mm.is_none() {
        hinweis(
            &mut a.offen,
            "Kragarm mit dem zulässigen Durchhang des angrenzenden Feldes abgleichen.",
        );
    }
    let standard = l / if de && s.krag() { 100. } else { 250. };
    if s.grenze_mm > standard + EPS || s.ausbau_mm > l / 500. + EPS {
        hinweis(&mut a.offen,"Die Projektgrenzen sind größer als die Vergleichswerte nach 7.4.1. Abweichung und Empfindlichkeit des Ausbaus gesondert beurteilen.");
    }
    if s.setzung_links != [0.; 2] || s.setzung_rechts != [0.; 2] {
        hinweis(&mut a.offen,"Die Bewegungen der Auflager sind in der absoluten Linie enthalten. Die Grenzwerte beziehen sich auf die Auflagersehne. Übergänge zum Nachbarbauteil getrennt prüfen.");
    }
}
pub(super) fn rechnen(
    k: &Kontext<'_>,
    v: &Eingabe,
    z: &zeit::Zeit,
    s: &Streifen,
    faelle: &Faelle<'_>,
    a: &mut Auswertung,
    rest: &mut usize,
) -> R<()> {
    regeln(s, k.land == "DE", a);
    let vorher = &faelle[v.vor.as_str()].1;
    let spitze = v.spitze.as_ref().map(|name| &faelle[name.as_str()].1);
    let vor: Vec<_> = a
        .bereiche
        .iter()
        .map(|b| -> R<_> {
            let p = werte(&v.vor, vorher, s, b)?.0;
            let q = spitze
                .map(|m| werte(v.spitze.as_ref().unwrap(), m, s, b))
                .transpose()?
                .map(|t| t.0);
            Ok((p, q))
        })
        .collect::<R<_>>()?;
    for (&name, (art, map)) in faelle {
        let lang = *art == QP;
        let mut m = Befund::default();
        let anfang = *rest;
        let mut netz = vec![];
        let mut schnitte = vec![];
        let mut maxima = [0_f64; 8];
        let mut meldung = None;
        for (idx, b) in a.bereiche.iter().enumerate() {
            let (w, max, wechsel) = werte(name, map, s, b)?;
            if wechsel {
                hinweis(&mut a.offen,"Wechsel der Momentenrichtung innerhalb eines Streifenabschnitts. Kleinere Abschnitte und die örtliche Rissbildung zweidimensional prüfen.");
            }
            for j in 0..8 {
                maxima[j] = maxima[j].max(max[j])
            }
            let teil = Teil {
                k,
                zeit: z,
                s,
                b,
                idx,
                qs: Querschnitt::neu(k, b),
                w,
                vor: vor[idx].0,
                spitze: vor[idx].1,
                lang,
            };
            let lauf = |m: &mut Befund,
                        rest: &mut usize,
                        netz: &mut Vec<Zelle>,
                        schnitte: &mut Vec<Schnitt>|
             -> R<()> {
                let links = teil.punkt(b.von_mm, m, rest)?;
                let rechts = teil.punkt(b.bis_mm, m, rest)?;
                verfeinern(&teil, links, rechts, m, rest, 0, netz, schnitte)
            };
            if let Err(fehler) = lauf(&mut m, rest, &mut netz, &mut schnitte) {
                if *rest == 0 {
                    return Err(fehler);
                }
                let info = format!("Ab {} mm · {fehler}", super::z(b.von_mm));
                hinweis(&mut a.offen, format!("{name} · {info}"));
                meldung = Some(info);
                schnitte.clear();
                netz.clear();
                break;
            }
        }
        if maxima[5] > EPS || maxima[2] > EPS {
            hinweis(&mut a.offen,"Drillmomente oder Membranschub liegen vor. Die direkte Biegung des Streifens erfasst weder Torsionssteifigkeit noch Lastumlagerung oder schräge Risse.");
        }
        if maxima[4] > EPS || maxima[1] > EPS || maxima[7] > EPS {
            hinweis(&mut a.offen,"Querkräfte in Querrichtung, Querbiegung oder Querzug im Schnittfeld. Querkopplung, Stützung und tatsächliche 2D-Verformung separat nachweisen.");
        }
        if m.axial {
            hinweis(&mut a.offen,"Überwiegender Zug. Das Näherungsverfahren nach 7.4.3 für Biegung ist hier nicht gesichert.");
        }
        if maxima[0] > EPS {
            hinweis(&mut a.offen,"Normalkraft im Streifen berücksichtigt. Die Rissinterpolation setzt proportionale Laststeigerung voraus. Zwang und Stabilität prüfen.");
        }
        if m.druck {
            hinweis(&mut a.offen,"Bei einem Lastzeitpunkt liegt die Betondruckspannung über 0,45 fck(t). Nichtlineares Kriechen untersuchen.");
        }
        if m.stahl {
            hinweis(&mut a.offen,"Elastizitätsbereich der Bewehrung verlassen. Die Biegelinie ist nicht als Nachweis verwendbar.");
        }
        if m.wechsel || m.entlastet {
            hinweis(&mut a.offen,"Frühere Rissbildung mit Entlastung oder Wechsel der Zugseite. Rissschließung und Umlagerung gesondert berechnen.");
        }
        if m.genauigkeit {
            hinweis(
                &mut a.offen,
                "Rissgrenze numerisch zu scharf. Verfeinerung und Konvergenz kontrollieren.",
            );
        }
        let (kurve, extrem) = if netz.is_empty() {
            (vec![], vec![])
        } else {
            integrieren(s, &netz, lang)
        };
        let gerissen_mm = netz
            .iter()
            .filter(|n| n.gerissen)
            .map(|p| p.bis - p.von)
            .sum();
        let (mut ende_mm, mut nach_ausbau_mm, mut eta, mut eta_nach) = (None, None, None, None);
        let limit = s
            .nachbar_mm
            .filter(|_| s.krag() && k.land == "DE")
            .map_or(s.grenze_mm, |g| g.min(s.grenze_mm));
        if lang && !extrem.is_empty() {
            let end = extrem[ENDE].w_mm.abs();
            let nach = extrem[DANACH].w_mm.abs();
            ende_mm = Some(end);
            nach_ausbau_mm = Some(nach);
            if limit > 0. {
                eta = Some(end / limit);
            }
            eta_nach = Some(nach / s.ausbau_mm);
            if end > limit + EPS {
                a.fehler.push(format!(
                    "{name} · Durchhang {} mm über {} mm.",
                    super::z(end),
                    super::z(limit)
                ));
            }
            if nach > s.ausbau_mm + EPS {
                a.fehler.push(format!(
                    "{name} · Änderung nach Ausbau {} mm über {} mm.",
                    super::z(nach),
                    super::z(s.ausbau_mm)
                ));
            }
        }
        a.faelle.push(Fall {
            fall: name.into(),
            art: (*art).into(),
            n_max: maxima[0],
            m_max: maxima[3],
            quer_max: maxima[4],
            drill_max: maxima[5],
            zeta_max: m.max_zeta,
            gerissen_mm,
            kurve,
            schnitte,
            extrem,
            ende_mm,
            nach_ausbau_mm,
            grenze_mm: lang.then_some(limit),
            ausbaugrenze_mm: lang.then_some(s.ausbau_mm),
            eta,
            eta_nach,
            meldung,
            ausgewertet: anfang - *rest,
        });
    }
    Ok(())
}
