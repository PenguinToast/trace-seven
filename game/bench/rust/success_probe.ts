/**
 * Successful-run orders from legal Open shuffles. Stop at access or the
 * subsequent action window, playing through Virtuoso's follow-up breach.
 *
 * node --experimental-strip-types bench/rust/success_probe.ts [--case N] [--verify EXE]
 * Zero-based cases. Output without --verify is private referee JSONL.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const sable = 'nyusha_sable_sintashta_symphonic_prodigy', dewi = 'dewi_subrotoputri_pedagogical_dhalang'
const prav = 'pravdivost_consulting_political_solutions', epi = 'epiphany_analytica_nations_undivided'
const virt = 'virtuoso', fire = 'light_the_fire', dream = 'dreamnet', leech = 'leech', jail = 'jailbreak'
const depths = 'into_the_depths', tree = 'world_tree', stow = 'stowaway', classAct = 'the_class_act'
const quest = 'daily_quest', send = 'send_a_message', pal = 'palisade', manifold = 'hyoubu_precog_manifold'

const mark = [virt, leech, jail], deep = [stow, leech, depths]
const deals = {
  markedRD: { index: 191, corp: [], runner: mark },
  markedHQ: { index: 129, corp: [], runner: mark },
  unmarked: { index: 129, corp: [], runner: mark },
  replace: { index: 202, corp: [pal], runner: deep },
  replaceHost: { index: 202, corp: [pal], runner: deep },
  fire: { index: 5, corp: [quest], runner: [fire, dream, 'activate'] },
  active: { index: 5, corp: [quest], runner: [dream, 'remote1'] },
  handoff: { index: 5, corp: [quest, send], runner: [dream, 'remote1'] },
  event: { index: 6, corp: [], runner: [leech, dream, jail] },
  draw: { index: 224, corp: [], runner: [classAct, leech, jail] },
  depths: { index: 202, corp: [pal], runner: deep },
  tree: { index: 202, corp: [], runner: ['sure_gamble', leech, tree, jail] },
  psi: { index: 18, corp: [quest, 'credit', manifold], runner: [dream, leech, 'remote1'] },
}
type Name = keyof typeof deals
type Plan = { name: Name, order: number[], bid?: number }

// Reuse a shuffle for each set of orders. The mark control changes only
// the attacked server. The replacement cases trash a pending listener.
export function* plans(): Generator<Plan> {
  const orders: Record<Exclude<Name, 'psi'>, number[][]> = {
    markedRD: [[0, 0, 0], [1, 1, 1], [3, 0, 0]],
    markedHQ: [[1, 1, 1], [3, 0, 0], [0, 0, 0]],
    unmarked: [[0], [1]],
    replace: [[3, 0]],
    replaceHost: [[3, 1]],
    fire: [[0, 0], [1, 1], [2, 1]],
    active: [[0], [1]],
    handoff: [[0, 0], [1, 1]],
    event: [[0, 0, 0], [3, 1, 1]],
    draw: [[0, 0], [2, 1]],
    depths: [[0, 0, 0], [3, 0, 0], [3, 2, 0]],
    tree: [[0, 0, 0], [2, 0], [3, 1, 0]],
  }
  for (const [key, choices] of Object.entries(orders))
    for (const order of choices) yield { name: key as Name, order }
  for (const first of [0, 1])
    for (const bid of [0, 1]) yield { name: 'psi', order: [0, first], bid }
}

function registration(name: Name): [Deck, Deck] {
  const cards = deals[name].runner.filter(id => id !== 'remote1' && id !== 'activate')
  const corp: Deck = {
    name: 'Success', format: 'open', side: 'corp',
    identity: name === 'handoff' ? prav : name === 'psi' ? epi : 'haas_bioroid_precision_design',
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      b_1001: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
      palisade: 3, regolith_mining_license: 3, tithe: 3, whitespace: name === 'psi' ? 2 : 3,
      daily_quest: 3, ...(name === 'psi' ? { hyoubu_precog_manifold: 3 } : { big_deal: 2 }),
    },
  }
  const criminal = cards.includes(virt)
  const base = criminal
    ? ['afterimage', 'always_have_a_backup_plan', 'backstitching', 'baker', 'blueberry_diesel',
      'borrowed_goods', 'bravado', 'bukhgalter', 'carmen', 'carpe_diem', 'cats_cradle', 'cezve']
    : ['azimat', 'chromatophores', 'propeller', 'pantograph', 'nanuq', 'coalescence', 'conduit',
      'cordyceps', 'creative_commission', 'word_on_the_street', 'sure_gamble', 'mantle', 'simulchip', 'mayfly']
  const runner: Deck = {
    name: 'Run', format: 'open', side: 'runner', identity: criminal ? sable : dewi,
    cards: Object.fromEntries([...new Set([...cards, ...base])].slice(0, 15).map(id => [id, 3])),
  }
  if (cards.includes(classAct)) {
    runner.cards[classAct] = 1
    runner.cards.mayfly = 2
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid success registrations for ' + name)
  return [corp, runner]
}

export function probe({ name, order, bid }: Plan) {
  const pair = registration(name), deal = deals[name]
  const spec = { seed: 'e84-success', index: deal.index, mode: 'policy' as const, limit: 75 }
  let c = 0, r = 0, k = 0
  const picks: number[] = []
  const game = trace(pair, spec, ({ actions, side, phase, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const purpose = actions[0].pickPurpose
    let i: number
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action') {
      const next = (side === 'corp' ? deal.corp[c++] : deal.runner[r++]) ?? 'credit'
      if (next === 'credit') i = find('credit')
      else if (next === 'remote1') i = actions.findIndex(a => a.kind === 'run' && a.server === next)
      else if (next === 'activate') i = actions.findIndex(a => a.kind === 'ability' && a.id === fire)
      else {
        const server = next === quest || next === send ? 'new' : next === pal ? 'rd' : undefined
        i = actions.findIndex(a => a.kind === 'play' && a.id === next && (!server || a.server === server))
      }
    } else if (phase === 'choice') {
      if (actions[0].trigger === 'success') i = order[k++]
      else if (purpose === 'psiBid') i = actions.findIndex(a => a.mode === (side === 'corp' ? 1 : bid))
      else if (purpose === 'targetServer') i = actions.findIndex(a => a.mode === 'remote1')
      else if (purpose === 'run') i = actions.findIndex(a => a.mode === (name === 'markedHQ' ? 'hq' : 'rd'))
      else if (purpose === 'replace' && k && actions.length === 3 && (name === 'replace' || name === 'replaceHost'))
        i = actions.findIndex(a => a.id === (name === 'replace' ? leech : stow))
      else if (focus?.id === prav && purpose === 'advance') i = actions.findIndex(a => a.id === send)
      else if (focus?.id === tree && purpose === 'trash') i = actions.findIndex(a => a.id === leech)
      else if (focus?.id === depths && purpose === 'mode')
        i = actions.findIndex(a => a.mode === 'install-a-program-from-the-stack')
      else if (purpose === 'install') i = actions.findIndex(a => a.id === leech)
      else if (focus?.id === classAct && purpose === 'discard') i = 0
      else i = actions.findIndex(a => a.answer === false || a.mode === 'decline')
    } else if (phase === 'access') i = actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    else {
      const rez = actions.findIndex(a => a.kind === 'rez' && a.id === quest)
      i = rez >= 0 ? rez : find('continue')
    }
    picks.push(i)
    return i
  })
  // Choose only through the acting seat. Replay exactly that prefix to
  // include the first access or post-run priority state in the audit.
  for (const row of game) {
    if (!k || row.type !== 'step') continue
    if (row.phase !== 'action' && !(row.phase === 'access' && !deal.runner.includes(virt))) continue
    if (k !== order.length) throw Error('Unexpected success order for ' + name)
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Did not reach success aftermath for ' + name)
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' } } })
  const cases = [...plans()]
  if (values.case !== undefined && !cases[Number(values.case)]) throw Error('Unknown success case')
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
