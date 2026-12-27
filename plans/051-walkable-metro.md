# 051 · Průchozí pražské metro

<!-- read_when: building station interiors, metro transfers, passengers or through journeys in native Rust -->

**Postaveno, zbývá doladění · 27. 12. 2026 · Native Rust · větev `codex/metro-3d`; obsahuje `rust-rc`, zpátky do ní ještě sloučená není**

[Metro wiki](../docs/metro/README.md) · [Inventura 58 stanic](../docs/metro/network.md) · [Referenční stanice](../docs/metro/namesti-miru.md)

## Co má hráč zažít

Na náměstí Míru sejdu z ulice, podle cedulí najdu směr do centra a už na eskalátoru uslyším vlak. Na nástupišti nechám lidi vystoupit, nastoupím a na Můstku přestoupím na B. Na povrchu vyjdu do správné ulice. Zvládnu to bez navigační šipky, bez střihu při změně patra a bez povinného výběru cíle v menu. Pro rychlé cestování zůstane možnost jízdu přeskočit.

Při rozhodování o detailech má přednost správná cesta, pak silueta prostoru, světlo a materiály, nakonec jednotlivé předměty. Odhad šířky chodby je přijatelný. Vymyšlený východ, výtah nebo průchod mezi dvěma patry by změnil cestu hráče.

## Stav k 27. 12. 2026

Všech 58 stanic je průchozích, vlaky v nich jezdí podle PID a na ulici se vychází bez střihu. Hotové kroky jsou níže odškrtnuté. Původní prototyp Náměstí Míru nahradila stanice z generátoru.

**Přibylo 27. 12.**

