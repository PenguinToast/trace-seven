import type { Action, Side } from '../types.ts'
import type { LessonStep as Step, LessonFeature, LessonTopic } from './lessons.ts'
import type { Reading } from './cardReadings.ts'

type Pick = Step['pick']

// Cumulative for the open-hand lessons only. The server derives the table
// from the current script position, including during intervening bot moves.
export function reveal(features: LessonFeature[], step: Step): Step {
  return { ...step, reveal: features }
}

// Draw attention to a readout without adding a decision to the game.
export function spotlight(topic: LessonTopic, step: Step): Step {
  return { ...step, topic }
}

export function read(reading: Reading, step: Step): Step {
  return { ...step, reading }
}

// One note stays up across the opponent's routine decisions. Describe
// the position before these steps, including the last completed action.
export function watch(note: string, ...steps: Step[]): Step[] {
  return steps.map(step => ({ ...step, watch: note }))
}

// Match the legal menu for this seat without storing a handle, menu
// position or a copy of the wording shown on the table.
function action(kind: string | Pick, id?: string, server?: string): Pick {
  if (typeof kind !== 'string') return kind
  return v => v.actions.find(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
}

export function access(id: string, intent: NonNullable<Action['access']>): Pick {
  return v => v.phase === 'access' && v.focus?.id === id
    ? v.actions.find(a => a.access === intent && !a.accessSource)
    : undefined
}

export function approach(server: string): Pick {
  return v => v.phase === 'movement' && v.run?.server === server
    ? v.actions.find(a => a.kind === 'continue')
    : undefined
}

export function accept(id: string): Pick {
  return v => v.focus?.id === id ? v.actions.find(a => a.answer === true) : undefined
}

export function stepsFor(side: Side) {
  function teach(title: string, text: string, move: string | Pick, id?: string, server?: string): Step {
    const find = action(move, id, server)
    return { actor: 'learner', title, text, pick: v => v.side === side ? find(v) : undefined }
  }

  function opponent(move: string | Pick, id?: string, server?: string): Step {
    const find = action(move, id, server)
    return { actor: 'opponent', pick: v => v.side !== side ? find(v) : undefined }
  }

  return { teach, opponent }
}
