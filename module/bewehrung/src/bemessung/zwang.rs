//! EC2 7.3.2 für den Rechteckquerschnitt, ohne Spannstahl.
use super::*;
use crate::laengs::Bilanz;
use sha2::{Digest, Sha256};
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    quelle: String,
    stand: String,
    faelle: Vec<Fall>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fall {
    name: String,
    beleg: String,
    von: String,
    bis: String,
    seite: String,
    art: String,
    normal: String,
    modus: String,
    mittel: String,
    tag: String,
    abschluss: String,
    mitteilung: [String; 3],
    k_at: String,
    sr_at: String,
    spannung: String,
    tiefe: String,
    dehnung: String,
}
const REGEL: &str = "DE · A1 Regelfall";
const FRUEH: &str = "DE · A1 gesicherter Frühabschluss";
const AT: &str = "AT · belegte Projektfassung";
const INNEN: &str = "Innerer Zwang";
const AUSSEN: &str = "Äußerer Zwang";
const LAST: &str = "Direkte Last";
const BEIDE: &str = "Zentrischer Zug · beide";
fn hash(e: &Eingabe, f: &Feld, bl: &Blatt) -> String {
    let mut plan = e.zwang.clone().unwrap_or_default();
    plan.stand.clear();
    format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_vec(&(
                "7.3.2/1",
                langzeit::stand(e, f, bl),
                &e.haftung,
                &e.zeit,
                plan
            ))
            .unwrap()
        )
    )
}
pub(super) fn dialog(e: &mut Eingabe, ui: &mut egui::Ui, f: &Feld, bl: &Blatt) {
    ui.collapsing("7.3.2 · Erstriss und Zwang",|ui|{
if e.zwang.is_none(){
ui.label("Offen · ein einzelnes Projektminimum ersetzt keine Bemessung je Zugseite.");
if ui.button("Erstrissnachweis anlegen").clicked(){e.zwang=Some(Plan::default());}
return
}
let mut weg=None;
let p=e.zwang.as_mut().unwrap();
zeile(ui,"Ausgabe, nationale Abschnitte und Geltung",&mut p.quelle);
ui.label("Rechteck · Achse ab A. Je Einwirkung einen Bereich mit konstantem Ansatz erfassen. Bei Last und Zwang die zusätzliche Zugdehnung im gerissenen Zustand als Hüllwert für alle häufigen und quasi-ständigen Kombinationen angeben.");
for (i,a) in p.faelle.iter_mut().enumerate(){ui.push_id(("erstriss",i),|ui|{
ui.separator();zeile(ui,"Einwirkung / Kombination",&mut a.name);
zeile(ui,"Beleg für Risszustand, Stahlgrenze, Zuglage und Dehnung",&mut a.beleg);
zeile(ui,"Von mm",&mut a.von);zeile(ui,"Bis mm",&mut a.bis);
auswahl(ui,"seite",&mut a.seite,&["Oben","Unten",BEIDE]);
auswahl(ui,"typ",&mut a.art,&[INNEN,AUSSEN,LAST]);
if a.seite!=BEIDE{zeile(ui,"N beim Erstriss in kN · Druck positiv, reine Biegung 0",&mut a.normal);}
auswahl(ui,"alter",&mut a.modus,if bl.land=="DE"{&[REGEL,FRUEH]}else{&[AT]});
zeile(ui,"Erwartetes fctm(t) MPa vor Mindestwert",&mut a.mittel);
if a.modus==FRUEH{
zeile(ui,"Rissabschluss am Tag ≤ 28",&mut a.tag);
zeile(ui,"Sicherer Abschluss und Festigkeitsnachweis",&mut a.abschluss);
ui.label("Rechtzeitige Mitteilung an die Ausführung belegen. Hier wird nichts versandt.");
for (t,x) in ["Baubeschreibung","Ausschreibung","Ausführungsunterlagen"].into_iter().zip(&mut a.mitteilung){zeile(ui,t,x);}
}
if bl.land=="AT"{zeile(ui,"k laut nationaler Projektgrundlage",&mut a.k_at);zeile(ui,"Belegte Obergrenze sr,max beim Erstriss mm",&mut a.sr_at);}
zeile(ui,"Zulässige Stahlspannung für wmax in MPa",&mut a.spannung);
zeile(ui,"Anrechenbare Randzone je Seite · Achstiefe mm",&mut a.tiefe);
if a.art!=LAST{zeile(ui,"Zusätzliche Zugdehnung Zustand II in ‰",&mut a.dehnung);}
if ui.button("Einwirkung entfernen").clicked(){weg=Some(i);}
});}
if let Some(i)=weg{p.faelle.remove(i);}
if ui.button("+ Erstrissfall").clicked(){p.faelle.push(Fall::default());}
let h=hash(e,f,bl);
let p=e.zwang.as_mut().unwrap();
if h!=p.stand&&ui.button("Eingaben, Lastbezug und Belege bestätigen").clicked(){p.stand=h;}
if ui.button("Zurück zum externen Projektminimum").clicked(){e.zwang=None;}
});
}
fn beleg(s: &str) -> bool {
    (5..=512).contains(&s.trim().len())
}
fn positiv(s: &str) -> R<f64> {
    zahl(s).and_then(|x| {
        if x > 0. {
            Ok(x)
        } else {
            Err("Positive Eingabe erforderlich".into())
        }
    })
}
struct Riss {
    act: f64,
    kc: f64,
    k: f64,
    ft: f64,
    n: f64,
    m: f64,
    t: f64,
}
impl Fall {
    fn riss(&self, de: bool, b: f64, h: f64, fm: f64) -> R<Riss> {
        let mittel = positiv(&self.mittel)?;
        if mittel > 2. * fm {
            return Err("fctm(t) außerhalb des unterstützten Bereichs".into());
        }
        let ft = match (de, self.modus.as_str()) {
            (true, REGEL) => mittel.max(3.).max(fm),
            (true, FRUEH) => {
                let tag = positiv(&self.tag)?;
                if tag > 28.
                    || mittel > fm
                    || tag == 28. && (mittel - fm).abs() > 1e-6
                    || !beleg(&self.abschluss)
                    || !self.mitteilung.iter().all(|s| beleg(s))
                {
                    return Err("A1 · Frühabschluss bis Tag 28, fctm(t) und rechtzeitige Mitteilung in allen drei Unterlagen belegen".into());
                }
                mittel
            }
            (false, AT) => mittel,
            _ => return Err("Erstrissvariante passt nicht zur Landesfassung".into()),
        };
        let eigen = 1. - 0.35 * ((h.min(b) - 300.) / 500.).clamp(0., 1.);
        let k = match self.art.as_str() {
            INNEN => 0.8 * eigen,
            AUSSEN | LAST => 1.,
            _ => return Err("Einwirkung auswählen".into()),
        };
        let k = if de {
            k
        } else {
            let x = positiv(&self.k_at)?;
            if x > 1. {
                return Err("AT · k prüfen".into());
            }
            x
        };
        let (act, kc, n, m, t) = match self.seite.as_str() {
            BEIDE => (b * h, 1., -ft * b * h / 1000., 0., h / 2.),
            "Oben" | "Unten" => {
                let n = zahl(&self.normal)?;
                let sc = n * 1000. / (b * h);
                let hh = h.min(1000.);
                let k1 = if sc >= 0. { 1.5 } else { 2. * hh / (3. * h) };
                let kc = (0.4 * (1. - sc / (k1 * h / hh * ft))).min(1.);
                if kc <= 0. || sc <= -ft / 2. {
                    return Err("Kein eindeutig einseitiger Erstriss oder kc ≤ 0. Vollzug mit Biegung separat nachweisen".into());
                }
                let t = h * ft / (2. * (ft + sc));
                (b * t, kc, n, (ft + sc) * b * h * h / 6e6, t)
            }
            _ => return Err("Zugseite festlegen".into()),
        };
        Ok(Riss {
            act,
            kc,
            k,
            ft,
            n,
            m,
            t,
        })
    }
    fn eps(&self) -> R<f64> {
        if self.art == LAST {
            return Ok(0.);
        }
        let v = zahl(&self.dehnung)?;
        if !(0.0..=10.).contains(&v) {
            return Err("Zusätzliche Zugdehnung prüfen".into());
        }
        Ok(v / 1000.)
    }
}
impl Plan {
    pub(super) fn zusatz(&self, x: f64, oben: bool) -> R<f64> {
        let mut z: f64 = 0.;
        for a in &self.faelle {
            if x >= zahl(&a.von)?
                && x <= zahl(&a.bis)?
                && (a.seite == BEIDE || a.seite == if oben { "Oben" } else { "Unten" })
            {
                z = z.max(a.eps()?);
            }
        }
        Ok(z)
    }
    pub(super) fn pruefen(
        &self,
        e: &Eingabe,
        bl: &Blatt,
        f: &Feld,
        l: &Bilanz,
        b: &mut Bericht,
    ) -> R<()> {
        if !beleg(&self.quelle)
            || self.stand != hash(e, f, bl)
            || self.faelle.is_empty()
            || self.faelle.len() > 300
        {
            return Err(
                "Einwirkungen, nationale Quelle und aktuelle Bestätigung erforderlich".into(),
            );
        }
        if !l.stoesse.is_empty()
            || !f.quelle.plan.exclusions_mm.is_empty()
            || !f.aussparungen.trim().is_empty()
        {
            return Err("Stöße und Öffnungen erfordern einen gesonderten Zugzonenabgleich".into());
        }
        langzeit::beton(e, bl)?;
        let de = bl.land == "DE";
        let [breite, h] = f.quelle.plan.section_mm.map(f64::from);
        let len = f.quelle.laenge() as f64;
        let detail = f.laengs.as_ref().ok_or("Längsbewehrung fehlt")?;
        if e.haftung.is_none() {
            return Err("8.4.2 · Verbundbedingungen je Stab zuordnen".into());
        }
        let fm = e.n("fctm")?;
        if de && ((e.n("kt")? - 0.4).abs() > 1e-7 || e.n("fct")? > fm + 1e-6) {
            return Err(
                "DE · 7.3.4 mit kt = 0,4 und fct,eff ohne Mindestwert aus A1 prüfen".into(),
            );
        }
        let mut bereiche: [Vec<(f64, f64)>; 2] = Default::default();
        for (i, a) in self.faelle.iter().enumerate() {
            let name = a.name.trim();
            if name.is_empty()
                || !beleg(&a.beleg)
                || self.faelle[..i].iter().any(|alt| {
                    alt.name.trim() == name
                        && alt.seite == a.seite
                        && alt.von == a.von
                        && alt.bis == a.bis
                })
            {
                return Err("Einwirkung, eindeutigen Bereich und Beleg angeben".into());
            }
            let (von, bis) = (zahl(&a.von)?, zahl(&a.bis)?);
            let r = a
                .riss(de, breite, h, fm)
                .map_err(|m| format!("{name} · {m}"))?;
            let sig = positiv(&a.spannung)?;
            let tiefe = positiv(&a.tiefe)?;
            let eps = a.eps()?;
            if von < 0.
                || von >= bis
                || bis > len
                || sig > e.n("fyk")?
                || tiefe > h / 2.
                || tiefe > r.t
                || eps * e.n("es")? > e.n("fyk")?
            {
                return Err(format!(
                    "{name} · Bereich, Randzone, Stahlspannung oder Dehnung unzulässig"
                ));
            }
            if !de {
                b.fehlt("EC2 · AT · Nationale Festlegungen zu 7.3 und 8.4 einschließlich k, Stahlgrenze, Rissabstand und Verbund anhand der Projektfassung prüfen");
            }
            let geteilt = a.seite == BEIDE;
            let kraft = r.k * r.kc * r.ft * r.act / if geteilt { 2. } else { 1. };
            let bedarf = kraft / sig;
            b.notiz(format!("EC2 · Erstriss {} · {name} · {} · {} · {} · {} · {} · {} · {}–{} mm · fctm(t) {} → fct,eff {} MPa · Ncr {} kN (Druck +) · |Mcr| {} kNm · Zugtiefe {} mm · Act gesamt {} mm² · kc {} · k {} · je Zugseite Fcr {} kN / σs,zul {} MPa = As,min {} mm² · εZ,II {} ‰",i+1,self.quelle,a.beleg,a.art,a.modus,a.seite,if geteilt{"hälftig"}else{"einseitig"},dez(von),dez(bis),a.mittel,dez(r.ft),dez(r.n),dez(r.m),dez(r.t),dez(r.act),dez(r.kc),dez(r.k),dez(kraft/1000.),dez(sig),dez(bedarf),dez(eps*1000.)));
            if a.modus == FRUEH {
                b.notiz(format!("EC2 · A1 · {name} · Abschluss Tag {} · {} · Baubeschreibung {} · Ausschreibung {} · Ausführungsunterlagen {} · fctm(t) {} MPa rechtzeitig mitteilen",a.tag,a.abschluss,a.mitteilung[0],a.mitteilung[1],a.mitteilung[2],a.mittel));
            }
            for (seite, zonen) in bereiche.iter_mut().enumerate() {
                let titel = ["Oben", "Unten"][seite];
                if !geteilt && a.seite != titel {
                    continue;
                }
                zonen.push((von, bis));
                let mut grenzen = vec![von, bis];
                for p in &l.stab {
                    for x in [p.ab, p.ende].map(f64::from) {
                        if x > von && x < bis {
                            grenzen.push(x)
                        }
                    }
                }
                grenzen.sort_by(f64::total_cmp);
                grenzen.dedup();
                let mut minimum = f64::INFINITY;
                let mut stelle = String::new();
                for g in grenzen.windows(2) {
                    let mut sum = 0.;
                    let mut phi: f64 = 0.;
                    let mut ids = vec![];
                    let mut limit = sig;
                    for p in &l.stab {
                        let y = if seite == 0 {
                            p.y as f64
                        } else {
                            h - p.y as f64
                        };
                        if y > tiefe
                            || y >= h / 2.
                            || y >= r.t
                            || p.ab as f64 > g[0]
                            || (p.ende as f64) < g[1]
                        {
                            continue;
                        }
                        let v = detail.staebe.get(&p.id).ok_or("Stab fehlt")?;
                        limit = limit.min(positiv(
                            v.lokal
                                .as_ref()
                                .map(|z| &z[0])
                                .unwrap_or(&detail.verbund.sigma),
                        )?);
                        phi = phi.max(p.d as f64);
                        sum += std::f64::consts::PI * (p.d as f64).powi(2) / 4.;
                        ids.push(p.id.as_str());
                    }
                    let soll = kraft / limit;
                    if sum > 0. && eps > 0. && eps * e.n("es")? > limit + 1e-6 {
                        b.fehler(format!("EC2 · {name} · {titel} · {}–{} mm · Stahlspannung aus εZ,II über der belegten Grenze {} MPa",dez(g[0]),dez(g[1]),dez(limit)));
                    }
                    if sum > 0. {
                        let sigma = (kraft / sum).max(eps * e.n("es")?);
                        let sr = if de {
                            sigma * phi / (3.6 * positiv(&a.mittel)?)
                        } else {
                            positiv(&a.sr_at)?
                        };
                        if sr > len {
                            return Err("Rissabstand größer als Trägerlänge. Modell prüfen".into());
                        }
                        let wk = sr * sigma / e.n("es")?;
                        let zeile=format!("EC2 · Erstrissbreite · {name} · {titel} · {}–{} mm · σs {} MPa · Ømax {} mm · sr,max {} mm · wk ≤ {} / {} mm ohne Betonmitwirkung",dez(g[0]),dez(g[1]),dez(sigma),dez(phi),dez(sr),dez(wk),dez(e.n("wk")?));
                        if wk > e.n("wk")? {
                            b.fehler(zeile)
                        } else {
                            b.notiz(zeile)
                        }
                    }
                    let info=format!("{name} · {titel} · {}–{} mm · Randzone {} mm · {} · As {} / erforderlich {} mm² · σs ≤ {} MPa inkl. Verankerungsansatz",dez(g[0]),dez(g[1]),dez(tiefe),if ids.is_empty(){"kein wirksamer Stab".to_string()}else{ids.join(" ")},dez(sum),dez(soll),dez(limit));
                    if sum < soll {
                        b.fehler(format!("EC2 · 7.3.2 · {info}"))
                    }
                    if sum / soll < minimum {
                        minimum = sum / soll;
                        stelle = info;
                    }
                }
                b.notiz(format!("EC2 · 7.3.2 · maßgebend · {stelle}"));
            }
        }
        for (i, z) in bereiche.iter_mut().enumerate() {
            z.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut ende = 0.;
            for &(u, v) in z.iter().chain([(len, len)].iter()) {
                if u > ende {
                    b.fehlt(&format!(
                        "EC2 · Erstriss {} · {}–{} mm nicht belegt",
                        ["oben", "unten"][i],
                        dez(ende),
                        dez(u)
                    ))
                }
                ende = ende.max(v);
            }
        }
        b.fehlt("EC2 · Erstriss · Verteilung über die Zugzone und Vollständigkeit der angesetzten Zwangshüllen fachlich prüfen");
        b.notiz(format!("EC2 · 7.3.2 · Stand {} · Mindestflächen je Einwirkung getrennt · Spannungsgrenze und Verteilung im Zugbereich fachlich belegen",self.stand));
        Ok(())
    }
}
pub(super) const ALT: &str =
    " · 7.3.2 offen · externes Projektminimum ohne Prüfung der Erstrissfälle";
