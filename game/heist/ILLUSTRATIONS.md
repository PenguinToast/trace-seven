# Heist illustrations

The ten system paintings in [public/heist-art](../public/heist-art/) were generated with the built-in image generation tool. Each system uses one painting across its agenda, contract, upgrade and hardware forms. The SVG renderer reads the title, stats and rules from the scenario catalog. The two Corp upgrades have different rules, so each gets its own face and set number. No text or frame is baked into the paintings.

Original illustrations were encoded as 960-pixel-wide WebP at quality 86. The release image needs the WebP files. Source PNGs, proofs and generated card faces stay out of Git.

## New Angeles

| Heist | [Safehouse](../ui/heistCity.tsx) | [Raid map](../ui/raidMap.tsx) |
| --- | --- | --- |
| Odd | [Dawn skyline](../public/heist-art/safehouse-dawn.webp) | [Dawn river](../public/heist-art/river-dawn.webp) |
| Even | [Dusk skyline](../public/heist-art/safehouse-dusk.webp) | [Dusk river](../public/heist-art/river-dusk.webp) |

The Safehouse keeps the station and lab above the wharf and market, with the radio dishes at the bottom. The river runs between three pairs of districts with Headquarters at the far end. The first heist has a single central entrance. Keep the center clear of competing detail so the crossing paths read against the water.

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

## City painting prompts

