# Holzdecken in STRUCT

**Holzdecken** verbindet die Gebrauchstauglichkeitsprüfung der bestätigten Holzträger mit der vertikalen Schwingungsanalyse des linearen Gesamtmodells. Mehrere benannte Decken können im selben Projekt ausgewertet werden. Der Schwerpunkt liegt auf horizontalen Wohnungsdecken und den durch Gehen verursachten Schwingungen.

## Eingabe und Arbeitsablauf

1. Im Tragwerk die Balken mit Breite, Höhe, E- und G-Modul modellieren. Die eigenen Gewichte als ständige Linienlasten je Stab genau einmal automatisch oder manuell kennzeichnen. Belag, Ausbau, Schüttung und andere ständige Massen in den G-Lastfällen erfassen.
2. Die Lasten klassifizieren und die lineare Gesamt-FEM rechnen. In **Holzbau** Material, Nutzungsklasse, Dauerklassen, Lagerung, Verformungsgrenzen und Überhöhungen für jeden beteiligten Balken prüfen und bestätigen.
3. Eine benannte Decke anlegen und die zugehörigen Balken auswählen. Das Verfahren richtet sich nach dem tatsächlichen Lastpfad. Die Querschicht darf nur einmal zur Steifigkeit beitragen.
4. Nutzung, Bemessungsgrundlage, ständige Massen, Lagerung, dynamische Modellgrenzen und modale Dämpfung belegen. Dämpfung als Anteil eingeben, beispielsweise 0,01 für 1 %. Eine zusätzliche lokale Nachgiebigkeit der Oberfläche ist getrennt in mm/kN anzugeben und zu belegen. Ein offener Wert bleibt im Bericht sichtbar.
5. Die nationale Beurteilungsgrundlage wählen. Die Bestätigung bindet die Eingaben an den Systemstand und an alle ausgewählten Holzdatensätze. Nach Änderungen ist eine neue Prüfung erforderlich.

Die Ergebnisansicht zeigt die tiefste beteiligte Frequenz, die Eigenformen im Grundriss, die Punktnachgiebigkeit, den Anfangswert nach einem Einheitsimpuls sowie alle verwendeten Grenzwerte. F und I bezeichnen die Suchbereiche der maßgebenden Punktlast bzw. des Impulses. Die Farben unterscheiden positive und negative Anteile derselben Eigenform. Das Vorzeichen der gesamten Eigenform ist beliebig.

## Wahl des mechanischen Modells

| Verfahren | Eignung | Grenzen |
| --- | --- | --- |
| Gekoppeltes Gesamtmodell | Im FEM-Netz sind die wirklichen Querträger, Platten, Anschlüsse und Auflager enthalten. | Punktlasten und Impulse werden an Trägerknoten ausgewertet. Das Netz muss für die interessierenden Eigenformen und Lastorte verfeinert werden. |
| Einfeld mit Querschicht | Regelmäßige, gleichartige Balken mit ausdrücklich nachgewiesener durchlaufender Querschicht und vier gelenkig gelagerten Rändern. | Die Gebäude-FEM enthält die Einzelbalken. Der Querverband wird ausschließlich in der zusätzlichen Deckenrechnung erfasst. |
| Einfeld ohne Querverteilung | Ein einzelner einfach gelagerter Balken oder eine regelmäßige Folge mechanisch getrennter Balken. | Die lokale Biegung eines Belags zwischen den Balken und eine gegebenenfalls erforderliche alternative Impulsberechnung gesondert beurteilen. |

Die beiden Einfeldverfahren erfordern horizontale, gleich lange, parallele Balken mit identischer Biege- und Schubsteifigkeit sowie gleicher, gleichförmiger ständiger Linienlast. Die Breite des zugeordneten Streifens ist der Achsabstand. Vom Randbalken zur Deckenbegrenzung gilt der halbe Achsabstand. Die Rechnung kontrolliert den Verlauf der Achsen, die Lager, die beteiligten Massen und die Punktnachgiebigkeit des zugrunde liegenden Einfeldmodells. Zusätzliche am Balkenfeld angeschlossene Stäbe, Platten oder Kopplungen sperren die ergänzende Quersteifigkeit.

## Gesamtmodell und Massenzuordnung

Für jeden bestätigten Holzträger wird die vorhandene Holzrechnung mit denselben FEM-Schnittgrößen und klassifizierten Lastkombinationen ausgeführt. Ausgegeben werden die anfängliche, endgültige und Nettoverformung in lokaler z-Richtung je Feld und Gebrauchslastfall. Darin enthalten sind Schubverformung, quasi-ständiger Anteil, Kriechen, Überhöhung und die maßgebende Stelle. Überschreitungen und offene Punkte im zugrunde liegenden Holznachweis bleiben sichtbar. Ein ergänztes Quermodell ändert die Gebrauchslastfälle und die Verformungen im ursprünglichen Gebäudemodell nicht.

