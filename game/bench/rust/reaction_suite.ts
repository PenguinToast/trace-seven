/** All legal manual timing scenarios. Each probe retains its --case N CLI for diagnosis. */
import { parseArgs } from 'node:util'
import { readFileSync } from 'node:fs'
import { registrationCoverage, type PreventionCounts } from './listener_trace.ts'
import { CURRENT_PROFILE } from './tensor.ts'
import { check as action } from './action_probe107.ts'
import { check as corp } from './corp_probe112.ts'
import { check as credits } from './credits_probe112.ts'
import { check as interrupt } from './interrupt_probe112.ts'
import { check as derez } from './derez_probe.ts'
import { check as trash } from './trash_probe107.ts'
import { check as trash_batch } from './trash_batch_probe.ts'
import { check as runner_trash } from './runner_trash_probe.ts'
import { check as flagship } from './flagship_probe.ts'
import { check as run_start } from './run_start_probe.ts'
import { check as run_end } from './run_end_probe.ts'
import { check as turn } from './turn_probe.ts'
import { check as turn_end } from './turn_end_probe.ts'
import { check as turn_start } from './turn_start_probe.ts'
import { check as install_listener } from './install_listener_probe.ts'
import { check as success } from './success_probe.ts'
import { check as world_tree } from './world_tree_probe.ts'
import { check as nested } from './nested_probe.ts'
import { check as breach } from './breach_probe.ts'
import { check as access } from './access_probe107.ts'
import { check as replacement } from './replacement_probe.ts'
import { check as forced } from './forced_probe.ts'
import { check as score_order } from './score_order_probe.ts'
import { check as score_listener } from './score_listener_probe.ts'
import { check as steal_order } from './steal_order_probe.ts'
import { check as steal_listener } from './steal_listener_probe.ts'
import { check as shared_rez } from './shared_rez_probe.ts'
import { check as encounter } from './encounter_probe.ts'
import { check as breaks } from './break_probe.ts'
import { check as exit } from './exit_probe.ts'
import { check as approach_server } from './approach_server_probe.ts'
import { check as entry } from './entry_probe.ts'
import { check as pass } from './pass_probe.ts'
import { check as rez_window } from './rez_window_probe.ts'
import { check as ob_window } from './ob_window_probe.ts'
import { check as access_encounter } from './access_encounter_probe.ts'
import { check as damage_window } from './damage_window_probe.ts'
import { check as core_damage } from './core_damage_probe.ts'
import { check as expend_damage } from './expend_damage_probe.ts'
import { check as corp_install } from './corp_install_probe.ts'
import { check as install_return } from './install_return_probe.ts'
import { check as tags } from './tag_probe.ts'
import { check as prevention } from './prevention_probe.ts'
import { check as operation_rez } from './operation_rez_probe.ts'
import { check as unleash } from './unleash_probe.ts'
import { check as publicity } from './publicity_probe.ts'
import { check as operation } from './operation_probe.ts'
import { listenerCounts, orderCoverage, physicalOrders, reactionCases } from './reaction_check.ts'
import { barrierPlans, labBarrier } from './rez_order_probe.ts'

