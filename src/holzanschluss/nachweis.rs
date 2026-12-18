//! Gruppenwiderstand, Querzug und bruchgefährdete Holzflächen.
//! Eine geometrisch unzulässige Gruppe erhält keinen nutzbaren Widerstand.
use super::*;
use gruppe::{Kontrolle, Punkt};
use stifte::Fuge;

#[derive(Serialize)]
pub(super) struct Querzug {
    pub seite: &'static str,
    pub rand: &'static str,
    pub verfahren: &'static str,
    pub kraft_kn: f64,
    pub he_mm: f64,
    pub tef_mm: f64,
    pub ar_mm: f64,
    pub ks: f64,
    pub kr: f64,
    pub kg: f64,
    pub rd_kn: Option<f64>,
    pub eta: Option<f64>,
}
fn querzug(
    v: &Eingabe,
    h: &Holz,
    s: &Seite,
    f: &[Punkt],
    zeit: Zeit,
    oben: bool,
    sperren: &mut BTreeSet<String>,
    offen: &mut BTreeSet<String>,
) -> Option<Querzug> {
    let aktiv = |i: usize| if oben { f[i][1] > EPS } else { f[i][1] < -EPS };
    let rand = if oben { "oben" } else { "unten" };
    let last = f
        .iter()
        .enumerate()
        .filter(|(i, _)| aktiv(*i))
        .map(|(_, x)| x[1].abs())
        .sum::<f64>()
        / s.anzahl_teile as f64;
    let kraft_kn = last.max(h.seitenkraft_kn);
    if kraft_kn <= EPS {
        return None;
    }
    let mut x = Vec::new();
    let mut hi = Vec::new();
    for r in &s.reihen {
        let mut belastet = false;
        for &i in r {
            if aktiv(i) || last <= EPS {
                belastet = true;
                x.push(s.punkte_mm[i][0])
            }
        }
        if belastet {
            let y = s.punkte_mm[r[0]][1];
            hi.push(if oben { y } else { s.h_mm - y })
        }
    }
    hi.sort_by(f64::total_cmp);
    x.sort_by(f64::total_cmp);
    x.dedup_by(|a, b| (*a - *b).abs() < EPS);
    let ar = x.last()? - x.first()?;
    let h1 = *hi.first()?;
    let he = s.h_mm - h1;
    let verh = he / s.h_mm;
    let ft = h.kmod(zeit, v.de()) / v.gamma_h();
    let mut result = Querzug {
        seite: s.name,
        rand,
        verfahren: "EC5 8.4",
        kraft_kn,
        he_mm: he,
        tef_mm: s.t_mm,
        ar_mm: ar,
        ks: 1.,
        kr: 1.,
        kg: 1.,
        rd_kn: None,
        eta: None,
    };
    if h1 <= EPS || he <= EPS {
        sperren.insert(format!(
            "{} · Verbindungsmittel außerhalb des Querschnitts.",
            s.name
        ));
        return Some(result);
    }
    if f.iter().any(|a| a[1] > EPS) && f.iter().any(|a| a[1] < -EPS) {
        offen.insert(format!("{} · Gegenläufige Querkräfte aus einem Moment. Richtungsweise Vergleichsrechnung, räumlichen Querzug gesondert beurteilen.",s.name));
    }
    let gleiche_gruppe = v.de() && h.nachbar_mm.is_some_and(|g| g <= 0.5 * s.h_mm);
    if gleiche_gruppe {
        sperren.insert(format!(
            "{} · Benachbarte Gruppen bis 0,5 h als gemeinsame Gruppe untersuchen.",
            s.name
        ));
        return Some(result);
    }
    let rd = if x.len() == 1 && !(v.de() && h.nachbar_mm.is_some_and(|g| g < 2. * s.h_mm)) {
        if h.nachbar_mm.is_some_and(|g| g < 2. * s.h_mm) {
            offen.insert(format!("{} · Benachbarter Queranschluss im Bereich von 2 h. Gruppeneinfluss separat prüfen.",s.name));
        }
        let en = 14. * s.t_mm * (he / (1. - verh)).sqrt() * ft * 0.001;
        if v.de() {
            en
        } else {
            h.quer_at_kn.map_or(en, |k| k.min(en))
        }
    } else if !v.de() {
        result.verfahren = "Österreichischer Projektwert";
        if let Some(k) = h.quer_at_kn {
            k
        } else {
            sperren.insert(format!("{} · Belegten österreichischen Querzugwiderstand je Holzteil für mehrere Spalten angeben.",s.name));
            return Some(result);
        }
    } else {
        result.verfahren = "DIN-NA zu 8.1.4";
        if x.windows(2).any(|p| p[1] - p[0] > 0.5 * s.h_mm + EPS) {
            sperren.insert(format!("{} · Querzuggruppe mit Abstand über 0,5 h aufteilen und Gruppeneinfluss nachweisen.",s.name));
            return Some(result);
        }
        if let Some(g) = h.nachbar_mm {
            if g < 2. * s.h_mm {
                result.kg = 0.5 + g / (4. * s.h_mm)
            }
        }
        if verh > 0.7 {
            result.verfahren = "DIN-NA zu 8.1.4 · he/h über 0,7";
            return Some(result);
        }
        if verh < 0.2 && zeit < Zeit::Kurz {
            sperren.insert(format!(
                "{} · he/h unter 0,2 ist nur bei kurzer Lasteinwirkung zulässig.",
                s.name
            ));
        }
        let schraube = v.stift.art == Mittel::Schraube;
        if schraube && !v.aufbau.holz() {
            result.verfahren = "Stahlblech mit Schrauben · Produktnachweis";
            if let Some(rd) = v.stift.schraube.quer_blech_rd_kn {
                result.rd_kn = Some(rd * result.kg);
                result.eta = Some(kraft_kn / (rd * result.kg));
                if (ar > s.h_mm || h.mehrere_nachbarn && result.kg < 1.)
                    && kraft_kn > 0.5 * rd * result.kg
                {
                    sperren.insert(
                        "Schraubengruppe mit Stahlblech · Verstärkung erforderlich.".into(),
                    );
                }
            } else {
                sperren.insert("Wirksame Anschlusstiefe und Querzugwiderstand der Stahlblech-Schrauben-Gruppe durch Produktnachweis belegen.".into());
            }
            return Some(result);
        }
        let mittig =
            matches!(v.aufbau, Aufbau::HolzZwei | Aufbau::BlechAussen) && s.anzahl_teile == 1;
        let faktor = if mittig { 2. } else { 1. };
        let einbindung = if schraube && s.name == "Hauptholz" {
            v.stift.schraube.eindringung_mm
        } else {
            s.t_mm
        };
        let tef = s
            .t_mm
            .min(faktor * einbindung)
            .min(faktor * (if schraube { 12. } else { 6. }) * v.stift.d);
        result.tef_mm = tef;
        result.ks = (0.7 + 1.4 * ar / s.h_mm).max(1.);
        result.kr = hi.len() as f64 / hi.iter().map(|x| (h1 / x).powi(2)).sum::<f64>();
        let r = result.ks
            * result.kr
            * result.kg
            * (6.5 + 18. * verh.powi(2))
            * (tef * s.h_mm).powf(0.8)
            * h.ft90
            * ft
            * 0.001;
        if h.mehrere_nachbarn && result.kg < 1. && kraft_kn > 0.5 * r {
            sperren.insert(format!("{} · Mehr als zwei Nachbargruppen und Querzug über der Hälfte des reduzierten Widerstands. Verstärkung nach DIN-NA (NA.13) erforderlich.",s.name));
        }
        if ar > s.h_mm && kraft_kn > 0.5 * r {
            sperren.insert(format!("{} · ar/h über 1 und Querzug über der Hälfte des Widerstands. Verstärkung erforderlich.",s.name));
        }
        r
    };
    result.rd_kn = Some(rd);
    result.eta = Some(kraft_kn / rd);
    Some(result)
}

