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
// The opening E–B–A comes back a fourth higher, then falls
// back into the first three notes of the original.
const gAdd9OverB = [35, 50, 55, 57], am11 = [33, 48, 55, 62]
const apogee: Change[] = [
  [dSus2,      { 1: 69, 4: 76, 6: 74, 12: 69, 14: 73 }, {}, dAdd9],
  [em7,        { 1: 74, 7: 71, 11: 76 }],
  [gAdd9OverB, { 1: 79, 7: 78, 10: 74, 14: 71 }],
  [cMaj7,      { 0: 76, 5: 74, 8: 71, 12: 67 }],
]
const returnHome: Change[] = [
  [amAdd9, { 1: 64, 4: 71, 6: 69, 13: 64 }, {}, am11],
  [em7,    { 1: 67, 7: 62, 10: 59 }],
  [dSus2,  { 1: 57, 4: 64, 6: 62, 13: 59 }],
  [aSus2,  { 0: 57 }],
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

// Daybreak. The inner line picks up into the melody or answers in
// its rests. The second ascent takes the opening contour up a fifth.
const cAdd9 = [36, 52, 55, 62], gOverB = [35, 50, 55, 62]
const f6 = [29, 48, 57, 62], cOverE = [40, 48, 55, 62], gSus4 = [31, 50, 55, 60]
const fm6 = [29, 48, 56, 62]
const c = [36, 52, 55, 60], cOverG = [31, 52, 55, 60]
const morning: Change[] = [
  [c,      { 3: 67, 5: 69, 8: 74, 13: 76 }, { 0: 55, 1: 60, 2: 64, 11: 57 }, cAdd9],
  [gOverB, { 0: 74, 7: 67 },                { 4: 55, 10: 62, 12: 59, 14: 55 }],
  [am7,    { 3: 64, 5: 67, 8: 72, 13: 74 }, { 0: 52, 1: 57, 2: 60, 11: 55 }],
  [f6,     { 0: 72, 9: 67 },                { 4: 57, 6: 60, 7: 64, 13: 60 }, fMaj7],
]
const window: Change[] = [
  [cOverE, { 3: 67, 5: 69, 8: 74, 13: 76 }, { 0: 55, 1: 60, 2: 64, 11: 55 }],
  [dm7,    { 0: 77, 5: 76, 8: 74 },         { 3: 57, 11: 64, 14: 62 }, dm9],
  [gSus4,  { 2: 72, 8: 67, 11: 69 },        { 0: 50, 5: 60, 6: 62 }],
  [gAdd9,  { 0: 71, 8: 62 },                { 5: 55, 12: 57, 14: 59 }],
]
const haze: Change[] = [
  [am7,    { 6: 64, 9: 67 }],
  [f6,     { 2: 69, 8: 68 },          {}, fm6],
  [cOverG, { 0: 67, 9: 62 }],
  [dSus2,  { 5: 62, 10: 66, 13: 69 }, {}, dAdd9],
]
const skyline: Change[] = [
  [gAdd9, { 0: 71, 5: 74, 8: 79 },         { 1: 50, 2: 55, 3: 59, 9: 50, 10: 57, 13: 62 }],
  [dAdd9, { 0: 78, 6: 76, 11: 74 },        { 1: 54, 2: 57, 3: 62, 8: 54, 9: 57 }],
  [em7,   { 3: 67, 5: 71, 8: 76, 14: 74 }, { 0: 55, 1: 59, 2: 62, 12: 59 }],
  [cMaj7, { 0: 71, 5: 69, 9: 67 },         { 1: 55, 2: 59, 3: 64, 12: 52, 14: 55 }, c],
]
const returnToG: Change[] = [
  ...window.slice(0, 2),
  [c,     { 3: 72, 8: 74, 13: 76 }, { 1: 55, 2: 64, 10: 62 }, cAdd9],
  [dSus2, { 0: 74, 7: 69 },         { 5: 57, 11: 62, 13: 64, 14: 66 }, dAdd9],
]
const highLine: Change[] = [
  [gAdd9,  { 3: 74, 5: 76, 8: 81, 13: 83 }, { 0: 59, 1: 62, 2: 67, 9: 50, 10: 57, 11: 62 }],
  [dAdd9,  { 0: 81, 5: 78, 8: 74 },         { 1: 57, 2: 62, 3: 66, 11: 64, 14: 62 }],
  [em7,    { 3: 74, 5: 76, 8: 79, 13: 76 }, { 0: 59, 1: 62, 2: 67, 10: 59, 11: 62 }],
  [gOverB, { 0: 74, 7: 71, 11: 67 },        { 4: 62, 13: 59 }],
]
const reflected: Change[] = [
  [cAdd9,  { 3: 55, 5: 57, 8: 62, 13: 64 }, { 0: 67, 1: 64, 2: 60 }],
  [gOverB, { 0: 62, 7: 67 },                { 4: 55, 11: 59 }],
  ...morning.slice(2),
]
const still: Change[] = [
  [am7,    { 3: 64, 5: 67, 8: 72 }],
  [f6,     { 2: 69, 8: 68 }, {}, fm6],
  [cOverG, { 0: 67, 10: 62 }],
  [cAdd9,  { 0: 64 },        {}, c],
]

// Low Orbit. Two bars of 6/8 per change. A falling fifth
// against a bass descending in semitones. The far side of the
// orbit turns the figure around and puts it high over a pedal E.
const em = [40, 47, 55, 64], bOverDSharp = [39, 47, 54, 59]
const gOverD = [38, 47, 55, 62], aOverCSharp = [37, 45, 52, 61]
const lowCMaj7 = [36, 43, 52, 59], b7 = [35, 51, 54, 57]
const bSus = [35, 52, 54, 59], emOpen = [28, 47, 52, 59], fSharpMinor = [30, 49, 57, 61]
const emOverG = [31, 47, 52, 59], aAdd9 = [33, 49, 52, 59], dOverE = [28, 50, 54, 57]
const gravity: Change[] = [
  [em,          { 2: 59, 6: 52, 8: 54, 9: 55 }, { 0: 71, 5: 66, 6: 64 }],
  [bOverDSharp, { 0: 54, 5: 47 },               { 6: 71, 8: 66, 9: 63 }],
  [gOverD,      { 1: 59, 5: 55, 8: 54, 9: 55 }, { 0: 71, 5: 64, 6: 62 }],
  [aOverCSharp, { 0: 57, 9: 59 },               { 6: 69, 8: 64, 9: 61 }],
]
const fall: Change[] = [
  [lowCMaj7, { 0: 59, 5: 62, 6: 64, 9: 59 }, { 0: 67, 8: 71, 9: 76 }],
  [emOpen,   { 0: 55, 5: 54, 6: 52 },        { 2: 67, 5: 66, 6: 64 }],
  [amAdd9,   { 2: 57, 6: 52, 8: 54, 9: 55 }, { 0: 69, 5: 66, 6: 64 }],
  [bSus,     { 0: 54, 6: 51 },               { 6: 66, 9: 63 }, b7],
]
const momentum: Change[] = [
  [em,          { 0: 52, 5: 55, 6: 59, 9: 62 }],
  [aAdd9,       { 0: 61, 5: 59, 6: 57 }],
  [emOverG,     { 0: 59, 3: 54, 5: 55, 6: 64 }],
  [fSharpMinor, { 0: 61, 6: 57 }],
]
const shadow: Change[] = [
  [emOpen,   { 2: 59, 8: 54 }],
  [dOverE,   { 0: 57 }],
  [lowCMaj7, { 2: 59, 8: 55 }],
  [bSus,     { 0: 54 }],
]
const lowE = [28, 47, 55, 64], lowC = [28, 48, 55, 62]
const farSide: Change[] = [
  [lowE,   { 2: 64, 6: 71, 8: 69, 9: 67 }, { 0: 64, 3: 67, 5: 71, 6: 76 }],
  [dOverE, { 0: 66, 6: 62 },               { 6: 69, 8: 74, 9: 78 }],
  [lowC,   { 2: 64, 6: 71, 8: 69, 9: 67 }, { 0: 64, 3: 67, 5: 71, 6: 76 }],
  [emOpen, { 0: 69, 5: 71, 6: 66 },        { 2: 64, 9: 71 }],
]
const perigee: Change[] = [
  [em,          { 2: 71, 6: 64, 8: 66, 9: 67 }],
  [bOverDSharp, { 0: 66, 5: 63, 6: 59, 9: 63 }],
  [gOverD,      { 2: 71, 6: 64, 8: 66, 9: 67 }],
  [aOverCSharp, { 0: 69, 8: 67, 9: 66 }],
]
const descent: Change[] = [
  [lowCMaj7, { 0: 67, 5: 66, 6: 64, 9: 62 }],
  [gOverB,   { 0: 59, 6: 55 }],
  [aAdd9,    { 2: 57, 6: 59, 8: 57, 9: 55 }],
  fall[3],
]
const ground: Change[] = [
  [lowE,     { 0: 52 }],
  [lowCMaj7, { 2: 59, 6: 52 }],
  [aSus2,    { 2: 57, 6: 54 }],
  [emOpen,   { 0: 52 }],
]

// The reveal starts with an open fifth so the decisive action and
// fanfare can ring out. Bring in the third on the second downbeat.
// E–B–A rises for victory. E–C–A falls for defeat.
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
    phrases: [theme, answer, bridge, rise, coda, theme, apogee, returnHome], rests: [coda],
  },
  transit: {
    bpm: 104, eighths: 16, dynamics: [.5, .64, .85, .22, .67, 1, .76, .3],
    phrases: [tunnel, signal, express, platform, tunnel, lastTrain, inbound, terminus], rests: [platform, terminus],
  },
  daybreak: {
    bpm: 82, eighths: 16, dynamics: [.31, .53, .35, .87, .58, 1, .3, .26],
    phrases: [morning, window, haze, skyline, returnToG, highLine, reflected, still], rests: [haze, still],
  },
  orbit: {
    bpm: 90, eighths: 12, dynamics: [.38, .56, .83, .21, .68, 1, .70, .27],
    phrases: [gravity, fall, momentum, shadow, farSide, perigee, descent, ground], rests: [shadow, ground],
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
