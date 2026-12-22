/** E1470. Compare the actual policy bytes across a private HQ selection.
 * Use a timing-12 game archive with the E1170 encoder. No training. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import type { Side } from '../../../types.ts'
import { openEngine } from './catalog_oracle.ts'
import { checkVisible } from './catalog_preflight.ts'
import { checkFrame, encoder, profile, visibleInstalls } from './expanded_catalog.ts'

async function verify(root: string) {
  const { Match, catalog, ext } = await openEngine(root)
  const { Piece }: typeof import('../../../engine/api.ts') =
    await import(pathToFileURL(resolve(root, 'engine/api.ts')).href)
  const { policyObservation, RunHistory, words } = await encoder(ext)
  const decks = { corp: catalog.decks['starter-corp'], runner: catalog.decks['starter-runner'] }

  function sample(mode: 'full' | 'headless', second: boolean) {
    const g = new Match('rules', decks.corp, decks.runner, undefined, undefined, false, undefined, undefined, mode)
    // Inject a scored host and a public condition as in the upstream ruling.
    // Both possible stored cards come from the same actual registered hand.
    function add(id: string) {
      const card = catalog.cards[id]
      const p = new Piece({ id, card, owner: card.side, uid: g.uid(), installed: -1,
        zone: 'hand', counters: {}, marks: {} })
      g[p.owner].hand.unshift(p)
      return p
    }
    const host = add('glenn_station')
    g.move(host, 'scored')
    g.host(host, add('political_graffiti'))
    function step(kind: string, uid?: string) {
      const seat = g.actingSeat
      const action = g.project(seat).actions.find(a => a.kind === kind && (!uid || a.card === uid))
      assert.ok(action, [kind, seat, g.project(seat).phase, ...g.project(seat).actions.map(a => a.kind)].join('/'))
      g.apply(seat, action.key)
    }
    function encode(side: Side) {
      assert.equal(g.actingSeat, side)
      const v = visibleInstalls(g.project(side))
      checkVisible(v, ext.map)
      const opponent = decks[side === 'corp' ? 'runner' : 'corp'].cards
      const row = policyObservation(v, opponent, undefined, profile, new RunHistory())
      const packed = words(row)
      checkFrame(packed, side, v.actions.length)
      const index = row.board.findIndex(r => r[1] === 9 && r[0] === ext.map.index(host.id))
      assert.ok(index >= 0, 'missing host')
      const hosted = row.board.filter(r => r[1] === 17 && r[20] === index + 1)
      assert.deepEqual(hosted.map(r => r[0]), [ext.map.index('political_graffiti'),
        side === 'corp' ? ext.map.index(secret.id) : 0])
      return createHash('sha256').update(packed).digest('hex')
    }
    step('keep')
    step('keep')
    for (let i = 0; g.project('corp').phase !== 'action'; i++) {
      assert.ok(i < 16)
      step('continue')
    }
    const first = g.corp.hand[0]
    const secret = second ? g.corp.hand.find(p => p.id !== first.id)! : first
    assert.ok(secret)
    const privateUid = secret.uid
    step('ability', host.uid)
    step('select', secret.uid)
    const corp = encode('corp')
    step('credit')
    step('credit')
    for (let i = 0; g.actingSeat !== 'runner' || g.project('runner').phase !== 'action'; i++) {
      assert.ok(i < 16)
      const options = g.project(g.actingSeat).actions
      const next = options.find(a => ['end-turn', 'start-turn', 'continue'].includes(a.kind))
      assert.ok(next, options.map(a => a.kind).join('/'))
      step(next.kind)
    }
    const held = g.project('runner').corp.scored[0].hosted!
    assert.equal(held.length, 2)
    assert.equal(held[1].id, undefined)
    // Moving a card out of hidden HQ can replace its instance handle.
    assert.notEqual(held[1].uid, privateUid)
    return { corp, runner: encode('runner') }
  }
  const pair = [false, true].map(other => {
    const full = sample('full', other)
    assert.deepEqual(sample('headless', other), full)
    return full
  })
  assert.equal(pair[0].runner, pair[1].runner)
  assert.notEqual(pair[0].corp, pair[1].corp)
  return pair
}

if (import.meta.main) console.log(JSON.stringify(await verify(process.argv[2])))
