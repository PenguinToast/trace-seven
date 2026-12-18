import { design, frame, ink, line, out, pose } from './accentPaths.ts'
import type { Layer } from './playAccent.ts'

const bank = (x: number, y: number, angle: number, zoom: number) =>
  pose(x, y, angle) + ` scale(${zoom})`

// The printed skimmer is coming toward us, nose to the left. Start on
// its silhouette and bank across the left edge as it gains on the camera.
function skimmer(hit: boolean): Layer {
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

// A flatline catches the skimmer in the blast. Exchange the intact hull
// for two torn sections inside the flash, just as the heartbeat collapses.
function approach(): Layer {
  const start = bank(-5, -20, 0, 1)
  const impact = bank(-13, -20, -7, 2)
  return {
    art: skimmer(true).art,
    frames: [
      frame(0, 0, start), frame(.06, 1, start, 'ease-in'),
      frame(.29, 1, impact), frame(.325, 0, impact), frame(1, 0, impact),
    ],
  }
}

function fireball(): Layer {
  const burst = (s: number) => pose(-9, -20) + ` scale(${s})`
  return {
    background: [
      'radial-gradient(ellipse 19% 8% at center, #fff, #fff3c2 53%, transparent)',
      'radial-gradient(ellipse 19% 9% at 59% 44%, #fffbd6, #ffa334 52%, transparent)',
      'radial-gradient(ellipse 17% 10% at 37% 53%, #ffefa7, #ff8019bb 65%, transparent)',
      'radial-gradient(ellipse 15% 8% at 63% 57%, #ffdc66, #f7411acc 68%, transparent)',
      'radial-gradient(ellipse 49% 16% at center, #ffc128, #f65408 51%, #b92319bf 79%, transparent)',
    ].join(','),
    art: [
      ink('M-64 2L2-2 61-1 3 2Z M-22-18L-2-1-13-7Z M33 14L6 1 19 6Z M-14 16L-4 2-7 10Z', '#ffdb7b'),
      ink('M-50 1L-2-1 44 0 4 1Z M-6 0L-13-8-2-4 11-12 5-3 20 4 4 3-4 8-2 4-15 7Z', '#fffadd'),
      ink('M-15-4L-43-16-32-13Z M29-9L52-17 41-11Z M41 7L61 11 49 7Z M19 8L37 20 29 13Z M-20 9L-51 20-44 16Z', '#ff8429'),
      ink('M-26-10l-7-4 1 4Z M34-16l4-2-1 5Z M-32 12l-7 5h5Z M28 10l11 6-5 2Z M15 15l4 2-1 4Z M-9-15l-5-4 6 1Z', '#211320', '#de542a', .63),
      line('M-31-10l4 .3M37-16v3M-32 13l-3 3M29 11l4 4M-9-17v1.8 M27-19l-9 7M60-15l-6 1 M47 12l5 1M41 19l-4-2M8 17l-1-3M-14 15l1-2M-43 9l-9 3M-20-11l2 .9M-41-14l7 2', '#fff2a0', .62),
    ],
    frames: [
      frame(0, 0, burst(.06)), frame(.24, 0, burst(.06)), frame(.29, 1, burst(.78), out),
      frame(.47, 1, burst(1.12)), frame(.68, .48, burst(1.21)), frame(1, 0, burst(1.27)),
    ],
  }
}

function prow(): Layer {
  // The cockpit keeps its momentum and rolls nose-down. The glass,
  // headlamp and body seams follow the intact car up to the fracture.
  const start = bank(-32, -18, -7, 2)
  return {
    art: [
      ink('M-11-1l10-6 5-.3 7 1 1 1.5-4 .1 2 2 3 1-4 2 2 1-3 1 2 2-11 1-8-2.3-3-2.5Z', '#161625', '#693541', .54),
      ink('M-6-2.5l5-3.5 4-.4-3 4Z M2-2.5l3-4 6 1-3 .4 1 2Z', '#5f5275'),
      ink('M-11-.7l5-1.5H4L0 .2-9 1Z M7-2l3 .6-5 1.8-3-.3Z M-5 3L6 4l-6 1Z', '#38374e'),
      line('M-10-1l9-5 5-.5M2-2l3-4M-6-2h9M-8 3l11-.6M4-2l1 1.8', '#9795b0', .32),
      line('M-11 1l1 .8 5-.3M1-5l-1.8.8.8 1-1.6.4', '#c3f6ff', .42),
      ink('M7-6L12-5H8l3 3 7-2-4 4 2 .6-5 2 2 3-5-1-3-3 4-1-4-3Z', '#ed461d'),
      ink('M11-1L18-2 15-.4 18 1 8 3 12 1 9 .4Z M9-3L6-5l1 3Z', '#ffae28'),
      ink('M8-5l4 .7-2 1 2 1-4-.4Z M8 .8l4 .4-3 .6 2 2-4-2Z M15-3l2-.5-.6 1Z', '#65242a'),
      line('M11-5H8l2 2.7M14-1L8 1l3 1M8 3l2 2M15 6l2 .8M17 3h2M12 2h.5M14-5h1', '#fff5ae', .43),
    ],
    frames: [
      frame(0, 0, start), frame(.28, 0, start), frame(.32, 1, bank(-37, -18, -11, 2.06)),
      frame(.43, 1, bank(-54, -18, -28, 2.14)), frame(.59, 1, bank(-68, -13, -51, 2.1)),
      frame(.78, .82, bank(-79, 0, -78, 1.93)), frame(1, 0, bank(-81, 23, -91, 1.61)),
    ],
  }
}

function engine(): Layer {
  const start = bank(10, -22, -7, 2)
  return {
    art: [
      ink('M-10-6L9-2l2 2-1 2-5 2-13 2-2-1 3-2-5-2 4-2Z', '#121220', '#613035', .51),
      ink('M-8-6L9-2l2 2-15-2Z M-8-1L6 1-5 2Z M-7 4l12-1-10 2Z', '#4b3948'),
      line('M-7-6L9-2l2 2M-8-2l12 2M8 2L0 4', '#b97053', .34),
      line('M-4-4l2 2M-1-3.6l2 2M2-3l2 2', '#131123', .42),
      line('M4-.2L10 .6', '#ff4723', 1.07),
      ink('M-8-5l-8-3 5 5-7-.8 5 3-7 4 9-.5-1 4 8-2-2-3 4-1Z', '#cb301a'),
      ink('M-7-3l-8-2 5 4-8 4 13-4Z M-8 2l-4 3 6-1Z', '#ff961d'),
      ink('M-9-5l-3-1 4 4Z M-4 0l-4-.4-4 1 5 1.5Z M-13 1l-3 .3 1 1Z', '#68232b'),
      line('M-9-6l2 4-2 1M-11 0l4 2M-10 3l3 2M-14 4l-3 1M-17-5l-1-.5M-12-7h1M-16 0h.5M5 0l4 .5', '#fff2a6', .46),
    ],
    frames: [
      frame(0, 0, start), frame(.28, 0, start), frame(.32, 1, bank(16, -22, 0, 2)),
      frame(.44, 1, bank(43, -23, 22, 1.84)), frame(.61, 1, bank(65, -20, 57, 1.68)),
      frame(.81, .8, bank(76, -9, 93, 1.51)), frame(1, 0, bank(74, 9, 118, 1.24)),
    ],
  }
}

export const wreck = design(1.96, () => [approach(), fireball(), prow(), engine()], true)
