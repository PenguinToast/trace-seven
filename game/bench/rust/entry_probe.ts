/**
 * Encounter ordering, per-instruction prevention and bypass listeners
 * on legal Open registrations. Stop at the response to the last run.
 *
 * node --experimental-strip-types bench/rust/entry_probe.ts [--case N] [--verify EXE]
 * Cases are zero-based. Default stdout is private referee JSONL.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const chisel = 'chisel', baklan = 'baklan_bochkin', bypass = 's_dobrado'
const air = 'airbladex_jsrf_ed', capy = 'capybara'
const fly = 'flyswatter', zato = 'zato_city_grid', sand = 'sandstone', hedge = 'hedge_fund'
const pay = 'paywall', konjin = 'konjin', lethe = 'lethe'
const zahya = 'zahya_sadeghi_versatile_smuggler', reality = 'nbn_reality_plus'
const built = 'weyland_consortium_built_to_last', melies = 'melies_u_only_the_brightest'
const seed = 'e86-entry'
const fixtures = {
  heap: { index: 4891, first: [hedge, lethe, 'send_a_message'], runner: ['remote1', 'draw', 'credit', 'credit', capy, bypass] },
  chisel: { index: 92, first: [fly], runner: [chisel, baklan, 'hq'] },
  event: { index: 213, first: [fly], runner: [chisel, bypass] },
  grid: { index: 43, first: [zato, fly], runner: [chisel, 'remote1'] },
  blade: { index: 9, first: [zato, sand], runner: [air, 'remote1'] },
  lethe: { index: 94, first: [hedge, lethe], runner: ['credit', capy, baklan, bypass] },
  konjin: { index: 16, first: [pay, konjin], runner: [air, 'hq', 'rd'] },
  forced: { index: 33, first: [pay, konjin], runner: [air, chisel, 'hq', 'rd'] },
}
type Name = keyof typeof fixtures
function pair(name: Name): [Deck, Deck] {
  const deal = fixtures[name], extra = deal.first.filter(id => id !== hedge && id !== fly && id !== 'send_a_message')
  const corp: Deck = {
    name: 'Encounter', format: 'open', side: 'corp',
    identity: extra.includes(lethe) ? reality : extra.includes(konjin) ? melies : built,
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      ...Object.fromEntries([...extra, fly, hedge, 'csr_campaign', 'palisade', 'lamplighter', 'tithe',
        'whitespace', 'regolith_mining_license', 'mahkota_langit_grid', 'b_1001', 'napd_cordon']
        .slice(0, 11).map(id => [id, 3])), petty_cash: 2,
    },
  }
  const played = deal.runner.filter(id => !['hq', 'rd', 'remote1', 'credit', 'draw'].includes(id))
  if (name === 'heap') played.push('jeitinho')
  const base = ['afterimage', 'always_have_a_backup_plan', 'backstitching', 'baker', 'blueberry_diesel',
    'borrowed_goods', 'bravado', 'bukhgalter', 'carmen', 'carpe_diem', 'cats_cradle', 'cezve',
    'clean_getaway', 'concerto', 'cupellation']
  const runner: Deck = {
    name: 'Rig', format: 'open', side: 'runner', identity: zahya,
    cards: Object.fromEntries([...new Set([...played, ...base])].slice(0, 15).map(id => [id, 3])),
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid encounter registrations for ' + name)
  return [corp, runner]
}

type Plan = {
  name: Name
  first?: 0 | 1
  /** One-based prompts. Airblade can prevent each separate instruction. */
  prevent?: number[]
  trash?: boolean
  derez?: boolean
  draw?: boolean
  tie?: boolean
}

export const plans: Plan[] = [
  { name: 'chisel' }, { name: 'chisel', first: 1 },
  { name: 'event' }, { name: 'event', first: 1 },
  { name: 'grid' },
  { name: 'blade', prevent: [1] },
  { name: 'blade', prevent: [2] },
  { name: 'blade', first: 1, trash: true },
  { name: 'blade', first: 1, prevent: [1] },
  { name: 'blade', first: 1, prevent: [1, 2] },
  { name: 'lethe' },
  { name: 'lethe', derez: true },
  { name: 'lethe', first: 1, draw: true },
  // The first Airblade offer belongs to the earlier HQ encounter that
  // rezzes Paywall. The next two belong to Konjin and its chosen ice.
  { name: 'konjin', prevent: [2] },
  { name: 'konjin', prevent: [3] },
  { name: 'konjin', tie: true },
  { name: 'forced' },
  { name: 'heap', derez: true },
  { name: 'heap', first: 1, derez: true },
  { name: 'heap', first: 1 },
]

