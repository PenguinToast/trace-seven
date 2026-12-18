// Each change lasts two bars. Chords list the bass and three upper
// voices in MIDI pitches. Melodies enter on numbered eighths (0–15).
const amAdd9 = [33, 48, 52, 59], dAdd9 = [38, 54, 57, 64], cMaj7 = [36, 52, 55, 59]
const gAdd9 = [31, 50, 57, 59], em7 = [40, 50, 55, 59], bm7 = [35, 50, 54, 57]
const dSus2 = [38, 50, 57, 64], aSus2 = [33, 52, 57, 59]

type Line = Partial<Record<number, number>>
type Change = [chord: number[], keys: Line, inner?: Line]
const theme: Change[] = [
  [amAdd9, { 1: 64, 4: 71, 6: 69, 13: 64 }],
  [dAdd9,  { 1: 66, 7: 62 }],
  [cMaj7,  { 1: 64, 4: 71, 6: 72, 13: 74 }],
  [em7,    { 0: 71, 7: 67, 10: 62 }],
]
const answer: Change[] = [
  [amAdd9, { 1: 64, 4: 71, 6: 69, 11: 76, 14: 74 }],
  [gAdd9,  { 1: 71, 7: 69, 10: 67 }],
  [bm7,    { 3: 62, 5: 66, 7: 69, 13: 66 }],
  [dSus2,  { 0: 64 }],
]
const bridge: Change[] = [
  [cMaj7,  { 0: 67, 7: 64, 9: 59, 14: 62 }],
  [gAdd9,  { 4: 69, 7: 67, 10: 59 }],
  [dAdd9,  { 0: 66, 6: 64, 11: 57 }],
  [em7,    { 3: 62, 6: 64, 12: 67 }],
]
const rise: Change[] = [
  [dAdd9,  { 0: 69, 5: 76, 9: 74, 13: 69 }],
  [em7,    { 1: 71, 10: 67, 13: 74 }],
  [cMaj7,  { 1: 79, 7: 76, 11: 71, 14: 67 }],
  [amAdd9, { 0: 69, 10: 64 }],
]
export const coda: Change[] = [
  [aSus2,  { 4: 64, 9: 71 }],
  [amAdd9, { 0: 69 }],
  [dSus2,  { 4: 57, 9: 64 }],
  [aSus2,  {}],
]
// Night Transit. The A–E–D figure crosses the swung bass accents.
// The last statement answers it in reverse and settles back onto D.
const dm9 = [38, 53, 57, 64], bbOverD = [38, 53, 58, 62]
const gm7 = [31, 50, 58, 65], aSus4 = [33, 50, 57, 64]
const bbMaj7 = [34, 53, 57, 62], fMaj7 = [29, 52, 57, 60]
const am7 = [33, 52, 55, 60]
const tunnel: Change[] = [
  [dm9,     { 0: 69, 3: 64, 7: 62 },                 { 11: 53, 14: 57 }],
  [bbOverD, { 3: 62, 8: 65, 11: 64 },                { 0: 58 }],
  [gm7,     { 0: 69, 3: 67, 7: 62 },                 { 11: 50, 14: 58 }],
  [aSus4,   { 3: 62, 6: 64 },                        { 0: 57, 13: 52 }],
]
const signal: Change[] = [
  [dm9,     { 0: 69, 3: 64, 7: 62, 11: 60, 14: 62 }],
  [bbMaj7,  { 3: 65, 6: 64, 8: 62 },                 { 12: 57, 14: 53 }],
  [fMaj7,   { 0: 67, 3: 64, 7: 60 },                 { 11: 52, 14: 57 }],
  [am7,     { 1: 60, 3: 64, 7: 69 }],
]
const express: Change[] = [
  [amAdd9,  { 0: 76, 3: 71, 7: 69, 11: 67, 14: 64 }],
  [em7,     { 1: 67, 6: 64, 11: 62 },                { 14: 59 }],
  [fMaj7,   { 0: 72, 3: 69, 7: 64, 11: 62 }],
  [gAdd9,   { 1: 62, 5: 64, 8: 67 },                 { 11: 59, 14: 57 }],
]
const platform: Change[] = [
  [bbMaj7,  { 3: 62, 10: 69 }],
  [gm7,     { 6: 67, 9: 65, 11: 62 }],
  [dSus2,   { 3: 57, 10: 64 }],
  [aSus2,   {}],
]
const inbound: Change[] = [
  [dm9,     { 1: 62, 3: 64, 7: 69 },                 { 11: 57, 14: 62 }],
  [bbMaj7,  { 3: 69, 6: 72, 10: 74 },                { 0: 65 }],
  [gm7,     { 3: 72, 7: 70, 11: 67, 14: 62 }],
  [aSus4,   { 0: 69, 3: 64, 7: 62 },                 { 11: 57, 14: 52 }],
]
const terminus: Change[] = [
  [dm9,     { 0: 65, 3: 64, 7: 62 }],
  [bbOverD, { 3: 57, 7: 53 }],
  [aSus4,   { 3: 64, 7: 57 }],
  [dSus2,   { 0: 62 }],
]

