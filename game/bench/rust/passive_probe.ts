/**
 * The same Open deal with and without removing Chekist Scion's tag. One
 * discount pays for Touch-ups and leaves one click for a normal advance.
 * Only the untagged branch needs a second Double on the next Corp turn.
 *
 * node --experimental-strip-types bench/rust/passive_probe.ts [--verify EXE]
 * Default stdout is private referee JSONL. Both traces stop just after scoring.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const corp: Deck = {
  name: 'Double and tags', format: 'open', side: 'corp', identity: 'gamenet_where_dreams_are_real',
  cards: {
    freedom_of_information: 3, tomorrows_headline: 1, send_a_message: 3, superconducting_hub: 3,
    palisade: 3, manegarm_skunkworks: 3, regolith_mining_license: 3, hedge_fund: 3,
    predictive_planogram: 3, whitespace: 3, ping: 3, tithe: 3, chekist_scion: 3,
    synchrocyclotron: 3, balanced_coverage: 2, touch_ups: 3,
  },
}
const runner: Deck = { ...decks.docklands, format: 'open' }
const agenda = 'freedom_of_information', machine = 'synchrocyclotron', op = 'touch_ups'

export function probe(removeTag: boolean) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid passive probe registrations')
  const spec = { seed: 'double-tags', index: 1595, mode: 'policy' as const, limit: removeTag ? 92 : 61,
    tensors: true, liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }
  const plan = ['hedge_fund', 'chekist_scion', agenda, machine, op, 'advance', op]
  let ran = false
  return Array.from(trace([corp, runner], spec, v => {
    const { side, phase, actions } = v
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (find('rez', machine) >= 0) return find('rez', machine)
    if (find('score', agenda) >= 0) return find('score', agenda)
    if (phase === 'action' && side === 'corp' && v.corp.clicks) {
      const id = plan.shift()
      if (!id) throw Error('Unexpected extra Corp action')
      if (id === 'advance') return find('advance', agenda)
      return find('play', id, id === op || id === 'hedge_fund' ? undefined : 'new')
    }
    if (phase === 'action' && side === 'runner' && v.runner.clicks) {
      if (!ran) {
        ran = true
        return find('run', undefined, 'remote1')
      }
      return find(removeTag && v.runner.tags ? 'remove-tag' : 'credit')
    }
    if (phase === 'access') return actions.findIndex(a => a.access === 'leave')
    if (phase === 'choice') {
      // The four printed types have no public mode. Event is the first
      // alternative in this scripted deal, regardless of its caption.
      if (actions.length === 4 && actions.every(a => !a.pickPurpose && a.mode === undefined)) return 0
      return actions.findIndex(a => a.id === agenda)
    }
    return find('continue')
  }))
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { verify: { type: 'string' } } })
  for (const removeTag of [false, true]) {
    const rows = probe(removeTag)
    const input = rows.map(row => JSON.stringify(row) + '\n').join('')
    if (!values.verify) { process.stdout.write(input); continue }
    const result = spawnSync(values.verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
    if (result.error) throw result.error
    if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
    const r = JSON.parse(result.stdout), steps = rows.length - 2
    const matched = result.status === 1 && r.passed === false && r.games === 1 && r.truncated === 1 &&
      r.prefixSteps === steps && r.checkedTensors === steps && r.differentTensors === 0 &&
      r.mismatched === 0 && r.unsupported === 0
    console.log(JSON.stringify({ removeTag, steps, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
