/** All legal manual timing scenarios. Each probe retains its --case N CLI for diagnosis. */
import { parseArgs } from 'node:util'
import { check as run_start } from './run_start_probe.ts'
import { check as run_end } from './run_end_probe.ts'
import { check as turn } from './turn_probe.ts'
import { check as success } from './success_probe.ts'
import { check as nested } from './nested_probe.ts'
import { check as breach } from './breach_probe.ts'
import { check as forced } from './forced_probe.ts'
import { check as score_order } from './score_order_probe.ts'
import { check as steal_order } from './steal_order_probe.ts'
import { check as entry } from './entry_probe.ts'
import { check as pass } from './pass_probe.ts'
import { check as rez_window } from './rez_window_probe.ts'
import { check as ob_window } from './ob_window_probe.ts'
import { check as access_encounter } from './access_encounter_probe.ts'
import { check as damage_window } from './damage_window_probe.ts'
import { check as corp_install } from './corp_install_probe.ts'
import { check as prevention } from './prevention_probe.ts'
import { check as operation_rez } from './operation_rez_probe.ts'
import { listenerCounts, orderCoverage, reactionCases } from './reaction_check.ts'
import { barrierPlans, labBarrier } from './rez_order_probe.ts'

const suites = {
  run_start, run_end, turn, success, nested, breach, forced,
  score_order, steal_order, entry, pass, rez_window, ob_window, access_encounter, damage_window, corp_install, prevention,
  operation_rez,
  lab_barrier: reactionCases(barrierPlans, ({ before, branch }) => labBarrier(before, branch, true).rows),
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { verify: { type: 'string' }, listeners: { type: 'boolean' } } })
  if (!values.verify) throw Error('Expected --verify EXE')
  const orders = orderCoverage(true)
  let windows = 0, checked = 0
  const byEvent: Record<string, { matched: number; fired: number }> = {}
  const byPrint: typeof byEvent = {}
  const options = {
    verify: values.verify, quiet: true, listeners: values.listeners,
    onMatch(rows: Parameters<typeof orders.onMatch>[0]) {
      orders.onMatch(rows)
      if (!values.listeners) return
      const counts = listenerCounts(rows)
      windows += counts.windows
      checked += counts.checked
      for (const what of ['matched', 'fired'] as const) {
        for (const [key, n] of Object.entries(counts[what])) {
          const name = key.split(':')[0]
          const totals = byEvent[name] ??= { matched: 0, fired: 0 }
          totals[what] += n
          const print = byPrint[key] ??= { matched: 0, fired: 0 }
          print[what] += n
        }
      }
    },
  }
  let cases = 0, steps = 0, failures = 0
  for (const [suite, run] of Object.entries(suites)) {
    const result = run(options)
    console.log(JSON.stringify({ suite, ...result }))
    cases += result.total
    steps += result.decisions
    failures += result.total - result.matched
  }
  // One extra legal branch per missing first choice among distinct prints
  // in the authored scenarios. Keep the frontier bounded for reproducibility.
  const alternatives = orders.alternatives()
  if (alternatives.length) {
    const check = reactionCases(alternatives, plan => plan.replay(), true)
    const result = check(options)
    console.log(JSON.stringify({ suite: 'alternate_orders', ...result }))
    cases += result.total
    steps += result.decisions
    failures += result.total - result.matched
  }
  console.log(JSON.stringify({ orderCoverage: orders.summary() }))
  if (values.listeners) console.log(JSON.stringify({ listenerCoverage: { checked, windows, byEvent, byPrint } }))
  console.log(JSON.stringify({ cases, steps, failures, runStartOrderPairs: orders.pairs('runStart') }))
}
