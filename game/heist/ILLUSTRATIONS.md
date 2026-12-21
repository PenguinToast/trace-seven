# Heist illustrations

The fourteen system paintings in [public/heist-art](../public/heist-art/) were generated with the built-in image generation tool. Each system uses one painting across its agenda, contract, upgrade and hardware forms. The SVG renderer reads titles, stats and rules from the [scenario printings](physical.ts). A raid contract and a finale upgrade have different rules, so each gets its own face and set number. No text or frame is baked into the paintings.

Keep the original [system IDs](systems.ts) in filenames and saved games. Ghost Probe uses `probe.webp`. Reserve Cell uses `capacitor.webp`, Echo Loop uses `afterimage.webp`, Tailwind uses `slipstream.webp` and Scrap Yard uses `salvage.webp`.

Original illustrations were encoded as 960-pixel-wide WebP at quality 86. After changing a painting, printed text or the renderer, run `node --experimental-strip-types data/authoring/heist-faces.mjs` from `game/`. Review `git diff -- public/heist-art` and commit the affected SVGs. The 56 faces each have Classic, still Overdrive and animated Overdrive versions. Builds read all 168 finished files. Rebuild with `npm run build` and verify that reduced motion selects the still art. Keep source PNGs and proofs out of Git.

## New Angeles

| Heist | [Safehouse](../ui/heistCity.tsx) | [River map](../ui/raidMap.tsx) |
| --- | --- | --- |
| Odd | [Dawn skyline](../public/heist-art/safehouse-dawn.webp) | [Dawn river](../public/heist-art/river-dawn.webp) |
| Even | [Dusk skyline](../public/heist-art/safehouse-dusk.webp) | [Dusk river](../public/heist-art/river-dusk.webp) |

The Safehouse keeps the station and lab above the wharf and market, with the radio dishes at the bottom. The river runs between three pairs of districts with Headquarters at the far end. The first heist has a single central entrance. Keep the center clear of competing detail so the crossing paths read against the water.

## Card frames

The [frame renderer](../server/systemArt.ts) lays out all 56 faces at 600 × 840. Preserve the full width of the original 3:2 paintings in the illustration window. Stat positions match the regular deck. Agendas use a pale upper-right advancement disc and a point badge on the left. Upgrades use an upper-left hexagon and a trash badge at lower right. Hardware uses a round upper-left socket. Contract upgrades share the upgrade frame and say **Contract** on the type line.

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

### haven.webp

HAVEN. In a hidden capsule apartment above the monsoon, a tired, curly-haired young Black woman netrunner in profile at center-left sits with her eyes gently closed. A small translucent jade holographic fish floats from a luminous protective projector in her fingertips at the center-right. The hard metal petals of the palm-sized projector catch warm highlights. Outside the broad rain-streaked window above her hand, quiet distant coral towers emerge through gray-blue mist. Calm sanctuary, quiet negative space, emerald and apricot. A single clearly silhouetted fish against the darker smoky background.

### capacitor.webp

CAPACITOR. Street-level close-up at night of a rough motorcycle courier's gloved hands on the left and right locking a glowing cylindrical battery cartridge into a scratched exposed brass socket. A little of their rain-slick glossy red crash helmet catches the edge on the right. We look straight at the round end of the cartridge like a shining coin, at center, with a bright cobalt core, a segmented yellow ring and a heavy metal outer rim. Heavy honest industrial mechanics. One clean forceful action, a few bright sparks spitting out of the seam, blue-white and cadmium yellow against rich midnight ink blues and vermilion.

### crosslink.webp

CROSSLINK. Against the smoggy lavender sky of the city at daybreak, a bright yellow maintenance drone floats between two office towers high above the streets. Compact origami-like twin rotor silhouette with a large mint-glowing camera eye in the center at image center, carefully straddling a pair of bowed taut black fiber optic lines that stretch diagonally from edge to edge. A technician with close-cropped hair wearing a plum windbreaker reaches out from the left foreground toward the drone. Rhythmic cables, distant tower and harbor silhouettes, mint, ochre and dusty mauve, precise and calm.

