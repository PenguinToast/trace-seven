import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, install, live, scored } from '../rulings/corpRulingsHelpers.ts'
import { answer, playOperation, through, turn } from './choices.ts'
import { actions, branches, move } from './driver.ts'

test('Product Recall pays the printed trash cost of the selected asset or upgrade', () => {
  for (const asset of [true, false]) {
    const g = fixture()
    const a = live(g, 'regolith_mining_license'),
      b = live(g, 'ash_2x3zb9cy', a.server)
    const p = asset ? a : b
    playOperation(g, 'product_recall')
    answer(g, p)
    assert.equal(g.corp.credits, 30 + p.card.trash!)
    assert.equal(p.zone, 'discard')
    assert.ok((asset ? b : a).rezzed)
  }
})

for (const id of ['extract', 'back_channels', 'hangeki'])
  test(id + ' resolves the chosen remote card', () => {
    for (const skip of id === 'extract' ? [true, false] : [false]) {
      const g = fixture(true),
        p = install(g, 'offworld_office', 'new')
      install(g, 'offworld_office', 'new')
      p.counters.advancement = 3
      g.flags.runnerTrash = 1
      const op = playOperation(g, id)
      answer(g, skip ? 'decline' : p)
      if (id === 'hangeki') {
        answer(g, 'no')
        assert.ok(g.runner.scored.includes(op))
        assert.equal(p.zone, 'installed')
      } else {
        assert.equal(g.corp.credits, id === 'back_channels' ? 39 : skip ? 33 : 36)
        assert.equal(p.zone, skip ? 'installed' : 'discard')
      }
    }
  })

test('Hangeki allows the Runner to steal the selected agenda instead', () => {
  const g = fixture()
  g.flags.runnerTrash = 1
  const target = install(g, 'offworld_office', 'new')
  install(g, 'ice_wall', 'hq')
  const op = playOperation(g, 'hangeki')
  answer(g, target, 'yes')
  assert.equal(g.project('runner').accessing?.id, target.id)
  answer(g, /Steal/)
  assert.ok(g.runner.scored.includes(target))
  assert.ok(op.marks.removed)
})

for (const id of ['sacrifice', '24_7_news_cycle', 'reboot_24_7_news_cycle'])
  test(id + ' forfeits selected agendas while retaining and using another', () => {
    const g = fixture()
    g.corp.badPub = 2
    const office = scored(g, 'offworld_office')
    scored(g, 'hostile_takeover')
    const count = id.startsWith('reboot') ? 3 : 1
    const forfeits = Array.from({ length: count }, () =>
      scored(g, count > 1 ? 'domestic_sleepers' : 'hostile_takeover'),
    )
    playOperation(g, id)
    answer(g, ...forfeits)
    if (id !== 'sacrifice') answer(g, office)
    assert.equal(g.corp.credits, id === 'sacrifice' ? 31 : 37)
    assert.equal(g.corp.badPub, id === 'sacrifice' ? 1 : 2)
    assert.equal(g.corp.scored.length, 2)
    assert.equal(office.zone, 'scored')
    for (const p of forfeits) assert.ok(!g.corp.scored.includes(p))
  })

test('Media Blitz copies Superconducting Hub instead of an economy agenda', () => {
  const g = fixture()
  const project = add(g, 'superconducting_hub')
  g.addToScore(project, 'runner')
  g.addToScore(add(g, 'offworld_office'), 'runner')
  playOperation(g, 'media_blitz')
  answer(g, project)
  assert.equal(g.handSize('corp'), 7)
})

test('Exchange of Information changes score ownership on both sides', () => {
  const g = fixture()
  const office = scored(g, 'offworld_office'),
    hostile = add(g, 'hostile_takeover')
  scored(g, 'hostile_takeover')
  g.addToScore(hostile, 'runner')
  g.addToScore(add(g, 'hostile_takeover'), 'runner')
  g.runner.tags = 1
  playOperation(g, 'exchange_of_information')
  answer(g, office, hostile)
  assert.ok(g.corp.scored.includes(hostile))
  assert.ok(g.runner.scored.includes(office))
})

