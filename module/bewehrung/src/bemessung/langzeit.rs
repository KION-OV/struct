//! EC2 Generation 1. Biegeanteil eines frei gelagerten Balkens.
//! Die inkrementelle Überlagerung mit effektiven Moduln ist eine
//! Näherung für monoton wachsende Lasten. Keine Spannungsumlagerung
//! aus Systemzwang, keine Entlastung und keine Schubverformung.
use super::*;
use crate::laengs::Bilanz;
use sha2::{Digest, Sha256};
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Plan {
    quelle: String,
    modell: String,
    klasse: String,
    stufen: Vec<Stufe>,
    charakteristisch: String,
    parameter: BTreeMap<String, String>,
    stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Stufe {
    tag: String,
    fall: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Haftung {
    quelle: String,
    alpha: String,
    fctk: String,
    at_limit: String,
    lage: BTreeMap<String, String>,
    stand: String,
}
const KEYS: &[(&str, &str)] = &[
    ("rh", "Relative Luftfeuchte %"),
    ("u", "Trocknender Umfang mm"),
    ("temp", "Konstante Erhärtungstemperatur °C"),
    ("ts", "Trocknungsbeginn · Tag"),
    ("aus", "Ausbau · Tag"),
    ("t", "Endzeit · Tag"),
    ("qp", "Grenze Endwert quasi-ständig mm"),
    ("char", "Grenze charakteristisch mm"),
    ("diff", "Grenze Zuwachs nach Ausbau mm"),
    ("peak", "Grenze Zuwachs inkl. kurzzeitiger Last mm"),
];
pub(super) fn stand(e: &Eingabe, f: &Feld, bl: &Blatt) -> String {
    let daten = serde_json::to_vec(&(
        Eingabe::kontext(bl, f),
        &e.abschnitt,
        &e.beleg,
        &e.stoff,
        &e.manuell,
        &e.wahl,
        &e.alt,
        &e.lager,
        &f.laengs,
        &f.aussparungen,
    ))
    .unwrap();
    format!("{:x}", Sha256::digest(daten))
}
fn wahl(ui: &mut egui::Ui, id: impl std::hash::Hash, text: &mut String, namen: &[&str]) {
    if namen.is_empty() {
        ui.label("Zuerst passende GZG-Kombination auswählen oder manuell eingeben.");
    } else {
        auswahl(ui, id, text, namen)
    }
}
pub(super) fn dialog(e: &mut Eingabe, ui: &mut egui::Ui, f: &Feld, bl: &Blatt) {
    ui.collapsing("3.1.4 / 7.4.3 · Kriechen, Schwinden und Biegelinie", |ui| {
        zeit_ui(e, ui, f, bl)
    });
    ui.collapsing("8.4.2 · Verbundspannung je Längsstab", |ui| {
        haftung_ui(e, ui, f, bl)
    });
}
fn zeit_ui(e: &mut Eingabe, ui: &mut egui::Ui, f: &Feld, bl: &Blatt) {
    let mut aktiv = e.zeit.is_some();
    if aktiv {
        if ui.button("Zeitansatz entfernen").clicked() {
            e.zeit = None;
            return;
        }
    } else if ui.button("+ Zeitverlauf berechnen").clicked() {
        aktiv = true;
        e.zeit = Some(Plan::default())
    }
    if !aktiv {
        return;
    }
    let hash = stand(e, f, bl);
    let mut qp = BTreeSet::new();
    let mut ch = BTreeSet::new();
    if let Ok(saetze) = e.saetze(bl, f, &mut Bericht::default()) {
        for s in saetze {
            match s.art.as_str() {
                "SLS_QP" => {
                    qp.insert(s.name);
                }
                "SLS_CHAR" => {
                    ch.insert(s.name);
                }
                _ => {}
            }
        }
    }
    let qp: Vec<_> = qp.iter().map(String::as_str).collect();
    let ch: Vec<_> = ch.iter().map(String::as_str).collect();
    let p = e.zeit.as_mut().unwrap();
    ui.label("Einfach gelagerter Balken A–B. Vollständige GZG-Laststände in aufsteigender Reihenfolge. Gleiche Biegerichtung, keine Entlastung. Am Ausbautag aufgelegte Lasten zählen zum Ausbaustand.");
    zeile(ui, "Ausgabe, Abschnitte und Grenzwertquelle", &mut p.quelle);
    zeile(ui, "Beleg für Lagerung und Bauablauf", &mut p.modell);
    ui.label("Zementklasse");
    auswahl(ui, "zement", &mut p.klasse, &["S", "N", "R"]);
    for &(key, t) in KEYS {
        zeile(ui, t, p.parameter.entry(key.into()).or_default())
    }
    let mut weg = None;
    for (i, s) in p.stufen.iter_mut().enumerate() {
        ui.push_id(("zeit", i), |ui| {
            zeile(ui, "Lastaufbringung · Tag", &mut s.tag);
            ui.label("Bis hier gesamte quasi-ständige Einwirkung");
            wahl(ui, "qp", &mut s.fall, &qp);
            if ui.button("Laststufe entfernen").clicked() {
                weg = Some(i)
            }
        });
    }
    if let Some(i) = weg {
        p.stufen.remove(i);
    }
    if ui
        .add_enabled(p.stufen.len() < 24, egui::Button::new("+ Laststufe"))
        .clicked()
    {
        p.stufen.push(Stufe::default())
    }
    ui.label("Charakteristische Gesamtkombination am Endzeitpunkt");
    wahl(ui, "char", &mut p.charakteristisch, &ch);
    if p.stand != hash
        && ui
            .button("Zeitansatz den aktuellen Kombinationen und Stäben zuordnen")
            .clicked()
    {
        p.stand = hash
    }
    match graph(e, f, bl) {
        Ok(g) => g.ui(ui),
        Err(msg) => {
            ui.label(msg);
        }
    }
}
fn haftung_ui(e: &mut Eingabe, ui: &mut egui::Ui, f: &Feld, bl: &Blatt) {
    let mut aktiv = e.haftung.is_some();
    if aktiv {
        if ui.button("Verbundvergleich entfernen").clicked() {
            e.haftung = None;
            return;
        }
    } else if ui
        .button("+ Verbundansatz gegen Material und Lage prüfen")
        .clicked()
    {
        aktiv = true;
        e.haftung = Some(Haftung::default())
    }
    if !aktiv {
        return;
    }
    let hash = stand(e, f, bl);
    let h = e.haftung.as_mut().unwrap();
    zeile(ui, "Beleg, Ausgabe und Betonierlage", &mut h.quelle);
    zeile(ui, "αct für Verbund", &mut h.alpha);
    zeile(ui, "fctk,0.05 MPa", &mut h.fctk);
    if bl.land == "AT" {
        zeile(ui, "Guter Bereich ab Unterkante mm", &mut h.at_limit);
    }
    ui.label("Horizontale gerippte Stäbe bei Betonage von oben. Für Sonderverfahren andere Nachweise führen.");
    for (id, _, _, _) in &f.quelle.structure.longitudinal_mm {
        ui.horizontal_wrapped(|ui| {
            ui.label(id);
            auswahl(
                ui,
                ("haft", id),
                h.lage.entry(id.clone()).or_default(),
                &["gut", "mäßig"],
            );
        });
    }
    if h.stand != hash
        && ui
            .button("Verbundansatz dem aktuellen Stand zuordnen")
            .clicked()
    {
        h.stand = hash
    }
}
pub(super) fn beton(e: &Eingabe, bl: &Blatt) -> R<(f64, f64)> {
    let fck = e.n("fck")?;
    let klassen = [
        (12, 15, 1.1),
        (16, 20, 1.3),
        (20, 25, 1.5),
        (25, 30, 1.8),
        (30, 37, 2.),
        (35, 45, 2.2),
        (40, 50, 2.5),
        (45, 55, 2.7),
        (50, 60, 2.9),
    ];
    let (_, _, zug) = klassen
        .into_iter()
        .find(|&(fc, cube, _)| {
            fc as f64 == fck && bl.beton.replace(' ', "").to_uppercase() == format!("C{fc}/{cube}")
        })
        .ok_or("Betonklasse und fck nach Tabelle 3.1 prüfen (C12/15 bis C50/60)")?;
    if (e.n("fctm")? - 0.3 * fck.powf(2. / 3.)).abs() > 0.055 {
        return Err("fctm widerspricht Tabelle 3.1".into());
    }
    Ok((fck, zug))
}
impl Haftung {
    pub(super) fn pruefen(
        &self,
        e: &Eingabe,
        bl: &Blatt,
        f: &Feld,
        l: &Bilanz,
        b: &mut Bericht,
    ) -> R<()> {
        if self.stand != stand(e, f, bl) || self.quelle.trim().is_empty() {
            return Err("Quelle, Betonierlage und aktuelle Zuordnung erforderlich".into());
        }
        let (_, zug) = beton(e, bl)?;
        let alpha = zahl(&self.alpha)?;
        let fctk = zahl(&self.fctk)?;
        let gc = e.n("gc")?;
        if alpha <= 0.
            || alpha > 1.
            || gc < 1.
            || (bl.land == "DE" && alpha != 1.)
            || (zug - fctk).abs() > 1e-6
        {
            return Err("αct, γc oder fctk,0.05 prüfen".into());
        }
        let detail = f.laengs.as_ref().ok_or("Stäbe fehlen")?;
        let h = f.quelle.plan.section_mm[1];
        for p in &l.stab {
            let good = match self.lage.get(&p.id).map(String::as_str) {
                Some("gut") => true,
                Some("mäßig") => false,
                _ => return Err(format!("{} · Verbundbedingung fehlt", p.id)),
            };
            let limit = if bl.land == "DE" {
                if h > 600 {
                    h as f64 - 300.
                } else {
                    300.
                }
            } else {
                let x = zahl(&self.at_limit)?;
                if x <= 0. || x > h as f64 {
                    return Err("AT · Höhe des guten Bereichs nach Projektquelle prüfen".into());
                }
                x
            };
            if good && (h - p.y) as f64 > limit {
                return Err(format!(
                    "{} · gute Verbundlage bei Betonage von oben nicht belegt",
                    p.id
                ));
            }
            let eta1 = if good { 1. } else { 0.7 };
            let eta2 = 1f64.min((132. - p.d as f64) / 100.);
            let fd = 2.25 * eta1 * eta2 * alpha * fctk / gc;
            let (sigma, ist) =
                if let Some([a, c]) = &detail.staebe.get(&p.id).ok_or("Stab fehlt")?.lokal {
                    (zahl(a)?, zahl(c)?)
                } else {
                    (zahl(&detail.verbund.sigma)?, zahl(&detail.verbund.fbd)?)
                };
            if sigma <= 0.
                || sigma > e.n("fyk")? / e.n("gs")? + 1e-6
                || ist <= 0.
                || ist > fd + 1e-6
            {
                return Err(format!(
                    "{} · σsd oder fbd {} über zulässigem Ansatz (fbd ≤ {} MPa)",
                    p.id,
                    dez(ist),
                    dez(fd)
                ));
            }
            for a in &e.lager {
                if a.aktiv
                    && a.staebe.split_whitespace().any(|id| id == p.id)
                    && a.daten
                        .get("fbd")
                        .and_then(|v| zahl(v).ok())
                        .is_none_or(|x| x > fd + 1e-6)
                {
                    return Err(format!("{} · fbd am Endlager prüfen", p.id));
                }
            }
            b.notiz(format!("EC2 · 8.4.2 · {} · {} · αct {} · fctk {} · γc {} · η1 {} · η2 {} · fbd Ansatz {} / Grenze {} MPa · lb,rqd {} mm",p.id,self.quelle,dez(alpha),dez(fctk),dez(gc),dez(eta1),dez(eta2),dez(ist),dez(fd),dez(p.grund)));
        }
        Ok(())
    }
}
struct Klima {
    fck: f64,
    rh: f64,
    h0: f64,
    temp: f64,
    ts: f64,
    klasse: [f64; 4],
}
impl Klima {
    fn reife(&self, t: f64) -> f64 {
        t * (13.65 - 4000. / (273. + self.temp)).exp()
    }
    fn festigkeit(&self, t: f64) -> f64 {
        if t >= 28. {
            1.
        } else {
            (self.klasse[0] * (1. - (28. / t).sqrt())).exp()
        }
    }
    fn kriechen(&self, t0: f64, t: f64) -> (f64, f64, f64) {
        let f = self.fck + 8.;
        let alt = self.reife(t0);
        let a = (alt * (1. + 9. / (2. + alt.powf(1.2))).powf(self.klasse[1])).max(0.5);
        let ratio = (35. / f).min(1.);
        let hum = (1. + (1. - self.rh / 100.) / (0.1 * self.h0.cbrt()) * ratio.powf(0.7))
            * ratio.powf(0.2);
        let phi0 = hum * 16.8 / f.sqrt() / (0.1 + a.powf(0.2));
        let bh = (1.5 * (1. + (0.012 * self.rh).powi(18)) * self.h0 + 250. * ratio.sqrt())
            .min(1500. * ratio.sqrt());
        let dt = (t - t0).max(0.);
        (a, phi0, phi0 * (dt / (bh + dt)).powf(0.3))
    }
    fn schwinden(&self, t: f64) -> [f64; 3] {
        let [_, _, a, b] = self.klasse;
        let eps = 0.85
            * (220. + 110. * a)
            * (-b * (self.fck + 8.) / 10.).exp()
            * 1e-6
            * 1.55
            * (1. - (self.rh / 100.).powi(3));
        let h = self.h0;
        let kh = if h <= 200. {
            1. - 0.0015 * (h - 100.)
        } else if h <= 300. {
            0.85 - 0.001 * (h - 200.)
        } else {
            0.75 - 0.00025 * (h.min(500.) - 300.)
        };
        let dt = (t - self.ts).max(0.);
        [
            eps,
            eps * kh * dt / (dt + 0.04 * h.powf(1.5)),
            2.5 * (self.fck - 10.) * 1e-6 * (1. - (-0.2 * t.sqrt()).exp()),
        ]
    }
}

// Positives Feldmoment in Nmm. x ab A in mm.
struct Abschnitt {
    a: f64,
    b: f64,
    m: f64,
    v: f64,
    q: f64,
}
impl Abschnitt {
    fn wert(&self, x: f64) -> f64 {
        let dx = x - self.a;
        self.m + dx * (self.v + dx * self.q / 2.)
    }
}
struct Linie {
    teile: Vec<Abschnitt>,
}
impl Linie {
    fn lesen(fall: &str, art: &str, daten: &[Satz], len: f64) -> R<Self> {
        let mut p: Vec<_> = daten
            .iter()
            .filter(|s| s.name == fall && s.art == art)
            .collect();
        let seite = |s: &Satz| {
            if s.seite.starts_with("links") {
                0
            } else if s.seite.starts_with("rechts") {
                2
            } else {
                1
            }
        };
        p.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| seite(a).cmp(&seite(b))));
        if p.len() < 2
            || p[0].x.abs() > 1e-5
            || (p.last().unwrap().x - len).abs() > 1e-5
            || p[0].k[4].abs() > 1e-6
            || p.last().unwrap().k[4].abs() > 1e-6
            || seite(p[0]) != 2
            || seite(p.last().unwrap()) != 0
        {
            return Err(format!(
                "{fall} · {art} mit vollständigen Stationen und gelenkigen Enden A/B erforderlich"
            ));
        }
        if p.iter()
            .any(|s| [0, 1, 3, 5].iter().any(|&i| s.k[i].abs() > 1e-6))
        {
            return Err(format!(
                "{fall} · nur Biegung My mit Vz ohne N, Vy, Mt oder Mz"
            ));
        }
        let mut teile = vec![];
        for paar in p.windows(2) {
            let (a, b) = (paar[0], paar[1]);
            let dx = b.x - a.x;
            if dx < 1e-5 {
                if seite(a) != 0 || seite(b) != 2 || (a.k[4] - b.k[4]).abs() > 1e-6 {
                    return Err(format!(
                        "{fall} · widersprüchliche Grenzwerte bei {} mm",
                        dez(a.x)
                    ));
                }
                continue;
            }
            if seite(a) == 0 || seite(b) == 2 {
                return Err(format!(
                    "{fall} · am Lastsprung beide Schnittseiten angeben"
                ));
            }
            let abs = Abschnitt {
                a: a.x,
                b: b.x,
                m: -a.k[4] * 1e6,
                v: -a.k[2] * 1000.,
                q: -(b.k[2] - a.k[2]) * 1000. / dx,
            };
            if (abs.wert(b.x) + b.k[4] * 1e6).abs() > 1. + b.k[4].abs() * 0.001 {
                return Err(format!(
                    "{fall} · Moment und Querkraft im Abschnitt {}–{} mm widersprechen sich",
                    dez(a.x),
                    dez(b.x)
                ));
            }
            teile.push(abs)
        }
        Ok(Self { teile })
    }
    fn m(&self, x: f64) -> f64 {
        self.teile[self
            .teile
            .partition_point(|a| a.b < x)
            .min(self.teile.len() - 1)]
        .wert(x)
    }
}
struct Phase {
    tag: f64,
    name: String,
    last: Linie,
}
struct System<'a> {
    klima: Klima,
    b: f64,
    h: f64,
    len: f64,
    ec: f64,
    es: f64,
    ft: f64,
    fy: f64,
    ende: f64,
    aus: f64,
    stufen: Vec<Phase>,
    kurz: Linie,
    stahl: &'a Bilanz,
}
#[derive(Clone, Copy, Default)]
struct Form {
    y: f64,
    i: f64,
    s: f64,
}
struct Zone {
    oben: Vec<(f64, f64)>,
    b: f64,
    h: f64,
}
impl Zone {
    fn neu(sys: &System, x: f64) -> R<Self> {
        let staebe: Vec<_> = sys
            .stahl
            .stab
            .iter()
            .filter(|p| x >= p.von as f64 && x <= p.bis as f64)
            .collect();
        if staebe.iter().any(|p| {
            !staebe
                .iter()
                .any(|t| t.d == p.d && t.y == p.y && (p.x as f64 + t.x as f64 - sys.b).abs() < 1e-6)
        }) {
            return Err(format!(
                "{} mm · seitlich unsymmetrische Lage erfordert räumliche Verformungsrechnung",
                dez(x)
            ));
        }
        Ok(Self {
            oben: staebe
                .iter()
                .map(|p| (p.y as f64, p.flaeche * 100.))
                .collect(),
            b: sys.b,
            h: sys.h,
        })
    }
    fn form(&self, n: f64, gerissen: bool) -> R<Form> {
        // Der Beton wird im Druckbereich durch die Stäbe verdrängt.
        let gewicht = |y: f64, z: f64| if y <= z { n - 1. } else { n };
        let mut z = self.h;
        if gerissen {
            if self.oben.is_empty() {
                return Err("Zustand II ohne Zugbewehrung".into());
            }
            let (mut lo, mut hi) = (0., self.h);
            for _ in 0..42 {
                let x = (lo + hi) / 2.;
                let s = self.b * x * x / 2.
                    + self
                        .oben
                        .iter()
                        .map(|&(y, a)| gewicht(y, x) * a * (x - y))
                        .sum::<f64>();
                if s > 0. {
                    hi = x
                } else {
                    lo = x
                }
            }
            z = (lo + hi) / 2.;
        }
        let mut area = self.b * z;
        let mut stat = area * z / 2.;
        for &(y, a) in &self.oben {
            let as_ = gewicht(y, z) * a;
            area += as_;
            stat += y * as_;
        }
        let yc = stat / area;
        let mut i = self.b * z * (z * z / 12. + (z / 2. - yc).powi(2));
        let mut s = 0.;
        for &(y, a) in &self.oben {
            i += gewicht(y, z) * a * (y - yc).powi(2);
            s += a * (y - yc)
        }
        if !i.is_finite() || i <= 0. || yc >= self.h || yc <= 0. {
            return Err("Unbrauchbarer transformierter Querschnitt".into());
        }
        Ok(Form { y: yc, i, s })
    }
}
#[derive(Default, Clone, Copy)]
struct Kurve {
    eins: f64,
    zwei: f64,
    schw1: f64,
    schw2: f64,
    zeta: f64,
    mcr: f64,
    m: f64,
    spannung: f64,
}
impl Kurve {
    fn k(self) -> f64 {
        (1. - self.zeta) * (self.eins + self.schw1) + self.zeta * (self.zwei + self.schw2)
    }
    fn text(self) -> String {
        format!("M {} / Mcr {} kNm · ζ {} · κ Last I/II {} / {} · κ Schwinden I/II {} / {} · κ gesamt {} [10⁻⁶/mm]",dez(self.m/1e6),dez(self.mcr/1e6),dez(self.zeta),dez(self.eins*1e6),dez(self.zwei*1e6),dez(self.schw1*1e6),dez(self.schw2*1e6),dez(self.k()*1e6))
    }
}
impl System<'_> {
    fn schnitt(&self, x: f64) -> R<[Kurve; 3]> {
        let zone = Zone::neu(self, x)?;
        let mut out = [Kurve::default(); 3];
        let mut m0 = 0.;
        let mut zeta = 0f64;
        let mut stress = 0f64;
        let mut gerissen = false;
        let mut mcr = f64::INFINITY;
        let mut stahl_max = 0f64;
        for p in &self.stufen {
            let m = p.last.m(x).max(0.);
            let dm = m - m0;
            let cc = self.klima.festigkeit(p.tag);
            let e0 = self.ec * cc.powf(0.3);
            let i = zone.form(self.es / e0, false)?;
            let r = self.ft * cc * i.i / (self.h - i.y);
            mcr = mcr.min(r);
            gerissen |= m > mcr;
            if gerissen {
                let ii = zone.form(self.es / e0, true)?;
                let stahl = zone
                    .oben
                    .iter()
                    .map(|(y, _)| (y - ii.y).max(0.) * self.es / e0 * m / ii.i)
                    .fold(0., f64::max);
                stahl_max = stahl_max.max(stahl);
                stress = stress.max(m * ii.y / ii.i / (0.45 * (cc * (self.klima.fck + 8.) - 8.)));
                zeta = zeta.max((1. - 0.5 * (mcr / m).powi(2)).max(0.))
            } else {
                stress = stress.max(m * i.y / i.i / (0.45 * (cc * (self.klima.fck + 8.) - 8.)))
            }
            for (j, t) in [self.aus, self.ende].into_iter().enumerate() {
                if p.tag > t {
                    continue;
                }
                let ec = e0 / (1. + self.klima.kriechen(p.tag, t).2);
                let n = self.es / ec;
                out[j].eins += dm / (ec * zone.form(n, false)?.i);
                out[j].zwei += dm / (ec * zone.form(n, true)?.i);
                out[j].zeta = zeta;
                out[j].m = m;
                out[j].mcr = mcr;
            }
            m0 = m;
        }
        if stress > 1. + 1e-8 {
            return Err(format!(
                "{} mm · nichtlineares Kriechen erforderlich · σc / (0,45 fck(t₀)) = {}",
                dez(x),
                dez(stress)
            ));
        }
        let mk = self.kurz.m(x).max(0.);
        let nk = self.es / self.ec;
        let i = zone.form(nk, false)?;
        let ii = zone.form(nk, true)?;
        let dk = mk - m0;
        out[2] = out[1];
        out[2].m = mk;
        out[2].eins += dk / (self.ec * i.i);
        out[2].zwei += dk / (self.ec * ii.i);
        if mk > mcr {
            out[2].zeta = zeta.max(1. - (mcr / mk).powi(2))
        }
        if out[2].zeta > 0. {
            stahl_max = stahl_max.max(
                zone.oben
                    .iter()
                    .map(|(y, _)| (y - ii.y).max(0.) * nk * mk / ii.i)
                    .fold(0., f64::max),
            )
        }
        if stahl_max > self.fy {
            return Err(format!(
                "{} mm · elastischer Bereich des Stahls überschritten",
                dez(x)
            ));
        }
        if out[2].zeta > 0.
            && self.stahl.stab.iter().any(|p| {
                x >= p.von as f64 && x <= p.bis as f64 && (x < p.ab as f64 || x > p.ende as f64)
            })
        {
            return Err(format!(
                "{} mm · gerissener Abschnitt mit nicht voll verankerten Stäben",
                dez(x)
            ));
        }
        for (j, t) in [self.aus, self.ende].into_iter().enumerate() {
            let [_, cd, ca] = self.klima.schwinden(t);
            // Näherung 7.21 mit zeitabhängigem Ersatzmodul ab Trocknungsbeginn.
            let n = nk * (1. + self.klima.kriechen(self.klima.ts, t).2);
            let a = zone.form(n, false)?;
            let b = zone.form(n, true)?;
            out[j].schw1 = (cd + ca) * n * a.s / a.i;
            out[j].schw2 = (cd + ca) * n * b.s / b.i;
            out[j].spannung = stress;
        }
        out[2].schw1 = out[1].schw1;
        out[2].schw2 = out[1].schw2;
        out[2].spannung = stress;
        Ok(out)
    }
    fn grenzen(&self) -> R<Vec<f64>> {
        let mut xs = vec![0., self.len];
        for p in &self.stahl.stab {
            for x in [p.von, p.bis, p.ab, p.ende] {
                xs.push((x as f64).clamp(0., self.len))
            }
        }
        for l in self.stufen.iter().map(|p| &p.last).chain([&self.kurz]) {
            for a in &l.teile {
                xs.extend([a.a, a.b]);
                if a.q.abs() > 1e-10 {
                    let x = a.a - a.v / a.q;
                    if x > a.a && x < a.b {
                        xs.push(x)
                    }
                }
            }
        }
        xs.sort_by(f64::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        if xs.len() > 2048 {
            return Err("Zu viele Abschnittsgrenzen für den Langzeitnachweis".into());
        }
        // Differenzen der Laststände sind zwischen Grenzen quadratisch.
        for ab in xs.windows(2) {
            let (a, b) = (ab[0], ab[1]);
            let mut vor = [0.; 3];
            for l in self.stufen.iter().map(|p| &p.last).chain([&self.kurz]) {
                let m = [l.m(a), l.m((a + b) / 2.), l.m(b)];
                let [u, v, w] = std::array::from_fn(|j| m[j] - vor[j]);
                let c = 2. * (w + u - 2. * v);
                let d = w - u - c;
                if u.min(w) < -1. || c > 0. && d < 0. && d > -2. * c && u - d * d / (4. * c) < -1. {
                    return Err(format!(
                        "{}–{} mm · Lastumkehr oder Entlastung im Momentenverlauf",
                        dez(a),
                        dez(b)
                    ));
                }
                vor = m;
            }
        }
        Ok(xs)
    }
}

