# I. P. Pavlova · C · U190

[Wiki](README.md) · [Inventura](network.md) · [Metodika](reconstruction.md)

**Datum kontroly** 26. 12. 2026  
**Modelovaný stav a výluky** běžný provoz, bezbariérová od 31. 8. 2015.  
**Stav** podklady shromážděny z PID a veřejných zdrojů. Průchod, provoz a výtvarná kontrola ve hře zatím chybí.

## Jak stanici poznat

Nízký lamelový strop a dvě řady tmavých šestibokých sloupů. Za kolejemi světlý mramor. Všechny cesty po schodech se sbíhají v jednom velkém vestibulu a odtud vede jediný eskalátorový tunel na severní konec nástupiště. Výtah je na opačném, jižním konci.

## Trasy

| Od | Do | Patro | Způsob a směr | Přístupnost |
|---|---|---|---|---|
| E1 | vestibul | 0 → −1 | 38 stupňů, eskalátor jen nahoru | ne |
| E2 | vestibul | 0 → −1 | 35 stupňů | ne |
| E3 | vestibul | 0 → −1 | 36 stupňů, eskalátor jen dolů | ne |
| E4 | vestibul | 0 → −1 | 32 stupňů | ne |
| vestibul | nástupiště, severní konec | −1 → −2 | eskalátory, v PID jeden záznam | ne |
| E5 | nástupiště, jižní konec | 0 → −1 → −2 | dva výtahy za sebou, mezi nimi chodba | ano |

Vše podle PID 24. 11. – 7. 12. 2026. 

## Geometrie a rozpory

| Veličina | Hodnota a původ | Volba pro hru a co ověřit |
|---|---|---|
| Eskalátory k nástupišti | Jedna vazba v PID, [Wikipedie](https://cs.wikipedia.org/wiki/I._P._Pavlova_(stanice_metra)) uvádí čtyři ramena. | Modelovat čtyři. Ověřit obvyklé směry. |
| Hloubka | [Metroskop](https://metroskop.cz/stanice/i-p-pavlova) uvádí kolej 20,8 m pod povrchem (215 a 236 m n. m.), Wikipedie jámu hlubokou 19 m. | Výchozí 20,8 m ke koleji. Převýšení eskalátorů spočítat až z výšky vestibulu. |
| Sloupy | Wikipedie je popisuje jako šestiboké. Na snímku stojí ve dvou řadách. | Rozteč a průměr doměřit z podkladu s měřítkem. |
| Výška stropu | Zdroj s číslem jsme nenašli. | Odhad z fotografie asi 3,3 m. |

## Obrazové reference

| Místo | Pozorování | Snímek | Co chybí |
|---|---|---|---|
| Osa nástupiště | Tmavé sloupy, dřevěné lavice, dvě podélné řady svítidel, světlý podhled | [24. 2. 2024, 01x07x2022000](https://commons.wikimedia.org/wiki/File:I._P._Pavlova_(metro_station)_IMG_2766.JPG) | Snímek k eskalátorům a od nich |
| Stěna za kolejí | Světlé desky v dolní části, nad nimi tma | [24. 2. 2024, 01x07x2022000](https://commons.wikimedia.org/wiki/File:I._P._Pavlova_(metro_station)_IMG_2763.JPG) | Kolmý pohled s nápisem |

Snímky slouží jen k porovnání, do repozitáře se nepřebírají.

## Ověření ve hře

- [x] Všechny povolené kombinace vstupů, směrů a výstupů, včetně přestupů (automatický test)
- [ ] Bezbariérové cesty nebo zdokumentované omezení
- [ ] Kolize, navigace, čitelnost cedulí a přechody mezi kamerami
- [ ] Pohled z očí, za postavou i shora při shodných podmínkách
- [ ] Nástup, výstup, dav, zvuk, uložení a obnovení
- [ ] Čas snímku, načítání a paměť na uvedeném stroji
