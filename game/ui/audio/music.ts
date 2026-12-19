// Two bars to a change. Pitches are MIDI notes (bass, then three
// upper voices). Keys and replies enter on numbered eighths. Half
// positions mark sixteenths. A second chord changes the harmony
// for the second bar.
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

// Daybreak. The short A is a pickup into the slide down to F♯.
const dMaj7 = [38, 54, 57, 61], gMaj7 = [31, 50, 54, 59], dOverG = [31, 50, 54, 57]
const dOverFSharp = [30, 50, 57, 64], fSharpMinor7 = [30, 49, 52, 57]
const bm9 = [35, 50, 54, 61], e9 = [40, 50, 56, 59]
const a13 = [33, 49, 55, 66], aAdd9 = [33, 49, 52, 59]
const gOverA = [33, 50, 55, 59], dOverA = [33, 50, 54, 57]
const dawn = { 1: 71, 2: 69, 2.5: 66, 5.5: 64, 7: 66, 9: 62 }
const firstLight: Change[] = [
  [dOverG,       dawn, {}, gMaj7],
  [fSharpMinor7, { 3: 61, 5.5: 64, 7: 66, 10: 61, 11: 59 }, {}, bm9],
  [dOverG,       { ...dawn, 9: 61, 11.5: 64, 13: 69 }, {}, aAdd9],
  [dMaj7,        { 2: 66, 3: 64, 3.5: 61, 7: 62 }, {}, dAdd9],
]
const east: Change[] = [
  [gMaj7,       { ...dawn, 12: 59 }, {}, gAdd9],
  [dOverFSharp, { 3: 57, 5.5: 62, 7: 66, 9: 64 }, {}, em7],
  [bm7,         { 1: 71, 2: 69, 2.5: 66, 5.5: 64, 7: 66, 9: 73, 11: 71 }, {}, e9],
  [gOverA,      { 2: 69, 3: 66, 3.5: 64, 7: 66 }, {}, a13],
]
const horizon: Change[] = [
  [dMaj7,        { 1: 59, 2: 57, 2.5: 54 }],
  [fSharpMinor7, { 7: 57, 9: 59 }, {}, bm7],
  [gMaj7,        { 1: 59, 2: 57, 2.5: 54, 9: 52, 11.5: 54 }, {}, dOverFSharp],
  [gOverA,       { 1: 57, 11: 64, 13: 66, 15: 67 }, {}, a7],
]
// Turn the descent around. The bass steps from E up to G,
// then stays there while the upper chord turns minor.
const sunlight = { 0: 69, 3: 69, 3.5: 71, 5.5: 74, 9: 73, 10: 71, 10.5: 69, 13.5: 66 }
const light: Change[] = [
  [em7,    sunlight, {}, fSharpMinor7],
  [gMaj7,  { 1: 71, 3: 74, 7.5: 70, 11: 67 }, {}, gm6],
  [dOverA, { 0: 69, 3: 69, 3.5: 71, 5.5: 76, 9: 74, 11: 71 }, {}, bm7],
  [gOverA, { 1: 69, 2: 66, 2.5: 64, 5.5: 62, 7: 64, 9: 61 }, {}, a7],
]
const hush: Change[] = [
  [bm9,   { 1: 62, 7: 61, 8: 59 }],
  [am7,   { 6: 60 }, {}, [38, 54, 57, 60]],
  [gMaj7, { 1: 59, 5.5: 57, 7: 54 }],
  [gm6,   { 5: 58, 9: 57 }],
]
// Add a harmony below the last chorus.
const highLight: Change[] = [
  [em7,    sunlight, { 3: 64, 3.5: 66, 5.5: 67, 9: 69, 10: 67, 10.5: 66 }, fSharpMinor7],
  [gMaj7,  { 1: 71, 3: 74, 7: 76, 10: 74, 11.5: 70 }, { 7: 67, 10: 65, 11.5: 62 }, gm6],
  [dOverA, { 0: 69, 3: 69, 3.5: 71, 5.5: 78, 9: 76, 10: 74, 10.5: 71, 13.5: 74 },
           { 0: 62, 3: 62, 3.5: 64, 5.5: 69, 9: 73, 10: 71, 10.5: 66 }, bm7],
  [gOverA, { 1: 76, 2: 74, 2.5: 71, 6: 69, 7: 66, 11: 64 }, {}, a7],
]
const afterglow: Change[] = [
  [gMaj7, dawn, {}, gAdd9],
  [gm6,   { 1: 70, 2: 69, 2.5: 67, 7: 64, 9: 62 }],
  [dAdd9, { 5.5: 64, 7: 66, 9: 62 }],
  [dSus2, {}],
]