Zur Schwingungsberechnung werden die unfaktorisierten ständigen, vertikal abwärts gerichteten Gewichtskräfte angesetzt. Die Lastsummen der einzelnen G-Fälle müssen mit dem FEM-Lauf übereinstimmen. Knotenkräfte werden unmittelbar, gleichmäßig verteilte Stablasten jeweils zur Hälfte an beiden Elementenden zugeordnet. Die Massenumrechnung erfolgt mit g = 9,81 m/s². Nicht gravitative ständige Anteile sind vor der Berechnung zu trennen. Veränderliche und außergewöhnliche Einwirkungen erhalten keinen Massenanteil in diesem Ansatz. Der Bericht weist die verwendeten G-Fälle und die übrigen Lastfälle getrennt aus.

Zur dynamischen Masse gehören die mit den ausgewählten Stäben verbundenen Komponenten. Vertikal gehaltene Knoten tragen zur Gewichtsbilanz bei. Ihr vertikaler Freiheitsgrad entfällt in der Eigenwertrechnung. Die anderen Freiheitsgrade des Gesamttragwerks wirken über ihre statische Steifigkeit mit. Das Modell bildet vertikale Knotenmasse ab. Rotationsmassen, horizontale Trägheit, die Eigendynamik eines losgelösten Fußbodenaufbaus und frequenzabhängige Materialgesetze benötigen jeweils eigene Modelle.

Die statische Kondensation nutzt die elastische Profilmatrix des bestätigten FEM-Netzes. Mit der Zuordnung B der vertikalen Knotenkräfte und der Cholesky-Zerlegung K = L Lᵀ ergibt sich die Nachgiebigkeit C = (L⁻¹ B)ᵀ (L⁻¹ B). Für C in m/kN und M in kg liefert die symmetrische Matrix M^½ C M^½ / 1000 die Eigenwerte 1/ω². Die Eigenformen werden auf Einheitsmodalmasse normiert. Reziprozität, Eigenreste, Orthogonalität, Spur und die Summe wirksamer Modalmassen werden kontrolliert. Mehr als 256 bewegliche Massenpunkte oder zehn Millionen gespeicherte Einträge der Vorwärtslösungen erfordern eine fachlich begründete Reduktion des Modells.

Die größte Diagonale von C liefert die kritischste Nachgiebigkeit der untersuchten Deckenpunkte. Die Anfangsgeschwindigkeit nach einem idealen Impuls von 1 Ns folgt je Lastort aus der Summe der Quadrate der massennormierten Ordinaten aller beteiligten Eigenformen bis 40 Hz. Höhere Frequenzen sind in diesem Kriterium ausgeblendet. Die Daten der Eigenformen werden mit der verwendeten Ortsliste ausgegeben.

## Einfeldrechnung und Quertragwirkung

Für jeden Holzträger werden EI aus dem bestätigten mittleren E-Modul und der tatsächlichen Querschnittsgeometrie sowie κGA mit κ = 5/6 aus dem Schubmodul ermittelt. Beide Größen müssen zu den Werten des FEM-Netzes passen. Die zusätzliche Rechnung unterstützt bis zu 64 Balken. Dort bezeichnen s den Achsabstand, L die Spannweite, B die Deckenbreite, μ die Masse je Balkenlänge und m = μ/s die Masse je Fläche.

Eine nachgewiesene Schicht i trägt in jeder belegten Richtung ηᵢ Eᵢ tᵢ³/12 zur Biegesteifigkeit je Meter Breite bei. ηᵢ ist ein projektspezifischer Wirksamkeitsanteil zwischen null und eins, wobei null ausgeschlossen ist. Die Querrichtung ist Pflicht. Ein Längsanteil ist nur bei belegter gemeinsamer Krümmung mit den Balken anzusetzen. Die Lagen behalten ihre eigenen Neutralachsen. Zusätzliche Steiner-Anteile und zusätzliche Schubsteifigkeit aus den Lagen sind ausgeschlossen. Als Eingabe werden die effektiven E-Moduln der jeweiligen Richtung benötigt. Stöße, Öffnungen, Orthotropie, Rollschub und Anschlussnachgiebigkeit sind dabei fachlich zu berücksichtigen. Schichten ohne tragende Funktion gehören ausschließlich in die ständigen Lasten.

