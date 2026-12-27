# Jiřího z Poděbrad · A · U209

[Wiki](README.md) · [Inventura](network.md) · [Metodika](reconstruction.md)

**Datum kontroly** 26. 12. 2026  
**Modelovaný stav a výluky** stav po rekonstrukci. Stanice byla zavřená od 14. 1. do 2. 11. 2023, výtah funguje od 2. 7. 2024.  
**Stav** podklady shromážděny z PID a veřejných zdrojů. Průchod, provoz a výtvarná kontrola ve hře zatím chybí.

## Jak stanici poznat

Zlaté čočky s pásem tmavě tyrkysových, pilíře z pískového kamene a tmavá klenba střední lodi se zapuštěnými světly. Informační systém je černý. Střední loď je krátká. Nahoru vede jediný eskalátorový tunel ze západního konce, výtahy jsou na východním.

## Trasy

| Od | Do | Patro | Způsob a směr | Přístupnost |
|---|---|---|---|---|
| E1 | vestibul | 0 → −1 | 37 stupňů, eskalátor jen nahoru | ne |
| E2 | vestibul | 0 → −1 | 29 stupňů | ne |
| E3 | vestibul | 0 → −1 | 26 stupňů | ne |
| E4 | vestibul | 0 → −1 | 29 stupňů | ne |
| E5 | vestibul | 0 → −1 | 37 stupňů, eskalátor jen dolů | ne |
| vestibul | střední loď | −1 → −2 | eskalátory, v PID jeden záznam | ne |
| E6 | východní část nástupiště | 0 → −1 → −2 | dva výtahy za sebou s chodbou | ano |

Vše podle PID 24. 11. – 7. 12. 2026. Průběh rekonstrukce shrnuje [ČT24, 2. 11. 2023](https://ct24.ceskatelevize.cz/clanek/regiony/stanice-jiriho-z-podebrad-se-otevrela-po-rekonstrukci-zbyva-zprovoznit-vytahy-488).

## Geometrie a rozpory

| Veličina | Hodnota a původ | Volba pro hru a co ověřit |
|---|---|---|
| Střední loď | [Wikipedie](https://cs.wikipedia.org/wiki/Ji%C5%99%C3%ADho_z_Pod%C4%9Bbrad_(stanice_metra)) i [Metroskop](https://metroskop.cz/stanice/jiriho-z-podebrad) uvádějí 34 m a Wikipedie sedm párů prostupů. | Vychází rytmus necelých 5 m, hustší než na sousedních stanicích. Ověřit, zda všechny prostupy leží v těchto 34 m. |
| Délka | Stanice 107 m (Wikipedie), nástupiště 91 m (Metroskop). | Délku hrany srovnat se soupravou, pět vozů se do 91 m nemusí vejít. |
| Hloubka | Metroskop 47,4 m ke koleji (217 a 264 m n. m.), Wikipedie 45 m. | Výchozí 47,4 m. |
| Eskalátor | Wikipedie uvádí délku 73 m. | Při sklonu 30° převýšení 36,5 m. Zbytek k ulici překonávají schodiště a výška vestibulu. |

## Obrazové reference

| Místo | Pozorování | Snímek | Co chybí |
|---|---|---|---|
| Střední loď | Tmavý strop, zapuštěná světla, kamenné pilíře se šikmým bokem, tyrkysový náběh | [12. 4. 2026, ROPID](https://commons.wikimedia.org/wiki/File:Ji%C5%99%C3%ADho_z_Pod%C4%9Bbrad_Platform.jpg) | Pohled opačným směrem |
| Nástupiště podél koleje | Čočky přecházejí ze zlaté do tmavě modré, světla ve stropě nad hranou | [2. 11. 2023, Draceane](https://commons.wikimedia.org/wiki/File:Ji%C5%99%C3%ADho_z_Pod%C4%9Bbrad,_stanice_po_rekonstrukci,_2023_(17).jpg) | Druhá kolej |
| Stěna s názvem | Čtyři řady modrých čoček, světlý kamenný sokl | [27. 11. 2023, ROPID](https://commons.wikimedia.org/wiki/File:Ji%C5%99%C3%ADho_z_Pod%C4%9Bbrad_-_detail.jpg) | Měřítko čočky |
| Eskalátorový tunel | Zlatohnědé podélné lamely po celém obvodu | [8. 9. 2024, VANOCE2022](https://commons.wikimedia.org/wiki/File:Zizkov_Television_Tower_%26_Church_of_the_Sacred_Heart_(Prague-Vinohrady)_20240908_115348.jpg) | Horní a dolní podesta |

Snímky slouží jen k porovnání, do repozitáře se nepřebírají.

## Ověření ve hře

- [x] Všechny povolené kombinace vstupů, směrů a výstupů, včetně přestupů (automatický test)
- [ ] Bezbariérové cesty nebo zdokumentované omezení
- [ ] Kolize, navigace, čitelnost cedulí a přechody mezi kamerami
- [ ] Pohled z očí, za postavou i shora při shodných podmínkách
- [ ] Nástup, výstup, dav, zvuk, uložení a obnovení
- [ ] Čas snímku, načítání a paměť na uvedeném stroji
