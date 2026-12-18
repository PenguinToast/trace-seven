// Two bars to a change. Pitches are MIDI notes (bass, then three
// upper voices). Keys and replies enter on numbered eighths. A second
// voicing moves the sustained upper voices on the second downbeat.
const amAdd9 = [33, 48, 52, 59], dAdd9 = [38, 54, 57, 64], cMaj7 = [36, 52, 55, 59]
const gAdd9 = [31, 50, 57, 59], em7 = [40, 50, 55, 59], bm7 = [35, 50, 54, 57]
const dSus2 = [38, 50, 57, 64], aSus2 = [33, 52, 57, 59]

type Line = Partial<Record<number, number>>
export type Change = [chord: number[], keys: Line, inner?: Line, resolve?: number[]]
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
  [cMaj7, { 0: 67, 7: 64, 9: 59, 14: 62 }],
  [gAdd9, { 4: 69, 7: 67, 10: 59 }],
  [dAdd9, { 0: 66, 6: 64, 11: 57 }],
  [em7,   { 3: 62, 6: 64, 12: 67 }],
]
const rise: Change[] = [
  [dAdd9,  { 0: 69, 5: 76, 9: 74, 13: 69 }],
  [em7,    { 1: 71, 10: 67, 13: 74 }],
  [cMaj7,  { 1: 79, 7: 76, 11: 71, 14: 67 }],
  [amAdd9, { 0: 69, 10: 64 }],
]
const coda: Change[] = [
  [aSus2,  { 4: 64, 9: 71 }],
  [amAdd9, { 0: 69 }],
  [dSus2,  { 4: 57, 9: 64 }],
  [aSus2,  {}],
]

// Night Transit. The A–E–D figure crosses the swung bass accents.
// The last statement answers it in reverse and settles back onto D.
const dm9 = [38, 53, 57, 64], dm7 = [38, 53, 57, 60], bbOverD = [38, 53, 58, 62]
const gm7 = [31, 50, 58, 65], aSus4 = [33, 50, 57, 64]
const bbMaj7 = [34, 53, 57, 62], fMaj7 = [29, 52, 57, 60]
const am7 = [33, 52, 55, 60]
const gm6 = [31, 50, 58, 64], a7 = [33, 49, 55, 64]
const tunnel: Change[] = [
  [dm9,     { 0: 69, 3: 64, 7: 62 },  { 11: 53, 14: 57 }],
  [bbOverD, { 3: 62, 8: 65, 11: 64 }, { 0: 58 }],
  [gm7,     { 0: 69, 3: 67, 7: 62 },  { 11: 50, 14: 58 }, gm6],
  [aSus4,   { 3: 62, 6: 64, 11: 61 }, { 0: 57 }, a7],
]
const signal: Change[] = [
  [dm9,    { 0: 69, 3: 64, 7: 62, 11: 60, 14: 62 }],
  [bbMaj7, { 3: 65, 6: 64, 8: 62 }, { 12: 57, 14: 53 }],
  [fMaj7,  { 0: 67, 3: 64, 7: 60 }, { 11: 52, 14: 57 }],
  [am7,    { 1: 60, 3: 64, 7: 69 }],
]
const express: Change[] = [
  [amAdd9, { 0: 76, 3: 71, 7: 69, 11: 67, 14: 64 }],
  [em7,    { 1: 67, 6: 64, 11: 62 }, { 14: 59 }],
  [fMaj7,  { 0: 72, 3: 69, 7: 64, 11: 62 }],
  [gAdd9,  { 1: 62, 5: 64, 8: 67 },  { 11: 59, 14: 57 }],
]
const platform: Change[] = [
  [bbMaj7, { 3: 62, 10: 69 }],
  [gm7,    { 6: 67, 9: 65, 11: 62 }],
  [dSus2,  { 3: 57, 10: 64 }],
  [aSus2,  {}],
]
const lastTrain: Change[] = [
  [dm9,    { 0: 76, 3: 74, 7: 69, 10: 67, 12: 65 }, {}, dm7],
  [bbMaj7, { 1: 69, 3: 74, 7: 72 },         { 10: 62, 13: 65 }],
  [gm7,    { 0: 70, 3: 69, 7: 65, 11: 67 }, {}, gm6],
  [aSus4,  { 3: 69, 7: 64, 11: 61 },        { 0: 64, 14: 57 }, a7],
]
const inbound: Change[] = [
  [dm9,    { 1: 62, 3: 64, 7: 69 },  { 11: 57, 14: 62 }],
  [bbMaj7, { 3: 69, 6: 72, 10: 74 }, { 0: 65 }],
  [gm7,    { 3: 72, 7: 70, 11: 67, 14: 62 }],
  [aSus4,  { 0: 69, 3: 64, 7: 62 },  { 11: 57, 14: 52 }],
]
const terminus: Change[] = [
  [dm7,     { 0: 65, 3: 64, 7: 62 }],
  [bbOverD, { 3: 58, 7: 53 }],
  [aSus4,   { 3: 64, 7: 57 }],
  [dSus2,   { 0: 62 }],
]