#[derive(Serialize)]
pub(super) struct Block {
    pub modus: &'static str,
    pub l_t_mm: f64,
    pub l_v_mm: f64,
    pub netto_t_mm2: f64,
    pub netto_v_mm2: f64,
    pub kraft_kn: f64,
    pub rd_kn: f64,
    pub eta: f64,
}
fn block(
    v: &Eingabe,
    b: &Bild,
    st: &Stift,
    f: &[Punkt],
    stifte: &[Einzel],
    zeit: Zeit,
    offen: &mut BTreeSet<String>,
) -> Option<Block> {
    if v.aufbau.holz() || f.len() < 2 {
        return None;
    }
    let s = &b.haupt;
    let kraft_kn = f.iter().map(|p| p[0].abs()).sum::<f64>() / s.anzahl_teile as f64;
    if kraft_kn < EPS {
        return None;
    }
    let r = &s.reihen[0];
    let x = |i: usize| s.punkte_mm[i][0];
    if s.reihen.iter().any(|zeile| {
        zeile.len() != r.len()
            || zeile
                .iter()
                .zip(r)
                .any(|(&i, &j)| (x(i) - x(j)).abs() > EPS)
    }) {
        offen.insert("Versetzte äußere Reihen · Ausbruch entlang des tatsächlichen Blockumfangs gesondert nachweisen.".into());
        return None;
    }
    let d = st.d_eff_mm;
    let loch = if v.stift.art == Mittel::Schraube {
        v.stift.d
    } else {
        v.stift.loch_holz_mm
    };
    let t = st.t_haupt_mm;
    let l_t_mm = s.punkte_mm[s.reihen.last()?[0]][1]
        - s.punkte_mm[r[0]][1]
        - (s.reihen.len() - 1) as f64 * loch;
    let links = x(*r.last()?);
    let rechts = s.l_mm - x(r[0]);
    let l_v_mm = 2. * (links.min(rechts) - (r.len() as f64 - 0.5) * loch);
    if l_t_mm < 0. || l_v_mm <= 0. {
        return None;
    }
    let netto_t_mm2 = l_t_mm * t;
    let mut mindernd: Option<Block> = None;
    for stift in stifte {
        let fh = stift.fuge.fh_mpa[0]?;
        for &modus in &stift.fuge.massgebend {
            let tef = match modus {
                "8.9 a" => Some(0.4 * t),
                "8.9 b" => Some(1.4 * (st.my_rk_nmm / (fh * d)).sqrt()),
                "8.10 e" | "8.11 h" => Some(2. * (st.my_rk_nmm / (fh * d)).sqrt()),
                "8.10 d" | "8.11 g" => {
                    Some(t * ((2. + 4. * st.my_rk_nmm / (fh * d * t * t)).sqrt() - 1.))
                }
                _ => None,
            };
            let netto_v_mm2 = tef.map_or(l_v_mm * t, |w| l_v_mm * 0.5 * (l_t_mm + 2. * w));
            let rk = (1.5 * netto_t_mm2 * v.haupt.ft0).max(0.7 * netto_v_mm2 * v.haupt.fv);
            let rd_kn = rk * v.haupt.kmod(zeit, v.de()) / v.gamma_h() * 0.001;
            if mindernd.as_ref().is_none_or(|x| rd_kn < x.rd_kn) {
                mindernd = Some(Block {
                    modus,
                    l_t_mm,
                    l_v_mm,
                    netto_t_mm2,
                    netto_v_mm2,
                    kraft_kn,
                    rd_kn,
                    eta: kraft_kn / rd_kn,
                })
            }
        }
    }
    mindernd
}