for (const site of ['rd', 'hq', 'archives'])
  test('Runner can take or refuse an offer to run ' + site, () => {
    for (const accept of [true, false]) {
      const g = fixture(),
        guard = install(g, 'ice_wall', site)
      const offer = playOperation(g, 'an_offer_you_cant_refuse')
      answer(g, site, accept ? 'yes' : 'no')
      assert.equal(offer.zone === 'scored', !accept)
      if (accept) assert.equal(g.run?.server, guard.server)
    }
  })

test('Subliminal Messaging can be reclaimed at turn start or left in Archives', () => {
  for (const keep of [true, false]) {
    const g = fixture(),
      t = add(g, 'subliminal_messaging', 'discard')
    through(g, () => branches(g).rule.startsWith(t.id))
    answer(g, keep ? 'yes' : 'no')
    assert.equal(t.zone, keep ? 'hand' : 'discard')
  }
})

for (const site of ['hq', 'rd', 'archives'])
  test('Hyoubu ends a successful run on ' + site + ' before breach', () => {
    const g = fixture(true)
    const lockdown = playOperation(g, 'hyoubu_precog_manifold')
    answer(g, site)
    assert.ok(lockdown.marks[site])
    turn(g, 'runner')
    move(g, a => a.kind === 'run' && a.server === site)
    through(g, () => actions(g).some(a => a.pickPurpose === 'psiBid'))
    answer(g, 1, 0)
    assert.ok(g.flags['success:' + site])
    assert.ok(!g.flags['breach:' + site])
  })

test('SYNC Rerouting charges the Runner only on prevention', () => {
  for (const pay of [false, true]) {
    const g = fixture()
    playOperation(g, 'sync_rerouting')
    turn(g, 'runner')
    const credits = g.runner.credits
    move(g, a => a.kind === 'run' && a.server === 'archives')
    answer(g, pay ? 'yes' : 'no')
    assert.equal(g.runner.tags, pay ? 0 : 1)
    assert.equal(g.runner.credits, credits - (pay ? 4 : 0))
  }
})

for (const id of ['housekeeping', 'targeted_marketing', 'death_and_taxes'])
  test(id + ' applies to a Runner install on the following turn', () => {
    const g = fixture()
    const t = add(g, 'cleaver'),
      keep = add(g, 'sure_gamble')
    const other = add(g, 'akamatsu_mem_chip')
    g.runner.credits = 10
    playOperation(g, id)
    if (id === 'targeted_marketing') answer(g, t.card.title)
    turn(g, 'runner')
    const credits = g.corp.credits
    move(g, a => a.kind === 'play' && a.card === t.uid)
    if (id === 'housekeeping') answer(g, keep)
    if (id === 'death_and_taxes') {
      answer(g, 'yes')
      move(g, a => a.kind === 'play' && a.card === other.uid)
      answer(g, 'no')
    }
    assert.equal(t.zone, 'installed')
    assert.equal(keep.zone, id === 'housekeeping' ? 'discard' : 'hand')
    assert.equal(g.corp.credits - credits, id === 'targeted_marketing' ? 10 : id === 'death_and_taxes' ? 1 : 0)
  })

test('Death and Taxes can waive the whole reward when Singularity trashes a root', () => {
  const g = fixture(true)
  const target = install(g, 'pad_campaign', 'new')
  const bernice = install(g, 'bernice_mai', target.server)
  const event = add(g, 'singularity')
  g.runner.credits = 10
  playOperation(g, 'death_and_taxes')
  turn(g, 'runner')
  const credits = g.corp.credits
  move(g, a => a.kind === 'play' && a.card === event.uid)
  through(g, () => branches(g).answers.has('skip-trashes'))
  answer(g, 'skip-trashes')
  assert.equal(target.zone, 'discard')
  assert.equal(bernice.zone, 'discard')
  assert.equal(g.corp.credits, credits)
})
