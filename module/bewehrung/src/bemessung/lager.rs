//! Direkte, zentrische Endlager und ergänzende Schnitte in STRUCT-Elementen.
use super::*;
use crate::laengs::Bilanz;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Ende {
    pub aktiv: bool,
    pub pfad: String,
    pub quelle: String,
    pub daten: BTreeMap<String, String>,
    pub staebe: String,
    pub reaktionen: String,
}
const KEYS: &[(&str, &str)] = &[
    ("laenge", "Lagerlänge in Achsrichtung mm"),
    ("breite", "Lagerbreite mm"),
    ("hoehe", "Wirksame Knotenhöhe mm"),
    ("flaeche", "Wirksame Strebenfläche mm²"),
    ("k", "CCT · k₂ × ν′"),
    ("nu", "Strebe · ν"),
    ("press", "Pressungsgrenze MPa"),
    ("anteil", "β₂ · Anteil Feldbewehrung"),
    ("anker", "lbd,min Projekt mm"),
    ("fbd", "Verbund fbd MPa"),
    ("faktor", "α gesamt"),
    ("vmin", "Mindestzugkraft / |V|"),
    ("d", "Kritischer Schnitt ab Innenkante mm"),
];
pub(super) fn ui(ui: &mut egui::Ui, paar: &mut [Ende; 2]) {
    for (i, p) in paar.iter_mut().enumerate() {
        ui.collapsing(format!("Endauflager {} · Lastpfad und Verankerung",["A","B"][i]),|ui|{
 ui.checkbox(&mut p.aktiv,"Endauflager prüfen");
 if !p.aktiv{return}
 ui.label("Direkt, zentrisch an der Endachse. Überstand und tatsächliche Stabenden unter Längsbewehrung eintragen. Keine Umlenkung, Abhebekraft oder geteilte Lagerreaktion.");
 zeile(ui,"Lastpfad und Querzugsicherung",&mut p.pfad);
 zeile(ui,"Quelle, Ausgabe und Abschnitte",&mut p.quelle);
 zeile(ui,"Zugstäbe · IDs mit Leerzeichen",&mut p.staebe);
 for &(id,text) in KEYS{zeile(ui,text,p.daten.entry(id.into()).or_default())}
 ui.label("Manuelle Fälle je Zeile · Fallname und Reaktion lokal +z in kN. STRUCT verwendet den zugeordneten Lagerknoten.");
 ui.add(egui::TextEdit::multiline(&mut p.reaktionen).desired_rows(2));
 });
    }
}
impl Ende {
    fn n(&self, id: &str) -> R<f64> {
        self.daten
            .get(id)
            .and_then(|v| zahl(v).ok())
            .filter(|x| *x > 0. || id == "vmin" && *x == 0.)
            .ok_or_else(|| format!("Lagerwert {id} fehlt oder ist unzulässig"))
    }
    fn pruefen(
        &self,
        i: usize,
        s: &Satz,
        e: &Eingabe,
        f: &Feld,
        l: &Bilanz,
        de: bool,
        w: &mut Werte,
    ) -> R<()> {
        if self.pfad.trim().is_empty() || self.quelle.trim().is_empty() {
            return Err("Lastpfad, Querzugsicherung und Quelle fehlen".into());
        }
        let [b, h] = f.quelle.plan.section_mm.map(f64::from);
        let len = f.quelle.laenge() as f64;
        let laenge = self.n("laenge")?;
        let breite = self.n("breite")?;
        let k = self.n("k")?;
        let nu = self.n("nu")?;
        let anteil = self.n("anteil")?;
        let min = self.n("vmin")?;
        let fbd = self.n("fbd")?;
        let alpha = self.n("faktor")?;
        let tiefe = self.n("hoehe")?;
        let ast = self.n("flaeche")?;
        let d = self.n("d")?;
        let arm = e.n("z")?;
        let cot = e.n("cot")?;
        let fcd = e.n("fck")? * e.n("acc")? / e.n("gc")?;
        let fyd = e.n("fyk")? / e.n("gs")?;
        let face = laenge / 2.;
        let rand = f.ueberstand()[i] as f64;
        if !(12.0..=50.0).contains(&e.n("fck")?)
            || e.n("gc")? < 1.
            || e.n("gs")? < 1.
            || e.n("acc")? > 1.
        {
            return Err("Beton oder Teilsicherheiten für Lager prüfen".into());
        }
        if breite > b
            || face > rand
            || tiefe > h
            || d >= h
            || face + d >= len / 2.
            || arm >= d
            || anteil > 1.
            || k > 1.
            || nu > 1.
            || min > 1.
            || alpha > 1.
            || alpha < 0.7 && !de
            || fbd >= fcd
            || cot < e.n("cotmin")?
            || cot > e.n("cotmax")?
            || de
                && (nu > 0.6
                    || k > 0.75
                    || min < 0.5
                    || anteil < 0.25
                    || alpha < 0.67
                    || cot < 1.
                    || cot > 1.2)
        {
            return Err("Lagergeometrie, Überstand oder Beiwerte unzulässig".into());
        }
        let xc = if i == 0 { face } else { len - face };
        if f.oeffnungen().iter().any(|(_, [a, b, ..])| {
            if i == 0 {
                *a <= face + d
            } else {
                *b >= len - face - d
            }
        }) || f.quelle.plan.exclusions_mm.iter().any(|(_, a, b)| {
            if i == 0 {
                *a as f64 <= face + d
            } else {
                *b as f64 >= len - face - d
            }
        }) {
            return Err("Öffnung oder Sperrbereich im Lastpfad".into());
        }
        if s.k[0].abs() > 1e-6 || s.k[1].abs() > 1e-6 || s.k[3..].iter().any(|x| x.abs() > 1e-6) {
            return Err(
                "Zusätzliche Endkräfte oder Momente · separater Lastpfad erforderlich".into(),
            );
        }
        let v = if i == 0 { -s.k[2] } else { s.k[2] };
        if v <= 0. {
            return Err("Keine positive Druckreaktion".into());
        }
        let (reaktion, knoten) = if let Some(lauf) =
            f.lauf.as_ref().filter(|l| l.faelle.contains_key(&s.name))
        {
            let (id,r)=lauf.lager.get(&s.name).and_then(|a|a[i]).ok_or("Kein eindeutig zugeordneter STRUCT-Lagerknoten. Bericht erneut lesen oder eigene Kombination eingeben.")?;
            if r.iter().enumerate().any(|(j, x)| j != 2 && x.abs() > 1e-6) {
                return Err("Zusätzliche Reaktionen am Lagerknoten".into());
            }
            (r[2], format!("STRUCT-Knoten {id}"))
        } else {
            let mut list = self
                .reaktionen
                .lines()
                .filter_map(|line| line.trim().rsplit_once(char::is_whitespace))
                .filter(|(name, _)| name.trim() == s.name.trim());
            let wert = zahl(list.next().ok_or("Manuelle Reaktion fehlt")?.1)?;
            if list.next().is_some() {
                return Err("Doppelte Reaktion".into());
            }
            (wert, "manuelle Reaktion".into())
        };
        if (v - reaktion).abs() > 1e-6 + 1e-9 * v {
            return Err("Reaktion und Endquerkraft widersprechen sich".into());
        }
        let v = v * 1000.;
        let al = 0.5 * arm * cot;
        let zug = (v * al / arm + s.k[0] * 1000.).max(min * v);
        let strebe = v.hypot(zug);
        if ast > breite * (laenge * v + tiefe * zug) / strebe {
            return Err("Strebenfläche größer als die Projektion des Knotens".into());
        }
        let feld = l
            .stab
            .iter()
            .filter(|p| p.y as f64 > h / 2. && p.ab as f64 <= len / 2. && p.ende as f64 >= len / 2.)
            .map(|p| p.flaeche * 100.)
            .sum::<f64>();
        let mut ids = BTreeSet::new();
        let mut staebe = vec![];
        let mut az = 0.;
        for id in self.staebe.split_whitespace() {
            let p = l
                .stab
                .iter()
                .find(|p| p.id == id)
                .ok_or("Unbekannter Zugstab")?;
            if !ids.insert(id)
                || p.y as f64 <= h / 2.
                || p.von as f64 > xc
                || (p.bis as f64) < xc
                || p.winkel.iter().any(|a| a.seite == i)
                || p.ab as f64 > xc + 1e-6
                || (p.ende as f64) < xc - 1e-6
                || l.stoesse.iter().any(|a| a.links == id || a.rechts == id)
            {
                return Err(format!(
                    "{id} · durchlaufenden, geraden und an der Lagerkante wirksamen Zugstab wählen"
                ));
            }
            let ist = if i == 0 {
                xc - p.von as f64
            } else {
                p.bis as f64 - xc
            };
            if ist <= face {
                return Err(format!("{id} endet vor oder auf der Auflagerlinie"));
            }
            az += 100. * p.flaeche;
            staebe.push((p, ist));
        }
        if az <= 0. || feld <= 0. {
            return Err("Zugband oder zugehörige Feldbewehrung fehlt".into());
        }
        let d_ist = l
            .stab
            .iter()
            .filter(|p| ids.contains(p.id.as_str()))
            .map(|p| p.y as f64 * p.flaeche * 100.)
            .sum::<f64>()
            / az;
        if (d_ist - d).abs() > 1e-5 {
            return Err(
                "Kritischer Schnittabstand muss der wirksamen Höhe des Zugbands entsprechen".into(),
            );
        }
        let druck = reaktion * 1000. / (breite * laenge);
        let grenze = self.n("press")?.min(if de { 0.6 * fcd } else { fcd });
        let knoten_eta = druck.max(strebe / ast) / (k * fcd);
        let name = ["A", "B"][i];
        let info=format!("Lager {name} · {knoten} · Rz {} kN · al {} mm · FEd {} kN · Druckstrebe {} kN · Ac0 {} mm² · σ {} MPa",dez(reaktion),dez(al),dez(zug/1000.),dez(strebe/1000.),dez(laenge*breite),dez(druck));
        let az_soll = (anteil * feld).max(zug / fyd);
        for (art, eta) in [
            (["A · 6.7 Pressung", "B · 6.7 Pressung"][i], druck / grenze),
            (
                ["A · 6.5.4 Druckknoten", "B · 6.5.4 Druckknoten"][i],
                knoten_eta,
            ),
            (
                ["A · 6.5.2 Druckstrebe", "B · 6.5.2 Druckstrebe"][i],
                strebe / (ast * nu * fcd),
            ),
            (
                ["A · 9.2.1.4 Zugband", "B · 9.2.1.4 Zugband"][i],
                az_soll / az,
            ),
        ] {
            w.test(
                art,
                s,
                eta,
                format!(
                    "{info} · As erforderlich {} / {} mm²",
                    dez(az_soll),
                    dez(az)
                ),
            )
        }
        let sigma = zug / az;
        let mut max = 0f64;
        let mut prot = vec![];
        for (p, ist) in staebe {
            let phi = p.d as f64;
            let grund = phi * sigma / (4. * fbd);
            let minimum = self.n("anker")?.max(if de {
                (6.7 * phi).max(0.3 * phi * fyd / (4. * fbd))
            } else {
                0.
            });
            let soll = (alpha * grund).max(minimum);
            max = max.max(soll / ist);
            prot.push(format!(
                "{} Ø {} · lb,rqd {} · lbd {} / vorhanden {} mm",
                p.id,
                p.d,
                dez(grund),
                dez(soll),
                dez(ist)
            ))
        }
        w.test(
            ["A · 8.4 Endanker", "B · 8.4 Endanker"][i],
            s,
            max,
            format!("σsd {} MPa · {}", dez(sigma), prot.join(" · ")),
        );
        Ok(())
    }
}

