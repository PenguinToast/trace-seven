// bun play.mjs FIXED_GAME RUNNER_GAME REGISTRATIONS [SEED [--trace]]
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const [stock, current, manifest, seed, mode] = process.argv.slice(2)
const { skirmish, loadPilot } = await import(resolve(stock, 'bench/skirmish.ts'))
const { validate } = await import(resolve(stock, 'catalog.ts'))
const { accessOrigin } = await import(resolve(stock, 'engine/pieces.ts'))
const corp = await loadPilot(resolve(process.env.CORP_GAME ?? stock, 'ai.ts'))
const runner = await loadPilot(resolve(current, 'ai.ts'))
const ash = 'ash_2x3zb9cy'
const watched = new Set([ash, 'ben_musashi', 'old_hollywood_grid', 'red_herrings', 'strongbox'])
for (const line of readFileSync(manifest, 'utf8').trim().split('\n').filter(Boolean)) {
  const game = JSON.parse(line)
  if (seed && game.seed !== seed) continue
  for (const side of ['corp', 'runner']) assert.deepEqual(validate(game[side]), [])
  const installed = new Set(), rezzed = new Set(), taxes = [], traces = []
  const psi = game.seed.startsWith('server-guard-v2-') ? [] : undefined
  const actions = createHash('sha256'), trashed = [], pending = []
  let cursor = 0, latest, last, run, steals = 0, persistentViews = 0
  function observe(match, view, pick) {
    last = match
    const d = parseInt(pick.action.key, 10)
    actions.update(JSON.stringify([view.side, pick.action.key]))
    if (view.side === 'runner' && view.servers.some(s => s.persistentUpgrades?.some(id => watched.has(id))))
      persistentViews++
    for (const s of match.servers) for (const p of s.root) {
      if (!watched.has(p.id)) continue
      installed.add(p.id)
      if (p.rezzed) rezzed.add(p.id)
    }
    // Track the actual modifiers on each accessed agenda. The engine
    // retains some modifiers until the run ends after their source is
    // trashed. Never send this observation to the pilot.
    const history = match.transcript.seats.runner
    if (!Object.hasOwn(match, 'noteAccess')) {
      const note = match.noteAccess
      match.noteAccess = function(p, server) {
        note.call(this, p, server)
        const at = { index: history.eventCount }
        pending.push(at)
        if (p.card.type !== 'agenda') return
        const sources = [], persistent = []
        for (const mod of ['stealCost', 'stealNet', 'stealClicks', 'noSteal'])
          this.mod(mod, p, undefined, (q, value) => {
            if (watched.has(q.id) && value > 0) {
              sources.push(q.id)
              if (this.run?.persistent?.includes(q)) persistent.push(q.id)
            }
          })
        if (!sources.length) return
        at.tax = { turn: this.turn, server: accessOrigin(p), id: p.id,
          sources, persistent, bank: this.runner.credits, clicks: this.runner.clicks,
          grip: this.runner.hand.length, stolen: false }
        taxes.push(at.tax)
      }
    }
    const count = history.eventCount - cursor
    cursor += count
    assert(count <= history.events.length)
    for (let i = 0; i <= count; i++) {
      // The previous steal and the following access can share a prompt.
      while (pending[0]?.index <= cursor - count + i) {
        latest = pending.shift().tax
        if (latest) latest.d = d
      }
      if (i === count) break
      const e = history.events[history.events.length - count + i]
      if (e.kind === 'psi') psi?.push({ d, id: e.id, corp: e.corp, runner: e.runner })
      if (e.kind === 'run' && e.start) {
        // A successful Sneakdoor Beta run can trigger an Ash on HQ.
        run = { d, sites: view.side === 'runner' ? view.servers : [], guards: new Map() }
      }
      if (e.kind === 'trace' && e.id === ash) {
        assert(run)
        const server = view.run?.server
        const root = run.sites.find(s => s.id === server)?.root
        const known = root?.some(f => f.uid === e.uid && (f.id ?? f.seenId) === ash) ?? null
        const trace = { turn: view.turn, d, server, corp: e.corp, runner: e.runner, blocked: e.success,
          start: run.d, known, removed: false }
        run.guards.set(e.uid, trace)
        traces.push(trace)
      }
      if (e.kind === 'trash' && watched.has(e.id) && e.zone === 'installed') {
        trashed.push(e.id)
        const guard = run?.guards.get(e.uid)
        if (guard) guard.removed = true
      }
      if (e.kind === 'steal') {
        steals++
        if (latest && latest.id === e.id && latest.server === e.from && latest.turn === view.turn)
          latest.stolen = true
      }
    }
    if (!match.run) run = undefined
  }
  let result
  try {
    result = skirmish(game.seed, game, { corp, runner }, 'hard', mode === '--trace', { observe })
  } catch (error) {
    if (error.cause?.message !== 'Possible stall') throw error
    result = { winner: null, condition: 'stall', turns: last.turn }
  }
  console.log(JSON.stringify({ seed: game.seed, card: game.card, ...result, actions: actions.digest('hex'),
    installed: [...installed], rezzed: [...rezzed], taxes, traces, steals, trashed, persistentViews, psi }))
}
