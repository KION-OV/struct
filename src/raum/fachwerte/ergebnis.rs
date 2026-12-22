//! Leseschicht für die tatsächlich vorhandenen Berichtsformen. Nur benannte
//! Verhältnisse sind dimensionslose Werte. Ein fehlender Wert bleibt leer.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Status {
    #[default]
    Wert,
    Offen,
    Gesperrt,
    Grenze,
}
impl Status {
    pub fn farbe(self) -> Rgb {
        match self {
            Self::Wert => [50, 146, 176],
            Self::Offen => [225, 154, 44],
            Self::Gesperrt => [141, 91, 157],
            Self::Grenze => [198, 57, 66],
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Self::Wert => "Rechenwert",
            Self::Offen => "Offen",
            Self::Gesperrt => "Gesperrt",
            Self::Grenze => "Überschreitung",
        }
    }
}
#[derive(Clone, Default)]
pub(crate) struct Zeile {
    pub index: usize,
    pub(crate) abschnitt: String,
    pub(crate) uebersicht: bool,
    pub info: String,
    pub fall: Option<(usize, String)>,
    pub titel: String,
    pub eta: Option<f64>,
    pub(crate) gesperrt: bool,
    pub(crate) grenze: bool,
    pub(crate) offen: bool,
}
fn array(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn gesetzt(v: &Value) -> bool {
    match v {
        Value::Array(a) => !a.is_empty(),
        Value::String(s) => !s.trim().is_empty(),
        Value::Bool(b) => *b,
        Value::Object(a) => !a.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.),
        _ => false,
    }
}
impl Zeile {
    pub fn status(&self) -> Status {
        if self.grenze || self.eta.is_some_and(|e| e > 1.) {
            Status::Grenze
        } else if self.gesperrt {
            Status::Gesperrt
        } else if self.offen || self.eta.is_none() && !self.uebersicht {
            Status::Offen
        } else {
            Status::Wert
        }
    }
    pub fn kurz(&self) -> String {
        let mut s = self.kopf();
        if !self.titel.is_empty() {
            s.push_str(" · ");
            s.push_str(&self.titel);
        }
        s
    }
    pub fn kopf(&self) -> String {
        let mut s = self.status().text().to_string();
        if !self.abschnitt.is_empty() {
            s = format!("{} · {s}", self.abschnitt);
        }
        if self.gesperrt && self.status() != Status::Gesperrt {
            s.push_str(" · teils gesperrt")
        }
        if let Some(x) = self.eta {
            s.push_str(&format!(" · η {x:.4}"))
        }
        s
    }
    pub fn lang(&self) -> String {
        format!("{}\n{}", self.kurz(), self.info)
    }
    fn zeile(&mut self, txt: impl AsRef<str>) {
        let s = txt.as_ref().trim();
        if s.is_empty() || self.info.len() > 4096 {
            return;
        }
        if !self.info.is_empty() {
            self.info.push('\n')
        }
        self.info.push_str(s);
    }
    fn melden(&mut self, x: &Value, n: &str) {
        if !gesetzt(x) {
            return;
        }
        self.offen = true;
        if x.is_array() {
            self.zeile(format!("{n} · {}", array(x).len()));
            for v in array(x).iter().take(4) {
                if let Some(s) = v.as_str() {
                    self.zeile(s)
                }
            }
        } else if x.is_string() {
            self.zeile(format!("{n} · {}", text(x)))
        } else {
            self.zeile(n)
        }
    }
    fn spitze(&mut self, n: f64, fall: &str, m: Option<&Netz>, label: &str) {
        if !n.is_finite() || n < 0. {
            self.offen = true;
            return;
        }
        if self.eta.is_some_and(|x| n <= x) {
            return;
        }
        self.eta = Some(n);
        self.titel = match (label, fall) {
            ("", _) => fall.into(),
            (_, "") => label.into(),
            _ => format!("{label} · {fall}"),
        };
        // Bezüge auf manuelle Fälle dürfen nie allein aufgrund des Namens
        // zu einem FEM-Fall werden. Nur verifizierte Schnittstellen geben m an.
        self.fall = m.and_then(|m| {
            let mut ids = m
                .faelle
                .iter()
                .enumerate()
                .filter(|(_, name)| name.as_str() == fall);
            let (i, name) = ids.next()?;
            ids.next().is_none().then(|| (i, name.clone()))
        });
    }
    fn direkt(&mut self, v: &Value, fall: &str, m: Option<&Netz>, label: &str) {
        if let Some(x) = v.as_f64() {
            self.spitze(x, fall, m, label)
        }
    }
    fn auswerten(nr: usize, v: &Value, m: &Netz, i: usize) -> Self {
        let r = &v["result"];
        let mut z = Self {
            index: i,
            ..Self::default()
        };
        for k in ["section", "jointId", "detailId", "floorId"] {
            if let Some(s) = v[k].as_str().filter(|s| !s.trim().is_empty()) {
                if z.abschnitt.is_empty() {
                    z.abschnitt = s.into();
                } else {
                    z.zeile(s);
                }
            }
        }
        if matches!(nr, 10 | 13 | 21) {
            z.zeile(text(&v["id"]))
        }
        for k in ["blocked", "block"] {
            if gesetzt(&v[k]) {
                z.gesperrt = true;
                z.melden(&v[k], "Gesperrt");
                return z;
            }
        }
        if v["reviewCurrent"] == false && !matches!(nr, 24 | 28) {
            z.gesperrt = true;
            z.zeile("Eingaben oder Stand erneut bestätigen.");
            return z;
        }
        for (x, name) in [
            (&v["open"], "Offen"),
            (&r["offen"], "Offen"),
            (&v["issues"], "Hinweise"),
            (&v["missing"], "Es fehlen Angaben"),
            (&v["additionalCheck"], "Zusatzprüfung"),
            (&v["casesToReview"], "Fälle prüfen"),
            (&v["familiesWithoutUnblockedCase"], "Fallgruppen fehlen"),
            (&v["failedCaseElement"], "Betroffene Fall-Element-Paare"),
            (&v["partial"], "Teilwerte"),
        ] {
            z.melden(x, name)
        }
        for v in [&v["blockedCases"], &r["gesperrt"]] {
            if gesetzt(v) {
                z.gesperrt = true;
                z.melden(v, "Einzelprüfungen gesperrt")
            }
        }
        z.grenze = v["exceeded"] == true || gesetzt(&r["ueberschritten"]);
        z.offen |= v["criteriaMet"] == false;
        z.zeile(text(&r["bewertung"]));
        match nr {
            5 | 6 | 7 => {
                let manuell = v["input"]["manuell"] == true;
                if manuell {
                    z.offen = true;
                    z.zeile("Manueller Schnitt. Abdeckung der FEM-Kombinationen offen.");
                }
                let listen: &[(&str, &str, &str)] = match nr {
                    5 => &[("faelle", "obere_grenze", "Interaktion · Obergrenze")],
                    6 => &[
                        ("tragfaehigkeit", "ausnutzung", "Tragfähigkeit"),
                        ("gebrauch", "ausnutzung", "Gebrauch"),
                    ],
                    _ => &[("gzt", "maximal", "GZT"), ("gzg", "maximal", "GZG")],
                };
                for &(liste, k, titel) in listen {
                    for q in array(&r[liste]) {
                        z.direkt(&q[k], text(&q["fall"]), (!manuell).then_some(m), titel);
                        z.melden(&q["offen"], "Teilprüfung offen");
                    }
                }
            }
            9 | 28 => {
                if let Some(v) = v["maxima"].as_object() {
                    for (n, f) in v {
                        z.direkt(&f[1], text(&f[0]), None, n)
                    }
                }
                z.zeile(text(&v["status"]));
                for q in array(&v["cases"]) {
                    z.melden(&q["block"], "Fall gesperrt");
                }
            }
            10 => {
                z.zeile(format!(
                    "Feuerwiderstand · Vorgabe {} min · {}",
                    v["requiredMinutes"],
                    text(&v["tableClass"])
                ));
                z.zeile("Tabellenprüfung im Fachbereich. Kein vergleichbarer Gesamtquotient.");
            }
            11 => {
                for q in array(&r["faelle"]) {
                    z.direkt(&q["maximal"], "", None, "Verbindung");
                    z.melden(&q["sperren"], "Sperren");
                }
            }
            12 => {
                for e in array(&r["ereignisse"]) {
                    z.melden(&e["offen"], "Ereignis offen");
                    for f in array(&e["faelle"]) {
                        z.grenze |= gesetzt(&f["erste_grenze"]);
                        z.melden(&f["offen"], "Fall offen");
                        z.direkt(
                            &f["massgebend"]["ausnutzung"],
                            text(&f["schnitt"]["fall"]),
                            Some(m),
                            "Brand",
                        );
                    }
                }
            }
            13 | 14 => {
                let g = &v[if nr == 13 {
                    "governing"
                } else {
                    "governingServiceOrULS"
                }];
                let femfall = |fall: &str| {
                    (nr == 13
                        && v["memberId"].is_string()
                        && array(&v["cases"]).iter().any(|q| {
                            let s = &q["source"];
                            s["combination"]["case"] == fall
                                && s["index"]
                                    .as_u64()
                                    .and_then(|i| m.faelle.get(i as usize))
                                    .is_some_and(|x| x == fall)
                        }))
                    .then_some(m)
                };
                let fall = text(&g["case"]);
                z.direkt(&g["ratio"], fall, femfall(fall), text(&g["location"]));
                if nr == 13 {
                    for q in array(&v["cases"]) {
                        let fall = text(&q["case"]);
                        for (v, n) in array(&q["source"]["movement"]["ratios"]).iter().zip([
                            "Horizontal",
                            "Quer zur Wand",
                            "Verkürzung",
                        ]) {
                            z.direkt(v, fall, femfall(fall), n);
                        }
                    }
                }
            }
            15 => {
                for q in array(&r["zeitreihe"]) {
                    z.direkt(&q["spitze"]["eta"], "", None, "Brandverlauf");
                }
            }
            16 | 22 | 29 => {
                z.direkt(&r["ausnutzung"], "", None, "");
            }
            17 => {
                let idx = v["governingIndex"].as_u64().unwrap_or(u64::MAX) as usize;
                let fall = array(&v["cases"])
                    .get(idx)
                    .map_or("", |q| text(&q["combination"]["case"]));
                z.direkt(&v["eta"], fall, Some(m), "");
            }
            19 => {
                for q in array(&v["cases"]) {
                    let fall = text(&q["combination"]["case"]);
                    let j = q["caseIndex"].as_u64().unwrap_or(u64::MAX) as usize;
                    if m.faelle.get(j).map(String::as_str) != Some(fall) {
                        z.gesperrt = true;
                        z.zeile("Fallbezug fehlt");
                        continue;
                    }
                    for feld in array(&q["rows"]) {
                        let Some(i) = feld["element"].as_u64().map(|i| i as usize) else {
                            z.gesperrt = true;
                            continue;
                        };
                        if m.schalen.get(i).is_none_or(|t| t.2 != text(&v["memberId"])) {
                            z.gesperrt = true;
                            continue;
                        }
                        let spitze = feld.get("fieldPeak").unwrap_or(feld);
                        let r = &spitze["check"];
                        if spitze["allSampleChecksAndShearBoundMet"] == false {
                            z.offen = true;
                        }
                        if feld["fieldShear"]["capacityMissing"] == true {
                            z.gesperrt = true;
                        }
                        // Eine Schranke > 1 lässt den Nachweis offen. Sie ist
                        // kein gemeinsam auftretender Schnittgrößensatz.
                        if let Some(q) = feld["fieldShear"]["eta"].as_f64().filter(|v| *v > 1.) {
                            z.offen = true;
                            z.zeile(format!(
                                "Schale {i} · {fall} · Schubobergrenze {q:.4} · örtlich klären"
                            ));
                        }
                        if gesetzt(&r["blocked"]) {
                            z.gesperrt = true;
                            z.melden(&r["blocked"], fall)
                        }
                        if let Some(eta) =
                            r["eta"].as_f64().filter(|&x| z.eta.is_none_or(|y| x > y))
                        {
                            let ort = spitze
                                .get("xyzM")
                                .map(|p| format!(" · XYZ {p} m"))
                                .unwrap_or_default();
                            z.spitze(eta, fall, Some(m), &format!("Schale {i}{ort}"));
                        }
                    }
                }
            }
            20 => z.direkt(&r["maximal"], "", None, "Holzdetail"),
            21 | 27 | 31 => {
                z.direkt(&v["eta"], "", None, "");
                z.zeile(text(&v["governing"]));
            }
            23 => {
                for q in array(&r["vergleich"]) {
                    z.direkt(&q["eta"], "", None, text(&q["titel"]));
                }
            }
            25 | 33 => {
                if nr == 33 {
                    for q in array(&v["cases"]) {
                        if q["evaluated"] == true && q["peak"].is_number() {
                            z.direkt(&q["peak"], text(&q["case"]), Some(m), text(&q["kind"]));
                        }
                        if gesetzt(&q["issues"]) {
                            z.melden(&q["issues"], text(&q["case"]));
                        }
                    }
                }
                let g = &v["governing"];
                if !g.is_null() {
                    z.direkt(&v["maxRatio"], text(&g["case"]), Some(m), text(&g["kind"]));
                    if let Some(x) = g["station"]["xM"].as_f64() {
                        z.zeile(format!("Maßgebende Station {x:.4} m"))
                    }
                }
            }
            26 | 30 => {
                let fall = text(&v["governingCase"]);
                for k in ["utilization", "partialUtilization", "peakCalculatedCheck"] {
                    z.direkt(&v[k], fall, Some(m), text(&v["governingCriterion"]));
                }
                z.melden(&v["partialUtilization"], "Nur Teilprüfung");
            }
            32 => {
                for c in array(&v["cases"]) {
                    z.melden(&c["block"], "Fall gesperrt");
                    z.melden(&c["issues"], "Einzelwerte prüfen");
                    z.grenze |= c["exceeded"] == true;
                    z.direkt(&c["ratio"], text(&c["name"]), None, "Wand und Sohle");
                }
            }
            34 => {
                if v["failureCount"].as_u64().unwrap_or(0) > 0 {
                    z.offen = true;
                }
                z.melden(&v["fieldFailures"], "Feldprüfungen");
                z.melden(&v["missingDemand"], "Stahlbedarf offen");
                for p in array(&v["peaks"]) {
                    let fall = text(&p["case"]);
                    if !m
                        .design
                        .iter()
                        .any(|d| d.case == fall && d.kind == p["kind"])
                        || p["element"]
                            .as_u64()
                            .and_then(|i| m.schalen.get(i as usize))
                            .is_none_or(|t| t.2 != text(&v["memberId"]))
                    {
                        z.gesperrt = true;
                        z.zeile("Eintrag ohne Element- oder Kombinationsbezug.");
                        continue;
                    }
                    z.direkt(&p["ratio"], fall, Some(m), text(&p["criterion"]));
                }
            }
            38 => {
                z.offen |= v["reviewCurrent"] != true;
                for a in array(&v["rows"]) {
                    z.direkt(
                        &a["utilization"],
                        text(&a["case"]),
                        Some(m),
                        text(&a["label"]),
                    );
                }
            }
            40 => {
                if v["confirmed"] != true {
                    z.offen = true;
                }
                z.melden(&v["warnings"], "Hinweise");
                z.direkt(
                    &v["maxRatio"],
                    text(&v["controllingCase"]),
                    Some(m),
                    text(&v["input"]["name"]),
                );
            }
            _ => {}
        }
        if let Some((i, _)) = &z.fall {
            let i = *i;
            if let Some(c) = m.design.iter().find(|c| c.case == m.faelle[i]) {
                z.zeile(format!("{} · {}", c.kind, c.text()));
            }
        }
        if z.eta.is_none() && !z.gesperrt {
            z.zeile("Kein auswertbarer Gesamtquotient. Einzelwerte im Fachbereich prüfen.")
        }
        z
    }
}

