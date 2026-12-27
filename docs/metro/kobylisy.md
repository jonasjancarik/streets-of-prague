# Kobylisy · C · U675

[Wiki](README.md) · [Inventura](network.md) · [Metodika](reconstruction.md)

**Datum kontroly** 26. 12. 2026  
**Modelovaný stav a výluky** běžný provoz, stav od otevření 26. 6. 2004.  
**Stav** podklady shromážděny z PID a veřejných zdrojů. Průchod, provoz a výtvarná kontrola ve hře zatím chybí.

## Jak stanici poznat

Jedna široká klenba bez sloupů. Na stěnách žlutooranžové pásy s bílými zuby a tmavý pruh s názvem, nad nimi červená linka se svítidly. Západní tunel vede do podzemního vestibulu pod Kobyliským náměstím, východní do vestibulu u povrchu.

## Trasy

| Od | Do | Patro | Způsob a směr | Přístupnost |
|---|---|---|---|---|
| E1 | západní vestibul | 0 → −1 → −2 | 26 a 13 stupňů | ne |
| E2 | západní vestibul | 0 → −1 | 26 stupňů na podestu, dál chodbou | ne |
| E3 | západní vestibul | 0 → −2 | 27 stupňů | ne |
| E4, E5 | západní vestibul | 0 → −2 | 28 a 30 stupňů | ne |
| západní vestibul | nástupiště | −2 → −3 | eskalátory | ne |
| E7, E8 | východní vestibul | 0 → −1 | 18 a 20 stupňů | ne |
| východní vestibul | nástupiště | −1 → −3 | eskalátory | ne |
| E9 | nástupiště, východní konec | 0 → −3 | výtah přímo z ulice | ano |

Vše podle PID 24. 11. – 7. 12. 2026. 

## Geometrie a rozpory

| Veličina | Hodnota a původ | Volba pro hru a co ověřit |
|---|---|---|
| Eskalátory | PID má jednu vazbu na každém konci. [Wikipedie](https://cs.wikipedia.org/wiki/Kobylisy_(stanice_metra)) uvádí tři ramena v každém tunelu. | Modelovat dvakrát tři. Východní tunel překonává víc pater, časy průchodu v PID jsou 90 a 120 s. |
| Hloubka | [Metroskop](https://metroskop.cz/stanice/kobylisy) uvádí kolej 33,1 m pod povrchem (251 a 284 m n. m.). | Terén se na obou koncích liší, výšku vestibulů ověřit zvlášť. |
| Počet východů | PID má deset bodů včetně E6 a dvou záznamů E8, Wikipedie sedm východů. | Držet PID, dvojitý E8 neslučovat bez kontroly na místě. |
| Klenba | Ražená jednolodní stanice. Číselný profil jsme nenašli. | Šířku a vzepětí odvodit z os kolejí v DTM a ze snímků. |

## Obrazové reference

| Místo | Pozorování | Snímek | Co chybí |
|---|---|---|---|
| Osa nástupiště | Klenba s podhledem, holá podlaha, svítidla nad oběma hranami | [10. 9. 2023, TheTramly](https://commons.wikimedia.org/wiki/File:Kobylisy_2.jpg) | Druhý konec a podesta eskalátorů |
| Eskalátorový tunel | Barevné pásy pokračují i tady | [6. 1. 2023, 01x07x2022000](https://commons.wikimedia.org/wiki/File:Kobylisy,_eskal%C3%A1torov%C3%BD_tunel.jpg) | Určit, o který z tunelů jde |
| Stěna s názvem | Dvě oranžová pole, tmavý pruh, bílé zuby | [1. 1. 2014, Ralf Roletschek](https://commons.wikimedia.org/wiki/File:13-12-31-metro-praha-by-RalfR-128.jpg) | Novější detail |

Snímky slouží jen k porovnání, do repozitáře se nepřebírají.

## Ověření ve hře

- [x] Všechny povolené kombinace vstupů, směrů a výstupů, včetně přestupů (automatický test)
- [ ] Bezbariérové cesty nebo zdokumentované omezení
- [ ] Kolize, navigace, čitelnost cedulí a přechody mezi kamerami
- [ ] Pohled z očí, za postavou i shora při shodných podmínkách
- [ ] Nástup, výstup, dav, zvuk, uložení a obnovení
- [ ] Čas snímku, načítání a paměť na uvedeném stroji
