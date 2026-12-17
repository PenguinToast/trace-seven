/**
 * Konjin forces a different encounter while Zato is still waiting. Compact-7
 * referee prefixes from legal Open shuffles, through the end of the second run.
 *
 * node --experimental-strip-types bench/rust/forced_probe.ts [--case N] [--verify EXE]
 * Cases 0–2 keep Konjin. Cases 3–5 trash it to fire its gained subroutine.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const outer = 'konjin', grid = 'zato_city_grid', inner = 'whitespace'
const grant = 'stick_and_poke', entangler = 'physarum_entangler', capy = 'capybara'
const triples = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const corp: Deck = {
  name: 'Nested encounter', format: 'open', side: 'corp', identity: 'hyoubu_institute_absolute_clarity',
  cards: triples(outer, grid, inner, 'send_a_message', 'offworld_office', 'orbital_superiority',
    'hedge_fund', 'regolith_mining_license', 'palisade', 'tithe', 'flyswatter', 'b_1001',
    'csr_campaign', 'lamplighter', 'petty_cash'),
}
const runner: Deck = {
  name: 'Hosted listener', format: 'open', side: 'runner', identity: 'esa_afontov_eco_insurrectionist',
  cards: triples(grant, 'chisel', capy, entangler, 'sure_gamble', 'daily_casts', 'fermenter',
    'buzzsaw', 'cleaver', 'carnivore', 'devil_charm', 'banner', 'hush', 'demolisher', 'botulus'),
}

export const plans = ['chisel', 'bypass', 'derez'] as const
type Plan = typeof plans[number]

export function probe(plan: Plan, trash = false) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid forced encounter registrations')
  const index = plan === 'chisel' ? 259 : 6089
  const spec = { seed: 'forced', index, mode: 'policy' as const, limit: 120 }
  const installs = [inner, grid, outer]
  // Whitespace is already rezzed when the hosted program goes down. The
  // next turn's first encounter adds a row to otherwise zero-row Konjin,
  // making the outer Zato listener observable after the nested encounter.
  const clicks = ['archives', 'credit', plan === 'chisel' ? plan : entangler, grant,
    plan === 'chisel' ? 'credit' : capy, 'credit', 'credit', 'remote1']
  let c = 0, r = 0
  const picks: number[] = []
  const game = trace([corp, runner], spec, ({ actions, phase, side, focus, servers }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const purpose = actions[0].pickPurpose, source = focus?.id
    let i: number
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action') {
      const next = (side === 'corp' ? installs[c++] : clicks[r++]) ?? 'credit'
      if (next === 'credit') i = find(next)
      else if (next === 'archives' || next === 'remote1')
        i = actions.findIndex(a => a.kind === 'run' && a.server === next)
      else {
        const dest = next === inner ? 'archives' : next === grid ? 'new' : next === outer ? 'remote1' : undefined
        i = actions.findIndex(a => a.kind === 'play' && a.id === next && (!dest || a.server === dest))
      }
    } else if (phase === 'choice') {
      if (purpose === 'hostOnIce') {
        const ice = servers.find(s => s.id === 'archives')!.ice[0]
        i = actions.findIndex(a => a.card === ice.uid)
      } else if (purpose === 'order') i = actions.findIndex(a => a.id === outer)
      else if (purpose === 'psiBid') i = actions.findIndex(a => a.mode === (side === 'runner' ? 1 : 0))
      else if (source === outer) i = actions.findIndex(a => a.id === inner)
      else {
        const yes = source === entangler || source === capy && plan === 'derez' || source === grid && trash
        i = actions.findIndex(a => a.answer === yes)
      }
    } else if (phase === 'access') i = actions.findIndex(a => a.access === 'leave')
    else {
      const rez = actions.findIndex(a => a.kind === 'rez' && a.id && installs.includes(a.id))
      i = rez >= 0 ? rez : find('continue')
    }
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (r < clicks.length || row.type !== 'step' || row.phase !== 'response') continue
    let i = 0
    return Array.from(trace([corp, runner], { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No return from forced encounter for ' + plan)
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' } } })
  const cases = [false, true].flatMap(trash => plans.map(plan => ({ plan, trash })))
  if (values.case !== undefined && !cases[Number(values.case)]) throw Error('Unknown forced encounter case')
  for (const [index, { plan, trash }] of cases.entries()) {
    if (values.case !== undefined && index !== Number(values.case)) continue
    const rows = probe(plan, trash)
    const input = rows.map(row => JSON.stringify(row) + '\n').join('')
    if (!values.verify) { process.stdout.write(input); continue }
    const result = spawnSync(values.verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
    if (result.error) throw result.error
    if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
    const r = JSON.parse(result.stdout), steps = rows.length - 2
    const matched = result.status === 1 && r.passed === false && r.games === 1 && r.truncated === 1 &&
      r.prefixSteps === steps && r.checkedTensors === steps && r.differentTensors === 0 &&
      r.mismatched === 0 && r.unsupported === 0
    console.log(JSON.stringify({ index, plan, trash, steps, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