#[derive(Default)]
pub(crate) struct Befund {
    pub teile: BTreeMap<String, Vec<Zeile>>,
    pub ohne: Vec<String>,
}
pub(super) fn fuss(nr: usize, index: usize, id: &str) -> String {
    format!(
        "{} {} · {id}",
        if nr == 28 { "Pfahlgruppe" } else { "Fundament" },
        index + 1
    )
}
impl Befund {
    pub fn bilanz(&self) -> String {
        let mut zahlen = 0;
        let mut offen = 0;
        let mut gesperrt = 0;
        let mut grenze = 0;
        for z in self.teile.values().flatten() {
            zahlen += usize::from(z.eta.is_some());
            // Eine Überschreitung kann gleichzeitig offene Teilprüfungen haben.
            offen += usize::from((z.offen || z.eta.is_none()) && !z.gesperrt);
            gesperrt += usize::from(z.gesperrt);
            grenze += usize::from(z.status() == Status::Grenze);
        }
        let endung = if zahlen == 1 { "" } else { "e" };
        format!("{zahlen} Kennwert{endung} · {offen} offen · {gesperrt} gesperrt · {grenze} überschritten")
    }
    fn hinzufuegen(&mut self, id: &str, z: Zeile) {
        self.teile.entry(id.to_owned()).or_default().push(z);
    }
    pub fn lesen(nr: usize, a: &Value, s: &Stand, m: &Netz) -> R<Self> {
        let mut b = Self::default();
        if nr == 24 {
            if let Some(msg) = a["block"].as_str() {
                return Err(msg.into());
            }
            let fund = &s.gruendung.as_ref().ok_or("Gründung fehlt")?.fundamente;
            for (i, t) in fund.iter().enumerate() {
                let id = fuss(nr, i, &t.id);
                for q in array(&a["result"]["cases"]) {
                    if let Some(w) = array(&q["footings"]).iter().find(|f| f["id"] == t.id) {
                        let mut z = Zeile {
                            index: i,
                            ..Default::default()
                        };
                        z.direkt(&w["ratio"], text(&q["name"]), None, text(&q["kind"]));
                        if let Some(v) = w["settlementMm"].as_f64() {
                            z.zeile(format!("Setzung {v:.4} mm"))
                        }
                        if let Some(v) = w["marginKN"].as_f64() {
                            z.zeile(format!("Reserve {v:.4} kN"))
                        }
                        z.melden(&a["result"]["open"], "Offen");
                        z.zeile("Einzelwert an der Sohle. Paare und HYD gesondert prüfen.");
                        b.hinzufuegen(&id, z)
                    }
                }
            }
            for q in array(&a["result"]["cases"]) {
                if let Some(v) = q["block"].as_str() {
                    b.ohne
                        .push(format!("{} · gesperrt · {v}", text(&q["name"])));
                } else if q["kind"] == "HYD" || q["exceeded"] == true {
                    b.ohne.push(format!(
                        "{} · Gesamtprüfung · Verhältnis {} · im Fachbereich prüfen",
                        text(&q["name"]),
                        q["ratio"]
                    ));
                }
            }
            return Ok(b);
        }
        let feld = match nr {
            9 | 28 => "foundations",
            10 => "checks",
            11 | 16 => "joints",
            13 | 19 | 27 | 32 => "walls",
            21 => "models",
            23 => "floors",
            25 => "beams",
            31 => "panels",
            38 => "fields",
            40 => "lines",
            _ => "members",
        };
        let rows = a[feld]
            .as_array()
            .ok_or("Fachbericht ohne zuordenbare Ausgabetabelle")?;
        let ids: BTreeSet<_> = s.system.teile.iter().map(|t| t.id.as_str()).collect();
        for (i, v) in rows.iter().enumerate() {
            let z = Zeile::auswerten(nr, v, m, i);
            if matches!(nr, 9 | 28) {
                let id = text(&v["id"]);
                if id.is_empty() {
                    b.ohne
                        .push(format!("Eintrag {} ohne Fundamentkennung", i + 1));
                    continue;
                }
                b.hinzufuegen(&fuss(nr, i, id), z);
                continue;
            }
            let teile = match nr {
                10 | 13 => vec![text(&v["object"])],
                14 | 17 => vec![text(&v["id"])],
                23 => array(&v["input"]["staebe"]).iter().map(text).collect(),
                32 => vec![text(&v["wall"]), text(&v["base"])],
                _ => vec![text(&v["memberId"])],
            };
            for id in teile {
                if id.is_empty() || !ids.contains(id) {
                    b.ohne.push(format!(
                        "Eintrag {} · {id} · kein eindeutiger Bauteilbezug\n{}",
                        i + 1,
                        z.lang()
                    ));
                } else {
                    b.hinzufuegen(id, z.clone())
                }
            }
        }
        if b.teile.is_empty() && b.ohne.is_empty() {
            return Err("Keine Einträge. Zuordnung im Fachbereich ergänzen.".into());
        }
        Ok(b)
    }
}