const suites = {
  action, corp, credits, interrupt, derez, trash, trash_batch, runner_trash, flagship,
  run_start, run_end, turn, turn_start, turn_end, install_listener, success, world_tree, nested, breach, forced,
  score_order, score_listener, steal_order, steal_listener, entry, encounter, breaks, exit, approach_server, pass, rez_window, shared_rez,
  ob_window, access_encounter, damage_window, core_damage, expend_damage, corp_install, install_return, prevention,
  operation, operation_rez, unleash, publicity, tags, access, replacement,
  lab_barrier: reactionCases(barrierPlans, ({ before, branch }) => labBarrier(before, branch, true).rows),
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { verify: { type: 'string' }, listeners: { type: 'boolean' },
    'current-links': { type: 'boolean' }, 'physical-orders': { type: 'boolean' } } })
  if (!values.verify) throw Error('Expected --verify EXE')
  if (values['physical-orders'] && (!values['current-links'] || !values.listeners))
    throw Error('--physical-orders requires --current-links and --listeners')
  const physical = values['physical-orders'] ? physicalOrders() : undefined
  // Discover branches from the TS menus even if compact 9 cannot encode
  // one of them. Only successful Rust comparisons count toward coverage.
  const branches = orderCoverage(true)
  const orders = values['current-links'] ? orderCoverage() : branches
  let windows = 0, checked = 0, matchedSteps = 0
  const byEvent: Record<string, { matched: number; fired: number }> = {}
  const byPrint: typeof byEvent = {}
  const prevention: PreventionCounts = { windows: 0, eligible: {}, invoked: {} }
  const options = {
    verify: values.verify, quiet: true, listeners: values.listeners, currentLinks: values['current-links'],
    onTrace: values['current-links'] ? branches.onMatch : undefined,
    onMatch(rows: Parameters<typeof orders.onMatch>[0]) {
      orders.onMatch(rows)
      physical?.baseline(rows)
      matchedSteps += rows.length - 2
      if (!values.listeners) return
      const counts = listenerCounts(rows)
      windows += counts.windows
      checked += counts.checked
      if (counts.prevention) {
        prevention.windows += counts.prevention.windows
        for (const what of ['eligible', 'invoked'] as const)
          for (const [key, n] of Object.entries(counts.prevention[what]))
            prevention[what][key] = (prevention[what][key] ?? 0) + n
      }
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
  // A different order can expose a new pair in the following 24 steps.
  // Each branch consumes a previously unseen first choice for a pair of
  // prints. The original suite stops on disagreement.
  let extra = 0, extraMatched = 0, extraSteps = 0
  while (!failures || options.currentLinks) {
    const alternatives = branches.alternatives()
    if (!alternatives.length) break
    const check = reactionCases(alternatives, plan => plan.replay(), true)
    const result = check(options)
    extra += result.total
    extraMatched += result.matched
    extraSteps += result.decisions
    failures += result.total - result.matched
  }
  if (extra) console.log(JSON.stringify({ suite: 'alternate_orders', matched: extraMatched, total: extra, decisions: extraSteps }))
  cases += extra
  steps += extraSteps
  console.log(JSON.stringify({ orderCoverage: orders.summary() }))
  if (values.listeners) {
    const registry = JSON.parse(readFileSync(new URL('./reactions_registry.json', import.meta.url), 'utf8'))
    const registrations = registrationCoverage(registry.on, byPrint, prevention)
    console.log(JSON.stringify({ listenerCoverage: { checked, windows, byEvent, byPrint, prevention, registrations } }))
    if (registrations.audited !== registrations.total) {
      console.error('Untracked listener registrations', registrations.untracked)
      process.exitCode = 1
    }
    // Catch lost scenarios even if the remaining transcripts still agree.
    if (registrations.unfired.length) {
      console.error('Missing listener firings', registrations.unfired)
      process.exitCode = 1
    }
  }
  console.log(JSON.stringify({ cases, steps, failures, ...(options.currentLinks && { tensorProfile: CURRENT_PROFILE, matchedSteps }),
    runStartOrderPairs: orders.pairs('runStart') }))

  // Keep the E424 report separate. No failed or unverified baseline can
  // seed the supplemental sweep or contribute to its coverage.
  if (physical && !process.exitCode) {
    const before = physical.summary(), alternatives = physical.alternatives()
    if (!alternatives.length) throw Error('Expected untested physical reaction orders')
    let matchedSteps = 0, checked = 0, windows = 0
    const check = reactionCases(alternatives, plan => plan.replay(), true)
    const results = check({
      verify: values.verify, quiet: true, currentLinks: true, listeners: true,
      onMatch(rows) {
        physical.checked(rows)
        matchedSteps += rows.length - 2
        const counts = listenerCounts(rows)
        checked += counts.checked
        windows += counts.windows
      },
    })
    const remaining = physical.alternatives().length
    console.log(JSON.stringify({ suite: 'physical_orders', ...results, matchedSteps, checked, windows,
      before, after: physical.summary(), remaining }))
    if (remaining) process.exitCode = 1
  }
}
