// Maintainer-only instrumentation, never loaded by the reader or normal CI.
// Observe actual decisions in the synthetic rules tests, including isolated
// generator tests. Also sample rules that settle without yielding a question.
import { registerHooks } from 'node:module'
import { appendFileSync, readFileSync } from 'node:fs'
import { basename, join } from 'node:path'

if (!process.env.RECOVERY_DIR) throw Error('Use tests/recovery/freeze.mjs')

registerHooks({ load(url, context, next) {
  if (!url.endsWith('/engine/effects.ts')) return next(url, context)
  const source = readFileSync(new URL(url), 'utf8')
    .replace('positions.set(decision, position)', '$&; globalThis.observeOffer?.(decision, position)')
    .replace('return yield* outcome(owners.at(-1)!, settle(state))', 'globalThis.observeSettlement?.(owner, state); $&')
    .replace('return outcome(activity, domain(activity.owner).settle(activity.state))', 'globalThis.observeSettlement?.(activity.owner, activity.state); $&')
  return { format: 'module-typescript', shortCircuit: true, source }
} })

const { archiveBase, archiveStep } = await import('../../server/boardStorage.ts')
const { savePosition } = await import('../../engine/restore/position.ts')
const { PositionLinks } = await import('../../engine/restore/positionLinks.ts')
const { selectionKey } = await import('../../engine/decisionIdentity.ts')
const { Match } = await import('../../engine.ts')
const { validateProgress } = await import('../../engine/restore/progressSchema.ts')

const file = join(process.env.RECOVERY_DIR, basename(process.argv[1]) + '.jsonl')
const seen = new Set()
const key = owner => owner.card ?? '@' + owner.mechanic

function match(g) {
  return {
    seed: g.seed, lists: g.lists, spectators: g.spectators || undefined,
    job: g.heist?.job, intel: g.heist?.setup,
  }
}

let saving = false
function record(g, ids, capture) {
  if (saving || g?.winner || ids.every(id => seen.has(id))) return
  saving = true
  try {
    const item = { match: g && match(g), ...capture() }
    appendFileSync(file, JSON.stringify(item) + '\n')
    ids.forEach(id => seen.add(id))
  } catch (error) {
    // Isolated rule tests can use intentionally partial matches or mocks.
    // Only intact positions qualify. freeze.mjs rejects incomplete coverage.
    if (process.env.DEBUG_RECOVERY) appendFileSync(file + '.errors', ids.join(' ') + ' ' + error.message + '\n')
  } finally {
    saving = false
  }
}

globalThis.observeOffer = (decision, { selection, active, choice }) => {
  if (!decision.options.length || active.some(a => a.owner.mechanic === 'phase-analysis')) return
  const g = selection.g ?? selection.state?.g ?? selection.reactions?.g ?? selection.breach?.g
  if (!(g instanceof Match)) return
  const ids = [selectionKey(choice), ...active.map(a => key(a.owner))]
  record(g, ids, () => {
    const { current, order } = g
    try {
      g.current = decision
      g.order = undefined
      const { bytes } = archiveStep({ frame: g.frame(false), menu: g.menu(), build: 'fixture-v3' },
        { kind: 'opening' }, 0, undefined, g)
      return { frames: [bytes.toString('base64')] }
    } finally {
      g.current = current
      g.order = order
    }
  })
}

globalThis.observeSettlement = (owner, state) => {
  if (owner.mechanic === 'phase-analysis') return
  const g = state.g ?? state.state?.g ?? state.reactions?.g ?? state.breach?.g
  record(g, ['settle:' + key(owner)], () => {
    validateProgress(owner, state)
    const links = new PositionLinks()
    // A few printed rules (e.g. Biawak's quote) operate solely on
    // numbers or referenced cards. Never borrow an unrelated match.
    const board = g && archiveBase(g.frame(false), 0)
    const root = g && savePosition(g, board.boards, links)
    const progress = links.write(state)
    links.finish(progress)
    const image = { schema: 2, deal: g?.dealFingerprint(), root, pieces: links.saveCards() }
    return { settlement: { owner, progress, image, facts: board?.state.facts } }
  })
}

// Only a completed Match.apply can supply a full gameplay fixture. Generator
// rulings above can have no enclosing turn, even when a prompt looks identical.
const apply = Match.prototype.apply
Match.prototype.apply = function (...args) {
  const result = apply.apply(this, args)
  if (!this.winner && !this.program) {
    const { choice, active } = this.decisionState()
    const ids = [selectionKey(choice), ...active.map(a => key(a.owner))]
    record(this, ids.map(k => 'match:' + k), () => {
      const { bytes } = archiveStep({ frame: this.frame(false), menu: this.menu(), build: 'fixture-v3' },
        { kind: 'opening' }, 0, undefined, this)
      return { boundary: ids, frames: [bytes.toString('base64')] }
    })
  }
  return result
}
