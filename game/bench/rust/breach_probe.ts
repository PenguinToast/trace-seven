/**
 * Manual breach timing in seeded, legal Open matches. Each trace stops at
 * the first response after the last run or flatline. Stdout is referee JSONL.
 *
 * node --experimental-strip-types bench/rust/breach_probe.ts [--case N] [--verify EXE]
 * Cases are zero-based.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const seed = 'e87breach', mercury = 'mercury_chrome_libertador', seb = 'sebastiao_souza_pessoa_activist_organizer'
const reality = 'nbn_reality_plus', drone = 'devadatta_drone', mary = 'pretty_mary_da_silva'
const cup = 'cupellation', twinning = 'the_twinning', cezve = 'cezve', rotary = 'rotary'
const asmund = 'asmund_pudlat', manuel = 'manuel_lattes_de_moura'
const beatriz = 'beatriz_friere_gonzalez'
const grid = 'shackleton_grid', back = 'the_back', touch = 'touchstone', gamble = 'sure_gamble'
const setup = [cup, 'hq', cezve, 'credit', 'credit', twinning, 'credit']
const fixtures = {
  redirect: { index: 42, plays: [beatriz, drone, 'ability'] },
  drones: { index: 216, plays: [drone, drone, mary, 'rd'] },
  cups: { index: 65, plays: [...setup, 'hq'] },
  rotary: { index: 131, plays: [rotary, drone, 'rd'] },
  late: { index: 300, plays: [rotary, drone, 'rd', 'rd'] },
  grid: { index: 241, plays: [...setup, 'draw', 'draw', 'hq'] },
  back: { index: 2492, plays: [cup, 'hq', back, touch, ...Array<string>(5).fill('credit'), gamble, twinning, 'hq'] },
}
type Name = keyof typeof fixtures

function pair(name: Name): [Deck, Deck] {
  const defended = name === 'grid' || name === 'back'
  const corp: Deck = {
    name: 'Corp', format: 'open', side: 'corp', identity: defended ? 'weyland_consortium_built_to_last' : reality,
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      flyswatter: 3, hedge_fund: 3, csr_campaign: 3, palisade: 3, lamplighter: 3, tithe: 3, whitespace: 3,
      regolith_mining_license: 3, mahkota_langit_grid: 3, b_1001: 3, [defended ? grid : 'napd_cordon']: 3, petty_cash: 2,
    },
  }
  const nested = name === 'rotary' || name === 'late'
  const criminal = ['afterimage', 'always_have_a_backup_plan', 'backstitching', 'baker', 'blueberry_diesel',
    'borrowed_goods', 'bravado', 'bukhgalter', 'carmen', 'carpe_diem', 'cats_cradle', 'clean_getaway', 'concerto']
  const anarch = ['abaasy', 'amanuensis', 'arruaceiras_crew', 'audrey_v2', 'banner', 'begemot', 'bling',
    'boi_tata', 'botulus', 'buzzsaw', 'cacophony']
  const extras = name === 'cups' || name === 'grid' ? [cup, cezve, twinning] : name === 'back'
    ? [cup, touch, twinning, back, gamble] : name === 'redirect' ? [beatriz, drone] : [drone, mary]
  const cards = nested ? { [rotary]: 2, [drone]: 2, [asmund]: 3, [manuel]: 3, fermenter: 2,
    ...Object.fromEntries(anarch.map(id => [id, 3])) }
    : Object.fromEntries([...extras, ...criminal]
      .slice(0, 15).map(id => [id, 3]))
  const runner: Deck = { name, format: 'open', side: 'runner', identity: nested ? seb : mercury, cards }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid breach registrations for ' + name)
  return [corp, runner]
}

type Plan =
  | { name: 'redirect', order: 0 | 1, skip?: boolean }
  | { name: 'drones', order: 0 | 1 | 2, spend: 0 | 1 | 2 }
  | { name: 'cups', order: typeof cup | typeof twinning, pool?: boolean }
  | { name: 'rotary' | 'late', order: 0 | 1, decline?: 'tag' | 'install' | 'search', draw?: boolean }
  | { name: 'grid', damage: boolean }
  | { name: 'back', damage: boolean, payment: 0 | 1, undefended?: boolean }

export const plans: Plan[] = [
  { name: 'redirect', order: 0 }, { name: 'redirect', order: 1, skip: true },
  { name: 'drones', order: 0, spend: 2 }, { name: 'drones', order: 0, spend: 0 },
  { name: 'drones', order: 1, spend: 1 }, { name: 'drones', order: 2, spend: 1 },
  { name: 'cups', order: cup }, { name: 'cups', order: twinning }, { name: 'cups', order: cup, pool: true },
  { name: 'rotary', order: 1 }, { name: 'rotary', order: 0 },
  { name: 'rotary', order: 0, draw: true }, { name: 'rotary', order: 0, decline: 'search' },
  { name: 'rotary', order: 0, decline: 'install' }, { name: 'rotary', order: 0, decline: 'tag' },
  { name: 'late', order: 0 }, { name: 'late', order: 1 },
  { name: 'grid', damage: false }, { name: 'grid', damage: true },
  { name: 'back', damage: false, payment: 0 }, { name: 'back', damage: false, payment: 1 },
  { name: 'back', damage: true, payment: 1 },
  { name: 'back', damage: false, payment: 0, undefended: true },
  { name: 'back', damage: false, payment: 1, undefended: true },
]

export function probe(plan: Plan) {
  const decks = pair(plan.name), { index, plays } = fixtures[plan.name]
  const spec = { seed, index, mode: 'policy' as const, limit: 160 }
  const defended = plan.name === 'grid' || (plan.name === 'back' && !plan.undefended)
  let c = 0, r = 0, run = 0, orders = 0, drones = 0
  const picks: number[] = []
  const game = trace(decks, spec, ({ actions, phase, side, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const answer = (yes: boolean) => actions.findIndex(a => a.answer === yes)
    const mode = (value: number | string) => actions.findIndex(a => a.mode === value)
    const purpose = actions[0].pickPurpose, id = focus?.id
    let i: number
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (defended && side === 'corp' && run === 1 && actions.some(a => a.kind === 'rez' && a.id === grid))
      i = actions.findIndex(a => a.kind === 'rez' && a.id === grid)
    else if (phase === 'action' && side === 'corp')
      i = defended && c++ === 0 ? actions.findIndex(a => a.kind === 'play' && a.id === grid && a.server === 'hq') : find('credit')
    else if (phase === 'action') {
      const next = plays[r++]
      if (next === 'credit' || next === 'draw' || next === 'ability') i = find(next)
      else if (next === 'hq' || next === 'rd') {
        run++
        orders = 0
        i = actions.findIndex(a => a.kind === 'run' && a.server === next)
      } else i = actions.findIndex(a => a.kind === 'play' && a.id === next)
    } else if (phase === 'access') {
      // Only host the central card. Leave the upgrade protecting HQ.
      i = actions.findIndex(a => (plan.name === 'cups' || plan.name === 'back' || plan.name === 'grid') &&
        run === 1 && !(defended && id === grid)
        ? a.pickPurpose === 'host' : a.access === 'leave' || a.access === 'steal')
    } else if (phase === 'choice') {
      if (purpose === 'discard') i = actions.length - 1
      else if (purpose === 'replace') i = mode('decline')
      else if (purpose === 'access') i = actions.findIndex(a => a.id === grid)
      else if (purpose === 'order' && actions[0].trigger === 'usedHardware' && plan.name === 'back')
        i = plan.payment
      else if (purpose === 'order') {
        if (actions[0].trigger !== 'breach') throw Error('Unexpected order')
        if (orders++ > 0) i = 0
        else if (plan.name === 'cups' || plan.name === 'back' || plan.name === 'grid') i = run === 1 ? 0 :
          actions.findIndex(a => a.id === (plan.name === 'cups' ? plan.order : cup))
        else i = plan.order
      } else if (id === mercury) {
        i = answer((plan.name === 'redirect' && !plan.skip) || (plan.name === 'drones' && plan.spend === 2))
      } else if (id === drone) {
        // Each selected source spends its own counter. The one-spend
        // branches differ only in which physical copy was chosen first.
        const spend = plan.name === 'drones' ? drones++ < plan.spend : plan.name !== 'redirect' || !plan.skip
        i = mode(Number(spend))
      } else if (id === mary || id === cup) i = answer(true)
      else if (id === twinning) i = mode(1)
      else if (id === cezve || id === touch) i = mode(plan.name === 'cups' && plan.pool ? 0 : 1)
      else if (id === grid && defended) i = answer(plan.damage)
      else if (plan.name === 'rotary' || plan.name === 'late') {
        if (id === rotary) i = answer(run === 1 && plan.decline !== 'tag')
        else if (id === seb) i = plan.decline === 'install' ? mode('decline') :
          actions.findIndex(a => a.id === (plan.name === 'late' ? manuel : asmund))
        else if (purpose === 'host') i = plan.decline === 'search' ? mode('decline') : 0
        else if (id === reality) i = mode(plan.draw ? 'draw' : 'gain')
        else throw Error('Unexpected tag reaction')
      } else throw Error('Unexpected breach choice')
    } else i = find('continue')
    picks.push(i)
    return i
  })
  for (const row of game) {
    const terminal = row.type === 'end' && row.winner
    if (!terminal && (r < plays.length || row.type !== 'step' || row.phase !== 'response')) continue
    let i = 0
    return Array.from(trace(decks, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No return from final breach for ' + plan.name)
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' } } })
  if (values.case !== undefined && !plans[Number(values.case)]) throw Error('Unknown breach case')
  for (const [index, plan] of plans.entries()) {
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
