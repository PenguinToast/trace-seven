import type { Action, MissionSetup, View } from '../types.ts'
import type { Deck } from '../catalog.ts'
import type { Reading } from './cardReadings.ts'
import { firstRun, runnerIntro, runnerTerms } from './lessonRunner.ts'
import { runnerBreakers } from './lessonBreakers.ts'
import { runnerTrace } from './lessonTrace.ts'
import { runnerGame } from './lessonRemote.ts'
import { corpFlatline } from './lessonFlatline.ts'
import { corpIntro, corpGame } from './lessonCorp.ts'

export type LessonTopic = 'turn' | 'clicks' | 'credits' | 'points' | 'hand' | 'runnerHand' | 'facedown' | 'memory' | 'tags' | 'badPub'
export type LessonFeature = 'clicks' | 'credits' | 'bothCredits' | 'hq' | 'ice' | 'archives' | 'remote1'
export type LessonStep = {
  pick: (v: View) => Action | undefined
  // Practice keeps the usual move available as a hint, alongside any
  // alternatives that can safely continue the same exercise.
  practice?: boolean
  alternatives?: (a: Action, v: View) => boolean
  // Preparations and retries spend real clicks without advancing the script.
  repeatOn?: Action['kind'][]
  explain?: (v: View) => { title?: string; text: string } | undefined
  feedback?: Record<string, string>
  prelude?: boolean
  watch?: string
  topic?: LessonTopic
  reveal?: LessonFeature[]
  reading?: Reading
  keep?: string[]
} & (
  | { actor: 'learner'; title: string; text: string }
  | { actor: 'opponent'; title?: never; text?: never }
)
export type Lesson = {
  seed: string
  setup?: MissionSetup
  openHands?: boolean
  decksOnly?: boolean
  opponent?: (base: Deck) => Deck
  steps: LessonStep[]
}

// Match decisions from both seats share one position. Only instructions for
// the human seat are sent to the client. All inputs use the ordinary engine.
export const lessons = { firstRun, runnerIntro, runnerTerms, runnerBreakers, runnerTrace, runnerGame, corpIntro, corpFlatline, corpGame }
export type LessonKey = keyof typeof lessons