#[derive(Serialize)]
pub(super) struct Netto {
    pub seite: &'static str,
    pub stifte: Vec<usize>,
    pub a1_mm: f64,
    pub flaeche_mm2: f64,
    pub ft0d_mpa: f64,
    pub faktor: f64,
    pub kraft_kn: f64,
    pub rd_kn: f64,
    pub eta: f64,
}

/// EN 5.2(4). Das Fenster der Breite a1,min wird entlang der Faser
/// verschoben. Je Schnittebene zählen alle Stifte innerhalb ±a1,min/2.
/// Bei verschiedenen Richtungen wird die größte Mindestteilung angesetzt.
fn netto(
    v: &Eingabe,
    st: &Stift,
    s: &Seite,
    f: &[Punkt],
    zeit: Zeit,
    haupt: bool,
) -> R<Option<Netto>> {
    let (h, innen) = if haupt {
        (&v.haupt, 1.)
    } else {
        (
            &v.lasche.holz,
            if v.lasche.ableitung == Ende::A {
                -1.
            } else {
                1.
            },
        )
    };
    let kraft_kn = -innen * f.iter().map(|p| p[0]).sum::<f64>() / s.anzahl_teile as f64;
    if kraft_kn <= EPS {
        return Ok(None);
    }
    let schraube = v.stift.art == Mittel::Schraube;
    let axial = schraube && (v.stift.seil || v.stift.schraube.zug);
    let a1_mm = f
        .iter()
        .map(|&p| gruppe::Regel::fuer(v, st, p, axial).a1)
        .fold(0., f64::max);
    let mut achsen = s
        .punkte_mm
        .iter()
        .enumerate()
        .map(|(i, &[x, _])| (x, i + 1))
        .collect::<Vec<_>>();
    achsen.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut stifte = vec![];
    let mut anfang = 0;
    for ende in 0..achsen.len() {
        while anfang < ende && achsen[ende].0 - achsen[anfang].0 >= a1_mm - EPS {
            anfang += 1
        }
        if ende + 1 - anfang > stifte.len() {
            stifte = achsen[anfang..=ende].iter().map(|x| x.1).collect();
        }
    }
    // Durchgehende Querschnittsschwächung mit dem Gewindeaußendurchmesser
    // ist für Schrauben auf der Spitzenseite eine konservative Vereinfachung.
    let loch = if schraube {
        v.stift.d
    } else {
        v.stift.loch_holz_mm
    };
    let flaeche_mm2 = s.t_mm * (s.h_mm - stifte.len() as f64 * loch);
    if flaeche_mm2 <= EPS {
        return Err(format!(
            "{} · Für den Zugnachweis verbleibt keine Nettofläche.",
            s.name
        ));
    }
    let faktor = if v.de() && s.anzahl_teile == 2 {
        // Deutsche NCI NA.8.1.6 (1), (4). Keine zusätzlichen
        // ausziehfesten Verbindungsmittel bei Stabdübeln unterstellt.
        if v.stift.art == Mittel::Stabduebel {
            0.4
        } else {
            2. / 3.
        }
    } else {
        1.
    };
    let ft0d_mpa = h.ft0 * h.kmod(zeit, v.de()) / v.gamma_h();
    let rd_kn = faktor * flaeche_mm2 * ft0d_mpa * 0.001;
    Ok(Some(Netto {
        seite: s.name,
        stifte,
        a1_mm,
        flaeche_mm2,
        ft0d_mpa,
        faktor,
        kraft_kn,
        rd_kn,
        eta: kraft_kn / rd_kn,
    }))
}

