/** Acting-seat focus paths for the offline native differential verifier.
 * bun bench/rust/focus_trace.ts .neural/ts-129-heads-b/control --start 72 --games 12
 * Default output contains only the sidecar. --oracle embeds the same fields
 * in a privileged expanded trace, including the original compact 8 tensor.
 * --links adds [print, source, target, site, position] for every option.
 * --destinations adds [index, role, applied] for every differing target.
 * --current also checks the entire detached prompt face, if present.
 * --round 1 selects 0001.json and 0001.choices.json in the same directory.
 */
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { parseArgs } from 'node:util'
import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import { auditor, type Workload } from './audit.ts'
import { inspectLinks } from './link_probe.ts'
import { trace } from './oracle.ts'
import { observation, POLICY_LIMIT, RunHistory } from './tensor.ts'

const prints = Object.keys(cards).sort()
type Focus = {
  seat: View['side']; zone: number; row: number; path: string | null; site: number; position: number
  id: string | null; fallback: number[]; links?: [number, number, number, number, number][]
  destinations?: [number, string, boolean][]
  current?: number[]
}

/** The projected UID is resolved before looking up the row's visible print.
 * Row 0 means no focus. A detached focus occupies the slot after zone 17,
 * regardless of whether the compact tensor has a synthetic access there.
 * Previous actions and other facts cannot affect these one-based addresses.
 */
export function focusPath(v: View, opponent: Readonly<Record<string, number>>, withLinks = false,
  withDestinations = false, withCurrent = false): Focus {
  if (withCurrent && !withLinks) throw Error('Current projection requires --links')
  if (withDestinations && !withLinks) throw Error('Destination comparison requires --links')
  if (v.side !== v.decision || !v.decklist || !v.actions.length || v.corp.deckOrder || v.runner.deckOrder)
    throw Error('Expected an acting seat projection')
  const fallback: number[] = []
  const seat = v.side
  const absent = { seat, zone: 0, row: 0, path: null, site: 0, position: 0, id: null, fallback }
  if (!v.focus && !withLinks) return absent
  const { base, focus, links, row } = inspectLinks(v, opponent)
  // inspectLinks independently checks these visible UID-derived addresses
  // against full v2. Never write labels into the actual compact observation.
  const labels: Pick<Focus, 'links' | 'destinations' | 'current'> = withLinks
    ? { links: row.actions.map(a => [a[0], a[2], a[3], a[24], a[25]]) } : {}
  if (withCurrent) labels.current = focus?.zone === 18 ? row.board[focus.slot - 1].slice() : []
  if (withDestinations) {
    // Re-encode the same acting projection with the panel treatment. Keep the
    // independent full labels, recorded menu and subsequent history intact.
    const current = observation(v, opponent, undefined, true, true, true, new RunHistory(), false, true, true)
    const history = current.historyActions ?? current.actions
    labels.destinations = []
    for (const [i, before] of base.actions.entries()) {
      const after = current.actions[i], expected = row.actions[i], { role, face } = links[i].target
      const applied = before[3] !== after[3]
      if (history[i].some((x, k) => before[k] !== x) ||
          after.some((x, k) => x !== (applied && (k === 3 || k === 24 || k === 25) ? expected[k] : before[k])) ||
          (applied && (seat !== 'runner' || before[3] || role !== 'soleRun' || face?.zone !== 14)))
        throw Error('Unexpected destination treatment at option ' + i)
      if (before[3] !== expected[3]) labels.destinations.push([i, role, applied])
    }
  }
  if (!v.focus) return { ...absent, ...labels }
  if (!focus) throw Error('Unresolved projected focus')
  const b = row.board[focus.slot - 1]
  if (b[15] !== 1 || b[1] !== focus.zone) throw Error('Misaligned focus row')
  for (const [i, link] of links.entries()) {
    // An explicit card or access tool can be the very same physical copy.
    // Count only the options that actually need the fallback rule.
    if (link.source.role === 'focus') fallback.push(i)
  }
  return { seat, zone: b[1], row: focus.slot, path: focus.path, site: b[2], position: b[3],
    id: prints[b[0] - 1] ?? null, fallback, ...labels }
}

type Frame = Focus & { seed: string; deal: number; step: number }

/** Every decision has a row, including skipped Continues. The sidecar is
 * computed in the policy callback before the recorded choice is consumed.
 * Never use state, chance, the chosen action or another viewer for a link.
 */
export function* focusTrace(work: Workload, choices: number[][], start: number, games: number,
  oracle = false, withLinks = false, withDestinations = false, withCurrent = false) {
  auditor(work) // Validate the original registrations, without replaying twice.
  if (!Array.isArray(choices) || choices.length !== work.games || !Number.isSafeInteger(start) ||
      !Number.isSafeInteger(games) || start < 0 || games < 1 || start + games > work.games)
    throw Error('Expected a complete archive and valid deal range')
  for (let deal = start; deal < start + games; deal++) {
    const pair = work.pairs[deal % work.pairs.length], picks = choices[deal]
    if (!Array.isArray(picks) || !picks.length || picks.length > POLICY_LIMIT)
      throw Error('Invalid transcript length at deal ' + deal)
    const seed = work.seed + '/' + deal
    const options = { seed: work.seed, index: deal, mode: 'policy' as const, limit: POLICY_LIMIT,
      tensors: oracle, liveIce: true, subroutines: true, captions: true, runHistory: true, accessLinks: true }
    let pending: Frame | undefined
    let step = 0, index = 0
    const policy = (v: View) => {
      const opponent = pair[v.side === 'corp' ? 1 : 0].cards
      pending = { seed, deal, step, ...focusPath(v, opponent, withLinks, withDestinations, withCurrent) }
      if (work.forced_passes && step > 0 && v.actions.length === 1 && v.actions[0].kind === 'continue') return 0
      const pick = picks[index++]
      if (!Number.isSafeInteger(pick) || !v.actions[pick]) throw Error('Invalid choice at ' + seed + '/' + step)
      return pick
    }
    for (const row of trace(pair, options, policy)) {
      if (row.type === 'step') {
        if (!pending || row.step !== pending.step || row.side !== pending.seat)
          throw Error('Unaligned focus at ' + seed + '/' + step)
        yield oracle ? { ...row, focusTrace: pending } : pending
        pending = undefined
        step++
      } else {
        if (row.type === 'end' && (row.truncated || step !== row.step || index !== picks.length))
          throw Error('Incomplete or trailing choices at ' + seed)
        if (oracle) yield row
      }
    }
  }
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({ allowPositionals: true, options: {
    start: { type: 'string', default: '0' }, games: { type: 'string', default: '1' }, oracle: { type: 'boolean' },
    round: { type: 'string', default: '0' }, links: { type: 'boolean' }, destinations: { type: 'boolean' },
    current: { type: 'boolean' },
  } })
  if (positionals.length !== 1) throw Error('Expected a control archive directory')
  if (!values.round || !/^\d{1,4}$/.test(values.round)) throw Error('Expected a round number from 0 through 9999')
  const number = values.round.padStart(4, '0')
  const load = (name: string) => JSON.parse(readFileSync(join(positionals[0], name), 'utf8'))
  for (const frame of focusTrace(load(number + '.json'), load(number + '.choices.json'),
    Number(values.start), Number(values.games), values.oracle, values.links, values.destinations, values.current)) {
    if (!process.stdout.write(JSON.stringify(frame) + '\n')) await once(process.stdout, 'drain')
  }
}
