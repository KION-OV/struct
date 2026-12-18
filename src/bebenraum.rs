//! Räumliche Erweiterung des gemeinsamen EC8-Modells.
use super::{
    hash, leer, modal, momente, pos, AtomicBool, Eingabe as Basis, Fall, Lauf, Modell, Netz,
    Ordering, Spektrum, System, G, R,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[path = "bebenraum/antwort.rs"]
mod antwort;
#[path = "bebenraum/regel.rs"]
mod regel;
#[cfg(test)]
#[path = "bebenraum/test.rs"]
mod test;
#[path = "bebenraum/sicht.rs"]
mod ui;
pub use ui::Sicht;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub z: Spektrum,
    pub plateau: f64,
    pub qdz: f64,
    pub quelle: String,
    pub richtung: String,
    pub anteil: Option<f64>,
    pub vergroessern: Option<bool>,
    pub stabilitaet: String,
    pub regel: String,
    pub scheibe: Option<bool>,
    pub symmetrie: Option<bool>,
    pub kompakt: Option<bool>,
    pub stetig: Option<bool>,
    pub klasse: String,
    pub duktil: String,
    pub qmax: f64,
    pub qh: f64,
    pub tc: f64,
    pub q0: [f64; 2],
    pub kapazitaet: [Option<f64>; 2],
    pub stand: String,
}
fn schluessel(v: &Eingabe, b: &Basis, run: &str) -> String {
    let mut x = v.clone();
    x.stand.clear();
    let mut h = b.clone();
    h.stand.clear();
    hash(&("EC8-XYZ-1", run, h, x))
}
impl Eingabe {
    fn pruefen(&self, b: &Basis, s: &System, m: &Netz, run: &str) -> R<()> {
        if b.erforderlich != Some(true) || b.vertikal != Some(true) {
            return Err("Im EC8-Grunddialog Erdbeben und Vertikalanteil aktivieren".into());
        }
        // Der horizontale Validator schützt seinen eigenen Ausgabepfad vor Z-Anregung.
        // Die identischen horizontalen Eingangsdaten werden hier um einen eigenen Z-Pfad ergänzt.
        let mut h = b.clone();
        h.vertikal = Some(false);
        h.basispruefung(s)?;
        let n = s.norm.as_ref().ok_or("Normlauf fehlt")?;
        if leer(run)
            || run != s.bestaetigt
            || leer(&s.pruefer)
            || hash(&(n, &m.design, &s.kombinationen)) != m.regelstand
        {
            return Err("Aktuellen bestätigten FEM-Normlauf laden".into());
        }
        if [
            &self.quelle,
            &self.richtung,
            &self.stabilitaet,
            &self.regel,
            &self.duktil,
            &self.klasse,
        ]
        .iter()
        .any(|a| leer(a))
            || self
                .quelle
                .contains(if b.land == "DE" { "ÖNORM" } else { "DIN " })
        {
            return Err("Z-Spektrum, Richtungsregel, Stabilität, Regelmäßigkeit und Duktilität mit nationaler Ausgabe und Abschnitt belegen".into());
        }
        if self.vergroessern.is_none()
            || self.anteil.is_some_and(|x| !(0.01..=1.).contains(&x))
            || !(1.0..=10.).contains(&self.qdz)
        {
            return Err("Richtungsanteil, qd,Z und Verfahren für P-Δ wählen".into());
        }
        self.z.pruefen()?;
        if self.z.tabelle.is_empty()
            && (self.z.boden != 1.
                || !(1.0..=1.5).contains(&self.z.q)
                || !(1.0..=5.).contains(&self.plateau)
                || (b.daempfung - 0.05).abs() > 1e-8
                || (self.z.gamma - b.spektrum.gamma).abs() > 1e-7 && b.spektrum.tabelle.is_empty())
        {
            return Err("Parametrisches Z-Spektrum · S=1, qZ 1–1,5, gleiche Bedeutung, 5 % Dämpfung und belegte Plateaukonstante. Sonst endgültige Tabelle wählen".into());
        }
        if !(1.0..=10.).contains(&self.qh)
            || !(1.0..=10.).contains(&self.qmax)
            || !pos(self.tc)
            || b.spektrum.tabelle.is_empty()
                && ((self.qh - b.spektrum.q).abs() > 1e-7 || (self.tc - b.spektrum.tc).abs() > 1e-7)
        {
            return Err(
                "qH, projektspezifische Obergrenze und TC mit dem horizontalen Spektrum abgleichen"
                    .into(),
            );
        }
        if !matches!(self.klasse.as_str(), "DCL" | "DCM" | "DCH" | "Andere")
            || self.kapazitaet.iter().any(|x| x.is_some_and(|y| !pos(y)))
            || self.beton() && self.q0.iter().any(|x| !(1.0..=10.).contains(x))
        {
            return Err(
                "Duktilitätsklasse, q₀ je Richtung und verfügbare Krümmungsduktilität prüfen"
                    .into(),
            );
        }
        Ok(())
    }
    fn beton(&self) -> bool {
        matches!(self.klasse.as_str(), "DCM" | "DCH")
    }
    fn sd(&self, t: f64) -> R<f64> {
        if !self.z.tabelle.is_empty() {
            return self.z.sd(t);
        }
        if !pos(t) || t > 4. {
            return Err("Z-Periode außerhalb 0–4 s · Projekttabelle verwenden".into());
        }
        let a = &self.z;
        let p = self.plateau / a.q;
        let f = if t < a.tb {
            2. / 3. + (p - 2. / 3.) * t / a.tb
        } else if t <= a.tc {
            p
        } else {
            (p * a.tc / t * (a.td / t).min(1.)).max(a.beta)
        };
        Ok(a.agr * a.gamma * f)
    }
}
fn rechnen(
    v: &Eingabe,
    b: &Basis,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
    stop: &AtomicBool,
) -> R<Value> {
    v.pruefen(b, s, m, run)?;
    let model = b.modell(s, m, l)?;
    if model
        .masse
        .iter()
        .enumerate()
        .any(|(i, &a)| a > 0. && m.fix.get(&i).is_some_and(|p| p[2]))
    {
        return Err(
            "Feste vertikale Geschossmasse · gemeinsamer beweglicher XYZ-Massenraum erforderlich"
                .into(),
        );
    }
    let mut voll = b.clone();
    for q in voll.massen.values_mut() {
        q.phi = Some(1.)
    }
    let gravity = voll.modell(s, m, l)?;
    let gewicht: f64 = model
        .schwerkraft
        .iter()
        .zip(&l.faelle)
        .map(|(x, f)| -x * f.last[2])
        .sum();
    if (gewicht - (gravity.gesamt + gravity.ruhend) * G).abs() > 1e-6 * (1. + gewicht) {
        return Err("Schwerebilanz des Gesamtlaufs inkonsistent".into());
    }
    let eigen = modal::loesen(b, m, &model, stop)?;
    let mut modes = vec![];
    let mut deck = [0.; 3];
    let mut faktoren = vec![];
    for f in &eigen.formen {
        let gamma = [
            f.gamma[0],
            f.gamma[1],
            f.last.iter().skip(2).step_by(3).sum(),
        ];
        let eff = gamma.map(|x| x * x);
        let sd = [f.sd, f.sd, v.sd(f.periode_s)?];
        for i in 0..3 {
            deck[i] += eff[i] / model.gesamt
        }
        faktoren.push(std::array::from_fn::<_, 3, _>(|i| gamma[i] * sd[i]));
        modes.push(json!({"periodS":f.periode_s,"frequencyHz":f.hz,"residual":f.rest,"gammaXYZ":gamma,"effectiveMassT":eff,"fraction":eff.map(|x|x/model.gesamt),"sdXYZ":sd,"modalBaseKN":std::array::from_fn::<_,3,_>(|i|eff[i]*sd[i])}));
    }
    let ziel = b.ziel.max(0.95);
    let mut out = json!({"coverage":deck,"target":ziel,"requestedTarget":b.ziel,"massSources":model.quellen,"movingMassT":model.gesamt,"fixedMassT":model.ruhend,"nodeMassT":model.masse,"gravityKN":gewicht,"floors":model.ebenen,"iterations":eigen.schritte,"orthogonality":eigen.orth,"modes":modes,"designApproved":false});
    if deck
        .iter()
        .any(|&a| !a.is_finite() || a + 1e-9 < ziel || a > 1. + 1e-6)
    {
        out["block"]=json!("Effektive Masse in X, Y oder Z unter dem Rechenziel (mindestens 95 %) oder inkonsistent · mehr Formen wählen oder Massenmodell prüfen");
        return Ok(out);
    }
    let (tor, beleg) = match momente(b, m, &model, &eigen) {
        Ok(x) => x,
        Err(x) => {
            out["block"] = json!(x);
            return Ok(out);
        }
    };
    let mut rhs: Vec<_> = eigen.formen.iter().map(|f| f.last.clone()).collect();
    rhs.extend(tor);
    let faelle = modal::statik(m, &rhs, stop)?;
    let (formen, torsion) = faelle.split_at(eigen.formen.len());
    for (i, (r, f)) in formen.iter().zip(&eigen.formen).enumerate() {
        let w2 = (std::f64::consts::TAU / f.periode_s).powi(2);
        let u: Vec<_> = r.u.iter().map(|p| p.map(|x| x * w2 / 1000.)).collect();
        let masse: f64 = u
            .iter()
            .zip(&model.masse)
            .map(|(p, a)| a * p.iter().map(|x| x * x).sum::<f64>())
            .sum();
        if !masse.is_finite() || (masse - 1.).abs() > 5e-6 {
            return Err(format!("Eigenform {} · Massenkontrolle verletzt", i + 1));
        }
        out["modes"][i]["translationXYZ"] = json!(u);
        out["modes"][i]["modalMass"] = json!(masse);
        out["modes"][i]["rotationXYZ"] = json!(r
            .drehung
            .iter()
            .map(|p| p.map(|x| x * w2))
            .collect::<Vec<_>>());
    }
    if faelle
        .iter()
        .any(|a| !a.fehler.is_finite() || a.fehler > 1e-5)
    {
        return Err("Modal- oder Torsionsgleichgewicht unzureichend".into());
    }
    let mut a = antwort::Antwort {
        v,
        b,
        model: &model,
        m,
        formen,
        torsion,
        l,
        rho: modal::cqc(&eigen.formen, b.daempfung),
        faktoren,
        faktor: 1.,
    };
    out["CQC"] = json!(a.rho);
    out["torsion"] = beleg;
    out["regularity"] = regel::grundriss(v, b, &model, m, stop)?;
    out["ductility"] = regel::duktil(v, b, &eigen);
    a.geschosse(&gravity, &eigen, &mut out, stop)?;
    if out["block"].is_null() {
        a.auswerten(&mut out, stop)?
    }
    Ok(out)
}
fn dokument(
    v: &Eingabe,
    b: &Basis,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
    stop: &AtomicBool,
) -> Value {
    let mut x = rechnen(v, b, s, run, m, l, stop).unwrap_or_else(|e| json!({"block":e}));
    x["schema"] = json!("kionov.ec8-spatial/1");
    x["run"] = json!(run);
    x["input"] = json!(v);
    x["basis"] = json!(b);
    x["revision"] = json!(s.revision);
    x["synthetic"] = json!(s.norm.as_ref().map(|n| n.probe));
    x["designApproved"] = json!(false);
    x["scope"]=json!("Skalare Hüllen um G + ψ₂ Q. Keine simultanen Schnittgrößensätze. Nachweise der Bauteile, Anschlüsse und Gründung gesondert.");
    x
}
pub fn ausgabe(
    v: &Eingabe,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
    basis: Option<&Basis>,
) -> Value {
    if let Some(b) = basis.filter(|b| schluessel(v, b, run) == v.stand) {
        dokument(v, b, s, run, m, l, &AtomicBool::new(false))
    } else {
        json!({"schema":"kionov.ec8-spatial/1","block":"EC8-Grundlagen, Raumeingabe oder Lauf geändert · erneut bestätigen","run":run,"input":v,"basis":basis,"designApproved":false})
    }
}
