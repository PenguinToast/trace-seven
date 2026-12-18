/**
 * Legal Open turn-end windows. Stop at the next Corp start or at the
 * immediate Jeitinho win. Default stdout is private referee JSONL.
 *
 * node --experimental-strip-types bench/rust/turn_end_probe.ts [--case N] [--verify EXE]
 * Cases are zero-based. A matched prefix is distinct from a completed game.
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { probe as score } from './score_probe.ts'
import { validate, decks as starter, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const lat = 'lat_ethical_freelancer', hoshiko = 'hoshiko_shiro_untold_protagonist', act = 'the_class_act'
const poemu = 'paladin_poemu', maemi = 'mystic_maemi', fueno = 'fencer_fueno', taka = 'trickster_taka'
const steel = 'steelskin_scarring', reality = 'nbn_reality_plus', corridor = 'supercorridor', weapon = 'jeitinho'
const gamble = 'sure_gamble', tier = 'tiered_subscription'

const centrals = [weapon, 'rd', 'hq', 'archives']
const deals = {
  unequal: { index: 10, identity: lat, runner: [gamble, 'telework_contract', 'simulchip', act] },
  equal: { index: 10, identity: lat, runner: [act], corp: [tier, tier] },
  miss: { index: 10, identity: lat, runner: [act] },
  triple: { index: 96, identity: lat, runner: [gamble, corridor, 'propeller', act] },
  flip: { index: 7, identity: hoshiko, runner: [act, 'rd'] },
  upkeep: { index: 13, identity: hoshiko, runner: [poemu, fueno, taka], late: [act] },
  scarring: { index: 354, identity: hoshiko, runner: [maemi, 'bling'], late: [act, 'hq', 'hq'] },
  bling: { index: 734, identity: hoshiko, runner: [poemu], late: ['bling', 'gachapon'], slot: 'gachapon' },
  win: { index: 1358, identity: hoshiko, runner: [...centrals, ...centrals, ...centrals], slot: weapon },
  income: { index: 4, identity: hoshiko, runner: [corridor, 'rd'], slot: corridor,
    corp: ['spin_doctor', 'superconducting_hub', 'regolith_mining_license'] },
  tagged: { index: 3, identity: hoshiko, runner: ['amanuensis', taka], slot: corridor },
}

type Plan = {
  name: keyof typeof deals
  turn: number
  order: number[]
  accept?: string[]
  trash?: string
  reward?: 'gain' | 'draw'
}

export function* plans(): Generator<Plan> {
  // Resolve Lat both before and after The Class Act changes grip size.
  for (const accept of [[lat], []]) yield { name: 'unequal', turn: 1, order: [1], accept }
  yield { name: 'unequal', turn: 1, order: [0] }
  for (const accept of [[lat], []]) yield { name: 'equal', turn: 1, order: [0], accept }
  yield { name: 'equal', turn: 1, order: [1] }
  yield { name: 'miss', turn: 1, order: [1] }
  for (const i of [0, 1]) {
    yield { name: 'flip', turn: 1, order: [i] }
    yield { name: 'triple', turn: 1, order: [2, i], accept: [lat] }
    yield { name: 'upkeep', turn: 4, order: [1, 0, i], trash: i ? act : fueno }
    yield { name: 'scarring', turn: 4, order: [1, 1, 0], accept: i ? [maemi, steel] : [maemi] }
    yield { name: 'upkeep', turn: 4, order: [3, 1, 0, i], trash: poemu, reward: i ? 'draw' : 'gain', accept: [taka, fueno] }
    yield { name: 'win', turn: 3, order: [i], accept: [weapon] }
  }
  for (const i of [0, 1]) {
    yield { name: 'income', turn: 1, order: [i], accept: [corridor] }
    yield { name: 'tagged', turn: 4, order: [i], accept: [taka] }
    yield { name: 'tagged', turn: 5, order: [2 * i, i], accept: [taka] }
  }
  for (const order of [[1], [2, 1]]) yield { name: 'bling', turn: 4, order, accept: ['bling'], trash: 'bling' }
}

function decks(plan: Plan): [Deck, Deck] {
  const deal = deals[plan.name]
  const corp: Deck = {
    name: 'End of turn', format: 'open', side: 'corp', identity: plan.reward ? reality : 'epiphany_analytica_nations_undivided',
    cards: {
      freedom_of_information: 3, tomorrows_headline: 1, send_a_message: 3, superconducting_hub: 3,
      front_company: 3, tiered_subscription: 3, sync_rerouting: 3, tributary: 3, palisade: 3, spin_doctor: 3,
      regolith_mining_license: 3, hedge_fund: 3, predictive_planogram: 3, whitespace: 3, ping: 3, tithe: 3,
    },
  }
  const designs = deal.identity === lat ? [
    act, 'hippocampic_mechanocytes', gamble, corridor, 'stoneship_chart_room', 'self_modifying_code', 'azimat',
    'telework_contract', 'propeller', 'airbladex_jsrf_ed', 'simulchip', 'cataloguer', 'pretty_mary_da_silva',
    'creative_commission', 'coalescence',
  ] : [
    'slot' in deal ? deal.slot : act, poemu, maemi, fueno, taka, steel, gamble, 'bling', 'amanuensis', 'marrow',
    'ghosttongue', 'fermenter', 'leech', 'devil_charm', 'lampades',
  ]
  const runner: Deck = {
    name: 'Upkeep', format: 'open', side: 'runner', identity: deal.identity,
    cards: Object.fromEntries(designs.map(id => [id, 3])),
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid turn-end registrations')
  return [corp, runner]
}

export function probe(plan: Plan) {
  const deal = deals[plan.name], pair = decks(plan)
  const spec = { seed: 'e80turn', index: deal.index, mode: 'policy' as const, limit: 220 }
  const corp = 'corp' in deal ? deal.corp : []
  const picks: number[] = []
  let c = 0, r = 0, late = 0, order = 0
  // Follow the selected branch to its own stopping point before encoding.
  // Pending sources can disappear and optional questions can become live.
  const game = trace(pair, spec, ({ actions, focus, phase, side, turn }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    let pick: number
    if (actions.length === 1) pick = 0
    else if (phase === 'mulligan') pick = find('keep')
    else if (phase === 'action') {
      const next = side === 'corp' ? corp[c++]
        : turn === plan.turn && 'late' in deal ? deal.late[late++] : deal.runner[r++]
      if (!next) pick = find('credit')
      else if (['rd', 'hq', 'archives'].includes(next)) pick = actions.findIndex(a => a.kind === 'run' && a.server === next)
      else pick = actions.findIndex(a => a.kind === 'play' && a.id === next && (side === 'runner' || a.server === 'new'))
    } else if (phase === 'choice') {
      const first = actions[0]
      if (turn === plan.turn && first.trigger === 'turnEnd' && first.pickPurpose === 'order') pick = plan.order[order++]
      else if (focus?.id === reality) pick = actions.findIndex(a => a.mode === plan.reward)
      // Leave all three credits on Poemu so its upkeep competes with Bling.
      else if (focus?.id === poemu && typeof first.mode === 'number') pick = actions.findIndex(a => a.mode === 0)
      else if (focus?.id === poemu) pick = actions.findIndex(a => a.id === plan.trash)
      else if (first.answer !== undefined) pick = actions.findIndex(a => a.answer === !!(focus?.id && plan.accept?.includes(focus.id)))
      else if (first.pickPurpose === 'order' || first.pickPurpose === 'discard') pick = 0
      else pick = actions.findIndex(a => a.mode === 'decline')
    } else if (phase === 'access') pick = actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    else pick = find('continue')
    picks.push(pick)
    return pick
  })
  for (const row of game) {
    const win = row.type === 'end' && row.winner === 'runner' && row.winCondition === weapon
    const next = row.type === 'step' && row.side === 'corp' && row.phase === 'start-window' && row.view.turn === plan.turn + 1
    if (!next && !win) continue
    if (win !== (plan.name === 'win') || order !== plan.order.length) throw Error('Unexpected turn-end order or result')
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Turn end did not resolve')
}

const isaac = 'isaac_liberdade', vovo = 'vovo_ozetti', lab = 'lightning_laboratory'
const lycian = 'lycian_multi_munition', untaian = 'pt_untaian_lifes_building_blocks', restoring = 'jinteki_restoring_humanity'
function board(identity: string): [Deck, Deck] {
  const corp: Deck = { name: 'End of turn', identity, side: 'corp', format: 'open', cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    [vovo]: 3, [isaac]: 3, [lycian]: 1, dr_vientiane_keeling: 2, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
    napd_cordon: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
  } }
  const runner = { ...starter.docklands, format: 'open' as const }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid end-of-turn registrations for ' + identity)
  return [corp, runner]
}

// These turns have no hidden setup. Untaian installs an agenda and two
// upgrades. Restoring draws past hand size, then rezzes Lycian on HQ.
const extra = [
  { id: 'embedded_reporting' }, { id: 'off_the_books' }, { id: 'project_ingatan' },
  { id: 'sericulture_expansion' }, { id: lab, limit: 83 },
  { id: untaian, limit: 45, deal: 201 }, { id: restoring, limit: 48, deal: 4 },
]
function corpEnd({ id, limit, deal }: typeof extra[number]) {
  let lists: [Deck, Deck], seed: string, index: number
  const choices: number[] = []
  if (deal !== undefined) {
    lists = board(id)
    seed = 'finish-turn'
    index = deal
  } else {
    // Reuse the legal overadvancement lines and Laboratory's run, then
    // continue Laboratory to the derez at the end of the Runner turn.
    const { rows, blocked } = score(id)
    const game = rows[0]
    if (blocked || game?.type !== 'game' || !game.seed.endsWith('/' + game.index))
      throw Error('Missing turn-end payout for ' + id)
    lists = [game.corp, game.runner]
    index = game.index
    seed = game.seed.slice(0, game.seed.lastIndexOf('/'))
    for (const row of rows) if (row.type === 'step') choices.push(row.choice)
  }
  const corp = id === untaian ? [vovo, isaac, 'send_a_message'] : [lycian, 'draw']
  let c = 0, r = 0, i = 0
  const rows = Array.from(trace(lists, { seed, index, mode: 'policy', limit: limit ?? choices.length,
    tensors: true, liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true },
  ({ actions, side, phase }) => {
    if (i < choices.length) return choices[i++]
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      const play = side === 'corp' ? corp[c++] : undefined
      if (play === 'draw') return find('draw')
      if (play) return actions.findIndex(a => a.kind === 'play' && a.id === play &&
        a.server === (play === vovo ? 'rd' : play === 'send_a_message' ? 'new' : 'hq'))
      if (side === 'runner' && id === restoring && r++ === 0)
        return actions.findIndex(a => a.kind === 'run' && a.server === 'hq')
      return find('credit')
    }
    if (phase === 'choice') {
      const decline = actions.findIndex(a => a.mode === 'decline')
      return decline >= 0 ? decline : 0
    }
    if (phase === 'access') return actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    return find('rez') >= 0 ? find('rez') : find('continue')
  }))
  if (limit) {
    const last = rows.at(-2)!
    if (last.type !== 'step' || last.phase !== 'start-window' || last.side !== 'corp')
      throw Error('Missing next Corp boundary for ' + id)
  }
  return rows
}

export const check = reactionCases([...plans(), ...extra], p => 'id' in p ? corpEnd(p) : probe(p), true)
if (import.meta.main) runCases(check)