// Daybreak. The inner line picks up into the melody or answers in
// its rests. The second ascent takes the opening contour up a fifth.
const cAdd9 = [36, 52, 55, 62], gOverB = [35, 50, 55, 62]
const f6 = [29, 48, 57, 62], cOverE = [40, 48, 55, 62], gSus4 = [31, 50, 55, 60]
const morning: Change[] = [
  [cAdd9,  { 3: 67, 5: 69, 8: 74, 13: 76 },  { 0: 55, 1: 60, 2: 64, 10: 57 }],
  [gOverB, { 0: 74, 7: 67 },                   { 4: 55, 10: 62, 12: 59, 14: 55 }],
  [am7,    { 3: 64, 5: 67, 8: 72, 13: 74 },  { 0: 52, 1: 57, 2: 60, 10: 55 }],
  [f6,     { 0: 72 },                          { 4: 57, 7: 62, 9: 64, 12: 60 }],
]
const window: Change[] = [
  [cOverE, { 3: 67, 5: 69, 8: 74, 13: 76 },  { 0: 55, 1: 60, 2: 64 }],
  [dm9,    { 0: 77, 5: 76, 8: 74 },           { 3: 57, 11: 64, 14: 62 }],
  [gSus4,  { 2: 72, 8: 67, 11: 69 },          { 0: 50, 5: 60, 6: 62 }],
  [gAdd9,  { 0: 71, 8: 62 },                   { 5: 55, 12: 57, 14: 59 }],
]
const skyline: Change[] = [
  [gAdd9,  { 0: 71, 5: 74, 8: 79 },           { 3: 59, 10: 57, 13: 62 }],
  [dAdd9,  { 0: 78, 6: 76, 11: 74 },          { 3: 57, 8: 54, 9: 57 }],
  [em7,    { 3: 67, 5: 71, 8: 76 },           { 0: 55, 1: 59, 2: 62, 12: 59 }],
  [cMaj7,  { 0: 74, 5: 71, 9: 67 },           { 3: 55, 12: 52, 14: 55 }],
]
const haze: Change[] = [
  [am7,    { 6: 64, 9: 67 }],
  [fMaj7,  { 2: 69 }],
  [cAdd9,  { 6: 67, 9: 62 }],
  [dSus2,  { 11: 67, 14: 69 }],
]
const returnToG: Change[] = [...window.slice(0, 3), [dSus2, { 0: 74, 7: 69 }, { 10: 64, 12: 62, 14: 57 }]]
const highLine: Change[] = [
  [gAdd9,  { 3: 74, 5: 76, 8: 81, 13: 83 },  { 0: 59, 1: 62, 2: 67, 10: 62 }],
  [dAdd9,  { 0: 81, 5: 78, 8: 74 },           { 3: 62, 11: 64, 14: 62 }],
  [em7,    { 3: 74, 5: 76, 8: 79, 13: 76 },  { 0: 59, 1: 62, 2: 67 }],
  [gOverB, { 0: 74, 7: 71, 11: 67 },          { 4: 62, 13: 59 }],
]
const still: Change[] = [...haze.slice(0, 2), [gSus4, { 6: 67, 9: 62 }], [cAdd9, { 0: 64 }]]

export const tracks = {
  theme:    { bpm: 94, phrases: [theme, answer, bridge, rise, coda, theme, rise, answer], rests: [coda] },
  transit:  { bpm: 104, phrases: [tunnel, signal, express, platform, tunnel, express, inbound, terminus], rests: [platform, terminus] },
  daybreak: { bpm: 82, phrases: [morning, window, haze, skyline, returnToG, highLine, morning, still], rests: [haze, still] },
}
export type Track = keyof typeof tracks
