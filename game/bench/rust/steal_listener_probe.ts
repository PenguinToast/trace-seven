/** Legal first-turn breaches, through the response after stealing the last agenda. */
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const daeg = 'daeg_first_net_cat', fencer = 'fencer_fueno', pantograph = 'pantograph'
const office = 'offworld_office', hub = 'superconducting_hub', seed = 'steal-listeners'
const corp: Deck = { ...decks.built, format: 'open' }
function runner(identity: string, ids: string[]): Deck {
  return { name: 'Steal listeners', side: 'runner', format: 'open', identity,
    cards: Object.fromEntries(ids.map(id => [id, 3])) }
}
const anarch = runner('topan_ormas_leader', [
  'cacophony', daeg, 'mystic_maemi', 'trickster_taka', 'paladin_poemu',
  'abaasy', 'amanuensis', 'audrey_v2', 'banner', 'begemot', 'boi_tata', 'botulus', 'buzzsaw', 'carnivore', 'cleaver',
])
const shaper = runner('lat_ethical_freelancer', [
  'nanuq', fencer, daeg, pantograph, 'propeller',
  'aircheck', 'aniccam', 'azimat', 'beta_build', 'burner', 'cataloguer', 'chromatophores',
  'coalescence', 'conduit', 'cordyceps',
])
const fixtures = {
  first: { index: 7, deck: anarch, plays: ['cacophony', daeg] },
  income: { index: 388, deck: anarch, plays: ['mystic_maemi', 'trickster_taka', 'paladin_poemu'] },
  remove: { index: 0, deck: shaper, plays: ['nanuq', fencer, daeg] },
  install: { index: 2238, deck: shaper, plays: [pantograph, daeg, 'credit'] },
} as const
type Name = keyof typeof fixtures
type Plan = { name: Name; reverse: boolean; target?: 'propeller' | 'nanuq' }
export const plans: Plan[] = []
for (const reverse of [false, true]) {
  for (const name of ['first', 'income', 'remove'] as const) plans.push({ name, reverse })
  plans.push({ name: 'install', reverse, target: 'propeller' })
}
// An existing Nanuq leaves on a steal. One installed during that same
// window must stay, since the list of listeners has already been matched.
plans.push({ name: 'install', reverse: false, target: 'nanuq' })

export function probe({ name, reverse, target }: Plan) {
  const { index, deck, plays } = fixtures[name]
  if (!canPair(corp, deck) || validate(corp).length || validate(deck).length)
    throw Error('Invalid steal listener registration for ' + name)
  const pair: [Deck, Deck] = [corp, deck], picks: number[] = [], todo = [...plays]
  const agendas = name === 'first' ? [office, hub] : [office]
  const runs = agendas.length, spec = { seed, index, mode: 'policy' as const }
  let stolen = 0
  const game = trace(pair, { ...spec, limit: 80 }, ({ side, phase, focus, actions }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    let i = 0
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action' && side === 'corp')
      i = agendas.length ? find('play', agendas.shift(), 'new') : find('credit')
    else if (phase === 'action') {
      const next = todo.shift()
      i = !next ? find('run', undefined, 'remote' + (stolen + 1))
        : next === 'credit' ? find('credit') : find('play', next)
    } else if (phase === 'access') i = actions.findIndex(a => a.access === 'steal')
    else if (phase !== 'choice') i = find('continue')
    else if (actions[0].trigger === 'steal') i = reverse ? actions.length - 1 : 0
    else if (focus?.id === daeg) i = actions.findIndex(a => a.id === 'cacophony' || a.id === 'propeller')
    else if (focus?.id === pantograph && target) i = actions.findIndex(a => a.id === target)
    else throw Error('Unexpected steal choice in ' + name)
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (row.type !== 'step') continue
    if (row.actions[row.choice].access === 'steal') stolen++
    if (row.phase !== 'response' || row.view.run || stolen !== runs) continue
    let j = 0
    const rows = Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[j++]))
    // Check coverage after play. A passing replay that skipped the intended
    // listener would otherwise count as a useful case.
    if (rows[0].type === 'game' && rows[0].listeners) {
      for (const id of plays)
        if (id !== 'credit' && !rows.some(r => r.type !== 'game' && r.listeners?.includes('fire:steal:' + id)))
          throw Error('Missing steal listener ' + id)
    }
    return rows
  }
  throw Error('Missing completed steal in ' + name)
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
