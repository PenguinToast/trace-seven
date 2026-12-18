/** Runner trash batches at success, at run end and from a main action.
 * Legal Open prefixes. Without --verify, output is private referee JSONL.
 */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const hostile = 'hostile_architecture', yakov = 'yakov_erikovich_avdakov', asset = 'regolith_mining_license'
const fire = 'light_the_fire', chain = 'chain_reaction', charm = 'charm_offensive'
const badge = 'solidarity_badge', band = 'cacophony'
const corp: Deck = {
  name: 'Runner trash', format: 'open', side: 'corp', identity: 'epiphany_analytica_nations_undivided',
  cards: {
    freedom_of_information: 3, tomorrows_headline: 1, send_a_message: 3, superconducting_hub: 3,
    palisade: 3, spin_doctor: 3, regolith_mining_license: 3, hedge_fund: 3, predictive_planogram: 3,
    whitespace: 3, ping: 3, tithe: 3, chekist_scion: 3, hostile_architecture: 3,
    yakov_erikovich_avdakov: 3, touch_ups: 3,
  },
}
const runner: Deck = {
  name: 'Trash batch', format: 'open', side: 'runner', identity: 'rene_loup_arcemont_party_animal',
  cards: Object.fromEntries([fire, chain, charm, badge, band, 'abaasy', 'amanuensis', 'boi_tata', 'buzzsaw',
    'carnivore', 'chisel', 'cleaver', 'demolisher', 'steelskin_scarring', 'begemot'].map(id => [id, 3])),
}
const seed = 'trash-batch-230'

type Case = { effect: 'fire' | 'lethal' | 'blank' | 'chain' | 'facedown' | 'charm', last: boolean }
const setups = {
  // Hostile is active in another server, or blank while trashing itself.
  fire: { index: 699, corp: ['hedge_fund', hostile, asset], runner: [fire, badge, 'activate'], limit: 40 },
  lethal: { index: 699, corp: ['hedge_fund', hostile, asset], runner: [fire, badge, band, 'activate'], limit: 44 },
  blank: { index: 699, corp: ['hedge_fund', hostile, asset], runner: [fire, badge, band, 'activate'], limit: 43 },
  // The same removed upgrade sees both targets, including itself.
  chain: { index: 362, corp: ['hedge_fund', hostile, yakov], runner: ['hq', 'rd', 'archives', chain], limit: 65 },
  facedown: { index: 362, corp: ['hedge_fund', hostile, yakov], runner: ['hq', 'rd', 'archives', chain], limit: 63 },
  // Discard a second copy. The successful Archives run leads to a damage interrupt.
  charm: { index: 136, corp: [hostile, 'credit', 'draw'], runner: [charm], limit: 37 },
}
const cases = (Object.keys(setups) as Case['effect'][]).flatMap(effect => [false, true].map(last => ({ effect, last })))

export function probe({ effect, last }: Case) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid trash batch registrations')
  const plan = setups[effect]
  const spec = { seed, index: plan.index, limit: plan.limit, mode: 'policy' as const, tensors: true,
    liveIce: true, subroutines: true, captions: true, runHistory: true, accessLinks: true, currentLinks: true }
  let c = 0, r = 0
  const rows = Array.from(trace([corp, runner], spec, ({ phase, side, actions, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const purpose = actions[0].pickPurpose
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      const id = side === 'corp' ? plan.corp[c++] : plan.runner[r++]
      if (id === 'activate') return actions.findIndex(a => a.kind === 'ability' && a.id === fire)
      if (id === 'credit' || id === 'draw') return find(id)
      if (['hq', 'rd', 'archives'].includes(id)) return actions.findIndex(a => a.kind === 'run' && a.server === id)
      return actions.findIndex(a => a.kind === 'play' && a.id === id && (!a.server || a.server === (id === yakov ? 'remote1' : 'new')))
    }
    if (phase === 'access') return actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    if (phase === 'choice') {
      if (purpose === 'order') return last ? actions.length - 1 : 0
      if (purpose === 'discard') return actions.findIndex(a => a.id === hostile)
      if (focus?.id === 'steelskin_scarring') return actions.findIndex(a => a.answer === last)
      if (purpose === 'trash' || purpose === 'access' || focus?.id === charm) return 0
      if (purpose === 'run') return actions.findIndex(a => a.mode === (effect === 'blank' ? 'remote1' : 'remote2'))
      return actions.findIndex(a => a.mode === 'decline')
    }
    const rez = actions.findIndex(a => a.kind === 'rez' && (a.id === yakov || (effect !== 'facedown' && a.id === hostile)))
    return rez >= 0 ? rez : find('continue')
  }))
  const end = rows.at(-1), lastStep = rows.at(-2)
  if (end?.type !== 'end' || (effect === 'lethal' ? end.winner !== 'corp' :
      lastStep?.type !== 'step' || lastStep.phase !== 'response' || lastStep.side !== 'runner' || lastStep.view.run))
    throw Error('Expected flatline or post-effect priority for ' + effect)
  return rows
}

export const check = reactionCases(cases, probe, true)
if (import.meta.main) runCases(check)