#[derive(Serialize)]
pub(super) struct Einzel {
    pub nr: usize,
    pub kraft_kn: Punkt,
    pub fuge: Fuge,
    pub reihenfaktor: f64,
    pub rd_kn: f64,
    pub eta_quer: f64,
    pub eta_zug: f64,
    pub eta: f64,
}
#[derive(Serialize)]
pub(super) struct Fallwert {
    pub last: Last,
    pub kmod: f64,
    pub anordnung: Vec<Kontrolle>,
    pub netto: Vec<Netto>,
    pub stifte: Vec<Einzel>,
    pub quer: Vec<Querzug>,
    pub block: Option<Block>,
    pub zug_rd_kn: f64,
    pub sperren: BTreeSet<String>,
    pub maximal: Option<f64>,
    pub massgebend: String,
}
impl Fallwert {
    fn wert(&mut self, eta: f64, bez: String) {
        if self.maximal.is_none_or(|x| eta > x) {
            self.maximal = Some(eta);
            self.massgebend = bez;
        }
    }
}
fn fall(v: &Eingabe, b: &Bild, st: &Stift, last: Last, offen: &mut BTreeSet<String>) -> Fallwert {
    let zeit = last.kled;
    let kmod = v.kmod(zeit);
    let mut a = Fallwert {
        last,
        kmod,
        anordnung: Vec::new(),
        netto: Vec::new(),
        stifte: Vec::new(),
        quer: Vec::new(),
        block: None,
        zug_rd_kn: 0.,
        sperren: BTreeSet::new(),
        maximal: None,
        massgebend: String::new(),
    };
    if let Some(err) = &a.last.sperre {
        a.sperren.insert(err.clone());
        return a;
    }
    let f = match b.verteilen(&a.last) {
        Ok(x) => x,
        Err(e) => {
            a.sperren.insert(e);
            return a;
        }
    };
    let zug = a.last.zug_kn > EPS;
    let faktor = kmod / v.gamma_v() * b.fugen as f64 * st.einzel_faktor;
    let mut pruefe = |h: &Holz, s: &Seite, vektoren: &[Punkt], haupt: bool| {
        let (sin, cos) = s.grad.to_radians().sin_cos();
        let parallel = st.tragen(v, b, [cos, sin], zug).rk_kn * faktor;
        let k = s.pruefen(v, st, parallel, vektoren);
        for x in k.engste.values().filter(|x| x.knapp()) {
            a.sperren.insert(format!(
                "{} · {} am Stift {} nur {:.2} mm, erforderlich {:.2} mm.",
                s.name, x.art, x.stift, x.vorhanden_mm, x.erforderlich_mm
            ));
        }
        a.anordnung.push(k);
        match netto(v, st, s, vektoren, zeit, haupt) {
            Ok(Some(z)) => a.netto.push(z),
            Ok(None) => (),
            Err(x) => {
                a.sperren.insert(x);
            }
        }
        for oben in [false, true] {
            if let Some(q) = querzug(v, h, s, vektoren, zeit, oben, &mut a.sperren, offen) {
                a.quer.push(q);
            }
        }
    };
    pruefe(&v.haupt, &b.haupt, &f, true);
    if let Some(s) = &b.lasche {
        let gegen = f
            .iter()
            .map(|&[u, w]| s.lokal([-u, -w]))
            .collect::<Vec<_>>();
        pruefe(&v.lasche.holz, s, &gegen, false)
    }
    a.zug_rd_kn = st.axial_rd(v, zeit) * f.len() as f64;
    if zug && a.zug_rd_kn <= 0. {
        a.sperren
            .insert("Für den Schraubenzug fehlt ein gültiger Widerstand.".into());
    }
    if !a.sperren.is_empty() {
        return a;
    }
    let eta_zug = if zug { a.last.zug_kn / a.zug_rd_kn } else { 0. };
    let interaktion = |eta: f64| {
        if zug && eta > EPS {
            eta.powi(2) + eta_zug.powi(2)
        } else {
            eta.max(eta_zug)
        }
    };
    for (i, &kraft_kn) in f.iter().enumerate() {
        let fuge = st.tragen(v, b, kraft_kn, zug);
        let reihenfaktor = a
            .anordnung
            .iter()
            .map(|x| x.reihenfaktor[i])
            .fold(1., f64::min);
        let rd_kn = faktor * fuge.rk_kn * reihenfaktor;
        let eta_quer = kraft_kn[0].hypot(kraft_kn[1]) / rd_kn;
        let eta = interaktion(eta_quer);
        let nr = i + 1;
        a.wert(
            eta,
            format!(
                "Stift {nr} · {}",
                if zug && eta_quer > EPS {
                    "8.28 · Scherung und Zug".to_owned()
                } else if zug {
                    "8.7.2 · Schraubenzug".to_owned()
                } else {
                    fuge.massgebend.join(" / ")
                }
            ),
        );
        a.stifte.push(Einzel {
            nr,
            kraft_kn,
            fuge,
            reihenfaktor,
            rd_kn,
            eta_quer,
            eta_zug,
            eta,
        });
    }
    for i in 0..a.anordnung.len() {
        for j in 0..a.anordnung[i].reihen.len() {
            let k = &a.anordnung[i];
            let r = &k.reihen[j];
            if r.parallel_kn > EPS {
                a.wert(
                    interaktion(r.eta),
                    format!("{} · Reihe {} längs zur Faser", k.seite, j + 1),
                );
            }
        }
    }
    for i in 0..a.netto.len() {
        let x = &a.netto[i];
        a.wert(x.eta, format!("{} · Zug im Nettoquerschnitt", x.seite));
    }
    for i in 0..a.quer.len() {
        let x = &a.quer[i];
        if let Some(e) = x.eta {
            a.wert(e, format!("{} · Querzug am Rand {}", x.seite, x.rand));
        }
    }
    if let Some(x) = block(v, b, st, &f, &a.stifte, zeit, offen) {
        a.wert(x.eta, format!("Ausbruch · Anhang A · {}", x.modus));
        a.block = Some(x);
    } else if !v.aufbau.holz() && f.len() >= 2 && f.iter().any(|a| a[0] < -EPS) {
        a.sperren.insert(
            "Für den belasteten Hirnholzrand fehlt der Nachweis des Ausbruchs am Gruppenumfang."
                .into(),
        );
        a.maximal = None;
        a.massgebend.clear();
        return a;
    }
    if zug && !v.aufbau.holz() {
        let z = &v.stift.schraube;
        if let Some(rd) = z
            .block_axial_rd_kn
            .filter(|x| gueltig(*x, 0.001, 1e8) && quelle(&z.blockbeleg))
        {
            a.wert(
                a.last.zug_kn / rd,
                "Axiales Blockscheren · Projektwert".into(),
            );
            offen.insert("Axiales Blockscheren und Interaktion der Stahlblech-Schraubengruppe anhand des gesonderten Nachweises prüfen.".into());
        } else {
            a.sperren.insert("Axial beanspruchte Stahlblech-Schraubengruppe · Blockscheren in Richtung der Schraubenachse gesondert nachweisen.".into());
            a.maximal = None;
            a.massgebend.clear();
            return a;
        }
    }
    if a.maximal.is_none_or(|x| !x.is_finite()) {
        a.sperren
            .insert("Keine endliche Ausnutzung ermittelbar.".into());
        a.maximal = None;
    }
    a
}

