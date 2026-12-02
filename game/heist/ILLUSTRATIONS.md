# Heist illustrations

The ten system paintings in [public/heist-art](../public/heist-art/) were generated with the built-in image generation tool. Each system uses one painting across its agenda, contract, upgrade and hardware forms. The SVG renderer reads the title, stats and rules from the scenario catalog. The two Corp upgrades have different rules, so each gets its own face and set number. No text or frame is baked into the paintings.

Original illustrations were encoded as 960-pixel-wide WebP at quality 86. The release image needs the WebP files. Source PNGs, proofs and generated card faces stay out of Git.

## Safehouse map

[safehouse.webp](../public/heist-art/safehouse.webp) is an original 1536 × 1024 view of New Angeles made with the built-in image generator and encoded at WebP quality 87. It is served as its own static asset. Station at upper left, lab at upper right, wharf at lower left, market at lower right, radio dishes near the bottom and a central rooftop mark the six anchor points. The district controls, route lines, illuminated neighborhoods and beacons are live overlays in [heistCity.tsx](../ui/heistCity.tsx). Keep the original framing when replacing this painting.

## Card frames

The [frame renderer](../server/systemArt.ts) lays out all 40 faces at 600 × 840. Preserve the full width of the original 3:2 paintings in the illustration window. Stat positions match the regular deck. Agendas use a pale upper-right advancement disc and a point badge on the left. Upgrades use an upper-left hexagon and a trash badge at lower right. Hardware uses a round upper-left socket. Contract upgrades share the upgrade frame and say **Contract** on the type line.

The tinted paper field and small-cap nameplate keep the card readable on the dark table. A low-contrast 7 watermark and the Heist set mark distinguish the set. The optional hardware reward has its own divider and label so players can tell which ability applies after taking the card. At board size the inspect control sits on the upper-right of the illustration to leave the printed name and cost clear.

## Shared prompt

Original atmospheric digital gouache illustration for a cyberpunk tabletop game's card art window. Landscape composition, aspect ratio 3:2. One cinematic moment in a near-future Brazilian megacity, a high-end editorial sci-fi painting with visible angular brush strokes, rich material textures, dimensional lighting and a clear bold silhouette that reads when small. Lived-in technology and human presence. Use a distinctive limited palette for this scene, blacks with colored shadows, local vivid lights. Keep the focal subject in the center 60% with the peripheral edges safe for cropping. Full bleed art only. No title, no text, no lettering or numbers, no typography, no UI, no playing-card frame, no margins, no logo, no watermarks, no collage or panels.

## Scene prompts

The shared prompt was followed by one of the following.

### switchboard.webp

SWITCHBOARD. Eye level close-up inside a high-rise communications exchange after dark. A young Black Brazilian woman with cropped dark curls in a burnt-orange jacket seen in three-quarter profile on the left, focused, lit by concentrated honey light, plugs a thick amber-glass optical jack into a sculptural radial patch bay just right of center. Several glowing amber cables fan out to overhead black arcs, scattered tiny receiver lights. Through the distant window blue night skyline, reflections in the glass. Indigo, oxidized orange, electric gold. The amber connector at her fingertips is the focal point.

### index.webp

INDEX. An enormous rotating spine of translucent violet archival wafers, catching slivers of pearlescent lime light, inside an automated underground library. In close-up a synthetic pale silver hand pulls a single jewel-green wafer free from the spiraling glass column. Through the glass, an archivist's eyes focus on its surface. Layers recede in luminous perspective. Violet, lavender, acid green and fog-blue. The spiral is the instantly recognizable silhouette.

### voltage.webp

VOLTAGE. A porcelain-white induction coil is glowing orange-hot inside a ragged black electrical cabinet in a rooftop power substation. Electric blue arcs jump across two coils above a copper torus, city windows below blink into darkness. A technician's rubber-gloved hand steadies a manual dial in the foreground at the bottom left. Expressive broad brush shapes, charged air and wet metal. Deep petrol blue, neon-cyan electricity, ember-red copper.

### salvage.webp

SALVAGE. At a crowded rooftop electronics bazaar before sundown, a sharp-eyed Brazilian scavenger in a saffron hood uses tweezers to lift a tiny glittering turquoise processor from the cracked, dented pink housing of an obsolete industrial drone. Gleaming brass hand tools and a platter of colorful old components. His weathered face and aqua chip both readable medium close-up. Coral-pink concrete, golden evening sun, dark turquoise shadows. Resourceful, intimate mood with grit.

