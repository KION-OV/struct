//! Werkzeughüllen in Einbaulage. Nur eine trennende Ebene mit
//! ausreichendem Abstand liefert einen positiven Prüfnachweis.
pub mod maschine;
use crate::werk::*;
use serde::{Deserialize, Serialize};
const EPS: f64 = 1e-6;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Werkzeug {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schritt: Option<maschine::Schritt>,
    pub kennung: String,
    pub durchmesser: f64,
    pub ausladung: f64,
    pub halter_d: f64,
    pub halter_l: f64,
    pub anfahrt: f64,
    pub abstand: f64,
    pub zugang: String,
    pub vor_montage: Option<bool>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Befund {
    pub maschine: maschine::Ergebnis,
    pub gruppe: String,
    pub teil: String,
    pub vorgang: String,
    pub ort: V,
    pub weg: Option<(V, V)>,
    pub werkzeug: Option<Werkzeug>,
    pub offen: Vec<String>,
}
impl Befund {
    pub fn text(&self) -> String {
        let status = if self.offen.is_empty() {
            "Hüllprüfung bestanden".into()
        } else {
            format!("Gesperrt · {}", self.offen.join(" / "))
        };
        let nr = self
            .werkzeug
            .as_ref()
            .and_then(|w| w.schritt.as_ref())
            .map_or("Schritt offen".to_string(), |a| {
                format!("{} · Schritt {}", a.aufspannung, a.nummer)
            });
        format!(
            "{} / {} / {nr} / {} · XYZ {:.2?} mm · {status}",
            self.gruppe, self.teil, self.vorgang, self.ort
        )
    }
}
#[derive(Clone)]
enum Form {
    Fahrt {
        a: V,
        b: V,
        radius: f64,
        weg: V,
        versatz: Vec<V>,
    },
    Zylinder(V, V, f64),
    Hull(Vec<V>),
}
impl Form {
    fn rand(&self, d: V) -> V {
        match self {
            Self::Fahrt {
                a,
                b,
                radius,
                weg,
                versatz,
            } => {
                let p = Self::Zylinder(*a, *b, *radius).rand(d);
                let v = *versatz
                    .iter()
                    .max_by(|a, b| dot(**a, d).total_cmp(&dot(**b, d)))
                    .unwrap();
                add(add(p, v), if dot(*weg, d) > 0. { *weg } else { [0.; 3] })
            }
            Self::Zylinder(a, b, r) => {
                let n = unit(sub(*b, *a)).unwrap_or_default();
                let s = dot(n, d);
                let rad = unit(sub(d, mul(n, s))).unwrap_or_default();
                add(if s > 0. { *b } else { *a }, mul(rad, *r))
            }
            Self::Hull(p) => *p
                .iter()
                .max_by(|a, b| dot(**a, d).total_cmp(&dot(**b, d)))
                .unwrap(),
        }
    }
}
fn kasten(t: &Teil, a: V, m: V) -> Form {
    Form::Hull(
        (0..8)
            .map(|i| {
                t.ort(add(
                    a,
                    std::array::from_fn(|k| if i & (1 << k) != 0 { m[k] } else { 0. }),
                ))
            })
            .collect(),
    )
}
// Nächster Punkt zum Ursprung auf Ecken, Kanten und Flächen des Simplex.
fn reduziere(s: &mut Vec<V>) -> V {
    let mut best = s[0];
    let mut basis = vec![best];
    let mut pruefe = |p: V, ids: &[V]| {
        if dot(p, p) < dot(best, best) {
            best = p;
            basis = ids.to_vec();
        }
    };
    for (i, &a) in s.iter().enumerate() {
        pruefe(a, &[a]);
        for (j, &b) in s.iter().enumerate().skip(i + 1) {
            let u = sub(b, a);
            let f = -dot(a, u) / dot(u, u);
            if (0. ..=1.).contains(&f) {
                pruefe(add(a, mul(u, f)), &[a, b]);
            }
            for &c in &s[j + 1..] {
                let v = sub(c, a);
                let n = cross(u, v);
                let den = dot(n, n);
                if den <= 1e-22 {
                    continue;
                }
                let x = dot(cross(v, a), n) / den;
                let y = dot(cross(a, u), n) / den;
                if x >= 0. && y >= 0. && x + y <= 1. {
                    pruefe(mul(n, dot(a, n) / den), &[a, b, c]);
                }
            }
        }
    }
    *s = basis;
    best
}
// GJK-Abstand. Auch bei stagnierender Suche gilt nur die untere
// Schranke der Stützebene. Bei Berührung bleibt die Stelle offen.
fn abstand(a: &Form, b: &Form, soll: f64) -> Result<(), Option<f64>> {
    let mut s = vec![];
    let mut p = [1., 0., 0.];
    for _ in 0..48 {
        let Some(n) = unit(p) else {
            return Err(Some(0.));
        };
        let q = sub(a.rand(mul(n, -1.)), b.rand(n));
        let unten = dot(q, n);
        if unten > EPS && unten + EPS >= soll {
            return Ok(());
        }
        if s.len() == 3 && unten <= 0. {
            // p ist der Lotfuß auf der letzten Dreiecksfläche. Liegt der
            // Ursprung innerhalb des erweiterten Tetraeders, schneiden sich die Hüllen.
            let [a, b, c] = [sub(s[0], q), sub(s[1], q), sub(s[2], q)];
            let det = dot(a, cross(b, c));
            if det.abs() > 1e-14 {
                let x = -dot(q, cross(b, c)) / det;
                let y = -dot(a, cross(q, c)) / det;
                let z = -dot(a, cross(b, q)) / det;
                if x >= 0. && y >= 0. && z >= 0. && x + y + z <= 1. {
                    return Err(Some(0.));
                }
            }
        }
        if !s.is_empty() && norm(p) - unten <= EPS {
            return Err(Some(norm(p)));
        }
        s.push(q);
        p = reduziere(&mut s);
        if norm(p) < EPS {
            return Err(Some(0.));
        }
    }
    Err(None)
}
struct Arbeit<'a> {
    name: String,
    schnitt: Form,
    ort: V,
    w: Option<&'a Werkzeug>,
    loch: Option<&'a Bohrung>,
    abtrag: Option<&'a crate::kontur::Abtrag>,
}
fn arbeiten(t: &Teil) -> Vec<Arbeit<'_>> {
    let mut jobs = vec![];
    for b in &t.bohrungen {
        let a = b_global(t, &b.achse);
        jobs.push(Arbeit {
            name: format!("Bohrung {}", b.id),
            schnitt: Form::Zylinder(a.start, a.ende(), a.durchmesser / 2.),
            ort: a.start,
            w: b.werkzeug.as_ref(),
            loch: Some(b),
            abtrag: None,
        });
    }
    for r in &t.form.abtrag {
        jobs.push(Arbeit {
            name: format!(
                "{} {}",
                if r.schlitz { "Schlitz" } else { "Ausklinkung" },
                r.id
            ),
            schnitt: kasten(t, r.start, r.mass),
            ort: t.ort(r.start),
            w: r.werkzeug.as_ref(),
            loch: None,
            abtrag: Some(r),
        });
    }
    jobs
}
struct Bahn {
    start: V,
    ende: V,
    schneide: Form,
    halter: Form,
}
fn bahn(t: &Teil, j: &Arbeit, w: &Werkzeug) -> Result<Bahn, String> {
    if w.kennung.trim().is_empty()
        || w.vor_montage.is_none()
        || ![
            w.durchmesser,
            w.ausladung,
            w.halter_d,
            w.halter_l,
            w.anfahrt,
            w.abstand,
        ]
        .iter()
        .all(|x| *x > EPS && *x <= 1e6)
    {
        return Err("Werkzeugkennung, Arbeitsphase und positive Maße einschließlich Sicherheitsabstand erforderlich".into());
    }
    let hinten = w.anfahrt + w.ausladung + w.halter_l;
    if let Some(b) = j.loch {
        let a = b_global(t, &b.achse);
        if !a.ok() || (a.durchmesser - w.durchmesser).abs() > EPS {
            return Err("Bohrerdurchmesser und Bohrung prüfen".into());
        }
        let (start, ende) = match w.zugang.as_str() {
            "Start" => (a.start, a.ende()),
            "Ende" if !b.sack => (a.ende(), a.start),
            _ => return Err("Zugang wählen, Sackloch nur ab Start".into()),
        };
        if w.ausladung < a.laenge + w.abstand {
            return Err("Ausladung reicht für Tiefe und Abstand nicht aus".into());
        }
        let n = unit(sub(start, ende)).ok_or("Achse ungültig")?;
        let an = add(start, mul(n, w.anfahrt));
        return Ok(Bahn {
            start: an,
            ende,
            schneide: Form::Zylinder(
                add(start, mul(n, w.anfahrt + w.ausladung)),
                ende,
                w.durchmesser / 2.,
            ),
            halter: Form::Zylinder(
                add(ende, mul(n, w.ausladung)),
                add(start, mul(n, hinten)),
                w.halter_d / 2.,
            ),
        });
    }
    let r = j.abtrag.unwrap();
    let i = ["-X", "+X", "-Y", "+Y", "-Z", "+Z"]
        .iter()
        .position(|x| *x == w.zugang)
        .ok_or("Zugangsfläche wählen")?;
    let k = i / 2;
    let plus = i % 2 == 1;
    let tiefe = r.mass[k];
    if (if plus {
        t.mass[k] - r.start[k] - tiefe
    } else {
        r.start[k]
    })
    .abs()
        > EPS
    {
        return Err("Zugangsfläche ist geschlossen".into());
    }
    if tiefe + w.abstand > w.ausladung || (0..3).any(|l| l != k && r.mass[l] < w.durchmesser) {
        return Err("Werkzeug zu breit oder Ausladung zu kurz".into());
    }
    let flaeche = if plus { t.mass[k] } else { 0. };
    let sign = if plus { 1. } else { -1. };
    let mut start = add(r.start, mul(r.mass, 0.5));
    let mut ende = start;
    start[k] = flaeche + sign * w.anfahrt;
    ende[k] = flaeche - sign * tiefe;
    let huelle = |von: f64, bis: f64, d: f64| {
        let mut a = r.start;
        let mut m = r.mass;
        for l in 0..3 {
            if l != k {
                a[l] -= d / 2.;
                m[l] += d;
            }
        }
        a[k] = flaeche + sign * if plus { von } else { bis };
        m[k] = bis - von;
        kasten(t, a, m)
    };
    Ok(Bahn {
        start: t.ort(start),
        ende: t.ort(ende),
        schneide: huelle(-tiefe, w.anfahrt + w.ausladung, 0.),
        halter: huelle(w.ausladung - tiefe, hinten, w.halter_d - w.durchmesser),
    })
}
fn pruefe(f: &mut Befund, a: &Form, b: &Form, soll: f64, name: &str) {
    if let Err(d) = abstand(a, b, soll) {
        let wert = d.map_or_else(
            || "Trennung nicht nachweisbar".to_string(),
            |d| format!("Abstand {d:.3} mm"),
        );
        f.offen.push(format!("{name} · {wert}, nötig {soll:.3} mm"))
    }
}
impl Projekt {
    pub fn werkzeugpruefung(&self) -> Vec<Befund> {
        // Sicht, Prüftext und Stückliste verwenden dieselbe Geometrie.
        thread_local! {static CACHE:std::cell::RefCell<Option<(Vec<Gruppe>,Vec<Befund>)>>=const{std::cell::RefCell::new(None)};}
        CACHE.with(|c| {
            let mut cache = c.borrow_mut();
            if let Some((g, f)) = &*cache {
                if g == &self.gruppen {
                    return f.clone();
                }
            }
            let f = self.berechnen();
            *cache = Some((self.gruppen.clone(), f.clone()));
            f
        })
    }
    fn berechnen(&self) -> Vec<Befund> {
        let teile: Vec<_> = self
            .gruppen
            .iter()
            .flat_map(|g| {
                g.teile.iter().map(move |t| {
                    (
                        g,
                        t,
                        Form::Hull(
                            t.profil()
                                .into_iter()
                                .flat_map(|q| t.stirn(q))
                                .map(|p| t.ort(p))
                                .collect(),
                        ),
                        t.geometrie(),
                    )
                })
            })
            .collect();
        let mut out = vec![];
        for (g, t, eigen, ok) in &teile {
            let mut jobs = arbeiten(t);
            jobs.sort_by_key(|j| j.w.and_then(|w| w.schritt.as_ref()).map_or(0, |s| s.nummer));
            for (i, j) in jobs.iter().enumerate() {
                let mut f = Befund {
                    maschine: Default::default(),
                    gruppe: g.id.clone(),
                    teil: t.id.clone(),
                    vorgang: j.name.clone(),
                    ort: j.ort,
                    weg: None,
                    werkzeug: j.w.cloned(),
                    offen: vec![],
                };
                if j.loch.is_some_and(|b| !t.bohrbar(b)) {
                    f.offen.push("Bohrweg im Material ungeklärt".into());
                }
                if !*ok {
                    f.offen.push("Einbaulage oder Profil offen".into())
                }
                let soll = j.w.map_or(0., |w| w.abstand);
                for (l, other) in jobs.iter().enumerate() {
                    if i != l {
                        pruefe(
                            &mut f,
                            &j.schnitt,
                            &other.schnitt,
                            soll.max(other.w.map_or(0., |w| w.abstand)),
                            &other.name,
                        );
                    }
                }
                match j
                    .w
                    .ok_or("Werkzeugdaten fehlen".to_string())
                    .and_then(|w| bahn(t, j, w).map(|b| (w, b)))
                {
                    Err(e) => f.offen.push(e),
                    Ok((w, b)) => {
                        f.weg = Some((b.start, b.ende));
                        if let Err(e) = maschine::folge(&jobs, w)
                            .and_then(|_| maschine::pruefen(&mut f, t, j, w, &b, eigen, &teile))
                        {
                            f.offen.push(e)
                        }
                        pruefe(&mut f, &b.halter, eigen, soll, "Halter am eigenen Teil");
                        for (l, other) in jobs.iter().enumerate() {
                            if i != l {
                                pruefe(
                                    &mut f,
                                    &b.schneide,
                                    &other.schnitt,
                                    soll,
                                    &format!("Zugang bei {}", other.name),
                                );
                                pruefe(
                                    &mut f,
                                    &b.halter,
                                    &other.schnitt,
                                    soll,
                                    &format!("Halter bei {}", other.name),
                                );
                            }
                        }
                        if w.vor_montage == Some(false) {
                            for (ng, nt, hull, valid) in &teile {
                                if std::ptr::eq(*t, *nt) {
                                    continue;
                                }
                                let name = format!("{} / {}", ng.id, nt.id);
                                if !*valid {
                                    f.offen.push(format!("{name} · Nachbarlage offen"));
                                    continue;
                                }
                                pruefe(
                                    &mut f,
                                    &b.schneide,
                                    hull,
                                    soll,
                                    &format!("Werkzeug an {name}"),
                                );
                                pruefe(&mut f, &b.halter, hull, soll, &format!("Halter an {name}"));
                            }
                        }
                    }
                }
                out.push(f);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn werkzeug_abstand_und_zugang() {
        let w = Werkzeug {
            schritt: maschine::schritt(2),
            kennung: "F10".into(),
            durchmesser: 10.,
            ausladung: 28.,
            halter_d: 16.,
            halter_l: 30.,
            anfahrt: 10.,
            abstand: 2.,
            zugang: "-Z".into(),
            vor_montage: Some(false),
        };
        let mut t = Teil {
            aufspannungen: vec![maschine::muster()],
            id: "T".into(),
            mass: [120., 100., 60.],
            lage_bestaetigt: true,
            ..Default::default()
        };
        t.form.abtrag.push(crate::kontur::Abtrag {
            werkzeug: Some(w.clone()),
            id: "S".into(),
            schlitz: true,
            start: [0., 20., 0.],
            mass: [80., 12., 20.],
        });
        t.bohrungen.push(Bohrung {
            id: "B".into(),
            achse: Achse {
                start: [40., 38., 0.],
                richtung: [0., 0., 1.],
                laenge: 15.,
                durchmesser: 10.,
            },
            sack: true,
            ..Default::default()
        });
        let mut p = Projekt::default();
        p.gruppen.push(Gruppe {
            id: "K".into(),
            teile: vec![t],
            ..Default::default()
        });
        let f = p.werkzeugpruefung();
        assert!(f[0]
            .offen
            .iter()
            .any(|e| e.contains("Werkzeugdaten fehlen")));
        assert!(f[1].offen.iter().any(|e| e.contains("1.000 mm")), "{f:?}");
        let b = &mut p.gruppen[0].teile[0].bohrungen[0];
        b.werkzeug = Some(Werkzeug {
            schritt: maschine::schritt(1),
            zugang: "Start".into(),
            ..w.clone()
        });
        b.achse.start[1] = 55.;
        assert!(
            p.werkzeugpruefung().iter().all(|f| f.offen.is_empty()),
            "{:?}",
            p.werkzeugpruefung()
        );
        let n = Teil {
            id: "N".into(),
            mass: [50., 25., 10.],
            ursprung: [65., 10., -25.],
            drehung: [0., 0., 90.],
            lage_bestaetigt: true,
            ..Default::default()
        };
        p.gruppen.push(Gruppe {
            id: "Nachbar".into(),
            teile: vec![n],
            ..Default::default()
        });
        assert!(p.werkzeugpruefung()[1]
            .offen
            .iter()
            .any(|e| e.contains("Nachbar / N")));
        p.gruppen[1].teile[0].ursprung[0] = 200.;
        let r = &mut p.gruppen[0].teile[0].form.abtrag[0];
        r.schlitz = false;
        r.werkzeug.as_mut().unwrap().zugang = "+Z".into();
        assert!(p.werkzeugpruefung()[1]
            .offen
            .iter()
            .any(|e| e.contains("geschlossen")));
        p.gruppen[0].teile[0].form.abtrag[0].werkzeug = Some(w);
        let neu: Projekt = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(neu.werkzeugpruefung().iter().all(|f| f.offen.is_empty()));
    }
}
