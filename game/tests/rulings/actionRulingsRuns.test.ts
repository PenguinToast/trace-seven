import { outsidePumps } from '../../engine/breakers.ts'
import {
  test,
  assert,
  fixture,
  create,
  advance,
  installed,
  label,
  choose,
  play,
  pile,
  inRun,
  use,
  identity,
  proxy,
} from './actionCases.ts'

function redirect(g: ReturnType<typeof fixture>) {
  const p = create(g, 'proprionegation')
  g.move(p, 'scored')
  p.counters.agenda = 1
}

test('CR 6.7.4a · Archives success satisfies none of the redirected HQ and R&D event bonuses', () => {
  for (const id of [
    'transfer_of_wealth',
    'illumination',
    'joy_ride',
    'eye_for_an_eye',
    'take_a_dive',
    'jailbreak',
  ]) {
    const g = fixture()
    redirect(g)
    installed(g, 'engram_flush', 'archives')
    pile(g, 'sure_gamble', 6)
    create(g, 'cleaver')
    play(g, id, (d) => label(d, 'Move the run') ?? (d.side === 'runner' ? label(d, 'Cleaver') : undefined))
    assert.equal(g.flags['success:archives'], 1, id)
    assert.equal(g.flags['breach:archives'], 1, id)
    assert.equal(g.runner.tags, 0, id)
    assert.equal(g.corp.badPub, 0, id)
    assert.equal(g.corp.credits, 20, id)
    assert.equal(g.runner.deck.length, 6, id)
    assert.equal(g.rig.length, 0, id)
  }
})
test('CR 6.7.4a · Red Team remembers which servers were legal before redirection', () => {
  for (const previouslyRun of [0, 1]) {
    const g = fixture(),
      t = installed(g, 'red_team')
    g.flags['ran:archives'] = previouslyRun
    redirect(g)
    use(g, t, choose('Move the run'))
    assert.equal(g.flags['success:archives'], 1)
    assert.equal(t.counters.credit, previouslyRun ? 12 : 9)
  }
})
test('CR 9.9.11 · Stargate and Cataloguer compete to replace the same breach', () => {
  for (const first of ['Cataloguer', 'Stargate']) {
    const g = fixture(),
      s = installed(g, 'stargate'),
      c = installed(g, 'cataloguer')
    pile(g, 'hedge_fund', 5)
    use(g, s, choose(first))
    assert.equal(g.flags['breach:rd'], undefined)
    assert.equal(g.corp.discard.length, first === 'Stargate' ? 1 : 0)
    assert.equal(c.counters.power, first === 'Stargate' ? 2 : 1)
  }
})
test('Beatriz breaches R&D without applying the HQ bonuses of Virtuoso or Mū Safecracker', () => {
  const g = fixture(),
    p = installed(g, 'beatriz_friere_gonzalez')
  installed(g, 'mu_safecracker')
  const h = installed(g, 'mantle')
  installed(g, 'virtuoso')
  g.flags['mark:hq'] = 1
  pile(g, 'hedge_fund', 5)
  let accessed = 0
  use(g, p, (d) => {
    if (d.phase === 'access') accessed++
    return undefined
  })
  assert.equal(h.counters.credit, 0)
  assert.equal(g.flags['breach:hq'], undefined)
  assert.equal(g.flags['breach:rd'], 1)
  assert.equal(accessed, 2)
})
test('Manegarm allows a single payment from bad publicity, Overclock, Penumbral Toolkit and the pool', () => {
  const g = fixture()
  installed(g, 'manegarm_skunkworks', 'hq')
  g.corp.badPub = 2
  const t = installed(g, 'penumbral_toolkit'),
    w = installed(g, 'the_twinning')
  g['manualFunding'].runner = true
  let remaining: number[] = []
  const assigned: number[][] = []
  proxy(g, 'runner', {
    on: {
      success: function* (g) {
        remaining = [g.run!.credits, g.run!.source!.counters.credit]
      },
    },
  })
  play(
    g,
    'overclock',
    (d) => {
      if (d.options.some(o => o.mode === 'pay')) return d.options.findIndex(o => o.mode === 'pay')
      // Pay 1 from run credits, 2 from Overclock, 1 from Penumbral and the rest from the pool.
      if (d.funding) {
        assert.equal(d.funding.cost, 5)
        assert.match(d.funding.reason, /Manegarm Skunkworks/)
        assert.ok(!g.project('corp').log.some(line => line.includes('pays 5 credits')))
        assert.equal(g.run!.credits, 2)
        assert.equal(g.run!.source!.counters.credit, 5)
        assigned.push(d.funding.sources.flatMap(s => s.assigned == null ? [] : [s.assigned]))
        return d.options.findIndex(o => o.mode === (d.focus?.id === 'overclock' ? 2 : 1))
      }
    },
  )
  assert.deepEqual(assigned, [[], [1], [1, 2]])
  for (const seat of ['runner', 'corp'] as const) {
    const receipts = g.project(seat).log.filter(line => /pays 5 credits|^Spent /.test(line))
    assert.deepEqual(receipts, [
      'runner pays 5 credits · Manegarm Skunkworks · 1 from run credits · 2 from Overclock · 1 from Penumbral Toolkit · 1 from pool',
    ])
  }
  assert.deepEqual(remaining, [1, 3])
  assert.equal(g.runner.credits, 18)
  assert.equal(t.counters.credit, 3)
  assert.equal(w.counters.power, 1)
})
test('Stealth for programs can combine Trickster Taka and Mantle, but neither cash nor bad publicity can help', () => {
  const g = fixture(),
    p = installed(g, 'afterimage'),
    t = installed(g, 'trickster_taka'),
    m = installed(g, 'mantle')
  t.counters.credit = 1
  const r = inRun(g, 'hq', { credits: 4 })
  assert.equal(g.money('runner', 'stealth', p), 2)
  assert.equal(g.money('runner', 'stealth', create(g, 'mu_safecracker')), 1)
  advance(g.fund('runner', 2, { purpose: 'stealth', target: p }))
  assert.equal(t.counters.credit, 0)
  assert.equal(m.counters.credit, 0)
  assert.equal(g.runner.credits, 20)
  assert.equal(r.credits, 4)
})
test('CR 1.16.2f · Tucana can save its discount for rez by installing with Cybersand', () => {
  for (const manual of [true, false]) {
    const g = fixture('corp')
    installed(g, 'palisade', 'hq')
    const t = installed(g, 'cybersand_harvester', 'new')
    const z = installed(g, 'tucana', 'new')
    const a = installed(g, 'offworld_office', z.server)
    a.counters.advancement = 4
    const q = create(g, 'colossus', 'deck')
    t.counters.credit = 1
    g.corp.credits = 3
    g['manualFunding'].corp = manual
    let asked = false
    advance(g.score(a), (d) => {
      if (d.prompt?.includes('Divide the')) asked = true
      return label(d, 'Colossus') ?? label(d, '0 off install') ?? label(d, 'Tucana')
    })
    assert.equal(asked, manual)
    assert.equal(q.server, 'hq')
    assert.equal(q.rezzed, true)
    assert.equal(t.counters.credit, 2)
    assert.equal(g.corp.credits, 7)
  }
})
test('An instruction to install and rez still permits declining additional noncredit costs', () => {
  const g = fixture('corp'),
    p = create(g, 'piranhas')
  advance(g.installAndRez(p, 3), (d) => (d.prompt === 'Pay the additional rez cost?' ? 1 : undefined))
  assert.equal(p.zone, 'installed')
  assert.equal(p.rezzed, false)
  assert.equal(g.corp.badPub, 0)
  assert.equal(g.flags.revealed, 1)
})
test('NRDB 443 · Ganked! via Deep Dive ends only the encounter, then a second card can be accessed', () => {
  const g = fixture(),
    h = installed(g, 'penumbral_toolkit')
  installed(g, 'palisade', 'rd')
  const q = create(g, 'ganked', 'deck'),
    a = create(g, 'offworld_office', 'deck')
  for (const s of g.servers) g.flags['success:' + s.id] = 1
  let offRun = false
  proxy(g, 'runner', {
    on: {
      encounter: function* (g) {
        offRun = !!g.run!.flags.offRun
        assert.equal(g.money('runner'), g.runner.credits)
      },
    },
  })
  play(g, 'deep_dive', (d) => label(d, 'Ganked') ?? label(d, 'Palisade') ?? label(d, 'Offworld'))
  assert.ok(g.project('corp').log.includes('Encounter Palisade · Ganked!'))
  assert.ok(offRun)
  assert.equal(h.counters.credit, 4)
  assert.equal(q.zone, 'discard')
  assert.ok(g.runner.scored.includes(a))
  assert.ok(a.marks['from:rd'])
  installed(g, 'palisade', 'archives')
  advance(g.breach('archives'), (d) => {
    assert.ok(!d.prompt?.includes('encounter'))
    return undefined
  })
})
test('CR 9.12.5 · Daniela persists if trashed during a run, but not in a standalone breach', () => {
  for (const run of [false, true]) {
    const g = fixture()
    pile(g, 'sure_gamble', 2, 'hand')
    const q = installed(g, 'daniela_jorge_inacio', 'hq')
    create(g, 'offworld_office')
    advance(run ? g.makeRun('hq') : g.breach('hq'), (d) => label(d, 'Daniela') ?? label(d, 'Trash ·'))
    assert.equal(q.zone, 'discard')
    assert.equal(g.runner.scored.length, run ? 0 : 1)
    assert.equal(g.runner.hand.length, 0)
    if (run) {
      advance(g.breach('hq'))
      assert.equal(g.runner.scored.length, 1)
    }
  }
})
test('CR 7.4.6a · the Runner can exclude a new facedown root card during a Poétrï breach', () => {
  for (const include of [true, false]) {
    const g = fixture()
    identity(g, 'poetri_luxury_brands_all_the_rage')
    const p = create(g, 'manegarm_skunkworks')
    create(g, 'offworld_office', 'deck')
    let accesses = 0,
      asked = false
    advance(g.makeRun('rd'), (d) => {
      if (d.prompt?.includes('in this breach?')) {
        assert.equal(d.side, 'runner')
        assert.ok(!d.prompt.includes('Manegarm'))
        asked = true
        return include ? 0 : 1
      }
      if (d.phase === 'access') accesses++
      return label(d, 'Manegarm Skunkworks') ?? label(d, 'R&D')
    })
    assert.equal(p.server, 'rd')
    assert.equal(asked, true)
    assert.equal(accesses, include ? 2 : 1)
  }
})
test('CR 6.5.9d · redirecting the underlying run leaves a forced encounter and its subroutines intact', () => {
  const g = fixture(),
    ice = installed(g, 'tithe', 'rd')
  redirect(g)
  create(g, 'cleaver')
  const r = inRun(g, 'hq')
  advance(g.encounterIce(ice), choose('Move the run'))
  assert.equal(r.server, 'archives')
  assert.equal(r.flags.redirected, 1)
  assert.equal(g.corp.credits, 21)
  assert.equal(g.runner.hand.length, 0)
})
test('NRDB 624 · Cleaver can spend two Mantle credits on a boost that expires outside a run', () => {
  const g = fixture(),
    w = installed(g, 'the_twinning'),
    b = installed(g, 'cleaver')
  const m = installed(g, 'mantle'),
    k = installed(g, 'mantle')
  advance(outsidePumps(g, 'all').find((o) => o.card === b.uid)!.exec!())
  assert.equal(m.counters.credit + k.counters.credit, 0)
  assert.equal(g.runner.credits, 20)
  assert.equal(w.counters.power, 1)
})
test('NRDB 373 · The Class Act looks at a short stack only if its late draw is the first of the turn', () => {
  for (const drawn of [0, 1]) {
    const g = fixture()
    pile(g, 'sure_gamble', 3)
    if (drawn) advance(g.draw('runner', 1))
    installed(g, 'the_class_act')
    let choices = 0
    advance(g.emit('turnEnd'), (d) => {
      choices = d.options.length
      return 0
    })
    assert.equal(g.runner.hand.length, 3)
    assert.equal(choices, drawn ? 0 : 3)
  }
})
test('NRDB 405 · Mystic Maemi can trash a grip program and trigger District 99 (fixture)', () => {
  const g = fixture(),
    m = installed(g, 'mystic_maemi')
  let counters = 0
  proxy(g, 'runner', {
    on: {
      trash: function* (g, p, t) {
        if (t?.card.type === 'program' || t?.card.type === 'hardware') counters++
      },
    },
  })
  const b = create(g, 'cleaver')
  m.counters.credit = 3
  advance(g.emit('turnEnd'))
  assert.equal(m.zone, 'installed')
  assert.equal(b.zone, 'discard')
  assert.equal(counters, 1)
})
