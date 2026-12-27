# Vyšehrad · C · U527

[Wiki](README.md) · [Inventura](network.md) · [Metodika](reconstruction.md)

**Datum kontroly** 26. 12. 2026  
**Modelovaný stav a výluky** běžný provoz, povrchová stanice na předmostí Nuselského mostu.  
**Stav** podklady shromážděny z PID a veřejných zdrojů. Průchod, provoz a výtvarná kontrola ve hře zatím chybí.

## Jak stanici poznat

Denní světlo, prosklené boky a výhled přes Nuselské údolí. Nízký lamelový strop pod vozovkou magistrály, na každém nástupišti řada tenkých tmavých sloupů. Nástupiště jsou **boční** a směr se volí už při vstupu.

## Trasy

| Od | Do | Patro | Způsob a směr | Přístupnost |
|---|---|---|---|---|
| E1 | kolej 1 | 0 | rovně přes vestibul | ano |
| E2 | kolej 2 | 0 | rovně přes vestibul | ano |
| kolej 1 | podchod | 0 → −1 | 20 stupňů | ne |
| podchod | kolej 2 | −1 → 0 | 20 stupňů | ne |

Vše podle PID 24. 11. – 7. 12. 2026. 

## Geometrie a rozpory

| Veličina | Hodnota a původ | Volba pro hru a co ověřit |
|---|---|---|
| Přístupnost | PID označuje oba vstupy jako bezbariérové. [Wikipedie](https://cs.wikipedia.org/wiki/Vy%C5%A1ehrad_(stanice_metra)) uvádí bez omezení jen směr Háje a u druhého směru cestu pouze k hotelu. | Ve hře dovolit rovný vstup na obě strany, cestu ulicí mezi nimi ověřit. Přes podchod bezbariérově projít nelze. |
| Výška | [Metroskop](https://metroskop.cz/stanice/vysehrad) má kolej i terén ve 235 m n. m. | Stanici navázat na mostovku a její výšku z herního terénu, ne na plochý podklad. |
| Hranice s městem | Stěny jsou průhledné, město musí zůstat vykreslené. | Zvláštní test výkonu: pohled z nástupiště na údolí. |
| Sloupy | Na snímcích jedna řada na každém nástupišti. | Rozteč doměřit z mostní konstrukce. |

## Obrazové reference

| Místo | Pozorování | Snímek | Co chybí |
|---|---|---|---|
| Nástupiště podél hrany | Tenké tmavé sloupy, lamelový strop, protější nástupiště | [31. 12. 2013, Ralf Roletschek](https://commons.wikimedia.org/wiki/File:13-12-31-metro-praha-by-RalfR-018.jpg) | Současný denní snímek |
| Pohled přes koleje | Prosklená stěna, zeleň za ní, tmavé kolejiště | [5. 7. 2012, IngolfBLN](https://commons.wikimedia.org/wiki/File:Praha_-_Metro_-_Vy%C5%A1ehrad_(7504079024).jpg) | Západní strana s panoramatem |

Snímky slouží jen k porovnání, do repozitáře se nepřebírají.

## Ověření ve hře

- [x] Všechny povolené kombinace vstupů, směrů a výstupů, včetně přestupů (automatický test)
- [ ] Bezbariérové cesty nebo zdokumentované omezení
- [ ] Kolize, navigace, čitelnost cedulí a přechody mezi kamerami
- [ ] Pohled z očí, za postavou i shora při shodných podmínkách
- [ ] Nástup, výstup, dav, zvuk, uložení a obnovení
- [ ] Čas snímku, načítání a paměť na uvedeném stroji