### afterimage.webp

AFTERIMAGE. A slender young Brazilian man in a high collar and dark mirrored wraparound glasses looks toward the right in sharp profile at center-left, his dark curls caught in a coppery backlight. A single horizontal bar of red laser light scans through his eye line, throwing an offset cyan translucent holographic duplicate of the profile forward by a head's width at center-right, fading into the air in horizontal bands. Close-up. Behind them a shadowy subway station blurs into midnight violet. Keep the negative space strong and the profile silhouettes beautifully precise. Ink-purple, ice turquoise and luminous scarlet.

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

## District art and landmark briefs

Each district has a full map and a separate job scene. Both passes used the built-in image generator. The second pass used the corresponding first painting as its only image input. WebP quality is 87. Maps retain their original 1536 × 1024 resolution and the job paintings scale to 960 × 640. The source PNGs and layout proofs stay outside Git.

| Map | Landmark | Selection after layout review |
| --- | --- | --- |
| [Underway](../public/heist-art/underway.webp) | [Switchyard](../public/heist-art/site-switchyard.webp) | The second train painting puts commuters, the ad and a market at the margins. The second portrait keeps the operator’s eye in the shallow banner. |
| [Beanstalk](../public/heist-art/beanstalk.webp) | [Skyhook](../public/heist-art/site-skyhook.webp) | The second map separates the climber from the passengers in the corporate lift. The first portrait better conveys the drop below the carabiner. The second puts a second horizon beside the climber. |
| [Floodplain](../public/heist-art/floodplain.webp) | [Sluice](../public/heist-art/site-sluice.webp) | The second map adds a commercial hydrofoil and a skyline projection to the stilt houses. The second banner frames the worker and the wheel together. |

<details>

<summary>Generation prompts for both passes</summary>

### Shared direction

Original, finished, full bleed 3:2 landscape artwork from the world of Android: Netrunner, New Angeles on the coast of Ecuador. A sophisticated editorial cyberpunk illustration for a strategy card game. Bold cinematic perspective; tactile digital gouache and expressive hard edged planes, atmospheric depth. A believable South American place with an economy of designed forms: social strata, manufactured citizens, a few tiny people for scale, lush tropical light, a corporation with inhuman resources, monumental engineering and weathered workers' quarters. Group large darks into coherent, quiet planes and light only a few focal silhouettes. Striking at thumbnail size. Absolutely no UI, words, lettering, borders, graphic overlays, logo, digits, diagrams or map symbols. No visual noise, random greebles, stars, repetitive tiny bright windows or excessive wires.

### District paintings

An immersive environment painting for a game board. A distant destination sits EXACTLY top center, a corporate control room whose beacon glows in deep haze. A legible visual journey from the foreground at bottom up towards it. The center of the painting needs big quiet planes and the main landmarks sit on the extreme left and right margins, as if framing a theatre stage. The layout should still read beautifully if most of the picture were obscured by gameplay markers. An illustration only, no game elements, keep it organic.

THE UNDERWAY. A colossal subterranean rapid-transit interchange under the slums of New Angeles. In a dizzyingly tall brutalist cutaway railway canyon, a sweeping wide-angle view from a station balcony across several tiers. A long copper-red metro train curves INTO frame from the bottom LEFT EDGE. One large lemon-yellow passenger train with warm, long lit windows glides along a single elevated curving viaduct across the top third, overhead shafts of pale mint daylight striking its worn carriages. A glass round station control booth at top center. A giant luminous lime holographic KOI advertisement swims in the shadows beside the FAR RIGHT EDGE above food kiosks where a couple of commuters stand in silhouette. Tropical vines hanging from the huge ceiling vents. Broad areas of shadowed, oil-stained green concrete, immense jade and emerald atmosphere, bright cinnabar leading edge and cozy warm fluorescent light. One majestic complex, inky lower half. No sky, no water. On the move.

