/**
 * Legal Open run-end orders through the next priority or a terminal steal.
 * Private oracle JSONL, fixed shuffles, both seats on manual timing.
 *
 * node --experimental-strip-types bench/rust/run_end_probe.ts [--case N] [--verify EXE]
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

const shot = 'trick_shot', air = 'aircheck', retry = 'always_have_a_backup_plan'
const amaze = 'amaze_amusements', mine = 'regolith_mining_license', send = 'send_a_message'
const arissana = 'arissana_rocha_nahu_street_artist', zahya = 'zahya_sadeghi_versatile_smuggler'
type Plan = {
  event: typeof shot | typeof air | typeof retry
  grid?: 'active' | 'trash'
  before?: string
  decline?: boolean
  victory?: boolean
  inner?: boolean
}

export const scenarios = {
  // Keep the remote and first access fixed while changing reaction order.
  active: { event: shot, grid: 'active' },
  decline: { event: shot, grid: 'active', decline: true },
  persistent: { event: shot, grid: 'trash' },
  zahyaFirst: { event: shot, before: zahya },
  conduitFirst: { event: shot, before: 'conduit' },
  locked: { event: air, grid: 'active' },
  victory: { event: shot, victory: true },
  // Mayfly is installed during the first run. Backup Plan can bypass the
  // Palisade that ended it. The inner Whitespace can still stop the retry.
  retry: { event: retry },
  inner: { event: retry, inner: true },
  trashFirst: { event: retry, before: arissana },
  skip: { event: retry, decline: true },
} satisfies Record<string, Plan>

function pair(event: string): [Deck, Deck] {
  const { seamless_launch, ...corpCards } = decks.built.cards
  const { unity, telework_contract, ...runnerCards } = decks.conduit.cards
  const corp: Deck = {
    ...decks.built, format: 'open', cards: { ...corpCards, tithe: 3, amaze_amusements: 2 },
  }
  const runner: Deck = event === retry ? {
    name: 'Temporary install', identity: arissana, format: 'open', side: 'runner',
    cards: {
      aircheck: 3, azimat: 3, beta_build: 3, propeller: 3, unity: 3, nanuq: 3, coalescence: 3,
      conduit: 3, cordyceps: 3, creative_commission: 3, always_have_a_backup_plan: 3,
      sure_gamble: 3, mantle: 3, simulchip: 3, mayfly: 3,
    },
  } : { ...decks.conduit, format: 'open', cards: { ...runnerCards, mayfly: 3, [event]: 2 } }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid run-end registration')
  return [corp, runner]
}

function policy(plan: Plan) {
  const backup = plan.event === retry
  const corp = backup ? plan.inner ? ['whitespace', 'palisade'] : ['palisade']
    : plan.victory ? [send] : [amaze, mine]
  const runner = backup ? [retry] : ['conduit', plan.event]
  let first = plan.before
  return ({ side, phase, actions, focus, run, funding }: View) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      const id = (side === 'corp' ? corp : runner).shift()
      if (!id) return find('credit')
      const destination = side === 'runner' ? undefined : backup ? 'archives' : id === amaze ? 'rd' : 'new'
      return find('play', id, destination)
    }
    if (side === 'corp') {
      const rez = actions.findIndex(a => a.kind === 'rez' && (a.id === amaze ? !!plan.grid : backup))
      if (rez >= 0) return rez
    }
    if (backup && find('ability', arissana) >= 0) return find('ability', arissana)
    if (phase === 'access') {
      const steal = actions.findIndex(a => a.access === 'steal')
      if (steal >= 0) return steal
      const trash = focus?.id === mine || focus?.id === amaze && plan.grid === 'trash'
      return actions.findIndex(a => a.access === (trash ? 'trash' : 'leave'))
    }
    if (funding) return actions.length - 1
    if (phase === 'choice') {
      if (actions[0].trigger === 'runEnd') {
        const preferred = first ?? plan.event
        first = undefined
        return Math.max(0, actions.findIndex(a => a.id === preferred))
      }
      if (actions[0].pickPurpose === 'access') return 0
      if (actions[0].pickPurpose === 'replace') return actions.findIndex(a => a.mode === 'decline')
      if (focus?.id === arissana) return actions.findIndex(a => a.id === 'mayfly')
      const site = run ? 'remote1' : backup ? 'archives' : 'rd'
      if (actions[0].pickPurpose === 'run') return actions.findIndex(a => a.mode === site)
      return actions.findIndex(a => a.answer === !(focus?.id === plan.event && plan.decline))
    }
    return find('continue')
  }
}

export function probe(plan: Plan) {
  const index = plan.victory ? 4302 : plan.event === shot ? 5775 : plan.event === air ? 204 : 148
  const spec = { seed: 'nest-e83', index, mode: 'policy' as const, limit: 112 }
  const lists = pair(plan.event), choose = policy(plan), picks: number[] = []
  let started = false
  for (const row of trace(lists, spec, v => {
    const i = choose(v)
    if (!v.actions[i]) throw Error('No scripted choice at ' + picks.length + ': ' + JSON.stringify(v.actions))
    picks.push(i)
    return i
  })) {
    if (row.type === 'step' && row.actions[row.choice].id === plan.event) started = true
    const terminal = row.type === 'end' && row.winner
    const returned = row.type === 'step' && started && row.phase === 'response' && !row.view.run
    if (!terminal && !returned) continue
    let i = 0
    return Array.from(trace(lists, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Missing finish for ' + plan.event)
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' } } })
  const cases = Object.values(scenarios)
  if (values.case !== undefined && !cases[Number(values.case)]) throw Error('Unknown run-end case')
  for (const [index, plan] of cases.entries()) {
    if (values.case !== undefined && index !== Number(values.case)) continue
    const rows = probe(plan)
    const input = rows.map(row => JSON.stringify(row) + '\n').join('')
    if (!values.verify) { process.stdout.write(input); continue }
    const result = spawnSync(values.verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
    if (result.error) throw result.error
    if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
    const r = JSON.parse(result.stdout), steps = rows.length - 2, end = rows.at(-1)!
    const terminal = end.type === 'end' && !end.truncated
    const matched = result.status === (terminal ? 0 : 1) && r.passed === terminal && r.games === 1 &&
      r.truncated === Number(!terminal) && r.complete === Number(terminal) &&
      r.prefixSteps === steps && r.checkedTensors === steps && r.differentTensors === 0 &&
      r.mismatched === 0 && r.unsupported === 0
    console.log(JSON.stringify({ index, ...plan, steps, terminal, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
