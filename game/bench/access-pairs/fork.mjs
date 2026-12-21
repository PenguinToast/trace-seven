// Switch pilots for the remainder of one Runner turn, keeping the Corp and
// engine fixed. Input is one or more game registrations per JSONL file.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { gunzipSync } from 'node:zlib'

const [stock, candidate, restricted, manifest, seed] = process.argv.slice(2)
const { skirmish, loadPilot } = await import(resolve(stock, 'bench/skirmish.ts'))
const { accessOrigin } = await import(resolve(stock, 'engine/pieces.ts'))
const base = await loadPilot(), update = await loadPilot(resolve(candidate, 'ai.ts'))
const symmetric = restricted === '--symmetric'
const limit = symmetric ? undefined : await loadPilot(resolve(restricted, 'ai.ts'))
const hash = value => createHash('sha256').update(JSON.stringify(value)).digest('hex')
const bytes = readFileSync(manifest)
const input = manifest.endsWith('.gz') ? gunzipSync(bytes) : bytes
const face = f => ({ id: f.id ?? f.seenId, rezzed: f.rezzed, counters: f.counters })
function board(view) {
  const { runner: r, corp: c, run } = view
  return {
    clicks: r.clicks, bank: r.credits, runCredits: run.credits, points: r.points, tags: r.tags,
    hand: r.hand.map(f => f.id), rig: view.rig.map(face), corp: c.credits, corpPoints: c.points,
    trashableAccess: r.trashableAccess,
    servers: view.servers.map(s => ({ id: s.id, ice: s.ice.map(face), root: s.root.map(face) })),
    ahead: run.traversal?.iceAhead, noAccess: run.noAccess, noSteal: run.noSteal, noSpend: run.noSpend,
  }
}

function compare(deal) {
  // In the second experiment, sample actual jack-outs by either policy.
  const bit = createHash('sha256').update('fork-path-' + deal.seed).digest().at(-1) & 1
  const takeNew = symmetric && bit === 1, driver = takeNew ? update : base
  let target
  function play(active, forced) {
    const screening = !target
    const runs = [], keys = [], steps = [], accesses = [], seen = new WeakSet()
    const offRun = { access: [], steal: [] }
    let cursor = 0, current, forked = false, end, choice, last
    function start(site) {
      current = { site, access: [], steal: [] }
      runs.push(current)
    }
    function runner(...args) {
      const [v, , memory] = args
      const d = parseInt(v.actions[0].key, 10)
      const next = v.actions.find(a => a.kind === 'continue' && !a.secondary)
      const inspect = !forked && (target ? target.d === d :
        v.phase === 'movement' && v.run && next && v.actions.some(a => a.kind === 'jack-out'))
      const state = inspect && hash([v, memory, keys])
      let pick
      if (screening) {
        pick = driver(...args)
        if (inspect && pick.action.kind === 'jack-out' && pick.itinerary?.visits >= 2) {
          const site = v.run.server, goals = pick.itinerary.goals.filter(g => g !== site)
          if (goals.length) target = { d, state, site, goals, turn: v.turn, board: board(v) }
        }
      } else if (inspect) {
        assert.equal(state, target.state, deal.seed)
        // Restrict just this prompt. Let the pilot save an intent consistent
        // with the forced action, then restore the entire normal menu.
        const action = forced === 'continue' ? next : forced && v.actions.find(a => a.kind === forced)
        if (forced) args[0] = { ...v, actions: [action] }
        pick = active(...args)
        if (forced) assert.equal(pick.action.key, action.key)
      } else {
        const changed = forked && v.active === 'runner' && v.turn === target.turn
        pick = (changed ? active : driver)(...args)
      }
      if (inspect && target?.d === d) {
        assert.equal(v.active, 'runner')
        forked = true
        const { action, reason, itinerary, sequence } = pick
        choice = { kind: action.kind, key: action.key, reason, itinerary, sequence }
        start(target.site)
      }
      if (forked && v.active === 'runner' && v.turn === target.turn)
        steps.push([d, v.runner.credits, v.runner.hand.length, pick.action.label])
      keys.push(pick.action.key)
      return pick
    }
    function observe(match, view) {
      last = match
      const history = match.transcript.seats.runner
      // Automatic Archives batches omit individual log receipts. Count
      // actual accesses and insert them in event order. The observation
      // never reaches either pilot. No instance or rule is shared by arms.
      if (!Object.hasOwn(match, 'noteAccess')) {
        const original = match.noteAccess
        match.noteAccess = function(piece, server) {
          if (forked && match.turn === target.turn)
            accesses.push({ index: history.eventCount, server, id: piece.id,
              from: accessOrigin(piece), fresh: !seen.has(piece) })
          seen.add(piece)
          return original.call(this, piece, server)
        }
      }
      const size = history.eventCount - cursor
      cursor = history.eventCount
      if (!forked || view.turn !== target.turn || view.active !== 'runner') return
      assert(size <= history.events.length)
      if (!view.run && view.side === 'runner' && view.phase === 'action') current = undefined
      for (let i = 0; i <= size; ++i) {
        while (accesses[0]?.index <= cursor - size + i) {
          const a = accesses.shift()
          const dest = a.server && current ? current : offRun
          dest.access.push([a.from, a.id, a.fresh])
        }
        if (i === size) break
        const e = history.events[history.events.length - size + i]
        if (e.kind === 'run' && e.start) start(e.start.server)
        if (current && e.outcome) current.outcome = e.outcome
        if (current && e.access) (current.shown ??= []).push(e.access.from)
        if (current && e.kind === 'trash' && e.side === 'corp')
          (current.trashed ??= []).push([e.from, e.id])
        if (e.kind === 'steal') (current ?? offRun).steal.push([e.from, e.id])
      }
      // Capture wins on the first breach even if the game ended before
      // returning control for a second run. Use the engine's actual winner.
      if (match.winner && current) current.winner = match.winner
      const r = match.runner
      end = { points: r.points, bank: r.credits, grip: r.hand.length, tags: r.tags,
        winner: match.winner ?? undefined, condition: match.winCondition ?? undefined }
    }
    let finish
    try {
      finish = skirmish(deal.seed, deal, { corp: base, runner }, 'hard', false, { observe })
    } catch (err) {
      if (err.cause?.message !== 'Possible stall') throw err
      assert(!forked || last.turn > target.turn, 'Unfinished comparison turn')
      finish = { winner: null, condition: 'stall', turns: last.turn, runnerPoints: last.runner.points }
    }
    assert.equal(forked, !!target)
    return { choice, runs, offRun, steps, end, finish, keys: hash(keys) }
  }
  const actual = play(driver)
  if (!target) return
  const baseline = takeNew ? play(base) : actual
  const updated = takeNew ? actual : play(update)
  if (symmetric) {
    const opposite = arm => arm.choice.kind === 'continue' ? 'jack-out' : 'continue'
    return {
      seed: deal.seed, driver: takeNew ? 'updated' : 'baseline', target, baseline, updated,
      forceBase: play(base, opposite(baseline)), forceUpdate: play(update, opposite(updated)),
    }
  }
  const control = play(limit)
  const force = updated.choice.kind !== 'continue' ? play(update, 'continue') : undefined
  return { seed: deal.seed, target, baseline, control, updated, force }
}

for (const line of input.toString().trim().split('\n')) {
  const deal = JSON.parse(line)
  if (seed && deal.seed !== seed) continue
  const record = compare(deal)
  if (record) console.log(JSON.stringify(record))
}