// Daybreak. C♯–G♯–A echoes the opening fifth of Trace Seven.
// Let the pad follow G♯ up to A, the first minor third.
const fSharp7Sus2 = [30, 49, 56, 64], fSharpMinor7 = [30, 49, 57, 64]
const dMaj7 = [38, 54, 57, 61], aOverE = [40, 49, 57, 59], a9OverCSharp = [37, 52, 57, 59]
const aAdd9 = [33, 49, 52, 59], bmAdd9 = [35, 50, 54, 61]
const dMaj7OverA = [33, 50, 54, 61], dm6OverA = [33, 50, 53, 59]
const cSharpMinor7 = [37, 52, 56, 59], cSharpSus4 = [37, 54, 56, 59], cSharp7 = [37, 53, 56, 59]
const eSus4 = [40, 54, 57, 59], eAdd9 = [40, 54, 56, 59]
const firstLight: Change[] = [
  [fSharp7Sus2, { 1: 61, 6: 68, 8: 69 }, {}, fSharpMinor7],
  [dMaj7,       { 2: 64, 11: 61 }],
  [aOverE,      { 1: 61, 6: 68, 8: 69, 13: 71 }],
  [bmAdd9,      { 1: 69, 4: 64, 9: 66 }],
]
const east: Change[] = [
  [fSharp7Sus2, { 1: 61, 6: 68, 8: 69, 14: 73 }, {}, fSharpMinor7],
  [dMaj7,       { 2: 76, 6: 73, 10: 69 }, {}, dAdd9],
  [bmAdd9,      { 1: 61, 6: 66, 8: 64, 13: 62 }],
  [eSus4,       { 4: 59 }, {}, eAdd9],
]
const horizon: Change[] = [
  [dMaj7,        { 3: 57, 11: 64 }],
  [cSharpMinor7, { 5: 61, 7: 59 }],
  [bm7,          { 1: 57, 6: 64, 8: 66 }],
  [eSus4,        { 2: 69, 7: 68 }, {}, eAdd9],
]
// Bring back E–B–A, this time in A major. Keep a low A through
// the turn from D major to D minor.
const light: Change[] = [
  [aAdd9,       { 1: 64, 6: 71, 8: 69, 13: 64 }],
  [dMaj7OverA,  { 2: 66, 9: 65 }, {}, dm6OverA],
  [aAdd9,       { 1: 64, 6: 71, 8: 73, 14: 68 }],
  [fSharp7Sus2, { 2: 69, 9: 66 }, {}, fSharpMinor7],
]
const hush: Change[] = [
  [dAdd9,        { 4: 61 }],
  [a9OverCSharp, { 6: 64, 8: 61 }],
  [bm7,          {}],
  [aOverE,       { 5: 59 }],
]
const highLight: Change[] = [
  [dMaj7,        { 1: 69, 6: 76, 8: 78, 13: 73 }, {}, dAdd9],
  [a9OverCSharp, { 2: 76, 9: 71, 11: 73 }],
  [bmAdd9,       { 1: 66, 6: 73, 8: 74, 13: 69 }],
  [cSharpSus4,   { 2: 68 }, {}, cSharp7],
]
const afterglow: Change[] = [
  [fSharp7Sus2, { 1: 61, 6: 68, 8: 69, 13: 64 }, {}, fSharpMinor7],
  [dMaj7,       { 2: 61, 10: 57 }],
  [bm7,         { 4: 54, 7: 61, 9: 59 }],
  [aSus2,       {}],
]

