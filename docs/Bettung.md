# Freie Lastlinien, Wandhöhen und Flächenbettung

## Lasten auf Schalen

1. Unter **Lasten** eine Schale und einen Lastfall angeben und **Streckenlast auf Schale** markieren. Die Endpunkte A und B liegen in der **globalen Mittelfläche** in Metern. Die drei Komponenten der Kraft bei A beziehen sich auf einen Meter Strecke. Lokale Kraftrichtungen beziehen sich auf dieselben Achsen wie bei der Flächenlast.
2. Der Endfaktor multipliziert alle drei Komponenten bei A. Mit 1 bleibt die Last konstant, mit 0 fällt sie linear auf null ab. Negative Endfaktoren erlauben einen Vorzeichenwechsel. Für eine in A verschwindende Last die Endpunkte tauschen.
3. Bei Wandgewichten die physische Unter- und Oberkante eingeben, falls sich die FEM-Wand zu den Plattenmitten verlängert. Das Programm schneidet die Dreiecke an den beiden globalen Z-Werten. Es integriert die Formfunktionen über die Restpolygone. So bleiben die Öffnungen und der Schwerpunkt der Masse erhalten.

Die Lastlinie wird an den Dreiecksrändern geteilt. Auf jedem Teilstück sind Dreiecksformfunktion und Last linear. Das Produkt wird quadratisch exakt integriert. Auf einer gemeinsamen Kante wird nur einmal angesetzt. Die Summe der Kräfte und das erste Moment müssen zur kontinuierlichen Lastverteilung passen. Verläuft die Last durch einen Ausschnitt oder außerhalb der Ebene, bricht STRUCT mit Ortsangabe ab. Eine Linienlast bildet keine steife Verbindung und trifft keine Aussage über den lokalen Lasteinleitungsnachweis. Das Netz um kurze Laststrecken und Randöffnungen verdichten und auf Konvergenz prüfen.

Die Grundlagen zu Nennmaßen, Wichte und nicht tragenden Bauteilen stehen in [EN 1991-1-1, Abschnitte 4 und 5](https://www.niedersachsen.de/download/80784/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37a.pdf#page=142). Fest eingebaute und versetzbare Trennwände getrennt behandeln. Für versetzbare Trennwände die Regeln zu veränderlichen Einwirkungen einschließlich des anwendbaren nationalen Anhangs prüfen.

## Bodenplatte

Unter **Bauteile** die horizontale Tragschale wählen und **Vertikale Flächenbettung** aktivieren. Anzugeben sind der projektspezifische Bettungsmodul in MN/m³ und seine Herleitung. Eine horizontale Lagerung gegen Verschieben und Verdrehen im Grundriss bleibt erforderlich. Für dieselben Knoten keine weiteren vertikalen Lager oder Federn ansetzen.

Pro Dreieck erhalten die drei Eckknoten je ein Drittel der Fläche. Öffnungen tragen nichts bei. Der vertikale Federwert des Knotens in kN/m ist die Summe seiner Anteile in m² mal dem tausendfachen Bettungsmodul. Das lineare Modell nimmt auch Zug auf. Bei einer abhebenden Platte **Abheben zulassen** wählen und die Lastschritte im Rechenlauf aktivieren. Einseitiger Kontakt kann die Stabilität des Gesamtsystems ändern. Für einzelne abhebende Lastfälle die zulässige Lastgeschichte und die gleichzeitigen ständigen Einwirkungen prüfen.

`plateBedding` enthält die Knoten und Flächenanteile, Grenzwerte, Extremwerte und zugehörigen Knoten, Reaktionssumme und anteilige Druck- und Zugflächen. Der Sohldruck in kPa ist die positive vertikale Auflagerreaktion in kN geteilt durch die Knotenfläche. Die Setzung wird nach unten positiv in mm angegeben. Der charakteristische und der quasi-ständige Gebrauchszustand haben getrennte optionale Projektgrenzen. Im Test beträgt die Setzung einer gleichmäßig belasteten Platte mit 8 kPa und 10 MN/m³ genau 0,8 mm.

Die örtlichen Federwerte sind eine Modellannahme. Ein Bettungsmodul hängt unter anderem von Geometrie, Baugrund und Belastung ab. Das [Beispiel eines Baugrundgutachtens](https://www.lindenberg.de/fileadmin/Dokumente/Bauen_Wohnen/Bauleitpl%C3%A4ne/05_Webseite_Einsichtnahme_20241118_DOK_5_Baugrunderkundung.pdf#page=13) und die [Untersuchung an der RWTH Aachen](https://publications.rwth-aachen.de/record/50203/files/Ulke_Bernd.pdf#page=50) geben den fachlichen Zusammenhang. Setzungsmulde, Kopplung benachbarter Gründungen, Schichten, Konsolidation, Grundbruch, Bauzustände, Grundwasser und die Bemessung der Platte sind projektbezogen zu untersuchen. Ohne entsprechende Nachweise gibt es keine Freigabe.
