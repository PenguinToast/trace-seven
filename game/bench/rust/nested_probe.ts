/**
 * Nested installation and printed subroutines on legal Open deals.
 * Stop after the score returns to action or the run returns to priority.
 *
 * node --experimental-strip-types bench/rust/nested_probe.ts [--case N] [--verify EXE]
 * Cases are zero-based. Default stdout is private referee JSONL.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const barry = 'barry_baz_wong_tri_maf_veteran', zahya = 'zahya_sadeghi_versatile_smuggler'
const pd = 'haas_bioroid_precision_design', built = 'weyland_consortium_built_to_last'
const mic = 'm_i_c', myco = 'mycoweb', zato = 'zato_city_grid', wave = 'wave', sleipnir = 'sleipnir'
const test = 'architect_deployment_test', eminent = 'eminent_domain', office = 'offworld_office'
const tucana = 'tucana', proto = 'working_prototype', twin = 'the_twinning', pal = 'palisade', hedge = 'hedge_fund'
const seed = 'e86nest'
const fixtures = {
  steal: { index: 522, corp: [office, tucana, pal], target: sleipnir },
  wave: { index: 153, corp: [office, tucana, proto], target: wave },
  test: { index: 10, corp: [test, 'advance', 'advance', 'advance', 'advance'], target: mic },
  eminent: { index: 27, corp: [eminent, 'advance', 'advance', 'advance'], target: mic },
  inner: { index: 196, corp: [hedge, hedge, mic, myco], target: mic },
  myco: { index: 7, corp: [hedge, mic, myco], target: mic },
  zato: { index: 74, corp: [hedge, zato, mic], target: mic },
}
type Name = keyof typeof fixtures
function pair(name: Name): [Deck, Deck] {
  const em = name === 'eminent', copy = name === 'myco' || name === 'inner' || name === 'zato'
  const corp: Deck = {
    name: 'Research', format: 'open', side: 'corp', identity: em ? built : pd,
    cards: {
      send_a_message: 3, offworld_office: em ? 3 : 1, superconducting_hub: 3, [em ? eminent : test]: 3,
      sleipnir: 3, wave: 3, m_i_c: 3, hedge_fund: 3, palisade: 3, tithe: 3, whitespace: 3, flyswatter: 3,
      [em ? 'lamplighter' : proto]: 3, [copy ? name === 'zato' ? zato : myco : tucana]: 3,
      csr_campaign: 3, ...(em ? {} : { petty_cash: 2 }),
    },
  }
  const runner: Deck = {
    name: 'Credit', format: 'open', side: 'runner', identity: copy ? zahya : barry,
    cards: {
      the_twinning: 3, afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3,
      blueberry_diesel: 3, borrowed_goods: 3, bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
      cats_cradle: 3, cezve: 3, clean_getaway: 3, concerto: 3,
    },
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid nested registrations for ' + name)
  return [corp, runner]
}

type Plan = {
  name: Name
  order?: 0 | 1
  sub?: 0 | 1 | 2
  split?: 0 | 3
  defer?: boolean
  decline?: boolean
  trash?: boolean
  last?: boolean
  keep?: boolean
}

export const plans: Plan[] = [
  // All three credits off installation leaves the full Sleipnir rez cost.
  // On turn one it stays unrezzed, on turn two it triggers Barry.
  { name: 'steal', defer: true, split: 3 },
  { name: 'steal', decline: true },
  { name: 'steal', trash: true },
  { name: 'steal', split: 3 },
  { name: 'wave' },
  { name: 'wave', order: 1 },
  { name: 'test' },
  { name: 'test', order: 1, decline: true },
  { name: 'eminent' },
  // M.I.C. can be next on this server or on a different server.
  { name: 'inner' },
  { name: 'myco', sub: 0 },
  { name: 'myco', last: true },
  { name: 'myco', sub: 2 },
  { name: 'zato' },
  { name: 'zato', last: true },
  { name: 'zato', sub: 2 },
  { name: 'zato', keep: true },
]

function destination(name: Name, card: string) {
  if (card === hedge) return undefined
  if (card === pal || card === tucana || (name === 'zato' && card === mic)) return 'remote1'
  if (name === 'inner') return 'archives'
  if (card === mic) return 'hq'
  return card === myco ? 'rd' : 'new'
}

export function probe(plan: Plan) {
  const { name } = plan, deal = fixtures[name], decks = pair(name)
  const spec = { seed, index: deal.index, mode: 'policy' as const, limit: 100 }
  const score = name === 'test' || name === 'eminent', fromGrid = name === 'steal' || name === 'wave'
  const turnOfRun = name === 'myco' || name === 'inner' || plan.defer ? 2 : 1
  const server = name === 'inner' ? 'archives' : name === 'myco' ? 'rd' : 'remote1'
  let c = 0, started = false, scored = false
  const picks: number[] = []
  const game = trace(decks, spec, ({ actions, side, phase, focus, turn, runner }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const purpose = actions[0].pickPurpose, source = focus?.id
    let i: number
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action' && side === 'corp') {
      const next = deal.corp[c++] ?? 'credit'
      if (next === 'credit' || next === 'advance') i = find(next)
      else {
        const dest = destination(name, next)
        i = actions.findIndex(a => a.kind === 'play' && a.id === next && (!dest || a.server === dest))
      }
    } else if (phase === 'action') {
      if (!score && turn === turnOfRun && !started && (!plan.last || runner.clicks === 1)) {
        i = actions.findIndex(a => a.kind === 'run' && a.server === server)
        started = true
      } else i = find('credit')
    } else if (phase === 'choice') {
      if (purpose === 'order') i = plan.order ?? 0
      else if (purpose === 'access') i = actions.findIndex(a => (a.id === tucana) === !!plan.trash)
      else if (purpose === 'fireSub') i = actions.findIndex(a => a.mode === (plan.sub ?? 1))
      else if (source === barry)
        i = actions.findIndex(a => plan.decline ? a.mode === 'decline' : a.id === twin)
      else if (purpose === 'replace') i = actions.findIndex(a => a.mode === 'decline')
      else if (source && [tucana, zato, wave, eminent].includes(source) && actions[0].answer !== undefined)
        i = actions.findIndex(a => a.answer === !plan.keep)
      else if (actions.some(a => a.id === deal.target)) i = actions.findIndex(a => a.id === deal.target)
      else if (purpose === 'install') i = actions.findIndex(a => a.server === (fromGrid ? 'remote1' : 'hq'))
      else if (fromGrid && typeof actions[0].mode === 'number')
        i = actions.findIndex(a => a.mode === (plan.split ?? 0))
      else i = actions.findIndex(a => a.answer === false || a.mode === 'decline')
    } else if (phase === 'access') {
      i = actions.findIndex(a => plan.trash && source === tucana
        ? a.access === 'trash' : a.access === 'leave' || a.access === 'steal')
    } else if (find('score') >= 0) {
      i = find('score')
      scored = true
    } else {
      const rez = actions.findIndex(a => a.kind === 'rez' && a.id && [tucana, proto, zato, mic, myco].includes(a.id))
      i = rez >= 0 ? rez : find('continue')
    }
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (row.type !== 'step') continue
    if (!(scored && row.phase === 'action') && !(started && row.phase === 'response')) continue
    let i = 0
    return Array.from(trace(decks, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No return from nested ability for ' + name)
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' } } })
  const cases = plans
  if (values.case !== undefined && !cases[Number(values.case)]) throw Error('Unknown nested case')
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
