import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { reopen } from './driver.ts'
import { attack, choose, resolve, rig, type Outcome } from './iceFixture.ts'

// Subroutines that trash installed cards, charge tolls, or offer alternate costs.
const program = 'corroder'
const two = 'corroder crypsis'
const losses: Record<string, string> = {
  ansel_1_0: program, ansel_2_0: program, anvil: program, archer: two, assassin: program, bloop: two,
  bulwark: program, bumi_1_0: program, cloud_eater: program, cobra: program, colossus: program, conundrum: program,
  enforcer_1_0: 'corroder desperado', grim: program, hagen: 'crypsis', holmegaard: program,
  ichi_1_0: two, ichi_2_0: two, information_overload: program, its_a_trap: program, lab_dog: 'desperado',
  lancelot: program, lycan: program, markus_1_0: program, nebula: program, negotiator: program,
  next_diamond: program, next_gold: program, orion: program, rototurret: program, sagittarius: program,
  sapper: program, sorocaban_blade: 'daily_casts', stavka: two, swordsman: 'crypsis', taurus: 'desperado',
  tithonium: two + ' daily_casts', trebuchet: program, tribunal: two + ' aurora', tyr: program,
  winchester: 'corroder desperado', zed_2_0: 'desperado akamatsu_mem_chip',
}
for (const [id, lossesText] of Object.entries(losses)) test(cards[id].title + ' trashes the chosen installed copies on a run', () => {
  const g = attack(id), targets = lossesText.split(' ').map(id => g.rig.find(t => t.id === id)!)
  resolve(g, { 'install-from-hq-or-archives': 'decline', 'install-corp-card': 'decline' })
  assert.equal(g.rig.length, rig.length - targets.length)
  for (const target of targets) assert.ok(g.runner.discard.includes(target))
  if (id === 'ansel_1_0') {
    assert.equal(g.corp.hand.length, 4)
    assert.equal(g.corp.discard.length, 2)
    assert.deepEqual(g.servers.flatMap(s => [...s.ice, ...s.root]).map(p => p.id), [id])
  }
})

const tolls = [
  ['attini', 3, 2, 'net'], ['pup', 2, 1, 'net'], ['reboot_mastiff', 3, 1, 'net'],
  ['endless_eula', 6, 1, 'end'], ['gold_farmer', 2, 3, 'end'], ['grubber', 2, 3, 'end'],
  ['paywall', 1, 1, 'end'], ['pop_up_window', 1, 1, 'end'], ['reboot_bowstring', 1, 3, 'end'],
  ['data_ward', 1, 3, 'tag'], ['lamplighter', 1, 3, 'tag'], ['swarm', 1, 3, 'trash'],
] as const
for (const [id, rows, price, consequence] of tolls) test(cards[id].title + ' resolves each unpaid toll separately', () => {
  const origin = attack(id === 'swarm' ? { id, counters: { advancement: 1 } } : id)
  for (let skipped = 0; skipped <= rows; skipped++) {
    const g = reopen(origin)
    for (let i = 0; i < rows && g.run; i++) choose(g, i === skipped ? 'resolve' : 'pay')
    resolve(g)
    const unpaid = skipped < rows
    const ended = unpaid && (consequence === 'end' || consequence === 'tag')
    const paid = ended ? skipped : rows - Number(unpaid)
    assert.equal(g.runner.credits, 16 - Number(id === 'paywall') - price * paid)
    assert.equal(!g.run, ended)
    assert.equal(g.runner.tags, Number(unpaid && consequence === 'tag'))
    assert.equal(g.runner.hand.length, 5 - Number(unpaid && consequence === 'net'))
    assert.equal(g.rig.length, rig.length - Number(unpaid && consequence === 'trash'))
  }
})

for (const [id, drawCount] of Object.entries({
  eli_2_0: 1, flywheel: 2, nerine_2_0: 2, piranhas: 1, unsmiling_tsarevna: 2, sleipnir: 1, tapestry: 1, anansi: 1,
})) test(cards[id].title + ' optional draws change HQ and any later hand-size check', () => {
  for (const draw of [false, true]) {
    const g = attack(id)
    const answer = draw ? 'yes' : 'no'
    resolve(g, {
      draw: answer, 'runner-draw': answer, 'shuffle-card-into-rd': draw ? 'adonis_campaign' : 'decline',
      'hq-card': draw ? 'ice_wall' : 'decline'
    })
    assert.equal(g.corp.hand.length, 4 + Number(draw) * (drawCount - Number(id === 'tapestry')))
    if (id === 'piranhas') assert.equal(!g.run, draw)
    if (id === 'sleipnir') assert.equal(g.corp.discard.length, 2 - Number(draw))
    if (id === 'tapestry') assert.equal(g.corp.deck[0].id, draw ? 'ice_wall' : 'hedge_fund')
    if (id === 'anansi') assert.equal(g.runner.hand.length, 1 + Number(draw))
  }
})

