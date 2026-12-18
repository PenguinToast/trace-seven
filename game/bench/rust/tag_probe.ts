/**
 * Manual tag and removal packets. Each setup uses a legal shuffled opening.
 * node --experimental-strip-types --import ./bench/rust/listener_preload.ts bench/rust/tag_probe.ts --listeners --verify EXE
 */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const reality = 'nbn_reality_plus', synapse = 'synapse_global_faster_than_thought'
const seb = 'sebastiao_souza_pessoa_activist_organizer', event = 'privileged_access'
const draw = 'amanuensis', gain = 'valentina_ferreira_carvalho', connection = 'friend_of_a_friend'
const seed = 'tag-window'
function pair(identity: string): [Deck, Deck] {
  const corp: Deck = {
    name: 'Tag study', format: 'open', side: 'corp', identity,
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      flyswatter: 3, hedge_fund: 3, csr_campaign: 3, palisade: 3, lamplighter: 3, tithe: 3, whitespace: 3,
      regolith_mining_license: 3, mahkota_langit_grid: 3, b_1001: 3, napd_cordon: 3, petty_cash: 2,
    },
  }
  const runner: Deck = {
    name: 'Tag study', format: 'open', side: 'runner', identity: seb,
    cards: Object.fromEntries([draw, gain, connection, event, 'abaasy', 'arruaceiras_crew', 'audrey_v2', 'banner',
      'begemot', 'bling', 'boi_tata', 'botulus', 'buzzsaw', 'cacophony', 'fermenter'].map(id => [id, 3])),
  }
  const errors = [...validate(corp), ...validate(runner)]
  if (!canPair(corp, runner) || errors.length) throw Error('Invalid tag registrations: ' + errors.join(', '))
  return [corp, runner]
}

type Plan = { identity: string; eventFirst?: boolean; gainFirst?: boolean; decline?: boolean; corp?: boolean }
export const plans: Plan[] = [
  { identity: reality }, { identity: reality, eventFirst: true, gainFirst: true, decline: true },
  { identity: synapse }, { identity: synapse, eventFirst: true, gainFirst: true, decline: true },
  { identity: synapse, corp: true },
]

export function probe(plan: Plan) {
  const decks = pair(plan.identity)
  const spec = { seed, index: 71, mode: 'policy' as const, limit: 110 }
  const picks: number[] = []
  let clicks = 0, corpClicks = 0, removed = false
  const game = trace(decks, spec, ({ actions, side, phase, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const purpose = actions[0].pickPurpose
    let i = -1
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action') {
      if (side === 'runner') {
        const next = [draw, gain, event, 'credit', 'remove-tag'][clicks++]
        if (next === 'remove-tag') removed = true
        if (next === 'remove-tag' && !plan.decline) i = actions.findIndex(a => a.abilityMode === 'remove-tag')
        else i = next === 'credit' || next === 'remove-tag' ? find(next) : actions.findIndex(a => a.kind === 'play' && a.id === next)
      } else if (corpClicks++ === 3 && plan.corp) {
        i = actions.findIndex(a => a.kind === 'ability' && a.id === synapse)
        removed = true
      } else i = find('credit')
    } else if (phase === 'choice') {
      if (purpose === 'order') {
        const first = actions[0].trigger === 'tag' ? (plan.eventFirst ? event : seb) : (plan.gainFirst ? gain : draw)
        i = actions.findIndex(a => a.id === first)
      } else if (purpose === 'discard') i = actions.length - 1
      else if (focus?.id === reality) i = actions.findIndex(a => a.mode === (plan.decline ? 'draw' : 'gain'))
      else if (focus?.id === draw) i = actions.findIndex(a => a.answer === !plan.decline)
      else if (purpose === 'install' && focus?.id === synapse && !plan.decline)
        i = actions.findIndex(a => a.id === 'regolith_mining_license' || a.server === 'new')
      else if (purpose === 'install' && !plan.decline) i = actions.findIndex(a => a.id === connection)
      else i = actions.findIndex(a => a.mode === 'decline')
    } else i = find('continue')
    if (i === -1) throw Error('No choice ' + JSON.stringify({ phase, focus, clicks, actions }))
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (!removed || row.type !== 'step' || row.phase !== 'response') continue
    let i = 0
    return Array.from(trace(decks, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No response after removing a tag')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
