import test from 'node:test'
import { msg } from '../../engine/messages.ts'
import assert from 'node:assert/strict'
import { fixture as F, add, put, rez, use, run, fire, mock, play, label, next, dynamic } from './rigCases.ts'

test('NRDB 461 · Fermenter pays without opening a purge window', () => {
  const m = F(),
    p = put(m, 'fermenter')
  p.counters.virus = 3
  use(m, p, 'action', () => assert.fail('unexpected window'))
  assert.equal(p.zone, 'discard')
  assert.equal(m.runner.credits, 36)
})
test('NRDB 463 · Leech can weaken an unrezzed ice encountered from HQ (fixture)', () => {
  const m = F(),
    p = put(m, 'leech'),
    ice = add(m, 'palisade')
  const r = run(m, ice)
  r.phase = 'encounter-ice'
  p.counters.virus = 1
  const before = m.strength(ice)
  use(m, p, r.phase)
  assert.equal(m.strength(ice), before - 1)
})
test('NRDB 470 · Stargate-like replacement on HQ preserves the Docklands bonus for the next breach (fixture)', () => {
  const m = F()
  add(m, 'hedge_fund')
  add(m, 'hedge_fund')
  put(m, 'docklands_pass')
  play(m.makeRun('hq', undefined, { flags: { noBreach: 1 } }))
  assert.ok(!m.flags['breach:hq'])
  const r = run(m)
  play(m.breach('hq'))
  assert.equal(r.accessed, 2)
})
test('NRDB 474 · Cookbook order determines whether Tranquilizer checks three counters (fixture)', () => {
  for (const cookbookFirst of [true, false]) {
    const m = F(),
      ice = rez(m, 'palisade')
    put(m, 'cookbook')
    const virus = add(m, 'tranquilizer')
    play(m.install(virus), (d) => {
      if (!d.prompt?.startsWith('Resolve')) return next(d)
      // Equivalent to the one static shared counter already present.
      virus.counters.virus = 1
      return label(d, cookbookFirst ? /Cookbook/ : /Tranquilizer/)
    })
    assert.equal(virus.counters.virus, 3)
    assert.equal(ice.rezzed, !cookbookFirst)
  }
})
test('NRDB 485 486 · Pantograph installs too late to change the access count or trigger on this agenda (fixture)', () => {
  for (const id of ['mystic_maemi', mock('docklands_pass', { mod: { access: () => 1 } })]) {
    const m = F()
    put(m, 'pantograph')
    const tool = add(m, id)
    add(m, 'offworld_office', 'deck')
    const r = run(m, undefined, 'rd')
    play(m.breach('rd'))
    assert.equal(tool.zone, 'installed')
    assert.equal(tool.counters.credit ?? 0, 0)
    assert.equal(r.accessed, 1)
  }
})
test('NRDB 489 · Conduit places its virus after a one-card breach', () => {
  const m = F(),
    p = put(m, 'conduit')
  let count = 0
  use(m, p, 'action', (d) => {
    if (d.phase === 'choice' && d.focus === p) {
      assert.equal(m.run!.phase, 'run-end')
      count = m.run!.accessed
    }
    return next(d)
  })
  assert.equal(count, 1)
  assert.equal(p.counters.virus, 1)
})
test('NRDB 497 · Mayfly can fully break consecutive ice before being trashed once', () => {
  const m = F(),
    p = put(m, 'mayfly')
  rez(m, 'palisade')
  rez(m, 'karuna')
  play(m.makeRun('hq'), dynamic)
  assert.equal(m.flags['success:hq'], 1)
  assert.deepEqual(m.runner.discard, [p])
})
test('NRDB 427 502 503 · Ansel and Drafter cannot move newly installed ice ahead by trashing inward ice and themselves', () => {
  for (const id of ['ansel_1_0', 'drafter']) {
    const m = F(),
      inner = rez(m, 'palisade'),
      ice = rez(m, id)
    const fresh = add(m, 'karuna', 'discard')
    let runEnd = false
    put(
      m,
      mock('docklands_pass', {
        on: {
          runEnd: function* (g) {
            runEnd = true
            assert.equal(g.run!.flags.noSteal, undefined)
            assert.equal(g.run!.flags.encounters, 1)
          },
        },
      }),
    )
    play(m.makeRun('hq'), (d) => {
      if (/Trash an existing/.test(d.prompt ?? '')) return 0
      if (/Return an Archives/.test(d.prompt ?? '')) return label(d, /Decline/)
      if (d.options.some((o) => o.kind === 'rez' && o.card === fresh.uid))
        assert.fail('approached new outermost ice')
      return next(d)
    })
    assert.equal(inner.zone, 'discard')
    assert.equal(ice.zone, 'discard')
    assert.equal(fresh.zone, 'installed')
    assert.equal(m.flags['success:hq'], 1)
    if (id === 'drafter') assert.ok(runEnd)
  }
})
test('NRDB 520 · Diviner treats variable cost as zero in the grip (fixture)', () => {
  const m = F(),
    ice = rez(m, 'diviner')
  add(
    m,
    mock(
      'sure_gamble',
      {
        variableCost: () => ({ max: 3, prompt: msg('Pay X credits and remove X tags') }),
      },
      { cost: null },
    ),
  )
  const r = run(m, ice)
  fire(m, ice)
  assert.ok(!r.ended)
  assert.equal(m.runner.hand.length, 0)
})
test('NRDB 522 · A jack out offered by Karunā during access ends a multiaccess (fixture)', () => {
  const m = F(),
    ice = rez(m, 'karuna')
  play(m.draw('runner', 3))
  add(
    m,
    mock('hedge_fund', {
      access: function* (g) {
        yield* g.encounterIce(ice)
      },
    }),
    'deck',
  )
  const r = run(m, undefined, 'rd')
  r.extra = 2
  play(m.breach('rd'))
  assert.equal(r.accessed, 1)
  assert.ok(r.ended)
  assert.equal(m.runner.hand.length, 1)
})
test('NRDB 533 534 · Only mandatory tag avoidance blocks the nested cost (fixture)', () => {
  for (const mandatory of [false, true]) {
    const m = F(),
      ice = rez(m, 'funhouse')
    put(
      m,
      mock('docklands_pass', {
        mod: { preventTagCost: () => +mandatory },
        on: {
          beforeTag: function* (g) {
            g.flags.incomingTags = 0
          },
        },
      }),
    )
    const r = run(m, ice)
    play(m.encounterIce(ice), (d) => {
      if (d.prompt === 'Enter Funhouse?') {
        assert.ok(!mandatory)
        return label(d, /Take 1 tag/)
      }
      return next(d)
    })
    assert.equal(r.ended, mandatory)
    assert.equal(m.runner.tags, mandatory ? 0 : 1)
  }
})
test('NRDB 582 · Bypassing Funhouse prevents its encounter ability (fixture)', () => {
  const m = F()
  rez(m, 'funhouse')
  play(m.play(add(m, 's_dobrado')))
  assert.equal(m.flags['success:hq'], 1)
  assert.equal(m.runner.tags, 0)
})
test('NRDB 581 · An event that returns itself to the grip avoids Aniccam (fixture)', () => {
  const m = F()
  put(m, 'aniccam')
  const e = add(
    m,
    mock('sure_gamble', {
      play: function* (g, p) {
        g.move(p, 'hand')
      },
    }),
  )
  play(m.play(e))
  assert.deepEqual(m.runner.hand, [e])
})
