import type { Context } from './context.ts'
import type { Memory } from './memory.ts'
import type { Action } from '../types.ts'
import type { InstallChoice, Pick } from './shared.ts'

// An immediate effect can ask several questions after the initiating
// action (including how to pay). Carry objectives, never option keys.
// Only the resolving physical source can use them. Consumers still
// have to find and evaluate a legal option in the current projection.
export type Intent = { source: string; title?: string; server?: string; install?: InstallChoice }

export function currentIntent({ v, m }: Context) {
  if (v.phase !== 'choice' || v.funding || !v.focus || v.focus.uid !== m.intent?.source) return
  return m.intent
}

// Undefined means an intermediate prompt. If the intended parameter
// isn't offered, the ordinary picker handles this menu and expires it.
export function installAnswer(x: Context, a: Action) {
  const wanted = currentIntent(x)?.install
  if (!wanted || x.v.side !== 'runner' || a.trigger) return
  if (wanted.card && (a.pickPurpose === 'hostOnIce' || a.pickPurpose === 'markIce'))
    return a.card === wanted.card
  const server = a.mode ?? a.server
  if (wanted.server && typeof server === 'string' && x.server(server))
    return server === wanted.server
  if (wanted.power !== undefined && typeof a.mode === 'number')
    return a.mode === wanted.power
}

export function rememberIntent(x: Context, pick: Pick, m: Memory) {
  if (pick.distinctMode) m.distinctMode = pick.distinctMode
  else if (m.distinctMode && x.v.phase === 'action') delete m.distinctMode
  const source = pick.action.card
  const install = pick.installChoice
  const server = install?.server ?? pick.breachServer ?? pick.coverage?.server
  if (source && (pick.tutor || server || install) && (pick.action.kind === 'play' || pick.action.kind === 'ability')) {
    m.intent = { source, title: pick.tutor, server, ...(install && { install }) }
  } else if (m.intent && (x.v.phase === 'action' || x.v.run ||
      currentIntent(x) && (!m.intent.install || installAnswer(x, pick.action) !== undefined))) {
    delete m.intent
  }
}
