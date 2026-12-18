/** Corp receipts and the hand-size discard boundary. Fixed legal Open deals. */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const weyland = 'weyland_consortium_built_to_last', zwicky = 'the_zwicky_group_invisible_hands'
const zone = 'sacrifice_zone_expansion', mail = 'greenmail', plutus = 'plutus', biawak = 'biawak'
const isaac = 'isaac_liberdade', wall = 'palisade'
const discarder = 'magdalene_keino_chemutai_cryptarchitect'
const seed = 'corp-receipts'
const copies = (ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
function pair(identity: string, grid: boolean): [Deck, Deck] {
  const corp: Deck = { name: 'Receipts', side: 'corp', format: 'open', identity,
    cards: copies([zone, mail, 'send_a_message', 'superconducting_hub', plutus, biawak, 'hedge_fund',
      'palisade', 'whitespace', 'petty_cash', 'tithe', 'regolith_mining_license', 'napd_cordon', 'mahkota_langit_grid',
      grid ? isaac : 'lamplighter', 'b_1001']) }
  const runner: Deck = { name: 'Discard', side: 'runner', format: 'open', identity: discarder,
    cards: copies(['aircheck', 'azimat', 'beta_build', 'propeller', 'pantograph', 'nanuq', 'coalescence',
      'conduit', 'cordyceps', 'creative_commission', 'word_on_the_street', 'sure_gamble', 'mantle', 'simulchip', 'mayfly']) }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid Corp reaction registrations')
  return [corp, runner]
}

// Both first-advance orders, and a Zwicky draw inside the same payout.
// A second advance on the same turn must not earn another bonus.
const plans = [
  { identity: weyland, deal: 4, target: zone },
  { identity: weyland, deal: 4, target: zone, reverse: true },
  { identity: zwicky, deal: 4, target: zone },
  // The Runner discards two cards together and installs Mayfly. The Corp
  // then forfeits the previously scored Greenmail during a root or ice rez.
  { identity: zwicky, deal: 0, target: plutus },
  { identity: zwicky, deal: 161, target: biawak, decline: true },
  // Moving Isaac fires even on a server with no ice to advance.
  { identity: weyland, deal: 14, target: isaac, move: 'hq' },
  { identity: weyland, deal: 14, target: isaac, move: 'archives' },
]

function probe({ identity, deal, target, move, reverse, decline }: typeof plans[number]) {
  const lists = pair(identity, !!move), picks: number[] = []
  const spec = { seed, index: deal, mode: 'policy' as const }
  const corp = move ? [isaac, wall, 'credit'] :
    target === zone ? [zone, 'advance', 'advance'] : [mail, 'advance', 'advance', target]
  const runner = ['draw', 'draw', 'credit', 'credit']
  let scored = false, paid = false
  const game = trace(lists, { ...spec, limit: 100 }, ({ side, actions, phase, focus }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    let i = 0
    if (phase === 'mulligan') i = find('keep')
    else if (find('score', mail) >= 0) { scored = true; i = find('score', mail) }
    else if (find('rez', target) >= 0) i = find('rez', target)
    else if (phase === 'action' && actions.length > 1) {
      const step = side === 'corp' ? corp.shift() : runner.shift()
      if (step === 'draw' || step === 'credit' || step === 'advance') i = find(step)
      else if (step) i = find('play', step, step === biawak || step === wall ? 'hq' : step === isaac ? 'rd' : 'new')
      else if (side === 'runner') i = find('run', undefined, 'hq')
      else i = find('credit')
    } else if (phase === 'choice') {
      const purpose = actions[0].pickPurpose
      if (purpose === 'moveUpgrade') i = actions.findIndex(a => a.mode === move)
      else if (purpose === 'advance') i = find('select', wall)
      else if (purpose === 'order') i = reverse ? actions.length - 1 : 0
      else if (purpose === 'discard') i = Math.max(0, find('select', 'mayfly'))
      else if (focus?.id === discarder) i = find('select', 'mayfly')
      else if (find('select', mail) >= 0) { paid = true; i = find('select', mail) }
      else if (actions[0].answer !== undefined) i = actions.findIndex(a => a.answer === !(paid && decline))
    } else if (actions.length > 1) i = find('continue')
    if (i < 0) throw Error('Missing choice at ' + deal + '/' + picks.length + JSON.stringify(actions))
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (row.type !== 'step' || corp.length) continue
    if (move ? row.phase !== 'start-window' : target === zone ? row.phase !== 'response' :
      !scored || !paid || row.phase === 'choice') continue
    let j = 0
    return Array.from(trace(lists, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[j++]))
  }
  throw Error('Incomplete Corp reaction probe ' + deal)
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
