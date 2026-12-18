import { design, frame, ink, line, out, pose } from './accentPaths.ts'
import type { Layer } from './playAccent.ts'

// The printed skimmer is coming toward us, nose to the left. Start on
// its silhouette and bank across the left edge as it gains on the camera.
function skimmer(hit: boolean): Layer {
  const bank = (x: number, y: number, angle: number, zoom: number) =>
    pose(x, y, angle) + ` scale(${zoom})`
  const parked = bank(-5, -20, 0, 1)
  return {
    art: [
      ink('M-21-1l5-3 5-2.8q5-1.8 14 1l8 2 9 1.7 2 1.4-1 2-5 2-12 2-15 .7-7-2.3-4-2.5Z', '#090919', '#211a30', .64),
      // Cockpit, canopy rails and orange reflections in the near window.
      ink('M-18-2l6-4q4-1.6 13 .2L9-3 5-2Z', '#7e4e52'),
      ink('M-15-2.4l4.2-3.3 4.4-.6-3 3.9Z M-7.3-2.5l2.4-3.6q6 .5 10.3 2.6L4-2Z', '#211d36'),
      ink('M-13-2.5l2.9-3.2 2.9-.5-4.2 3.6Z', '#66618b'),
      ink('M-6.4-2.4l1.9-3.2 2.9.3 5.4 2.2L3-2Z', '#ba5d35'),
      ink('M-2.3-5.1L1-4l1.3 1.6H-1Z', '#ffad54'),
      ink('M-5.3-1.5l.9-1.2q-1-1.7.3-2.1t1.7 1.6l2.6 1.8Z M1-5l5 1 1 2H4Z', '#141629'),
      line('M-16-3l4-2.8 4.7-.7M-9-2.1l2.8-4.2', '#b5c3db', .31),
      // Long body panel above a recessed black undercarriage.
      ink('M-21-.6Q-18-3.2-7-2.3L20 1 6 1.8-18 2.8Z', '#22263f'),
      ink('M-20.6-.8l4-1 11 .1-5 2-9 .9Z M-5-1.7L10 .2-8 .2Z', '#484664'),
      ink('M-21 .8L-12 .1-8 1.4 0 1l-3 1.5-15.4.6Z M12-2.9l7 1.4 2.4 1.3-10-1Z', '#171325'),
      ink('M-16 3.3l4 2 11 .1 14-2.1-13 1.1-9-.2Z', '#34304c'),
      ink('M10 2.3l9-1.4-3 1.7-9 1.8Z M4-1.6l12 1.8-7 .3Z', '#633043'),
      line('M-8.7-2.1l.6 2 1.8 2.2M4-1.4l1.5 1.7-1 1.6M7-3.9l1.5 1.5M9-3.5l1.5 1.5M11-3.1l1.5 1.5', '#0b0a16', .32),
      line('M-8.3-2.1l.7 2.2M2-.6l1.8.1M-16 3.7l6 .9M13.7 3.2l4-1.6', '#8e7487', .18),
      line('M-21-.3l2.7-1.6 11-.5 14 1.3M-18 3L1 2.2', '#828aba', .28),
      line('M-21 1.4l.7.5 6-.4', '#baf1ff', .51),
      line('M-6-7q4 0 10 1.7l16 3.4 1.7 1.4 M6-1.7L20 .3', '#ffb96d', .42),
      ink('M15-.5l14 1.8-9-.2-5-.9Z M7-2l6 .9-1.2.5-5-.8Z', '#ff5633'),
      line('M17 .2l4.2.5M7.6-1.6l2.6.4', '#fff8b8', .34),
    ],
    frames: [
      frame(0, 0, parked), frame(.12, .96, parked, 'ease-in'),
      frame(.37, 1, bank(-15, -19, hit ? -9 : -4, 1.6), out),
      frame(.65, 1, bank(-34, -17, -5, 2.27), 'ease-in'),
      frame(.85, .88, bank(-43, -18, 0, 2.3)), frame(1, 0, bank(-48, -19, 4, 2.15)),
    ],
  }
}

function slipstream(): Layer {
  const start = pose(-5, -20) + ' scaleX(.3)'
  return {
    background: 'radial-gradient(ellipse 49% 10% at center, #341d33c9, transparent)',
    art: [
      ink('M-86 1L4-3-58 2Z M-69 8L30 5-16 8Z M-81-7L-36-6-63-5Z', '#95bafe55'),
      ink('M2 4L82 0 38 4Z M7 8L72 5 39 8Z M-15 2L79-2 25 4Z', '#ec41278c'),
      ink('M-9 1L88-1 13 3Z M-8 6L84 3 12 7Z', '#ff7841'),
      ink('M-3 2L55 0 6 2.8Z M-4 6L63 4 18 6.5Z', '#fff0b1'),
      line('M-67-12l25 1M-53 15l39-1M-84 13l14-.7M53 15l21-1M69-8h14', '#e0deff8c', .46),
    ],
    frames: [
      frame(0, 0, start), frame(.13, 0, start, out), frame(.47, 1, pose(-4, -20)),
      frame(.72, .85, pose(1, -19)), frame(1, 0, pose(8, -18)),
    ],
  }
}

