//! Auswertung in genau dem Revisionsstand, der die Steifigkeit erzeugt hat.
use super::*;
use netz::Feld;

impl Platte {
    pub(super) fn berechnen(
        &self,
        id: &str,
        v: &Eingabe,
        s: &System,
        run: &str,
        fem: Fem,
    ) -> R<Value> {
        let a = self.basis(id, v, s, run)?;
        if self.key(id, v, run) != self.stand {
            return Err("Platte, Lastklassen oder Modell geändert. Fachangaben erneut prüfen und bestätigen.".into());
        }
        let (m, l) = fem.ok_or("Bestätigte Schalen-FEM im Gesamtmodell öffnen.")?;
        let n = s.norm.as_ref().ok_or("Kombinationsgrundlage fehlt.")?;
        if m.iteration.is_some()
            || m.regelstand != hash(&(n, &m.design, &s.kombinationen))
            || m.faelle.len() != l.faelle.len()
            || m.faelle.iter().collect::<BTreeSet<_>>().len() != m.faelle.len()
            || m.orthotrop.len() != s.schichtplatten.len()
        {
            return Err("Linearer Systemlauf, Fallkennungen, Schichtaufbauten und Bemessungsgrundlage widersprechen sich.".into());
        }
        let t = teil(s, id)?;
        let (q, _, _) = self.aufbau.abgleich(t)?;
        let b = Feld::neu(t, &self.aufbau, &q, m)?;
        if m.design.len().saturating_mul(b.dreiecke.len()) > 350000 {
            return Err("Mehr als 350 000 Kombinationen aus Dreieck und Bemessungsfall. Einzelfelder und Lastgruppen prüfen.".into());
        }
        let mut offen = BTreeSet::<String>::new();
        if v.probe {
            offen.insert("Synthetische Eingaben zur Softwareprüfung ohne Projektgeltung.".into());
        }
        if v.land == "AT" {
            offen.insert("AT · Nationale Werte stammen aus der Projekteingabe. ÖNORM B 1995-1-1:2023-08-15 samt Abschnitten zum Brettsperrholz und Anwendbarkeit der ETA fachlich abgleichen.".into());
        }
        if !s.kombinationen.is_empty() {
            offen.insert("Freie Kombinationen sind nicht als EC5-Fälle klassifiziert.".into());
        }
        if b.rand_m.len() > 1 || b.rand_m[0].len() != 4 {
            offen.insert("Tatsächliche Aussparungen und Konturen sind im Netz erfasst. Öffnungsränder, Rücksprünge, Kerbspannungen und Querzug gesondert untersuchen.".into());
        }
        if s.lasten.iter().any(|k| k.id == id && k.punkt.is_some()) {
            offen.insert("Einzellasten am Bauteil. Wirksame Kontaktfläche, lokale Pressung und Schub um den Lasteinleitungsbereich nach ETA 3.12 bis 3.13 ergänzen.".into());
        }
        if m.staebe
            .iter()
            .any(|(i, j, ..)| b.knoten_m.contains_key(i) || b.knoten_m.contains_key(j))
            || m.schalen
                .iter()
                .any(|(k, _, name)| name != id && k.iter().any(|i| b.knoten_m.contains_key(i)))
            || b.knoten_m
                .keys()
                .any(|i| m.federn.get(i).is_some_and(|k| k.iter().any(|x| *x != 0.)))
            || !m.arme.is_empty()
        {
            offen.insert("Mitwirkendes Tragwerk oder nachgiebige Lager. Unterschiedliches Kriechen, Anschlussnachgiebigkeit und Schnittgrößenumlagerung im Endzustand gesondert berechnen.".into());
        }
        if t.wichte.is_none()
            || !s
                .lasten
                .iter()
                .any(|l| l.id == id && (l.eigengewicht || l.manuelles_gewicht))
        {
            offen.insert(
                "Eigengewicht und ständige Bauteillasten anhand der Massenquelle kontrollieren."
                    .into(),
            );
        }
        let sehnen = gebrauch::sehnen(&b, &q, self, &mut offen)?;
        let modell = tragwerk::Modell {
            p: self,
            q: &q,
            feld: &b,
            m,
            national: &a,
        };
        let mut faelle = vec![];
        let mut gzt = None;
        let mut gzg = None;
        let mut leitend = String::new();
        let mut max = -1.;
        let mut huelle = vec![0_f64; b.dreiecke.len()];
        let mut vorhanden = [false; 2];
        for u in &m.design {
            if !matches!(u.kind, "ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP") {
                if u.kind != "ULS_EQU" {
                    offen.insert(format!(
                        "{} · Außerhalb des gewöhnlichen Kaltbemessungsfalls.",
                        u.kind
                    ));
                }
                continue;
            }
            let f = b.fall(m, l, u)?;
            let mut zeile = json!({"combination":u,"formel":u.formel});
            match u.kind {
                "ULS_STR" => {
                    vorhanden[0] = true;
                    let r = modell.gzt(f, v.kled(u)?)?;
                    if r.druck {
                        offen.insert("Druckhauptkraft in der Scheibe. Stabilität einschließlich Schubverformungen, Imperfektionen und maßgebender Steifigkeitsfraktilen nach ETA 3.4 ergänzen.".into());
                    }
                    if r.eta > max {
                        max = r.eta;
                        leitend = format!("{} · {}", u.case, r.massgebend);
                    }
                    if gzt.is_none_or(|x| r.eta > x) {
                        gzt = Some(r.eta);
                    }
                    for (g, &v) in huelle.iter_mut().zip(&r.element_eta) {
                        *g = g.max(v);
                    }
                    zeile["uls"] = json!(r);
                }
                "SLS_CHAR" => {
                    vorhanden[1] = true;
                    let qp = gebrauch::zugehoerig(u, n, &m.design)?
                        .map(|w| b.fall(m, l, w).map(|p| (w, p)))
                        .transpose()?;
                    let r = modell.gzg(&sehnen, f, qp)?;
                    if let Some(eta) = r.eta {
                        if eta > max {
                            max = eta;
                            leitend = format!("{} · {}", u.case, r.massgebend);
                        }
                        if gzg.is_none_or(|x| eta > x) {
                            gzg = Some(eta);
                        }
                    }
                    zeile["sls"] = json!(r);
                }
                _ => {
                    let mut spitze = [0_f64; 3];
                    for &i in b.knoten_m.keys() {
                        for (r, ax) in spitze.iter_mut().zip(b.achsen_holz) {
                            let w = dot(f.u[i], ax);
                            if w.abs() > r.abs() {
                                *r = w;
                            }
                        }
                    }
                    zeile["peakDisplacementMm"] = json!(spitze);
                }
            }
            faelle.push(zeile);
        }
        if !vorhanden[0] || !vorhanden[1] || max < 0. {
            return Err("Mindestens eine reguläre STR- und eine charakteristische Gebrauchskombination erforderlich.".into());
        }
        if gzg.is_none() {
            offen.insert("Die Lagersehnen sind im Netz nicht bestimmbar. Die absoluten Knotenverschiebungen ersetzen keine Durchbiegungsprüfung.".into());
        }
        if gzt.is_some_and(|x| x < EPS) && gzg.is_none_or(|x| x < EPS) {
            offen.insert(
                "Keine maßgebende Beanspruchung. Lastpfad und Auflagerung kontrollieren.".into(),
            );
        }
        let deckung = [0, 1].map(|j| {
            faelle.iter().any(|z| {
                z["sls"]["felder"]
                    .as_array()
                    .is_some_and(|w| w.iter().any(|r| r["achse"] == j))
            })
        });
        let rechnerisch = max <= 1. && deckung == [true, true];
        Ok(json!({
            "designApproved":false,"criteriaMet":rechnerisch&&offen.is_empty(),"numericalCriteriaMet":rechnerisch,
            "eta":max,"etaULS":gzt,"etaSLS":gzg,"governing":leitend,"directionsSLS":deckung,
            "open":offen,"stand":self.stand,"country":v.land,"national":a,"product":ETA,
            "sourceMaterial":t.material,"surfaceThicknessM":t.b,"weightKNM3":t.wichte,
            "productDeclaration":if self.aufbau.werk_w{"DOP_KLH_W_2026_v01_de"}else{"DOP_KLH_K_2026_v01_de"},
            "sectionData":q,"mesh":b,"elementEnvelope":huelle,"cases":faelle,
            "method":{
                "stiffness":"ETA Anhang 4, 2.1.1 bis 2.1.6. E0 = 12 000 MPa, E90 = 0 im Nettoverfahren. D66 als Anteil von 690 h³/12 auf technische Drillkrümmung. Querschub mit bereits korrigiertem GA.",
                "resistance":"ETA 3.1, 3.2, 3.4, 3.8, 3.10, 3.11 und 3.14. Gleiche Längsspannungsrichtung mit linearer Interaktion, keine günstige Druckreduktion. Mxy gemäß 3.8 ohne gesonderten Nachweis.",
                "shear":"Snet und Inet getrennt je Achse. kcr = 1, angegebene kv, keine erhöhte Systemfestigkeit. Schubfluss je Kreuzfuge sowie zusätzliche Richtungsprobe nach Tabelle 5.",
                "service":"FEM-Knoten an der verformten Rand- oder Lagersehne. Anfang charakteristisch, Ende zzgl. kdef × korrespondierende quasi-ständige Verformung. Keine Überhöhung. Grenzen aus Projekt.",
                "limits":"Netzkonvergenz, Elementstöße, Auflagerpressung, örtlicher Querzug, Stabilität, Schwingungen und Sonderfälle sind separat zu prüfen."
            }
        }))
    }
}
