import type { Action, View } from '../types.ts'
import type { Deck } from '../catalog.ts'
import { runnerIntro, runnerTerms } from './lessonRunner.ts'
import { runnerTrace } from './lessonTrace.ts'
import { runnerGame } from './lessonRemote.ts'
import { corpIntro, corpGame } from './lessonCorp.ts'

export type LessonTopic = 'turn' | 'points' | 'hand' | 'memory' | 'tags' | 'badPub'
export type Lesson = {
  seed: string
  opponent?: (base: Deck) => Deck
  steps: { pick: (v: View) => Action | undefined; title?: string; text?: string; topic?: LessonTopic }[]
}

// Match decisions from both seats share one position. Only instructions for
// the human seat are sent to the client. All inputs use the ordinary engine.
export const lessons = { runnerIntro, runnerTerms, runnerTrace, runnerGame, corpIntro, corpGame }
export type LessonKey = keyof typeof lessons

// These exercises borrow a chapter's decks, opening position and objective.
export const chapterLessons: Partial<Record<number, LessonKey>> = {
  1: 'runnerIntro',
  2: 'runnerTerms',
  3: 'runnerTrace',
  4: 'corpIntro',
}