// Low Orbit. The theme in reverse, A–B–E, in 6/8. Space the
// notes two and three eighths apart to catch both echoes.
const lowEm = [28, 52, 55, 59], cOverE = [28, 48, 55, 59]
const gMaj7 = [31, 50, 54, 59], dOverFSharp = [30, 50, 57, 64]
const bSus4 = [35, 52, 54, 59], b7 = [35, 51, 54, 57]
const dOverE = [28, 50, 54, 57], emOpen = [28, 47, 52, 59]
const bOverDSharp = [39, 47, 54, 59], gOverD = [38, 47, 55, 62]
const orbit: Change[] = [
  [lowEm,       { 1: 69, 3: 71, 6: 64 }],
  [cOverE,      { 4: 66, 6: 67 }],
  [gMaj7,       { 1: 69, 3: 71, 6: 62, 10: 59 }],
  [dOverFSharp, { 1: 64 }],
]
const drift: Change[] = [
  [em7,    { 1: 69, 3: 71, 6: 64 }],
  [cMaj7,  { 1: 74, 6: 71 }],
  [amAdd9, { 1: 66, 3: 67, 6: 59 }],
  [bSus4,  { 4: 64, 6: 63 }, {}, b7],
]
const fall: Change[] = [
  [em7,          { 0: 64, 7: 59 }],
  [bOverDSharp,  { 4: 54, 6: 59 }],
  [gOverD,       { 1: 59, 3: 62, 6: 55 }],
  [a9OverCSharp, { 0: 57, 7: 59 }],
]
const shadow: Change[] = [
  [cMaj7,  { 0: 59 }],
  [dOverE, { 4: 57, 6: 54 }],
  [emOpen, {}],
  [emOpen, { 7: 59 }],
]
const highOrbit: Change[] = [
  [lowEm,  { 1: 74, 3: 76, 6: 71, 10: 67 }],
  [cOverE, { 1: 74, 3: 76, 6: 79 }],
  [dOverE, { 1: 76, 3: 78, 6: 71, 10: 69 }],
  [lowEm,  { 1: 67, 7: 64 }],
]
const returnPath: Change[] = [
  [amAdd9, { 1: 64, 3: 71, 6: 69 }],
  [em7,    { 4: 66, 6: 67 }],
  [cMaj7,  { 1: 69, 3: 71, 6: 64 }],
  [bSus4,  { 1: 66 }, {}, b7],
]
const landing: Change[] = [
  [lowEm,  { 1: 57, 3: 59, 6: 52 }],
  [cOverE, { 3: 55, 7: 59 }],
  [dOverE, { 1: 57 }],
  [emOpen, {}],
]

// The reveal starts with an open fifth so the decisive action and
// fanfare can ring out. Bring in the third on the second downbeat.
// E–B–A rises for victory. E–C–A falls for defeat.
const aOverCSharp = [37, 45, 52, 61]
const openA = [33, 52, 57, 64], majorA = [33, 52, 57, 61], minorA = [33, 52, 57, 60]
export const endings: Record<'win' | 'loss', Change[]> = {
  win: [
    [openA,       {},                {}, majorA],
    [aAdd9,       { 4: 64, 9: 71 }],
    [dSus2,       { 0: 69, 7: 73 }, {}, dAdd9],
    [aOverCSharp, { 1: 71, 8: 64 }],
    [aSus2,       { 0: 69 },         {}, majorA],
  ],
  loss: [
    [openA, {},                {}, minorA],
    [am7,   { 4: 64, 9: 60 }],
    [fMaj7, { 0: 57 }],
    [[38, 50, 57, 65], { 4: 52, 9: 50 }],
    [minorA, { 0: 52 }],
  ],
}

// In playlist order. Dynamics shape the arrangement over eight phrases.
// Low Orbit counts three eighths to a beat. Its 60 dotted quarters
// per minute take the same time as 90 quarter notes per minute.
export const tracks = {
  theme: {
    bpm: 94, eighths: 16, dynamics: [.48, .72, .38, .89, .21, .61, 1, .27],
    phrases: [theme, answer, bridge, rise, coda, theme, rise, answer], rests: [coda],
  },
  transit: {
    bpm: 104, eighths: 16, dynamics: [.5, .64, .85, .22, .67, 1, .76, .3],
    phrases: [tunnel, signal, express, platform, tunnel, lastTrain, inbound, terminus], rests: [platform, terminus],
  },
  daybreak: {
    bpm: 82, eighths: 16, dynamics: [.41, .62, .32, .83, .25, .61, 1, .32],
    phrases: [firstLight, east, horizon, light, hush, firstLight, highLight, afterglow], rests: [hush],
  },
  orbit: {
    bpm: 90, eighths: 12, dynamics: [.45, .69, .78, .24, .51, 1, .72, .32],
    phrases: [orbit, drift, fall, shadow, orbit, highOrbit, returnPath, landing], rests: [shadow, landing],
  },
}
export type Track = keyof typeof tracks
export type Soundtrack = 'cycle' | Track

const playlist = Object.keys(tracks) as Track[]

export function soundtrackChoice(value: unknown): Soundtrack {
  return playlist.find(song => song === value) ?? 'cycle'
}

export function nextTrack(last: string | null): Track {
  const index = playlist.findIndex(song => song === last)
  return playlist[(index + 1) % playlist.length]
}