- Dₗ = EI des Balkens / s + Summe der nachgewiesenen Längsanteile
- Dᵩ = Summe der nachgewiesenen Queranteile, bei Quertragwirkung gilt 0 < Dᵩ < Dₗ
- EI des zugeordneten Streifens = s Dₗ

Die Querschicht liegt durchlaufend über den Balken und ist an beiden Längsrändern gelenkig gelagert. Ihre Verformung bei gegebenen Balkenverschiebungen folgt aus der kleinsten Biegeenergie. Ein natürlicher kubischer Spline liefert die Quermatrix Dᵩ Rᵀ H⁻¹ R. R bildet die Sprünge der Sekantenneigung und H enthält die benachbarten Feldbreiten der Momentengleichungen. Für die Längswellen p mit k = pπ/L und den Quereigenwert λⱼ wird gerechnet

    Kₚ = EI k⁴ / (1 + EI k²/(κGA))
    fₚⱼ = √((Kₚ + λⱼ) / μ) / (2π)

Die normierten Quereigenvektoren werden mit √(2/(μL)) sin(kx) multipliziert. Die Rechnung berücksichtigt alle Eigenformen bis 40 Hz und weist in jedem Fall die tiefste Eigenfrequenz aus. Sie begrenzt die Auswertung auf 128 Längswellen und zwei Millionen dargestellte Ordinaten. Die Massen der Schichten sind auf die Balken verteilt. Eigene Schwingformen des Belags, Trägheit der Querkopplung, Rotationsmassen und dynamisches Verhalten der Verbindungen erfordern bei relevanter Beteiligung eine zusätzliche Untersuchung.

Die statische Antwort des geschlossenen schubweichen Einzelbalkens am Lastort lautet für eine Einheitslast

    w(x) = x²(L−x)²/(3 EI L) + x(L−x)/(L κGA).

Für den Querverband werden die positiven Differenzen der Nachgiebigkeiten 1/Kₚ − 1/(Kₚ + λⱼ) mit den zugehörigen Eigenformanteilen abgezogen. Nach 96 Reihengliedern wird die restliche Differenz durch eine Integralschranke für λⱼ/Kₚ² begrenzt. Die Lastposition wird mit 256 Längsintervallen und zwölf Teilintervallen je Querfeld untersucht. Schranken der zweiten Ableitung und die Bézier-Kontrollwerte der kubischen Querverteilung begrenzen das Maximum zwischen den Rechenstellen. Der Bericht weist die obere Nachgiebigkeit und den Abstand zur unteren Schranke aus.

Zur allgemeinen Verformung kommt die örtliche Biegung eines gelenkig angesetzten Querstreifens der nachgewiesenen Breite bₗ hinzu. Das Maximum für ein Querfeld der Breite h beträgt h³/(48 Dᵩ bₗ). Die Suche berücksichtigt die tatsächliche relative Laststellung in jedem Querfeld. Pufferschichten oder weitere örtliche Nachgiebigkeiten kommen als belegter Zuschlag in mm/kN hinzu. Die Schranken betreffen die numerische Auswertung dieses Modells. Die Eignung des Aufbaus und der angesetzten Lastbreite bleibt eine eigene fachliche Entscheidung.

## Deutschland

Im Anwendungsbereich von DIN EN 1995-1-1, Abschnitt 7.3.3, wird das Komfortniveau aus der vorgesehenen Nutzung und der Vereinbarung im Projekt festgelegt. Für a in mm/kN wird b stückweise linear zwischen den abgelesenen Wertepaaren (0,5 | 150), (1 | 120), (2 | 80), (4 | 50) aus Bild 7.2 interpoliert. Die Dämpfung ist gesondert einzugeben. Falls kein genauerer Wert verfügbar ist, lässt sich der Ansatz 1 % nach 7.3.1 (3) ausdrücklich übernehmen.

Für das Einfeldmodell ist die kleinere Frequenz aus der modalen Lösung und π/(2L²) √(Dₗ/m) nach Gleichung (7.5) maßgebend. Für das gekoppelte Gesamtmodell wird die tiefste am Deckenfeld beteiligte Vertikalmode verwendet.

