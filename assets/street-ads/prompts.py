"""Prompts for the generated campaign pictures (scripts/generate-art.mjs).

  python assets/street-ads/prompts.py > prompts.json
  node scripts/generate-art.mjs --out docs/evidence/night/art/street prompts.json
"""
import json

P = "A flat, print-ready advertising poster, portrait 2:3, full bleed, straight on, no frame, no wall, no mockup, no border. Professional contemporary Czech graphic design, strong hierarchy, generous margins so no lettering touches the edge. "
L = "A flat, print-ready billboard artwork, landscape 3:2, full bleed, straight on, no frame, no wall, no mockup. It will be cropped to a 2.1:1 strip, so ALL lettering and the subject must lie in the middle 60 percent of the height, with only plain background above and below. Very large type, few words, readable at speed. Professional contemporary Czech graphic design. "
W = "A flat scan of a faded hand-painted advertisement from about 1930, portrait 2:3, full bleed, straight on, painted by a Czech sign writer directly on pale lime plaster, no frame, no building, no windows. Two or three muted earth colours, chalky, worn away in patches where the bare plaster shows. "
only = " The only lettering in the picture, spelled exactly with its Czech diacritics: "
prompts = {
    "p-pivo": P + "Appetising studio photograph of a cold half-litre glass mug of golden unfiltered lager with a thick white foam and droplets, on a deep bottle-green background, a small kingfisher emblem at the bottom." + only + "headline 'Jedna a jdeme.' and at the bottom 'Pivovar Ledňák' and 'nefiltrovaná jedenáctka'.",
    "p-ton": P + "Campaign for an invented mobile operator: photograph of two paper-cup telephones joined by a taut bright orange string against a plain violet background, playful still life." + only + "headline 'Slyšíme se.' then '399 Kč měsíčně' and the wordmark 'tón'.",
    "p-dubek": P + "Furniture sale: photograph of a comfortable teal velvet sofa with one mustard cushion floating slightly tilted in the air against a warm peach studio wall, soft shadow." + only + "headline 'Lehněte si na to.' and a round red sticker '−40 %' and at the bottom 'Dubek nábytek'.",
    "p-sova": P + "Museum night poster: bold cut-paper illustration of a wise owl whose body is a town house with lit windows, midnight blue, cream and orange." + only + "headline 'Muzejní noc' then '13. června' and 'vstup volný'.",
    "p-chleb": P + "Bakery poster: close photograph of a crusty round Czech caraway loaf, flour dusted, one slice cut, on a tomato-red background, hard light." + only + "headline 'Ještě teplý.' and at the bottom 'Pekárna Za rohem' and 'od šesti ráno'.",
    "p-pojistka": P + "Insurance campaign, dry humour: photograph of a ginger cat sitting proudly beside a smashed blue vase on a parquet floor, plain light-blue wall." + only + "headline 'To nic. To kocour.' and at the bottom 'Stříška pojišťovna'.",
    "p-beh": P + "City run poster: energetic flat geometric illustration of the legs of three runners crossing a stone arched bridge over a river, coral, teal and cream, screen-print grain." + only + "headline 'Běh přes mosty' then '10 km' and '9. května'.",
    "p-bezinka": P + "Elderflower lemonade: fresh studio photograph of a clear glass bottle of pale lemonade with a plain green cap and a plain cream label, elderflower sprigs, lemon slice, ice, on a light lime-green background." + only + "headline 'Bezinka' then 'limonáda bez chyby'; the word 'Bezinka' also on the label.",
    "p-racek": P + "Theatre poster in the tradition of 1960s Czech posters: collage of a seagull made from torn letters and a woman's eye engraving, bone white, black and one red." + only + "headline 'Racek' then 'A. P. Čechov' and 'Divadlo U plynárny'.",
    "p-sklo": P + "Exhibition poster: photograph of a cut-crystal cobalt glass vase, sharp refractions, on a pale turquoise background." + only + "headline 'České sklo' then 'výstava do 30. září' and 'Dům U zlaté vrány'.",
    "p-trhy": P + "Farmers' market poster: linocut illustration of pears, a cheese wheel, a fish and dahlias tumbling from a crate, dark green, ochre, cream." + only + "headline 'Trhy na náplavce' and 'každou sobotu 8–14'.",
    "l-pivo": L + "A cold half-litre glass mug of golden unfiltered lager with thick foam at the right, deep bottle-green background, studio photograph." + only + "headline 'Jedna a jdeme.' and smaller 'Pivovar Ledňák'.",
    "l-dubek": L + "A long teal velvet sofa with a mustard cushion on a warm peach studio background, studio photograph." + only + "headline 'Lehněte si na to.' and a round red sticker '−40 %' and smaller 'Dubek nábytek'.",
    "l-ton": L + "A paper-cup telephone at the left and another at the right joined by a taut bright orange string running across the whole picture, plain violet background, playful still-life photograph." + only + "headline 'Slyšíme se.' and '399 Kč měsíčně' and the wordmark 'tón'.",
    "l-byty": L + "Property development: clean architectural illustration of a white modern apartment house with balconies, young trees and a small river at dusk, at the right; calm pale sky at the left." + only + "headline 'Bydlete u vody.' and smaller 'Nové byty Rokytka'.",
    "l-stavebniny": L + "Builders' merchant: a real claw hammer photographed from above at the right on a bright yellow background, black and red type." + only + "headline 'Máme i ten jeden šroub.' and smaller 'Stavebniny Kladivo'.",
    "l-radio": L + "Radio station: a small red transistor radio wearing headphones, photograph, at the right on a black background, yellow and white type." + only + "headline 'Vstáváme s vámi.' and 'Rádio Kostka 107,3'.",
    "l-pojistka": L + "Insurance campaign, dry humour: photograph of a ginger cat sitting proudly beside a smashed blue vase at the right, plain light-blue background." + only + "headline 'To nic. To kocour.' and smaller 'Stříška pojišťovna'.",
    "w-kava": W + "A steaming coffee cup and three standing herons above curved serif letters, brick red, ochre and faded black." + only + "'KÁVA' and 'U Tří volavek' and 'praží denně'.",
    "w-mydlo": W + "A swan on stylised waves beside a bar of soap, faded blue-green, cream and brown, block letters with drop shadows." + only + "'MÝDLO' and 'Bílá labuť'." .replace("Bílá labuť", "Pěnička") + " ",
}
print(json.dumps(prompts, ensure_ascii=False, indent=1))
