# Holztafelwände in STRUCT

Die Berechnung verbindet eine lotrechte, aussteifende Wand des linearen Gesamtmodells mit dem Lastabtrag ihrer einzelnen Holztafeln. Für jede Kombination bleiben die tatsächlichen Membrankräfte, die daraus berechneten Knotenkräfte sowie die Beiträge von Rahmen, Beplankung und Verankerung nachvollziehbar. Ausgewertet werden in der Wandebene wirkende horizontale Kopfkräfte und gleichzeitig wirkende vertikale Lasten.

## Vom PLAN-Modell zum Nachweis

1. Die tragende Wand aus PLAN in STRUCT übernehmen. Die Geometrie, das Geschoss, die Öffnungen und die örtliche Orientierung kontrollieren. Auch eine als Schale angelegte lokale Wand ist möglich.
2. Die Schale mit wirksamer Ersatzsteifigkeit einschließlich Verbindungen modellieren. Die dichteste Verbindung oder der E-Modul eines einzelnen Ständers beschreibt die Wandsteifigkeit nur unzureichend. Am Wandkopf ist ein lastverteilender Sammler, am Fuß eine tragfähige und ausreichend steife Unterkonstruktion erforderlich.
3. Lasten und Einwirkungsdauern einschließlich der entgegengesetzten Laststellungen zuordnen. Alternative Windrichtungen innerhalb einer gemeinsamen Aktion als **Alternativ** definieren. Die lineare Gebäude-FEM bestätigen und rechnen.
4. Unter **Holztafelwände** Land, Geltung, Lastdauer, Nutzungsklasse und Holzkennwerte prüfen. Alle Ständer und horizontalen Rippen verwenden denselben belegten Holzwerkstoff. Der Eingabeumfang umfasst trocken eingebautes Nadelvollholz und Brettschichtholz in Nutzungsklasse 1 oder 2.
5. Die geschlossenen Bereiche links und rechts von Öffnungen in real ausgeführte Vollhöhenplatten aufteilen. Jede Tafel besitzt eigene Randständer und eigene Endverankerungen. Die Koordinaten der Wand und ihrer Tafelkanten gelten in Metern. Die Zwischenständer werden in Millimetern ab der linken Kante der jeweiligen Tafel eingegeben. Abmessungen von Platten, Rippen, Befestigern und Abständen sind ebenfalls Millimeterwerte.
6. Rähm, Schwelle, Ständer, Vorholz, Befestigung, einzelne Endanschlüsse und Schubwinkel vollständig belegen. Die Eingaben zum wirksamen Nettoanteil müssen die verwendeten Flächen, Flächenträgheits- und Widerstandsmomente abdecken. Die Knicklängen beider Achsen beziehen sich auf die tatsächlichen Halterungen. Die Gurte müssen gegen seitliches Kippen gehalten sein.
7. Eingaben an den bestätigten Rechenstand binden. Die Ansicht zeigt die gewählte Seite aus Sicht der lokalen Wandebene. Orange kennzeichnet Zug und Blau Druck. Die Vorzeichen beziehen sich auf die lokale x-Achse, die sich als globales Z-Kreuzprodukt mit der Schalennormalen ergibt. Positives H zieht am linken Rand. Das Vorzeichen einer PLAN-Achse ist daher stets zu kontrollieren.
8. Die Verformung der Ersatzschale mit dem diskreten Tafelmodell vergleichen. Eine zu große Abweichung oder zu stark unterschiedliche Kopfverschiebungen erfordern eine Überarbeitung der Steifigkeit oder der Lastverteilung im Gesamtmodell. Anschließend die FEM neu rechnen und die Fachangaben erneut bestätigen.

## Geometrie und Lasten

Die Auswertung verwendet die Dreiecksschalen der zugeordneten Wand. Die Basis wird auf die lokale Horizontale x und die Vertikale z gedreht. Wandebene, Schalendicke, Nettowandfläche, Dreiecke und Öffnungsringe werden mit derselben Geometrieauswertung geprüft wie im Modul Betonwand.