for (const id of ['pulse', 'jaguarundi', 'troll', 'turing']) test(cards[id].title + ' keeps the click cost separate from the penalty', () => {
  for (const spend of [true, false]) {
    const g = attack(id, { corp: { scored: ['project_atlas', 'project_atlas'] } })
    resolve(g, { 'spend-clicks-on-ice': spend ? 'spend' : 'resolve' })
    assert.equal(g.runner.clicks, 3 - Number(spend) * (id === 'turing' ? 3 : 1))
    if (id === 'jaguarundi') assert.equal(g.runner.tags, spend ? 1 : 2)
    else assert.equal(!!g.run, spend)
  }
})

for (const n of [1, 2, 3]) test(`Fairchild ${n}.0 mixes pay and trash, then resolves its final subroutine`, () => {
  for (const end of n === 3 ? [true, false] : [false]) {
    const g = attack(`fairchild_${n}_0`)
    choose(g, 'pay')
    assert.equal(g.runner.credits, 16 - n)
    choose(g, 'trash')
    assert.equal(g.runner.credits, 16 - n)
    choose(g, 'desperado')
    if (n === 3) choose(g, end ? 'end' : 'damage')
    resolve(g)
    assert.equal(g.runner.credits, 16 - n)
    assert.ok(!g.rig.some(p => p.id === 'desperado'))
    assert.equal(g.runner.core, Number(n > 1 && !end))
    assert.equal(!g.run, end)
  }
})

for (const id of ['wotan', 'fairchild']) test(cards[id].title + ' stops charging as soon as a subroutine ends the run', () => {
  const accept = id === 'wotan' ? ['spend', 'pay', 'corroder', 'core'] : ['pay', 'pay', 'corroder', 'damage']
  const refuse = ['resolve', 'resolve', 'decline', 'end']
  for (let paid = 0; paid <= 4; paid++) {
    const g = attack(id)
    for (const cost of accept.slice(0, paid)) {
      choose(g, cost)
      assert.ok(g.run)
    }
    if (paid < 4) choose(g, refuse[paid])
    resolve(g)
    assert.equal(!!g.run, paid === 4)
    assert.equal(g.runner.core, Number(paid === 4))
    assert.equal(g.rig.length, rig.length - Number(paid >= 3))
    assert.equal(g.runner.credits, 16 - (id === 'wotan' ? Number(paid >= 2) * 3 : Math.min(paid, 2) * 4))
    assert.equal(g.runner.clicks, id === 'wotan' && paid >= 1 ? 1 : 3)
  }
})

// Each row supplies only the effects of the selected alternative. The other
// resources must be unchanged, including when the first row ends the run.

