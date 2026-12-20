import test from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { cards, decks, rebootIds } from '../../catalog.ts'
import { cardPool, publicPrints, soloCardFormat, currentCardPool } from '../../engine/cardPool.ts'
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
    restore: (cardPoolVersion?: number) =>
      restoreEngine(image, boards, {
        seed: 'rules',
        lists: { corp: decks['starter-corp'].cards, runner: decks['starter-runner'].cards },
        cardPoolVersion,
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
  const nsg = Object.values(cards).filter(c => !rebootIds.has(c.id))
  assert.deepEqual(new Set(pool.all.map(c => c.id)), new Set(nsg.map(c => c.id)))
  assert.deepEqual(pool.subtypes, [...new Set(nsg.flatMap(c => c.subtypes))].sort())
  for (const c of nsg)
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

test('An unversioned Complete Image choice keeps its original Runner menu on restore', () => {
  const g = fixture()
  const image = add(g, 'complete_image')
  g.move(add(g, 'send_a_message'), 'scored', 'runner')
  start(g)
  g.flags.lastSuccess = 1
  step(g, 'credit')
  step(g, 'play', image)
  const saved = position(g)
  delete saved.image.root.cardPoolVersion
  delete saved.image.root.wire
  assert.equal(saved.restore(currentCardPool).cardPoolVersion, currentCardPool)
  const old = saved.restore()
  old.upgradeMenu('old', 2)
  const branch = reopen(old)
  assert.equal(branch.cardPoolVersion, 1)
  assert.equal(cardPool(branch).all.length, 613)
  const options = branch.project('corp').actions
  assert.ok(options.every(o => cards[o.id!].side === 'runner' && cards[o.id!].type !== 'identity'))
  branch.apply('corp', options.find(o => o.id === 'sure_gamble')!.key)
  assert.equal(reopen(branch).cardPoolVersion, 1)
})

test('Reboot names, defenses and mixed tables are pinned without widening legacy pools', () => {
  const format = 'history:reboot-new_normal:'
  const game = { cardPoolVersion: 8, publicFormat: soloCardFormat(format, format) }
  assert.equal(game.publicFormat, format)
  const pool = cardPool(game)
  const names = publicPrints(game).map(c => c.id)
  assert.equal(createHash('sha256').update(names.join(' ')).digest('hex'),
    'f7599166fe4676a667226f2304d94435be0c677a81877ace3337f1c8b6e440c7',
    'Do not reorder an existing edition’s public choices.')
  assert.ok(pool.includesDesign('reboot_account_siphon', format))
  assert.ok(!pool.has('account_siphon'))
  assert.ok(!pool.has('reboot_blaze'))
  assert.ok(pool.defense('reboot_hokusai_grid', '', format))
  assert.ok(!cardPool({ cardPoolVersion: 8 }).has('reboot_hokusai_grid'))
  assert.throws(() => cardPool({ ...game, cardPoolVersion: 7 }), /Unknown saved format/)
  const mixed = soloCardFormat(format, 'standard')
  assert.equal(soloCardFormat('standard', format), mixed)
  const combined = publicPrints({ ...game, publicFormat: mixed })
  assert.ok(combined.includes(cards.account_siphon) && combined.includes(cards.reboot_account_siphon))
  assert.ok(!combined.includes(cards.reboot_consolidation))
})