- Povrchy všech stanic mají textury kamene, betonu, smaltu a oceli, špínu a zaoblené hrany.
- Vstupy z ulice na [Náměstí Míru](../docs/metro/namesti-miru.md#vstupy-z-ulice) a [Můstku](../docs/metro/mustek.md#vstupy-z-ulice) jsou přestavěné podle fotek. Kde fotka chybí, je obklad podle sousedních vstupů.
- Třináct vstupů Můstku vycházelo dovnitř domů. Stojí teď na nejbližším volném chodníku.
- Zdi těchto vstupů zastaví hráče i chodce, dolů se jde jen otevřeným koncem.

**Co ještě chybí**

- Vstupy ostatních 56 stanic mají jen společnou jednoduchou podobu.
- Vedle některých vstupů Můstku je holá zeď domu a v Provaznické chybí přízemí. Nejspíš za to můžou krátké průchody v datech mapy, které vedly k původním místům vstupů. Bude potřeba mapu přepočítat.
- Hra se jednou při rychlém střídání vstupů na víc než minutu zastavila. Počítač měl málo volné paměti, příčina není potvrzená.
- Verze pro Mac nové vstupy nemá. Její spuštění ikonou a rychlost nikdo neověřil.
- Větev čeká na sloučení do `rust-rc`.
- Karty mají jen stanice z kapitol 1, 3 a 5. Ostatní stanice mají vzhled zapsaný v `pipeline/metro_styles.json`, ale bez karty.
- Rozměry chodeb, hal a šířky schodišť jsou většinou odhad.
- Vybavení je modelované v kódu, ne v Blenderu.
- Výkon je změřený jen na GeForce RTX 5060 Ti. Slabší počítač změřený není.
- Gamepad a dotykové ovládání ve stanicích nikdo nevyzkoušel.
- Umělecká díla ve stanicích chybí, dokud se nevyřeší práva.

## 1. Náměstí Míru jako měřítko kvality

**Nejbližší práce, v tomto pořadí**

1. [x] Doplnit [kartu stanice](../docs/metro/namesti-miru.md) o datované současné pohledy z vestibulu, z obou konců eskalátoru, ze středu lodi a od obou kolejí. Ke každému zapsat směr a viditelné prvky.
2. [x] V jednoduché šedé geometrii ověřit délku střední lodi, průhledy sedmi prostupy, tloušťku pilířů, náběhy kleneb a přechod do kolejového tunelu. Porovnat výšky s kolejemi a terénem v jednom souřadném systému.
3. [ ] Dokončit jeden opakovatelný úsek od středu lodi přes pilíř po kolejovou stěnu. Zblízka modelovat reliéf hliníku, spáry, broušený kov, hranu nástupiště, kolejnice, kabely a uchycení. V dálce přejít na normálové mapy. Při chůzi sledovat odlesky a třpyt hran.
4. [x] Porovnat předpočítané nepřímé světlo, kontaktní stíny a lokální odrazy se současným rendererem. Oddělit stálá svítidla od pohyblivého vlaku. Ověřit expozici při výstupu za dne i v noci.
5. [x] Rozšířit ověřený úsek, doplnit pohyblivé stupně a madla se společnou rychlostí, čitelné směry, výstupy a vybavení. Zachovat plynulou kolizní plochu pod stupni.
6. [x] Zopakovat průchod z každého vstupu, změřit dobu snímku, paměť a načítání. Zapsat, co lze převzít do stavebnice a co patří jen této stanici.

**Hotovo, když** hráč z běžné výšky očí pozná stanici i se zakrytým názvem, z cedulí vybere správnou kolej a cestou zpět najde určený východ. Shora zůstanou vidět všechny průchody i hráč pod klenbou. Výsledek porovnat s výchozími snímky za stejných podmínek.

## 2. Generátor a společná knihovna

- [x] Převést data podle [postupu rekonstrukce](../docs/metro/reconstruction.md) do verzovaného popisu stanice. Ruční opravy ukládat samostatně podle stabilních ID. Změna jízdního řádu nesmí smazat geometrii zavřené stanice.
- [x] Z téhož popisu odvodit vykreslování, kolize, pěší síť, místa nástupu, viditelnost a akustické prostory. Uložit diagnostický půdorys a podélný řez.
- [x] Vyrobit stavebnici kleneb, stropů, pilířů, portálů, schodišť, eskalátorů, výtahů a povrchových vstupů. Vyzkoušet ji nejprve na druhé stanici bez kopírování kódu Náměstí Míru.
- [ ] Přestavět vstupy z ulice podle fotek. Hotové jsou Náměstí Míru a Můstek, zbývá 56 stanic.
- [ ] V Blenderu připravit nejprve prvky, které hráč míjí zblízka. U každého evidovat rozměry, materiálové varianty, kolizi a vzdálenost, kdy zmizí detail. Začít označovačem, zábradlím, lavičkou, svítidlem, automatem a vitrínou.
- [x] Generovat značení z dosažitelných cílů. Ověřit háčky, čárky, šipky z obou přístupů, názvy ulic, přestupy, výluky i oba směry linky.

**Hotovo, když** čisté sestavení dvakrát vytvoří totožný výsledek, ruční oprava přežije aktualizaci vstupu a chybná návaznost se objeví v reportu s ID stanice i sporného úseku.

## 3. Pět zkoušek odlišné architektury

| Stanice | Co musí stavebnice zvládnout | Ověření ve hře |
|---|---|---|
| I. P. Pavlova | Nízký strop, opakování sloupů, hustý provoz | Z každého vchodu najít obě koleje, projít i při frontě |
| Kobylisy | Velký souvislý klenutý prostor | Z obou konců se správně čte měřítko, osvětlení ani detaily neskáčou |
| Bořislavka | Moderní povrchy, světla a návaznosti | Ověřit vizuální odlišnost a každou doloženou bezbariérovou trasu |
| Vyšehrad | Denní světlo, průhledy, vazba na okolí | V obou směrech otestovat hranici interiéru a města, déšť a noc |
| Můstek | Dvě linky, přestupní patro a více východů | A → B i B → A bez návratu na povrch, včetně opačných směrů jízdy |

Pro každou vyplnit [kartu](../docs/metro/template.md). Tato šestice slouží k ověření konstrukcí. Pro první jízdu vybrat **sousední** stanice, aby mezi nimi nechyběly zastávky.

## 4. Plynulé propojení s městem

- [x] Zachovat jednu postavu a čas. Provést hráče skutečným otvorem v terénu, řešit kameru na schodech, za pilíři i pod nízkým stropem a umožnit návrat jiným výstupem.
- [x] Rozdělit scénu na viditelné prostory spojené průchody. Za zatáčkou skrýt drahou kresbu města, zachovat chod simulace. Načítat cílovou ulici před dosažením vrcholu schodiště.
- [x] Uložit stanici, patro a bezpečné místo. Po změně dat obnovit hráče na nejbližší platné ploše. Ověřit načtení během sestupu i po výstupu.

**Hotovo, když** se lze otočit v libovolném místě vstupu bez zmizení podlahy, přepnout všechny tři kamery bez průhledu skálou a dojít zpět do stále běžícího města.

## 5. Jízda od nástupiště k nástupišti

První úsek A navrhuji **Jiřího z Poděbrad – Náměstí Míru – Muzeum**. Vyžaduje dvě další stanice. V Muzeu začít částí A, návaznost C otevřít po ověření přestupu.

- [x] Sladit koleje, hrany, brzdění, délku soupravy a polohy dveří. Začít soupravou 81-71M, následně připravit M1 pro C. Použít stávající čas, tarif, kontroly a jízdní řády.
- [x] Vyřešit stojícího hráče na pohyblivé podlaze, přechod přes práh, správnou stranu dveří, zavření a odmítnutí nástupu za pohybu.
- [x] Načíst další stanici během jízdy. Pomalé načtení nesmí odhalit prázdný svět. Ověřit uložení ve voze a shodný čas i cenu při přeskočení.

**Hotovo, když** lze ujet dvě zastávky, vystoupit, počkat na opačný spoj a vrátit se bez duplikace postavy, jízdného nebo vlaku.

## 6. Cestující a zvuk

- [ ] Rozdělit poptávku podle času a dostupných průzkumů. Simulovat řady u dveří, prostor pro vystupující, čekání na další spoj a předcházení na eskalátoru. V dálce zachovat počty a cíle bez nákladné animace.
- [x] Navrhnout akustiku zvlášť pro ulici, vestibul, eskalátor, nástupiště, tunel a vůz. Přes průchody měnit útlum a dozvuk. Navázat motor, brzdění, výstrahu a hlášení na skutečné události.
- [x] Ověřit původ a podmínky použití nahrávek. Pro každou zvukovou informaci důležitou pro orientaci mít také vizuální signál.

**Hotovo, když** je vlak slyšet dřív, než je vidět, cestující po příjezdu uvolní dveře a ani ve špičce se přestup trvale nezablokuje.

## 7. Všech 58 stanic

Postupovat po souvislých úsecích linek. Dříve než otevřeme přestup, ověřit obě navazující části stanice. Sledovat zvlášť kompletnost podkladů, průchodnost, provoz a výtvarnou kontrolu. U Muzea, Můstku a Florence počítat jeden komplex s více linkami. Neúplný zdroj zaznamenat do karty a dočasně zachovat rychlou jízdu.

**Hotovo, když** každá položka inventury má výsledek testu pro všechny otevřené vstupy a směry, každá dostupná přestupní cesta funguje v obou povolených směrech a nejsou nutné ruční zásahy během běžné jízdy.

## 8. Individuální úpravy a vydání

Doplnit místní dominanty, umělecká díla s vyřešenými právy, dobové varianty vybavení, opotřebení a atypické stanice. Poměr 80 % společné práce a 20 % individuální je pracovní odhad. Upravit ho podle skutečných nákladů prvních šesti stanic.

Každou změnu porovnat za stejných podmínek ve výšce očí, za postavou a v běžném pohledu shora. Měřit medián, p95 a p99 času snímku, maximum při přechodu, špičku paměti GPU a čas prvního načtení. Rozpočty pro jednotlivé stroje stanovit podle měření první stanice. Zvlášť prověřit slabší hardware, špičku na Můstku a současný výhled na město z Vyšehradu. Snímky a místní protokoly patří do ignorovaných složek podle pravidel projektu.

Souvislosti s dalšími plány najdete v [detailu podle kamery](049-one-city-for-every-camera.md), [výkonu města](043-rust-city-performance.md) a [populaci během jízdy](044-train-pedestrians.md).
