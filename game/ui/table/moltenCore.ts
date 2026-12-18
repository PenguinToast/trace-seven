import { design, frame, ink, line, out, pose } from './accentPaths.ts'
import type { Layer } from './playAccent.ts'

// Light the printed machinery. The mouth of the shaft lies just right
// of centre, on the shelf above the rules. No moving replica of the rig.
const still = 'none'
function pressure(): Layer {
  return {
    background: [
      'radial-gradient(ellipse 11% 6% at 55% 42%, #ff7013bc, #ea24027d 63%, transparent)',
      'radial-gradient(ellipse 42% 8% at 58% 44%, #cc0a02, #ba1b0880 65%, transparent)',
      'radial-gradient(ellipse 33% 18% at 57% 33%, #20040a55, #6e100c92 44%, transparent)',
      'radial-gradient(ellipse 50% 18% at 50% 32%, #0b020577, #060412db 67%, transparent)',
    ].join(','),
    art: [
      // Lit service platforms and the reflected light on the lower casing.
      line('M.4 -41V-27M12 -43L13 -24M-13 -23V-14M-10 -21H1M16 -33V-22', '#d75830', .6),
      line('M1 -27H4M6 -27H9M11 -27H13M2 -36H6M8 -36H11M-9 -19H-6M-3 -19H-1', '#f58e57', .55),
      ink('M4 -52h2v1H4z M.4 -27h1v1h-1z M16 -34h1v1h-1z', '#ff3427'),
    ],
    frames: [frame(0, 0, still), frame(.24, 1, still), frame(.74, 1, still), frame(1, 0, still)],
  }
}

function piston(): Layer {
  const up = pose(0, -7), down = pose(0, 0)
  return {
    art: [
      ink('M2 -30H10V-16L9 -15V-12L7 -10H5L3 -12V-15L2 -16Z', '#120c13'),
      ink('M3 -29H4V-16H3Z M5 -30H7V-18H5Z M9 -27H10V-16H9Z', '#583238'),
      line('M3 -29V-20M8 -30V-19M2 -16H10M3 -14H9M3.5 -12H8.5', '#cf4d29', .7),
      line('M4 -16H6M4 -14H8M4 -12H7M5 -10H7', '#ffbd6b', .65),
    ],
    frames: [
      frame(0, 0, up), frame(.18, 1, up, 'cubic-bezier(.75,0,.96,.42)'),
      frame(.34, 1, down), frame(.38, 1, pose(0, -.65)),
      frame(.46, 1, down), frame(.72, 1, down), frame(1, 0, down),
    ],
  }
}

