# Brettsperrholz und Linienlager im Gesamtmodell

STRUCT berechnet ebene Brettsperrholzplatten aus einem symmetrischen KLH-Aufbau als schubnachgiebige, orthotrope Schalen. Zu jedem Nachweis gehören das PLAN-Bauteil, die Lage seiner Fasern, die beteiligten Lasten und der bestätigte Gesamtlauf. Der fachliche Geltungsbereich umfasst die abgebildeten Querschnittsnachweise und die Knotenverformungen. Eine Freigabe erteilt die Software nicht.

## Vom PLAN-Modell zum Nachweis

1. Die tragende Produktschicht in PLAN mit ihrer tatsächlichen Dicke und Materialbezeichnung anlegen. STRUCT übernimmt die Mittelfläche, die Kontur und die zugeordneten Öffnungen. Eine Schale repräsentiert ein einzelnes Produkt. Elementstöße und Fugen sind konstruktiv zu modellieren.
2. Unter „Anschlüsse und Lager“ die Punkt- und Linienlager des Systems definieren. Einwirkungen einschließlich Eigengewicht, Massenansatz, angegebener Wichte und maßgebender Kombinationen festlegen.
3. Unter „Brettsperrholz“ die betreffende Schale auswählen. Bei einer eindeutig erkannten DL-Bezeichnung wird die passende Lagenfolge angeboten. Schichten von der negativen zur positiven Schalenseite prüfen. Der Winkel dreht die lokale Schalenachse um die positive Normale zur Decklagenrichtung x. Die Achse y steht dazu in der Plattenebene rechtwinklig.
4. Werk, Format, Produktbeleg, Schubansatz und Drillanteil eingeben. Die Übernahme setzt die nominalen Materialdaten auf 12 GPa und ν = 0. Die vollständige gedrehte Matrix steht je Bauteil im Rechenmodell. Anschließend den neuen Gesamtstand prüfen und rechnen.
5. Die nationale Grundlage, den trockenen Einbau in Nutzungsklasse 1 oder 2, die Dauerklassen der Grundlasten, die wirksamen Breiten, die Reduktionen kv und die Verformungsgrenzen belegen. Die Fachangaben am aktuellen Rechenstand bestätigen.
6. In der Elementkarte die STR-Hülle oder einen einzelnen Fall wählen. Ein Klick zeigt die drei Ecksätze der gewählten Kombination. Die Lasten an den Ecken werden auch dann getrennt ausgewertet, wenn die Darstellung einen Hüllwert zeigt.

Ändert sich der Aufbau, kann der bisherige isotrope oder abweichende Lauf keinen Nachweis liefern. Beim Entfernen der Schichtzuordnung werden E und ν geleert. Der folgende Lauf setzt eine neue Materialentscheidung voraus. Ein aktiver Schichtaufbau schließt die gleichzeitige Bemessung als Betonwand, Holztafelwand oder Mauerwerk aus. Im STRUCT-Export kennzeichnen `materialSystem = CLT`, die gedrehte Steifigkeit und ein Sperrvermerk diese Fläche auch für die Bewehrungsplanung.

## Rechenverfahren