### express.webp

EXPRESS. In the rain at night, in a dramatic low-angle close view, a bright scarlet streamlined pneumatic data carrier is shooting along one of twin maglev rails suspended high between towers. Through one window a messenger braces against the seat, reflected city lights flooding its glistening side. Bold diagonal, streaks of vapor and rain, arcing brake lights. Vermilion and cream vehicle, indigo metro towers, dark cobalt sky, pale pink urban haze. Evoke brief speed and urgency.

### perimeter.webp

PERIMETER. A colossal luminous circular gate set into weatherworn reinforced concrete on a seaside research island. A second gate illuminates along the causeway beyond it. At dawn a single athletic young courier in a cobalt coat is caught mid-step, reflected in the shallow water below the ring as a fan of golden scan light sweeps away from them. Dramatic graphic ellipse, sunlit ochre concrete, deep ocean turquoise, brilliant yellow beam. The first golden ring dominates the center.

### backup.webp

BACKUP. A close intimate view of a stressed middle-aged Latina data technician in a faded red overshirt, seen in left profile pressing two matching translucent optical memory drives into adjacent cradles. Twin rectangular slabs emit cherry pink and icy cyan light in alternate pulses, lighting the technician’s tired eyes and hands. A faint double image of her face is reflected in a smoke-glass console above, as if the memory is duplicating. Moody plum shadows, candy pink and Arctic blue, slightly industrial detail.

### probe.webp

GHOST PROBE. A hand-sized, delicate translucent biomimetic jellyfish-shaped network probe made of frosted glass and graphite fins drifts down a moonlit blue server corridor full of haze. Spectral threads curl and spark along its belly like fiber-optic tentacles. A pale mint halo around its body, faint ghostly afterimage behind it. Far below, a tiny maintenance worker stands looking up. Otherworldly, clear opalescent silhouette against nearly black navy. Teal, icy white, storm blue.

### slipstream.webp

Slipstream. A courier leaning low over a slim, heavily modified racing motorcycle, splitting rain between rows of slow traffic along a high coastal expressway. A bold sweeping wake of luminous teal spray, vivid orange sunset glowing through tower canyons in the distance. Close to wet pavement, a dramatic three-quarter front view, low and fast, strong diagonal shape and a sense of impossible speed.

### workbench.webp

Workbench. In an improvised night-market workshop, close up looking down over a technician’s worn bronze prosthetic hand and bare hand carefully replacing a luminous component in a rugged open cyberdeck, under the floating jade light of a delicate translucent holographic exploded schematic of its circuitry. Intimate pool of mint green work light, vivid fuchsia awning, coiled cables and dark out-of-focus market stalls at night. Tactile analog electronics, brass and scratched plastics.

## Raid planning map

[city-routes.webp](../public/heist-art/city-routes.webp) is a 1536 × 1024 painting encoded at WebP quality 88. [RaidMap](../ui/raidMap.tsx) positions the four sites dealt for the current route on six permanent landmarks. The colored paths, moving signal, tower, and site controls are live overlays. Preserve the framing and landmark positions when replacing this painting.

### Map prompt

Create a single full-bleed atmospheric background painting for a cyberpunk Netrunner strategy game's playable city map. Wide landscape 3:2 composition. A breathtaking aerial oblique bird's-eye view looking STEEPLY DOWN over the night city of New Angeles, a futuristic coastal Brazilian megacity. The whole frame is urban terrain, no sky or horizon. Paint finely crafted, expressive angular digital gouache, like a production environment painting for a lavish animated science fiction film. Substantial architectural detail, gritty mist and broad graphic painted shadows, legible silhouettes, deep navy ink and petrol blue shadows, luminous mint-teal reflected lights and sparing hot vermilion traffic. A crooked estuary of deep dark rainwater winds between dense island districts, tiny ferries and tracer lit bridges cutting across the river. Narrow golden and orange threads of road lights cross the urban texture. At the exact center, one distinct tall brutalist corporate arcology compound, a split angular tower with red-orange illuminated crown, rises above the surrounding city. Give the city six surrounding distinctive natural neighborhoods: top left angular low warehouse docks with cranes, top right a pale biotech complex, mid left municipal concrete blocks, mid right neon financial district, bottom left a group of massive white communication dishes on a roof, bottom right a round armored vault structure by the water. Dense dark city lights run off all edges. Let the central tower stand out, but keep the color and contrast of the surrounding intricate city restrained enough for on-screen navigation overlays that I will add later. Pure immersive cinematic painting. NO graphics, absolutely NO text, labels, words, numbers, marks, lines drawn over the city, interface, holographic rings, overlays, routes, map pins, emblems, icons, people in foreground, borders, compass or frames.