// Nur aus ausgeglichenen Elementendkräften aus member-sections/1 bei
// konstanter Linienlast. Keine Interpolation über einen Knotensprung.
fn innen(lauf: &Lauf, name: &str, x: f64) -> Option<Satz> {
    let (&idx, &[a, b]) = lauf
        .bereiche
        .iter()
        .find(|(_, r)| x > r[0] + 1e-6 && x < r[1] - 1e-6)?;
    let e = lauf.faelle.get(name)?.get(&idx)?;
    let t = (x - a) / (b - a);
    let dx = (x - a) / 1000.;
    let [n, vy, vz] = std::array::from_fn(|i| -e[i] + t * (e[i + 6] + e[i]));
    let k = [
        n,
        vy,
        vz,
        -e[3],
        -e[4] + dx * (vz - e[2]) / 2.,
        -e[5] - dx * (vy - e[1]) / 2.,
    ];
    Some(Satz {
        name: name.into(),
        art: "ULS_STR".into(),
        seite: format!("berechnet E{idx}"),
        x,
        k,
    })
}
pub(super) fn kritisch(
    e: &Eingabe,
    f: &Feld,
    v: &Vorgabe,
    z: &Layout,
    l: &Bilanz,
    saetze: Vec<Satz>,
    b: &mut Bericht,
    w: &mut Werte,
    bl: &Blatt,
) -> Vec<Satz> {
    if !e.lager.iter().any(|a| a.aktiv) {
        return saetze;
    }
    let len = f.quelle.laenge() as f64;
    let mut aus = vec![];
    let mut cuts = vec![];
    let faelle: BTreeSet<_> = saetze
        .iter()
        .filter(|s| s.art == "ULS_STR")
        .map(|s| s.name.clone())
        .collect();
    if faelle.is_empty() {
        b.fehler("Endauflager · STR-Kombination fehlt".into())
    }
    for (i, p) in e.lager.iter().enumerate() {
        if !p.aktiv {
            continue;
        }
        let id = ["A", "B"][i];
        let x = if i == 0 { 0. } else { len };
        b.notiz(format!(
            "EC2 · Lager {id} · {} · {} · Zugstäbe {} · {}",
            p.pfad,
            p.quelle,
            p.staebe,
            KEYS.iter()
                .map(|(key, label)| format!(
                    "{label} {}",
                    p.daten.get(*key).map_or("offen", String::as_str)
                ))
                .collect::<Vec<_>>()
                .join(" · ")
        ));
        let (Ok(laenge), Ok(d)) = (p.n("laenge"), p.n("d")) else {
            b.fehler(format!(
                "Lager {id} · Lagerlänge und kritischer Abstand erforderlich"
            ));
            continue;
        };
        let face = laenge / 2.;
        let x0 = (x - face).abs();
        let x1 = (x - face - d).abs();
        cuts.extend([x0, x1]);
        for name in &faelle {
            let Some(s) = saetze
                .iter()
                .find(|s| s.name == *name && (s.x - x).abs() < 1e-5)
            else {
                b.fehler(format!("Lager {id} · Endwerte {name} fehlen"));
                continue;
            };
            if let Err(msg) = p.pruefen(i, s, e, f, l, bl.land == "DE", w) {
                b.fehler(format!("Lager {id} · {} · {msg}", s.text()))
            }
        }
    }
    if let Some(lauf) = &f.lauf {
        for j in 0..=v.zones.len() {
            let (_, _, form) = f.bereich(v, j);
            cuts.extend([form.start as f64, form.end as f64])
        }
        for st in &l.stab {
            cuts.extend([st.ab as f64, st.ende as f64])
        }
        // Grenzstationen bei einem Durchmesserwechsel ergänzen.
        let mut vor = None;
        for (&x, &(i, _)) in &z.stellen {
            let dia = f.bereich(v, i).2.diameter;
            if let Some((x0, d0)) = vor {
                if d0 != dia {
                    cuts.extend([x0 as f64, x as f64])
                }
            }
            vor = Some((x, dia))
        }
        cuts.retain(|&x| {
            e.lager.iter().enumerate().all(|(i, p)| {
                !p.aktiv
                    || (if i == 0 { x } else { len - x }) + 1e-6 >= p.n("laenge").unwrap_or(0.) / 2.
            })
        });
        for name in &faelle {
            let Some(enden) = lauf.faelle.get(name) else {
                continue;
            };
            let mut orte = cuts.clone();
            for (i, [a, b]) in &lauf.bereiche {
                let Some(end) = enden.get(i) else { continue };
                for j in [1, 2] {
                    let diff = end[j] + end[j + 6];
                    if diff.abs() > 1e-9 {
                        let u = end[j] / diff;
                        if u > 0. && u < 1. {
                            orte.push(a + u * (b - a))
                        }
                    }
                }
            }
            orte.sort_by(f64::total_cmp);
            orte.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
            for x in orte {
                if saetze
                    .iter()
                    .any(|s| s.name == *name && (s.x - x).abs() < 1e-5)
                {
                    continue;
                }
                if let Some(s) = innen(lauf, name, x) {
                    b.notiz(format!(
                        "EC2 · Ergänzung aus konstanten Linienlasten · {}",
                        s.text()
                    ));
                    aus.push(s);
                }
            }
        }
    }
    for name in &faelle {
        for &x in &cuts {
            if !saetze
                .iter()
                .chain(&aus)
                .any(|s| s.name == *name && (s.x - x).abs() < 1e-5)
            {
                b.fehler(format!(
                    "EC2 · kritischen Schnitt {} mm für {name} ergänzen",
                    dez(x)
                ))
            }
        }
    }
    aus.extend(saetze);
    aus.retain(|s| {
        for (i, p) in e.lager.iter().enumerate().filter(|(_, p)| p.aktiv) {
            let x = if i == 0 { s.x } else { len - s.x };
            if x < p.n("laenge").unwrap_or(0.) / 2. - 1e-6 {
                if x > 1e-6
                    || s.k[0].abs() > 1e-6
                    || s.k[1].abs() > 1e-6
                    || s.k[3..].iter().any(|x| x.abs() > 1e-6)
                {
                    b.fehler(format!(
                        "EC2 · Zusatzschnitt im Lagerbereich · Lastpfad gesondert klären · {}",
                        s.text()
                    ))
                }
                return false;
            }
        }
        true
    });
    aus
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ausgabe, entwurf, plan::Plan};
    #[test]
    #[ignore = "Koordinierte synthetische Länderberichte in REBAR_ABGLEICH/Bemessung"]
    fn endauflager_austausch() {
        let root = std::path::PathBuf::from(std::env::var_os("REBAR_ABGLEICH").unwrap());
        for land in ["DE", "AT"] {
            let dir = root.join("Bemessung").join(land);
            let p = Plan::oeffnen(
                &dir.join("Traeger.kplan"),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(p.bezug.projekt_id, "STRUCT-REBAR-TEST");
            let mut s = entwurf::lesen(&dir.join("Bewehrung.json"), &p).unwrap();
            let f = s.fach.feld.as_mut().unwrap();
            let bytes = std::fs::read(dir.join("Bericht.json")).unwrap();
            let neu = Lauf::lesen(&bytes, &p, "UZ-04", "schule").unwrap();
            assert_eq!(neu.dateihash, f.lauf.as_ref().unwrap().dateihash);
            f.lauf = Some(neu);
            let detail = f.laengs.as_mut().unwrap();
            detail.ueberstand = ["350".into(), "350".into()];
            for stab in detail.staebe.values_mut() {
                stab.von = "-310".into();
                stab.bis = "6310".into();
                stab.links = ["560".into(), "350".into()];
                stab.rechts = stab.links.clone();
            }
            detail.bestaetigung = detail.hash(&f.quelle);
            let bl = &mut s.blatt;
            bl.index = "2".into();
            let mut profil = bl.profil(f);
            let e = profil.ec2.get_mut(land).unwrap();
            for a in &mut e.lager {
                a.aktiv = true;
                a.staebe = "L3 L4".into();
                a.quelle="Synthetische Eingabe V2 · EC2 1. Generation 6.5 / 6.7 / 8.4 / 9.2.1.4 · keine national bestätigten Werte".into();
                a.pfad="Direktes Endlager · zentrisches Elastomerlager im Testmodell · unteres Zugband · keine erhöhte Teilflächenpressung, Querzugbewehrung gesondert prüfen".into();
                for (k, v) in [
                    ("laenge", "500"),
                    ("breite", "280"),
                    ("hoehe", "200"),
                    ("flaeche", "36000"),
                    ("k", "0.75"),
                    ("nu", "0.5"),
                    ("press", "10"),
                    ("anteil", "0.25"),
                    ("anker", "350"),
                    ("fbd", "3"),
                    ("faktor", "1"),
                    ("vmin", "0.5"),
                    ("d", "490"),
                ] {
                    a.daten.insert(k.into(), v.into());
                }
            }
            e.bezug = Eingabe::kontext(bl, f);
            let mut manuell = e.clone();
            manuell.lager = Default::default();
            manuell.wahl.clear();
            for (key, val) in [
                ("zy", "120"),
                ("aminy", "200"),
                ("sly", "225"),
                ("sty", "500"),
            ] {
                manuell.stoff.insert(key.into(), val.into());
            }
            manuell.manuell.push(Last {
                name: "Raum".into(),
                art: "ULS_STR".into(),
                stelle: "1500".into(),
                seite: "innen".into(),
                kraft: ["-100", "5", "15", "2", "-55", "12"].map(String::from),
                quelle: "Test".into(),
            });
            let z = f.layout(&f.entwurf).unwrap();
            let mut schwach = manuell.clone();
            schwach.manuell[0].stelle = "3000".into();
            let mut konflikt = Bericht::default();
            schwach.pruefen(bl, f, &f.entwurf, &z, &mut konflikt);
            assert!(
                konflikt
                    .fehler
                    .iter()
                    .any(|t| t.contains("gemeinsame Bügelreserve")),
                "{:?}",
                konflikt.fehler
            );
            let mut test = Bericht::default();
            manuell.pruefen(bl, f, &f.entwurf, &z, &mut test);
            assert!(
                test.fehler.is_empty()
                    && test
                        .vergleich
                        .iter()
                        .any(|t| t.contains("N–My–Mz Dehnungsgrenzen")),
                "{:?} {:?}",
                test.fehler,
                test.offen
            );
            bl.profile.insert(crate::norm::schluessel(f), profil);
            let b = bl.bericht(f, &f.entwurf, &z);
            assert!(b.fehler.is_empty(), "{:?}", b.fehler);
            for station in ["250 mm", "740 mm", "5260 mm", "5750 mm"] {
                assert!(b
                    .vergleich
                    .iter()
                    .any(|t| t.contains("Ergänzung") && t.contains(station)))
            }
            for r in ["Rz 111 kN", "Rz 96 kN", "vorhanden 560 mm"] {
                assert!(b.vergleich.iter().any(|t| t.contains(r)), "{r}")
            }
            assert!(!b.offen.iter().any(|t| t.contains("Keine voll verankerten")));
            println!("{land} · {} · 111/96 kN · 560 mm", b.status());
            let mut defekt = f.clone();
            defekt
                .lauf
                .as_mut()
                .unwrap()
                .lager
                .get_mut("ULS_STR-008")
                .unwrap()[0]
                .as_mut()
                .unwrap()
                .1[2] += 1.;
            assert!(bl.sperre(&defekt, &defekt.entwurf).is_err());
            let mut ohne = bl.clone();
            ohne.profile
                .get_mut(&crate::norm::schluessel(f))
                .unwrap()
                .ec2
                .get_mut(land)
                .unwrap()
                .abschnitt
                .clear();
            assert!(ohne.sperre(f, &f.entwurf).is_err());
            s.notiz="Synthetische Endlager · zusätzlich je 350 mm lokaler Betonüberstand über die unveränderte STRUCT-Achse hinaus. Kein PLAN-Bestand. Keine Ausführungsfreigabe.".into();
            let html = ausgabe::dokument(&p, &s, false, false).unwrap();
            assert!(html.contains("Lager A · 500 mm") && html.contains("Beton 6700 mm"));
            let ziel = dir.join("Endauflager");
            std::fs::create_dir_all(&ziel).unwrap();
            let path = ziel.join("Bewehrung.json");
            if !path.exists() {
                entwurf::speichern(&path, &p, &s).unwrap();
            }
            let neu = entwurf::lesen(&path, &p).unwrap();
            assert_eq!(html, ausgabe::dokument(&p, &neu, false, false).unwrap());
            let plan = ziel.join("Pruefplan.html");
            if !plan.exists() {
                ausgabe::speichern(&plan, &p, &neu, false, false).unwrap()
            }
            crate::bemessung::zwang::altvergleich(&std::fs::read_to_string(plan).unwrap(), &html);
        }
    }
}