function fracture(): Layer {
  const slit = 'translate(6%,-7%) scale(.04)'
  const fault = 'M-21-7l5 1 8-6 4 2 10-1 7 4 4-2 5 3 13-1'
  // Basalt shelves shear along the fault. Carry the orange seam out
  // past the print, with cold, broken faces above and reflected heat below.
  const seam = 'M-75-12L-66-14-58-6-49-8-36 0-29-3 M41-5L49-2 59-16 63-15 62-21 78-23'
  return {
    background: 'radial-gradient(ellipse 39% 8% at 56% 44%, #ff992a, #fc3006b0 48%, transparent)',
    art: [
      ink('M-94-9L-80-19-64-24-52-13-36-2-26-3-36 4-51-2-60 3-68-8-77-7-80-11Z M39-6L47-8 54-29 72-30 94-44 80-18 68-15 68-11 62-10 50 3Z', '#130b13'),
      ink('M-94-13L-76-24-70-20-74-16-80-19Z M-73-29L-61-33-50-16-57-11-65-20Z M51-15L54-30 66-38 61-25Z M65-27L76-42 92-46 76-26Z', '#222330'),
      ink('M-94-13L-76-24-72-21-78-22Z M-73-29L-61-33-54-22-62-30Z M53-24L54-30 66-38 59-31Z M65-27L76-42 92-46 77-39Z', '#505061'),
      ink('M-66-23L-63-29-55-19-62-24Z M74-27L87-42 78-36Z M54-20L60-28 55-26Z', '#533638'),
      line(seam, '#c3231270', 5),
      ink('M-80-16L-75-10-66-13-59-3-50-6-36 1-51-3-60 1-67-11-75-9Z M51-2L58-14 64-14 63-19 79-23 76-20 65-17 67-12 60-11Z', '#971f12'),
      line(seam, '#ff5319', 1.9),
      ink('M-94-9L-79-17-73-11-76-11-80-15Z M76-23L83-31 82-32 93-43 84-32 85-30 78-22Z', '#ff4914'),
      ink('M-76-12L-66-16-58-8-49-9-36 0-49-6-59-5-67-13Z M42-5L49-3 59-18 62-16 61-22 77-23 64-20 65-13 60-14 50 0Z', '#ff9a31'),
      ink('M-67-14L-58-7-48-8-58-5Z M49-2L59-16 63-15 62-21 72-22 63-20 64-14 60-15Z', '#ffe586'),
      ink('M-68-14L-71-24-69-30-75-43-67-29-70-23-65-14Z M62-14L73-5 81-7 88 3 80-5 72-3Z', '#ff4316'),
      ink('M-33 1L-20-9-17-7-9-15-2-11 6-11 18-10 24-7 34-9 42-4 30-6 24-4 15-5 11-6 8-4 6-7-4-8-9-10-12-6-19-5Z', '#220e14'),
      line(fault, '#ff3706', 1.65),
      ink('M-20-8L-28-3-30-3-37 2-29-2-27-2-20-6Z M34-8L39-5 42-5 45-2 41-4 38-4 34-6Z', '#fe3c0e'),
      ink('M-8-12L-9-6-13-5-16 2-14-6-10-7Z M-16-7L-18 1-14-7Z M11-7L15-2 20-2 24 2 21-3 16-3Z M20-6L25-11 30-12 33-18 31-11 25-10 23-6Z M32-7L35-1 33-7Z', '#ff5919'),
      ink('M-17-6L-8-13-4-10 5-13 10-9 13-7 17-10 22-6 36-7 22-5 17-8 13-6 9-8 5-9-3-9-8-11Z', '#ffab49'),
      ink('M-6-10L3-11 6-13 10-8 7-10 5-8 3-10Z', '#fff3c4'),
    ],
    frames: [
      frame(0, 0, slit), frame(.31, 0, slit, out), frame(.48, 1, still),
      frame(.57, .8, still), frame(.65, .94, still), frame(1, 0, still),
    ],
  }
}

function cinders(): Layer {
  const source = 'translate(5%,-7%) scale(.16)'
  return {
    art: [
      ink('M15-20l2-4 1 3-2 3z M19-14l2-2 1 2-3 2z M-8-18l2-1 1 3z M-15-14l-2-2-1 3z M27-17l1-3 3 1z', '#130e18', '#ae3924', .45),
      ink('M15-20l2 1-4 4z M26-17l4-2-8 5z M-8-19l4 6-4-4z M-18-13l2-1 3 2z M23-25l-5 6 4-7z M33-24l3-1-5 3z', '#e14518'),
      ink('M17-30l2-3-2 5z M25-33l1-1v2z M-6-21l-1-4 2 3z M36-15l2-2 1 1z M-26-16l2 1-2 .5z M22-24l2-3v2z M12-22l1-4 .6 2z', '#ffac5e'),
    ],
    frames: [
      frame(0, 0, source), frame(.33, 0, source, out),
      frame(.53, 1, still), frame(.78, .72, pose(5, -5)),
      frame(1, 0, pose(9, -7)),
    ],
  }
}

export const moltenCore = design(1.88, () => [pressure(), piston(), fracture(), cinders()], true)