## Raid locations

Six wide establishing shots appear in the briefing and on a matching end-of-heist result. The Headquarters and homecoming paintings carry the route into the finale and debrief. Each is a separate original painting generated with the built-in image tool, encoded at 1152 pixels wide and WebP quality 85. Each prompt begins with this paragraph.

Original cinematic location painting for a cyberpunk heist game set in New Angeles. Ultra-wide landscape 2.75:1 composition suitable for a wide letterbox banner. Digital gouache, bold expressive angular brush marks, atmospheric painted detail, like a beautiful sci-fi animation background. Deep navy blacks and luminous accents. Put the main subject on the RIGHT two-thirds of the frame, centered vertically, with some dark shadow and negative space to the left. Location is the hero, tiny people only for scale. No UI, no lettering, no typography or numbers, no logo, no symbols, no border, no collage, no watermark.

### site-exchange.webp

The Exchange. From above a bustling circular stock exchange trading pit in the clouds, rimmed in shimmering gold light. Bright, undulating golden streams of data weave between banks of screens and sweep around cylindrical ticker displays, dozens of silhouetted workers, huge Art Deco observation windows out onto the city's needle towers and rose dusk sky. No legible words or writing anywhere.

### site-vault.webp

The Vault. Following a single tiny security patrol on a catwalk deep under a bank. Enormous twin armored round chrome vault doors side by side in heavy brutalist concrete. A ribbon of sharp cerulean scanning light cuts through steam and glints off black steel, the edges of the doors glow amber. Cinematic shadows, scale, mystery.

### site-warehouse.webp

The Warehouse. Rainy blue hour on the industrial waterfront. A cargo container suspended from above by a towering orange gantry crane, a huge dark hangar doorway alive with sodium light and steam. Two tiny silhouettes in hi-vis rain jackets at the end of the dock. Colorful shipping containers, wet reflections, rust, ocean, distant neon skyline. Deep cobalt and blazing tangerine.

### site-lab.webp

The Test Lab. Inside a translucent geodesic dome on a tropical biotech campus. A large floating luminous lime-green plant with intricate roots suspended in a transparent cylindrical tank at right. A tiny scientist looking on. Layers of white overhead rings, tall banks of hydroponics and wet glass, pale jade, acid green and cool turquoise, night city visible behind the dome.

### site-evidence.webp

The Evidence Room. A giant municipal archives warehouse. Long receding towers of plum-black evidence drawers and rows of suspended translucent evidence pouches lit up from within, small crimson lights, intense violet reflections. A lone archivist in profile in the right half holds an open case at chest height, a slash of vivid apricot light cutting across the dust-filled space.

### site-relay.webp

The Relay. A massive pale satellite dish in silhouette high over the lights of coastal New Angeles, offset to the right, pointed into the night. A tiny technician in a red jacket on a scaffolding walkway below. Smaller dishes on other rooftops, a distant space elevator tapering into an electric twilight sky, dramatic purple clouds, coral sunset over the bay. Indigo, ultraviolet and glowing salmon pink.

### site-headquarters.webp

Headquarters. A close, cinematic view from the roof of a neighboring corporate building, looking upward at the central landmark from the city map. A massive brutalist split black triangular arcology on a fortified river island extends up into heavy rainy night clouds, two towering angular blades of concrete with hot vermilion light emanating from the vertical slit between them and glowing red aircraft beacons. Banks of rainlit traffic across the city. Tiny investigation searchlights sweep across wet facades, tropical night haze, foreboding. Emphasize the twin glowing red fins of the crown against the blue-gray mist in the right half.

### site-homecoming.webp

Safehouse, dawn after the big job. View from just inside an empty, dark concrete rooftop hideout looking across the coastal slum rooftops at the pale golden morning rising over the futuristic high-rise tower skyline. Unmade hammock, bedroom wall and loose dangling cables in the shadows at left, scuffed metal cyberdeck and camera on the concrete balcony rail at right. The nerve of a city waking up, soaring birds over the bay. A sunbeam catches glowing dust motes. Warm peach light and cold navy shadows.