Die Projektion aller waagerechten und senkrechten Öffnungskanten unterteilt die Wand in Intervalle. Zur Aussteifung sind ausschließlich Abschnitte mit ununterbrochenem Material vom Fuß bis zum Kopf zulässig. Das erfasst auch Türen als Einzüge der Außenkontur. Die mögliche deutsche Erleichterung für kleine Aussparungen wird nicht verwendet. Zusätzliche Aussparungen können Intervalle weiter einschränken und müssen bei Bedarf im Tragwerksmodell nachgeführt werden. Durch eine Öffnung laufende Tafeln, überlappende Felder, Plattenstöße innerhalb einer Tafel oder ein unterbrochener Sammler sperren den Ansatz. Die örtlichen Stürze, Brüstungen und Laibungen bleiben gesondert nachzuweisen.

Für jedes Membrandreieck mit Fläche A und Formfunktion Nᵢ berechnet STRUCT die konsistenten Knotenkräfte

    Hᵢ = A (Nᵢ,x nₓ + Nᵢ,z nₓz)
    Zᵢ = A (Nᵢ,x nₓz + Nᵢ,z nᵥ).

Hier ist nᵥ die vertikale Membrankraft. Die Kräfte aller Elemente derselben Wand werden am gemeinsamen Knoten addiert. Die Rechnung kontrolliert die Membrankräfte aus den Verschiebungen und dem Schalenmaterial sowie die Linearkombination aus den Grundlastfällen. Oberhalb der Fußlinie ergeben sich für die Wandbreite B

    H = Σ Hᵢ
    N = Σ Zᵢ
    M = Σ [(xᵢ − B/2) Zᵢ − zᵢ Hᵢ].

Die Summe mit den Kräften und Momenten an der Fußlinie muss im Gleichgewicht liegen. Die Übertragung in die einzelnen Ständer und Endanschlüsse wird nochmals auf Gleichgewicht geprüft. Horizontale Zwischenlasten außerhalb der Kopflinie erfordern ein weitergehendes Modell. Plattenbiegung und Beanspruchungen aus der Wandebene werden als zusätzliche Aufgabe ausgewiesen.

Vertikale Knotenkräfte werden über die tatsächlichen Nachbarachsen der Ständer nach Hebelarmen verteilt. Das Lastmodell verwendet statisch bestimmte Abschnitte mit Endüberständen. Vertikale Zwischenlasten werden zusätzlich für die Prüfung des Rähms auf Kopfhöhe angesetzt. Die Beurteilung einer Durchlaufwirkung, von Setzungen und exzentrischen Anschlüssen bleibt Aufgabe der Tragwerksplanung. Die verringerte Zahl der Ständer neben Öffnungen geht direkt in die Stützweiten und in Biegung und Querkraft des Sammlers ein. Seine horizontale Normalkraft ist die Differenz zwischen der Summe eingeleiteter Knotenkräfte und dem entlang der Tafeln abgegebenen Schub.

## Tafeltragfähigkeit

Maßgebend ist [EN 1995-1-1, Verfahren A in 9.2.4.2](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=128). Beplankte Felder haben mindestens h/4 Breite. Für jede Seite gelten die Beziehungen

    cᵢ = min(1, 2 bᵢ/h)
    Fᵢ,v,Rd = Ff,Rd bᵢ cᵢ / s.

Die Erhöhung der Befestigertragfähigkeit um 20 % sowie günstige Seilwirkung entfallen. Identische Seiten werden vollständig addiert. Bei unterschiedlichen Seiten zählt zusätzlich zur stärkeren die halbe Tragfähigkeit der schwächeren Seite, bei belegter Ähnlichkeit der Verschiebungsmoduln höchstens 75 %. Außerdem muss jede Seite ihren nach Steifigkeit ermittelten Lastanteil tragen. Eine automatische plastische Umlagerung zwischen unterschiedlich steifen Tafeln findet nicht statt.

Bei runden glattschaftigen Drahtnägeln wird das Fließmoment aus der Drahtzugfestigkeit ermittelt. Profilnägel erfordern den belegten charakteristischen Momentenwert. Die Berechnung ermittelt die Lochleibung von Holz und Holzwerkstoff sowie alle sechs einschnittigen [Johansen-Modi aus Gleichung (8.6)](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=89). Ein kleinerer angesetzter Produktwiderstand begrenzt das Ergebnis. Der Verschiebungsmodul stammt wahlweise aus dem Produktbeleg oder aus [Tabelle 7.1](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=83) mit geometrisch gemittelter Rohdichte. Schrauben erfordern projektbezogene Werte aus einer für diese Verbindung geeigneten ETA, einschließlich der Reihenwirkung, Mindestabstände und gültigen Eindringtiefe.

