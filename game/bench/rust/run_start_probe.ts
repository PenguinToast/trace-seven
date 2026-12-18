/**
 * Legal Open run-start orders. Start at the opening shuffle and stop after
 * the first Runner priority decision on the tested run. The two Tributary
 * fixtures play through an earlier run to rez the ice on approach.
 *
 * node --experimental-strip-types bench/rust/run_start_probe.ts [--case N] [--verify EXE]
 * Cases are zero-based. Default stdout is private referee JSONL.
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const front = 'front_company', tier = 'tiered_subscription', sync = 'sync_rerouting', tributary = 'tributary'
const hustle = 'side_hustle', knick = 'knickknack_obrian', master = 'masterwork_v37', loop = 'prognostic_q_loop'
const act = 'the_class_act'
const corp: Deck = {
  name: 'Run start', format: 'open', side: 'corp', identity: 'epiphany_analytica_nations_undivided',
  cards: {
    freedom_of_information: 3, tomorrows_headline: 1, send_a_message: 3, superconducting_hub: 3,
    front_company: 3, tiered_subscription: 3, sync_rerouting: 3, tributary: 3, palisade: 3, spin_doctor: 3,
    regolith_mining_license: 3, hedge_fund: 3, predictive_planogram: 3, whitespace: 3, ping: 3, tithe: 3,
  },
}
const runner: Deck = {
  name: 'Turnover', format: 'open', side: 'runner', identity: 'zahya_sadeghi_versatile_smuggler',
  cards: {
    knickknack_obrian: 3, side_hustle: 3, sure_gamble: 3, window_of_opportunity: 3, steelskin_scarring: 3,
    masterwork_v37: 3, prognostic_q_loop: 3, marjanah: 3, carmen: 3, mutual_favor: 3, mayfly: 3,
    tread_lightly: 3, jailbreak: 3, overclock: 3, red_team: 3,
  },
}
const assets = [front, tier, sync]
const drawing: Deck = { ...runner, cards: Object.fromEntries(Object.entries(runner.cards)
  .map(([id, copies]) => [id === knick ? act : id, copies])) }
const deals = {
  remove: { index: 391, corp: assets, runner: [knick, hustle, 'credit', 'archives'] },
  copies: { index: 19, corp: [tier, tier, sync], runner: [knick, hustle, loop, 'hq'] },
  damage: { index: 483, corp: assets, runner: ['credit', 'credit', 'credit', 'archives'] },
  move: { index: 154, corp: [front, tributary, tier, 'credit', 'credit', sync],
    runner: ['credit', 'credit', 'credit', 'remote1', 'archives'], ice: 'remote1' },
  console: { index: 85, corp: assets, runner: ['sure_gamble', master, knick, 'archives'] },
  preview: { index: 179, corp: assets, runner: [hustle, loop, 'credit', 'archives'] },
  install: { index: 298, corp: assets, runner: [master, 'credit', 'credit', 'archives'] },
  derez: { index: 558, corp: [tributary, tier, 'credit', sync, 'credit', 'credit'],
    runner: ['credit', 'credit', 'credit', 'hq', hustle, 'window_of_opportunity'], ice: 'hq' },
  cash: { index: 341, corp: [tier, tier, ...Array<string>(7).fill('credit')],
    runner: [hustle, 'credit', 'credit', 'archives', act, 'archives', 'archives', 'archives', loop, 'archives'] },
}
type Plan = {
  name: keyof typeof deals
  corp: number[]
  runner?: number[]
  trash?: string
  install?: boolean
  preview?: boolean
  pay?: boolean
  draw?: boolean
  move?: boolean
}

export function* plans(): Generator<Plan> {
  // Select among the surviving triggers at each prompt. The last resolves
  // automatically. Cover every three- and four-way order on the same deals.
  for (const a of [0, 1, 2]) for (const b of [0, 1]) {
    const order = [a, b]
    for (const trash of [undefined, hustle])
      yield { name: 'remove', corp: order, runner: [b], trash, pay: (2 * a + b) % 3 !== 2 }
    yield { name: 'copies', corp: order, runner: order, preview: b === 0 }
    yield { name: 'damage', corp: order, pay: b === 0, draw: b === 1 }
    for (const first of [0, 1, 2, 3]) yield { name: 'move', corp: [first, ...order], move: true, pay: b === 0 }
  }
  for (const i of [0, 1]) {
    yield { name: 'console', corp: [i, 1], runner: [i], pay: i === 0, trash: master }
    yield { name: 'preview', corp: [2, i], runner: [i], preview: i === 0 }
    yield { name: 'install', corp: [1, i], pay: true, install: i === 1 }
    yield { name: 'move', corp: [i, 0, 1], move: false, pay: true }
    for (const j of [0, 1]) yield { name: 'derez', runner: [i], corp: [j], pay: i === 0 }
    for (const trash of [hustle, loop]) yield { name: 'copies', runner: [0], corp: [i, 0], trash, preview: i === 0 }
  }
  // The fifth run cashes out Side Hustle. Ordering determines whether
  // Q-Loop sees the top of the stack before or after the first draw.
  for (const i of [0, 1]) yield { name: 'cash', corp: [0], runner: [i], preview: true }
}

export function probe(plan: Plan) {
  const list = plan.name === 'cash' ? drawing : runner
  if (!canPair(corp, list) || validate(corp).length || validate(list).length)
    throw Error('Invalid run-start registrations')
  const deal = deals[plan.name], ice = 'ice' in deal ? deal.ice : undefined
  const targetTurn = plan.name === 'cash' ? 3 : ice ? 2 : 1
  const spec = { seed: 'e78run', index: deal.index, mode: 'policy' as const, limit: plan.name === 'cash' ? 240 : 100 }
  const picks: number[] = []
  let corpPlay = 0, runnerPlay = 0, corpOrder = 0, runnerOrder = 0
  // A removed listener or a newly affordable payment changes the number of
  // prompts. Locate priority first, then encode exactly that legal prefix.
  const game = trace([corp, list], spec, ({ actions, phase, side, turn, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    let pick: number
    if (actions.length === 1) pick = 0
    else if (phase === 'mulligan') pick = find('keep')
    else if (phase === 'action') {
      const next = side === 'corp' ? deal.corp[corpPlay++] : deal.runner[runnerPlay++]
      if (next === 'credit') pick = find('credit')
      else if (['remote1', 'hq', 'archives'].includes(next))
        pick = actions.findIndex(a => a.kind === 'run' && a.server === next)
      else {
        const server = next === front || next === tier ? 'new' : next === tributary ? ice : undefined
        pick = actions.findIndex(a => a.kind === 'play' && a.id === next && (!server || a.server === server))
      }
    } else if (phase === 'choice') {
      const answer = (yes = false) => actions.findIndex(a => a.answer === yes)
      if (plan.name === 'cash' && (turn < targetTurn || actions[0].pickPurpose === 'discard')) pick = 0
      else if (actions[0].pickPurpose === 'order')
        pick = side === 'corp' ? plan.corp[corpOrder++] : (plan.runner ?? [])[runnerOrder++]
      else if (focus?.id === knick && plan.trash) pick = actions.findIndex(a => a.id === plan.trash)
      else if (focus?.id === master && plan.install) pick = actions.findIndex(a => a.id === loop)
      else if (actions[0].pickPurpose === 'derez') pick = actions.findIndex(a => a.id === tributary)
      else if (actions[0].pickPurpose === 'run') pick = actions.findIndex(a => a.mode === 'hq')
      else if (focus?.id === sync) pick = answer(plan.pay)
      else if (focus?.id === tributary && turn === 2) pick = answer(plan.move)
      else if (focus?.id === 'steelskin_scarring') pick = answer(plan.draw)
      else if (focus?.id === loop && actions[0].answer !== undefined) pick = answer(plan.preview)
      else pick = actions.findIndex(a => a.answer === false || a.mode === 'decline')
    } else if (phase === 'discard' && plan.name === 'cash') pick = 0
    else if (phase === 'access') pick = actions.findIndex(a => a.access === 'leave')
    else {
      // Keep Front Company unrezzed until turn two so the first run can
      // approach the protecting Tributary before the tested Archives run.
      const rez = actions.findIndex(a => a.kind === 'rez' && (a.id === tributary || !ice || turn === 2))
      pick = rez >= 0 ? rez : find('jack-out') >= 0 ? find('jack-out') : find('continue')
    }
    picks.push(pick)
    return pick
  })
  for (const row of game) {
    if (row.type !== 'step' || row.phase !== 'initiation' || row.view.turn !== targetTurn) continue
    if (row.side !== 'runner' || corpOrder !== plan.corp.length || runnerOrder !== (plan.runner?.length ?? 0))
      throw Error('Unexpected run-start order or priority')
    let i = 0
    return Array.from(trace([corp, list], { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Run-start triggers did not return to initiation')
}

export const check = reactionCases([...plans()], probe)
if (import.meta.main) runCases(check)
