import test from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { cards, decks } from '../../catalog.ts'
import { cardPool, publicPrints, currentCardPool, earlyMarketingPool } from '../../engine/cardPool.ts'
import manifest from '../../engine/cardPool2026.json' with { type: 'json' }
import { packBoard } from '../../engine/playback.ts'
import { captureEngine, restoreEngine } from '../../engine/restore/engineState.ts'
import { add, fixture, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function position(game: ReturnType<typeof fixture>) {
  const frame = game.frame()
  const boards = {
    corp: packBoard(frame.corp),
    runner: packBoard(frame.runner),
    ...(frame.omni && { omni: packBoard(frame.omni) }),
  }
  const image = captureEngine(game, boards)
  return {
    image,
    restore: (legacyPool?: number, legacyBuild?: string) =>
      restoreEngine(image, boards, {
        seed: 'rules',
        lists: { corp: decks['starter-corp'].cards, runner: decks['starter-runner'].cards },
        legacyPool,
        legacyBuild,
      }),
  }
}

test('Published card pools are immutable and the latest one matches the playable catalog', () => {
  const digest = createHash('sha256').update(JSON.stringify(manifest)).digest('hex')
  assert.equal(
    digest,
    '9ea9a0ba0698a7df94ca6c6fc7bd9389a5d2d7552ce6c952917da3f856984443',
    'Append a pool version. Rewriting old manifests can change pending decisions.',
  )
  const pool = cardPool({ cardPoolVersion: currentCardPool })
  assert.deepEqual(new Set(pool.all.map(c => c.id)), new Set(Object.keys(cards)))
  assert.deepEqual(pool.subtypes, [...new Set(Object.values(cards).flatMap(c => c.subtypes))].sort())
  for (const c of Object.values(cards))
    for (const format of c.formats) {
      assert.ok(pool.defense(c.id, '', format), c.id + ' • ' + format)
    }
})

test('Catalog growth cannot add options or hidden defense windows to an existing match', t => {
  const g = fixture()
  const naming = add(g, 'targeted_marketing')
  start(g)
  step(g, 'play', naming)
  const before = g.project('corp').actions
  assert.ok(before.some(a => a.id === 'emp_device'))
  const saved = position(g)
  assert.equal(saved.image.root.cardPoolVersion, currentCardPool)
  cards.future_program = { ...cards.corroder, id: 'future_program', subtypes: ['future'] }
  cards.future_upgrade = { ...cards.crisium_grid, id: 'future_upgrade', cost: 100 }
  t.after(() => {
    delete cards.future_program
    delete cards.future_upgrade
  })
  const back = saved.restore()
  const pool = cardPool(back)
  assert.deepEqual(back.project('corp').actions, before)
  assert.ok(!pool.subtypes.includes('future'))
  assert.ok(!pool.defense('future_upgrade', '', 'unlimited'))
  assert.ok(pool.rootPrice < 100)
  saved.image.root.cardPoolVersion = 99999
  assert.throws(() => saved.restore(), /Unknown saved card pool/)
})

test('Early Targeted Marketing decisions pin the smaller pool across branch upgrades and rewinds', () => {
  const g = fixture(),
    naming = add(g, 'targeted_marketing')
  start(g)
  const prior = position(g)
  step(g, 'play', naming)
  const saved = position(g)
  delete saved.image.root.cardPoolVersion
  delete saved.image.root.wire
  delete saved.image.resolution.selection!.constructed
  assert.equal(saved.restore(currentCardPool).cardPoolVersion, currentCardPool)
  const early = saved.restore()
  early.upgradeMenu('old', 2)
  const branch = reopen(early)
  assert.equal(branch.cardPoolVersion, earlyMarketingPool)
  const options = branch.project('corp').actions
  assert.ok(options.some(o => o.id === 'corroder'))
  assert.ok(!options.some(o => o.id === 'emp_device'))
  branch.apply('corp', options.find(o => o.id === 'corroder')!.key)
  assert.equal(reopen(branch).cardPoolVersion, earlyMarketingPool)

  delete prior.image.root.cardPoolVersion
  // Before the decision, only match metadata can identify the earlier
  // public pool. Check resumed matches and both production and local builds.
  for (const ancestor of [
    prior.restore(early.cardPoolVersion),
    prior.restore(undefined, 'last-address/4-8cf0cfd5fe226d40f97f5ef63ac7bbab2df4c7a7'),
    prior.restore(undefined, 'last-address/4-42ec14d8dfa3d1da9c6913c5df14bdca'),
  ]) {
    step(ancestor, 'play', ancestor.corp.hand.find(t => t.id === 'targeted_marketing')!)
    assert.deepEqual(
      ancestor.project('corp').actions.map(o => o.id),
      options.map(o => o.id),
    )
  }
  assert.ok(
    !publicPrints({ cardPoolVersion: early.cardPoolVersion, publicFormat: 'unlimited' }).some(
      c => c.id === 'emp_device',
    ),
  )
})