function destination(name: Name, card: string) {
  if (card === zato || card === 'send_a_message') return 'new'
  if (card === konjin) return 'rd'
  if (card === sand || (card === fly && name === 'grid')) return 'remote1'
  if ([lethe, pay, fly].includes(card)) return 'hq'
}

export function probe(plan: Plan) {
  const deal = fixtures[plan.name], decks = pair(plan.name)
  const spec = { seed, index: deal.index, mode: 'policy' as const, limit: 100 }
  let c = 0, r = 0, interrupts = 0
  const picks: number[] = []
  const game = trace(decks, spec, ({ actions, phase, side, focus, servers }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const answer = (yes: boolean) => actions.findIndex(a => a.answer === yes)
    const purpose = actions[0].pickPurpose, source = focus?.id
    let i: number
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action') {
      const next = (side === 'corp' ? deal.first[c++] : deal.runner[r++]) ?? 'credit'
      if (next === 'credit' || next === 'draw') i = find(next)
      else if (['hq', 'rd', 'remote1'].includes(next)) i = actions.findIndex(a => a.kind === 'run' && a.server === next)
      else {
        const dest = destination(plan.name, next)
        i = actions.findIndex(a => a.kind === 'play' && a.id === next && (!dest || a.server === dest))
      }
    } else if (phase === 'choice') {
      if (purpose === 'order') i = plan.first ?? 0
      else if (purpose === 'run') i = actions.findIndex(a => a.mode === 'hq')
      else if (purpose === 'discard') i = actions.findIndex(a => a.id === 'jeitinho')
      else if (purpose === 'hostOnIce') {
        const hq = servers.find(s => s.id === 'hq')!.ice[0]
        i = actions.findIndex(a => a.card === hq.uid)
      } else if (purpose === 'psiBid') i = actions.findIndex(a => a.mode === (side === 'corp' && !plan.tie ? 1 : 0))
      else if (source === konjin) i = actions.findIndex(a => a.id === pay)
      else if (source === air) {
        interrupts++
        i = answer(plan.prevent?.includes(interrupts) ?? false)
      } else if (source === capy) i = answer(!!plan.derez)
      else if (source === zato) i = answer(!!plan.trash)
      else if (source === 'jeitinho') i = answer(true)
      else if (source === melies) i = actions.findIndex(a => a.mode === 'archives')
      else if (source === reality) i = actions.findIndex(a => a.mode === (plan.draw ? 'draw' : 'gain'))
      else if (source === pay) i = actions.findIndex(a => a.mode === 'pay')
      else i = actions.findIndex(a => a.answer === false || a.mode === 'decline')
    } else if (phase === 'access') i = actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    else {
      const rez = actions.findIndex(a => a.kind === 'rez' && a.id && deal.first.includes(a.id))
      i = rez >= 0 ? rez : find('continue')
    }
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (r < deal.runner.length || row.type !== 'step' || row.phase !== 'response') continue
    let i = 0
    return Array.from(trace(decks, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No return from final run for ' + plan.name)
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' } } })
  const cases = plans
  if (values.case !== undefined && !cases[Number(values.case)]) throw Error('Unknown encounter case')
  for (const [index, plan] of cases.entries()) {
    if (values.case !== undefined && index !== Number(values.case)) continue
    const rows = probe(plan)
    const input = rows.map(row => JSON.stringify(row) + '\n').join('')
    if (!values.verify) { process.stdout.write(input); continue }
    const result = spawnSync(values.verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
    if (result.error) throw result.error
    if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
    const r = JSON.parse(result.stdout), steps = rows.length - 2
    const matched = result.status === 1 && r.passed === false && r.games === 1 && r.truncated === 1 &&
      r.prefixSteps === steps && r.checkedTensors === steps && r.differentTensors === 0 &&
      r.mismatched === 0 && r.unsupported === 0
    console.log(JSON.stringify({ index, ...plan, steps, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
