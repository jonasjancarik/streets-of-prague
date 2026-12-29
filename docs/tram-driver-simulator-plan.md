# Tramvajová služba v Praze

Návrh pro Streets of Prague, prosinec 2026. První hratelný úsek bych postavil
na **Škodě 15T na devítce z Anděla na Národní třídu směrem na Spojovací**.
Hráč převezme rozjetou službu ve stojícím voze, odjede pět mezizastávkových
úseků a předá řízení zpět. Obě střídání jsou hranice herní lekce. Skutečná
střídací místa tím netvrdíme. Cílem celé hry je zvládnout službu od výpravny
po předání nebo zatažení do vozovny.

Jak poznáme, že to funguje? Na Újezd přijedu s náskokem. V zrcátku vidím,
že k posledním dveřím někdo ještě nastupuje. Počkám. Mezitím skončí volno
pro můj směr. Dveře jsou zavřené, odjezdový čas minul, ale pořád stojím.
Po uvolnění cesty projedu na most. Rozbor mi ukáže, kolik času zabral nástup
a kolik čekání na signál. Za bezpečné čekání mě hra netrestá. To je scénář
pro zkoušku systému, přesné umístění signalizace ještě vyžaduje průzkum.

## Co skutečně dělá řidič

Opírám se o veřejnou kopii [pražského předpisu D 1/2](https://www.prazsketramvaje.cz/obrazky/stahuj/testy/predpis_d1-2_20260201.pdf)
s účinností od 1. 9. 2025, soubor označený 20260201. Čísla paragrafů níže
odkazují na tuto verzi. Interní změny, místní příkazy a konfiguraci konkrétních
vozů neznáme. Je to podklad pro hru, nikoli výcvikový předpis.

| Fáze a podklad | Práce řidiče | Jak ji bude hráč poznávat |
|---|---|---|
| Nástup (§§ 5, 11–14, 19, 31) | Převezme podklady, zjistí službu, pořadí, vůz, časy a změny v provozu. | Na kartě služby vidím výjezdovou kolej, trasu, výluku, střídání a přestávku. Z mapy si mohu předem projít problematické uzly. |
| Převzetí ve vozovně (§§ 31–32) | Ověří označení, stav vozu, brzdy, vybavení včetně písku, výstražné vesty a stavěcího klíče, zkontroluje odbavovací zařízení. Závadu zaznamená a hlásí depu. | Obchůzka z pohledu chodce, oživení stanoviště, kontrola světel, dveří a brzd. Nález poškození může vést k výměně vozu. Zkrácená hra začíná s prověřeným vozem. |
| Střídání na trati (§ 31) | Přebírá klíče a informace o závadách a situaci na trati. Na nejbližším obratišti doplní kontroly a dokumentaci. | Předchozí řidič mi například řekne o poruše označovače. Vůz si ponechá cestující, závadu i zpoždění. |
| Výjezd a jízda (§§ 24–26, 33–34) | Sleduje rozhled, odstup, koleje, trolej, chodce, silniční provoz, rychlost a adhezi. Zná trasu a předvídá místo brzdění. | Už před obloukem volím výběh. Sleduji auto odbočující přes kolej i zadní část předchozího vlaku. Na mokru potřebuji jinou rezervu. |
| Křižovatka (§§ 29–30, 42–49) | Ověřuje postavení výhybky, její zajištění podle typu, signál pro vlastní směr a volnost cesty. | Na palubním systému je plánovaný směr, venku skutečná poloha jazyků a příslušná návěst. Volno přes křižovatku samo o sobě nepotvrzuje správnou cestu. |
| Zastávka (§§ 27–28, 51) | Rozlišuje druh zastávky, místo čela, obsazení předchozím vlakem, nástup z vozovky a případné garantované přestupy. | Sleduji konkrétní označník, dveře a prostor podél vozu. Změna lidí na nástupišti mění čas pobytu. |
| Pravidelnost (§§ 14–16, 33) | Porovnává odjezd s vozovým jízdním řádem. Při zdržení ovlivňujícím přestávku řeší další postup s dispečinkem. | Vidím čas, odchylku a nejbližší kontrolní bod. Zpoždění se přenáší na další zastávku, na obratišti mohu využít rezervu. |
| Mimořádnost (§§ 32–36) | Zjišťuje příčinu, komunikuje s dispečinkem a cestujícími, při odklonu doplňuje nejasné informace o trase. | Volím hlášení podle situace, dostanu konkrétní pokyn. Změní se cesta, transparent, hlášení i cíle lidí ve voze. |
| Obrat a konec (§§ 11, 31, 35, 40) | Rozlišuje pokračování na další spoj, vystřídání a zatažení. Předává informace a uzavírá záznamy. | Projedu smyčku, změním cíl, čerpám přestávku, případně zkontroluji salon, odstavím vůz a předám závady. |

Praktické detaily doplňuje [rozhovor s řidičem o předávání výkazu](https://informujte.cz/jaky-je-zivot-ridice-tramvaje-rozhovor-s-tomasem-kucerou/)
a [reportáž z výjezdu z Pankráce](https://svetmotoru.auto.cz/clanek/servis/5145/jak-se-zije-ridici-tramvaje-na-petniku-nezastavim.html).
Obě jsou starší. Použil bych je pro situace a dialog, podobu dnešních dokladů
bych ověřil. [DPP popisuje deset týdnů kurzu](https://www.dpp.cz/chci-do-dpp)
včetně nauky o voze, předpisů a znalosti linek. Tomu odpovídají tři herní
lekce — ovládání vozu, čtení tratě, služba s cestujícími.

### Odbavení jedné zastávky

1. **Rozhodnout o zastavení.** Rozlišit stálou, občasnou, manipulační a na
   znamení. U poslední prověřit i osobu v prostoru zastávky, požadavek zevnitř,
   žádost o plošinu či kočárek a nefunkční tlačítka. Kompletní podmínky převzít
   z § 27 odst. 14. Do pilotu nevkládat fiktivní zastávku na znamení.
2. **Přistavit vůz.** První vlak míří čelem k označníku. Druhý a další
   zohledňují typ nástupiště, prostor dveří a pravidla opakovaného zastavení.
   Posuzovat polohu čela i každých dveří vůči hraně. Přejetí nezachraňovat
   automatickým couváním.
3. **Zajistit a uvolnit.** U 15T vyžadovat stání a parkovací polohu řadiče.
   Při běžné poptávce se otevřou vyžádané dveře. Odlišit centrální otevření,
   například při žádosti nevidomého o nástup (§ 27 odst. 11).
4. **Sledovat pohyb.** Výstup má prostor před nástupem. Větší skupina,
   zavazadla, kočárek či vozík prodlužují obsazení konkrétních dveří.
   Žádost o pomoc, nasazení a uklizení plošiny jsou samostatné děje.
   [Výňatek z přepravních podmínek DPP](https://www.dpp.cz/cs/data/zadost-o-povinne-poskytovane-informace-dle-zakona-c-106-1999-sb/2026/2026_05_26/SPP_vynatek.pdf#page=2)
   popisuje komunikaci při nástupu a žádost před výstupem.
5. **Ukončit výměnu.** Zvuková i světelná výstraha před zavřením trvá
   nejméně tři sekundy (§ 51 odst. 12). Rozlišit povel, pohyb křídel a
   potvrzený zámek. Překážka u jedněch dveří nesmí zmizet po doběhnutí času.
6. **Ověřit odjezd.** Zkontrolovat nástupní stranu po celé délce, indikaci
   zavření a znovu bok. Když výhled nestačí, § 27 odst. 13 počítá i s osobní
   kontrolou venku. Zajistit vhodný pohled v kabině, zastávkové zrcadlo nebo
   možnost vystoupit. Hra nemá předstírat, že zná směr hráčových očí. Učit
   kontrolu pomocí viditelné situace, ne bodů za stisk tlačítka pohledu.

### Čas, dispečink a důsledky

Podle § 16 odst. 2 je při odjezdu z nástupní zastávky interval přesnosti
0 až +59 s, z určené nácestné 0 až +179 s. Záporná odchylka znamená nadjetí.
Proto evidovat **skutečný odjezd**, nikoli čas otevření dveří. U ostatních
míst lze ukázat odhad. Nevydávat každou minutu z veřejného jízdního řádu
za závazný služební údaj. Prahy ukládat s verzí pravidel.

Přerušení provozu je jiná událost než běžné zpoždění. Podle § 33 odst. 3
při skutečném nebo očekávaném zdržení přes 179 s hlásí přerušení první
vlak. Další zjišťují příčinu a informují cestující. Další důvody hlášení
mají vlastní pravidla (§ 33 odst. 2). Nezavádět univerzální tříminutový
odpočet pro nehody. [Příklad DPP s výměnou vozu kvůli dveřím](https://www.dpp.cz/data/leaflets/documents/2022-11-28-08-06-53_DP-kontaktlistopad-2022-web.pdf#page=3)
je dobrá předloha pro pozdější scénář.

| Scénář | Co se skutečně změní ve hře | Podmínka úspěchu |
|---|---|---|
| Auto blokuje kolej | Za hráčem se tvoří fronta. Dispečer zná místo, směr, pořadí a příčinu. | Vůz bezpečně stojí, správný účastník komunikuje, cestující dostanou informaci a po odstranění překážky lze pokračovat. |
| Nefunkční dveře | Číslo dveří na displeji odpovídá místu uvíznutí. Rozjezd je blokován při chybějícím zajištění. | Hráč nahlásí závadu, dispečink zařídí vystoupení a výměnu. Bez simulace neověřeného nouzového postupu. |
| Odklon | Pokyn změní budoucí sled hran a zastávek. Lidé s vynechaným cílem potřebují alternativu. | Směr, hlášení, tabule a odjezdová data se shodují. Původní spoj nepokračuje jako druhý vůz. |
| Prudké brzdění kvůli chodci | Záznam obsahuje okamžik vstupu do dráhy, rychlost, rozhled a reakci. | Rozbor rozliší nutný zásah od pozdního nájezdu. Žádná automatická pokuta za nouzové brzdění. |

## Na čem stavět v repozitáři

Primární návrh míří na nativní Rust. Běžnou hru a krátkou zakázku zachovat.
Prohlídka zdrojů a dat neověřuje aktuální běh hry na zařízení.

| Dnešní základ | Rozšíření |
|---|---|
| [Ruční jízda](rust-tram-driving.md) a [převzetí](../rust/crates/sop-native/src/native_tram_driver_main.rs) mají F, opuštění řidičem, trestný čin a vyřazení z jízdního řádu. | Přidat samostatné služební střídání. Řízení přechází AI → hráč → AI u téhož TramId. Zachovat spoj, osazenstvo, provozní čas a vozidlo na odjezdových tabulích. |
| [Krátká směna](rust-native-tram-shift.md) odměňuje pět různě pojmenovaných zastávek s časovým limitem. | Nová služba má předepsaný sled návštěv. Stejný název na zpáteční cestě je legitimní. Chybnou zastávku neuznávat. Sloužit lze i bez předchozí krádeže. |
| [Drive a TrackNet](../rust/crates/sop-core/src/trams/manual.rs) mají volbu větve, jednoduchá zrychlení, příznak dveří a kontrolu odstupu. | Oddělit žádaný tah od skutečného pohybu a určení trasy od stavu výhybky. Zachovat jediné umístění soupravy přes Service a stejné kolizní díly. Prověřit, kde dnešní ochrana odstupu skryje chybu hráče. |
| [Síť a cestující](rust-native-all-trams.md), [obsluha cestujících](../rust/crates/sop-native/src/native_tram_passengers.rs), [dav](../rust/crates/sop-native/src/native_crowd/tram.rs) | Zachovat identitu lidí. Přidat cíle, žádosti a fronty na úrovni dveří. Vzdálené cestující počítat souhrnně, v zorném poli zachovat návaznost pohybu a skutečné obsazení prahu. |
| [Modely](../rust/crates/sop-world/src/models/tram_service.rs), [vykreslení](../rust/crates/sop-render/src/tram_service.rs), [troleje](../rust/crates/sop-world/src/tram_wires.rs), [zvuk](../rust/crates/sop-native/src/audio/tram.rs) | Prověřit stávající geometrii, kameru, nahrávky a světla. Detailní kabinu načítat jen pro ovládaný vůz. Respektovat kontrolní součty a verze balíku modelů. |
| Dosavadní uložení nepřenáší aktivní řízení. | Pro pilot návrat do lekce od začátku. Poté kontrolní bod ve stanici s verzí dat, službou, stavem vozu, lidmi, časem a dispečinkem. Při neshodě nabídnout nový začátek bez poškození běžné pozice. |

## Pilotní trať a data

V místním `public/data/praha_now/lines.json` je 37 záznamů tras. Vybraná
devítka už má pokrytí v testech s T15. Vzdálenosti jsou rozdíly hodnot
v `stops` po trase směrem od Řep. Jde o konkrétní verzi herní Prahy.

| Zastávka | Kód v datech | Od začátku lekce | Co zde při průzkumu ověřit |
|---|---|---:|---|
| Anděl | A | 0 m | Místo předání, poloha čela a první volba cesty |
| Arbesovo náměstí | A | 491,2 m | První samostatné brzdění, nástupní hrana |
| Švandovo divadlo | A | 751,1 m | Krátký rozestup zastávek, viditelnost zadních dveří |
| Újezd | B | 983,9 m | Výhybky, směry volna a průjezd k mostu |
| Národní divadlo | A | 1 791,4 m | Přechod z mostu do uzlu, přesná strana a poloha zastávky |
| Národní třída | A | 2 231,0 m | Dojezd, předání AI a další zastávka Lazarská |

Kontrola topologie — sjednocením shodných souřadnic všech tras a počítáním
různých následujících bodů jako v TrackNet vychází od metru 7 806,7 do
10 037,7 celkem **13 bodů s více výstupy** před filtrováním směru. Pět leží
mezi metry 8 819 a 8 863. Pole `turns` této linky je prázdné. Z žádného
z těchto počtů nelze odvodit počet fyzických výhybek. Podobně `speed`
obsahuje i změny po čtyřech metrech. Nekreslit podle nich automaticky značky.

1. Zafixovat verzi mapy a datum. Vygenerovat schéma s čísly hran, směry,
   souběhy, body čela a průjezdem posledního podvozku. Ručně projít 13 míst,
   doplnit i neviditelné větve mimo veřejné linky, sjezdy a prostá křížení.
2. Pro každý směr zaznamenat polohu stopčáry, signálů, kontaktních míst,
   návěstí, rychlostních omezení, přechodů, nástupišť, sklonu a trolejových
   úseků. Vést zdroj, datum, míru jistoty a poznámku k výluce. Neznámé
   časování semaforů výslovně označit jako herní. Ověřit výhled z kabiny.
3. Z [dat PID](https://pid.cz/o-systemu/opendata/) načíst jednorázový snímek
   GTFS. Pro den použít kalendář s výjimkami, pro spoj `trips`, `stop_times`,
   `stops` a `shapes`. Přiřazovat podle směru, pořadí a geometrie. Ošetřit
   časy po půlnoci přes 24 h. Odlišnosti od mapy vypsat, nevynucovat nejbližší
   kolej. Uvést autora a změny podle licence konkrétní sady.
4. `perHour` určuje nabídku, nedává rozpis práce konkrétního řidiče.
   [Specifikace PID](https://pid.cz/en/opendata/) omezuje význam `block_id`
   na pokračování bez přestupu. Vybrat jeden spoj a nahradit odpovídající
   plánované vozidlo v simulaci. Službu s přestávkami, obraty a střídáním
   sestavit autorsky, dokud nebude ověřený vozový jízdní řád.

## Simulace 15T

[Výrobce](https://www.skodagroup.com/cs/reference/tramvaj-forcity-alfa-praha)
uvádí délku 31,4 m, tři články, čtyři otočné podvozky, šest dvoukřídlých
dveří a bezpřevodový pohon. Pro ovládání je mimořádně užitečná
[učebnice 15T z roku 2012](https://www.prazsketramvaje.cz/obrazky/stahuj/testy/ucebnice_15t.pdf).
Níže popsané funkce odpovídají této předloze. Před dokončením kabiny zvolit
jednu sérii a ověřit změny softwaru, ovladačů, zrcátek a kamer na stejném voze.

### Jak má působit řízení

- **Řadič.** Plynulé zadání síly vpřed, výběh v nule, vzad plynulé brzdění,
  výrazné polohy pro zvláštní funkce a parkování. Analogová osa přímo,
  na klávesnici plynulý pohyb páky s rychlým návratem do nuly a samostatným
  nouzovým povelem. Viditelná poloha i skutečný tah. V lekci lze ukázat
  brzdnou rezervu, v plném režimu číst trať a přístroje.
- **Podélná dynamika.** V pevném kroku počítat sílu pohonu, brzdy, odpory
  a složku tíhy po svahu. Omezit tah výkonem a adhezí, přidat náběh síly,
  zatížení lidmi, skluz při rozjezdu, smyk při brzdění a účinek písku.
  Sklon získat z vyhlazené nivelety koleje, včetně mostu. Články klást podle
  polohy podvozků, ověřit přesahy skříně a průjezdní profil v obloucích.
- **Brzdění.** Samostatně modelovat elektrodynamickou složku, mechanické
  dobrzdění a držení, kolejnicové brzdy nezávislé na adhezi kola a kolejnice.
  Nouzové a záchranné brzdění popsat jako kombinace funkcí podle vozu.
  Nechat řidiče cítit rozdíl mezi výběhem, mírným přibrzděním a zastavením.
  Pro rozjezd vyžadovat dostupné napájení, zajištěné dveře, uloženou plošinu
  a stav bez blokující poruchy. Ztráta napájení za pohybu nezastaví vůz skokem.
- **Další funkce.** Starší učebnice odlišuje tempomat, který z kopce připustí
  zrychlení, od omezovače, který rychlost drží i tam. Bdělost sleduje činnost
  řadiče nebo omezovače, po nečinnosti nejprve varuje a pak brzdí. Učit na
  samostatné lekci ve svahu. Časování a softwarovou variantu ověřit.
- **Kalibrace.** Změřit rychlost proti času při rozjezdu, doběhu a provozním
  zastavení ze 20, 30 a 40 km/h v opakovatelných podmínkách. Porovnat se
  získanými referencemi, oddělit data pro ladění a kontrolu. Do té doby
  označit křivky jako odhad. Z osobního videa bez sklonu a známého povelu
  nelze věrohodně dopočítat maximální brzdný účinek.

### Společný stav světa

| Systém | Uchovávaný stav a odpovědnost |
|---|---|
| Služba | Identita řidiče, oběh vozu, úsek služby, spoj, index návštěvy, plánované a skutečné časy, přestávka a pokyn dispečera. Jeden řidič může vystřídat vozy, vůz může změnit linku. |
| Vůz | Poloha po koleji, rychlost, stav napájení, řadič, brzdy, adheze, písek, bdělost, poruchy a příčina blokování jízdy. |
| Dveře 1–6 | Žádost, uvolnění, otevření, obsazení prahu, výstraha, zavírání, překážka, zámek a porucha. Souhrnná kontrolka je odvozená. Dveře kabiny mají vlastní stav. |
| Výhybka | Typ, skutečný směr, požadavek, přestavování, kontrola polohy, uzamčení podle typu a obsazený úsek. Průjezd určuje fyzická větev. Další souprava nesmí změnit cestu pod zadním článkem. |
| Křižovatka | Skupiny povolených směrů, konflikty s auty a chodci, výzva tramvaje, případná preference a uvolnění prostoru. Jedna logika pro signál i AI. Výzva nezaručuje okamžité volno. |
| Cestující a informace | Cíl, konkrétní dveře, žádost, výstup a přestup. Palubní počítač, transparenty, hlášení a zastávkové tabule čtou stejný aktuální spoj. |

Herní pravidla oddělit od fyzických blokací. Nezajištěné dveře skutečně
znemožní rozjezd. Předčasný odjezd nebo projetí zakazujícího signálu představuje
chybu řidiče. V lekci může zasáhnout instruktor. V simulaci zaznamenat příčinu
a následek. Vyloučit automatické odsouvání aut a průjezd předchozí tramvají
v okolí sledované služby. Při čekání na data pozastavit společně svět, čas
služby, výstrahy a dispečink.

## Co vymodelovat, animovat a ozvučit

Nejdřív udělat provizorní kabinu v reálném měřítku. Ověřit čitelnost na
monitoru při běžném zorném úhlu a dostupnost pravého zrcátka. Teprve potom
modelovat popisky a povrchy. Každý pohyblivý díl potřebuje osu, rozsah,
vazbu na stav simulace a případně oblast pro kliknutí.

| Priorita | Sada | Obsah a kritérium dokončení |
|---|---|---|
| P0 | Stanoviště | Sedadlo a nastavení oka, čelní sloupky, palubní deska, řadič s bočním pohybem, pedály, dveřní ovladače, zvonec, směrovky, stěrač. Z místa řidiče lze zastavit u značky a vidět signál. |
| P0 | Přístroje | Rychlost, čas, odchylka, tah a brzda, dveře po číslech, výstrahy, cíl, další zastávka, volba směru. Text vykreslovat živě, při nočním režimu ztlumit. |
| P0 | Výhled dozadu | Funkční vnější zrcátka, podle série vnitřní monitor. Ověřit viditelnost člověka u šestých dveří i v oblouku. Nabídnout přiblížení a přepnutí pohledu. V nízké kvalitě zachovat aktuální dění aspoň při odbavení. |
| P0 | Bok a salon | Šest nezávislých párů křídel, prahy, tlačítka, světla, madla, prostor u dveří, základní interiér a přechody. Animace člověka překračujícího práh musí odpovídat čidlu. |
| P0 | Trať | Označníky a hrany, skutečné jazyky a srdcovky, návěstidla výhybek, čočky pro jednotlivé směry, značky, kontakty, stopčáry. Musí být rozlišitelné včas proti světlé obloze i v noci. |
| P1 | Exteriér a počasí | Klouby a měchy, natočení podvozků, sběrač sledující drát, odrazy a kapky ve stírané ploše, brzdová světla, osvětlení salonu, cílové panely. |
| P1 | Přístupnost a lidé | Plošina a její manipulace, vozík, kočárek, gesta žádosti, opření a vyrovnání rovnováhy při brzdění, předání kabiny, pohyb řidiče podél vozu. |
| P2 | Vozovna a obratiště | Výpravna, karta služby, kolejová čísla, vrata, hala, odstavy, výjezdové návěsti, výbava k prohlídce, smyčka, místo odpočinku a střídání. |

Detailní materiály, ruce a animace ovladačů patří hlavně do první osoby.
Z chodníku ověřit výšku podlahy, mezery a dotek nohou se zemí. Ve třetí
osobě průjezd kloubů. V běžném pohledu shora mají význam otevřené dveře,
pohyb lidí, cíl a světla. Zrcátkové kamery ostatních tramvají nevykreslovat.
Změřit čas snímku a paměť před a po zapnutí zrcátek v rušném uzlu.

**Zvukový seznam.** Nejprve poslechnout [existující banku](rust-tram-bank-audio.md)
a roztřídit ji podle typu vozu. Získat vlastní nebo licenčně použitelné
nahrávky 15T z kabiny, salonu a ulice. Potřebujeme rozjezd pod tahem,
výběh a elektrické brzdění při stejné rychlosti, ventilaci, mechanické
dobrzdění, zvonek, směrovky, výstrahu, pohyb a dovření dveří, stěrač,
výzvu bdělosti, radiostanici a hlášení. Rázy na křížení spouštět průjezdem
jednotlivých podvozků. Pískání v oblouku řídit zakřivením a rychlostí.
Oddělit interiér od ulice a při otevření dveří měnit útlum. Pro prototyp
vlastní hlas a titulky. Původní pražské nahrávky použít jen s oprávněním.

## Pořadí práce a ověření

| Etapa | Hratelný výsledek | Podmínka pro další etapu |
|---|---|---|
| 0. Průzkum | Schéma úseku, průjezd stávajícím vozem, referenční snímky z kabiny a ulice | Každé větvení má rozhodnutí, zdroj nebo označenou nejistotu. Vybraná série 15T, popsané ovladače a poloha očí. |
| 1. Jedna zastávka | Anděl → Arbesovo náměstí v jednoduché kabině, převzetí služby, řadič, brzda, zrcátko, šest dveří | Bez krádeže či duplikace spoje. Člověk u zadních dveří je vidět a brání zavření. Po výměně lidí lze legálně pokračovat. |
| 2. Šest zastávek | Celý pilot včetně skutečných větví, signalizace, aut, jízdního řádu, hlášení a rozboru | Hráč úsek zvládne z kabiny bez navigační čáry. AI po předání pokračuje na Lazarskou a deska ukazuje stejný spoj. |
| 3. Obtížné situace | Déšť, kluzká kolej, vozík, porucha dveří, překážka, kontakt s dispečinkem | Každou situaci lze zopakovat, vysvětlit a dokončit nebo řádně ukončit. |
| 4. Celá služba | Ověřená vozovna a výjezdová trasa, obraty, přestávky, střídání, uložení a zatažení | Po obnovení nejsou lidé ani odměny zdvojení. Lze dokončit stejnou službu i s odklonem. |
| 5. Rozšíření | Další trať a odlišný typ, například konkrétní pedálová T3 | Nový vůz má vlastní řízení, zvuky, brzdění a postupy. Stejná infrastruktura a služba fungují bez kopie simulace. |

**První vývojové úkoly v pořadí**

1. Vytvořit opakovatelný export pilotu z `lines.json` s kontrolou vzdáleností,
   směru, větví a polohy každých dveří. Získat výchozí záznam jízdy.
2. Přidat test služebního převzetí a zpětného předání stejného vozu, včetně
   zpoždění, tabule, peněženky, cestujících a policejního stavu.
3. Zavést čistý krok dynamiky 15T a zaznamenávat čas, polohu, rychlost, tah,
   brzdu, sklon a důvod omezení. Otestovat výběh po rovině a ze svahu.
4. Implementovat šest dveřních automatů. Otestovat žádost před příjezdem,
   nevyužité uvolnění, překážku během zavírání, nezajištěný zámek a plošinu.
5. Napojit provizorní kabinu, zrcátko, lidi a zvuk na tentýž stav. Zopakovat
   jízdu s volným a obsazeným prahem. Změřit výkon a nechat hráče popsat,
   proč se případně vůz nerozjel.

**Regresní zkoušky.** Časové hranice −1/0/+59/+60 a +179/+180 s. Dvě
tramvaje chtějí různé větve, druhá přijede během průjezdu posledního článku.
Správná výhybka při zákazu jízdy a opačný případ. Pauza během výstrahy.
Opakované otevření bez dvojího nástupu. Ztráta dat za mostem. Návrat do
běžné hry se zachováním dnešních E/F a krátké zakázky. Rozbor oddělí bezpečnost,
obsluhu, pravidelnost a pohodlí. Získané sekundy nesmějí vyvážit nebezpečí.

**Co ještě zjistit s pražským řidičem nebo instruktorem.** Na stejném typu
vozu projít skutečný výhled a slepá místa, způsob volby výhybek při odklonu,
rozdělení automatických a ručních hlášení, provedení plošiny a obvyklé důvody
blokace rozjezdu. Nechat rozebrat jednu anonymizovanou službu a dvě konkrétní
situace z pilotu. Vyžádat si připomínky k jízdě a zvuku ještě před dokončením
modelu. První časový odhad celé linky odvodit z ceny ověření jednoho uzlu,
jedné zastávky a dokončení první hratelné etapy.
