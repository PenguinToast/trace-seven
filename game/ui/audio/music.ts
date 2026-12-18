// Each change lasts two bars. Chords list the bass and three upper
// voices in MIDI pitches. Melodies enter on numbered eighths (0–15).
const amAdd9 = [33, 48, 52, 59], dAdd9 = [38, 54, 57, 64], cMaj7 = [36, 52, 55, 59]
const gAdd9 = [31, 50, 57, 59], em7 = [40, 50, 55, 59], bm7 = [35, 50, 54, 57]
const dSus2 = [38, 50, 57, 64], aSus2 = [33, 52, 57, 59]

type Change = [chord: number[], keys: Partial<Record<number, number>>]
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
// Night Transit. A descending line, picked up off the beat, above
// a D pedal. The middle passage shifts the same figure up a fifth.
const dm9 = [38, 53, 57, 64], bbOverD = [38, 53, 58, 62]
const gm9 = [31, 50, 58, 57], aSus4 = [33, 50, 57, 64]
const bbMaj7 = [34, 53, 57, 62], fMaj7 = [41, 52, 57, 60]
const tunnel: Change[] = [
  [dm9,     { 0: 69, 3: 64, 7: 62, 14: 57 }],
  [bbOverD, { 3: 62, 8: 65, 11: 64 }],
  [gm9,     { 0: 69, 3: 67, 7: 62, 14: 58 }],
  [aSus4,   { 3: 57, 8: 64 }],
]
const signal: Change[] = [
  [dm9,     { 0: 69, 3: 64, 7: 62, 10: 57, 11: 60, 14: 62 }],
  [bbMaj7,  { 3: 65, 6: 64, 8: 60 }],
  [fMaj7,   { 0: 67, 3: 64, 7: 60, 14: 57 }],
  [amAdd9,  { 1: 59, 3: 60, 8: 64 }],
]
const express: Change[] = [
  [amAdd9,  { 0: 76, 3: 71, 7: 69, 11: 67, 14: 64 }],
  [em7,     { 1: 67, 6: 64, 11: 62 }],
  [fMaj7,   { 0: 72, 3: 69, 7: 64, 11: 62 }],
  [gAdd9,   { 1: 62, 5: 64, 8: 67 }],
]
const platform: Change[] = [
  [bbMaj7,  { 3: 62, 10: 69 }],
  [gm9,     { 6: 62 }],
  [dSus2,   { 3: 57, 10: 64 }],
  [aSus2,   {}],
]

// Daybreak. A three-note pickup and long answering notes above
// descending bass inversions. The second half opens into G major.
const c69 = [36, 52, 57, 62], gOverB = [35, 50, 55, 62]
const am7 = [33, 52, 55, 60], f69 = [29, 48, 57, 67]
const cOverE = [40, 48, 55, 62], gSus4 = [31, 50, 55, 60]
const morning: Change[] = [
  [c69,     { 4: 67, 7: 69, 9: 74, 14: 76 }],
  [gOverB,  { 2: 74, 10: 67 }],
  [am7,     { 4: 64, 7: 67, 9: 72, 14: 74 }],
  [f69,     { 2: 72 }],
]
const window: Change[] = [
  [cOverE,  { 4: 67, 7: 69, 9: 74, 14: 76 }],
  [dm9,     { 1: 77, 5: 76, 9: 74 }],
  [gSus4,   { 2: 72, 8: 67, 11: 69 }],
  [gAdd9,   { 0: 71, 6: 62 }],
]
const skyline: Change[] = [
  [gAdd9,   { 2: 71, 6: 74, 9: 79 }],
  [dAdd9,   { 0: 78, 6: 76, 11: 74 }],
  [em7,     { 2: 67, 6: 71, 9: 76 }],
  [cMaj7,   { 0: 74, 5: 71, 9: 67 }],
]
const haze: Change[] = [
  [am7,     { 6: 64, 9: 67 }],
  [fMaj7,   { 2: 69 }],
  [c69,     { 6: 67, 9: 62 }],
  [aSus2,   {}],
]

export const tracks = {
  theme:    { bpm: 94, phrases: [theme, answer, bridge, rise, coda, theme, rise, answer], rest: coda },
  transit:  { bpm: 104, phrases: [tunnel, signal, express, platform, tunnel, express, signal, platform], rest: platform },
  daybreak: { bpm: 82, phrases: [morning, window, haze, skyline, window, skyline, morning, haze], rest: haze },
}
export type Track = keyof typeof tracks
