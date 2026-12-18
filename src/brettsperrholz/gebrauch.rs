//! Durchbiegung des schubnachgiebigen Gesamtmodells gegen die jeweilige
//! Lagersehne. Ständige Verformungen über die zugehörige Laststellung.
use super::*;
use crate::fem::Fall as Zustand;
use netz::Feld;
pub(super) fn zugehoerig<'a>(f: &Fall, n: &Ansatz, faelle: &'a [Fall]) -> R<Option<&'a Fall>> {
    let mut ziel = BTreeMap::new();
    for (name, &faktor) in &f.factors {
        if faktor == 0. {
            continue;
        }
        let a = n.aktionen.get(name).ok_or("Unbekannte GZG-Einwirkung.")?;
        let p = match a.art {
            Art::G => 1.,
            Art::Q => a.psi.ok_or("ψ2 für Kriechverformung fehlt.")?[2],
            _ => return Err("Sonderlast in Gebrauchskombination.".into()),
        };
        if p != 0. {
            ziel.insert(name.clone(), p);
        }
    }
    if ziel.is_empty() {
        return Ok(None);
    }
    faelle
        .iter()
        .find(|t| t.kind == "SLS_QP" && t.factors == ziel)
        .map(Some)
        .ok_or_else(|| format!("{} · Quasi-ständige Laststellung fehlt.", f.case))
}
#[derive(Clone, Copy, Debug, Serialize)]
struct Bezug {
    knoten: [usize; 2],
    faktor: f64,
}
impl Bezug {
    fn wert(&self, u: &Zustand, z: Punkt) -> f64 {
        let [a, b] = self.knoten.map(|i| dot(u.u[i], z));
        a + (b - a) * self.faktor
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
struct Messpunkt {
    knoten: usize,
    xy_m: [f64; 2],
    lager: [Bezug; 2],
    ort: f64,
}
#[derive(Clone, Debug)]
struct Linie {
    knoten: Vec<usize>,
    direkt: bool,
}
impl Linie {
    fn neu(f: &Feld, q: &Schnitt, j: usize, s: f64) -> R<Self> {
        let mut knoten = f
            .knoten_m
            .iter()
            .filter(|(_, xy)| nah(xy[j], s))
            .map(|(&i, _)| i)
            .collect::<Vec<_>>();
        let t = 1 - j;
        knoten.sort_by(|i, k| f.knoten_m[i][t].total_cmp(&f.knoten_m[k][t]));
        if knoten.len() < 2
            || !nah(f.knoten_m[&knoten[0]][t], 0.)
            || !nah(f.knoten_m[&knoten[knoten.len() - 1]][t], q.mass_m[t])
            || knoten
                .windows(2)
                .any(|p| !f.kante(p[0], p[1]) || f.knoten_m[&p[1]][t] <= f.knoten_m[&p[0]][t] + EPS)
        {
            return Err(format!("Bei {} = {s:.3} m fehlt eine durchgehende FEM-Knotenreihe. Schrägränder, Öffnungen oder Feldgrenzen prüfen.",["x","y"][j]));
        }
        let direkt = knoten.iter().all(|i| f.gehalten.contains(i));
        Ok(Self { knoten, direkt })
    }
    fn punkt(&self, f: &Feld, t: usize, x: f64) -> Bezug {
        let b = self
            .knoten
            .partition_point(|i| f.knoten_m[i][t] < x)
            .clamp(1, self.knoten.len() - 1);
        let knoten = [self.knoten[b - 1], self.knoten[b]];
        let [a, b] = knoten.map(|i| f.knoten_m[&i][t]);
        Bezug {
            knoten,
            faktor: ((x - a) / (b - a)).clamp(0., 1.),
        }
    }
}
#[derive(Clone, Debug)]
pub(super) struct Sehne {
    achse: usize,
    von_bis_m: [f64; 2],
    messpunkte: Vec<Messpunkt>,
    direkt: [bool; 2],
}
pub(super) fn sehnen(
    f: &Feld,
    q: &Schnitt,
    p: &Platte,
    offen: &mut BTreeSet<String>,
) -> R<Vec<Sehne>> {
    let mut aus = vec![];
    for j in 0..2 {
        if p.gzg.zwischenauflager_m[j].len() > 64 {
            return Err("Höchstens 64 Zwischenlinien je Richtung.".into());
        }
        let mut werte = vec![0.];
        werte.extend_from_slice(&p.gzg.zwischenauflager_m[j]);
        werte.push(q.mass_m[j]);
        let name = ["x", "y"][j];
        for w in werte.windows(2) {
            let mut achsen = Vec::new();
            for &x in w {
                match Linie::neu(f, q, j, x) {
                    Ok(a) => achsen.push(a),
                    Err(e) => {
                        if x > EPS && x < q.mass_m[j] - EPS {
                            return Err(e);
                        }
                        offen.insert(format!(
                            "GZG {name} · {e} Keine Verhältnisprüfung dieser Spannweite."
                        ));
                    }
                }
            }
            if achsen.len() != 2 {
                continue;
            }
            let direkt = [achsen[0].direkt, achsen[1].direkt];
            if direkt != [true; 2] {
                offen.insert(format!("GZG {name} · Mindestens eine Bezugslinie ist nicht unmittelbar in Normalenrichtung gehalten. Die relative Verschiebung beschreibt eine Randsehne. Tragende Unterzüge, Randverformungen und tatsächliche Spannweiten gesondert beurteilen."));
            }
            let mut messpunkte = vec![];
            for (&i, &xy) in &f.knoten_m {
                if xy[j] <= w[0] + EPS || xy[j] >= w[1] - EPS {
                    continue;
                }
                let lager = [0, 1].map(|r| achsen[r].punkt(f, 1 - j, xy[1 - j]));
                messpunkte.push(Messpunkt {
                    knoten: i,
                    xy_m: xy,
                    lager,
                    ort: (xy[j] - w[0]) / (w[1] - w[0]),
                });
            }
            if messpunkte.is_empty() {
                offen.insert(format!("GZG {name} · Keine inneren Knoten zwischen {:.3} und {:.3} m. Netz verfeinern.",w[0],w[1]));
                continue;
            }
            let stationen = messpunkte
                .iter()
                .map(|z| (z.xy_m[j] * 1e6).round() as i64)
                .collect::<BTreeSet<_>>();
            if stationen.len() < 3 {
                offen.insert(format!("GZG {name} · Weniger als drei innere Messquerschnitte. Feinere Teilung und Konvergenzkontrolle erforderlich."));
            }
            if messpunkte.iter().any(|z| {
                f.gehalten.contains(&z.knoten)
                    && z.xy_m[1 - j] > EPS
                    && z.xy_m[1 - j] < q.mass_m[1 - j] - EPS
            }) {
                offen.insert(format!("GZG {name} · Zusätzliche Innenlager. Bezugslinien und lokale Feldlängen prüfen."));
            }
            aus.push(Sehne {
                achse: j,
                von_bis_m: [w[0], w[1]],
                messpunkte,
                direkt,
            });
        }
    }
    Ok(aus)
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Durchbiegung {
    messung: Option<Messpunkt>,
    knoten_mm: f64,
    bezug_mm: f64,
    anfang_mm: f64,
    quasi_mm: f64,
    kriechen_mm: f64,
    wert_mm: f64,
    grenze_mm: f64,
    eta: f64,
}
#[derive(Serialize)]
pub(super) struct LinieGzg {
    achse: usize,
    von_bis_m: [f64; 2],
    anzahl: usize,
    direkte_lager: [bool; 2],
    werte: [Durchbiegung; 3],
}
#[derive(Serialize)]
pub(super) struct Gzg {
    quasi: Option<String>,
    kdef: f64,
    netzspitze_mm: [f64; 3],
    felder: Vec<LinieGzg>,
    pub eta: Option<f64>,
    pub massgebend: String,
}
impl tragwerk::Modell<'_> {
    pub fn gzg(&self, sehnen: &[Sehne], f: &Zustand, qp: Option<(&Fall, &Zustand)>) -> R<Gzg> {
        let n = self.feld.achsen_holz[2];
        let k = self.national.kdef;
        let mut out = Gzg {
            quasi: qp.map(|(v, _)| v.case.clone()),
            kdef: k,
            netzspitze_mm: [0.; 3],
            felder: vec![],
            eta: None,
            massgebend: String::new(),
        };
        for &i in self.feld.knoten_m.keys() {
            let inst = dot(f.u[i], n);
            let quasi = qp.map_or(0., |(_, y)| dot(y.u[i], n));
            for (p, w) in out
                .netzspitze_mm
                .iter_mut()
                .zip([inst, quasi, inst + k * quasi])
            {
                if w.abs() > p.abs() {
                    *p = w;
                }
            }
        }
        for a in sehnen {
            let j = a.achse;
            let l = 1000. * (a.von_bis_m[1] - a.von_bis_m[0]);
            let mut z = LinieGzg {
                achse: j,
                von_bis_m: a.von_bis_m,
                anzahl: a.messpunkte.len(),
                direkte_lager: a.direkt,
                werte: Default::default(),
            };
            for x in &a.messpunkte {
                let abstand = |f: &Zustand| {
                    let [u, v] = x.lager.map(|b| b.wert(f, n));
                    let knoten = dot(f.u[x.knoten], n);
                    let bezug = u + (v - u) * x.ort;
                    (knoten, bezug, knoten - bezug)
                };
                let (kn, bezug, wi) = abstand(f);
                let wq = qp.map_or(0., |(_, y)| abstand(y).2);
                let wk = k * wq;
                let ende = wi + wk;
                let netto = match self.p.gzg.netto {
                    Netto::Quasi => wq + wk,
                    Netto::Charakteristisch => ende,
                    Netto::Offen => return Err("Nettoansatz fehlt.".into()),
                };
                for (r, wert) in [wi, ende, netto].into_iter().enumerate() {
                    let grenze = l / self.p.gzg.l_durch_n[j][r];
                    let eta = wert.abs() / grenze;
                    if !eta.is_finite() {
                        return Err("Ungültige Verformungsgrenze.".into());
                    }
                    if z.werte[r].messung.is_none() || eta > z.werte[r].eta {
                        z.werte[r] = Durchbiegung {
                            messung: Some(*x),
                            knoten_mm: kn,
                            bezug_mm: bezug,
                            anfang_mm: wi,
                            quasi_mm: wq,
                            kriechen_mm: wk,
                            wert_mm: wert,
                            grenze_mm: grenze,
                            eta,
                        };
                    }
                    if out.eta.is_none_or(|v| v < eta) {
                        out.eta = Some(eta);
                        out.massgebend = format!(
                            "{} · {} · Knoten {}",
                            ["x", "y"][j],
                            ["Anfang", "Ende", "Netto"][r],
                            x.knoten
                        );
                    }
                }
            }
            out.felder.push(z);
        }
        Ok(out)
    }
}
