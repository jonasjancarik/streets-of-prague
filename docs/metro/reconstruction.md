# Od mapy k průchozí stanici

[Wiki](README.md) · [Podklady](sources.md) · [Náměstí Míru](namesti-miru.md)

Stanice skládá [build_metro_stations.py](../../pipeline/build_metro_stations.py). Výsledkem je [stations.json](../../rust/crates/sop-metro/data/stations.json), ze kterého si crate `sop-metro` při přiblížení ke stanici postaví stěny, kolize, pěší síť, světlo, cedule i zvukové prostory. Příkazy jsou v [příručce](../handbook.md), níže je postup a důvody.

## Jak se rozhoduje, kam vede východ

PID označuje část východů jen názvem v závorce. Některé vedou do obchodního centra, jiné normálně na ulici. Smíchovské nádraží, Hradčanská a Střížkov jiné nemají. Generátor proto porovnává polohu s domy v mapě hry:

| `leads` | Kdy | Co hráč uvidí |
|---|---|---|
| `street` | Východ neleží v domě | Otevřené schody na chodník |
| `door` | Východ leží v domě vyšším než 5,5 m | Prosklené dveře, za nimi chodník uložený jako `out` |
| `shop` | Název v závorce uvádí obchod nebo halu, případně východ končí hluboko pod ulicí | Zavřené dveře a upozornění |

## Co má popis stanice uchovat

| Prvek | Potřebné údaje |
|---|---|
| Komplex stanice | Vlastní stabilní ID, názvy, linky, souřadný systém, mapování na verze zdrojů |
| Podlaží | Funkce, rozsah půdorysu, výška podlahy a světlá výška |
| Uzel | Poloha, podlaží, typ, například výstup E2 nebo nástupní hrana |
| Spojení | Konce, průběh, druh, směr, provozní stav, schody, omezení přístupu |
| Prostor | Obrys, profil, průchody do sousedních prostor, materiály, světla a akustika |
| Kolej | Osa ve 3D, směr, vazba na hranu, místo zastavení, otevřená strana dveří |
| Odchylka | Původní hodnota, náhrada, důvod, datum a odkaz na důkaz |

U každé sporné hodnoty uvést **zaměřeno**, **převzato**, **odvozeno** nebo **odhad**. Ruční oprava je samostatný záznam, který může mít kterýkoli z těchto původů. Délku vždy popsat i koncovými body a rozlišit vodorovnou projekci od vzdálenosti po sklonu.

## Doporučené pořadí

1. **Zafixovat datum.** Oddělit stavební stav, dočasné uzavírky a provoz v konkrétní hodině. Nejdřív založit identitu stanice nezávislou na vydání jízdního řádu.
2. **Sjednotit souřadnice.** Převést GTFS a OSM z WGS84 i osy DTM do stejných lokálních metrů. Uchovat transformaci a vertikální referenci. U každého vstupu vzorkovat terén zvlášť.
3. **Sestavit graf.** Zachovat směry a tarifní hranice PID. Spárovat s OSM přes označení výstupu, účel a návaznost. Připustit více paralelních zařízení pro jednu logickou cestu. Křížení čar v půdorysu samo nevytváří spojení.
4. **Vyrovnat výšky.** Ukotvit koleje a vstupy. Podlahu nástupiště posadit nad kolej podle ověřeného profilu. Mezipatra řešit společně z počtů schodů, vodorovné délky a sklonu. Při rozporu ukázat rozdíl v řezu. Neposouvat zaměřenou kolej jen kvůli odhadu.
5. **Vytvořit prostory.** Rozšířit osy na chodby podle funkce. Sloučit styčné plochy na stejném patře. Vyříznout otvory pro schodiště a výtahy, napojit klenby a ověřit světlost v celé délce. Z průchozího objemu odečíst sloupy a vybavení.
6. **Odvodit herní data.** Jedna geometrie určí povrch pro chůzi, průchodnost NPC, kolize kamery, zvukové průchody i místa pro cedule. Zjednodušení pro horní pohled nesmí změnit dosažitelnost.
7. **Porovnat s důkazy.** Vytvořit půdorys po patrech, podélný řez a seznam nespárovaných prvků. Ruční opravy ověřit i při dalším sestavení.

## Kontroly před zařazením

- Projít matici vstup × směr × povolený výstup. Zvlášť projít bezbariérové cesty s vyřazenými schodišti. Při vypnutí výtahu přepočítat navigaci.
- Projet všemi spojeními v dovolených směrech s reálným poloměrem postavy. Zkusit přechod proti směru eskalátoru, zastavení na podestě, otočení a pohyb davu proti hráči.
- Zkontrolovat, že cedule vedou na dosažitelné cíle a ke správnému okraji nástupiště. U přestupu ověřit, že trasa zbytečně neopouští placený prostor.
- Při konfliktu, který mění dosažitelnost, označit dotčenou cestu k ruční kontrole. Nedoložené šířky a povrchy lze ponechat jako explicitní odhad.