#[derive(Default, Clone, Copy)]
struct Spitze {
    x: f64,
    w: f64,
}
struct Zelle {
    a: f64,
    b: f64,
    k: [Kurve; 3],
}
impl Zelle {
    fn k(&self, j: usize) -> f64 {
        if j < 3 {
            self.k[j].k()
        } else {
            self.k[j - 2].k() - self.k[0].k()
        }
    }
}
struct Ergebnis {
    max: [Spitze; 5],
    werte: Vec<(f64, [f64; 5])>,
    zellen: Vec<Zelle>,
}
fn integrieren(len: f64, zellen: Vec<Zelle>) -> Ergebnis {
    let mut max = [Spitze::default(); 5];
    let mut w = [0.; 5];
    let mut phi = [0.; 5];
    let mut werte = vec![(0., w)];
    for f in &zellen {
        for (j, p) in phi.iter_mut().enumerate() {
            *p += f.k(j) * (f.b - f.a) * (len - (f.a + f.b) / 2.) / len;
        }
    }
    for f in &zellen {
        let dx = f.b - f.a;
        for j in 0..5 {
            let k = f.k(j);
            let wert = |x: f64| w[j] + x * (phi[j] - k * x / 2.);
            for x in [
                dx,
                if k.abs() > 1e-20 {
                    (phi[j] / k).clamp(0., dx)
                } else {
                    0.
                },
            ] {
                let y = wert(x);
                if y.abs() > max[j].w.abs() {
                    max[j] = Spitze { x: f.a + x, w: y }
                }
            }
            w[j] = wert(dx);
            phi[j] -= dx * k;
        }
        werte.push((f.b, w))
    }
    Ergebnis { max, werte, zellen }
}
impl System<'_> {
    fn integriere(&self, xs: &[f64], n: usize) -> R<Ergebnis> {
        let mut teile = vec![];
        for ab in xs.windows(2) {
            let (a, b) = (ab[0], ab[1]);
            let ns = ((b - a) * n as f64 / self.len).ceil().max(1.) as usize;
            let dx = (b - a) / ns as f64;
            for i in 0..ns {
                let links = a + i as f64 * dx;
                teile.push(Zelle {
                    a: links,
                    b: links + dx,
                    k: self.schnitt(links + dx / 2.)?,
                })
            }
        }
        let erg = integrieren(self.len, teile);
        if erg
            .werte
            .last()
            .unwrap()
            .1
            .iter()
            .any(|w| !w.is_finite() || w.abs() > 1e-6)
        {
            return Err("Biegelinie · Randbedingung am Lager verfehlt".into());
        }
        Ok(erg)
    }
    fn auswerten(&self, b: &mut Bericht, grenzen: [f64; 4]) -> R<Graph> {
        let mut xs = self.grenzen()?;
        // Alle Momentäste sind auf diesen Teilintervallen monoton. Rissbeginn
        // explizit trennen, damit die Steifigkeitssprünge nicht verschmiert werden.
        let mut risse = vec![];
        for paar in xs.windows(2) {
            let (x, y) = (paar[0], paar[1]);
            let delta = ((y - x) * 1e-7).min(1e-5);
            let links = self.schnitt(x + delta)?;
            let rechts = self.schnitt(y - delta)?;
            for j in 0..3 {
                if (links[j].zeta > 0.) != (rechts[j].zeta > 0.) {
                    let (mut lo, mut hi) = (x, y);
                    for _ in 0..28 {
                        let mid = (lo + hi) / 2.;
                        if (self.schnitt(mid)?[j].zeta > 0.) == (links[j].zeta > 0.) {
                            lo = mid
                        } else {
                            hi = mid
                        }
                    }
                    risse.push((lo + hi) / 2.);
                }
            }
        }
        xs.extend(risse);
        xs.sort_by(f64::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        let mut alt = self.integriere(&xs, 80)?;
        for n in [160, 320, 640, 1280, 2560, 5120] {
            let result = self.integriere(&xs, n)?;
            let fehler = (0..5)
                .map(|j| (result.max[j].w - alt.max[j].w).abs())
                .fold(0., f64::max);
            if fehler > 0.001
                || result
                    .max
                    .iter()
                    .skip(1)
                    .zip(grenzen)
                    .any(|(m, g)| (m.w.abs() - g).abs() <= fehler && fehler > 1e-7)
            {
                alt = result;
                continue;
            }
            let spann = result
                .zellen
                .iter()
                .map(|f| f.k[1].spannung)
                .fold(0., f64::max);
            b.notiz(format!("EC2 · 7.4.3 · Verlauf · A/B gelenkig · L {} mm · {} Zellen · Netzänderung max {} mm · w(A) = w(B) = 0 · max σc / (0,45 fck(t₀)) {} · Durchhang positiv",dez(self.len),result.zellen.len(),dez(fehler),dez(spann)));
            for (j, titel) in [
                "Ausbau",
                "Ende quasi-ständig",
                "Ende charakteristisch",
                "Zuwachs ab Ausbau quasi-ständig",
                "Zuwachs ab Ausbau charakteristisch",
            ]
            .iter()
            .enumerate()
            {
                let m = result.max[j];
                let text = format!(
                    "EC2 · 7.4.3 · {titel} · x {} mm · w {} mm",
                    dez(m.x),
                    dez(m.w)
                );
                if j == 0 {
                    b.notiz(text);
                    continue;
                }
                let g = grenzen[j - 1];
                let info = format!("{text} / Grenze {} mm · η {}", dez(g), dez(m.w.abs() / g));
                if m.w.abs() > g {
                    b.fehler(info)
                } else {
                    b.notiz(info)
                }
            }
            for (i, paar) in xs.windows(2).enumerate() {
                let x = (paar[0] + paar[1]) / 2.;
                let k = self.schnitt(x)?;
                let idx = result.werte.partition_point(|(s, _)| *s < paar[1] - 1e-6);
                let w = result.werte[idx].1;
                let label = format!(
                    "EC2 · 7.4.3 · Abschnitt {:03} · {}–{} mm",
                    i + 1,
                    dez(paar[0]),
                    dez(paar[1])
                );
                b.notiz(format!(
                    "{label} · w rechts Ausbau / QP / char / ΔQP / Δchar {} mm",
                    w.map(dez).join(" / ")
                ));
                for (j, t) in ["Ausbau", "Ende QP", "Ende char"].iter().enumerate() {
                    b.notiz(format!("{label} · Mitte {t} · {}", k[j].text()))
                }
            }
            return Ok(Graph {
                punkte: result.werte,
                max: result.max,
                grenzen,
                len: self.len,
            });
        }
        Err("Keine hinreichende Netzkonvergenz der Biegelinie".into())
    }
}
impl Plan {
    fn n(&self, k: &str) -> R<f64> {
        self.parameter
            .get(k)
            .and_then(|v| zahl(v).ok())
            .ok_or_else(|| format!("{} eingeben", KEYS.iter().find(|t| t.0 == k).unwrap().1))
    }
    pub(super) fn rechnen(
        &self,
        e: &Eingabe,
        bl: &Blatt,
        f: &Feld,
        l: &Bilanz,
        daten: &[Satz],
        b: &mut Bericht,
    ) -> R<Graph> {
        if e.generation != "1"
            || e.bezug != Eingabe::kontext(bl, f)
            || !l.fehler.is_empty()
            || self.stand != stand(e, f, bl)
            || self.quelle.trim().is_empty()
            || self.modell.trim().is_empty()
        {
            return Err(
                "Beleg für Zeitansatz, Bauablauf, Grenzwerte und aktuelle Zuordnung erforderlich"
                    .into(),
            );
        }
        if !f.aussparungen.trim().is_empty()
            || !f.quelle.plan.exclusions_mm.is_empty()
            || !f.quelle.plan.sections_mm.is_empty()
            || !l.stoesse.is_empty()
            || l.stab.iter().any(|p| !p.winkel.is_empty())
        {
            return Err(
                "Konstanter Vollquerschnitt ohne Aussparungen, Stöße oder Endbögen erforderlich"
                    .into(),
            );
        }
        let [a, end] = f.welt();
        if a[2] != end[2] {
            return Err("Biegelinie nur für horizontalen, einfach gelagerten Balken".into());
        }
        let [breite, h] = f.quelle.plan.section_mm.map(f64::from);
        let len = (end[0] as f64 - a[0] as f64).hypot(end[1] as f64 - a[1] as f64);
        if len < 2. * h {
            return Err("Kurzer Balken · gesondertes Tragmodell erforderlich".into());
        }
        let (fck, _) = beton(e, bl)?;
        let (ec, es, fy, ft) = (e.n("ec")?, e.n("es")?, e.n("fyk")?, e.n("fctm")?);
        if !(10000. ..=60000.).contains(&ec) || !(100000. ..=250000.).contains(&es) || fy > 700. {
            return Err("Elastizitätsmodul oder Stahlfestigkeit prüfen".into());
        }
        let (rh, u, temp, ts, aus, ende) = (
            self.n("rh")?,
            self.n("u")?,
            self.n("temp")?,
            self.n("ts")?,
            self.n("aus")?,
            self.n("t")?,
        );
        let h0 = 2. * breite * h / u;
        if !(40. ..=100.).contains(&rh)
            || !(5. ..=30.).contains(&temp)
            || u <= 0.
            || u > 2. * (breite + h)
            || h0 < 100.
            || ts < 1.
            || ts > aus
            || aus >= ende
            || ende > 36525.
        {
            return Err("RH 40–100 %, konstante Temperatur 5–30 °C, wirksamer Umfang, h₀ ≥ 100 mm und 1 ≤ ts ≤ Ausbau < Ende ≤ 36 525 Tage prüfen".into());
        }
        let grenzen = [
            self.n("qp")?,
            self.n("char")?,
            self.n("diff")?,
            self.n("peak")?,
        ];
        if grenzen.iter().any(|x| *x <= 0. || *x >= len) {
            return Err(
                "Vier positive Grenzwerte unterhalb der Spannweite in mm erforderlich".into(),
            );
        }
        let klasse = match self.klasse.as_str() {
            "S" => [0.38, -1., 3., 0.13],
            "N" => [0.25, 0., 4., 0.12],
            "R" => [0.2, 1., 6., 0.11],
            _ => return Err("Zementklasse S, N oder R wählen".into()),
        };
        let klima = Klima {
            fck,
            rh,
            h0,
            temp,
            ts,
            klasse,
        };
        if self.stufen.is_empty() || self.stufen.len() > 24 {
            return Err("Eine bis 24 kumulative Laststufen erforderlich".into());
        }
        let mut stufen = vec![];
        let mut tag = 0.;
        let mut namen = BTreeSet::new();
        for s in &self.stufen {
            let t0 = zahl(&s.tag)?;
            if t0 <= 3.
                || t0 <= tag
                || t0 >= ende
                || tag == 0. && t0 > aus
                || !namen.insert(&s.fall)
                || temp != 20. && (t0 < 28. || klima.reife(t0) < 28.)
            {
                return Err("Laststufen aufsteigend ab Tag > 3, erste bis Ausbau, letzte vor Ende. Frühe Festigkeit nur bei 20 °C. Keine doppelten Fälle.".into());
            }
            let phase = Phase {
                tag: t0,
                name: s.fall.clone(),
                last: Linie::lesen(&s.fall, "SLS_QP", daten, len)?,
            };
            tag = t0;
            stufen.push(phase);
        }
        let kurz = Linie::lesen(&self.charakteristisch, "SLS_CHAR", daten, len)?;
        let quelle = |name: &str| f.lauf.as_ref().filter(|l| l.faelle.contains_key(name));
        let mut vor: BTreeMap<String, f64> = BTreeMap::new();
        for name in stufen
            .iter()
            .map(|s| &s.name)
            .chain([&self.charakteristisch])
        {
            if quelle(name).is_some() != quelle(&self.charakteristisch).is_some() {
                return Err("Manuelle und STRUCT-Zeitverläufe getrennt führen".into());
            }
            if let Some(lauf) = quelle(name) {
                if lauf.analyse != "linear" {
                    return Err("Für Laststufen ist ein linearer STRUCT-Lauf erforderlich".into());
                }
                if let Some(d) = &lauf.design {
                    let k = d
                        .combinations
                        .iter()
                        .find(|k| &k.case == name)
                        .ok_or("Kombinationsbezug fehlt")?;
                    if vor
                        .iter()
                        .any(|(key, x)| k.factors.get(key).copied().unwrap_or(0.) < *x)
                        || k.factors.values().any(|x| *x < 0.)
                    {
                        return Err(
                            "Abnehmende oder negative Kombinationsfaktoren im Bauablauf".into()
                        );
                    }
                    vor = k.factors.clone();
                }
                let r = lauf
                    .lager
                    .get(name)
                    .ok_or("Lagerreaktionen fehlen · STRUCT-Bericht neu einlesen")?;
                let fall = lauf
                    .schnitte
                    .as_ref()
                    .and_then(|d| d.cases.iter().find(|c| &c.case == name))
                    .ok_or("Schnittfolge fehlt")?;
                for (i, p) in r.iter().enumerate() {
                    let (_, v) = p.ok_or("Einfaches Endlager nicht eindeutig")?;
                    let soll = if i == 0 {
                        -fall.samples.first().unwrap().values[2]
                    } else {
                        fall.samples.last().unwrap().values[2]
                    };
                    if v[2] < 0.
                        || (v[2] - soll).abs() > 1e-6
                        || v.iter().enumerate().any(|(j, x)| j != 2 && x.abs() > 1e-6)
                    {
                        return Err(
                            "Endreaktionen und freies Balkenmodell widersprechen sich".into()
                        );
                    }
                }
            }
        }
        b.notiz(format!("EC2 · 3.1.4 / Anhang B · {} · {} · {} · RH {} % · Umfang {} mm · h₀ {} mm · {} °C · ts {} d · fcm {} MPa · Ecm {} MPa · charakteristisch {}",self.quelle,self.modell,self.klasse,dez(rh),dez(u),dez(h0),dez(temp),dez(ts),dez(fck+8.),dez(ec),self.charakteristisch));
        for (titel, t) in [("Ausbau", aus), ("Ende", ende)] {
            let [eps, cd, ca] = klima.schwinden(t);
            b.notiz(format!("EC2 · 3.1.4 · {titel} {} d · εcd,0 {} · εcd {} · εca {} · εcs {} [µm/m Verkürzung]",dez(t),dez(eps*1e6),dez(cd*1e6),dez(ca*1e6),dez((cd+ca)*1e6)));
            for (j, p) in stufen.iter().enumerate().filter(|(_, s)| s.tag <= t) {
                let (alt, phi0, phi) = klima.kriechen(p.tag, t);
                b.notiz(format!("EC2 · Anhang B · {titel} · Stufe {:02} {} ab {} d · tT {} d · t₀ angepasst {} d · φ₀ {} · φ {} · Ec,eff {} MPa",j+1,p.name,dez(p.tag),dez(klima.reife(p.tag)),dez(alt),dez(phi0),dez(phi),dez(ec*klima.festigkeit(p.tag).powf(0.3)/(1.+phi))));
            }
        }
        b.notiz("EC2 · 7.4.3 · Kumulative QP-Laststufen mit altersabhängigem Ersatzmodul. Rissinterpolation β 0,5 dauerhaft und β 1 für den einmaligen charakteristischen Zuwachs. Schwindkrümmung mit Ersatzmodul ab ts. Biegeanteil ohne Schub, Zwang und Systemumlagerung.".into());
        let sys = System {
            klima,
            b: breite,
            h,
            len,
            ec,
            es,
            ft,
            fy,
            ende,
            aus,
            stufen,
            kurz,
            stahl: l,
        };
        sys.auswerten(b, grenzen)
    }
}

