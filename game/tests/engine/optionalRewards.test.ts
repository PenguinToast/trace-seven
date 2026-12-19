import assert from 'node:assert/strict'
import test from 'node:test'
import { registry } from '../../registry.ts'
import { reopen } from './restore.ts'
import { add, exercise, fixture, install, run, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Death and Taxes can pass once on a simultaneous trash without forgoing earlier or later income', () => {
  for (const acceptFirst of [true, false]) {
    const g = fixture()
    const targets = Array.from({ length: 4 }, () => install(g, 'pad_campaign', 'new'))
    exercise(g.play(add(g, 'death_and_taxes')))
    const before = g.corp.credits
    let questions = 0
    exercise(g.trashMany(targets.slice(0, 3), 'runner'), d => {
      questions++
      if (questions === 1 && acceptFirst) return d.options.findIndex(o => o.answer === true)
      const skip = d.options.findIndex(o => o.mode === 'skip-trashes')
      return skip >= 0 ? skip : d.options.findIndex(o => o.answer === false)
    })
    assert.equal(g.corp.credits, before + Number(acceptFirst))
    assert.equal(questions, acceptFirst ? 2 : 1)
    exercise(g.trashMany([targets[3]], 'runner'), d => d.options.findIndex(o => o.answer === true))
    assert.equal(g.corp.credits, before + Number(acceptFirst) + 1)
  }
})

test('One choice can take none, some or all identical virus rewards from a simultaneous trash', () => {
  for (const id of ['consume', 'friday_chip'])
    for (const amount of [0, 1, 2, 3]) {
      const g = fixture()
      g.active = 'runner'
      const source = install(g, id)
      const targets = Array.from({ length: 3 }, () => add(g, 'hedge_fund'))
      let prompts = 0
      exercise(g.trashMany(targets, 'runner'), d => {
        prompts++
        assert.equal(d.focus, source)
        assert.deepEqual(
          d.options.map(o => o.mode),
          [0, 1, 2, 3],
        )
        return amount
      })
      assert.equal(prompts, 1)
      assert.ok(targets.every(p => p.zone === 'discard'))
      assert.equal(source.counters.virus ?? 0, amount)
      exercise(g.trashMany([add(g, 'hedge_fund')], 'runner'), d => d.options.findIndex(o => o.answer === true))
      assert.equal(source.counters.virus, amount + 1)
    }
})

test('Independent copies retain their own rewards and manual timing preserves each trash', () => {
  for (const policy of ['smart', 'manual', 'old']) {
    const g = fixture()
    g.active = 'runner'
    if (policy === 'manual') g.manualWindows.runner = true
    if (policy === 'old') Object.assign(g, { cardPoolVersion: 5 })
    const kept = install(g, 'friday_chip')
    const other = install(g, 'consume')
    const targets = Array.from({ length: 3 }, () => add(g, 'hedge_fund'))
    let questions = 0
    exercise(g.trashMany(targets, 'runner'), d => {
      if (d.options[0].trigger)
        return Math.max(
          0,
          d.options.findIndex(o => o.card === kept.uid),
        )
      questions++
      if (d.options[0].answer === undefined) {
        assert.equal(policy, 'smart')
        return d.focus === kept ? d.options.length - 1 : 0
      }
      return d.options.findIndex(o => o.answer === (d.focus === kept))
    })
    assert.equal(kept.counters.virus, 3)
    assert.equal(other.counters.virus ?? 0, 0)
    if (policy !== 'smart') assert.equal(questions, 6)
  }
})

// Each of these effects delegates to the same reward question. Check the
// actual recipient, kind and quantity with either answer. The timing and
// eligibility checks for their individual triggers are in the card suites.
for (const [id, event, kind, amount] of [
  ['zamba', 'expose', 'credit', 1],
  ['technoco', 'install', 'credit', 1],
  ['death_and_taxes', 'install', 'credit', 1],
  ['death_and_taxes', 'trash', 'credit', 1],
  ['pad_tap', 'firstCorpIncome', 'credit', 1],
  ['psych_mike', 'runEnd', 'credit', 4],
  ['friday_chip', 'trash', 'virus', 1],
  ['consume', 'trash', 'virus', 1],
  ['plague', 'success', 'virus', 2],
  ['crypt', 'success', 'virus', 1],
  ['takobi', 'fullBreak', 'power', 1],
  ['upya', 'success', 'power', 1],
  ['district_99', 'trash', 'power', 1],
  ['minds_eye', 'success', 'power', 1],
  ['mache', 'accessTrash', 'power', 4],
] as const)
  test(id + ' can take or leave its ' + event + ' reward', () => {
    for (const yes of [true, false]) {
      const g = fixture()
      const p = add(g, id),
        target = add(g, 'pad_campaign')
      run(g).flags.rdAccessed = 4
      const before = { runner: g.runner.credits, corp: g.corp.credits }
      exercise(registry[id].on![event]!(g, p, target), d => d.options.findIndex(o => o.answer === yes))
      for (const side of ['corp', 'runner'] as const)
        assert.equal(g[side].credits, before[side] + (yes && kind === 'credit' && side === p.owner ? amount : 0))
      for (const type of ['virus', 'power'] as const)
        assert.equal(p.counters[type] ?? 0, yes && type === kind ? amount : 0)
    }
  })

test('Personalized Portal draws before the optional payment, even when the Corp declines', () => {
  for (const yes of [true, false]) {
    const g = fixture()
    g.runner.hand = []
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    const p = add(g, 'personalized_portal')
    const before = g.corp.credits
    exercise(registry[p.id].on!.turnStart!(g, p), d => d.options.findIndex(o => o.answer === yes))
    assert.equal(g.runner.hand.length, 4)
    assert.equal(g.corp.credits, before + (yes ? 2 : 0))
  }
})

test('Apocalypse resumes inside the counter picker and flips the rig only after rewards', () => {
  const g = fixture(true)
  g.active = 'runner'
  install(g, 'consume')
  for (let i = 0; i < 3; i++) install(g, 'pad_campaign', 'new')
  const event = add(g, 'apocalypse')
  start(g)
  for (const site of ['hq', 'rd', 'archives']) g.flags['success:' + site] = 1
  step(g, 'credit')
  step(g, 'play', event)
  const original = g.project('runner').actions
  assert.deepEqual(
    original.map(a => a.mode),
    [0, 1, 2, 3],
  )
  assert.equal(g.rig[0].faceup, true)
  for (const [index, match] of [g, reopen(g)].entries()) {
    assert.deepEqual(match.project('runner').actions, original)
    const take = index * 2
    match.apply('runner', original[take].key)
    assert.equal(match.rig[0].counters.virus ?? 0, take)
    assert.equal(match.rig[0].faceup, false)
    assert.equal(match.corp.discard.filter(p => p.id === 'pad_campaign').length, 3)
  }
})
