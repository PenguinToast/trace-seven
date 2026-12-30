import assert from 'node:assert/strict'
import test from 'node:test'
import { authorMove, boardMove } from '../../liveMove.ts'
import { bundlePlan } from '../../puzzles/bundle.ts'
import type { MovePlan } from '../../types.ts'
import { examples } from './examples.ts'

const board = { servers: [] }
const key = '17.' + 'a'.repeat(43)

test('live qualifiers preserve the signed key while puzzle selections travel separately', () => {
  const plans: [string, MovePlan][] = [
    ['', {}],
    ['', { trashInstalled: [] }],
    ['review-programs/', { reviewPrograms: true }],
    ['review-programs/', { reviewPrograms: 'program' }],
    ['host/', { iceHost: 'ice' }],
    ['host/', { rigHost: 'rig' }],
    ['run/', { runServer: 'archives' }],
    ['keep-turn/', { keepTurnPass: true }],
    ['approach/', { passOnApproach: true }],
    ['fund/', { fundingPlan: [{ source: 'pool', amount: 0 }] }],
    ['pick/', { pickKeys: [key] }],
    ['order/', { orderKeys: [key] }],
    ['discard/', { discards: ['card'] }],
    ['reverse-groups/', { reverseGroups: true }],
    ['archives/', { archives: { quote: 'q'.repeat(43), picks: [{ key, source: 'bank' }] } }],
  ]
  for (const [prefix, plan] of plans) {
    assert.deepEqual(boardMove(board, key, plan), { key: prefix + key, ...plan })
    assert.deepEqual(authorMove(board, key, plan), { key, plan })
  }
  const next = 'next/' + key
  assert.equal(boardMove(board, next, { rigHost: 'rig' }).key, 'host/' + next)
  assert.equal(boardMove(board, next, { trashInstalled: [] }).key, next)
})

test('a portable reply cannot silently choose the first of two bundled selections', () => {
  const view = examples('replayBreak').view('live-breaks-bind-the-chosen/view')
  const action = { ...view.actions[0], card: 'source', runTargets: ['hq'] }
  const run = { runServer: 'hq' }
  assert.deepEqual(bundlePlan(view, action, run, []), run)
  const conflict = { ...run, rigHost: { slot: 'rig.1', id: 'program' } }
  assert.equal(bundlePlan(view, action, conflict, []), undefined)
})

test('an Archives puzzle binds the selected tool copy and verifies its live price', () => {
  const view = examples('replayBreak').view('live-breaks-bind-the-chosen/view')
  view.archivesQuote = 'fresh'
  view.corp.discard = [{ ...view.rig[0], uid: 'operation', id: 'hedge_fund' }]
  const tool = { id: 'cupellation', action: 'host' as const, replace: false, safe: true, price: 1 }
  view.rig = ['a', 'b'].map(uid => ({ ...view.rig[0], uid, id: tool.id }))
  const tools = ['b', 'a'].map(uid => ({ ...tool, uid }))
  const first = { ...view.actions[0], key, card: 'operation', archives: { safe: true, tools } }
  view.actions = [first]
  const bundle = { archives: [{
    target: { id: 'hedge_fund', slot: 'archives.1' }, safe: true,
    source: { id: tool.id, slot: 'rig.2' },
    tools: ['rig.1', 'rig.2'].map(slot => ({ ...tool, slot })),
  }] }
  assert.deepEqual(bundlePlan(view, first, bundle, []), {
    archives: { quote: 'fresh', picks: [{ key, source: 'b' }] },
  })
  tools[0].price++
  assert.equal(bundlePlan(view, first, bundle, []), undefined)
})

test('an Archives puzzle can assign a replacement up to its current remaining allowance', () => {
  const view = examples('replayBreak').view('live-breaks-bind-the-chosen/view')
  view.archivesQuote = 'fresh'
  const tool = { id: 'reboot_archives_interface', action: 'remove' as const, replace: true, safe: true, price: 0, remaining: 2 }
  view.rig = [{ ...view.rig[0], uid: 'source', id: tool.id }]
  view.corp.discard = ['a', 'b', 'c'].map(uid => ({ ...view.rig[0], uid, id: 'hedge_fund' }))
  view.actions = view.corp.discard.map(({ uid }) => ({
    ...view.actions[0], key: key + uid, card: uid, archives: { safe: true, tools: [{ ...tool, uid: 'source' }] },
  }))
  const rows = view.corp.discard.map((card, i) => ({
    target: { id: 'hedge_fund', slot: 'archives.' + (i + 1) }, safe: true,
    source: { id: tool.id, slot: 'rig.1' }, tools: [{ ...tool, slot: 'rig.1' }],
  }))
  const plan = (n: number) => bundlePlan(view, view.actions[0], { archives: rows.slice(0, n) }, [])
  assert.deepEqual(plan(2), { archives: { quote: 'fresh', picks: ['a', 'b'].map(uid => ({ key: key + uid, source: 'source' })) } })
  assert.equal(plan(3), undefined)
  rows[0].tools[0].remaining = 3
  assert.equal(plan(1), undefined)
})

test('conflicting plans cannot lose a qualifier or become an ordinary click', () => {
  const funding = { fundingPlan: [{ source: 'pool', amount: 2 }] }
  for (const encode of [boardMove, authorMove]) {
    const mixed = { ...funding, breakPlan: { ice: 'ice', subs: [0] } }
    // @ts-expect-error Two independent selections cannot accompany a move.
    assert.throws(() => encode(board, key, mixed), /Invalid card selection/)
    // @ts-expect-error An empty replacement list is still a selection.
    assert.throws(() => encode(board, key, { trashInstalled: [], reviewPrograms: true }), /selection/)
    // @ts-expect-error A common prefix does not make two hosts compatible.
    assert.throws(() => encode(board, key, { iceHost: 'ice', rigHost: 'rig' }), /selection/)
    // @ts-expect-error An unrecognized field must never fall back to a plain click.
    assert.throws(() => encode(board, key, { unsupported: true }), /selection/)
  }
})