THE BEANSTALK. A breathtaking city IN THE AIR. At the stratospheric station of Earth's only space elevator, high over Ecuador, suspended corporate arcologies and colossal brass docking clamps flank the outer margins, above a rolling sea of warm peach storm clouds and distant blue layers of land. Rich ivory and deep lapis sky and a blinding sunlit orange horizon. A single smooth ultramarine-black vertical space tether rising STRAIGHT out of the top center of the painting from a majestic dark elevator station at the very top, its elegant mechanical crown of concentric golden rings shines with sunlight. An extravagant close-up of one white and cobalt elevated passenger gondola with a few human silhouettes inside its panoramic glass on the extreme RIGHT MARGIN. Left margin giant, foreshortened orange maintenance struts, one tiny high-altitude worker in silhouette suspended on a tether. Silence, the feeling of crossing borders, miraculous heights. The broad central third of the frame is calm, mostly unbroken cloud, no land at the bottom.

THE FLOODPLAIN. High oblique aerial perspective across the tidal mangrove delta south of New Angeles, Ecuador. An enormous curved turquoise concrete seawall with THREE HUGE RECTANGULAR INDUSTRIAL FLOODGATES in the upper third, a single angular hydraulic control tower at the top center catching the light. Water is spilling out in sheets, disappearing into spray. Looming luxury conical arcologies barely visible in amber tropical mist beyond. In the foreground dark jade brackish tidal channels among swamped barrios and mangroves. A small bright saffron ferry carving a single white wake. Bold, weathered coral stilt houses, one solar panel and tropical canopy frame the extreme RIGHT EDGE; the sculptural rusty profile of a giant sluice wheel on the far LEFT EDGE and one heron in silhouette. Tropical storm clearing in golden late afternoon with extreme side-light, rust-red edges, petrol green shadows, one searing shaft of luminous yellow sunlight. A credible drowned city with signs of human life. A heroic and deliberately quiet expanse of dark green water in the lower middle.

### Landmark paintings

This is a close cinematic environment vignette for a mission header. All important detail — the single focal FIGURE and a distinctive physical mechanism — must be in the UPPER RIGHT half, around 73% across and 35% down, close to camera. Left third and bottom of the frame nearly empty in deep shadow for later interface use. Extreme, dramatic perspective with a few broad backlit details that stand out even when cropped to a wide shallow banner, a single iconic gesture. Premium painted game-card art, no text.

SWITCHYARD. Inside a gigantic underground railway junction a streetwise Ecuadorian subway signalwoman with a glowing teal augmented eye, red work vest over black uniform and a shaved undercut turns a broad, brass three-position railway track selector. The titanium head of a luminous green and yellow metro train sweeps around the curve behind her, light steaming through damp, cavernous emerald-black fog. Closeup of her expressive wary face lit from below, looking off-frame towards the oncoming train. An image of making an irreversible split-second choice. Emphasize the analog lever in silhouette.

SKYHOOK. An orange suited Latina climber hangs in the stratosphere outside a glass-walled space elevator. A single bright, scuffed industrial grappling hook locks onto the massive metal tether clamp of a cobalt passenger car. Show her orange sleeve, work glove and reflective pressure helmet CLOSE UP beside the hook on the RIGHT. Behind the visor we can just see her concentrated wide brown eyes. Far below, the curve of Earth's turquoise atmosphere, tropical coastline through peach and ivory thunderheads. Bright morning light searing along her sleeve against ultramarine shadow, a sense of vertigo and the price of freedom.

SLUICE. A stocky dockworker with a powerful scratched industrial bionic arm, short dark hair and a yellow hooded slicker braces against the rim of a car-sized rusty red metal floodgate handwheel, in rushing waist-deep teal water. Their determined face and expressive prosthetic hand in profile in the UPPER RIGHT, torque and urgency. Through the opening behind the wheel we can see an immense stepped tropical tidal dam and white cascade in golden amber stormlight and the silhouette of a single mangrove. Broad dark petroleum-green planes with vivid warm edges, the spray on metal catches the sun.

### District edits