Die Randreihen werden mit konstantem Abstand und je einem gemeinsamen Befestiger an jeder Ecke angeordnet. Die Achsen liegen symmetrisch. Der eingegebene Randabstand gibt das Mindestmaß vor. Die tatsächlichen Achsabstände zu den Plattenkanten sind im Bericht vermerkt. Nur bündige Köpfe sind zugelassen. Bei vorgebohrten Verbindungen oder Durchmessern über 6 mm müssen die wirksamen Nettoanteile der Hölzer die Schwächung berücksichtigen. Holzende, Holzrand und Plattenrand sind getrennte Größen. Für Nagelreihen wird ein Mindestabstand von 14 d angesetzt, um eine unverminderte Anrechnung einer engeren Reihe auszuschließen. Bei nicht vorgebohrten Hölzern gilt die strengere Dickenbedingung nach (8.19). Gegenüberliegende Befestiger dürfen sich im Modell nicht überschneiden. Der [Abschnitt 10.8.2](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=142) begrenzt die Abstände am Umfang für Nägel auf 150 mm und für Schrauben auf 200 mm. An Zwischenständern gelten höchstens der doppelte Randabstand und 300 mm. Weitere nationale und produktbezogene Grenzen werden zusätzlich geprüft.

Der lichte Ständerabstand darf in diesem Verfahren 100 Plattendicken nicht überschreiten. Bei den Beplankungen werden sowohl die Schubspannung aus der jeweiligen Last als auch der Schubfluss beim Erreichen der Befestigertragfähigkeit kontrolliert.

## Deutschland

