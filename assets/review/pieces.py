"""Texts and pictures of the review catalogue.

  uv run --with pillow python assets/review/pieces.py OUT PICTURES

Copies index.html to OUT and writes OUT/pieces.json with a small copy of every picture that
exists in PICTURES. Run export.py on the same OUT first: it counts the triangles.
"""
import json, shutil, sys
from pathlib import Path
from PIL import Image

here, out, pictures = Path(__file__).resolve().parent, Path(sys.argv[1]), Path(sys.argv[2])
levels = {m["id"]: m["levels"] for m in json.loads((out / "models.json").read_text())}
OWN = "Own model. Lettering and pictures drawn for this game; no real brands."
STREET, ROOF, YARD, FENCE, GARDEN = ("street", "Street"), ("roof", "Roofs"), ("yard", "Yards and lawns"), ("fence", "Street fences"), ("garden", "Family gardens")
FRONT = ("front", "Front gardens")
HOUSE = ("house", "Shops and house fronts")
PLANTS = "Shares one new sheet of plant pictures; it adds 5.6 MB of video memory for all front-garden plants together."
DRAWN = "Own model. The plant pictures were drawn with an image generator for this game."
SEASONS = "The leaves and flowers turn with the game's season and sway in the wind."
SHEET = "Shares the street props' picture sheets. The new half of that sheet adds 5.6 MB of video memory for all street and yard pieces together."
PLAIN = "No pictures of its own: brick, rubble and flaking paint are drawn by the shader over scans that are already loaded."
BEFORE = "Nothing, or a hedge right on the pavement; the hedge now stands behind the fence"
ROOFTEX = "None of its own: it uses the wall and roof scans already loaded."
SHADER = "Drawn with the game's own shader, outside the game."
MEASURED = "In eleven neighbourhoods: windows touching or under the ground, 795 before and 7 now; shops cut by the pavement, 832 before and 8 now"
TESTING = "Not photographed in the game yet."