All four scenes are original 1536 × 1024 paintings made with the built-in image generator, encoded as WebP at quality 88. The two views in a pair share the estuary, skyline and light. The elevation changes from a rooftop at the Safehouse to an upriver approach on the job map. The monumental scale and layers of mist draw on [Kirsten Zirngibl’s New Angeles illustration and printed spread for The Worlds of Android](https://www.kirstenzirngibl.com/projects/8116w). No image from the book is shipped or used as an image input.

The first pass placed a rooftop runner and the Beanstalk in both panoramas. In the game, the connection to South Quay crossed the runner and the upper job labels covered the bioroid. The second pass brought the runner lower in the frame and separated the two palettes and rooflines. A final edit moved the river crane and the ad to the outer edges. The diagrams, beacons, district lighting and paths are live overlays.

Each of the four second-pass generations combined the art direction, view, light and scene note in order. The river paintings then used the same edit instruction with the corresponding second-pass painting as input.

### Art direction

A single original full-bleed 3:2 landscape science-fiction painting for a premium cyberpunk card game. Art only, no inset, no border, no typography, UI, symbols or map lines. A striking vision of New Angeles, Ecuador. The world's only space elevator, the Beanstalk, is a vast perfectly vertical dark line rising right out of frame from a visibly GROUNDED industrial anchorage. Around it towering luxury arcologies, impoverished barrios, tangled politics of synthetic people and corporate advertising. Luminous, tactile editorial digital gouache. Deliberately stylized hand-painted planes of color, lost edges in heavy atmosphere, big masses of negative space, unexpected asymmetry, cinematic near-far depth, confident controlled details only at the focal point. 80% calm interlocking graphic shapes, 20% storytelling details. One sweeping visual gesture. Avoid glossy 3D, medieval castles, generic fantasy or travel-poster look, symmetrical layout, repeated windows and any speckled, fiddly things. No texts or legible writing at all.

### Safehouse view

From an improvised hacker's safehouse on an occupied rooftop we look across the working port of New Angeles toward the Beanstalk's massive concrete foot. The city occupies the upper half of the painting. Above the low horizontal stretch of calm tropical harbor in the middle, elevated rail viaducts and dramatic corporate architecture soar from thick fog. A single huge haunting translucent advertisement for a bioroid with a serene face integrated into a building at 65% across, 22% down the frame. In the foreground, a single small silhouetted RUNNER seen from behind, jacked into her beat up computer with a single warm luminous patch cable. Her little rim-lit head is 37% across from the LEFT and 63% down the composition. Very important: she is BELOW the halfway line, just left of center. Her body, head and cyberdeck form one compact group LEFT of the center at the bottom THIRD of the picture. The cyberdeck and her hands are in her lap. A simple antenna dish, a few tropical leaves, one broad tarp, quiet shadow on either side. Dark architectural masses at the four corners where game controls will be placed later. Preserve the middle of the picture as a quiet luminous area of open water. Give this image the intimacy and specificity of a place someone really lives in.

### River view

A VAST river leads up the middle of the picture between two city districts. High oblique aerial view, quite close to looking straight down, yet awe-inspiring towers still rise OUT of the top of frame. The Beanstalk foundation at TOP CENTER is an unmistakable monumental black and gold spaceport extruding out of the city with sharp graphic silhouettes. It meets the water just a quarter of the way down the painting. Bottom three-quarters CENTER must be OPEN and EMPTY gently reflective water with nothing crossing it, filling the entire middle third of the width. TWO asymmetrical distinct banks. Heavy urban masses in deep desaturated blue shadows in six quiet clumps along sides where controls will go. Left industrial port, with a single extraordinary red ship crane silhouetted right up close and a train stepping past the glass dome of a biotech institute, several glowing greenhouses and housing terraces up the bank. Right hand canyon of invented corporate glass towers with curved silhouettes like cut gemstones and cramped low-rise tin homes below, one giant understated projected ghostly face on a tall tower, and a gold saucer-shaped corporate penthouse. No bridge. A single tiny water taxi toward the bottom makes an elegant brushstroke of white wake on the water. Strong, simple and bold composition that reads even when very small.

### Dawn light

Dawn. Massive luminous clouds with their undersides still green-gray. The first deep orange slice of the sun has just broken through the clouds, a near-horizontal stripe of gold slices across tall dark slabs of ocean blue; haze, verdigris shadows and the rusty vermilion of the freight workers' paint.

### Dusk light

The indigo hour, after heavy tropical rain. High contrast pools of vermilion light among ink and midnight blue, the light of a huge warm coral hologram against the faceted green-black glass of the towers. Iridescent reflected colors, distant towers reach into opalescent pale lilac clouds. Fewer lights, lots of shadow.

### Safehouse at dawn

She wears asymmetric knotted dark curls, a big split red windbreaker with a yellow patch. A commuter train is crossing far to the left. Huge chalice-shaped arcologies lift private gardens up to the sun. Green plantain leaves frame the rooftop.

### Safehouse at dusk

She has a short dark undercut with luminous implants behind her ear, loosely draped mustard rain cape. A low rust-red shelter overhead. Damp aluminum parapet. A huge crescent-shaped rooftop track for a train glides behind the towers to the left. An eerie corporate glass saucer in the clouds.

### River at dawn

Soaring vertical ribbons of hammered bronze and concrete at the corporate anchorage and along the right side. Skiffs working the river quays and long cool blue shadows across the river.

### River at dusk

A single vast thin glowing circular halo of corporate sky gardens around the space elevator, a fiery red slit extending down the front of its industrial facades. One gorgeous vertical carmine reflection on the dark river.

### River edit

Refine this original illustration for its final use behind a cyberpunk card-game route diagram. Preserve the exact centered Beanstalk, central open-water silhouette, viewing angle, light, palette, painterly finish, huge scale and 3:2 landscape. Make the following subtle design edits. The main change: REMOVE the projection of a face from its current position and REPOSITION it in a much larger, arresting corporate advertisement on a tower directly at the EXTREME RIGHT EDGE. The eye should be at x=94% and y=38% of the picture so that it can be seen beside a later interface overlay. The face looks inwards at the river. Crop the back of its head off the right edge: we should see the eye, nose, lips and jaw, rendered in elegant translucent planes of luminous colored light projected across the existing glass structure. No text. Likewise shift the red freight crane to the very LEFT EDGE, make its magnified worn steel spars frame the picture and the open port. Add a carefully designed oblong floating night-market pontoon, awnings, three warm lights and a few tiny human silhouettes at the far bottom right waterline, enough for human scale and specificity. Leave WATER in the central third, the tiny hydrofoil's wake, and the rest of the existing scene unaltered, especially the beautiful monumental technology and soft cloud layers. The center foreground must stay calm. Beautiful tactile painterly brushwork, strong graphic silhouette and controlled atmosphere. No UI or overlaid symbols. This is artwork only.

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
