// Read only the synthetic, seat-filtered output of this build's Rust tests.
// Exercise the real client before reshaping a board for replay. Otherwise
// restoring a log here could accidentally bypass the live decoder.
import assert from 'node:assert/strict'
import { createReadStream, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import french from '../data/languages/fr.json' with { type: 'json' }
import { eventByRef } from '../engine/eventWindow.ts'
import { english, validMessageData } from '../engine/messages.ts'
import { visitCaptions } from '../engine/recordedMessages.ts'
import { packBoard } from '../engine/playback.ts'
import { checkStoredBoard } from '../engine/replayBoard.ts'
import { language } from '../ui/i18n/translator.ts'
import { decodeLiveFrame, decodeLiveView } from '../ui/liveMessages.ts'
import type { View } from '../types.ts'
import { checkLedger } from './audit/nativeLedger.ts'
import { gameplayTranslations } from './audit/gameplayKeys.ts'
import { panelAbilitySources } from '../ui/table/abilitySources.ts'
import { preventionMenu } from '../ui/table/encounterOffers.ts'
import { moveMessage, readPlaybackMove, validPlaybackMove } from '../engine/playbackMove.ts'
import { breakQuotes } from './ui/replayQuotes.ts'
import type { Message } from '../engine/messageFormat.ts'
import { renderDecision } from './audit/decisionPanel.ts'

const { ChoiceNotice } = await import('../ui/table/PriorityChoice.tsx')
const { translate } = language('fr', french)
const coverage = new Set<string>()
const scenarios = new Set<string>()
let boards = 0, panels = 0, moves = 0

const builtIn = language('en')
const translated = gameplayTranslations()
const keys = new Set<string>()
function checkKey({ key, args }: Message) {
  assert.notEqual(key, '@legacy', 'Native view supplied a legacy caption')
  if (!keys.has(key) && key !== '@card' && key !== '@join' && /[a-z]/i.test(key.replace(/\{\w+\}/g, '')) && !builtIn.hasKey(key)) {
    translated(key)
    keys.add(key)
  }
  for (const part of Object.values(args ?? {})) if (typeof part === 'object') checkKey(part)
}

function message(value: unknown, field = 'message') {
  assert(validMessageData(value) && value.key.trim(), `Missing or malformed message (${field})`)
  checkKey(value)
  assert(translate(value).trim(), `Empty translated message (${field})`)
}

function checkDecision(view: View) {
  // Check optional controls too, including menus hidden behind a disclosure.
  visitCaptions(view, (row, text, key, required) => {
    if (required || row[key] !== undefined || row[text] !== undefined) {
      message(row[key], String(key))
      assert.equal(typeof row[text], 'string', `Caption was not restored (${String(text)})`)
    }
  }, action => {
    if (action.terms !== undefined) message(action.terms.effect)
    for (const value of [action.costExplanation, action.amountOffer?.heading, action.amountOffer?.preview,
      action.terms?.cost, action.terms?.detail, action.terms?.prevention?.gain])
      if (value !== undefined) message(value)
  })
  for (const menu of [view.actions, view.responses, view.prepare?.actions, view.nextActions]) {
    if (!menu?.length) continue
    assert(menu.every(row => typeof row.key === 'string' && row.key), 'Missing action key')
    assert.equal(new Set(menu.map(row => row.key)).size, menu.length, 'Duplicate action key')
  }
  for (const controls of [view.unavailable, view.nextUnavailable])
    for (const rows of Object.values(controls ?? {})) for (const row of rows) message(row.reason)
  for (const reason of Object.values(view.prohibitedRuns ?? {})) message(reason, 'prohibitedRuns')
  for (const part of view.splitEffects ?? []) message(part, 'splitEffects')

  const early = view.earlyChoice
  if (early !== undefined) {
    assert(early && early.id && ['open', 'queued', 'interrupted'].includes(early.state))
    // A fallback in the current UI must not hide a bad producer from CI.
    if (early.state === 'open') assert(!('answer' in early))
    else message(early.answer, 'earlyChoice.answer')
    coverage.add(`${view.side}/${early.state}`)
  }
  const movement = view.movementChoice
  if (movement !== undefined) {
    assert(movement && ['open', 'queued', 'interrupted'].includes(movement.state))
    if (movement.state === 'open') assert(!('choice' in movement))
    else assert(['continue', 'jack-out'].includes(movement.choice))
    coverage.add(`movement/${movement.state}`)
  }
  // The panel can suppress a notice while displaying another question.
  // Render it directly as well, including while the other seat is acting.
  if (early || movement) {
    const notice = renderToStaticMarkup(createElement(ChoiceNotice, { view, deciding: false }))
    assert.equal(!!notice, (early ?? movement)!.state !== 'open')
  }
}

function check(group: string, role: string, view: View) {
  assert(!Object.hasOwn(view, 'log') && view.logMessages && view.logMessages.every(line => line.raw === undefined && !('variant' in line)),
    'Expected compact log from Rust')
  visitCaptions(view, (row, text) => {
    assert(!Object.hasOwn(row, text), `Unexpected pre-rendered caption (${String(text)})`)
  })
  const restored = group === 'restored' || group === 'resumed' || group === 'rewatched'
  decodeLiveFrame(restored ? { value: { view } } : { snapshot: { view } })
  assert.equal(view.log?.length, view.logMessages.length)
  for (const player of [view.corp, view.runner])
    assert.equal(Array.isArray(player.deckOrder), role === 'omni', 'Incorrect deck visibility')
  if (group === 'observer') {
    assert(!view.earlyChoice && !view.movementChoice && !view.actions.length && !view.responses?.length &&
      !view.prepare && !view.nextActions?.length && !view.nextAction, 'Private controls in observer view')
  } else assert.equal(view.side, role)
  if (view.breakActivations) assert(role === 'runner' || role === 'omni', 'Disclosed private break activations')
  // An unpaid prohibition and an actual removal both survive compaction.
  // A peer never receives the Runner's private access receipt.
  const prior = view.priorAccess
  if (role === 'corp' || role === 'public') assert(!prior, 'Private access receipt exposed')
  if (role === 'runner') {
    const blocked = 'Can’t steal · you can’t pay net damage as a cost.'
    if (view.pickHintMessage && english(view.pickHintMessage) === blocked) {
      assert(!view.actions.some(a => a.access === 'steal'))
      coverage.add('blocked/' + group)
    }
    if (prior?.id === 'obokata_protocol' && prior.summary === blocked) coverage.add('unpaid/' + group)
    if (prior?.id === 'marilyn_campaign' && prior.summary === 'Removed from game with Salsette Slums · paid 3₡') {
      coverage.add('removed/' + group)
    }
  }
  checkDecision(view)
  checkLedger(group, role, view)
  for (const line of view.logMessages) checkKey(line.message)
  if (view.actions.some(a => a.terms?.prevention || a.pickPurpose === 'preventDamage')) {
    const menu = preventionMenu(view.actions, view.incomingDamage)
    assert.ok(menu && view.focus?.id, 'Incomplete prevention choice')
    for (const { terms } of menu.offers) assert.ok(terms.prevention, 'Missing prevention terms')
  }
  const sources = panelAbilitySources(view, view.actions)
  for (const a of view.actions) {
    const tool = a.accessSource && a.mode !== 'skip-faceup'
    if (!tool && !a.kind.endsWith('ability') && a.kind !== 'expend' && !a.trigger) continue
    const id = tool ? a.accessSource : a.id ?? view[view.side].hand.find(f => f.uid === a.card)?.id
    const uid = tool ? a.accessUid : a.card
    const source = sources.get(a)
    assert.ok(id && source?.id === id && (!uid || source.uid === uid), 'Missing ability source: ' + a.label)
  }
  // The recording reader independently checks events, payments and links,
  // accounting for references that predate the visible window.
  checkStoredBoard({ ...packBoard(view), actions: [] })
  for (const row of view.resources ?? []) {
    if (row.action?.id !== 'pinhole_threading' || row.sourceId !== 'manegarm_skunkworks' || row.amount !== -3) continue
    assert(row.cause?.kind === 'event')
    const payment = eventByRef(view, row.cause.event)
    assert(payment?.kind === 'effect' && payment.type === 'payment')
    assert.deepEqual(payment.cause, { kind: 'card', id: row.sourceId })
    assert(view.logMessages.some(line => line.cause?.kind === 'card' && line.cause.id === row.sourceId))
    coverage.add(`access/${group}/${role}`)
  }
  if (group !== 'observer' && (view.actions.length || view.earlyChoice || view.movementChoice ||
      view.responses || view.prepare || group === 'delivered' || group === 'rewatched')) {
    renderDecision(view, 'Native view')
    panels++
  }
  if (view.actions.length) coverage.add(`menu/${group}/${role}`)
  coverage.add(`${group}/${role}`)
}

// Only the server knows the selected command. Read its actual replay fact,
// including bundled rows and prices that cannot be inferred from a menu.
function checkMove(group: string, role: string, wire: unknown) {
  const sample = group === 'replacement'
    ? wire as { before: View; after: View; move: unknown; number: number } : undefined
  const fact = sample ? sample.move : wire
  assert(validPlaybackMove(fact), 'Invalid native replay move: ' + JSON.stringify(fact))
  const move = readPlaybackMove(fact)
  assert(move.kind !== 'opening' && move.kind !== 'legacy')
  const before = sample && decodeLiveView(sample.before)
  const label = moveMessage(move, before)
  message(label)
  if (move.kind === 'choice' && move.mode === 'order' && move.amount && move.source && 'id' in move.source && move.source.id === 'heimdall_1_0') {
    assert.equal(english(label), 'Heimdall 1.0 · Order · #' + move.amount)
    coverage.add('rank/' + move.amount)
  }
  if (move.kind === 'choice' && move.mode === 'keep') {
    assert(move.rowBreaker && 'id' in move.rowBreaker && move.rowBreaker.uid)
    assert.match(english(label), /^Trash .* · .* · Break all except #\d+$/)
    coverage.add('keep')
  }
  if (move.kind === 'trash' && 'id' in move.card && move.card.id === 'marilyn_campaign' && move.credits === 3 && !move.source) {
    assert.equal(english(label), 'Trash Marilyn Campaign · 3₡')
    coverage.add('paidTrash')
  }
  if (move.kind === 'steal' && 'id' in move.card && move.card.id === 'napd_contract' && move.credits === 4 && !move.accessCost && !move.clicks) {
    assert.equal(english(label), 'Steal NAPD Contract · 4₡')
    coverage.add('paidSteal')
  }
  if (sample && before) {
    assert.equal(before.side, role)
    assert.equal(move.actor, 'corp')
    const oldRow = before.servers.find(s => s.id === 'hq')!.ice
    const newRow = decodeLiveView(sample.after).servers.find(s => s.id === 'hq')!.ice
    assert.equal(oldRow.length, 2)
    if (role === 'runner') {
      assert.deepEqual(move, { kind: 'private', actor: 'corp' })
      assert(oldRow.every(f => !f.id))
    } else {
      assert(move.kind === 'install')
      assert.deepEqual(move.removed, [{ id: 'ice_wall', uid: oldRow[sample.number - 1].uid }])
      assert.equal(newRow[0].uid, oldRow[2 - sample.number].uid)
      assert.equal(english(label), 'Install Archer · HQ · Trash #' + sample.number + ' Ice Wall · 1₡')
    }
    coverage.add('replacement/' + role + '/' + sample.number)
  } else {
    assert.equal(move.actor, role)
    if (group === 'break') {
      assert(move.kind === 'break' && move.breaker && 'id' in move.breaker && 'id' in move.ice)
      const { actor, kind, breaker, ice, clicks, ...terms } = move
      assert(breaker.uid && ice.uid && breaker.uid !== ice.uid)
      assert.equal(clicks, 0)
      assert.deepEqual({ ice: ice.id, ...terms }, breakQuotes[breaker.id as keyof typeof breakQuotes])
      coverage.add('break/' + breaker.id)
    } else if (group === 'ordered') {
      assert(move.kind === 'order' && !move.deck && role === 'runner')
      const details = move.targets.map(t => {
        assert('instruction' in t && t.id === 'algo_trading' && t.uid)
        const text = english(t.instruction)
        assert.match(text, /^Algo Trading · (Credit pool → Place 0–3₡|Place 2₡)$/)
        return text
      })
      assert.equal(new Set(details).size, details.length)
      assert.equal(english(label), 'Resolve in order · ' + details.join(' → '))
      assert.doesNotMatch(JSON.stringify(move), /fundDeposit|fundInterest|triggerPart|triggerSubject/)
      coverage.add('ordered/' + details.length)
    } else if (group === 'reply') {
      assert(move.kind === 'choice' && role === 'runner' && move.source && 'id' in move.source && move.source.uid && move.reply)
      const id = move.source.id
      const n = move.amount ?? Number(move.answer)
      const text = english(label).split(' · ').slice(1).join(' · ')
      if (id === 'algo_trading') assert.equal(text, 'Credit pool → Place ' + n + '₡')
      else if (!n) assert.equal(text, 'Decline')
      else if (id === 'medium' || id === 'pretty_mary_da_silva') assert.equal(text, 'Access +' + n)
      else assert.equal(text, 'Spend ' + n + ' power counter' + (n === 1 ? '' : 's') + ' · Access +' + n)
      assert(english(label).endsWith(' · ' + text))
      coverage.add('reply/' + id + '/' + n)
    } else if (group === 'pick') {
      assert(move.kind === 'select' && move.targets.length === 1)
      const target = move.targets[0]
      if (role === 'runner') {
        if ('id' in target) {
          assert(target.uid && target.id === 'palisade')
          assert.equal(move.purpose, 'derez')
          assert.equal(english(label), 'Derez · Palisade')
          coverage.add('pick/derez')
        } else {
          assert.deepEqual(target, { server: 'rd', zone: 'ice', position: 1 })
          assert.equal(move.purpose, undefined)
          assert.match(english(label), /^Select /)
          coverage.add('pick/hidden')
        }
      } else {
        assert('id' in target && target.uid)
        assert.equal(move.purpose, target.id === 'offworld_office' ? 'forfeit' : 'trash')
        assert.match(english(label), move.purpose === 'forfeit' ? /^Forfeit / : /^Trash /)
        coverage.add('pick/' + move.purpose)
      }
    } else if (group === 'boost') {
      assert(move.kind === 'counter-pump' && move.strengthGain === 2 && move.counter === 'power')
      assert.equal(english(label), 'Propeller · Spend 1 power counter for +2 strength')
    }
    coverage.add(group + '/' + role)
  }
  moves++
}

const dir = process.argv[2]
assert(dir, 'Supply a fresh TRACE7_WIRE_DIR from the Rust suites')
for (const file of readdirSync(dir).filter(name => name.endsWith('.jsonl'))) {
  const lines = createInterface({ input: createReadStream(join(dir, file)), crlfDelay: Infinity })
  for await (const line of lines) {
    const [test, group, role, view] = JSON.parse(line)
    try {
      if (['playback', 'replacement', 'boost', 'break', 'ordered', 'pick', 'reply'].includes(group)) {
        checkMove(group, role, view)
        continue
      }
      check(group, role, view)
    } catch (error) {
      throw new Error(`${test} (${group}, ${role}, ${view.phase})`, { cause: error })
    }
    scenarios.add(test)
    boards++
  }
}

// Fail closed if either suite, either seat or a family of decisions vanished.
for (const group of ['menu/live', 'menu/restored', 'menu/decision', 'menu/resumed', 'menu/movement', 'playback',
  'delivered', 'rewatched', 'access/live', 'access/restored'])
  for (const seat of ['corp', 'runner']) assert(coverage.has(`${group}/${seat}`), `Missing ${group}/${seat}`)
for (const seat of ['corp', 'runner']) for (const n of [1, 2])
  assert(coverage.has(`replacement/${seat}/${n}`), `Missing replacement ${seat}/${n}`)
for (const id of Object.keys(breakQuotes)) assert(coverage.has('break/' + id), 'Missing break quote for ' + id)
for (const group of ['live', 'restored']) for (const result of ['blocked', 'unpaid', 'removed'])
  assert(coverage.has(result + '/' + group), 'Missing ' + result + ' access in ' + group)
for (const term of ['keep', 'paidTrash', 'paidSteal', 'rank/1', 'rank/2', 'rank/3'])
  assert(coverage.has(term), 'Missing recorded access or ordering decision ' + term)
assert(coverage.has('boost/runner'), 'Missing counter boost')
for (const [id, options] of Object.entries({
  algo_trading: [0, 3], nyashia: [0, 1], the_twinning: [0, 1, 2], medium: [0, 1, 2], pretty_mary_da_silva: [0, 1],
})) for (const n of options) assert(coverage.has('reply/' + id + '/' + n), 'Missing recorded reply for ' + id + '/' + n)
for (const key of ['ordered/1', 'ordered/2', 'pick/forfeit', 'pick/trash', 'pick/derez', 'pick/hidden'])
  assert(coverage.has(key), 'Missing replay choice ' + key)
for (const key of ['corp/open', 'corp/queued', 'corp/interrupted', 'runner/open', 'runner/queued', 'runner/interrupted',
  'movement/open', 'movement/queued', 'movement/interrupted', 'observer/public', 'observer/omni'])
  assert(coverage.has(key), `Missing ${key}`)
console.log(`Checked ${boards} native boards, ${moves} replay moves, ${panels} panels and ${keys.size} gameplay keys from ${scenarios.size} Rust tests`)
