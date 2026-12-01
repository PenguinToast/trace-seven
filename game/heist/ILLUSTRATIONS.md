# Heist system illustrations

The eight original paintings in [public/heist-art](../public/heist-art/) were generated with the built-in image generation tool. Each system uses one painting across its agenda, contract, upgrade and hardware forms. The SVG renderer reads the title, stats and rules from the scenario catalog. The two Corp upgrades have different rules, so each gets its own face and set number. No text or frame is baked into the paintings.

Original illustrations were encoded as 960-pixel-wide WebP at quality 86. The release image needs the WebP files. Source PNGs, proofs and generated card faces stay out of Git.

## Safehouse map

[safehouse.webp](../public/heist-art/safehouse.webp) is the ninth painting, an original 1536 × 1024 view of New Angeles made with the built-in image generator and encoded at WebP quality 87. It is served as its own static asset. Station at upper left, lab at upper right, wharf at lower left, market at lower right, radio dishes near the bottom and a central rooftop mark the six anchor points. The district controls, route lines, illuminated neighborhoods and beacons are live overlays in [heistCity.tsx](../ui/heistCity.tsx). Keep the original framing when replacing this painting.

## Card frames

The [frame renderer](../server/systemArt.ts) lays out all 32 faces at 600 × 840. Preserve the full width of the original 3:2 paintings in the illustration window. Stat positions match the regular deck. Agendas use a pale upper-right advancement disc and a point badge on the left. Upgrades use an upper-left hexagon and a trash badge at lower right. Hardware uses a round upper-left socket. Contract upgrades share the upgrade frame and say **Contract** on the type line.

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