Grundlage sind die [OIB-Bewertung ETA-06/0138 vom 18. Januar 2021](https://www.klh.at/wp-content/uploads/2019/07/klh-eta-de.pdf) und die [Leistungserklärungen K und W von 2026](https://www.klh.at/wp-content/uploads/2026/10/klh-leistungserklaerung-2026.pdf). Die hier verwendeten Grenzen sind die Schnittmenge der abgebildeten Produktregeln. Für abweichende Produkte, Platten mit zusätzlichen Werkstofflagen oder asymmetrische Aufbauten ist eine eigene Grundlage erforderlich.

- Die Lamellen sind 10 bis 45 mm dick, insgesamt 3 bis 18 Lagen. Gleichgerichtete Nachbarlagen dürfen zusammen höchstens 90 mm ausmachen. Der Aufbau ist in Dicke und Faserrichtung symmetrisch. Gesamtdicke 60 bis 360 mm, Länge bis 16,50 m, Breite für Werk K bis 2,98 m und für W bis 3,50 m. Die Maße folgen den gedrehten Materialachsen.
- Die Eignung von Brettern, Klassifizierung, Lamellenbreiten und Breiten-Dicken-Verhältnissen, Fugen, Verklebung, Fertigungsfeuchte und Bearbeitung ist über die konkrete Lieferung nachzuweisen. Sie lässt sich aus einem PLAN-Körper allein nicht feststellen.
- Die [KLH-Standardtypen](https://www.klh.at/wp-content/uploads/2019/08/klh-standardplattentypen.pdf) bestimmen die hinterlegten Schichten. Für 17 verifizierte DL-Typen verlinkt der Bericht die jeweilige Herstellerseite mit GA in beiden Richtungen und GA2. Bei eigenen Lagenfolgen sind diese Werte gesondert zu belegen. Alternativ ist für die beiden Querschubsteifigkeiten der globale Ansatz der ETA 2.1.2 mit 60 MPa und dem Faktor 1,2 möglich. Die Scheibenschubsteifigkeit GA2 bleibt dann eine eigenständige Eingabe.

### Mechanik

Anhang 4, Abschnitte 2.1.1 bis 2.1.6, erlaubt das Nettoverfahren mit E0 = 12 000 N/mm² und E90 = 0 für die jeweils wirksamen Lagen. Für einen Streifen von 1 mm Breite gilt je Richtung

```text
A = Summe t_i
I = Summe (t_i³/12 + t_i z_i²)
W = 2 I / h_eff
EA = E0 A
EI = E0 I
```

h_eff umschließt die äußersten in der jeweiligen Richtung tragenden Lagen. Die Achsen gehen bei symmetrischem Aufbau durch die Gesamtmitte. Der Ansatz für die technische Drillkrümmung lautet D66 = α · 690 · h³/12 mit einer ausdrücklich gewählten positiven Reduktion α bis 0,50. Die Obergrenze folgt aus Anhang 4, Abschnitt 2.1.6. Die konkrete Modellierung als Anteil der Volldrillsteifigkeit ist eine Systemannahme. Ein Herstellerwert GJ hat je nach Definition eine andere Bezugsgröße. Die angesetzten Werte für GA enthalten die Schubkorrektur bereits.

Die Matrix arbeitet in kN und m. Ihre Hauptwerte stehen in der Reihenfolge EA_x, EA_y, GA2, EI_x, EI_y, D66, GA_x und GA_y. Die Ableitung auf die lokalen FEM-Achsen erfolgt mit Tᵀ C T. T transformiert die Dehnungen einschließlich technischer Gleitung, das Krümmungsfeld und die beiden Querschubverzerrungen. Auch bei schräger Decklage bleiben die Kopplungsterme erhalten. In der konventionellen Materialtabelle verbleiben E0 und ν als Bezugsdaten.

Das gemeinsame Dreieck verwendet dieselbe Matrix für die Integration der Elementsteifigkeit und die Rückrechnung der Resultierenden. Rotation und Translation aller drei Knoten liefern die Ecksätze. Das affine Querschubfeld erreicht seine Extremwerte an den Ecken. Der Mittelwert muss den acht Komponenten des gespeicherten Schwerpunktwerts entsprechen. Je Laststellung müssen außerdem Knotenwerte und Ergebnissätze der beteiligten Grundlasten die gerechnete Kombination reproduzieren. Fläche, Achsen, Randlängen und tatsächliche Öffnungen werden am Netz kontrolliert.

Bei nichtlinearen Lastschritten und bei der dynamischen Nachgiebigkeitsberechnung wird die Schichtmatrix mit dem Netz übernommen. Die lineare Knickanalyse prüft die Membrankräfte aus der zugehörigen 3 × 3-Teilmatrix. Der EC5-Querschnittsnachweis selbst ist auf lineare, klassifizierte Kaltbemessungsfälle beschränkt.

### Tragfähigkeit

Für jeden simultanen STR-Satz werden N, M und Q in die Faserachsen zurückgedreht. N und Q in kN/m entsprechen N/mm. M in kNm/m wird mit 1000 in Nmm/mm umgerechnet. In jeder Längslage werden σN = N/A und σM = M z/I an beiden Lagenrändern ausgewertet. Für die Kombination gleichsinniger Längsspannungen werden die Verhältnisse zu den jeweiligen Bemessungsfestigkeiten linear addiert. Die Rechnung verzichtet auf eine günstige Reduktion bei Druck. Die Spannungen in getrennten Lamellenrichtungen werden gemäß ETA 3.8 nicht summiert. Mxy bleibt ausgewiesen und wirkt bei gedrehten Achsen in den lokalen Ergebnissen mit.

Die charakteristischen Kennwerte nach ETA Anhang 3 betragen für Zug parallel 16,5, für Druck parallel 24, für Biegung 24, für Längsschub 2,7 und für Rollschub 1,2 N/mm². Der Grundwert wird mit kmod/γM umgerechnet. Es gilt die kürzeste tatsächlich beteiligte Einwirkungsdauer. Nullfaktoren ändern sie nicht.

Für eine mitwirkende Breite bis 200 mm sowie bei Eingabe null gilt ksys = 0,90. Darüber ist der Ansatz auf 1,00 begrenzt. Bei Scheibenbeanspruchung gilt 0,90 für nur eine wirksame Lage und sonst höchstens 1,00. Damit werden positive Systemeffekte oberhalb von 1,00 aus Tabelle 4 nicht beansprucht.

Die Schubspannung τ = Q S_net / I_net folgt aus Abschnitt 3.11 mit kcr = 1. Das statische Moment enthält nur Längslagen der untersuchten Richtung. Die Maxima werden in jeder wirksamen Querlage und jeder Längslage gesondert berechnet. Bei nur einer tragenden Lage entfällt der Rollschub in dieser Richtung. Das angegebene kv und vorsorglich die Breitenminderung bis 0,90 reduzieren die Schubfestigkeit. Lokale Schubbeanspruchungen an Ausklinkungen, freien Rändern oder Punktlagerungen sind nach 3.12 bis 3.13 gesondert zu beurteilen.

Für den Schubfluss gilt nach 3.14.1 der Betrag von Nxy je gekreuzter Fuge mit einem charakteristischen Widerstand von 90 N/mm. Eine ergänzende Richtungsprobe nach 3.14.2 nutzt die Dickeninterpolation aus Tabelle 5. Bei gleichzeitiger Wirkung von Deck- und Innenlagen wird den Innenlagen die erhöhte Last zugewiesen. Die mögliche Festigkeitserhöhung wird dabei ausgelassen. Bei parallelen Decklagen werden maximal 45 mm je Seite berücksichtigt. Das ersetzt keine örtliche Balkenbemessung eines Sturzes oder eines freien Wandpfeilers.

### Gebrauchstauglichkeit

Die relative Verformung wird in beiden Richtungen an den Knoten des tatsächlich gerechneten Feldes bestimmt. Dazu werden die aktuellen Verschiebungen der gegenüberliegenden Lagerreihen am jeweiligen Querort interpoliert und die verformte Sehne abgezogen. Zwischenlinien müssen durchgehende Knotenreihen sein. Eine geometrische Plattenkante ohne unmittelbare Halterung ergibt einen offenen Prüfpunkt. Die Auswertung nennt auch die absoluten Spitzen und den maßgebenden Knoten.

Für die Anfangsverformung wird die charakteristische Kombination verwendet. Die Endverformung enthält zusätzlich kdef mal die korrespondierende quasi-ständige Verformung. Die Zuordnung vergleicht die vollständigen Lastfaktoren einschließlich ψ2. Die Nettoauswertung erfolgt ohne Überhöhung entweder quasi-ständig einschließlich Kriechen oder nach der gewählten charakteristischen Endverformung. Bei voneinander abweichendem Kriechverhalten, beweglichen Auflagern oder verbundenen Bauteilen sind langfristige Umlagerungen gesondert zu untersuchen. Ohne passende Lagersehnen bleiben die absoluten Knotenwerte erhalten und die relative Prüfung offen. Die Auswertung liefert diskrete Knotenwerte. Eine ausreichende Netzverfeinerung ist fachlich zu belegen.

## Nationale Grundlage

**Deutschland.** Die verwendeten Abschnitte stehen im [amtlichen Abdruck der DIN EN 1995-1-1](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf) und im [Anlagenband zu A2 und DIN EN 1995-1-1/NA](https://www.niedersachsen.de/download/140011/Nds._MBl._Nr._3_2019_vom_24.01.2019_AB_4-Teil_1.pdf). Die erste Generation umfasst die Grundausgabe 2010-12, A2 von 2014-07 und den nationalen Anhang 2013-08. Zu beachten sind insbesondere NA.3.5.8, NA.5.6.2, Tabellen NA.1, NA.3, NA.4 und NA.5 sowie die Gleichung NA.1. In NK 1 und 2 gilt γM = 1,30. kmod beträgt für ständig bis sehr kurz 0,60, 0,70, 0,80, 0,90 und 1,10. Das deutsche Windmittel darf gesondert gewählt werden. kdef beträgt 0,60 beziehungsweise 0,80. Die Werte nach NA.13 betreffen Biegestäbe. Ihre Übertragung auf die konkret betrachtete Platte ist als Projektentscheidung kenntlich zu machen. Die tatsächliche bauaufsichtliche Einführung im Bundesland und die Produktanwendung sind zu dokumentieren.

**Österreich.** Die Ausgaben [ÖNORM EN 1995-1-1 von 2019](https://www.austrian-standards.at/de/shop/onorm-en-1995-1-1-2019-06-01~p2476193) und [ÖNORM B 1995-1-1 vom 15. August 2023](https://www.austrian-standards.at/de/shop/onorm-b-1995-1-1-2023-08-15~p2670782) sind im Katalog belegt. Der aktuelle Volltext der nationalen Festlegungen stand hier nicht für einen unabhängigen Abgleich zur Verfügung. Deshalb bleiben γM, kmod, kdef, Abschnitte, Anwendbarkeit und Grenzwerte explizite österreichische Projektangaben. Die Anwendung verlangt diese Angaben und markiert die nationale Prüfung weiterhin als offen. Die [IHBV-Beispielsammlung, Abschnitt I.3.4](https://www.ihbv.at/wp-content/uploads/2023/05/IHBV_Beispielsammlung_OENORM_20230308_Lay.pdf#page=29) liefert den früheren Vergleichswert 1,25 für das synthetische österreichische Beispiel. Sie kann die spätere Ausgabe von August 2023 nicht belegen.

## Linienlager für ebene Schalen

Eine Linie enthält Name, Bauteilkennung, Anfangs- und Endpunkt in globalen Metern, die drei translatorischen Fixierungen und gegebenenfalls verteilte Federn in kN/m². Die Punkte müssen lückenlos auf einer geraden Außenkante oder Öffnungskante der zugeordneten Schale liegen. Endpunkte werden vor dem Vermaschen eingebracht. Verdrehungen sind im Ausgangszustand frei. Bei einem tatsächlich biegesteifen oder nachgiebigen Anschluss lassen sich [Drehungen halten oder Drehfedern zuweisen](Anschlusskontrolle.md#drehungen-am-linienlager). Eine Belegung desselben Freiheitsgrads durch Punktlager und Linienlager oder überlappende Linien ist gesperrt.

Je Knoten wird die halbe Länge jedes anschließenden Randsegments zugerechnet. Eine Feder mit 14 000 kN/m² ergibt bei einer Einflusslänge von 0,25 m eine Knotensteifigkeit von 3500 kN/m. Aufeinandertreffende Federn aus benachbarten Abschnitten addieren sich. Bei der gemeinsamen starren Fixierung einer Ecke wird die Kraft genau einmal ausgewiesen. Eine willkürliche Aufteilung dieser Kraft auf die angrenzenden Linien unterbleibt. Der Zweig `lineSupports` enthält Lage, Einflusslänge, Federwerte, Gruppierung, Linienanteile, gemeinsame Eckreaktionen und die Gesamtsumme mit Momenten um den globalen Nullpunkt. Richtungen und Knoten werden ab null gezählt.

## Kontrollwerte und Nachvollziehbarkeit

Die [Herstellerdaten für KLH 5s 140 DL](https://www.klhdesigner.at/de/dataplus/klh-5s-140-tl) beziehen sich auf die Folge 40/20/20/20/40 mm. Vor ksys, kv, kmod und γM ergeben sich je Meter die folgenden Werte.

| Größe | x | y |
| --- | ---: | ---: |
| Wirksame Höhe in mm | 140 | 60 |
| Nettofläche in cm² | 1000 | 400 |
| Nettoträgheitsmoment in cm⁴ | 21 133,33 | 1 733,33 |
| EI in kNm² | 2536 | 208 |
| GA in kN | 12 700 | 4420 |
| Charakteristisches Biegemoment in kNm | 72,46 | 13,87 |
| Charakteristische Rollschubquerkraft in kN | 126,80 | 52,00 |

Der unabhängige Einfeldvergleich mit 2,8 m Spannweite und 2 kN/m² ergibt 0,631178 mm aus Biegung und 0,154331 mm aus Schub. Gegenüber der Summe von 0,785508 mm liefert die FEM mit Teilung 18 eine Durchbiegung von 0,781481 mm. Die Differenz beträgt rund 0,51 Prozent.

Die Dateien `Brettsperrholz.kplan`, `Brettsperrholz-DE.json` und `Brettsperrholz-AT.json` werden im Test bei gesetztem `STRUCT_BRETTSPERRHOLZ_ORDNER` erzeugt und nach erneutem Einlesen ausgewertet. Die beiden synthetischen Landesfälle verwenden dieselbe Geometrie, unterschiedliche Decklagenrichtungen und unterschiedliche Nutzungsklassen. Ihre Ergebnisse eignen sich zur Regressionsprüfung. Ein direkter Vergleich der errechneten Ausnutzungen bildet daher keinen isolierten Landesunterschied ab.

`timberCltDesign` enthält die Eingaben, die Projektzuordnung und je Platte Querschnittsdaten, Matrix, Netz, maßgebende Stellen und Kombinationen. Rechnerische Grenzwerte und offene Punkte werden getrennt ausgegeben. Ein fehlender oder veralteter mechanischer Aufbau blockiert die Auswertung. `designApproved` bleibt falsch.
