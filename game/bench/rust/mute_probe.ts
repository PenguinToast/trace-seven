/**
 * One legal Open deal per resource. Rez Klevetnik protecting HQ on the
 * Runner's first turn and play through the start of their next turn.
 *
 * node --experimental-strip-types bench/rust/mute_probe.ts --verify EXE
 * node --experimental-strip-types bench/rust/mute_probe.ts --card the_artist
 * Default stdout is privileged oracle JSONL. Each prefix is 96 decisions.
 */
import { spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { parseArgs } from 'node:util'
import { cards, decks, validate, type Deck } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const resources = Object.keys(cards).filter(id => cards[id].type === 'resource').sort()
const ice = 'klevetnik'
const corp: Deck = {
  name: 'Klevetnik replay', identity: decks.built.identity, side: 'corp', format: 'open',
  cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    klevetnik: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
    napd_cordon: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
  },
}

// Select an ordinary shuffle containing both cards. The policy sees only
// the acting seat's projection once the replay starts.
function opening(runner: Deck, id: string) {
  const seed = 'e78/' + id
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  for (let index = 0; index < 256; index++) {
    const g = new Match(seed + '/' + index, corp, runner, undefined, undefined, false, 'open', timing, 'headless')
    if (g.runner.hand.some(p => p.id === id) && g.corp.hand.some(p => p.id === ice)) return { seed, index }
  }
  throw Error('Missing opening for ' + id)
}

export function probe(id: string) {
  if (!resources.includes(id)) throw Error('Expected a resource: ' + id)
  const { unity, telework_contract, ...list } = decks.docklands.cards
  const runner: Deck = {
    ...decks.docklands, format: 'open',
    cards: { ...list, pennyshaver: 3, docklands_pass: 3, mayfly: 3, [id]: 3 },
  }
  // A title already in the base list otherwise leaves the deck one short.
  if (list[id]) runner.cards.t400_memory_diamond = 3
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid suppression probe registrations for ' + id)

  const spec = { ...opening(runner, id), mode: 'policy' as const, limit: 96, tensors: true,
    liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }
  let placed = false, installed = false, attacked = false
  let blanked = false, persisted = false, restored = false
  const rows = Array.from(trace([corp, runner], spec, v => {
    const { side, phase, actions } = v
    const find = (kind: string, card?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!card || a.id === card) && (!server || a.server === server))
    const target = v.rig.find(p => p.id === id)
    if (target?.suppressed?.source === ice) {
      if (target.suppressed.until === 'nextCorpTurn') blanked = true
      if (blanked && target.suppressed.until === 'corpTurn') persisted = true
    } else if (persisted && target && v.active === 'runner') restored = true

    if (phase === 'mulligan') return find('keep')
    if (side === 'corp' && v.focus?.id === ice && phase === 'choice') return find('select', id)
    if (find('rez', ice) >= 0) return find('rez', ice)
    if (phase === 'action' && v[side].clicks) {
      if (side === 'corp' && !placed) {
        placed = true
        return find('play', ice, 'hq')
      }
      if (side === 'runner' && !installed) {
        installed = true
        return find('play', id)
      }
      if (side === 'runner' && !attacked) {
        attacked = true
        return find('run', undefined, 'hq')
      }
    }
    if (phase === 'choice') {
      const decline = actions.findIndex(a => a.answer === false || a.mode === 'decline')
      if (decline >= 0) return decline
    }
    for (const kind of ['continue', 'pass', 'credit', 'end-turn']) if (find(kind) >= 0) return find(kind)
    return 0
  }))
  if (!restored || rows.length !== spec.limit + 2) throw Error('Missing suppression or recovery for ' + id)
  return rows
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { card: { type: 'string' }, verify: { type: 'string' } } })
  for (const id of values.card === undefined ? resources : [values.card]) {
    const rows = probe(id)
    const input = rows.map(r => JSON.stringify(r) + '\n').join('')
    if (!values.verify) {
      if (!process.stdout.write(input)) await once(process.stdout, 'drain')
      continue
    }
    const result = spawnSync(values.verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
    if (result.error) throw result.error
    if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
    const r = JSON.parse(result.stdout), steps = rows.length - 2
    const matched = result.status === 1 && r.passed === false && r.games === 1 && r.truncated === 1 &&
      r.prefixSteps === steps && r.checkedMenus === steps && r.checkedStates === steps + 1 &&
      r.checkedTensors === steps && r.differentTensors === 0 && r.mismatched === 0 && r.unsupported === 0
    console.log(JSON.stringify({ id, steps, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