Paint a second, more art-directed pass on the attached original landscape. Retain the successful visual design, landmarks and composition, loosen brushwork a little, richer silhouettes with more designed angular shapes and a stronger human narrative. Seen through a translucent mission overlay later, so center of frame must stay calm. Confine new storytelling details toward extreme edges, x<12% or x>88%, and the band at 54-64% frame height. No graphics or text.

**underway**

Keep that gorgeous luminous lime koi hanging over the workers' food stalls in the tropical cavern. Increase the size and definition of the glowing advertising fish slightly, its hologram a little translucent. Make the old red left foreground metro an extremely distinctive futuristic New Angeles train with clean aerodynamic angles and one luminous horizontal warm stripe. Through its nearest big lit window show a single passenger in profile with a prosthetic jaw and the vaguest silhouettes of other commuters. Avoid busy detail in the center. Preserve shadow, warm/cool lighting, sunlight shafts, distant overhead commuter line, tropical vegetation and calmness.

**beanstalk**

Maintain the magnificent spire, central cable, orbital ring, peach clouds, orange support and elegant corporate elevator. Raise the suspended maintenance climber to 45 percent down the height and move to the extreme LEFT, 7 percent from left, make this tiny figure twice the size so it reads in silhouette against light. Give them a saffron space tether and angular helmet, working at height. Near far right, through curved glass of cabin let a single distinct white porcelain bioroid with an elegant dark patterned neck look downward, one human in business wear beside him, rimlit in gold. Improve definition through clear changes in value. Keep shapes at enormous scale and preserve lots of empty sky and central stillness.

**floodplain**

Keep the three enormous spillways, the stilt house and the antique waterwheel, but the future is missing. Transform this place into a clearly futuristic, lived-in Android world of competing interests. A great luminous translucent cyan holographic ad of an ideal, serene female android's upturned profile projected from the dam at top RIGHT, over the skyline, no text. Behind it an improbable cluster of two giant sculptural corporate arcology towers. Lower and center on the lagoon replace tiny power boat with a VERY distinctive sleek, low red and white New Angeles hydrofoil passenger launch speeding across the water with a curling wake, dark window, narrow electric cyan running lights and a small white android pilot. Hull at 51% across, 57% down, silhouette filling 21% width. Cold petrol teal water and mist, low copper sun glancing off wet materials. Keep the rest as it is, quiet, three strong shapes, no extra detail or other ads. No letters, symbols, numbers or text.

### Landmark edits

Refine this painting, closely preserving its theme and rendering. It will be seen in an extremely wide crop of just the middle third of the artwork. Recompose so we can see the entire eyes and expression of the main character at 82% horizontal, EXACTLY 44 percent down the image and the central action around 67% across, 49% down. Crucial framing requirement: head FULLY within y=27–57%, more room above the head. Zoom OUT on the action. Top quarter just environment, NO heads in top quarter. Beautifully articulated facial features, rugged local people, the tactile nature of imperfect machines in a very advanced future, rich gouache-like painterly brush work. Omit all text or logos.

**switchyard**

Keep the glowing commuter train coming up behind the New Angeles railway operator pulling the brass switch. Her face with a gently illuminated cyan cyberoptic aimed toward the train is the focus, framed by dark windblown hair and a working scarlet transit vest. Small gold earring. Lower the head and make the lever shorter. Keep left in tunnel shadow.

**skyhook**

Show the wonderfully vertiginous Ecuadorian coast of Earth reflected in the curved shell of the space helmet, retaining a clear view of her face, gloved hand securing a huge gold spring carabiner on a steel tether. Give her a determined expression, eyes looking at clasp. Clean up the catch into plausible mechanical design. Preserve orange-and-white jumpsuit in sharp warm reflected light.

**sluice**

The sturdy worker in the yellow raincoat strains to crank the red floodwheel in a rush of water. Keep the big red wheel, have the distant dam visible beyond, focus on the face grimacing in profile. Show the physical load on the hydraulic steel prosthesis extending out of the yellow sleeve. A chilling cyan reflected light from a corporate hologram in the sky on the edges of his features and a few reflections on the water. A strong single splash shape.

</details>
