import type { Action, View } from '../types.ts'
import { runnerIntro, runnerTerms } from './lessonRunner.ts'
import { runnerGame } from './lessonRemote.ts'
import { corpIntro, corpGame } from './lessonCorp.ts'

export type Lesson = {
  seed: string
  steps: { pick: (v: View) => Action | undefined; title?: string; text?: string }[]
}

// Match decisions from both seats share one position. Only instructions for
// the human seat are sent to the client. All inputs use the ordinary engine.
export const lessons = { runnerIntro, runnerTerms, runnerGame, corpIntro, corpGame }
export type LessonKey = keyof typeof lessons
export const training: Partial<Record<number, LessonKey>> = {
  1: 'runnerIntro',
  2: 'runnerTerms',
  4: 'corpIntro',
}
