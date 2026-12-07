import { winCondition } from '../outcomes.ts'
import type { Side, MissionId } from '../types.ts'

export type Flags = Record<string, string>
export const illustrations = {
  radio: 0,
  desk: 1,
  roof: 2,
  windows: 3,
  clinic: 4,
  storm: 5,
  bench: 6,
  stop: 7,
  poster: 8,
  blink: 9,
  link: 10,
  beads: 11,
  live: 12,
  handover: 13,
} as const
type Art = keyof typeof illustrations

export const cast = {
  Iara: {
    name: 'Iara',
    role: 'Bioroid · paramedic',
    bio: 'An artificial person built by Haas-Bioroid. She’s worked on a São Paulo ambulance for eight years. Off duty, she’s a Runner.',
  },
  Celia: {
    name: 'Dr. Célia Vale',
    role: 'Rescue director · Haas-Bioroid',
    bio: 'A former ambulance doctor. At Haas-Bioroid she builds defenses for people injured on the Net.',
  },
  Beto: {
    name: 'Beto',
    role: 'Medic · Iara’s partner',
    bio: 'Iara’s partner on ambulance 19. He was hurt on the Net while guiding a rescue drone.',
  },
  Luz: {
    name: 'Luz',
    role: 'Rescue ice · Luz station',
    bio: 'The voice Beto heard when his neural link failed. She takes her name from the part of the city she watches over.',
  },
} as const
export type Line = {
  speaker: '' | keyof typeof cast
  text: string
  // Disambiguate a short reply for translators without changing the spoken cue.
  meaning?: string
  art?: Art
  location?: string
  time?: string
  wire?: boolean
  recording?: boolean
  anonymous?: boolean
  readout?: { label: string; text: string }
}
type Option = {
  value: string
  label: string
  note: string
  response: Line
  deck?: string
  portrait?: keyof typeof cast
}
export type Chapter = {
  title: string
  time: string
  location: string
  side: Side
  deck: string
  opponent: string
  opponentPortrait?: keyof typeof cast
  enemyDeck: string
  level: number
  mission: MissionId
  fullGame?: boolean
  recap: string
  objective: string
  stakes: string
  winLine: Line
  lossLine: Line
  strategy: string
  debrief: string
  opening: Line[]
  closing: Line[]
  choice?: { key: string; prompt: string; options: Option[] }
}

// Decode stored choices once. Each chapter takes only outcomes that can
// already be known when it begins, so replaying the journal is stable.
export function storyContext(flags: Flags, winReason?: string) {
  const clinicCrew = flags.custody === 'decoy'
  return {
    betoAnswered: flags.contact === 'beto',
    runnerDeck: flags.route === 'conduit' ? 'conduit' : 'docklands',
    clinicCrew,
    corpDeck: clinicCrew ? 'mirror' : 'built',
    clinicTests: flags.body === 'clinic',
    eraseTape: flags.tape !== 'commission',
    flatline: winCondition(winReason) === 'flatline',
  }
}

export type StoryContext = ReturnType<typeof storyContext>
export type ChapterWriter = (context: StoryContext) => Chapter

// Written on a screen or slip of paper in the scene. Never part of the spoken cue.
export const slip = (line: Line, label: string, text: string): Line => ({ ...line, readout: { label, text } })
export const scene = (text: string): Line => ({ speaker: '', text })
export const iara = (text: string): Line => ({ speaker: 'Iara', text })
export const celia = (text: string): Line => ({ speaker: 'Celia', text })
export const beto = (text: string): Line => ({ speaker: 'Beto', text })
export const luz = (text: string): Line => ({ speaker: 'Luz', text })
export const unknown = (text: string): Line => ({ ...luz(text), anonymous: true })
export const recorded = (line: Line): Line => ({ ...line, recording: true })
export const at = (art: Art, text: string, location?: string, time?: string): Line => ({
  ...scene(text),
  art,
  location,
  time,
})
export const wire = (line: Line): Line => ({ ...line, wire: true })