// Low Orbit. The bass carries the tune. It jumps an octave, reaches
// F and bends from E♭ down to D. High notes answer in the gaps.
const dMinor = [38, 57, 62, 65], ebOverD = [38, 55, 58, 63]
const gmOverD = [38, 50, 55, 58], ebMaj7 = [39, 50, 55, 58], cMinor7 = [36, 51, 55, 58]
const am7Flat5 = [33, 51, 55, 60], dOpen = [38, 50, 57, 62]
const dive = { 0: 38, 1.5: 50, 2: 53, 3: 51, 3.5: 50, 5.5: 38, 7: 38, 8: 45, 10: 48 }
const slip = { 0: 38, 1.5: 50, 2: 55, 3: 53, 3.5: 51, 5.5: 38, 7: 46, 8: 50, 9.5: 51, 10: 50 }
const turn = { 0: 34, 1.5: 46, 2: 53, 3: 51, 3.5: 50, 5.5: 34, 7: 34, 8: 41, 10: 45 }
const reply = { 5: 69, 7: 70, 9.5: 69, 10.5: 65 }
const orbit: Change[] = [
  [dMinor,  reply, dive],
  [ebOverD, { 6: 67, 10: 63 }, slip],
  [dMinor,  reply, { ...dive, 10: 41, 11.5: 43 }],
  [bbMaj7,  { 1: 62, 8.5: 63, 10: 62 }, turn],
]
const drift: Change[] = [
  [dMinor,  { 0: 65, ...reply }, dive],
  [ebOverD, { 6: 70, 8: 67, 10: 63 }, slip],
  [dm7,     { 5: 69, 7: 72, 9.5: 69, 10.5: 65 }, dive],
  [gmOverD, { 1: 67, 7: 70 }, { 0: 38, 2: 50, 4: 55, 5: 53, 5.5: 50, 7: 46, 10: 43 }],
]
const climb = { 0: 31, 1.5: 43, 3: 46, 4: 50, 5.5: 55, 7: 43, 8.5: 46, 10: 43 }
const climbBack = { 0: 39, 1.5: 46, 3: 51, 5: 53, 5.5: 55, 7: 39, 9.5: 46, 10: 50 }
const flare: Change[] = [
  [gm7,      { 2: 74, 5: 75, 7.5: 74, 9: 70 }, climb],
  [ebMaj7,   { 0: 67, 6: 70, 8.5: 72 }, climbBack],
  [bbMaj7,   { 2: 74, 5: 75, 7.5: 74, 9: 69 }, turn],
  [am7Flat5, { 1: 67, 7: 63 }, { 0: 33, 1.5: 45, 3: 48, 5: 55, 5.5: 51, 7: 45, 8.5: 39, 10: 33 }],
]
// Slow the bass figure down as the drums drop out.
const shadow: Change[] = [
  [dOpen,   { 1: 62 }, { 0: 38, 4: 50, 8: 53 }],
  [ebOverD, { 6: 67 }, { 0: 51, 4: 50 }],
  [dOpen,   { 1: 62 }, { 0: 38, 4: 50, 8: 57 }],
  [bbOverD, { 6: 58 }, { 0: 53, 4: 51, 8: 50 }],
]
const highOrbit: Change[] = [
  [gm7,     { 2: 74, 5: 75, 7.5: 74, 9: 70 }, climb],
  [ebMaj7,  { 0: 67, 6: 70, 8.5: 75 }, climbBack],
  [bbMaj7,  { 2: 77, 5: 79, 7.5: 77, 9: 74 }, turn],
  [cMinor7, { 1: 75, 7: 72, 8: 70, 10: 67 }, { 0: 36, 1.5: 48, 2: 55, 3: 53, 3.5: 51, 7: 43, 10: 48 }],
]
const descent: Change[] = [
  [dMinor,  { 0: 69, 6: 74 }, { ...dive, 7: 53, 8: 57, 10: 53 }],
  [ebOverD, { 0: 70, 6: 67 }, { ...slip, 7: 51, 8: 55, 9.5: 53, 10: 51 }],
  [dMinor,  { 1: 65, 6: 62 }, dive],
  [bbOverD, { 6: 63 }, { 0: 38, 1.5: 50, 2: 53, 3: 51, 3.5: 50, 8: 46 }],
]
const landing: Change[] = [
  [dMinor,  { 1: 62 }, { 0: 38, 4: 50, 8: 53 }],
  [gmOverD, {},        { 0: 51, 4: 50 }],
  [dOpen,   { 1: 57 }, { 0: 38, 6: 45 }],
  [aSus4,   {},        { 0: 33 }],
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
    phrases: [orbit, drift, flare, shadow, orbit, highOrbit, descent, landing], rests: [shadow, landing],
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