GARAGE, SPORT = ("garage", "Garages and sheds"), ("sport", "Pitches and courts")
GRAVE = ("grave", "Cemeteries")
CUT = "The inscriptions, wreath, chrysanthemums, fir and leaves take half of a new quarter of the shared picture sheet, which adds 5.6 MB of video memory; the granite is drawn by the shader"
NAMES = "Own models. The flowers were drawn with an image generator for this game; every name and date is invented."
PLAY = ("play", "Playgrounds")
GREEN, LIGHT = ("tree", "Trees"), ("light", "Light and shadow")
BOARDS = "The two rule boards use free cells of the sheet that the cemeteries added; the rest has no pictures"
TOYS = "Own model. Czech playgrounds were only looked at in photographs on Wikimedia Commons; the wording of the boards is written for this game and names nobody."
PARK = "A bare patch of ground. The map knows most playgrounds only as an outline"
MAPPED = "1,942 playgrounds from OpenStreetMap. What is mapped there keeps its place; where little is, the rest is made up to suit the size of the ground, in one set of colours"
LAWN = "An empty lawn with paths: the map knows a cemetery only as a park"
CORDS = "None of its own: the cords and wire are drawn by the shader, open close to and a thin veil from afar"
LINES = "The lines the map already paints on pitches say which game it is and which way it runs. About 2,000 courts and pitches, estimated from a sample of the map"
P = lambda *a, **k: dict(zip(("id", "kind", "name", "text", "facts"), a), **k)
PIECES = [
    P("shops", HOUSE, "Shop fronts from one to five windows wide",
      ["A shop used to be one or two windows wide, always as a single square opening. It can now take one to five, about 3 to 15 m, by trade: a tobacconist stays narrow, a grocer or a pub spreads out.",
       "A wide shop either opens the wall in one go between slim piers or keeps several openings, some of them arched, under one long sign. A shop that is on the map keeps its place, name and trade.",
       "Shops now stand where people walk past: whole rows on main streets, some on side streets and most of those at corners, none on courtyard and back walls."],
      [("Replaces", "Shop fronts of one or two windows"), ("Where", "Street walls across the city. Which unmapped wall gets a shop is made up; mapped shops are not"), ("Textures", "None new: the shops' own picture sheet and the wall scans"), ("Based on", "Photographs of shops in Prague on Wikimedia Commons, looked at only"), ("Source", OWN),
       ("Unfinished", "From far away the wall is drawn flat, without the extra width of mapped shops, so they change as you come closer")], eye=[.3, .12, 1.9], variants=True),
    P("slope", HOUSE, "Houses that stand properly on a slope",
      ["Windows and shops no longer sink into a rising pavement. Every house takes its floor from the highest pavement along its street, so its rows of windows stay level, and the plinth grows taller downhill.",
       "Where there is room under the floor there are cellar windows and vents. Doors move to where the pavement is nearest and reach down to it. Shops step down the hill one by one."],
      [("Replaces", "Rows of windows that followed no level and ran into the ground"), ("Where", "Every surveyed house on sloping ground, most of all in Žižkov, Nusle, Smíchov and Malá Strana"), ("Measured", MEASURED), ("Textures", "None new"), ("Based on", "Photographs of Bořivojova, Husitská and Italská on Wikimedia Commons, looked at only"), ("Source", OWN),
       ("Unfinished", "From far away lowered doors and cellar windows are missing. Walls with more than a storey of fall, mostly in Malá Strana, keep a high plain base")], eye=[.2, .1, 1.1]),
    P("shelter", STREET, "Glazed stop shelter",
      ["A frame of bronze anodised aluminium with real glass, built in bays of 1.5 m so that every shelter keeps its surveyed length. It has a timetable and tram map, a perforated steel bench with a forgotten coffee, a departure board and a lit poster at the end.",
       "The glass carries dried rain, key scratches, tags and torn notices. Leaves lie on the roof where trees stand near. The strip under the eaves lights up at night, and the glass still breaks when a car hits it."],
      [("Replaces", "The plain grey shelter with two posters"), ("Where", "All 202 mapped shelters, such as Anděl and Klárov"), ("Textures", SHEET), ("Source", OWN)], eye=[-.9, .3, 1.7]),
    P("cabinets", STREET, "Switch cabinets",
      ["Four makes: two of ribbed grey plastic, a green steel one with louvres for the phone network, and a beige one. Each has hinges, swing handles, warning plates, an inventory number and its own history of throw-ups, tags, half-scraped stickers and tape.",
       "Weeds grow along the foot. Someone has left a bottle on one and a cup on another."],
      [("Replaces", "One grey box"), ("Where", "1,050 mapped cabinets across the city"), ("Textures", SHEET), ("Source", OWN)], eye=[-.5, .35, 1.7]),
    P("parking", STREET, "Parking machine",
      ["A steel column with a solar panel, a screen, a keypad with real keys, a card reader, a coin slot and a ticket tray, on a bolted base. The instructions and the zone colours are readable from half a metre."],
      [("Replaces", "A simple column"), ("Where", "1,195 mapped machines in the paid zones"), ("Textures", SHEET), ("Source", OWN)], eye=[.7, .4, -1.9]),
    P("post", STREET, "Post boxes",
      ["The orange box on its post and its sister on a wall: folded lid, sprung flap with a worn lip, lock, collection times and a box number. The horn plate is invented."],
      [("Replaces", "A plain orange box"), ("Where", "833 mapped boxes; those next to a wall hang on it"), ("Textures", SHEET), ("Source", OWN)], eye=[.5, .3, 2]),
    P("lift", ROOF, "Lift houses and masts",
      ["The small house over a lift shaft, with peeling render, a rusty door, a ladder and a felt roof. Some carry a television aerial on guy wires, taller ones a phone mast."],
      [("Replaces", "A bare box"), ("Where", "Flat roofs, wherever the game already put a lift house"), ("Textures", ROOFTEX), ("Source", OWN)], eye=[.6, .3, 1.9]),
    P("machines", ROOF, "Cooling and ventilation",
      ["Cooling units with fans behind wire guards, finned coils and rubber feet; larger air handlers with louvres, doors and round ducts; long square ducts on blocks."],
      [("Replaces", "Plain grey boxes"), ("Where", "Flat roofs of offices, shops and larger houses"), ("Textures", ROOFTEX), ("Source", OWN)], eye=[-.4, .7, 1.9]),
    P("openings", ROOF, "Skylights, hatches and vents",
      ["Vaulted plastic skylights yellowed by the sun, a roof hatch with a railing, louvred shafts and four kinds of vent pipe, one of them a wind turbine."],
      [("Replaces", "Plain boxes and stubs"), ("Where", "Flat roofs across the city"), ("Textures", ROOFTEX), ("Source", OWN)], eye=[-.4, .8, 1.9]),
    P("solar", ROOF, "Solar panels",
      ["Tilted modules with cells, busbars and frames on concrete blocks, with dust along the lower edge and the odd bird dropping."],
      [("Replaces", "Dark tilted sheets"), ("Where", "Flat roofs that already had panels"), ("Textures", ROOFTEX), ("Source", OWN)], eye=[-.5, .8, 1.7]),
    P("carpet", YARD, "Carpet-beating frame",
      ["The bent steel frame that stands behind nearly every Prague block. Paint has gone where carpets rub and rust sits at the foot. Two in five have a woven rug over the bar."],
      [("Replaces", "New; nothing stood there"), ("Where", "Lawns and yards beside blocks of flats and older houses"), ("Textures", SHEET), ("Source", OWN)], eye=[.6, .3, 1.9]),
    P("washing", YARD, "Washing lines",
      ["Two T-shaped posts with four cords, forgotten pegs, and on half of them a wash: bed linen, towels, jeans, shirts hung by the hem, T-shirts and socks."],
      [("Replaces", "New"), ("Where", "Lawns and yards beside houses, off the paths"), ("Textures", SHEET), ("Source", OWN)], eye=[.3, .2, 1.7]),
    P("table", YARD, "Concrete table-tennis table",
      ["A terrazzo slab with a worn green coat, chipped corners and tags, a punched steel net, and a bat and ball left behind."],
      [("Replaces", "New"), ("Where", "Lawns between blocks of six floors and more"), ("Textures", SHEET), ("Source", OWN)], eye=[.9, .7, 1.5]),
    P("play", YARD, "Sandpit and climbing dome",
      ["A concrete sandpit with timber seats, dug-over sand and forgotten toys, and a climbing dome of faded tubes whose rungs are worn bright."],
      [("Replaces", "New"), ("Where", "Lawns between blocks of six floors and more"), ("Textures", SHEET), ("Source", OWN)], eye=[.3, .5, 1.9]),
    P("fence-brick", FENCE, "Laths between brick posts",
      ["White laths on two rails between posts of pale sand-lime brick with cast pyramid caps. The low wall has a sloping course of clay tiles. This is the common fence of Ořechovka, where a low wall with see-through laths or iron was prescribed for everyone.",
       "Paint, colour and age change from house to house: fresh white, chalky, or flaked to grey wood. Nail heads rust, grass grows along the foot. The gates stand open, so gardens stay as easy to enter as before."],
      [("Replaces", BEFORE), ("Where", "Garden quarters such as Ořechovka, Hanspaulka, Spořilov and Břevnov"), ("Textures", PLAIN), ("Based on", "Photographs of Lomená Street in Ořechovka, looked at only"), ("Source", OWN)], eye=[-.28, .14, .95]),
    P("fence-clinker", FENCE, "Framed laths, brown clinker",
      ["A framed field of narrow laths, often dark green, between posts of hard-burnt brown clinker. Post caps and the wall's coping are bricks laid on edge."],
      [("Replaces", BEFORE), ("Where", "The same garden quarters, and a few streets of Bubeneč"), ("Textures", PLAIN), ("Based on", "Photographs of Cukrovarnická Street in Střešovice, looked at only"), ("Source", OWN)], eye=[-.28, .14, .95]),
    P("fence-slim", FENCE, "Dark laths, concrete posts",
      ["The cheap fence of the same years: close-set dark laths between slim cast posts with weathered tops, over a narrow concrete kerb."],
      [("Replaces", BEFORE), ("Where", "Garden quarters and Baba"), ("Textures", PLAIN), ("Based on", "Photographs of Pod Vyhlídkou Street, looked at only"), ("Source", OWN)], eye=[-.28, .14, .95]),
    P("fence-bars", FENCE, "Square bars on yellow brick",
      ["The plain fence of the thirties: square steel bars in a flat frame, held by lugs, over a high wall of smooth yellow brick with a thin slab on top."],
      [("Replaces", BEFORE), ("Where", "Baba and Barrandov, some streets elsewhere"), ("Textures", PLAIN), ("Based on", "Photographs of Lomená Street, looked at only"), ("Source", OWN)], eye=[-.28, .14, .95]),
    P("fence-iron", FENCE, "Wrought iron, rendered posts",
      ["For the grander villas: bars with leaf points, every other one taller, collars and a band of scrolls, between rendered posts with sunk panels, a moulded head and a stone bun."],
      [("Replaces", BEFORE), ("Where", "Bubeneč, Troja, Hřebenka and the villas of Vinohrady"), ("Textures", PLAIN), ("Based on", "Photographs of Pelléova and Na Zátorce, looked at only"), ("Source", OWN)], eye=[-.28, .14, .95]),
    P("fence-stone", FENCE, "Marlstone and pale laths",
      ["Wall and posts of the yellowish Prague marlstone in rough courses, with broad laths whose tops sag between the posts."],
      [("Replaces", BEFORE), ("Where", "A few houses in every villa quarter"), ("Textures", PLAIN), ("Based on", "Photographs of Dělostřelecká Street, looked at only"), ("Source", OWN)], eye=[-.28, .14, .95]),
    P("fence-mesh", FENCE, "Steel tube and woven wire",
      ["The light fence of the modern houses: wire in angle-iron frames between steel tubes, over a low concrete kerb. The wire is modelled, not a picture."],
      [("Replaces", BEFORE), ("Where", "Mostly Baba and Barrandov, and many later suburbs"), ("Textures", PLAIN), ("Source", OWN)], eye=[-.28, .14, .95]),
    P("fence-frame", FENCE, "Welded steel panels",
      ["What the sixties to eighties put up: panels welded from square tube and flat bar, with a lozenge and a boss in every field, on a rendered wall with a concrete coping. Green, grey or now and then blue."],
      [("Replaces", BEFORE), ("Where", "Streets of family houses outside the villa quarters, and a few villas that lost their old fence"), ("Textures", PLAIN), ("Based on", "The type in general; not checked against a particular photograph"), ("Source", OWN)], eye=[-.28, .14, .95]),
    P("fence-block", FENCE, "Split blocks and planks",
      ["The builders' merchant's fence since the nineties: split concrete blocks, each with its own rough face, a cast cap on every post and five stained planks bolted to steel uprights."],
      [("Replaces", BEFORE), ("Where", "Streets of family houses outside the villa quarters, and a few villas"), ("Textures", PLAIN), ("Based on", "The type in general; not checked against a particular photograph"), ("Source", OWN)], eye=[-.28, .14, .95]),
    P("borders", FRONT, "Flower borders",
      ["Four kinds: roses with lavender, a summer border of phlox, coneflowers, daylilies and grasses, a shady one of hydrangea, rhododendron, hostas and ferns, and an evergreen one of box, juniper and a small cypress. Each has dug earth, bark and an edge of tilted bricks or stones.",
       "They run along the inside of the street fence. Flower colours differ from garden to garden in the game; this 3D view shows one. " + SEASONS],
      [("Replaces", "Bare lawn"), ("Where", "Behind the street fences of family houses; about two in three gardens have some. Made up: the map does not say what grows there"), ("Textures", PLANTS), ("Source", DRAWN)], eye=[.2, .3, 1.3]),
    P("climbers", FRONT, "Ivy and climbing roses",
      ["Ivy hanging over the fence, and roses tied along it. Both stretch to the height and length of the fence they grow on."],
      [("Replaces", "New"), ("Where", "A few bays of about one fence in five; made up"), ("Textures", PLANTS), ("Source", DRAWN)], eye=[.3, .3, 1.7]),
    P("conifers", FRONT, "Row of arborvitae",
      ["The thuja screen planted inside many fences. No two stand quite alike, and here and there one is missing. " + SEASONS],
      [("Replaces", "New"), ("Where", "Behind one fence in ten, more often in the later suburbs; made up"), ("Textures", PLANTS), ("Source", DRAWN)], eye=[.4, .3, 1.7]),
    P("rockery", FRONT, "Rockery",
      ["A low mound of quarried stones with cushions of flowers, a dwarf conifer, juniper and daylilies."],
      [("Replaces", "New"), ("Where", "On some front lawns; made up"), ("Textures", PLANTS), ("Source", DRAWN)], eye=[.4, .6, 1.8]),
    P("rhododendron", FRONT, "Large rhododendron",
      ["An old bush, head high, with dark leaves, flower heads and bare wood under its skirt. " + SEASONS],
      [("Replaces", "New"), ("Where", "On about one front lawn in five; made up"), ("Textures", PLANTS), ("Source", DRAWN)], eye=[.5, .3, 1.8]),
    P("letterbox", FENCE, "Letter box and bell",
      ["A letter box with a worn lid and a bell push, hung on the fence beside the gate."],
      [("Replaces", "New"), ("Where", "Next to the gate or wicket of fenced family houses"), ("Textures", PLAIN), ("Source", OWN)], eye=[.4, .3, 1.5]),
    P("sheds", GARDEN, "Garden sheds",
      ["Three sheds, stretched to each surveyed one: brown upright boards, green weatherboard with white trim, and a grey one with a corrugated roof. Tools lean on the wall, there are pots, boots and a water butt."],
      [("Replaces", "Plain coloured boxes"), ("Where", "About 31,000 mapped sheds across the city"), ("Textures", SHEET), ("Source", OWN)], eye=[.25, .35, 1.6]),
    P("greenhouse", GARDEN, "Greenhouse",
      ["An aluminium greenhouse with real glass, one roof light open, tomatoes on canes inside, a bench with pots and seedlings, and a watering can."],
      [("Replaces", "New"), ("Where", "About one larger garden in seven; made up"), ("Textures", SHEET), ("Source", OWN)], eye=[.6, .4, 1.7]),
    P("trampoline", GARDEN, "Trampoline",
      ["The round trampoline with its black net, padded green edge, ladder, a ball inside and shoes left in the grass."],
      [("Replaces", "New"), ("Where", "About one larger garden in eight; made up"), ("Textures", SHEET), ("Source", OWN)], eye=[.6, .4, 1.8]),
    P("pool", GARDEN, "Garden pool",
      ["A round frame pool with water, a ladder, a swimming ring, a floating dispenser and a few leaves."],
      [("Replaces", "New, beside the mapped pools in the ground"), ("Where", "About one larger garden in eight; made up"), ("Textures", SHEET), ("Source", OWN)], eye=[.5, .7, 1.7]),
    P("growing", GARDEN, "Vegetable beds and firewood",
      ["Two raised beds with lettuces, onions and beans on hazel poles, and split logs stacked under a corrugated sheet held down by bricks, with the chopping block and axe."],
      [("Replaces", "New"), ("Where", "About one garden in four; made up"), ("Textures", SHEET), ("Source", OWN)], eye=[.4, .6, 1.7]),
    P("garages", GARAGE, "Old garage doors",
      ["Boarded leaves with peeling paint, sheet steel leaves rusting from the foot, and ribbed zinc doors that tip up. Each has its hinges, padlock, handle, vents and a cracked sill with weeds in it.",
       "Garages of one row share a paint more often than not, the way they were built, and the odd owner has replaced theirs. A sheet gutter runs along flat roofs with a pipe at every second bay.",
       "The game used to draw garages as small houses, with a front door, steps, a bell and windows. Now the walls are plain, and the doors are on the side a car can reach."],
      [("Replaces", "House fronts on garages"), ("Where", "About 30,000 mapped garages, many in long rows by the estates"), ("Textures", PLAIN), ("Based on", "Photographs of garages in Podolí, Spořilov and Pankrác on Wikimedia Commons, for looking only"), ("Source", OWN)], eye=[.35, .2, 1.2]),
    P("garage-tags", GARAGE, "Sprayed garage doors",
      ["Three zinc doors with throw-ups and tags, from the lettering already made for cabinets. In a row, never the same picture twice running."],
      [("Replaces", "House fronts on garages"), ("Where", "Under half of the zinc doors in garage rows"), ("Textures", SHEET), ("Source", OWN)], eye=[.3, .2, 1.3]),
    P("garage-new", GARAGE, "Newer garage doors",
      ["Sectional doors in white, anthracite, brown, silver or timber print, and painted ribbed doors, for garages beside family houses."],
      [("Replaces", "House fronts on garages"), ("Where", "Garages that stand alone, and a few in rows"), ("Textures", PLAIN), ("Source", OWN)], eye=[.3, .2, 1.3]),
    P("yard-doors", GARAGE, "Shed and transformer doors",
      ["A narrow plank door with a small barred window for sheds and huts, and the double steel door of a transformer house with louvres and warning plates."],
      [("Replaces", "House fronts on sheds and transformer houses"), ("Where", "Small sheds and huts, and about 2,100 transformer and pumping houses"), ("Textures", PLAIN), ("Source", OWN)], eye=[.3, .2, 1.3]),
    P("goal", SPORT, "Football goal",
      ["White tube, the net on bent arms with a sag in it, held down by a bar and pegs. Somebody left a bottle behind it."],
      [("Replaces", "Nothing: pitches had only their lines"), ("Where", LINES), ("Textures", CORDS), ("Based on", "Photographs of the TJ Točná pitch in Prague on Wikimedia Commons, for looking only"), ("Source", OWN)], eye=[.6, .15, 1.3]),
    P("catch", SPORT, "Net behind the goal",
      ["Five metres of net hung from a wire between steel posts, with floodlights on the outer post."],
      [("Replaces", "New"), ("Where", "Behind the goals of marked football pitches, where the ground is free and level"), ("Textures", CORDS), ("Based on", "The same photographs of TJ Točná"), ("Source", OWN), ("Unfinished", "The floodlights do not shine at night")], eye=[.5, .12, 1.2]),
    P("goals", SPORT, "Small goals",
      ["The red and white goal three metres wide, with a whole net, with one torn off its hooks, and with only shreds left."],
      [("Replaces", "New"), ("Where", "Handball courts and small pitches. Whole or torn is made up"), ("Textures", CORDS), ("Source", OWN)], eye=[.4, .2, 1.4]),
    P("hoops", SPORT, "Basketball hoops",
      ["A goal with a hoop over it, as estates have; a full board on a bent steel pole; and a small one with a chain net on a rusty green pole."],
      [("Replaces", "New"), ("Where", "Basketball courts, and asphalt or plastic pitches without markings of their own"), ("Textures", CORDS), ("Based on", "Dimensions from a maker's data sheets"), ("Source", OWN)], eye=[.5, .15, 1.4]),
    P("tennis", SPORT, "Tennis court",
      ["A net with its white band, strap and winch, the umpire's high chair, and a wire fence three metres high. Clubs hang green sheets on it, bleached at the top and splashed with clay at the foot."],
      [("Replaces", "New"), ("Where", "Every court with tennis lines. Fences also stand round many small courts; they are left out where the map has its own fence"), ("Textures", CORDS), ("Source", OWN)], eye=[-.4, .2, 1.3]),
    P("volley", SPORT, "Volleyball net",
      ["Steel posts, a net with taped edges and the red and white rods."],
      [("Replaces", "New"), ("Where", "Volleyball courts and sand courts of that size"), ("Textures", CORDS), ("Source", OWN)], eye=[.4, .15, 1.3]),
    P("dugout", SPORT, "Players' bench",
      ["A bent roof of clouded plastic on a blue frame, with shell seats, one of them replaced, bottles and a kit bag."],
      [("Replaces", "New"), ("Where", "Two beside each full football pitch, where there is room"), ("Textures", PLAIN), ("Source", OWN)], eye=[.5, .2, 1.4]),
    P("graves-new", GRAVE, "Graves of the last decades",
      ["Polished granite in six colours, with a full cover, a bed laid with fir branches for the winter or gravel. Candles in red, yellow and white, metal lanterns, potted chrysanthemums and wreaths lie differently on each.",
       "The letters are cut sharp however near you stand, and twelve invented inscriptions take turns, so one model gives many graves. The candles glow after dark."],
      [("Replaces", LAWN), ("Where", "160 cemeteries with their mapped outlines, 175 hectares in all; the rows follow the paths and keep off them, trees and walls"), ("Textures", CUT), ("Source", NAMES)], eye=[.25, .35, 1.2]),
    P("graves-old", GRAVE, "Graves of a century",
      ["Granite obelisks on a stepped foot, tall tablets with a black plate and gilt letters, cast crosses on rough blocks, and forgotten stones that lean over a hummock of ivy.",
       "The large cemeteries such as Olšany mix new, old and very old quarters; the small ones are mostly recent."],
      [("Replaces", LAWN), ("Where", "Quarters of about forty metres in every cemetery, most in the large ones and in the closed old ones"), ("Textures", CUT), ("Source", NAMES)], eye=[.25, .35, 1.2]),
    P("graves-jewish", GRAVE, "Jewish graves",
      ["In the New Jewish Cemetery tall dark stones over beds of ivy. In the old ones sandstone and marble stones lean shoulder to shoulder in fallen leaves, their Hebrew worn by the rain."],
      [("Replaces", LAWN), ("Where", "The ten Jewish cemeteries on the map"), ("Textures", CUT), ("Unsure", "The Hebrew uses set phrases and invented names; someone who reads it should look it over"), ("Source", NAMES)], eye=[.25, .35, 1.2]),
    P("tombs", GRAVE, "Family tombs",
      ["A granite portal on two fluted columns with a raised lid and a railing, a small Gothic chapel with an iron door, and a wall tomb with a marble cross between two black plates."],
      [("Replaces", LAWN), ("Where", "The portal and the chapel among older graves; the wall tomb in stretches along the walls of the larger cemeteries"), ("Textures", CUT), ("Source", NAMES)], eye=[.3, .3, 1.3]),
    P("water-point", GRAVE, "Water point and flower cage",
      ["A concrete trough under a tap, watering cans on chains with one missing and one left on the ground, and the wire cage for faded flowers and spent candles."],
      [("Replaces", LAWN), ("Where", "Beside the cemetery paths, about every fifty metres"), ("Textures", CUT), ("Source", NAMES)], eye=[.3, .4, 1.3]),
    P("play-tower", PLAY, "Play tower with a bridge",
      ["Two larch towers on zinc feet, joined by a rope bridge that sags. One has a painted roof, plywood sides and a red plastic slide, the other a climbing wall with coloured holds and a rope, a net and a fireman's pole.",
       "It stands in gravel behind a timber edging, trodden hollow where children land."],
      [("Replaces", PARK), ("Where", MAPPED + ". This one on grounds of more than about 200 square metres"), ("Textures", "None of its own"), ("Source", TOYS)], eye=[.35, .25, 1.4]),
    P("play-house", PLAY, "Small house with a slide",
      ["A platform under a pitched roof with a steel slide, steep steps with handrails, an abacus on one side and a bench underneath, on rubber tiles that have faded unevenly."],
      [("Replaces", "The simple slide, and bare ground"), ("Where", MAPPED + ". This one on small and middling grounds and wherever a slide is mapped"), ("Textures", "None of its own"), ("Source", TOYS)], eye=[.5, .3, 1.4]),
    P("play-swings", PLAY, "Swings and nest swing",
      ["A larch frame with a zinc beam and real chain links, one flat seat and one for toddlers; and a steel frame with a large nest of ropes. The seats don't move yet."],
      [("Replaces", "The simple swing"), ("Where", MAPPED), ("Textures", "None of its own"), ("Unfinished", "Nobody uses them and they hang still"), ("Source", TOYS)], eye=[.4, .25, 1.4]),
    P("play-riders", PLAY, "Spring horse and spring car",
      ["Two boards of coloured plastic cut to shape round a seat, on a steel spring bolted to a slab. The colours are scratched where shoes rub."],
      [("Replaces", "The simple spring riders"), ("Where", MAPPED), ("Textures", "None of its own"), ("Source", TOYS)], eye=[.3, .35, 1.5]),
    P("play-round", PLAY, "Seesaw, roundabout and spinner",
      ["A seesaw on two springs over halves of car tyres, a roundabout with four seats on a chequered steel deck, and a pole to spin on, standing in a dish."],
      [("Replaces", PARK), ("Where", MAPPED), ("Textures", "None of its own"), ("Source", TOYS)], eye=[.3, .4, 1.4]),
    P("play-climb", PLAY, "Rope pyramid and robinia climber",
      ["A net of red and blue ropes with cast knots round a steel mast, anchored in the ground; and crooked robinia trunks with a hemp net on one side, rungs on the other and stumps to jump between."],
      [("Replaces", PARK), ("Where", MAPPED + ". One playground in four is built of robinia"), ("Textures", "None of its own"), ("Source", TOYS)], eye=[.25, .25, 1.3]),
    P("play-fence", PLAY, "Picket fence, gate and rules",
      ["Low pickets with worn paint in six colours, the gate left ajar on black hinges, and the visitors' rules on two posts, readable from a metre away."],
      [("Replaces", PARK), ("Where", "Round about half of the playgrounds, but not where the map has its own fence. The gate faces the nearest path"), ("Textures", BOARDS), ("Unfinished", "People and cars can go through the fence"), ("Source", TOYS)], eye=[.3, .25, 1.3]),
    P("gym", PLAY, "Outdoor gym",
      ["A frame of grey posts and coloured clamps with bars at several heights, a ladder overhead, parallel bars and a bench for sit-ups; a walker and a leg press for two; and a board that shows how to use them."],
      [("Replaces", PARK), ("Where", "300 outdoor gyms from OpenStreetMap"), ("Textures", BOARDS), ("Source", TOYS)], eye=[.3, .3, 1.3]),
    P("doors", HOUSE, "House doors at the level of the pavement",
      ["Every house door used to stand two to four steps above the pavement, because the photographs the doors were taken from show it so. In Prague those steps are inside the house. The sill now lies on the pavement, also on a slope, and the door is that much taller.",
       "The bells hang at the height of a hand, and the plinth ends beside the door. About a quarter of the low houses and panel blocks keep their steps."],
      [("Replaces", "Two to four granite steps in front of every door"), ("Where", "Every house drawn in detail"), ("Textures", "None new"), ("Unfinished", "From far away the flat picture of the front still shows the door above its steps")]),
    P("greens", FRONT, "Colour of leaves and lawns",
      ["Sunlit leaves and lawns were more colourful, and the lawns lighter, than in photographs of Prague. Both were measured against 47 photographs and brought closer: paler leaves in the sun, less blue in their shade, dark gaps inside the crowns, a darker and patchier lawn."],
      [("Replaces", "The earlier colours of the same trees and lawns"), ("Where", "Every tree and lawn"), ("Measured", "Saturation of sunlit green 0.47 in the game before, about 0.33 in the photographs"), ("Textures", "None new")]),
    P("kerbs", STREET, "One kerb instead of two",
      ["Beside many parking lanes two rows of kerb stones lay almost on top of each other. The map draws the road and the parking as two shapes whose edges run some centimetres apart, and each got a kerb. Now only the outer edge has one."],
      [("Replaces", "Two kerbs a hand's breadth apart"), ("Where", "About 3 % of all kerbs in Prague; a quarter of them around Pod Vyhlídkou in Ořechovka"), ("Textures", "None new")]),
    P("walls", HOUSE, "Plaster and dirt on bare walls",
      ["Walls without windows between two houses were painted in one even colour wherever they stood free. They now have the uneven plaster, streaks and splashed foot of every other wall. So do the walls of transformer houses and garages.",
       "Walls the house next door hides completely stay as they were, so they cost nothing."],
      [("Replaces", "One flat colour"), ("Where", "Every surveyed house, garage or shed with a free wall that has no windows"), ("Cost", "Up to about 1,350 more triangles through the wall shader in a dense map area"), ("Textures", "None new")]),
    P("streetplate", STREET, "Street name plates",
      ["Vaulted enamel sheets of 80 by 40 cm with raised white letters, the blue rim and four bolts, after the standard Prague plate. The letters are cut as shapes, so they stay sharp however near you stand. The area and district below the name come from the map.",
       "No two are the same age: old ones have a wider hand-drawn letter, dull glaze, chips down to the rust around the bolts and streaks below them; new ones shine and mirror the street.",
       "Corner houses with a shop on the ground floor used to have no plate at all. It now hangs above the shop, on the nearest wall that is really flat, up to about five metres high."],
      [("Replaces", "A flat picture of a plate, at few corners"), ("Where", "House corners at street junctions: around Slezská 11 instead of 1, in Žižkov 20 instead of 9 within 160 m"), ("Textures", "None: letters are geometry, enamel is drawn by the shader"), ("Based on", "The city's rules for street plates, makers' sizes, and photographs on Wikimedia Commons, looked at only"), ("Source", "Letters from the open fonts Sofia Sans, Saira and Archivo Narrow (OFL 1.1)"),
       ("Unfinished", "Only on houses drawn in detail; none on posts in housing estates")]),
    P("houseplate", STREET, "House numbers",
      ["The red plate with the house's registered number, its quarter and district, and the blue one with the number in the street below it, in their real sizes. Both are vaulted enamel like the street plates and age separately, so now and then only one of the two has been replaced."],
      [("Replaces", "Two smaller flat pictures, the red one without its quarter"), ("Where", "Beside house doors whose address is on the map"), ("Numbers", "The real ones from the map"), ("Textures", "None"), ("Source", "Letters from open fonts (OFL 1.1)")]),
    P("fuel-pump", STREET, "Petrol pumps",
      ["Two pumps on a kerbed island, with four hoses a side, a display that adds up, a card terminal, pump numbers, an extinguisher, a bucket and paper towels, and yellow and black hoops that have been scraped. The concrete is stained where cars stand."],
      [("Replaces", "Nothing: under the roof was a solid block"), ("Where", "867 pumps on 441 islands under the rebuilt roofs. In 11 map areas there was no room, so only columns stand there"), ("Cost", "A pump has 16,332 triangles beside you, 3,176 from 9 m and 78 from 23 m; the file grew by 2.4 MB for all petrol station pieces"), ("Textures", "None of its own"), ("Unfinished", "The kerb of an island isn't solid, so feet sink into it by 16 cm. Nobody fills up yet"), ("Source", OWN)], eye=[.5, .15, 1.3]),
    P("fuel-roof", STREET, "Petrol station roof and price board",
      ["161 petrol station roofs in Prague were solid blocks down to the ground. They are now open: a band with a lit edge and the name, a ceiling of white planks with lamps, columns with signs, a price board, vent pipes, filler covers and an air and water post.",
       "The four brands, Jiskra, Sever, Lípa and Dálka, are invented."],
      [("Replaces", "A solid block with windows painted on it"), ("Where", "161 roofs at 128 stations. 47 others stay solid, mostly because the map measured shop and roof as one body"), ("Cost", "About 90,000 triangles for a whole station when you stand at a pump, 2,000 to 3,000 from above (estimate)"), ("Textures", "None of its own"), ("Unfinished", "The concrete lies in separate fields and can look patchy"), ("Source", OWN + " Outlines: OpenStreetMap contributors, ODbL.")], eye=[.45, .02, 1.5]),
    P("treecrowns", GREEN, "Trees you stand under",
      ["Leaves now have their true size: 6 to 10 cm on a lime, 12 to 20 cm on a plane. They sit in small sprays on curved twigs, so a crown has a ragged edge, gaps, limbs you can see and a dark inside. Light shines through a leaf only where the sun reaches it.",
       "Lime, maple, plane and chestnut are easier to tell apart, and there is a new tree, the false acacia. Lemon-yellow and mustard trees in summer are gone."],
      [("Replaces", "Crowns made of large flat bunches of leaves"), ("Where", "Street and park trees within about 58 m; trees further away keep their models. Crowns seen from above are drawn from smaller bunches too"), ("Cost", "Up to 1.6 times the triangles of a near tree, for example 3,193 to 5,096 for a large one; 1.7 MB more video memory"), ("Source", "Own model and own drawings of leaves"),
       ("Unfinished", "Some trees change species, because the map rarely says what they are")]),
    P("conifers", GREEN, "Spruces and pines",
      ["Spruces have whorls of drooping boughs with hanging side twigs, dead grey twigs near the trunk, a few cones and gaps in the outline. Pines are new: a bare trunk, orange higher up, and an open crown of clumped needles. From above they no longer look like paper stars, and snow lies on the boughs instead of painting the whole tree white."],
      [("Replaces", "One stiff fan-shaped spruce for every conifer"), ("Where", "Every conifer on the map; wide crowns are pines, mostly in groups"), ("Triangles", "Spruce 506 before, 1,520 near you and 484 from above; pine 1,022 and 332"), ("Cost", "1 MB more video memory. A wood of 140 conifers from above took 30 % longer in a test drawing"), ("Source", "Own model and own drawings of needles"),
       ("Unfinished", "From half a metre the twigs still show that they are flat cards")]),
    P("bushes", GREEN, "Bushes in parks and gardens",
      ["Three habits instead of one: arching like forsythia, dense like privet, and creeping juniper. Their leaves are small, and you can see the stems at the foot."],
      [("Replaces", "One bush made of large flat leaves"), ("Where", "Bushes within about 58 m of you"), ("Triangles", "1,270 before, 504 to 1,008 now"), ("Source", OWN), ("Unfinished", "In spring the blossom shows only on bushes further away")]),
    P("lawnedge", GREEN, "Edges of lawns",
      ["Grass used to end at paths and kerbs like cut paper. The edge is now worn back to bare earth in one place and grown over the path in another, with a dark seam and moss against stone and trodden corners where two paths meet. Longer grass stands where a mower doesn't reach: at kerbs, fences, walls and round trunks. Grass no longer sticks out of garden walls."],
      [("Replaces", "A straight cut"), ("Where", "Wherever grass meets a path, paving, a kerb, sand or a sports court"), ("Cost", "3,800 to 17,300 triangles and at most 0.4 MB in a map area of 250 by 250 m"), ("Textures", "None new")]),
    P("lawn", GREEN, "Grass and the floor of woods",
      ["Up close a lawn was a chequer of green squares with blades standing in rows like combs. It now shows short blades lying every way, clover, moss, dry grass and small bare spots, with narrow tufts standing out of it.",
       "Under the trees of a wood there is no lawn any more: earth, dead leaves, ivy and a little thin grass."],
      [("Replaces", "The same green squares everywhere"), ("Where", "Every lawn, meadow and wood"), ("Cost", "Lawns take about 1.2 to 1.3 times as long to draw near you and the same from above; 2.8 MB of video memory together with the bark"), ("Source", "Own drawing"), ("Unfinished", "The earth of a wood can stop in a straight line where the map cuts it")]),
    P("bark", GREEN, "Bark and the feet of trees",
      ["Lime, maple, plane, chestnut, birch, acacia and conifers have bark of their own, without the line where the picture used to be mirrored. Some green grows on the north side of the foot. On a slope the foot of the trunk now follows the ground instead of ending in a flat cut.",
       "The three stakes of a newly planted tree stand only by trees a few years old. They used to stand by thick trees too, even in the woods."],
      [("Replaces", "Nearly the same bark on every tree"), ("Where", "Every tree near you"), ("Source", "Scans by Poly Haven (CC0), already in the game")]),
    P("rain", LIGHT, "Wet streets",
      ["In rain the ground turned pale and milky, with flat blue puddles and rings as large as plates. Wet stone and asphalt are now darker than dry, and shine only at a low angle. Puddles lie in gutters, ruts and hollows, with an uneven dark edge, and mirror the sky and the dark houses. Drops make small thin rings in standing water only.",
       "At night the lamps, cars, signals and lit shop windows leave long broken reflections. Walls are damp at the foot, and after rain the high spots dry first."],
      [("Replaces", "Milky ground and round spots of light"), ("Where", "The whole city, in rain and while it dries"), ("Cost", "No measurable difference in a test drawing"), ("Unfinished", "The reflections also fall on lawns. Drying was only checked in a test drawing")]),
    P("stonewalls", STREET, "River walls, retaining walls and parapets",
      ["Every wall of this kind used to carry one stretched picture of stone. The embankment is now laid in dressed blocks with joints, other walls are rubble in mortar, cast concrete or old plaster with brick showing through, and they have cap stones that stand a little proud.",
       "Rain runs down below the caps, rust and lime leave streaks, the foot is damp and mossy, and here and there somebody sprayed a tag."],
      [("Replaces", "One stretched picture of stone on every wall"), ("Where", "The embankments, terraces, railway cuttings, garden and park walls. The map doesn't name the material: by the river it is dressed stone, by railways and motorways concrete, elsewhere it goes by the quarter"), ("Cost", "About 500 triangles in a map area on average, 14,500 at most. A screen full of rubble wall takes 1.4 to 1.6 ms instead of 0.2 on the MacBook"), ("Source", "Drawn by the shader over scans already in the game"), ("Unfinished", "Starting the game on Windows takes longer: preparing the ground's materials took 28 seconds, against 17 to 19 before grass, rain and these walls")]),
    P("extensions", HOUSE, "Doors and windows for blank extensions",
      ["The low extensions and built-on garages of houses were blank boxes. They now have a garage door where a car can get to it, a side door on a step, small barred windows, vents, a downpipe and a folded sheet edge along the flat roof. Some short walls stay bare."],
      [("Replaces", "Blank boxes"), ("Where", "About 600,000 pieces in the whole city, worked out from a sample; all invented from the size and place of the wall"), ("Triangles", "Side door 1,246, window or vent 602, gutter or edge 564, downpipe 1,100; 12 to 42 from afar"), ("Source", "The yard door, yard window and garage models made earlier"), ("Unfinished", "One door and one window model, so rows of extensions look alike. Tall blank walls behind them are still blank")]),
    P("nets", SPORT, "Nets and wire fences from a distance",
      ["A few metres away, goal nets and wire mesh turned into a grid of black dots. They now fade evenly, as fine wire does."],
      [("Replaces", "A pattern of dots"), ("Where", "Court fences, goal nets, tennis nets, trampolines, scaffold netting")]),
    P("roofcover", ROOF, "What roofs are covered with",
      ["From above, light sheet metal used to break into white blocks, and large flat roofs were salmon pink with orange planks, because the map gives roofs it never measured one of eight default pinks. They now have felt in strips, silver paint, gravel, plastic membrane or standing-seam sheet, chosen by size and kind of house.",
       "Seams follow the slope, flat roofs have patches, drains and metal edges, and green roofs that were only grey felt in a greenish photograph are felt again."],
      [("Replaces", "Pink flat roofs, false lawns and flickering sheet metal"), ("Where", "Every roof in Prague"), ("Measured", "Colours compared with the public aerial photographs of ČÚZK (CC BY 4.0), looked at only"), ("Textures", "None new")]),
    P("courts", SPORT, "Seamless courts, trodden sand, clay and paths",
      ["Rubber courts and playgrounds were drawn as concrete slabs with joints. They are now one seamless surface with granules, bleached patches and scuffs. Old puddles have left silt on them, and an old coat has flaked off here and there. Sand is trodden, clay shows the streaks of the drag mat, and park paths are grey grit with small stones."],
      [("Replaces", "Concrete joints and smooth blurred ground"), ("Where", "Every court, playground, sandpit and unpaved park path"), ("Textures", "None new"), ("Unfinished", "Wear isn't yet placed at goals and baselines")]),
    P("roadwear", STREET, "Road mends, painted lines and paving patterns",
      ["Mends in the asphalt are close in tone to the road, with worn seals and trenches along or square across the street, instead of dark panes. Wheel tracks fade out instead of ending square. The blue line of residents' parking is a duller, narrower paint, worn through where tyres cross, and painted edges are smooth.",
       "From above, the black and white patterns of mosaic pavements can be read."],
      [("Replaces", "Dark rectangles, neon blue lines, jagged edges and a plain tan pavement from above"), ("Where", "Every street"), ("Textures", "None new")]),
    P("shadows", LIGHT, "Shadows that touch what casts them",
      ["Shadows began half a metre to nearly a metre away from posts, walls and people, so things seemed to float and a sunny strip ran along shaded walls. They now start at the foot. Their edges run evenly across the paving instead of breaking up stone by stone."],
      [("Replaces", "A gap of 25 to 54 cm along walls, now 1 to 5 cm"), ("Where", "Everywhere in sunshine"), ("Unfinished", "The time per frame on Windows isn't measured yet")]),
    P("sun", LIGHT, "A noon sun that isn't orange",
      ["At noon under a clear sky asphalt looked beige and paving like sand, because the high sun had the colour of a low one. It now has the colour that daylight has at that height. Morning and evening stay as they were."],
      [("Replaces", "A sun of the same warm colour all day"), ("Where", "Clear and partly cloudy days, sun higher than 20 degrees"), ("Your choice", "This changes the look of the whole city. It is one line, so it is easy to undo or tune")]),
    P("sky", LIGHT, "Clouds",
      ["The sky used to blend four painted views of the same clouds, which low down crossed in a fan of V shapes. Each ray now walks through a real layer of cumulus and takes light from the sun, so clouds have flat grey undersides, bright tops and gaps, and get smaller towards the horizon. Overcast days have a closed, lumpy layer.",
       "Rivers and cars mirror the same clouds, and the shadows on the ground belong to them."],
      [("Replaces", "Smeared clouds in the shape of a fan"), ("Where", "The whole sky, in every weather"), ("Cost", "About 0.6 to 0.9 ms more per frame when the sky fills the screen; the file is a third smaller"), ("Source", "Computed by a script, no photographs"),
       ("Unfinished", "Clouds close to the horizon look a little cobbled, and around the evening sun their rims are bright all round")]),
    P("glass", HOUSE, "Window panes",
      ["All panes in a street used to mirror the same picture. Each house now mirrors its own street, of its own width and height, every casement leans a little differently, about one in fourteen is ajar, and panes carry dust and dried rain. Brown scratches and bricks that showed through the glass are gone."],
      [("Replaces", "One reflection for every house"), ("Where", "Houses near you"), ("Textures", "None new")]),
    P("plaster", HOUSE, "Damp and broken plaster",
      ["Houses now differ in upkeep. One in five is freshly painted. Neglected ones are damp at the foot, with a line of salts, and about a third of those have lost plaster beside doors and at corners, down to the first coat or the bricks. Low buildings stand on a plain rendered footing instead of a picture stretched along the slope."],
      [("Replaces", "Fronts that all aged alike"), ("Where", "Plastered houses near you"), ("Cost", "About 7 % more graphics time when such a wall fills the picture"), ("Textures", "None new"), ("Unfinished", "Where a wall is still the simple version, the grooves of two neighbouring parts don't always meet")]),
    P("tactile", STREET, "Warning strips at crossings",
      ["The studded and ribbed strips for blind people at every crossing were one flat pink. They are now laid in blocks of 20 cm from different batches, with dust between the studs and studs worn pale."],
      [("Replaces", "A flat pink patch"), ("Where", "Every pedestrian crossing on the map"), ("Textures", "None new")]),
    P("print", STREET, "Small print, tags and cloth",
      ["One sheet of pictures behind all of the above: timetables, a made-up tram map, warning plates, throw-ups and tags, torn notices, old stickers, leaves, departure boards, a rug and the washing."],
      [("Where", "On the shelters, cabinets, machines, post boxes and washing"), ("Cost", "5.6 MB of video memory, half of one sheet"), ("Source", "Drawn with an image generator for this game; type set by script. All names, numbers and texts are invented.")]),
]
# file in PICTURES (without its ending), name of the button, caption
SHOTS = {p["id"]: [] for p in PIECES}
for line in (here / "pictures.txt").read_text(encoding="utf-8").splitlines():
    if line.strip() and not line.startswith("#"):
        piece, file, name, caption = (v.strip() for v in line.split("|"))
        SHOTS[piece].append((file, name, caption))