const flare = (size: number) => pose(24, -22) + ` scale(${size})`
function detonation(): Layer {
  const start = flare(.15)
  return {
    background: [
      'radial-gradient(ellipse 21% 10% at 48% 50%, #fffbe5, #fff8cccf 49%, #ff982274 77%, transparent)',
      'radial-gradient(ellipse 13% 9% at 59% 44%, #ffedaa, #ffa81ab3 52%, transparent)',
      'radial-gradient(ellipse 16% 7% at 68% 53%, #ffe9aa, #ff691b99 63%, transparent)',
      'radial-gradient(ellipse 49% 19% at center, #ffae1c, #ff661ab8 56%, #c83d214d 81%, transparent)',
    ].join(','),
    art: [
      ink('M-82 1Q-32-1-13-4L52-1 58 0 8 5Z', '#ff942070'),
      ink('M-75 2L-17-1 45-.6 60 .2 10 2Z', '#ffdd8f'),
      ink('M-60 1.6L-5-.6 53 .2Z', '#ffffed'),
    ],
    frames: [
      frame(0, 0, start), frame(.2, 0, start), frame(.26, 1, flare(.75), out),
      frame(.44, .95, flare(1.06)), frame(.64, .63, flare(1.12)), frame(1, 0, flare(1.2)),
    ],
  }
}

// Dust and falling sections of the facade. Put the hottest edge of the
// debris toward the fire, the dark undersides toward the street.
function debris(): Layer {
  const start = flare(.16)
  return {
    art: [
      ink('M9-8L35-23 28-15Z M18-5L55-17 45-10Z M11 8L47 21 39 15Z M18 7L56 11 41 6Z M-18-6L-50-19-39-17Z', '#7c2e2859'),
      ink('M35-21L44-24 40-17 34-15Z M46-12L54-15 51-12 56-11 50-8Z M35 8L46 6 51 11 43 13Z M27 14L36 17 34 22 32 17Z M16-19L22-20 20-15Z M55 3L58 6 53 6Z M-34-16L-44-19-37-12Z M-21 13l6 2-9 4Z', '#211928', '#6b3641', .5),
      ink('M35-21L40-17 34-15Z M35 8L46 6 43 10Z M46-12L49-11 50-8Z M-34-16L-38-17-37-12Z M16-19L20-15 19-19Z M27 14L36 17 32 17Z', '#a34532'),
      line('M35-21L34-15 40-17M46-12L50-8M46 6L35 8 43 13M27 14L32 17M16-19L20-15M-34-16L-37-12', '#ffd98d', .49),
      ink('M10-11L21-23 19-19Z M14-5L33-13 27-9Z M21-8L46-20 41-16Z M16-1L49-4 35-1Z M21 4L57 12 42 8Z M22 12L48 25 37 21Z M10 11L18 19 17 16Z M-12-9L-37-17-27-12Z M-23-5L-54-10-42-7Z M-18 12L-39 21-32 17Z', '#ffac3d'),
      line('M29-12l5-2M23-23l1-.7M49-4l4-.4M10 17l2 2M4-17l2-3M49 20l3 2M30 3l7 .7M46-21l2-1M23 11l2 1M36 21l3 2M-26 12l-4 3M-16-9l-9-4M-48-10l-3-.7', '#fff8c5', .6),
      line('M-13-13l.8 1M-24-17l.8.2M5 13v1M9-16l.4-.6M11-17l.2-.4M16 2h1M16 9l2 1M18 16l1 .5M20 10l.6 .3M18-10l2-1M23-13l.4-.2M32-14l.8-.6M31-8l1-.3M28 11l2 .5M32 13h.5M30 15l.9.6M37-6h2M47 3h.6M39 19l.3.2M41 23l1 .6M55-19l1-.4', '#ffe7a6', .45),
    ],
    frames: [
      frame(0, 0, start), frame(.23, 0, start),
      frame(.31, 1, flare(.43), out), frame(.64, 1, flare(1.08)),
      frame(.79, .85, pose(24, -21) + ' scale(1.14)'),
      frame(1, 0, pose(24, -17) + ' scale(1.23)'),
    ],
  }
}

export const flyby = design(1.94, () => [slipstream(), skimmer(false)], true)
export const blastRadius = design(1.94, () => [slipstream(), detonation(), debris(), skimmer(true)], true)
