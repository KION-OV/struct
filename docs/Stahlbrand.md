# Stahl im Brandfall

STRUCT prüft ausgewählte Brandereignisse je Stahlstab. Die Auswertung zeigt, wie sich das Profil erwärmt, welche Kombination für den Stab maßgebend wird und wann das erste untersuchte Kriterium verletzt ist. Der Zeitpunkt ist ein Rechenergebnis des gewählten Bauteilmodells. Ein bauaufsichtlicher Feuerwiderstand oder ein Versagenszeitpunkt des Gebäudes lässt sich daraus allein nicht ableiten.

## Anwendungsbereich und Normstand

Die Berechnung verwendet die **erste Eurocode-Generation**. Vor dem Einsatz sind die für das Bauvorhaben und das Bundesland maßgebenden Ausgaben und die Anwendbarkeit des vereinfachten Bauteilverfahrens zu prüfen. Ausgaben der zweiten Generation sind ausgeschlossen. Die Datenfelder für den Rechtsstand und die Herkunft der Parameter gehören zum gespeicherten Entwurf.

| Bereich | Grundlage | Umsetzung |
|---|---|---|
| Deutschland, Einwirkungen | [DIN EN 1991-1-2:2010-12](https://www.niedersachsen.de/download/80784/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37a.pdf#page=228) und [NA:2015-09, 4.3.1(2)](https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf#page=28) | Begleitregel bestätigen. Bei Wind als Leiteinwirkung ist die häufige Windlast mit ψ₁ erforderlich. |
| Deutschland, Stahl | [DIN EN 1993-1-2:2010-12](https://www.niedersachsen.de/download/80808/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37h.pdf#page=125) und [NA:2010-12](https://www.niedersachsen.de/download/80808/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37h.pdf#page=211) | Mechanischer und thermischer γM,fi jeweils 1,0 nach 2.3. Für Klasse 4 ist der örtliche Grenzwert 350 °C nach 4.2.3.6 verbindlich für den hier verwendeten Ansatz. |
| Österreich, Einwirkungen | [ÖNORM EN 1991-1-2:2013-01-15](https://www.austrian-standards.at/de/shop/onorm-en-1991-1-2-2013-01-15~p1982487) mit [ÖNORM B 1991-1-2:2003-12-01](https://www.austrian-standards.at/en/shop/onorm-b-1991-1-2-2003-12-01~p1411158) | Begleitregel, Bezug zum Projekt und Fundstelle sind Eingaben. |
| Österreich, Stahl | [ÖNORM EN 1993-1-2:2012-03-01](https://www.austrian-standards.at/de/shop/onorm-en-1993-1-2-2012-03-01~p1924127) mit [ÖNORM B 1993-1-2:2022-07-01](https://www.austrian-standards.at/de/shop/onorm-b-1993-1-2-2022-07-01~p2872141) | γM,fi, die zulässigen Verfahren und bei Bedarf θcrit mit Fundstellen aus der anzuwendenden Ausgabe eingeben. |

Die österreichischen Katalogeinträge belegen die Ausgabebezeichnungen. Die nationalen Detailwerte konnten daraus nicht verifiziert werden. Daher sind in der österreichischen Eingabe keine nationalen Beiwerte vorbelegt. Das Wärmemodell ist auf γM,fi,therm = 1 begrenzt. Die österreichischen Testwerte dienen ausschließlich dem Softwarevergleich. Auch für Deutschland muss die Geltung im konkreten Projekt belegt sein.

## Eingabe und Ablauf

1. Unter **Bauteile** einem geraden, tragenden Stab sein Stahlprofil zuordnen. Das System und die Brandbemessung verwenden dieselben Abmessungen und Steifigkeiten. Die starke Biegeachse ist y. Zulässig sind doppelt symmetrische, ungeschwächte Querschnitte mit konstantem Profil und Baustahl gemäß EN 1993-1-2, Tabelle 3.1.
2. Unter **Grundlagen** Land, Bundesland, Rechtsstand, Parameter, Stahlsorte, Lieferzustand und die für die maßgebende Dicke belegte Streckgrenze bei 20 °C erfassen. Kaltbemessung, Tragwerkswirkung, Aussteifung und Anwendbarkeit des Einzelbauteilverfahrens dokumentieren. Eine Materialbezeichnung im Plan allein liefert keine Streckgrenze.
3. Im Einwirkungsmodell das Brandereignis mit seiner eigenen Ad-Kennung und der projektspezifischen Begleitregel anlegen. Die thermisch bedingten Schnittgrößen und Lastumlagerungen müssen vorab untersucht sein. Die Gleichgewichtslösung des kalten linearen Modells erzeugt keine thermischen Zwängungen. Falls die Annahme konstanter Brand-Schnittgrößen unzulässig ist, scheidet der Rechenweg aus.
4. Unter **Brandfall** das konkrete Ereignis wählen, den Nachweis der mechanischen Auswirkungen und die Zuordnung bestätigen. STRUCT erkennt die Kombinationen über die enthaltene Ad-Einwirkung mit Faktor 1. Das führende Q bleibt separat ausgewiesen. Andere außergewöhnliche Einwirkungen wie Anprall werden nicht als Brand angesetzt. Mehrdeutige Zuordnungen und abweichende Kombinationsfaktoren sperren den Lauf.
5. Alternativ bereits kombinierte Brand-Schnittgrößen mit Quellenbeleg übernehmen. Jede Station enthält gleichzeitig N, Vy, Vz in kN und Mt, My, Mz in kNm. Zug ist positiv. Die lokale Station wird ab dem ersten Knoten in m gemessen. Zeilen mit identischem Kombinationsnamen gehören zusammen. Zwischen manuellen Stationen erfolgt keine Interpolation.
6. Unter **Erwärmung** Branddauer, Brandkurve, beflammte Seiten und gegebenenfalls das passive Schutzsystem eingeben. Die eingegebenen Brandfälle können unterschiedliche Lagen, Schutzsysteme und Lagerungen abbilden. Für jedes Ereignis ist eine eigene Ad-Kennung erforderlich.
7. Unter **Stabilität** die wirksamen Knicklängen im Brand, die seitliche Haltung des Druckgurts und die Momentenverläufe belegen. Bei Bedarf für einzelne Kombinationen abweichende Werte hinterlegen.
8. Die Eingaben für den Modellstand bestätigen und den Rechenlauf auswerten. Änderungen an Stab, Modelllauf oder Bemessungseingaben machen die Bestätigung ungültig.

## Temperaturberechnung

Für Innenbrände stehen die Einheitstemperaturkurve und bei belegter besonderer Brandlast die Kohlenwasserstoffkurve zur Verfügung. Die Eingabe umfasst 1 bis 240 Minuten. Das Verfahren setzt eine für den gesamten Querschnitt und den Druckgurt repräsentative Stahltemperatur voraus. Temperaturgradienten und Abkühlphasen werden nicht simuliert.

- EN 1991-1-2, 3.1 und 3.2 liefern Gastemperatur und Nettowärmestrom. Angesetzt werden die Konvektionsbeiwerte 25 beziehungsweise 50 W/(m² K), volle Einstrahlung, ein Emissionsgrad des Brandes von 1 und des Kohlenstoffstahls von 0,7.
- Für ungeschützte Profile gilt EN 1993-1-2, Gleichung 4.25. Der Profilfaktor folgt aus der beheizten Außenkontur und der Stahlfläche. Der untere Anwendungswert beträgt 10 m⁻¹. Für I- und H-Profile kann die Abschattung nach 4.26 angerechnet werden.
- Für passive, nachweislich wirksame Bekleidungen gilt Gleichung 4.27 mit temperaturabhängiger Wärmekapazität des Stahls. Der innere Umfang der Schutzschicht folgt der Profilkontur oder dem umschließenden Kasten. Für Rundrohre ist ausschließlich umlaufende Beflammung vorgesehen.
- Die Wärmeleitfähigkeit, Wärmekapazität, Rohdichte, zulässige Dicke, Profilfaktorgrenzen, Temperaturgrenze und Dauer des Produkts benötigen einen Beleg für den gewählten Einsatz. Eine Anwendung mit konstanten Kennwerten muss zulässig sein. Für den deutschen Anhang AA.1 ist die Zugehörigkeit zur genannten Putz- oder Gipsplattenbauart mit den dort referenzierten konstruktiven Regeln zu belegen. Der Ansatz endet spätestens bei 700 °C Stahltemperatur.
- Stahldichte und spezifische Wärmekapazität folgen 3.2.2 und 3.4.1.2. Der Zeitschritt beträgt höchstens 0,5 s und wird auf höchstens 0,25 K Erwärmung je Schritt verkürzt. Die mechanischen Kriterien werden sekündlich ausgewertet. Das Diagramm enthält Minutenpunkte und bei vorzeitigem Abbruch den letzten gültigen Sekundenwert.
- Eine Überschreitung der Produktgrenze beendet die Rechnung. Erwärmungsraten außerhalb der Annahme von 2 bis 50 K/min nach 3.2.1 werden anhand gleitender Minuten als offener Punkt gekennzeichnet. Ein Beleg kann zur fachlichen Beurteilung hinterlegt werden.

## Querschnitt und Stabilität

Die Brandklassifikation verwendet εfi nach 4.2.2. Reine Biegung wird achsweise klassifiziert. Bei Druck oder zweiachsiger Biegung wird konservativ die Klasse für gleichmäßigen Druck angesetzt. Klasse 4 wird ausschließlich über die strenge örtliche Temperaturgrenze nach 4.2.3.6 geprüft. Dazu sind der belegte Bezug zur Kaltbemessung und ein belastbarer Nachweis des örtlichen Höchstwertes erforderlich. Bei dreiseitiger Beflammung ist dieser Rechenweg für Klasse 4 gesperrt.

Im FEM-Lauf werden die lokalen Schnittgrößen zwischen Stabstationen aus dem quadratischen Momentenverlauf ausgewertet. Eine rekursive Intervallrechnung begrenzt das Maximum der elastischen Vergleichsspannung. Sie verwendet die gleichzeitigen Werte eines Schnitts und eine konservative Überlagerung der Spannungsanteile. Die Stabstabilität verwendet getrennte Hüllwerte von Druck und Biegung innerhalb derselben Kombination.

Die temperaturabhängigen Abminderungen für Streckgrenze, Proportionalitätsgrenze und Elastizitätsmodul folgen Tabelle 3.1 mit linearer Interpolation. Biegeknicken um beide Achsen wird mit 4.5 bis 4.7, Biegedrillknicken mit 4.11 bis 4.15 oder 4.19 ausgewertet. Für die Stabilität gelten Wpl bei Klasse 1 und 2 sowie Wel bei Klasse 3. Ein externes Mcr muss für die bei Brand noch wirksame Lagerung und die Werkstoffwerte bei 20 °C gelten. Für doppelt symmetrische I-Profile ist außerdem der Ansatz nach [NCCI SN003a, Abschnitte 2 und 3](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2022-06/SN003a-EN-EU.pdf) verfügbar. Ein destabilisierender Lastangriff wird mit positivem zg eingegeben.

Die Druck-Biege-Interaktion folgt den beiden Ausdrücken nach 4.21. Die Eingabe der Momentenfaktoren orientiert sich an Bild 4.2. Günstige Abminderungen der Interaktionsfaktoren bleiben ungenutzt. Für kz wird die ungünstigere Wirkung aus dem Drucktext und der Form mit μz angesetzt. Für kLT wird die obere Grenze 1 verwendet. Bei Druck mit My und einer bezogenen Schlankheit um y über 1,1 bei 20 °C wird ein weitergehender Nachweis verlangt.

## Auswertung und Grenzen

Der Bericht enthält die Eingangsdaten, das Brandprofil, alle ausgewerteten Kombinationen, die thermische Entwicklung, den maßgebenden Schnitt und die Nachweiszustände zu Beginn, am Ende und beim größten Ausnutzungsgrad. Die erste rechnerische Überschreitung wird auf die Sekunde ausgewiesen. Die Klassen-4-Prüfung gibt ausschließlich das Temperaturkriterium aus. Alle Berichte behalten das Freigabefeld auf falsch.

Die Rechnung ersetzt keine Prüfung von Verbindungen, Krafteinleitungen, globaler Stabilität im Brand, Drillknicken, Zwängungen oder einem fortschreitenden Tragwerksversagen. Bei hohem Schub, schlanken Schubfeldern oder Torsion bleiben weitergehende Nachweise offen. Reaktive Beschichtungen, Naturbrände, Außenbrände, nichtrostender Stahl, Verbundquerschnitte, lokale Brände, die Bemessung nach Anhang E und nichtlineare thermomechanische Gesamtmodelle liegen außerhalb dieses Verfahrens.

## Rechenkontrolle

Der synthetische Einfeldträger IPE 300 mit 6 m Spannweite hat in der gewählten außergewöhnlichen Kombination 12,1 kN/m. Der Vergleichswert für das Feldmoment beträgt 54,45 kNm, die Auflagerquerkraft beträgt 36,3 kN. Ein separates Anprallereignis im selben Modell dient der Kontrolle der Zuordnung. Für Gabelauflager und Gleichlast im Schubmittelpunkt folgt Mcr = 101,490 kNm.

Die unabhängige numerische Vergleichsrechnung mit Runge-Kutta-Integration und 0,05 s Zeitschritt ergibt nach 30 Minuten ETK 814,77 °C bei vierseitiger Beflammung und angerechneter Abschattung. Mit einer synthetisch angesetzten 20-mm-Kastenbekleidung und den Gipskennwerten aus AA.1 ergibt sich 254,33 °C. Diese Prüfwerte belegen die implementierten Rechenschritte für die angegebenen Beispiele. Sie sind keine Produktzulassung oder Freigabe eines Tragwerks.