(out / "pictures").mkdir(parents=True, exist_ok=True)
hero = None
for p in PIECES:
    p["kind"], p["kindName"] = p["kind"]
    p["pics"] = []
    for file, name, caption in SHOTS[p["id"]]:
        src = next((f for e in (".png", ".jpg") if (f := pictures / (file + e)).exists()), None)
        if not src:
            print("no picture", file)
            continue
        to = out / "pictures" / (file.replace("/", "-") + ".webp")
        if not to.exists() or to.stat().st_mtime < src.stat().st_mtime:
            im = Image.open(src).convert("RGB")
            im.thumbnail((1920, 1920), Image.LANCZOS)
            im.save(to, quality=82, method=6)
        p["pics"].append({"name": name, "src": f"pictures/{to.name}", "cap": caption})
        hero = hero or p["pics"][-1]
    if p["id"] in levels:
        p["levels"] = levels[p["id"]]
        p["facts"].insert(2, ["Triangles", ", ".join(f"{n:,} {k.lower()}" for k, n in p["levels"]) + " as shown here"])
    if not any(c in q["name"] for q in p["pics"] for c in ("Eye", "In the")) and p["id"] != "print":
        p["facts"].append(["Unchecked", TESTING])
text = (here / "lead.txt").read_text(encoding="utf-8").strip()
(out / "pieces.json").write_text(json.dumps({"lead": text, "hero": {"src": hero["src"], "alt": hero["cap"]}, "pieces": PIECES}, ensure_ascii=False, indent=1), encoding="utf-8")
shutil.copyfile(here / "index.html", out / "index.html")
print(len(PIECES), "pieces", sum(len(p["pics"]) for p in PIECES), "pictures", sum(f.stat().st_size for f in out.rglob("*") if f.is_file()) // 1024, "KB")
