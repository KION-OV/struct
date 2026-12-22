//! Horizontale Ersatzkräfte im selben globalen FE-Netz wie G und Q.
//! EN 1998-1 4.3.3.2 und 4.3.3.5. Eingeschränkter, linearer Anwendungsbereich.
//! Diese Lasten werden NIE aus CQC-Intervallgrenzen zusammengesetzt.
use super::*;
use crate::{
    norm::{Ansatz as Norm, Fall as Kombination},
    plan::Plan,
};
mod sicht;
pub(crate) use sicht::Sicht;
mod bericht;
pub(crate) use bericht::{auswerten, Bericht};
pub(crate) const FAELLE: [&str; 4] = ["EC8-FX", "EC8-FY", "EC8-MZX", "EC8-MZY"];

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Ansatz {
    eingabe: Eingabe,
    t1: [f64; 2],
    tc_tabelle: f64,
    periode: String,
    regelmaessig: Option<bool>,
    grundform: Option<bool>,
    scheiben: Option<bool>,
    richtungen: Option<bool>,
    nachweis: String,
    pruefung: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    eigen: Option<Modalbezug>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Modalbezug {
    lauf: String,
    modalstand: String,
    form: [usize; 2],
    t1: XY,
    anteil: XY,
    rest: XY,
    abdeckung: XY,
    modell: String,
}
impl Ansatz {
    pub(crate) fn revision(&mut self) {
        self.pruefung.clear();
        self.eingabe.stand.clear();
    }
    fn basismodell(s: &System) -> System {
        let mut system = s.clone();
        system.ersatzbeben = None;
        system.teilung = 0;
        system.zielweite = None;
        system.verdichtung.clear();
        system.kontrollnetz = None;
        system.netzfolge = None;
        system.schnitte = None;
        system.pruefer.clear();
        system
    }
    pub(super) fn aus_formen(s: &System, p: &Plan, v: &Eingabe, d: &Value) -> R<Self> {
        let lauf = s.stand(p);
        if s.ersatzbeben.is_some()
            || s.bestaetigt != lauf
            || d["run"] != lauf
            || v.stand != v.schluessel(&lauf)
            || v.erforderlich != Some(true)
            || v.vertikal != Some(false)
            || d["schema"] != "kionov.ec8-response/1"
            || !d["nodeDisplacementMm"].is_array()
            || d["input"] != json!(v)
        {
            return Err("Für die Periodenübernahme einen aktuellen horizontalen Spektrallauf ohne Ersatzkräfte verwenden.".into());
        }
        let mut t1 = [0.; 2];
        let mut anteil = [0.; 2];
        let mut rest = [0.; 2];
        let mut abdeckung = [0.; 2];
        for i in 0..2 {
            let j = v.bezugsform[i].checked_sub(1).ok_or("Bezugsform fehlt.")?;
            let form = &d["modes"][j];
            t1[i] = form["periode_s"]
                .as_f64()
                .filter(|x| pos(*x))
                .ok_or("Eigenperiode fehlt.")?;
            anteil[i] = form["anteil"][i]
                .as_f64()
                .filter(|x| *x >= 1e-6 && *x <= 1. + 1e-7)
                .ok_or("Bezugsform ohne Richtungsmasse.")?;
            rest[i] = form["rest"]
                .as_f64()
                .filter(|x| x.is_finite() && *x >= 0.)
                .ok_or("Eigenform ohne Restfehler.")?;
            abdeckung[i] = d["coverage"][i]
                .as_f64()
                .filter(|x| *x + 1e-9 >= v.ziel)
                .ok_or("Modale Masse nicht abgedeckt.")?;
        }
        let mut eingabe = v.clone();
        eingabe.stand.clear();
        let bezug = Modalbezug {
            lauf: lauf.clone(),
            modalstand: v.stand.clone(),
            form: v.bezugsform,
            t1,
            anteil,
            rest,
            abdeckung,
            modell: Self::basismodell(s).stand(p),
        };
        Ok(Self{eingabe,t1,periode:format!("Horizontale FEM-Eigenformen X/Y {:?} aus {lauf}. Als Grundformen gesondert beurteilen.",v.bezugsform),eigen:Some(bezug),..Default::default()})
    }
    fn ursprung(&self, s: &System, p: &Plan) -> R<()> {
        if let Some(q) = &self.eigen {
            if q.form != self.eingabe.bezugsform
                || q.t1 != self.t1
                || q.modell != Self::basismodell(s).stand(p)
                || self.eingabe.schluessel(&q.lauf) != q.modalstand
            {
                return Err("Grundperioden stammen aus einem anderen Modell- oder Eingabestand. Bestätigten Spektrallauf aktualisieren oder die Perioden manuell belegen.".into());
            }
        }
        Ok(())
    }
    fn zustand(&self, s: &System, p: &Plan) -> String {
        let mut a = self.clone();
        a.pruefung.clear();
        // Derselbe bestätigte Ansatz auch im Kontrollnetz. Die Verteilung
        // und die Massen werden mit jedem Netz aus den Lasten neu ermittelt.
        hash(&("EC8-Ersatz/1", Self::basismodell(s).stand(p), a))
    }
    pub(crate) fn aktuell(&self, s: &System, p: &Plan) -> R<()> {
        self.ursprung(s, p)?;
        if s.norm.is_none() {
            return Err(
                "Erdbebenlasten benötigen die Klassifikation G und Q in den Kombinationen.".into(),
            );
        }
        if self.pruefung != self.zustand(s, p) {
            return Err("Erdbeben · Modell, Revision, Lasten oder Ersatzkraftansatz geändert. Im Lastmanager erneut prüfen.".into());
        }
        Ok(())
    }
    fn tc(&self) -> f64 {
        if self.eingabe.spektrum.tabelle.is_empty() {
            self.eingabe.spektrum.tc
        } else {
            self.tc_tabelle
        }
    }
    fn lambda(&self, d: usize) -> f64 {
        if self.eingabe.ebenen.len() > 2 && self.t1[d] <= 2. * self.tc() {
            0.85
        } else {
            1.
        }
    }
    fn faktoren(&self, s: &System, n: &Norm) -> R<BTreeMap<String, f64>> {
        let v = &self.eingabe;
        if !v.grundlagen(s, false)? {
            return Err("Erdbebenlast gewählt, Notwendigkeit verneint. Lastansatz klären.".into());
        }
        v.massenwahl(s, n)?;
        if [
            self.regelmaessig,
            self.grundform,
            self.scheiben,
            self.richtungen,
        ]
        .iter()
        .any(|a| *a != Some(true))
            || self.nachweis.trim().len() < 8
        {
            return Err("Ersatzkraftverfahren nur mit belegter Regelmäßigkeit im Aufriss, maßgebender Grundform, wirksamen Deckenscheiben und anwendbarer Richtungsregel. Andernfalls räumliches Spektrum prüfen.".into());
        }
        let tc = self.tc();
        if self.periode.trim().len() < 8
            || !pos(tc)
            || self.t1.iter().any(|&t| !pos(t) || t > (4. * tc).min(2.))
        {
            return Err(
                "Beide Grundperioden mit Beleg und TC festlegen. Es gilt T₁ ≤ min(4 TC, 2 s)."
                    .into(),
            );
        }
        for t in self.t1 {
            v.spektrum.sd(t)?;
        }
        if v.massen.keys().ne(n.aktionen.keys())
            || v.land != n.country
            || v.region != n.region
            || n.generation != 1
        {
            return Err("Land, Generation, Massenquellen und Lastfälle abgleichen.".into());
        }
        if s.kombinationen.iter().any(|k| {
            FAELLE.contains(&k.name.as_str())
                || k.faktoren.keys().any(|f| FAELLE.contains(&f.as_str()))
        }) || n.aktionen.keys().any(|f| FAELLE.contains(&f.as_str()))
        {
            return Err(
                "Reservierte EC8-Kennung in einer anderen Last oder freien Kombination.".into(),
            );
        }
        let mut werte = BTreeMap::new();
        for (id, a) in &n.aktionen {
            let q = &v.massen[id];
            if q.grund.trim().is_empty()
                || q.aktiv.is_none()
                || a.art == Art::G && q.aktiv != Some(true)
            {
                return Err(format!(
                    "{id} · Mitwirkung und Grund angeben, ständige Gewichte vollständig aufnehmen."
                ));
            }
            if q.aktiv != Some(true) {
                continue;
            }
            let x = match a.art {
                Art::G => 1.,
                Art::Q => a.psi.ok_or("ψ₂ fehlt.")?[2],
                _ => return Err(format!("{id} · keine Gewichtslast.")),
            };
            if x != 0. {
                werte.insert(id.clone(), x);
            }
        }
        if werte.is_empty() {
            return Err("Erdbeben · Gewichtsanteile fehlen.".into());
        }
        Ok(werte)
    }
    pub(crate) fn faelle(&self, s: &System, n: &Norm) -> R<Vec<Kombination>> {
        let gewicht = self.faktoren(s, n)?;
        let mut liste = Vec::with_capacity(32);
        for (name, k) in [("X", [1., 0.3]), ("Y", [0.3, 1.])] {
            for i in 0..16 {
                let [x, y, a, b] = [1, 2, 4, 8].map(|bit| if i & bit != 0 { -1. } else { 1. });
                // a,b sind die Vorzeichen der Exzentrizität in Y bzw. X.
                // Mz = x·Fy − y·Fx. Alle Geschosse mit derselben Vorzeichenwahl.
                let mut factors = gewicht.clone();
                for (id, w) in
                    FAELLE
                        .into_iter()
                        .zip([k[0] * x, k[1] * y, -k[0] * x * a, k[1] * y * b])
                {
                    factors.insert(id.into(), w);
                }
                liste.push(Kombination {
                    case: format!("ULS_SEIS-{name}-{:02}", i + 1),
                    kind: "ULS_SEIS",
                    leading: None,
                    factors,
                    formel: "EN 1998-1 · G + Σ ψ₂ Q ± E₁ ± 0,30 E₂ mit ± e",
                });
            }
        }
        Ok(liste)
    }
    fn bild(&self, s: &System, m: &Netz, l: Option<&Lauf>) -> R<Bild> {
        let v = &self.eingabe;
        let model = v.gewicht(s, m, l)?;
        let nenner = model
            .ebenen
            .iter()
            .map(|e| e.masse_t * (e.z - v.basis))
            .sum::<f64>();
        if !pos(nenner) {
            return Err("Kein Massenmoment über der Basis.".into());
        }
        let sd = [v.spektrum.sd(self.t1[0])?, v.spektrum.sd(self.t1[1])?];
        let lambda = [self.lambda(0), self.lambda(1)];
        let fb = std::array::from_fn::<_, 2, _>(|j| model.gesamt * sd[j] * lambda[j]);
        let mut ebenen = vec![];
        let mut lasten: Vec<[XY; 4]> = vec![[[0.; 2]; 4]; m.punkte.len()];
        for (i, e) in model.ebenen.iter().enumerate() {
            let info = &v.ebenen[i];
            let h = e.z - v.basis;
            let kraft = fb.map(|f| f * e.masse_t * h / nenner);
            let arm = [info.ly * v.exz, info.lx * v.exz];
            let torsion = std::array::from_fn::<_, 2, _>(|d| arm[d] * kraft[d]);
            let sum = e.deckenknoten.iter().map(|&j| model.masse[j]).sum::<f64>();
            let mitte = std::array::from_fn::<_, 2, _>(|d| {
                e.deckenknoten
                    .iter()
                    .map(|&j| model.masse[j] * m.punkte[j][d])
                    .sum::<f64>()
                    / sum
            });
            let abstand = |j: usize| [m.punkte[j][0] - mitte[0], m.punkte[j][1] - mitte[1]];
            let polar = e
                .deckenknoten
                .iter()
                .map(|&j| {
                    let [x, y] = abstand(j);
                    model.masse[j] * (x * x + y * y)
                })
                .sum::<f64>();
            if !(polar > 1e-10 * sum) {
                return Err(format!(
                    "{} · Für die Torsion werden getrennte Massenpunkte auf der Decke benötigt.",
                    info.name
                ));
            }
            let [cx, cy, _] = e.schwerpunkt_m;
            let mx = [-(cy - mitte[1]) * kraft[0], (cx - mitte[0]) * kraft[1]];
            let mut pruefung = [[0.; 3]; 4];
            for &j in &e.deckenknoten {
                let [x, y] = abstand(j);
                for (a, mz) in [mx[0], mx[1], torsion[0], torsion[1]]
                    .into_iter()
                    .enumerate()
                {
                    let g = mz * model.masse[j] / polar;
                    let mut f = [-y * g, x * g];
                    if a < 2 {
                        f[a] += kraft[a] * model.masse[j] / sum;
                    }
                    lasten[j][a] = f;
                    pruefung[a][0] += f[0];
                    pruefung[a][1] += f[1];
                    pruefung[a][2] += (m.punkte[j][0] - cx) * f[1] - (m.punkte[j][1] - cy) * f[0];
                }
            }
            let soll = [
                [kraft[0], 0., 0.],
                [0., kraft[1], 0.],
                [0., 0., torsion[0]],
                [0., 0., torsion[1]],
            ];
            for (p, w) in pruefung.iter().flatten().zip(soll.iter().flatten()) {
                if !p.is_finite() || (p - w).abs() > 1e-7 * (1. + w.abs()) {
                    return Err(format!(
                        "{} · Kräfte- und Momentenbilanz der Erdbebenlast verletzt.",
                        info.name
                    ));
                }
            }
            ebenen.push(EbeneLast {
                name: info.name.clone(),
                z_m: e.z,
                masse_t: e.masse_t,
                bandmitte_m: e.schwerpunkt_m,
                deckenzentrum_m: mitte,
                fi_kn: kraft,
                arm_m: arm,
                mz_knm: torsion,
                korrektur_knm: mx,
                pruefung,
            });
        }
        Ok(Bild {
            model,
            sd,
            lambda,
            fb,
            ebenen,
            lasten,
        })
    }
    pub(crate) fn aufbringen(&self, s: &System, m: &mut Netz) -> R<()> {
        let bild = self.bild(s, m, None)?;
        let mut faktoren = vec![];
        for (i, name) in m.faelle.iter().enumerate() {
            if let Some(j) = FAELLE.iter().position(|v| *v == name) {
                let mut f = [0.; 4];
                f[j] = 1.;
                faktoren.push((i, f));
            } else if let Some(k) = m
                .design
                .iter()
                .find(|f| f.case == *name && f.kind == "ULS_SEIS")
            {
                faktoren.push((i, FAELLE.map(|id| k.factors[id])));
            }
        }
        if faktoren.len() != 36 {
            return Err("Erdbeben · vier Grundlasten und 32 Richtungsfälle erforderlich.".into());
        }
        for (j, werte) in bild.lasten.iter().enumerate() {
            if werte.iter().flatten().all(|&x| x == 0.) {
                continue;
            }
            for &(i, koeff) in &faktoren {
                for d in 0..2 {
                    let f = werte.iter().zip(koeff).map(|(v, k)| v[d] * k).sum::<f64>();
                    if f != 0. {
                        m.lasten.push((j, d, f, i));
                    }
                }
            }
        }
        Ok(())
    }
}
type XY = [f64; 2];

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct EbeneLast {
    name: String,
    z_m: f64,
    masse_t: f64,
    bandmitte_m: Punkt,
    deckenzentrum_m: XY,
    fi_kn: XY,
    arm_m: XY,
    mz_knm: XY,
    korrektur_knm: XY,
    pruefung: [[f64; 3]; 4],
}
struct Bild {
    model: Modell,
    sd: XY,
    lambda: XY,
    fb: XY,
    ebenen: Vec<EbeneLast>,
    lasten: Vec<[XY; 4]>,
}

#[cfg(test)]
pub(super) fn probe(p: &Plan, mut stand: crate::entwurf::Stand, land: &str) {
    use crate::entwurf;
    let s = &mut stand.system;
    stand.bebenraum = None;
    let mut eingabe = stand.erdbeben.take().unwrap();
    eingabe.vertikal = Some(false);
    eingabe.stand.clear();
    eingabe.qd = 1.2;
    let quelle = "Synthetische Prüfung, keine reale Geltung, horizontal angesetzter Rahmen.";
    s.name = format!("Ersatzkräfte im Rahmen · {land} · Softwareprobe");
    s.bestaetigt = s.stand(p);
    eingabe.stand = eingabe.schluessel(&s.bestaetigt);
    let m = s.netz(p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let stop = AtomicBool::new(false);
    let modale = super::ausgabe(&eingabe, s, &s.bestaetigt, &m, &l);
    let start = Ansatz::aus_formen(s, p, &eingabe, &modale)
        .unwrap_or_else(|x| panic!("{x} · {}", modale["block"]));
    let mut ungebunden = start.clone();
    ungebunden.eingabe.massen.get_mut("Q").unwrap().phi = Some(0.65);
    assert!(ungebunden.ursprung(s, p).is_err());
    let mut v = Ansatz {
        tc_tabelle: 0.5,
        regelmaessig: Some(true),
        grundform: Some(true),
        scheiben: Some(true),
        richtungen: Some(true),
        nachweis: quelle.into(),
        ..start
    };
    v.pruefung = v.zustand(s, p);
    s.ersatzbeben = Some(Box::new(v.clone()));
    s.bestaetigt = s.stand(p);
    eingabe.stand = eingabe.schluessel(&s.bestaetigt);
    stand.erdbeben = Some(eingabe);
    let m = s.netz(p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    assert_eq!(m.design.iter().filter(|q| q.kind == "ULS_SEIS").count(), 32);
    let i = |id: &str| m.faelle.iter().position(|k| k == id).unwrap();
    let nah = |z: f64, x: f64| assert!((z - x).abs() < 1e-6, "{z} statt {x}");
    for (key, w) in [
        ("EC8-FX", [160., 0., 0., 0., 800., -240.]),
        ("EC8-FY", [0., 160., 0., -800., 0., 320.]),
        ("EC8-MZX", [0., 0., 0., 0., 0., 24.]),
        ("EC8-MZY", [0., 0., 0., 0., 0., 32.]),
    ] {
        for j in 0..6 {
            nah(l.faelle[i(key)].reaktion[j], -w[j]);
        }
    }
    let g = 88. * G;
    let fall = &l.faelle[i("ULS_SEIS-X-01")];
    let last = [
        160.,
        48.,
        -g,
        -240. - 1.5 * g,
        800. + 2. * g,
        -240. + 96. - 24. + 9.6,
    ];
    for j in 0..6 {
        nah(fall.last[j], last[j]);
        nah(fall.reaktion[j], -last[j]);
    }
    let q = auswerten(s, &s.bestaetigt, &m, &l, &stop).unwrap().unwrap();
    let daten = json!(q);
    assert_eq!(daten["cases"].as_array().unwrap().len(), 32);
    nah(
        daten["cases"][0]["floors"][0]["pTotKn"].as_f64().unwrap(),
        g,
    );
    let a = &daten["cases"][0]["dsMm"];
    for (k, u) in fall.u.iter().enumerate() {
        for d in 0..3 {
            nah(
                a[k][d].as_f64().unwrap(),
                1.2 * (u[d] - l.faelle[i("G")].u[k][d] - 0.5 * l.faelle[i("Q")].u[k][d]),
            );
        }
    }
    let mut alt = s.clone();
    alt.teile[0].b += 0.1;
    assert!(alt.netz(p).is_err());
    let mut unz = v.clone();
    unz.t1[1] = 2.1;
    assert!(unz.faelle(s, s.norm.as_ref().unwrap()).is_err());
    let r = std::env::var_os("STRUCT_ERSATZKRAFT").map(std::path::PathBuf::from);
    let path = if let Some(dir) = r {
        dir.join(format!("Erdbeben-{land}.json"))
    } else {
        std::env::temp_dir().join(format!(
            "Erdbeben-{land}-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    };
    assert!(!path.exists());
    entwurf::speichern(&path, p, &stand).unwrap();
    let projekt = entwurf::lokal(&path).unwrap();
    let neu = entwurf::lesen(&path, &projekt).unwrap();
    assert_eq!(neu, stand);
    let d = crate::arbeit::erneut(&projekt, &neu).unwrap();
    assert_eq!(d["seismicLateral"]["run"], d["run"]);
    assert_eq!(d["seismicLateral"]["designApproved"], false);
    assert_eq!(d["seismicLateral"]["cases"], daten["cases"]);
}
