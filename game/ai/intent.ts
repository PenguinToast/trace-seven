import type { Context } from './context.ts'
import type { Memory } from './memory.ts'
import type { Pick } from './shared.ts'

// An immediate effect can ask several questions after the initiating
// action (including how to pay). Carry objectives, never option keys.
// Only the resolving physical source can use them. Consumers still
// have to find and evaluate a legal option in the current projection.
export type Intent = { source: string; title?: string; server?: string }

export function currentIntent({ v, m }: Context) {
  if (v.phase !== 'choice' || v.funding || !v.focus || v.focus.uid !== m.intent?.source) return
  return m.intent
}

export function rememberIntent(x: Context, pick: Pick, m: Memory) {
  const source = pick.action.card
  const server = pick.breachServer ?? pick.coverage?.server
  if (source && (pick.tutor || server) && (pick.action.kind === 'play' || pick.action.kind === 'ability')) {
    m.intent = { source, title: pick.tutor, server }
  } else if (m.intent && (x.v.phase === 'action' || x.v.run || currentIntent(x))) {
    delete m.intent
  }
}