#[cfg(test)]
pub(super) fn altvergleich(archiv: &str, aktuell: &str) {
    assert!(aktuell.contains(ALT));
    if archiv.contains(ALT) {
        assert_eq!(archiv, aktuell)
    } else {
        assert_eq!(archiv, aktuell.replace(ALT, ""))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fall(oben: bool, de: bool) -> Fall {
        let mut a = Fall {
            name: if oben {
                "Abkühlen".into()
            } else {
                "Auflagersenkung".into()
            },
            beleg: "Synthetische Hülle · σs, εZ und Festigkeit ausschließlich Rechentest".into(),
            von: "250".into(),
            bis: "5750".into(),
            seite: if oben { "Oben" } else { "Unten" }.into(),
            art: if oben { INNEN } else { AUSSEN }.into(),
            normal: "0".into(),
            modus: if !de {
                AT
            } else if oben {
                FRUEH
            } else {
                REGEL
            }
            .into(),
            mittel: if oben { "1.8" } else { "2.9" }.into(),
            k_at: if de { "" } else { "1" }.into(),
            sr_at: if de { "" } else { "300" }.into(),
            spannung: "100".into(),
            tiefe: "100".into(),
            dehnung: "0.01".into(),
            ..Default::default()
        };
        if oben && de {
            a.tag = "7".into();
            a.abschluss = "Rechenprobe · gesicherter Abschluss synthetisch angesetzt".into();
            a.mitteilung = [
                "Test Baubeschreibung",
                "Test Ausschreibung",
                "Test Ausführungsunterlage",
            ]
            .map(String::from);
        }
        a
    }
    #[test]
    fn a1_erstriss() {
        let mut a = fall(false, true);
        let r = a.riss(true, 300., 550., 2.9).unwrap();
        assert_eq!(r.ft, 3.);
        assert_eq!(r.act, 82500.);
        assert!((r.m - 45.375).abs() < 1e-8);
        assert!((r.k * r.kc * r.ft * r.act / 100. - 990.).abs() < 1e-7);
        a.normal = "165".into();
        let r = a.riss(true, 300., 550., 2.9).unwrap();
        assert_eq!(r.t, 206.25);
        assert!((r.kc - 0.4 * 7. / 9.).abs() < 1e-8);
        a.seite = BEIDE.into();
        let r = a.riss(true, 300., 550., 2.9).unwrap();
        assert_eq!((r.kc, r.act, r.n), (1., 165000., -495.));
        let mut a = fall(true, true);
        assert_eq!(a.riss(true, 300., 550., 2.9).unwrap().ft, 1.8);
        a.tag = "29".into();
        assert!(a.riss(true, 300., 550., 2.9).is_err());
        a.tag = "7".into();
        a.mitteilung[1].clear();
        assert!(a.riss(true, 300., 550., 2.9).is_err());
        assert!(a.riss(false, 300., 550., 2.9).is_err());
    }
    #[test]
    #[ignore = "Synthetische Langzeitstände unter REBAR_ABGLEICH"]
    fn zwang_austausch() {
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
            let mut s = entwurf::lesen(&dir.join("Langzeit/Bewehrung.json"), &p).unwrap();
            let f = s.fach.feld.as_ref().unwrap();
            let bl = &mut s.blatt;
            bl.index = "4".into();
            let mut profil = bl.profil(f);
            let e = profil.ec2.get_mut(land).unwrap();
            let de = land == "DE";
            e.zwang = Some(Plan {
                quelle: if de {
                    "DIN EN 1992-1-1/NA/A1:2015-12 · 7.3.2 (2) · synthetische Probe"
                } else {
                    "ÖNORM B 1992-1-1:2018 · 7.3.2 · nur synthetische Projektannahmen"
                }
                .into(),
                stand: String::new(),
                faelle: vec![fall(true, de), fall(false, de)],
            });
            let key = hash(e, f, bl);
            e.zwang.as_mut().unwrap().stand = key;
            let z = f.layout(&f.entwurf).unwrap();
            let mut falsch = e.clone();
            falsch.zwang.as_mut().unwrap().faelle[1].von = "0".into();
            let mut b = Bericht::default();
            falsch.pruefen(bl, f, &f.entwurf, &z, &mut b);
            assert!(b.fehler.iter().any(|m| m.contains("Bestätigung")));
            let key = hash(&falsch, f, bl);
            falsch.zwang.as_mut().unwrap().stand = key;
            let mut b = Bericht::default();
            falsch.pruefen(bl, f, &f.entwurf, &z, &mut b);
            assert!(
                b.fehler.iter().any(|m| m.contains("kein wirksamer Stab")),
                "{:?}",
                b.fehler
            );
            bl.profile.insert(crate::norm::schluessel(f), profil);
            let b = bl.bericht(f, &f.entwurf, &z);
            assert!(b.fehler.is_empty(), "{:?}", b.fehler);
            assert_eq!(
                b.vergleich
                    .iter()
                    .filter(|x| x.contains("7.3.2 · maßgebend"))
                    .count(),
                2
            );
            for m in b
                .vergleich
                .iter()
                .filter(|m| m.contains("7.3.2 · maßgebend"))
            {
                println!("{land} · {m}");
            }
            s.notiz="Synthetische Erstrissprobe · Angaben zu Frühabschluss und Mitteilung sind Testwerte. Keine echte Mitteilung oder Freigabe.".into();
            let html = ausgabe::dokument(&p, &s, false, false).unwrap();
            assert!(
                html.contains("7.3.2 · maßgebend") && html.contains("εZ,II") && !html.contains(ALT)
            );
            let ziel = dir.join("Zwang");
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
            assert_eq!(std::fs::read_to_string(plan).unwrap(), html);
        }
    }
}
