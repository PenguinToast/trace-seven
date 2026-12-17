/**
 * Swap a remote's ice as A Teia, then follow the first-install prompt back
 * to a real Runner action. These are legal Open prefixes, not full games.
 *
 * node --experimental-strip-types bench/rust/teia_probe.ts --card tatu_bola --variant stack
 * node --experimental-strip-types bench/rust/teia_probe.ts --verify .neural/progress-e36.exe
 *
 * Default stdout is privileged oracle JSONL, including compact-5 observations.
 */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

const teia = 'a_teia_ip_recovery', yagi = 'project_yagi_uda', tatu = 'tatu_bola', mitra = 'mitra_aman'
const corp: Deck = { name: 'A Teia swap', identity: teia, side: 'corp', format: 'open', cards: {
  send_a_message: 3, project_yagi_uda: 3, orbital_superiority: 1, superconducting_hub: 3,
  tatu_bola: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mitra_aman: 3,
  napd_cordon: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
} }
const runner: Deck = { ...decks.docklands, format: 'open' }

// Fixed legal shuffles. Each has Flyswatter for the other remote and
// Palisade for the swap. The Tatu-Bola deal also has Mayfly in the grip.
const openings = { [yagi]: 8, [tatu]: 84, [mitra]: 404 }
type Source = keyof typeof openings
type Variant = 'stack' | 'replace' | 'new' | 'decline' | 'jack' | 'double' | 'archive' | 'agenda'
type Plan = { card: Source; variant: Variant }
export const scenarios: Plan[] = []
for (const card of [yagi, tatu, mitra] as const) {
  for (const variant of ['stack', 'replace', 'new', 'decline'] as const) scenarios.push({ card, variant })
  if (card !== mitra) scenarios.push({ card, variant: 'agenda' })
}
scenarios.push({ card: yagi, variant: 'jack' }, { card: yagi, variant: 'double' }, { card: mitra, variant: 'archive' })

function script({ card, variant }: Plan) {
  const stats = { setup: -1, run: -1, swaps: [] as number[], offer: -1, replace: -1, jack: [] as number[], boundary: -1 }
  const guard = card === tatu ? tatu : 'tithe'
  const open = variant === 'new' || variant === 'archive'
  const needed = variant === 'double' ? 5 : 4
  let step = -1, installed = false, support = false, advances = 0, mayfly = false, discarded = false
  function choose(v: View) {
    step++
    const { actions, phase, side } = v
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    const decline = () => actions.findIndex(a => a.mode === 'decline')
    const pick = (id: string) => find('select', id)
    if (v.focus?.id === teia && phase === 'choice') {
      if (stats.run < 0) {
        stats.setup = step
        return open ? decline() : pick('flyswatter')
      }
      if (stats.offer >= 0) throw Error('Second A Teia prompt in one turn')
      stats.offer = step
      if (variant === 'decline' || variant === 'double') return decline()
      if (variant === 'agenda') return pick(card === tatu ? 'send_a_message' : 'superconducting_hub')
      // Mitra returns the old ice to the zone of the replacement. If the
      // swap used Archives, that old ice is not an HQ install candidate.
      return pick(variant === 'archive' ? 'flyswatter' : guard)
    }
    if (side === 'corp') {
      if (card === mitra && find('rez', mitra) >= 0) return find('rez', mitra)
      if (card === yagi && advances === needed && find('score', yagi) >= 0) return find('score', yagi)
      if (phase === 'action' && v.corp.clicks) {
        if (!installed) {
          installed = true
          return find('play', guard, 'new')
        }
        if (!support && card !== tatu) {
          support = true
          return find('play', card, card === mitra ? 'remote1' : open ? 'new' : 'remote2')
        }
        if (card === yagi && advances < needed && find('advance', yagi) >= 0) {
          advances++
          return find('advance', yagi)
        }
        if (variant === 'archive' && !discarded && v.corp.hand.length < 6) return find('draw')
      }
      if (actions[0].pickPurpose === 'discard') {
        if (variant === 'archive' && !discarded) {
          discarded = true
          return pick('palisade')
        }
        return actions.findIndex(a => a.id !== 'palisade' && a.id !== 'flyswatter')
      }
      if (v.run) {
        if (card !== mitra && !stats.swaps.length && find('rez', guard) >= 0) return find('rez', guard)
        if (card === yagi && find('ability', yagi) >= 0 &&
            (v.run.phase === 'encounter-ice' || variant === 'double' && stats.jack.length === 1))
          return find('ability', yagi)
        if (phase === 'choice') {
          if (v.focus?.id === mitra) return actions.findIndex(a => a.answer === true)
          if (stats.offer >= 0 && pick('flyswatter') >= 0 && v.focus?.id === guard) {
            stats.replace = step
            return variant === 'replace' ? pick('flyswatter') : decline()
          }
          // Yagi first asks for the outgoing board copy. The replacement
          // prompt is a separate decision, as with Tatu-Bola and Mitra.
          const outgoing = v.servers.find(s => s.id === 'remote1')?.ice[0]?.uid
          if (card === yagi && outgoing && actions[0].card === outgoing) return 0
          stats.swaps.push(step)
          if (variant === 'archive') return actions.findIndex(a => a.id === 'palisade' &&
            v.corp.discard.some(f => f.uid === a.card))
          return pick(stats.swaps.length === 1 ? 'palisade' : guard)
        }
      }
    } else {
      if (phase === 'action' && v.runner.clicks && !v.run) {
        if (stats.run >= 0) {
          stats.boundary = step
          return find('credit')
        }
        if (card === tatu && !mayfly) {
          mayfly = true
          return find('play', 'mayfly')
        }
        if ((card !== yagi || v.corp.scored.some(f => f.id === yagi)) && (variant !== 'archive' || v.turn >= 2)) {
          stats.run = step
          return find('run', undefined, 'remote1')
        }
      }
      if (card === tatu && find('dynamic-ability', 'mayfly') >= 0) return find('dynamic-ability', 'mayfly')
      if (actions[0].pickPurpose === 'jackOut') {
        stats.jack.push(step)
        return actions.findIndex(a => a.answer === (variant === 'jack'))
      }
    }
    for (const kind of ['keep', 'continue', 'pass', 'credit', 'end-turn']) if (find(kind) >= 0) return find(kind)
    throw Error('Unexpected ' + card + '/' + variant + ' decision at step ' + step)
  }
  return { stats, choose }
}