- Bei f₁ ≤ 8 Hz ist eine besondere Untersuchung erforderlich. Die beiden vereinfachten Komfortnachweise entfallen.
- Bei f₁ > 8 Hz gilt w/F ≤ a. Für die Impulsreaktion gilt v ≤ b^(f₁ ζ − 1). Die modale Antwort und bei vierseitiger Lagerung mit Quertragwirkung auch die Gleichungen (7.6) und (7.7) werden ausgewertet. Für den Vergleich wird der größere Wert verwendet.
- Für f₁ > 40 Hz liefert (7.7) einen negativen Radikanden. Die vereinfachte Impulsprüfung bleibt offen. Bei vernachlässigbarer Querbiegesteifigkeit ist das alternative Verfahren aus dem deutschen NCI zu 7.3.3 (NA.6) gesondert zu prüfen.

    n₄₀ = [((40/f₁)² − 1) (B/L)⁴ Dₗ/Dᵩ]^(1/4)
    v = 4 (0,4 + 0,6 n₄₀) / (m B L + 200)

Die jeweils ungünstigere Wahl aus Modell und Vergleich ist eine vorsichtige Entscheidung in STRUCT. Sie stellt keine zusätzliche Normvorgabe dar.

Die [amtliche Wiedergabe der DIN EN 1995-1-1, Abschnitt 7.3 und Bild 7.2](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=84) und der [Anlagenband mit A2 und deutschem Nationalen Anhang, NDP und NCI zu 7.3](https://www.niedersachsen.de/download/140011/Nds._MBl._Nr._3_2019_vom_24.01.2019_AB_4-Teil_1.pdf#page=73) belegen diese Grundlagen der ersten Normengeneration.

## Österreich

Der Katalog von Austrian Standards führt die [ÖNORM EN 1995-1-1 vom 1. Juni 2019](https://www.austrian-standards.at/de/shop/onorm-en-1995-1-1-2019-06-01~p2476193) und die [ÖNORM B 1995-1-1 vom 15. August 2023](https://www.austrian-standards.at/de/shop/onorm-b-1995-1-1-2023-08-15~p2670782). Der vollständige österreichische Regeltext von 2023 lag zur inhaltlichen Verifikation nicht vor. Die folgenden Werte sind ausdrücklich auswählbare historische Fachvergleiche. Für ein konkretes Projekt sind die verbindliche Ausgabe, die zutreffenden Abschnitte und die Übertragbarkeit der Methoden zu prüfen und einzutragen.

| Vergleich | Typische Nutzung | Mindestfrequenz | Grenze für die Zusatzprüfung | w unter 1 kN | a RMS |
| --- | --- | ---: | ---: | ---: | ---: |
| I | Hoher Komfort, etwa zwischen Nutzungseinheiten | 4,5 Hz | 8 Hz | 0,25 mm | 0,05 m/s² |
| II | Innerhalb einer Nutzungseinheit | 4,5 Hz | 6 Hz | 0,50 mm | 0,10 m/s² |
| III | Ausdrückliche Vereinbarung ohne Komfortgrenzen | offen | offen | offen | offen |

Für den Vergleich bei Holzbalkendecken prüft STRUCT in Klasse I einen schwimmenden Nassestrich mit schwerer Schüttung ab 60 kg/m². In Klasse II kommen ein schwimmender Nassestrich oder ein schwimmender Trockenestrich mit schwerer Schüttung infrage. Abweichende Aufbauten werden als gesondert nachzuweisen gekennzeichnet. Die Tabellen IV.4 bis IV.7 in [IHBV, Holzbau kompakt 2017, Abschnitt IV.2.2](https://www.ihbv.at/wp-content/uploads/2017/07/IHBV_Holzbau_Kompakt_Tabellenwerk_19.7.17_web.pdf#page=61) beschreiben die historische Einordnung.

Die Einfeldrechnung vergleicht die Modellfrequenz mit der Längsfrequenz, bei Dᵩ/Dₗ ≥ 0,05 multipliziert mit √(1 + (L/B)⁴ Dᵩ/Dₗ). Die niedrigere Frequenz entscheidet. Unterhalb von 0,05 wird die Näherung ohne Erhöhung der Frequenz verwendet. Die angesetzte Querverteilung unter Punktlast ist dann gesondert nachzuweisen. Als Vergleichsgrößen bei wirksamer Querbiegung dienen

    bF = min(B, L/1,1 (Dᵩ/Dₗ)^(1/4))
    M* = m L bF / 2
    w/F = L³/(48 Dₗ bF)

Die ungünstigere Nachgiebigkeit aus diesem Vergleich und der räumlichen Punktsuche ist maßgebend. Ohne Quertragwirkung gilt für die Punktlast der einzelne Balkenstreifen. Die Näherung für M* wird dann ausgelassen. Im gekoppelten Gesamtmodell wird keine künstliche mitwirkende Breite unterstellt.

Bei Frequenzen vom Mindestwert bis einschließlich der Klassengrenze verlangt die Auswertung zusätzlich eine Beschleunigungsuntersuchung. Für ein geeignetes, vierseitig gelagertes Balkenfeld mit belegter Quertragwirkung gilt im Fachvergleich

    a RMS = 0,4 exp(−c f₁) F₀ / (2 ζ M*).

Für F₀ = 700 N werden zwei unterschiedliche Quellenansätze getrennt ausgegeben. Die [IHBV-Beispielsammlung 2022, Abschnitt III.2, Seiten 59–63](https://www.ihbv.at/wp-content/uploads/2023/01/IHBV_Beispielsammlung_OENORM_20221114_Web.pdf#page=59) verwendet c = 0,40. Bei [proHolz Austria, Brettsperrholz, Bemessung 2013, Abschnitt 6.3, Gleichung (6.23)](https://www.proholz.at/fileadmin/proholz/media/shop_Publikationen/Information_pdf/Brettsperrholz_Bemessung.pdf#page=81) steht c = 0,47. STRUCT zieht den größeren Effektivwert zum historischen Vergleich heran. Die proHolz-Publikation behandelt Brettsperrholz. Sie dient hier dem Vergleich des Anregungsansatzes. Daraus folgt keine Gleichsetzung mit einer Holzbalkendecke.

Ohne nachgewiesene wirksame Breite bleibt die Beschleunigungsprüfung offen. Unterhalb der Mindestfrequenz ist eine weitergehende Untersuchung erforderlich. Bei **Belegten Projektwerten** werden beide Frequenzgrenzen, die Grenzwerte für Punktlast und Beschleunigung, die Gewichtskraft und der Exponent aus dem Projekt verwendet. Die mathematische Näherung bleibt dieselbe. Verlangt das Projekt ein anderes Modell, ist dieses gesondert nachzuweisen. Die berechnete Impulsreaktion bis 40 Hz dient in Österreich der Information. Es wird keine deutsche Impulsgrenze übernommen.

## Datenausgabe und Vergleichsmodelle

Im Entwurf stehen die Eingaben unter `holzdecke`. Die Neuberechnung liefert `timberFloorDesign` mit dem Schema `kionov.timber-floor-design/1`. Jedes Feld enthält den Eingabestand sowie entweder `result` oder einen konkreten Sperrgrund unter `blocked`. Die nationalen Vergleichswerte, Quellen, örtlichen Nachgiebigkeiten, Massen, Eigenformdaten und die zugehörigen Holzfälle bleiben getrennt prüfbar. Die Felder `offen` und `ueberschritten` unterscheiden zusätzlichen Klärungsbedarf von rechnerischen Überschreitungen. `designApproved` bleibt falsch.

Die synthetischen Modelle **Holzdecke-DE.json** und **Holzdecke-AT.json** enthalten je sechs Balken mit 6 m Spannweite im Abstand 0,75 m, eine 4,50 m breite Decke und eine 80 mm starke Querlage mit 80 % Mitwirkung. Die abweichenden Querschnitte, Lasten und Dämpfungen sind bewusst gewählte Rechenbeispiele.

| Größe | Deutschland | Österreich |
| --- | ---: | ---: |
| Frequenz der einzelnen Balken in der Gebäude-FEM | 8,5623 Hz | 6,5845 Hz |
| Frequenz des Balkenfelds mit Querlage | 9,0685 Hz | 7,2601 Hz |
| Beurteilungsfrequenz | 8,5623 Hz | 7,2601 Hz |
| Punktnachgiebigkeit, obere Schranke | 0,34745 mm/kN | 0,45126 mm/kN |
| Modale Impulsantwort, obere Schranke | 0,0022764 m/(Ns²) | 0,0024945 m/(Ns²) |

Für Deutschland ergeben a = 1 mm/kN und b = 120 eine Impulsgrenze von 0,01256 m/(Ns²). Das österreichische Beispiel überschreitet bewusst die historischen Grenzen der Klasse I. Bei bF = 2,8996 m und M* = 1714,34 kg ergeben sich 0,14918 m/s² nach dem neueren IHBV-Ansatz und 0,08974 m/s² nach proHolz. Beide Werte überschreiten 0,05 m/s². Auch die Nachgiebigkeit überschreitet den Vergleichswert von 0,25 mm/kN.

Diese Berechnungen decken den beschriebenen linearen Modellbereich ab. Rhythmische Gruppenanregung, Maschinen, Schwingungsübertragung in benachbarte Räume, Gebäudeschwingungen mit horizontaler Trägheit, andere Nutzungsarten und Messvergleiche erfordern eine eigene fachliche Beurteilung.
