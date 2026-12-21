import type { Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import { add, fixture, install, start } from '../rulings/corpRulingsHelpers.ts'

export function breach(rig: string[], pile: string[], setup?: (g: Match) => void, event?: string) {
  const g = fixture(true)
  g.upgradeMenu('archives', 0, 'test')
  g.active = 'runner'
  const tools = rig.map(id => install(g, id))
  const cards = pile.map(id => add(g, id, 'discard'))
  setup?.(g)
  const script = event && add(g, event)
  start(g)
  const attack = g.project('runner').actions.find(a => script
    ? a.kind === 'play' && a.card === script.uid
    : a.kind === 'run' && a.server === 'archives')!
  g.apply('runner', attack.key)
  for (let n = 0; n < 20; n++) {
    const seat = g.actingSeat
    const actions = g.project(seat).actions
    if (seat === 'runner' && actions.some(a => a.pickPurpose === 'access')) break
    const lock = g.project(seat).focus?.id === 'wendigo' && actions.find(a => a.card === tools[0].uid)
    const pass = (lock || actions.find(a => a.kind === 'continue')) ?? actions.find(a => a.answer === false)
    if (!pass) throw Error('Unexpected breach prompt: ' + actions.map(a => a.label))
    g.apply(seat, pass.key)
  }
  const access = (target: Piece) => {
    const a = g.project('runner').actions.find(a => a.pickPurpose === 'access' && a.card === target.uid)
    if (!a) throw Error('No order choice for ' + target.id)
    return a
  }
  const pick = (target: Piece, source?: Piece) => ({ key: access(target).key, ...(source && { source: source.uid }) })
  return { g, tools, cards, access, pick, run: g.run! }
}
