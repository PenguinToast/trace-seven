// Standalone reference fixture for tests/server/priorOutcomes.test.ts.
// The archived index chooses the TS input only. Rust locates the physical
// card and its terms on the restored board without using that index.
import { strict as assert } from 'node:assert'
import { createHash } from 'node:crypto'
import { writeFileSync } from 'node:fs'
import { decks } from '../../../../catalog.ts'
import { planHeist } from '../../../../heist/model.ts'
import { heistDeal } from '../../../../heist/setup.ts'
import { archiveStep, expandArchive, readStored } from '../../../../server/boardStorage.ts'
import { eventRef, eventsSince } from '../../../../engine/eventWindow.ts'
import { deal, restorePosition } from '../../../../server/recording.ts'

const fields = [
  'kind', 'server', 'id', 'mode', 'answer', 'access', 'card', 'pickPurpose',
  'target', 'abilityMode', 'creditCost', 'clickCost', 'sub', 'dynamic', 'breakCount',
]
// Hash semantic choices in their original order and the physical game at
// each boundary. Opaque receipt handles and localized captions have their
// own native round-trip tests. They are not stable across implementations.
const menuFields = [...fields, 'serverInstall', 'programInstall', 'programTargets',
  'runTargets', 'poolAfter', 'breakQuote', 'discardCount']
const present = (row, keys) => Object.fromEntries(keys.filter(k => row[k] != null).map(k => [k, row[k]]))
const state = ['turn', 'active', 'decision', 'phase', 'window', 'run', 'runSource',
  'accessing', 'priorAccess', 'archivesRevealed', 'effectChoices', 'focus', 'rig', 'servers', 'heist']
const omitted = new Set(['label', 'labelMessage', 'summary', 'summaryMessage', 'warning', 'warningMessage',
  'installedThisTurn', 'rowId', 'playedRunEvent'])
function facts(view, actions) {
  const cascades = view.cascades?.map(row => present(row, ['seq', 'ice', 'rows', 'complete']))
  const line = [view.corp, view.runner, present(view, state), cascades ?? null, actions.map(a => present(a, menuFields))]
  const stable = JSON.stringify(line, (_, value) => value && typeof value === 'object' && !Array.isArray(value)
    ? Object.fromEntries(Object.keys(value).filter(k => !omitted.has(k)).sort().map(k => [k, value[k]])) : value)
  return createHash('sha256').update(stable).digest('base64url')
}
function digest(value) {
  const canonical = JSON.stringify(value, (_, v) => v && typeof v === 'object' && !Array.isArray(v)
    ? Object.fromEntries(Object.keys(v).sort().map(k => [k, v[k]])) : v)
  return createHash('sha256').update(canonical).digest('base64url')
}

// Resolve legacy EventRefs on the event that owns each identity. The
// destination fingerprint binds the decision, typed fact and source.
// Independent signatures or caption insertion cannot change a link.
function journal() {
  const anchors = new Map()
  const invocations = new Map()
  let eventCount = 0
  function capture(view, decision) {
    const events = eventsSince(view, { eventCount })
    assert.equal(events.length + eventCount, view.eventCount)
    eventCount = view.eventCount
    return digest(events.map(event => {
      const { at, offset, eventId, owner, ownerEvent, revealAt, revealEvent, action, cause, ...fact } = event
      if (action) {
        const { key, ...terms } = action
        fact.action = terms
      }
      const { event: parent, playEvent, ...origin } = cause
      fact.cause = origin
      if (fact.access?.from === 'archives') {
        // Both of these deals start with one agenda and an automatic
        // tail. The prompt is already checked in the board digest. The
        // canonical event includes the entire physical access count.
        assert.equal(fact.access.index, 1)
        assert.equal(fact.access.total, 1)
        assert.equal(view.accessing.id, fact.access.id)
        assert.equal(view.accessing.total, fact.access.total)
        const site = view.servers.find(s => s.id === 'archives')
        assert.equal(site.root.length, 0)
        fact.access = { ...fact.access, total: view.corp.discard.length }
      }
      const links = {}
      for (const [key, ref] of Object.entries({ parent, playEvent, ownerEvent, revealEvent })) {
        if (ref == null) continue
        const target = anchors.get(ref)
        assert.ok(target, 'Unresolved ' + key)
        links[key] = [target.identity, !!action && target.action === action.key]
      }
      const ref = eventRef(view, event)
      assert.ok(ref && !anchors.has(ref))
      const identity = digest([decision, fact])
      anchors.set(ref, { identity, action: action?.key })
      if (action) {
        if (!invocations.has(action.key)) invocations.set(action.key, [])
        invocations.get(action.key).push(identity)
      }
      return [fact, links]
    }))
  }
  return { capture, groups: () => digest([...invocations.values()].map(digest).sort()) }
}

const balance = p => [p.credits, p.clicks, p.points, p.hand.length, p.deck.length, p.discard.length]
const registration = d => ({ identity: { id: d.identity }, format: d.format })
const fixtures = []
for (const [seed, c, r, moves, winner, condition] of [
  ['oracle-5', 'starter-corp', 'starter-runner', 79, 'corp', 'flatline'],
  ['oracle-2', 'mirror', 'docklands', 90, 'corp', 'flatline'],
  ['oracle-1', 'built', 'conduit', 104, 'runner', 'points'],
  ['oracle-4', null, null, 167, 'runner', 'bonusSecured'],
]) {
  const heist = c ? undefined : planHeist('docklands_pass', 1, 1, 'warehouse')
  const { corp, runner, setup } = c ? { corp: decks[c], runner: decks[r] } : heistDeal(heist, seed)
  const match = {
    id: seed, seed, version: 'prior', branch: 0, heist, setup,
    seats: { corp: { deck: corp }, runner: { deck: runner } },
  }
  let g = deal(match), previous, base
  Reflect.deleteProperty(g, 'timingVersion')
  const lines = []
  const history = journal()
  const metadata = { seed, lists: g.lists, job: heist?.job }
  for (let rev = 0; rev < moves; rev++) {
    assert.equal(g.winner, undefined)
    const move = previous ? { kind: 'private', actor: previous } : { kind: 'opening' }
    const { bytes } = archiveStep({ frame: g.frame(), menu: g.menu() }, move, rev, base, g)
    base = expandArchive(readStored(bytes), rev, base)
    g = restorePosition(base, match)
    const seat = g.actingSeat
    const index = createHash('sha256').update(seed + '/' + rev).digest().readUInt32BE() % g.menu().length
    const actions = g.project(seat).actions
    const offer = actions[index]
    const action = present(offer, fields)
    const view = g.project('omni')
    const digest = facts(view, actions)
    lines.push([seat, balance(g.corp), balance(g.runner), action, digest, history.capture(view, digest)])
    g.apply(seat, g.wireKey(index))
    previous = seat
  }
  assert.equal(g.winner, winner)
  assert.equal(g.winCondition, condition)
  fixtures.push({ match: metadata, corp: registration(corp), runner: registration(runner), winner, condition, invocations: history.groups(), lines })
}

// Keep a compact, reviewable line per decision.
const render = ({ lines, ...rest }) =>
  JSON.stringify(rest).slice(0, -1) + ',"lines":[\n' + lines.map(line => '  ' + JSON.stringify(line)).join(',\n') + '\n]}'
writeFileSync(new URL('prior.json', import.meta.url), '[\n' + fixtures.map(render).join(',\n') + '\n]\n')