Der [deutsche Nationale Anhang zu 9.2.4](https://www.niedersachsen.de/download/140011/Nds._MBl._Nr._3_2019_vom_24.01.2019_AB_4-Teil_1.pdf#page=99) legt Verfahren A fest. Der Schubspannungsnachweis der Platte verwendet nach (NA.138) den Schubfluss bei Erreichen der Tragfähigkeit eines einzelnen Befestigers. Die ansetzbare Festigkeit wird auf die geringste Zugfestigkeit der Platte begrenzt. Bei einseitiger Beplankung gilt im vereinfachten Nachweis der Faktor 0,33 und bei beidseitiger 0,50. Die Beulabminderung ist min(1, 35 t/bnet). Deshalb kann eine engere Nagelung die Anforderung an die Platte erhöhen.

Bei einer vertikalen Drucklast wird die Ersatzkraft aus Schiefstellung nach (NA.139) in beiden Richtungen aufgebracht. Als vorsichtige Fortführung auf einzelne Knotenkräfte wird die Summe der nach unten gerichteten Kräfte oberhalb der Fußlinie durch 70 geteilt. Die Kraft greift in der Mitte der oberen Sammellinie an. Die Verformungsgrenze beträgt h/100. Auf die Befreiung aus (NA.18) und die Erhöhung der Schwellentragfähigkeit aus (NA.21) wird verzichtet.

Für Holz, Holzwerkstoff und stiftförmige Befestigung gilt in den behandelten ständigen und vorübergehenden Situationen γM = 1,3 nach [Tabelle NA.2](https://www.niedersachsen.de/download/140011/Nds._MBl._Nr._3_2019_vom_24.01.2019_AB_4-Teil_1.pdf#page=32). Für die Schubbemessung der Gurte werden kcr = min(1, 2,0/fv,k) bei Nadelvollholz und min(1, 2,5/fv,k) bei Brettschichtholz angesetzt. [NCI zu den Nagelverbindungen](https://www.niedersachsen.de/download/140011/Nds._MBl._Nr._3_2019_vom_24.01.2019_AB_4-Teil_1.pdf#page=82) ergänzt die Abstände und Vorbohrregeln. Für die hier betrachteten Platten werden vorsorglich 40 d am Umfang und bis 80 d an Zwischenständern angesetzt. Der deutsche Ansatz setzt bei OSB mindestens 8 mm und bei Sperrholz 6 mm Dicke voraus.

## Österreich

[Austrian Standards führt die ÖNORM EN 1995-1-1 vom 1. Juni 2019](https://www.austrian-standards.at/de/shop/onorm-en-1995-1-1-2019-06-01~p2476193) und die [ÖNORM B 1995-1-1 vom 15. August 2023](https://www.austrian-standards.at/de/shop/onorm-b-1995-1-1-2023-08-15~p2670782). Der nationale Volltext von 2023 lag zur inhaltlichen Verifikation nicht vor. Die [österreichische Fachpublikation des IHBV zu Aussteifungssystemen, Seite 13](https://www.ihbv.at/wp-content/uploads/2021/10/IHBV_HK_Aussteifungssysteme_web.pdf#page=13) erläutert den früheren Stand mit 1/70 und h/100. Das ist eine Vergleichsgrundlage für den damaligen Stand.

In STRUCT erfordert Österreich daher eine gesonderte belegte Bestätigung von Verfahren A, Schiefstellung, Verschiebungsgrenze, γM für Holz, Platte und Befestigung, kcr, Beulgrenze, Schubabminderung, Befestigerabständen sowie kmod und kdef des Holzes und jeder beteiligten Platte. Belegt werden muss auch die Eignung des angesetzten Plattenmodells, das die Schubfestigkeit durch die Zugfestigkeit begrenzt und den Schubfluss bei voller Auslastung der Befestiger prüft. Abweichende Nachweisverfahren sind gesondert zu behandeln. Die deutsche Auswahl des Windmittelwerts ist für Österreich gesperrt. Der Bericht hält die Prüfung der nationalen Geltung offen.

## Gleichgewicht, Haltekräfte und Rahmen

Die beiden Endständer jeder Tafel benötigen getrennte belegte Anschlüsse. Zum Kräftepaar aus (9.23) mit der Breite b wird die tatsächlich erforderliche Kraft Hᵢ h/l mit dem tatsächlichen Hebelarm l zwischen den Ständerachsen ausgewiesen. Für die Bemessung wird der Achsabstand verwendet. Die linke Seite erhält diesen Anteil mit positivem, die rechte mit negativem Vorzeichen. Bei Richtungswechsel tauschen Zug- und Druckseite. Die jeweilige vertikale Knotenlast bleibt erhalten.

Optional wird auf eine Entlastung des Zugankers durch günstige Auflast verzichtet. Ohne EQU-Kombinationen ist eine Gutschrift der Auflast gesperrt. Bei erforderlicher Zwischenverankerung ist der Widerstand pro Zwischenständer anzugeben. Schubwinkel erhalten getrennte Widerstände für beide Lastrichtungen und eine gemeinsame Steifigkeit je Bauteil. Die Eingaben müssen Gruppenwirkung, Verbindung zum Untergrund, Randabstände und mögliche Schwächungen abdecken. Die Rechnung setzt getrennte Kraftwege für Zuganker und Schubwinkel voraus.

Für die Ständer werden Zug, Druck und Biegeknicken in beiden Achsen nach [EC5 6.3.2](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=71) mit dem 5-%-Quantil des Elastizitätsmoduls geprüft. Der Druck quer zur Faser an Rähm und Schwelle wird nach 6.1.5 auf der tatsächlichen Kontaktfläche mit kc,90 = 1 behandelt. Unterbau, Kopfeinleitung und Schubfugen erhalten eigene Widerstandsprüfungen. Für Rähm und Schwelle wird die Längskraft vorsichtig für beide Vorzeichen mit gegebenenfalls gleichzeitigem Biegemoment kombiniert. Der Querkraftnachweis bezieht sich auf den Rechteckquerschnitt. Vorausgesetzt sind eine durchgehend unterstützte Schwelle sowie der nachgewiesene seitliche Halt der horizontalen Rippen.

## Steifigkeit und Verformung

Die Nachgiebigkeitsansätze folgen [IHBV, Aussteifungssysteme, Abschnitt III.2, Seiten 72 bis 77](https://www.ihbv.at/wp-content/uploads/2021/10/IHBV_HK_Aussteifungssysteme_web.pdf#page=72). Das Fachmodell unterscheidet sechs Verformungsanteile. Sie stehen im Bericht in der Reihenfolge Befestigung, Rippen, Zuganker, Schubwinkel, Schwelle und Scheibenschub. Für eine einzelne Seite der Tafel folgt in N und mm

    Cᵢ = 2 sᵢ (b + h)/(Kser,ᵢ b²) + h/(Gᵢ tᵢ b)
    Kᵢ = 1/Cᵢ
    Anteilᵢ = Kᵢ / Σ Kⱼ.

Beide Seiten teilen die horizontale Verschiebung. Die Verbindung und die Platte liegen je Seite mechanisch in Reihe. Die äquivalenten Beiträge der Verbindung und der Platte werden über die Verformungsenergie mit dem Quadrat des jeweiligen Lastanteils berechnet. Die Zugankernachgiebigkeit beträgt (h/l)²/Kser,A. Für die Schubwinkel gilt 1/(n Kser,V). Auch die Rippenlängsdehnung und Schwellenpressung berücksichtigen den wirklichen Abstand der Randständer. Beim Rähm und der Schwelle wird der Mittelwert ihrer reziproken wirksamen Querschnittsflächen verwendet. Das sind Anpassungen des Ingenieurmodells an die tatsächlichen Achsen und Querschnitte.

Die Addition der sechs Nachgiebigkeiten liefert den Kehrwert der Tafelsteifigkeit. Ein steifer Sammler erzwingt die gemeinsame Verschiebung u = H/Σ K. Somit trägt jede Tafel Hᵢ = Kᵢ u. Unterschiedliche Steifigkeiten der Endverankerungen führen zu getrennten Rechengängen je Lastrichtung. Es gibt keine automatische Änderung der Schale im Gesamtmodell.

Für den Gebrauchszustand wird zwischen Anfangs- und Endsteifigkeit unterschieden. Im Endzustand werden die Einzelanteile mit 1 + kdef multipliziert. Für die Plattenbefestigung gilt nach [EC5 2.3.2.2](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=53) kdef,Verbindung = 2 √(kdef,Holz kdef,Platte). Die Anker und Winkel benötigen eigene Angaben. Im Tragfähigkeitsmodell werden die Materialsteifigkeiten durch den jeweiligen γM geteilt. Für Anschlüsse wird vorsorglich 2 Kser/(3 γM) verwendet. Die sechs Beiträge sind in den Nachweisdaten getrennt sichtbar.

Die Endverschiebung verwendet die größere Anfangsverschiebung aus Tafelrechnung und FEM sowie als obere Schranke den größten Betrag des zusätzlichen Kriechanteils aus den quasi-ständigen Kombinationen. Die zugehörigen Kombinationen stehen getrennt im Bericht. Die Lotverformung des Rähms wird aus der größten Krümmung und größten Schubverzerrung zur Auflagersehne begrenzt. Für den Überstand ist auch die mögliche Stützdrehung enthalten. Bei relevanten Steifigkeitsänderungen und Lastumlagerungen im Gebäude ist das Gesamtmodell für die entsprechenden Zeitpunkte zusätzlich zu untersuchen.

## Gegenläufige Einwirkungen und Auswertung

Die eigenen Windrichtungen bleiben eigenständige Kombinationen. Eine bloße Vorzeichenumkehr einer einseitig gerechneten Hülle würde die gleichzeitigen Vertikalkräfte und Anschlusssteifigkeiten verfälschen. Bei lang oder mittel andauernden, wechselnden horizontalen Beanspruchungen wird zusätzlich zu den einzelnen STR-Kombinationen eine Variante nach [EC5 8.1.5](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=89) gebildet. Die jeweilige Richtung wird um die Hälfte der größten entgegengesetzten horizontalen Knotenkräfte aus dem Gegenfall verstärkt. Dessen vertikale Kräfte werden nicht übertragen. Für die Anschlussprüfung wird die ungünstigere der beiden Einwirkungsdauern berücksichtigt. Das ist ein konservativer Zusatzvergleich für den horizontalen Lastpfad. Weitere lokale Wechselbeanspruchungen und Ermüdung sind gesondert zu untersuchen.

Die Kraftfaktoren stammen aus dem bestätigten Lauf. Die kürzeste tatsächlich mitwirkende Lastdauer bestimmt den Modifikationsbeiwert nach [Tabelle 3.1 und Abschnitt 3.1.3](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=56). Bei unterschiedlichen Materialien wird für den Befestiger das geometrische Mittel verwendet. In Deutschland lässt sich für Wind ausdrücklich der Mittelwert aus kurz und sehr kurz auswählen.

Die Eingaben stehen im Entwurf unter `holztafel`. Der Ergebnisbericht verwendet `timberWallDesign` und das Schema `kionov.timber-wall/1`. Wand-ID, ursprüngliche Bauteil-ID, Geschoss, Revisionsstand, Schalennetz, Dreieckskräfte, verfügbare Vollhöhenbereiche, Lastkombinationen, Prüfergebnisse und Belege bleiben nachvollziehbar. Bei einem PLAN-Projekt kommt der Projekt- und Modellbezug mit dem Prüfsummenstand hinzu. Änderungen an Eingaben oder Rechenstand entwerten die Fachbestätigung. `blocked` erklärt eine Rechensperre. `open` benennt fehlende Zusatzprüfungen und `exceeded` überschrittene Kriterien. Die Bemessungsfreigabe bleibt ausgeschaltet.

Pro Wand sind bis zu 64 Einzelfelder mit je 120 Zwischenständern vorgesehen. Die Berichtsauswertung begrenzt den Umfang auf 90 000 Dreieck-Fall-Paare und 16 000 Ständer-Fall-Paare.

## Rechenbeispiele

Die gemeinsame Datei **Holztafel.kplan** enthält eine in Richtung (0,6 | 0,8) orientierte 3 × 3 m große Wand mit einem 1 × 1 m großen Fenster. Die verbleibende FEM-Schalenfläche beträgt 8 m². Die beiden je 1 m breiten Tafeln liegen in den lokalen Intervallen 0–1 m und 2–3 m. Die aussteifende Gesamtbreite ist 2 m. Das Fensterfeld trägt zur vereinfachten Scheibentragfähigkeit nichts bei. Die ständige vertikale Kopflast beträgt 12 kN. Die alternativen charakteristischen Windkräfte betragen +4 und −3 kN. Beide Entwürfe enthalten je 19 Kombinationen.

| Vergleich | Holztafel-DE.json | Holztafel-AT.json |
| --- | ---: | ---: |
| Eingetragene Ersatzsteifigkeit E der Schale | 0,047 GPa | 0,046 GPa |
| Befestigungsabstand s je Seite | 90 mm | 90 und 105 mm |
| Mitwirkung der zweiten Seite nach 9.2.4.2 (7) | 100 % | 75 % |
| Diskrete Kopfverschiebung bei +4 kN | 2,165 mm | 2,225 mm |
| Mittlere relative FEM-Verschiebung bei +4 kN | 2,212 mm | 2,260 mm |
| Diskrete Kopfverschiebung bei −3 kN | −1,624 mm | −1,668 mm |
| Mittlere relative FEM-Verschiebung bei −3 kN | −1,596 mm | −1,630 mm |
| Größte berechnete Ausnutzung | 0,7552 | 0,7552 |

Bei einer Bemessungskraft von +6 kN ohne Zusatzlast wirken auf jede Tafel +3 kN. Mit b = 1 m und h = 3 m ergeben sich 9 kN je Rand gemäß (9.23). Der Abstand der 100 mm breiten Randständer beträgt nur 0,90 m. Daraus folgen vor Überlagerung mit den vertikalen Einwirkungen 10 kN Zug links und 10 kN Druck rechts. In der Gegenrichtung drehen sich die Vorzeichen um. Die vertikalen Lasten auf den Überständen erzeugen außerdem abhebende Reaktionen an den Zwischenständern. Deren Widerstand ist im Beispiel eigens angegeben.

Die Ersatzmoduln wurden für den Verformungsvergleich dieses Beispielnetzes abgestimmt. Alle Projekt- und Anschlusswerte sind synthetisch und haben keine allgemeine Geltung. Maßgebend ist in beiden Entwürfen die gemeinsame Zug- und Biegebeanspruchung des Rähms unter ständiger Last mit Schiefstellung. Die Ergebnisse enthalten weiterhin die offene Prüfung der Öffnungsdetails und eine geringe örtliche Verschiebung unter rein vertikaler Last. Österreich weist zusätzlich auf die zu prüfenden nationalen Projektwerte hin.
