# Table, controls and production polish

Use React for the lobby, deck editor, journal, replay scrubber and accessible command surfaces. Let PixiJS own the scene graph, layout, gestures and animation on the table. One immutable projected view feeds both. An incoming transition has a revision, a cause visible to this viewer and stable handles for objects the viewer may track. The renderer can skip any animation and reconstruct the current view from a snapshot.

## Make the next decision readable

- Reserve distinct regions for both seats, contested spaces, resources and the decision tray. Anchor the local hand near the input edge. Show the active player's goal and the resource or target constraint at the place where the choice happens.
- Select a card to lift it above its neighbors and inspect its full text. Selecting a legal action highlights eligible destinations, previews public costs, and offers a keyboard-accessible confirm. Clicking the background or pressing Escape backs out of an uncommitted selection. Tap-to-select, tap-to-place supports touch and precision input alongside drag.
- Give a committed play three perceptible beats: the origin moves, the effect resolves on its targets, and changed values settle. Animate a disclosed card turning only when its identity becomes visible to the viewer. Reserve longer sequences for consequential reveals or the finish. Allow input to skip flourishes and queue the next safe choice on the current revision.
- Put Undo and Hold next window near the decision tray. Show their current availability and accessible description. Use a short visible event log for costs, reveals and effects. Keep the board usable while the log or card inspector is open.
- Use a consistent type scale, color plus shape for state, distinct silhouettes for sides, original card backs and layered material or light to communicate depth. Sounds should distinguish selection, commitment, resolution and reveal. Offer separate music and effects volume, mute and reduced motion. Synthesize short original cues locally or use supplied audio.

## Screen and input checks

Use desktop at 1440×900 and mobile at 390×844 as check sizes. On a narrow screen, reflow the inspect panel and decision tray into sheets, keep playable locations reachable, and make a large hand navigable without shrinking its labels to illegibility. Provide DOM equivalents for canvas targets, keyboard focus order and a screen reader announcement for a new decision. Restore focus after a private prompt dismisses. Recheck controls at 200% text zoom and with reduced motion.

For performance, batch sprite updates, reuse textures, unload table-only resources on exit, and cap rendering resolution appropriately for device pixel ratio. Record a frame trace while inspecting a large hand, revealing multiple cards, and reconnecting mid-animation. Use a 60 fps target on the documented reference machine and report measured frame times and hardware. Keep loading and redraw metrics attributable to a specific transition. Test repeated lobby → match → replay cycles for duplicated listeners and growing texture counts.

## Visual acceptance pass

Capture the same match in a neutral opening, at a private decision, immediately after a public reveal and at the result screen. Capture the room lobby, deck edit and campaign choice on desktop and mobile. Verify text legibility, hit targets, layout, focus, input latency, sound controls and hidden information from both seats. Reconnect while a card is moving and check that its final location, face and counters follow the restored projection. A reduction in animation detail must leave the full rules interaction available.