#[derive(Clone)]
pub(super) struct Graph {
    max: [Spitze; 5],
    grenzen: [f64; 4],
    punkte: Vec<(f64, [f64; 5])>,
    len: f64,
}
fn graph(e: &Eingabe, f: &Feld, bl: &Blatt) -> R<Graph> {
    thread_local! {static MERKER:std::cell::RefCell<Option<(Vec<u8>,R<Graph>)>>=const{std::cell::RefCell::new(None)};}
    let key = serde_json::to_vec(&(e, f, bl)).map_err(|_| "Ungültiger Stand")?;
    MERKER.with_borrow_mut(|mem| {
        if mem.as_ref().is_none_or(|(k, _)| *k != key) {
            let erg = (|| {
                let mut b = Bericht::default();
                let l = f
                    .laengs
                    .as_ref()
                    .ok_or("Längsbewehrung ergänzen")?
                    .bilanz(&f.quelle);
                let saetze = e.saetze(bl, f, &mut b)?;
                e.zeit
                    .as_ref()
                    .ok_or("Zeitansatz fehlt")?
                    .rechnen(e, bl, f, &l, &saetze, &mut b)
            })();
            *mem = Some((key, erg));
        }
        mem.as_ref().unwrap().1.clone()
    })
}
const LEGEND: [(&str, [u8; 3]); 5] = [
    ("Ausbau", [91, 105, 127]),
    ("QP", [0, 112, 126]),
    ("char", [33, 61, 141]),
    ("Δ QP", [166, 72, 25]),
    ("Δ char", [132, 49, 121]),
];
impl Graph {
    fn bereich(&self) -> (f64, f64) {
        let (a, b) = self
            .punkte
            .iter()
            .flat_map(|(_, p)| p)
            .fold((0f64, 0f64), |(a, b), &x| (a.min(x), b.max(x)));
        (a, b.max(a + 0.001))
    }
    fn ui(&self, ui: &mut egui::Ui) {
        let (a, b) = self.bereich();
        for (i, p) in self.max.iter().enumerate() {
            let mut label = format!("{} · {} mm bei x = {} mm", LEGEND[i].0, dez(p.w), dez(p.x));
            if i > 0 {
                let grenze = self.grenzen[i - 1];
                label += &format!(" · Grenze {} mm", dez(grenze));
                if p.w.abs() > grenze {
                    ui.colored_label(crate::design::RED, format!("{label} · überschritten"));
                    continue;
                }
            }
            ui.label(label);
        }
        ui.label(format!(
            "Biegelinie in mm · {} oben bis {} unten",
            dez(a),
            dez(b)
        ));
        ui.horizontal_wrapped(|ui| {
            for (t, [r, g, b]) in LEGEND {
                ui.colored_label(egui::Color32::from_rgb(r, g, b), t);
            }
        });
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 132.), egui::Sense::hover());
        let p = ui.painter();
        for (j, (_, [r, g, bl])) in LEGEND.iter().copied().enumerate() {
            let punkte = self
                .punkte
                .iter()
                .map(|(x, w)| {
                    egui::pos2(
                        rect.left() + rect.width() * (x / self.len) as f32,
                        rect.top() + rect.height() * ((w[j] - a) / (b - a)) as f32,
                    )
                })
                .collect();
            p.add(egui::Shape::line(
                punkte,
                egui::Stroke::new(1.7_f32, egui::Color32::from_rgb(r, g, bl)),
            ));
        }
        if let Some(pos) = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|p| rect.contains(*p))
        {
            let x = (pos.x - rect.left()) as f64 / rect.width() as f64 * self.len;
            if let Some((x, w)) = self
                .punkte
                .iter()
                .min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()))
            {
                ui.label(format!(
                    "Station {} mm · {} mm",
                    dez(*x),
                    w.map(dez).join(" / ")
                ));
            }
        }
    }
}
pub(crate) fn diagramm(f: &Feld, bl: &Blatt) -> String {
    let profil = bl.profil(f);
    let Some(e) = profil
        .ec2
        .get(&bl.land)
        .filter(|e| e.aktiv && e.zeit.is_some())
    else {
        return String::new();
    };
    let Ok(g) = graph(e, f, bl) else {
        return String::new();
    };
    let (a, b) = g.bereich();
    let mut out=format!("<div style='break-inside:avoid'><h3>Biegelinie · Durchhang positiv · mm</h3><svg viewBox='0 0 920 255' width='100%' font-size='15'><path d='M74 32 V212 H902 V32' stroke='#9caebd' fill='none'/><text x='1' y='39'>{}</text><text x='1' y='212'>{}</text><text x='74' y='238'>A · 0</text><text x='902' y='238' text-anchor='end'>B · {} mm</text>",dez(a),dez(b),dez(g.len));
    for (j, (t, [r, gr, bl])) in LEGEND.iter().copied().enumerate() {
        let pts = g
            .punkte
            .iter()
            .map(|(x, w)| {
                format!(
                    "{:.3},{:.3}",
                    74. + 828. * x / g.len,
                    32. + 180. * (w[j] - a) / (b - a)
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        out+=&format!("<text x='{}' y='19' fill='rgb({r},{gr},{bl})'>{t}</text><polyline points='{pts}' stroke='rgb({r},{gr},{bl})' stroke-width='2' fill='none'/>",74+158*j);
    }
    out += "</svg></div>";
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gleichlast_und_klima() {
        // Unabhängige geschlossene Lösung 5 q L⁴ / (384 EI) und
        // Zweipunktgleichgewicht bei reiner Gleichlast.
        let len = 6000_f64;
        let q = 20.;
        let ei = 33000. * 300. * 550_f64.powi(3) / 12.;
        let daten: Vec<_> = [(0., "rechts", -60.), (len, "links", 60.)]
            .into_iter()
            .map(|(x, seite, v)| Satz {
                name: "Last".into(),
                art: "SLS_QP".into(),
                seite: seite.into(),
                k: [0., 0., v, 0., 0., 0.],
                x,
            })
            .collect();
        let last = Linie::lesen("Last", "SLS_QP", &daten, len).unwrap();
        let zellen = (0..1000)
            .map(|i| {
                let a = i as f64 * 6.;
                let eins = last.m(a + 3.) / ei;
                Zelle {
                    a,
                    b: a + 6.,
                    k: [Kurve {
                        eins,
                        ..Default::default()
                    }; 3],
                }
            })
            .collect();
        let result = integrieren(len, zellen);
        let w = 5. * q * len.powi(4) / (384. * ei);
        assert!((result.max[0].w - w).abs() < 0.00001);
        assert!((result.max[0].x - len / 2.).abs() < 1e-5);
        assert_eq!(result.max[4].w, 0.);
        let klima = Klima {
            fck: 25.,
            rh: 60.,
            h0: 200.,
            temp: 20.,
            ts: 7.,
            klasse: [0.25, 0., 4., 0.12],
        };
        let (a, phi0, phi) = klima.kriechen(28., 365.);
        // B.3a, B.8a für fcm 33. h0=200 liegt auf einem Tabellenstützpunkt.
        assert!((a - 28.).abs() < 0.1);
        assert!((phi0 - 2.406394).abs() < 1e-6);
        assert!((phi - 1.799532).abs() < 1e-6);
        assert_eq!(klima.schwinden(7.)[1], 0.);
        assert_eq!(klima.kriechen(28., 28.).2, 0.);
        let [eps, cd, ca] = klima.schwinden(365.);
        assert!(
            (eps * 1e6 - 458.807).abs() < 0.001
                && (cd * 1e6 - 296.336).abs() < 0.001
                && (ca * 1e6 - 36.679).abs() < 0.001
        );
    }
    #[test]
    #[ignore = "Benötigt die synthetischen Endlagerentwürfe DE und AT in REBAR_ABGLEICH"]
    fn zeit_austausch() {
        use crate::{ausgabe, entwurf, plan::Plan as Quelle};
        let root = std::path::PathBuf::from(std::env::var_os("REBAR_ABGLEICH").unwrap());
        for land in ["DE", "AT"] {
            let dir = root.join("Bemessung").join(land);
            let p = Quelle::oeffnen(
                &dir.join("Traeger.kplan"),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(p.bezug.projekt_id, "STRUCT-REBAR-TEST");
            let mut s = entwurf::lesen(&dir.join("Endauflager/Bewehrung.json"), &p).unwrap();
            let f = s.fach.feld.as_mut().unwrap();
            let l = f.laengs.as_mut().unwrap();
            for id in ["L1", "L2"] {
                l.staebe.get_mut(id).unwrap().lokal = Some(["100".into(), "2.1".into()]);
            }
            l.bestaetigung = l.hash(&f.quelle);
            let bl = &mut s.blatt;
            bl.index = "3".into();
            let mut profil = bl.profil(f);
            let e = profil.ec2.get_mut(land).unwrap();
            let quelle="Synthetische Eingabe 3 · EC2 Gen. 1 · 3.1.4, Anhang B, 7.4.3, 8.4.2 · keine national bestätigten Werte".to_string();
            let mut zeit=Plan{quelle:quelle.clone(),stand:stand(e,f,bl),modell:"UZ-04 · horizontal, frei gelagert, Ausbau vor Nutzlast. Grenzwerte nur zum Test.".into(),klasse:"N".into(),charakteristisch:"SLS_CHAR-009".into(),..Default::default()};
            for (k, v) in [
                ("rh", "70"),
                ("u", "1400"),
                ("temp", "20"),
                ("ts", "7"),
                ("aus", "90"),
                ("t", "18250"),
                ("qp", "24"),
                ("char", "30"),
                ("diff", "12"),
                ("peak", "18"),
            ] {
                zeit.parameter.insert(k.into(), v.into());
            }
            for (tag, fall) in [("28", "SLS_QP-001"), ("120", "SLS_QP-006")] {
                zeit.stufen.push(Stufe {
                    tag: tag.into(),
                    fall: fall.into(),
                });
            }
            let mut haftung = Haftung {
                quelle,
                stand: stand(e, f, bl),
                alpha: "1".into(),
                fctk: "2".into(),
                at_limit: if land == "AT" {
                    "250".into()
                } else {
                    String::new()
                },
                ..Default::default()
            };
            for id in ["L1", "L2", "L3", "L4"] {
                haftung.lage.insert(
                    id.into(),
                    if id == "L1" || id == "L2" {
                        "mäßig"
                    } else {
                        "gut"
                    }
                    .into(),
                );
            }
            e.haftung = Some(haftung);
            e.zeit = Some(zeit);
            let z = f.layout(&f.entwurf).unwrap();
            let mut falsch = e.clone();
            falsch
                .haftung
                .as_mut()
                .unwrap()
                .lage
                .insert("L1".into(), "gut".into());
            let mut sperre = Bericht::default();
            falsch.pruefen(bl, f, &f.entwurf, &z, &mut sperre);
            assert!(sperre.fehler.iter().any(|t| t.contains("Verbundlage")));
            let mut falsch = e.clone();
            falsch.stoff.insert("ec".into(), "32000".into());
            assert!(graph(&falsch, f, bl).is_err());
            let mut falsch = e.clone();
            falsch.zeit.as_mut().unwrap().stufen[1].tag = "12".into();
            assert!(graph(&falsch, f, bl).is_err());
            let mut falsch = e.clone();
            falsch
                .zeit
                .as_mut()
                .unwrap()
                .parameter
                .insert("diff".into(), "0.1".into());
            let mut b = Bericht::default();
            falsch.pruefen(bl, f, &f.entwurf, &z, &mut b);
            assert!(
                b.fehler.iter().any(|t| t.contains("Zuwachs ab Ausbau")),
                "{:?}",
                b.fehler
            );
            bl.profile.insert(crate::norm::schluessel(f), profil);
            let b = bl.bericht(f, &f.entwurf, &z);
            assert!(b.fehler.is_empty(), "{:?}", b.fehler);
            for t in b.vergleich.iter().filter(|x| {
                x.starts_with("EC2 · 7.4.3 ·") && !x.contains("Abschnitt") || x.contains("φ₀")
            }) {
                println!("{land} · {t}")
            }
            assert!(!b
                .offen
                .iter()
                .any(|t| t.contains("Verformung und Langzeitwirkung")));
            s.notiz="Synthetischer Zeitverlauf UZ-04 · je 350 mm lokaler Betonüberstand. Langzeitwerte und Grenzwerte nur zum Softwareabgleich. Keine Freigabe.".into();
            let html = ausgabe::dokument(&p, &s, false, false).unwrap();
            assert!(html.contains("Biegelinie · Durchhang positiv") && html.contains("8.4.2 · L1"));
            let ziel = dir.join("Langzeit");
            std::fs::create_dir_all(&ziel).unwrap();
            let pfad = ziel.join("Bewehrung.json");
            if !pfad.exists() {
                entwurf::speichern(&pfad, &p, &s).unwrap();
            }
            let neu = entwurf::lesen(&pfad, &p).unwrap();
            assert_eq!(html, ausgabe::dokument(&p, &neu, false, false).unwrap());
            let plan = ziel.join("Pruefplan.html");
            if !plan.exists() {
                ausgabe::speichern(&plan, &p, &neu, false, false).unwrap()
            }
            crate::bemessung::zwang::altvergleich(&std::fs::read_to_string(plan).unwrap(), &html);
        }
    }
}