const alternatives: [string, string, Outcome][] = [
  ['authenticator', 'yes', { tags: 1 }], ['authenticator', 'no', { corp: 2, end: true }],
  ['ballista', 'end', { end: true }], ['ballista', 'trash crypsis', { trash: 'crypsis' }],
  ['biawak', 'decline', { end: true }], ['biawak', 'corroder daily_casts', { trash: 'corroder daily_casts', end: true }],
  ['bloodletter', 'stack', { stack: -2 }], ['bloodletter', 'program crypsis', { trash: 'crypsis' }],
  ['boto', 'decline decline', { hand: -2 }], ['boto', 'decline ice_wall', { hand: -2, hq: -1, end: true }],
  ['data_raven', 'take-tag', { tags: 1 }], ['data_raven', 'end', { end: true }],
  ['funhouse', 'end', { end: true }], ['funhouse', 'take-tag pay', { tags: 1, credits: -4 }],
  ['empiricist', 'decline', { hq: 1, tags: 1, hand: -3 }], ['empiricist', 'project_atlas', { tags: 1, hand: -3 }],
  ['event_horizon', 'resolve crypsis pay', { credits: -3, trash: 'crypsis' }], ['event_horizon', 'pay resolve', { credits: -3, end: true }],
  ['formicary', 'yes', { hand: -2 }], ['formicary', 'no', { end: true }],
  ['hammer', 'daily_casts', { tags: 1, trash: 'daily_casts crypsis' }], ['hammer', 'desperado', { tags: 1, trash: 'desperado crypsis' }],
  ['kamali_1_0', 'decline desperado crypsis', { core: 1, hand: -1, trash: 'desperado crypsis' }],
  ['lionsmane', 'pay no', { hand: -4, credits: -3 }], ['lionsmane', 'resolve yes', { hand: -4, end: true }],
  ['loot_box', 'resolve', { end: true }], ['loot_box', 'pay sure_gamble', { credits: -2, corp: 5, hand: 1, stack: -1 }],
  ['loot_box', 'pay diesel', { credits: -2, hand: 1, stack: -1 }], ['loot_box', 'pay corroder', { credits: -2, corp: 2, hand: 1, stack: -1 }],
  ['meridian', 'score', {}], ['meridian', 'end', { corp: 4, end: true }],
  ['mlinzi', 'mill damage mill', { stack: -6, hand: -2 }],
  ['reboot_red_carpet', 'end', { tags: 2, end: true }], ['reboot_red_carpet', 'pay', { tags: 2, credits: -2 }],
  ['reboot_talent_scout', 'end', { end: true }], ['reboot_talent_scout', 'tag', { tags: 1, click: -1 }],
  ['semak_samun', 'damage', { hand: -3 }], ['semak_samun', 'end', { end: true }],
  ['seraph', 'tag', { credits: -3, tags: 2, hand: -2 }], ['seraph', 'net', { credits: -3, tags: 1, hand: -4 }],
  ['seraph', 'credits', { credits: -6, tags: 1, hand: -2 }], ['tsurugi', 'end', { end: true }], ['tsurugi', 'pay', { corp: -1, hand: -3 }],
]
for (const [id, path, effect] of alternatives) test(cards[id].title + ' resolves ' + path, () => {
  const g = attack(id), installed = [...g.rig]
  for (const answer of path.split(' ')) {
    assert.ok(g.run)
    choose(g, answer)
    assert.equal(g.winner, undefined)
    if (id === 'event_horizon' && answer === 'pay') assert.equal(g.runner.credits, 13)
    if (id === 'event_horizon' && answer === 'resolve' && !effect.end) assert.equal(g.runner.credits, 16)
    if (id === 'lionsmane' && answer === 'pay') assert.equal(g.runner.hand.length, 3)
    if (id === 'mlinzi' && answer === 'damage') assert.equal(g.runner.hand.length, 3)
  }
  resolve(g)
  assert.equal(!g.run, effect.end ?? false)
  assert.equal(g.runner.credits, 16 + (effect.credits ?? 0))
  assert.equal(g.corp.credits, 16 + (effect.corp ?? 0))
  assert.equal(g.runner.tags, effect.tags ?? 0)
  assert.equal(g.runner.core, effect.core ?? 0)
  assert.equal(g.runner.clicks, 3 + (effect.click ?? 0))
  assert.equal(g.runner.hand.length, 5 + (effect.hand ?? 0))
  assert.equal(g.corp.hand.length, 4 + (effect.hq ?? 0))
  assert.equal(g.runner.deck.length, 7 + (effect.stack ?? 0))
  assert.deepEqual(installed.filter(p => g.runner.discard.includes(p)).map(p => p.id).sort(), effect.trash?.split(' ').sort() ?? [])
  if (id === 'meridian') assert.equal(g.runner.scored.length, Number(!effect.end))
  if (id === 'loot_box') assert.equal(g.corp.discard.some(t => t.id === id), !effect.end)
})

// Restricting a choice by card type, and on-rez decisions.
const types = ['agenda', 'asset', 'event', 'hardware', 'ice', 'identity', 'operation', 'program', 'resource', 'upgrade']
for (const type of types) test('Revealing and damaging an all-event grip when the Corp named ' + type, () => {
  const config = { runner: { hand: Array(6).fill('sure_gamble') } }
  const matching = type === 'event'
  const sai = attack('saisentan', config)
  resolve(choose(sai, type))
  assert.equal(sai.runner.hand.length, matching ? 0 : 3)
  const flush = attack('engram_flush', config)
  choose(flush, type)
  assert.equal(flush.project('runner').choices?.find(c => c.id === 'engram_flush')?.value?.toLowerCase(), type)
  if (matching) choose(flush, 'decline', 'sure_gamble')
  resolve(flush)
  assert.equal(flush.runner.hand.length, matching ? 5 : 6)
  const tom = attack('peeping_tom', config)
  choose(tom, type)
  assert.equal(tom.run!.subs.length, matching ? 6 : 0)
  if (matching) {
    for (let n = 1; n <= 2; n++) {
      choose(tom, 'yes')
      assert.equal(tom.runner.tags, n)
    }
    choose(tom, 'no')
  }
  resolve(tom)
  assert.equal(tom.runner.tags, matching ? 2 : 0)
  assert.equal(!tom.run, matching)
})
