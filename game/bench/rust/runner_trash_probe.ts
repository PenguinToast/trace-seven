/** Runner instructions outside access can suspend both run and turn effects.
 * Exercise the Corp's choice of a card without transferring trash attribution. */
import { canPair } from '../../lists.ts'
import { validate, type Deck } from '../../catalog.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const badge = 'solidarity_badge', band = 'cacophony', gate = 'stargate', nihil = 'the_nihilist'
const challenge = 'climactic_showdown', hostile = 'hostile_architecture', yakov = 'yakov_erikovich_avdakov'
const agendas = { send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3 }
const epiphany: Deck = {
  name: 'Deck trash', format: 'open', side: 'corp', identity: 'epiphany_analytica_nations_undivided',
  cards: {
    ...agendas, nanoetching_matrix: 3, calvin_b4l3y: 3, csr_campaign: 3, palisade: 3,
    public_access_plaza: 3, tithe: 3, whitespace: 3, regolith_mining_license: 3,
    spin_doctor: 3, b_1001: 3, napd_cordon: 3, petty_cash: 2,
  },
}
const ob: Deck = {
  name: 'Trash ice', format: 'open', side: 'corp', identity: 'ob_superheavy_logistics_extract_export_excel',
  cards: {
    ...agendas, svyatogor_excavator: 3, [hostile]: 3, working_prototype: 3, [yakov]: 3,
    public_access_plaza: 3, stavka: 3, hedge_fund: 3, palisade: 3, petty_cash: 3,
    regolith_mining_license: 3, tithe: 3, whitespace: 3,
  },
}
const runner: Deck = {
  name: 'First trash', format: 'open', side: 'runner', identity: 'esa_afontov_eco_insurrectionist',
  cards: Object.fromEntries([gate, badge, band, challenge, nihil, 'leech', 'sure_gamble', 'demolisher',
    'fermenter', 'carnivore', 'chisel', 'botulus', 'cleaver', 'buzzsaw', 'wildcat_strike'].map(id => [id, 3])),
}

// The R&D cases hit the same printed trash effect faceup and facedown.
// In the final two cases the Runner has three cards or only one at turn start.
const setups = {
  gate: { index: 65, limit: 71, plays: [gate, 'ability'], installs: [] },
  nihilist: { index: 6607, limit: 100, plays: [nihil, 'leech'], installs: [] },
  rezzed: { index: 1649, limit: 104, plays: ['run', challenge], installs: ['whitespace', yakov] },
  damage: { index: 3176, limit: 59, plays: [challenge], installs: ['whitespace', hostile] },
  lethal: { index: 3176, limit: 59, plays: [challenge], installs: ['whitespace', hostile] },
}
type Plan = { effect: keyof typeof setups, first: number }
const plans: Plan[] = []
for (const effect of ['gate', 'nihilist', 'rezzed', 'damage', 'lethal'] as const)
  for (const first of effect === 'damage' ? [0] : [0, 1]) plans.push({ effect, first })

function probe({ effect, first }: Plan) {
  const { index, limit, plays, installs } = setups[effect]
  const corp = installs.length ? ob : epiphany
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid Runner trash registrations')
  const actions = ['sure_gamble', ...(effect === 'damage' ? [] : [badge, band]), ...plays]
  let c = 0, r = 0, orders = 0
  const rows = Array.from(trace([corp, runner], {
    seed: 'runner-deck-trash', index, mode: 'policy', limit, tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, accessLinks: true, currentLinks: true,
  }, ({ phase, side, actions: menu }) => {
    const find = (kind: string) => menu.findIndex(a => a.kind === kind)
    if (menu.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      const id = side === 'corp' ? installs[c++] : actions[r++]
      if (!id) return find('credit')
      if (id === 'ability') return menu.findIndex(a => a.kind === 'ability' && a.id === gate)
      if (id === 'run') return menu.findIndex(a => a.kind === 'run' && a.server === 'hq')
      return menu.findIndex(a => a.kind === 'play' && a.id === id &&
        (!a.server || a.server === (id === hostile ? 'new' : 'hq')))
    }
    if (phase === 'choice') {
      if (menu[0].trigger === 'trash') {
        const pair = side === 'runner' ? [badge, band] : ['nanoetching_matrix', epiphany.identity]
        if (menu.length !== 2 || menu.some((a, i) => a.id !== pair[i])) throw Error('Unexpected trash order')
        orders++
        return first
      }
      const yes = menu.findIndex(a => a.answer === true)
      return yes < 0 ? 0 : yes
    }
    const rez = find('rez')
    return rez < 0 ? find('continue') : rez
  }))
  const end = rows.at(-1), last = rows.at(-2)
  if (orders !== (corp === epiphany ? 2 : effect === 'damage' ? 0 : 1) || end?.type !== 'end' ||
      (effect === 'lethal' ? end.winner !== 'corp' : last?.type !== 'step' || last.phase !== 'response' ||
        last.side !== 'runner' || last.view.run)) throw Error('Missing trash continuation for ' + effect)
  return rows
}

export const check = reactionCases(plans, probe, true)
if (import.meta.main) runCases(check)
