// From game/: node --experimental-strip-types tests/audit/interactionRoutes.mjs [games [seed]]
// Measure every offer at decisions made via Match.apply, including unchosen
// modes and duplicate copies. This checks routing, not card outcomes or DOM hit testing.
import assert from 'node:assert/strict'
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { spawnSync } from 'node:child_process'
import { Match } from '../../engine.ts'
import { canBreak } from '../../engine/breakPlan.ts'
import { supported } from '../../registry.ts'
import { privateBoard } from '../../server/model.ts'
import { board, cardChoices, discardPrompt, earlyChoicePass, identityButtonActions, panelActions } from '../../ui/table/board.ts'
import { basicOffers } from '../../ui/table/basicOffers.ts'
import { pickDraft } from '../../ui/cards/pickDraft.ts'
import { cardIntent } from '../../ui/table/cardIntent.ts'
import { choiceLabels } from '../../ui/table/choiceLabels.ts'
import { commandLabels } from '../../ui/table/commandLabels.ts'
import { traceOffers } from '../../ui/table/traceBids.ts'
import { amountOffers } from '../../ui/table/amountOffers.ts'

// Prefer special controls to fallback menus when counting. Check the exact
// offer objects, never reconstruct a selection from a name, index or effect.
export function routes(v) {
  const reached = new Map()
  const add = (a, path) => { if (!reached.has(a)) reached.set(a, path) }
  const discard = discardPrompt(v, v.actions)
  const actions = discard ? v.actions.filter(a => !a.discardCount) : v.actions
  if (discard) {
    const hand = v[v.side].hand
    const available = discard.end ? hand : discard.choices
    assert(discard.count <= available.length)
    for (const a of discard.choices) {
      assert(discard.end ? discard.choices.length === 1 : hand.some(f => f.uid === a.card))
      add(a, 'discard')
    }
  }
  const picks = cardChoices(v, actions)
  if (picks?.automatic || picks?.items.length > 4) {
    const items = picks.items.map(item => item.a)
    const notes = choiceLabels(v, items)
    assert.equal(new Set(items.map(a => a.label + ' · ' + (notes.get(a) ?? ''))).size, items.length)
    for (const { a, face, copies } of picks.items) {
      assert.equal(face.uid, a.card || a.key)
      if (a.id && face.id) assert.equal(face.id, a.id)
      add(a, 'chooser')
      for (const copy of copies.slice(1)) {
        assert(a.pickByTitle && copy.pickByTitle && a.id && a.id === copy.id)
        assert(!a.deckPosition && !copy.deckPosition && (!v.pickGroup || v.pickGroup.distinct))
        assert.equal(copy.installCost, a.installCost)
        add(copy, 'equivalent-copy')
      }
    }
  }
  if (v.programInstall && picks && pickDraft(v, picks, [], () => {})?.canCommit) {
    const keep = picks.alternatives.find(a => a.mode === 'decline')
    if (keep) add(keep, 'keep-programs')
  }
  const menu = board(v, actions)
  const pass = earlyChoicePass(v)
  if (pass && v.stops) add(pass, 'timing')
  if (menu.emptyPurge) add(menu.emptyPurge, 'match')
  if (v.phase === 'action' && !v.run && !v.prompt) {
    const { credit, draw, third } = basicOffers(v, menu.primary)
    for (const a of [credit, draw, third]) if (a) add(a, 'basic')
  }
  const offers = actions.filter(a => a.breakQuote)
  const panel = panelActions(v, [...menu.primary, ...menu.extra], {
    automaticPicks: picks?.automatic, breakOffers: offers.length,
  })
  if (panel.trace) {
    const { spends, zero } = traceOffers(panel.trace, actions)
    assert(zero)
    assert.equal(new Set(spends.map(a => a.mode)).size, spends.length)
    for (const a of spends) add(a, 'trace')
  }
  if (panel.picker) {
    const ice = panel.picker
    const eligible = ice.subs.flatMap((s, i) => s.broken || s.fired ? [] : [i])
    for (const i of eligible) {
      const manual = panel.manual.find(a => a.subIndex === i || a.paidSub?.eligible.includes(i))
      if (manual) add(manual, 'subroutine')
    }
    for (const a of panel.manual) if (a.paidSub) {
      assert.equal(a.paidSub.ice, ice.uid)
      assert(a.paidSub.eligible.every(i => eligible.includes(i) &&
        panel.manual.find(o => o.subIndex === i || o.paidSub?.eligible.includes(i)) === a))
    }
    for (const a of offers) {
      assert.equal(a.breakQuote.ice, ice.uid)
      const indices = a.breakQuote.eligible
      assert(indices.every(i => eligible.includes(i)))
      const pick = indices.slice(0, a.breakQuote.exact ?? 1)
      if (canBreak(a.breakQuote, pick) && pick.every((_, i) =>
        offers.some(source => canBreak(source.breakQuote, pick.slice(0, i + 1)))))
        add(a, 'break-picker')
    }
  }
  for (const a of menu.targets.values()) add(a, 'server')
  distinct(v, panel.list)
  const amounts = amountOffers(v, panel.list)
  if (amounts) {
    for (const { action } of amounts.options) add(action, 'amount')
    for (const a of amounts.alternatives) add(a, 'panel')
  } else for (const a of panel.list) add(a, menu.extra.includes(a) ? 'more' : 'panel')

  // Check both quick play and the inspector path used with quick play off.
  const faces = new Set(menu.cards.values())
  if (identityButtonActions(v[v.side], actions).length) faces.add(v[v.side].identity)
  for (const f of faces) {
    const plays = menu.plays.get(f.uid) ?? []
    const fromPile = menu.piles.runner.has(f) || menu.piles.corp.has(f)
    if (fromPile && !plays.length && !f.hosted?.length) continue
    const inHand = v[v.side].hand.includes(f)
    const fast = cardIntent(v, f, plays, { quick: true, inHand, fromPile })
    const review = cardIntent(v, f, plays, { quick: false, inHand, fromPile })
    if (fast?.action) assert(plays.includes(fast.action) && fast.action.card === f.uid)
    if (review?.action) assert.equal(review.action, fast?.action)
    const chosen = board(v, actions, f)
    const { list } = panelActions(v, chosen.primary, { chosen: f, breakOffers: 0 })
    distinct(v, list, f)
    for (const a of list) {
      assert.equal(a.card, f.uid)
      add(a, fromPile ? 'pile' : fast?.action === a ? 'quick' : 'inspect')
    }
    for (const a of chosen.targets.values()) {
      assert.equal(a.card, f.uid)
      add(a, 'destination')
    }
  }
  assert.equal(new Set(v.actions.map(a => a.key)).size, v.actions.length)
  for (const a of v.actions) {
    if (!reached.has(a)) throw Error('No route: ' + JSON.stringify(a))
  }
  return reached
}

