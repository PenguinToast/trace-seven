import assert from 'node:assert/strict'
import test from 'node:test'
import { fixture as table } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'

test('A second run restores Utae and Baklan, keeps Baklan’s power and leaves Makler’s refund spent', () => {
  const g = fixture()
  const makler = put(g, 'makler'), utae = put(g, 'utae'), baklan = put(g, 'baklan_bochkin')
  rez(g, 'whitespace')
  const palisade = rez(g, 'palisade')
  g.manualWindows.runner = true
  const status = () => {
    const rig = g.project('corp').rig
    return [
      rig.find(c => c.uid === makler.uid)!.turnLimits?.[0].used,
      rig.find(c => c.uid === utae.uid)!.runLimits?.[0].used,
      rig.find(c => c.uid === baklan.uid)!.runLimits?.[0].used,
    ]
  }
  assert.deepEqual(status(), [false, undefined, undefined])
  for (const run of [1, 2]) {
    const before = g.runner.credits
    const stages: ReturnType<typeof status>[] = []
    play(g.makeRun('hq'), d => {
      if (d.window === 'initiation') stages.push(status())
      const jack = d.options.findIndex(o => o.kind === 'jack-out')
      if (jack >= 0) {
        stages.push(status())
        if (g.run!.ice !== palisade) return jack
      }
      const use = d.options.findIndex(o =>
        (o.card === makler.uid && o.kind === 'dynamic-ability') ||
        (o.card === utae.uid && o.abilityMode === 'paid' && o.creditCost === 2))
      return use < 0 ? next(d) : use
    })
    assert.deepEqual(stages, [[run === 2, false, false], [true, false, true], [true, true, true]])
    assert.deepEqual(status(), [true, undefined, undefined])
    assert.equal(baklan.counters.power, run)
    assert.equal(before - g.runner.credits, run === 1 ? 3 : 4)
  }
})

test('Simulchip reinstalling the same Utae restores its paid break before the next code gate', () => {
  const g = fixture(), utae = put(g, 'utae'), chip = put(g, 'simulchip')
  rez(g, 'whitespace')
  rez(g, 'whitespace')
  g.manualWindows.runner = true
  const spent = () => g.project('runner').rig.find(f => f.uid === utae.uid)!.runLimits?.[0].used
  let breaks = 0
  play(g.makeRun('hq'), d => {
    const pay = d.options.findIndex(o => o.abilityMode === 'paid' && o.creditCost === 2)
    if (pay >= 0) {
      assert.equal(spent(), false)
      breaks++
      return pay
    }
    if (d.window === 'movement' && chip.zone === 'installed') {
      assert.equal(spent(), true)
      return d.options.findIndex(o => o.card === chip.uid)
    }
    return next(d)
  })
  assert.equal(breaks, 2)
  assert.equal(chip.zone, 'discard')
  assert.equal(g.runner.credits, 26)
})

test('Baklan misses the first encounter when Sebastião installs him after F2P gives a tag', () => {
  const g = fixture(undefined, 'sebastiao_souza_pessoa_activist_organizer')
  const baklan = add(g, 'baklan_bochkin')
  rez(g, 'whitespace')
  rez(g, 'f2p')
  const states: (boolean | undefined)[] = []
  play(g.makeRun('hq'), d => {
    if (d.options.some(o => o.kind === 'jack-out')) states.push(g.project('runner').rig[0].runLimits?.[0].used)
    return next(d)
  })
  assert.deepEqual(states, [true, true])
  assert.ok(!baklan.counters.power)
})

test('Pressure Spike spends its limit only after paying for the Threat 4 boost', () => {
  const g = fixture(), spike = put(g, 'pressure_spike')
  rez(g, 'palisade')
  g.corp.badPub = 1
  g.manualFunding.runner = true
  for (const points of [3, 4]) {
    g.corp.extraPoints = g.corp.points = points
    const stages: (boolean | undefined)[] = []
    play(g.makeRun('hq'), d => {
      if (d.funding) {
        assert.equal(g.project('runner').rig[0].runLimits?.[0].used, points === 4 ? false : undefined)
        // Save the run credit for the second boost.
        return d.options.findIndex(o => o.mode === (stages.length === 1 ? 0 : 1))
      }
      if (d.window !== 'encounter-ice') return next(d)
      stages.push(g.project('runner').rig[0].runLimits?.[0].used)
      const pump = d.options.findIndex(o => o.card === spike.uid && o.dynamic === 'pump' &&
        (stages.length === 1 ? !o.abilityMode : o.abilityMode === 'threat-pump'))
      return pump < 0 ? next(d) : pump
    })
    assert.deepEqual(stages, points === 3 ? [undefined, undefined] : [false, false, true])
  }
})

test('Reinstalling Pressure Spike mid-encounter clears the old strength and restores the boost', () => {
  const g = fixture(), spike = put(g, 'pressure_spike'), chip = put(g, 'simulchip')
  rez(g, 'palisade')
  g.runner.extraPoints = g.runner.points = 4
  const strengths: number[] = []
  play(g.makeRun('hq'), d => {
    if (d.window !== 'encounter-ice') return next(d)
    strengths.push(g.strength(spike))
    const pump = d.options.findIndex(o => o.abilityMode === 'threat-pump')
    assert.equal(g.project('runner').rig[0].runLimits?.[0].used, pump < 0)
    if (pump >= 0) return pump
    if (chip.zone === 'installed') return d.options.findIndex(o => o.card === chip.uid)
    return next(d)
  })
  assert.deepEqual(strengths, [1, 10, 1, 10])
})

test('Letheia’s first approach is spent at the psi game, hidden until rez and fresh on the next run', () => {
  const g = table(true)
  g.active = 'runner'
  g.serial = 2
  g.corp.hand = []
  const letheia = put(g, 'letheia_nisei', 'hq')
  const states = () => (['corp', 'runner', 'spectator', 'omni'] as const).map(viewer =>
    g.project(viewer).servers.find(s => s.id === 'hq')!.root[0].runLimits?.[0].used)
  for (const run of [1, 2]) {
    let bids = 0
    play(g.makeRun('hq'), d => {
      if (d.options.some(o => o.kind === 'jack-out'))
        assert.deepEqual(states(), Array(4).fill(run === 1 ? undefined : false))
      const activate = d.options.findIndex(o => o.kind === 'rez' && o.card === letheia.uid)
      if (activate >= 0) return activate
      if (d.options[0].pickPurpose === 'psiBid') {
        bids++
        assert.deepEqual(states(), Array(4).fill(true))
      }
      return next(d)
    })
    assert.equal(bids, 2)
    assert.deepEqual(states(), Array(4).fill(undefined))
  }
  play(g.makeRun('archives'), d => {
    assert.deepEqual(states(), Array(4).fill(undefined))
    return next(d)
  })
})

test('A forced encounter outside a run cannot spend a run limit or earn Baklan power', () => {
  const g = fixture(), baklan = put(g, 'baklan_bochkin'), ice = rez(g, 'whitespace')
  put(g, 'utae')
  g.manualWindows.runner = true
  let checked = false
  play(g.encounterIce(ice), d => {
    checked = true
    assert.ok(g.project('runner').rig.every(f => !f.runLimits))
    return next(d)
  })
  assert.ok(checked)
  assert.ok(!baklan.counters.power)
})
