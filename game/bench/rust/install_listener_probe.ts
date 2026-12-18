/** First Runner turn under manual timing. Keep the same opening grip
 * when changing reaction order, targets or optional payouts. */
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const az = 'az_mccaffrey_mechanical_prodigy'
const hiram = 'hiram_0mission_svensson_shadow_of_the_past'
const topan = 'topan_ormas_leader'
const seed = 'install-listeners'
const fixtures = {
  discount: { index: 101, identity: az, play: ['cybertrooper_talut', 'cezve', 'revolver'] },
  groove: { index: 465, identity: hiram, play: ['in_the_groove', 'environmental_testing', 'simulchip', 'propeller'] },
  lily: { index: 6, identity: hiram, play: ['lilypad', 'propeller'] },
  companion: { index: 22, identity: topan, play: ['keiko', 'fencer_fueno'] },
  host: { index: 21, identity: topan, play: ['bling', 'leech'] },
  sabotage: { index: 279, identity: topan, play: ['avgustina_ivanovskaya', 'cookbook', 'leech', 'fermenter'] },
  counters: { index: 19, identity: topan, play: ['the_nihilist', 'cookbook', 'leech'] },
} as const
type Name = keyof typeof fixtures
type Plan = { name: Name; reverse?: boolean }

// Complete the Open lists with in-faction cards. The indices above put every
// scripted card in the opening grip without mulligans or referee edits.
const filler = {
  [az]: ['afterimage', 'always_have_a_backup_plan', 'baker', 'blueberry_diesel', 'boomerang',
    'borrowed_goods', 'bravado', 'bukhgalter', 'carmen', 'carpe_diem', 'cats_cradle', 'clean_getaway'],
  [hiram]: ['aircheck', 'aniccam', 'azimat', 'beta_build', 'burner', 'cataloguer', 'chromatophores',
    'coalescence', 'conduit', 'cordyceps', 'creative_commission', 'echelon', 'euler'],
  [topan]: ['abaasy', 'amanuensis', 'audrey_v2', 'banner', 'begemot', 'boi_tata', 'botulus',
    'buzzsaw', 'carnivore', 'chain_reaction', 'chisel', 'cleaver', 'demolisher'],
}
function pair(name: Name): [Deck, Deck] {
  const { identity, play } = fixtures[name]
  const corp: Deck = { ...decks.built, format: 'open' }
  const runner: Deck = {
    name: 'Install listeners', identity, side: 'runner', format: 'open',
    cards: Object.fromEntries([...play, ...filler[identity]].slice(0, 15).map(id => [id, 3])),
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid install registrations for ' + name)
  return [corp, runner]
}

export const plans = (Object.keys(fixtures) as Name[]).flatMap<Plan>(name =>
  name === 'companion' ? [{ name }] : [{ name }, { name, reverse: true }])

export function probe({ name, reverse = false }: Plan) {
  const { index, play } = fixtures[name], lists = pair(name)
  const spec = { seed, index, mode: 'policy' as const }
  const todo = [...play], picks: number[] = []
  const game = trace(lists, { ...spec, limit: 50 }, ({ phase, side, actions, focus }) => {
    const find = (kind: string, id?: string) => actions.findIndex(a => a.kind === kind && (!id || a.id === id))
    const purpose = actions[0].pickPurpose
    let i = 0
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action' && side === 'corp') i = find('credit')
    else if (phase === 'action') {
      const next = todo.shift()
      if (!next) throw Error('Missing Runner action in ' + name)
      // Topan makes Leech free, so Bling can host even though the card has a printed cost.
      i = next === 'leech' && (name === 'host' || name === 'counters')
        ? find('ability', topan) : find('play', next)
    } else if (phase !== 'choice') i = find('continue')
    else if (purpose === 'order' && actions[0].trigger === 'install') i = reverse ? actions.length - 1 : 0
    else if (purpose === 'install' && focus?.id === topan) i = actions.findIndex(a => a.id === 'leech')
    else if (purpose === 'discard' && side === 'corp') i = 0
    else if (purpose === 'replace') i = actions.findIndex(a => a.mode === 'decline')
    else if (purpose === 'trash' && side === 'corp') {
      // Sabotage interrupts the Runner's listener queue. Exercise both HQ and R&D.
      i = reverse ? actions.findIndex(a => a.mode === 'decline') : 0
    } else if (focus?.id === 'in_the_groove')
      i = actions.findIndex(a => a.mode === (reverse ? 'draw-1-card' : 'gain-1-credit'))
    else if (actions[0].answer !== undefined) i = actions.findIndex(a => a.answer === !reverse)
    else throw Error('Unexpected install choice in ' + name)
    picks.push(i)
    return i
  })
  for (const r of game) {
    if (r.type !== 'step' || r.phase !== 'response' || todo.length) continue
    // Include the return to priority after all interrupted choices and record
    // the final transition on the same registered deal with compact-7 tensors.
    let j = 0
    return Array.from(trace(lists, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[j++]))
  }
  throw Error('No priority after ' + name)
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