function distinct(v, list, chosen) {
  if (list.length < 2) return
  const buttons = list.map(commandLabels(v, list, chosen))
  for (const attr of ['label', 'spoken']) {
    if (new Set(buttons.map(b => b[attr])).size !== list.length)
      throw Error('Indistinguishable choices: ' + JSON.stringify({ buttons, list }))
  }
}

function instrument(dir) {
  const counts = new Map()
  let decisions = 0, failures = 0
  const apply = Match.prototype.apply
  Match.prototype.apply = function (side, key, plan) {
    const v = privateBoard(this.project(side, false), side)
    const result = apply.call(this, side, key, plan)
    if (v.actions.some(a => a.key === key)) {
      decisions++
      try {
        for (const [a, route] of routes(v)) {
          const card = a.id ?? v.focus?.id ?? ''
          const source = a.id ? 'action' : card ? 'focus' : ''
          const row = [card, source, a.kind, route].join(',')
          counts.set(row, (counts.get(row) ?? 0) + 1)
        }
      } catch (e) {
        if (++failures <= 5) console.error(process.argv[1], side, v.phase, v.prompt, v.focus?.id, e)
      }
    }
    return result
  }
  process.on('exit', () => writeFileSync(join(dir, String(process.pid)),
    JSON.stringify({ counts: [...counts], decisions, failures })))
}

function measure() {
  const dir = mkdtempSync(join(tmpdir(), 'nr-interaction-'))
  const cases = ['engine', 'rulings', 'puzzles', 'story', 'ui'].map(folder => 'tests/' + folder + '/*.test.ts')
  const sources = [['--test', '--test-reporter=dot', ...cases]]
  if (process.argv[2]) sources.push(['fuzz.ts', ...process.argv.slice(2)])
  try {
    for (const args of sources) {
      const { error, status } = spawnSync(process.execPath, ['--experimental-strip-types', '--import', import.meta.url, ...args],
        { env: { ...process.env, NR_ROUTE_DIR: dir }, stdio: ['ignore', process.stderr, process.stderr] })
      if (error || status !== 0) throw error ?? Error('Audit suite failed')
    }
    const counts = new Map()
    let decisions = 0, failures = 0
    for (const file of readdirSync(dir)) {
      const part = JSON.parse(readFileSync(join(dir, file), 'utf8'))
      decisions += part.decisions
      failures += part.failures
      for (const [row, n] of part.counts) counts.set(row, (counts.get(row) ?? 0) + n)
    }
    const missing = new Set(supported)
    console.log('card,source,action,route,offers')
    for (const row of [...counts.keys()].sort()) {
      console.log(row + ',' + counts.get(row))
      missing.delete(row.split(',')[0])
    }
    for (const id of [...missing].sort()) console.log(id + ',,,,0')
    console.error({ decisions, failures, offers: [...counts.values()].reduce((a, b) => a + b, 0),
      referencedCards: supported.size - missing.size, unreferenced: missing.size })
    if (!decisions || failures) process.exitCode = 1
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}
if (process.env.NR_ROUTE_DIR) instrument(process.env.NR_ROUTE_DIR)
else if (import.meta.main) measure()