#[derive(Serialize)]
pub(super) struct Auswertung {
    pub stand: String,
    pub bild: Bild,
    pub stift: Stift,
    pub faelle: Vec<Fallwert>,
    pub offen: BTreeSet<String>,
    pub gesperrt: Vec<String>,
    pub ueberschritten: Vec<String>,
    pub massgebend: Option<usize>,
}
pub(super) fn rechnen(
    id: &str,
    v: &Eingabe,
    t: &Körper,
    run: &str,
    s: &System,
    fem: Option<(&Netz, &Lauf)>,
) -> R<Auswertung> {
    let (bild, stift) = v.pruefen(t, s)?;
    let stand = v.schluessel(run, id);
    if id.trim().is_empty()
        || run.is_empty()
        || stand != v.bestaetigt
        || (!v.manuell && s.bestaetigt != run)
    {
        return Err(
            "Systemstand oder Anschluss geändert. Angaben prüfen und erneut bestätigen.".into(),
        );
    }
    let mut offen = BTreeSet::new();
    if s.norm.as_ref().is_some_and(|x| x.probe) {
        offen.insert("Synthetische Einwirkungen. Keine Projektgeltung.".into());
    }
    if !s.kombinationen.is_empty() {
        offen.insert(
            "Freie Kombinationen außerhalb der klassifizierten Sätze gesondert untersuchen.".into(),
        );
    }
    if !v.de() {
        offen.insert("Österreichische Ergänzungen, Projektwerte und Einbaubedingungen anhand der geltenden Ausgabe prüfen.".into());
    }
    if !v.aufbau.holz() {
        offen.insert("Stahlblech mit Nettoquerschnitt, Lochleibung, Randabständen, Blockversagen und Biegung gesondert nachweisen.".into());
    }
    if bild.fugen == 1 {
        offen.insert("Einschnittige Verbindung · Zusatzmomente aus Exzentrizität in Dickenrichtung und deren Aufnahme gesondert nachweisen.".into());
    }
    let lasten = kraft::faelle(v, t, &bild, fem, &mut offen)?;
    if lasten
        .iter()
        .any(|a| a.m_knm.abs() > EPS || (a.fv_kn.abs() > EPS && a.fu_kn.abs() > EPS))
    {
        offen.insert("Neben reiner Zugspannung sind Biegung, Schub und Interaktion im geschwächten Querschnitt gesondert nachzuweisen.".into());
    }
    if lasten.iter().all(|a| {
        a.fu_kn.hypot(a.fv_kn) < EPS && a.m_knm.abs() < EPS && a.zug_kn < EPS && a.sperre.is_none()
    }) {
        offen.insert(
            "Keine bemessungsrelevante Anschlusslast vorhanden. Anschlussort und Lastpfad prüfen."
                .into(),
        );
    }
    let mut faelle = Vec::new();
    let mut ueberschritten = Vec::new();
    let mut gesperrt = Vec::new();
    let mut spitze = -1.;
    let mut massgebend = None;
    for last in lasten {
        let r = fall(v, &bild, &stift, last, &mut offen);
        if let Some(eta) = r.maximal {
            if eta > spitze {
                spitze = eta;
                massgebend = Some(faelle.len())
            }
            if eta > 1. {
                ueberschritten.push(r.last.fall.clone())
            }
        }
        if !r.sperren.is_empty() {
            gesperrt.push(r.last.fall.clone())
        }
        faelle.push(r);
    }
    if !gesperrt.is_empty() {
        massgebend = None
    }
    Ok(Auswertung {
        stand,
        bild,
        stift,
        faelle,
        offen,
        gesperrt,
        ueberschritten,
        massgebend,
    })
}