export function probe(plan: Plan, tensors = false) {
  const { card, variant } = plan
  if (!scenarios.some(s => s.card === card && s.variant === variant)) throw Error('Unknown A Teia scenario')
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length) throw Error('Invalid A Teia lists')
  const spec = { seed: 'teia', index: openings[card], mode: 'economy' as const }
  const { choose, stats } = script(plan)
  const choices: number[] = []
  for (const row of trace([corp, runner], { ...spec, limit: 175 }, choose)) {
    if (row.type === 'step') choices.push(row.choice)
    if (stats.boundary >= 0) break
  }
  const count = variant === 'double' ? 2 : 1
  if (stats.setup < 0 || stats.run < 0 || stats.swaps.length !== count || stats.offer <= stats.swaps[0] ||
      stats.jack.length !== (card === yagi ? count : 0) || stats.boundary <= stats.offer)
    throw Error('Incomplete A Teia probe ' + card + '/' + variant + ' ' + JSON.stringify(stats))
  let i = 0
  const options = { ...spec, limit: choices.length, tensors, liveIce: tensors, subroutines: tensors, captions: tensors }
  const rows = Array.from(trace([corp, runner], options, () => choices[i++]), row =>
    row.type === 'game' ? { ...row, mode: 'teia', target: card, variant, ...stats } : row)
  const end = rows.at(-1)!
  if (end.type !== 'end' || !end.truncated || end.step !== choices.length) throw Error('Expected a truncated prefix')
  return { rows, stats, steps: end.step }
}

function verify(executable: string, plan: Plan, result: ReturnType<typeof probe>) {
  const input = result.rows.map(row => JSON.stringify(row) + '\n').join('')
  const p = spawnSync(executable, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
  if (p.error) throw p.error
  if (!p.stdout) throw Error('Verifier failed: ' + p.stderr)
  const r = JSON.parse(p.stdout)
  const stop = r.firstUnsupported ?? r.ruleFailures[0], tensor = r.tensorFailures[0]
  // A prefix alone must never be reported as a validated complete game.
  if (p.status !== 1 || r.passed !== false || r.games !== 1 || r.steps !== result.steps ||
      r.truncated + r.unsupported + r.mismatched !== 1 || !!stop === !!r.truncated ||
      ![r.prefixSteps, r.checkedTensors, r.differentTensors].every(n => Number.isInteger(n) && n >= 0) ||
      r.prefixSteps > r.checkedTensors || r.checkedTensors > result.steps || r.differentTensors > r.checkedTensors ||
      (r.truncated && r.prefixSteps !== result.steps) || !!tensor !== !!r.differentTensors)
    throw Error('Inconsistent verifier report for ' + plan.card + '/' + plan.variant)
  return { ...plan, ...result.stats, steps: result.steps, prefix: r.prefixSteps, checked: r.checkedTensors,
    matchedPrefix: !!r.truncated && !tensor,
    stop: stop && { step: stop.step, reason: stop.reason ?? Object.keys(r.first).join(', ') }, tensor }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    card: { type: 'string' }, variant: { type: 'string' }, verify: { type: 'string' },
    'rules-only': { type: 'boolean' },
  } })
  if (values.verify && values['rules-only']) throw Error('Verification requires tensors')
  const selected = scenarios.filter(p => (!values.card || p.card === values.card) &&
    (!values.variant || p.variant === values.variant))
  if (!selected.length) throw Error('No matching A Teia scenarios')
  const digest = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex')
  const verifier = values.verify && digest(values.verify)
  const reports = []
  for (const plan of selected) {
    const result = probe(plan, !values['rules-only'])
    if (values.verify) reports.push(verify(values.verify, plan, result))
    else for (const row of result.rows)
      if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
  }
  if (values.verify) {
    if (verifier !== digest(values.verify)) throw Error('Verifier changed during probe')
    const matchedPrefixes = reports.filter(r => r.matchedPrefix).length
    console.log(JSON.stringify({ verifier, cases: reports.length, matchedPrefixes, reports }))
    if (matchedPrefixes !== reports.length) process.exitCode = 1
  }
}
