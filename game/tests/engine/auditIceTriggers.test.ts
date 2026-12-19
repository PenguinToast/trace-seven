import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { registry } from '../../registry.ts'
import { add, fixture, label, next, play, put, rez, run, type Answer } from '../rulings/rigCases.ts'
import { start, step, fixture as freshMatch } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'
import type { Piece } from '../../engine/api.ts'

type Position = ReturnType<typeof fixture>
const no: Answer = d => label(d, /^(No|Decline)$/)

// Clear the printed arrows in the paid ability window to distinguish encounter
// triggers (including the ones at encounter end) from similar subroutines.
function encounter(g: Position, ice: Piece, answer: Answer) {
  const r = run(g, ice)
  play(g.encounterIce(ice), d => {
    if (d.phase !== 'encounter-ice') return answer(d)
    for (const s of r.subs) s.broken = true
    return next(d)
  })
  return r
}

for (const id of ['seraph', 'cloud_eater']) test(`${cards[id].title} resolves only the selected cost and skips impossible alternatives`, () => {
  const cloud = id === 'cloud_eater'
  const tag = cloud ? 'tags' : 'tag', base = cloud ? 'trash' : 'credits'
  for (const [protection, mode] of [
    ['', base], ['', tag], ['short', tag], ['guru', tag], ['jesminder', 'net'], ['both', base],
  ]) {
    const stopTag = protection === 'jesminder' || protection === 'both'
    const g = fixture(undefined, stopTag ? 'jesminder_sareen_girl_behind_the_curtain' : undefined)
    const ice = rez(g, id)
    const target = put(g, 'corroder')
    if (protection === 'guru' || protection === 'both') put(g, 'guru_davinder')
    const damage = cloud ? 3 : 2
    const size = protection === 'short' ? damage - 1 : damage
    for (let i = 0; i < size; i++) add(g, 'sure_gamble')
    let asked = false
    encounter(g, ice, d => {
      if (d.side === 'corp') {
        assert.equal(mode, 'trash')
        return d.options.findIndex(o => o.card === target.uid)
      }
      asked = true
      assert.equal(d.options.some(o => o.mode === tag), !stopTag)
      assert.equal(d.options.some(o => o.mode === 'net'), !['both', 'short', 'guru'].includes(protection))
      return d.options.findIndex(o => o.mode === mode)
    })
    assert.equal(asked, protection !== 'both')
    assert.equal(g.runner.tags, mode === tag ? cloud ? 2 : 1 : 0)
    assert.equal(g.runner.hand.length, size - (mode === 'net' ? damage : 0))
    assert.equal(g.runner.credits, mode === 'credits' ? 27 : 30)
    assert.equal(target.zone, mode === 'trash' ? 'discard' : 'installed')
  }
})

test('Cloud Eater stops demanding payment on turns after it was rezzed', () => {
  const g = fixture(), ice = rez(g, 'cloud_eater'), target = put(g, 'corroder')
  g.serial++
  encounter(g, ice, () => assert.fail('no further cost'))
  assert.equal(g.runner.tags, 0)
  assert.equal(target.zone, 'installed')
})

for (const id of ['semak_samun', 'wotan', 'fairchild']) test(`${cards[id].title} ends the run when prevention makes its damage cost impossible`, () => {
  const g = fixture()
  if (id === 'semak_samun') put(g, 'guru_davinder')
  else {
    play(g.makeRun('hq'))
    play(g.play(add(g, 'leverage')), d => label(d, /Prevent all damage/))
  }
  const ice = rez(g, id), r = run(g, ice)
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  play(g.fireSub(ice, r.subs.at(-1)!), () => assert.fail('damage cannot be paid'))
  assert.equal(r.ended, true)
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.runner.core, 0)
})

for (const id of ['ablative_barrier', 'anemone', 'bumi_1_0', 'hafrun', 'hakarl_1_0', 'klevetnik', 'stavka', 'unsmiling_tsarevna'])
  test(`Rezzing ${cards[id].title} need not use the optional ability, even with a valid target`, () => {
    const g = fixture(), ice = put(g, id, 'hq'), other = rez(g, 'ice_wall', 'rd')
    const pay = add(g, 'ice_wall'), grip = add(g, 'sure_gamble')
    add(g, 'diesel')
    const resource = put(g, 'daily_casts'), trojan = put(g, 'botulus')
    g.runner.extraPoints = 3
    g.check()
    const r = run(g, ice)
    let asked = false
    play(g.rez(ice, Infinity), d => {
      if (asked) return next(d)
      asked = true
      return no(d)
    })
    assert.ok(asked && ice.rezzed)
    assert.ok(other.rezzed && other.zone === 'installed')
    assert.equal(pay.zone, 'hand')
    assert.equal(grip.zone, 'hand')
    assert.equal(trojan.zone, 'installed')
    assert.ok(!resource.marks.muted)
    assert.equal(g.runner.credits, 30)
    assert.ok(!r.flags['printedLimit:' + ice.uid] && !r.flags['noBreak' + trojan.uid])
    assert.ok(!g.blockedIceSubtypes?.has('bioroid'))
    if (id === 'stavka') assert.equal(g.strength(ice), ice.card.strength)
  })

test('Wave distinguishes declining the search from searching without taking an ice', () => {
  for (const choice of ['decline', 'shuffle', 'take']) {
    const g = fixture(), ice = put(g, 'wave', 'hq')
    const target = add(g, 'ice_wall', 'deck'), original = [...g.corp.deck]
    run(g, ice)
    play(g.rez(ice, Infinity), d =>
      d.options.some(o => o.answer === false) ? Number(choice === 'decline') :
      choice === 'shuffle' ? label(d, /^Shuffle only/) : d.options.findIndex(o => o.card === target.uid))
    assert.equal(target.zone, choice === 'take' ? 'hand' : 'deck')
    if (choice === 'decline') assert.deepEqual(g.corp.deck, original)
    else assert.notDeepEqual(g.corp.deck.filter(q => q !== target), original.slice(1))
  }
})

for (const id of ['chimera', 'lycian_multi_munition']) test(`${cards[id].title} can grant each printed combination until derez`, () => {
  const kinds = ['barrier', 'sentry', 'code gate']
  const masks = id === 'chimera' ? [1, 2, 4] : [1, 2, 3, 4, 5, 6, 7]
  const g = fixture(), ice = put(g, id, 'hq')
  for (const mask of masks) {
    const chosen = kinds.filter((_, i) => (1 << i) & mask)
    play(g.rez(ice, Infinity), d => d.options.findIndex(o => o.label === chosen.join(' + ')))
    for (const type of kinds) assert.equal(g.subtype(ice, type), chosen.includes(type))
    play(g.emit('turnEnd'))
    assert.ok(!ice.rezzed)
    for (const type of kinds) assert.ok(!g.subtype(ice, type))
  }
})

test('Draco may spend from zero to all remaining credits on power after paying to rez', () => {
  for (let n = 0; n <= 5; n++) {
    const g = fixture(), ice = put(g, 'draco', 'hq')
    g.corp.credits = 6
    play(g.rez(ice), d => {
      assert.equal(d.options.length, 6)
      return n
    })
    assert.equal(g.corp.credits, 5 - n)
    assert.equal(ice.counters.power ?? 0, n)
    assert.equal(g.strength(ice), n)
  }
})

for (const id of ['piranhas', 'valentao']) test(`${cards[id].title} can take bad publicity even when a tag could be removed`, () => {
  const g = fixture(), ice = put(g, id, 'hq')
  g.runner.tags = 1
  play(g.rez(ice), d => label(d, /bad publicity/))
  assert.ok(ice.rezzed)
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.credits, 25)
})

for (const id of ['matrix_analyzer', 'vasilisa', 'oduduwa', 'syailendra', 'mestnichestvo'])
  test(`${cards[id].title} can use or decline its advancement effect at encounter`, () => {
    for (const use of [false, true]) {
      const g = fixture(), ice = rez(g, id), target = put(g, 'ice_wall', 'rd')
      ice.counters.advancement = 3
      const before = g.corp.credits
      encounter(g, ice, d => use ? d.options.findIndex(o => o.card === target.uid || o.answer === true) : no(d))
      assert.equal(ice.counters.advancement, id === 'oduduwa' ? 4 : id === 'mestnichestvo' && use ? 2 : 3)
      assert.equal(target.counters.advancement ?? 0, use && id !== 'mestnichestvo' ? id === 'oduduwa' ? 4 : 1 : 0)
      assert.equal(g.corp.credits, before - Number(use && ['vasilisa', 'matrix_analyzer'].includes(id)))
      assert.equal(g.runner.credits, use && id === 'mestnichestvo' ? 27 : 30)
    }
  })

for (const [id, mode, tag, clicks, credits, end] of [
  ['data_raven', 'end', 0, 0, 0, true], ['data_raven', 'take-tag', 1, 0, 0, false],
  ['data_ward', 'pay', 0, 0, 3, false], ['data_ward', 'resolve', 1, 0, 0, false],
  ['jaguarundi', 'spend', 0, 1, 0, false], ['jaguarundi', 'resolve', 1, 0, 0, false],
  ['troll', 'spend', 0, 1, 0, false], ['troll', 'resolve', 0, 0, 0, true],
] as const) test(`${cards[id].title} encounter · ${mode} resolves before all printed subroutines`, () => {
  const g = fixture(), ice = rez(g, id)
  g.runner.extraPoints = 4
  g.check()
  const r = encounter(g, ice, d => d.traceBid ? 0 : d.options.findIndex(o => o.mode === mode))
  assert.equal(r.ended, end)
  assert.equal(g.runner.tags, tag)
  assert.equal(g.runner.clicks, 4 - clicks)
  assert.equal(g.runner.credits, 30 - credits)
})

test('Declining Authenticator allows both printed subroutines to fire without receiving a tag', () => {
  const g = fixture(), ice = rez(g, 'authenticator'), r = run(g, ice)
  const before = g.corp.credits
  play(g.encounterIce(ice), d => d.options.some(o => o.answer === false) ? no(d) : next(d))
  assert.equal(g.runner.tags, 0)
  assert.equal(g.corp.credits, before + 2)
  assert.equal(r.ended, true)
})

for (const [kind, id] of [
  ['event', 'sure_gamble'], ['hardware', 'desperado'], ['program', 'corroder'], ['resource', 'kati_jones'],
]) {
  const choose: Answer = d => d.options.findIndex(o => o.label.toLowerCase() === kind)
  test(`Saisentan naming ${kind} deals a bonus only for matching first hits`, () => {
    for (const match of [true, false]) {
      const g = fixture(), ice = rez(g, 'saisentan'), r = run(g, ice)
      const grip = match ? id : kind === 'event' ? 'corroder' : 'sure_gamble'
      for (let i = 0; i < 7; i++) add(g, grip)
      play(g.encounterIce(ice), d => d.prompt === 'Choose a card type' ? choose(d) : next(d))
      assert.equal(g.runner.hand.length, match ? 1 : 4)
      assert.equal(r.ended, false)
    }
  })

  test(`Engram Flush naming ${kind} can decline the first trash and use the second`, () => {
    const g = fixture(), ice = rez(g, 'engram_flush')
    const target = add(g, id), other = add(g, kind === 'event' ? 'corroder' : 'sure_gamble')
    run(g, ice)
    let reveals = 0
    play(g.encounterIce(ice), d => {
      if (d.prompt === 'Choose a card type') return choose(d)
      if (d.prompt !== 'Trash a revealed card') return next(d)
      // Take the sole eligible card on the second reveal. Naming the
      // other type must change which card ends up in the heap.
      assert.equal(d.options.length, 2)
      return ++reveals === 1 ? no(d) : next(d)
    })
    assert.equal(reveals, 2)
    assert.equal(target.zone, 'discard')
    assert.equal(other.zone, 'hand')
  })

  test(`Peeping Tom creates one toll for each ${kind} revealed, which the Runner may pay or refuse`, () => {
    const g = fixture(), ice = rez(g, 'peeping_tom'), r = run(g, ice)
    add(g, id)
    add(g, id)
    add(g, kind === 'event' ? 'corroder' : 'sure_gamble')
    let tolls = 0
    play(g.encounterIce(ice), d => {
      if (d.side === 'corp' && d.prompt === 'Choose a card type') return choose(d)
      if (d.options.some(o => o.answer === false)) return ++tolls === 1 ? 0 : no(d)
      return next(d)
    })
    assert.equal(tolls, 2)
    assert.equal(r.ended, true)
    assert.equal(g.runner.tags, 1)
    assert.equal(g.runner.hand.length, 3)
  })
}

for (const id of ['galahad', 'merlin', 'lancelot']) test(`${cards[id].title} adds only the Grail subroutines the Corp chooses to reveal`, () => {
  for (const n of [0, 1, 2]) {
    const g = fixture(), ice = rez(g, id), r = run(g, ice)
    const picks = [add(g, 'merlin'), add(g, 'lancelot')].slice(0, n)
    const excluded = add(g, 'ice_wall')
    const program = put(g, 'corroder')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    play(g.encounterIce(ice), d => {
      if (d.phase === 'encounter-ice') {
        assert.equal(r.subs.length, n + 1)
        r.subs[0].broken = true
      } else if (d.side === 'corp' && d.prompt === 'Reveal') {
        assert.ok(!d.options.some(o => o.card === excluded.uid))
        for (const q of picks) {
          const i = d.options.findIndex(o => o.card === q.uid)
          if (i >= 0) return i
        }
        return d.options.findIndex(o => o.mode === 'decline')
      }
      return next(d)
    })
    assert.equal(g.runner.hand.length, n ? 1 : 3)
    assert.equal(program.zone, n === 2 ? 'discard' : 'installed')
    assert.ok(picks.every(q => q.zone === 'hand'))
    assert.equal(r.ended, false)
  }
})

test('Anvil leaves its printed arrows breakable if the Corp keeps the other installed card', () => {
  const g = fixture(), ice = rez(g, 'anvil'), other = rez(g, 'ice_wall', 'rd')
  const r = run(g, ice)
  let asked = false
  play(g.encounterIce(ice), d => {
    if (d.phase === 'encounter-ice') {
      assert.ok(asked)
      assert.equal(r.boosts['printedLimit:' + ice.uid], undefined)
      for (const s of r.subs) s.broken = true
      return next(d)
    }
    asked = true
    return no(d)
  })
  assert.equal(other.zone, 'installed')
  assert.equal(r.ended, false)
})

test('Konjin can decline the extra encounter after winning, spending both bids', () => {
  const g = fixture(), ice = rez(g, 'konjin')
  rez(g, 'tollbooth', 'rd')
  const before = g.corp.credits
  let asked = false
  const r = encounter(g, ice, d => {
    if (d.psiBid) return d.side === 'corp' ? 2 : 1
    asked = true
    return no(d)
  })
  assert.ok(asked)
  assert.equal(g.runner.credits, 29)
  assert.equal(g.corp.credits, before - 2)
  assert.equal(r.ended, false)
})

test('M.I.C. trashes itself even when the Runner would rather end the run than spend a click', () => {
  const g = fixture(), ice = rez(g, 'm_i_c'), r = run(g, ice)
  play(registry.m_i_c.abilities!(g, ice, 'corp', 'approach-ice')[0].exec!(), d => label(d, /End the run/))
  assert.equal(ice.zone, 'discard')
  assert.equal(r.ended, true)
  assert.equal(g.runner.clicks, 4)
})

for (const id of ['tatu_bola', 'thimblerig']) test(`${cards[id].title} can keep its position after the Runner passes`, () => {
  const g = fixture(), p = rez(g, id), q = id === 'thimblerig' ? rez(g, 'ice_wall', 'rd') : add(g, 'ice_wall')
  const before = g.corp.credits
  run(g, p)
  let asked = false
  play(g.emit('passIce', p), d => {
    asked = true
    assert.ok(d.options.some(o => o.card === q.uid))
    return label(d, /Keep|Decline/)
  })
  assert.ok(asked && p.rezzed)
  assert.equal(g.corp.credits, before)
  assert.equal(p.server, 'hq')
  if (id === 'thimblerig') assert.equal(q.server, 'rd')
  else assert.equal(q.zone, 'hand')
})

test('Declining Tributary’s first move uses the opportunity for the turn', () => {
  const g = fixture(), ice = rez(g, 'tributary', 'rd')
  let asked = 0
  for (let n = 0; n < 2; n++) {
    play(g.makeRun('hq'), d => {
      const stop = label(d, /Leave in place/)
      if (stop < 0) return next(d)
      asked++
      return stop
    })
    assert.equal(ice.server, 'rd')
  }
  assert.equal(asked, 1)
})

test('Choosing not to spring Archangel lets the access finish without a trace or payment', () => {
  const g = fixture(), ice = add(g, 'archangel', 'deck'), target = put(g, 'corroder')
  let offered = false
  play(g.makeRun('rd'), d => {
    assert.ok(!d.traceBid)
    if (d.side === 'corp' && d.focus === ice) {
      offered = true
      return no(d)
    }
    return next(d)
  })
  assert.ok(offered)
  assert.equal(g.corp.credits, 30)
  assert.equal(ice.zone, 'deck')
  assert.equal(target.zone, 'installed')
})

for (const [id, cost] of [['sapper', 2], ['herald', 1], ['chrysalis', 1]] as const)
  test(`${cards[id].title} can be trashed during R&D access after the forced encounter finishes`, () => {
    const g = fixture(), ice = add(g, id, 'deck'), tool = put(g, 'corroder')
    add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    play(g.makeRun('rd'), d => {
      if (d.phase === 'access') return label(d, /^Trash/)
      return next(d)
    })
    assert.equal(ice.zone, 'discard')
    assert.equal(g.runner.credits, 30 - cost)
    assert.equal(tool.zone, id === 'sapper' ? 'discard' : 'installed')
    assert.equal(g.runner.hand.length, id === 'chrysalis' ? 0 : 2)
    assert.equal(g.corp.credits, id === 'herald' ? 32 : 30)
  })

test('Formicary can stay unrezzed instead of moving at server approach', () => {
  const g = fixture(), ice = put(g, 'formicary', 'rd')
  let offered = false
  play(g.makeRun('hq'), d => {
    if (d.side !== 'corp' || d.focus !== ice) return next(d)
    offered = true
    return no(d)
  })
  assert.ok(offered)
  assert.equal(ice.server, 'rd')
  assert.ok(!ice.rezzed)
  assert.equal(g.corp.credits, 30)
})

test('Descent can remain installed on the Corp turn with its counters and hosted card intact', () => {
  const g = fixture(), ice = rez(g, 'descent'), trojan = put(g, 'botulus')
  ice.counters.advancement = 1
  g.active = 'corp'
  let asked = false
  play(g.emit('turnStart'), d => {
    if (d.focus !== ice) return next(d)
    asked = true
    return no(d)
  })
  assert.ok(asked)
  assert.equal(ice.zone, 'installed')
  assert.equal(ice.counters.advancement, 1)
  assert.equal(trojan.zone, 'installed')
})

test('Expending Descent draws a card even if the Corp leaves both agendas in place', () => {
  const g = fixture(), ice = add(g, 'descent'), draw = g.corp.deck[0]
  const a = add(g, 'project_atlas'), b = add(g, 'offworld_office', 'discard')
  g.active = 'corp'
  play(registry.descent.handAbilities!(g, ice, 'corp', 'action')[0].exec!(), no)
  assert.equal(ice.zone, 'discard')
  assert.equal(g.corp.credits, 29)
  assert.equal(g.corp.clicks, 3)
  assert.equal(draw.zone, 'hand')
  assert.equal(a.zone, 'hand')
  assert.equal(b.zone, 'discard')
})

test('Tocsin can independently skip either ice type and still pays to expend', () => {
  for (const mask of [0, 1, 2, 3]) {
    const g = fixture(), ice = add(g, 'tocsin')
    const barrier = add(g, 'ice_wall', 'deck'), sentry = add(g, 'archer', 'deck')
    g.active = 'corp'
    play(registry.tocsin.handAbilities!(g, ice, 'corp', 'action')[0].exec!(), d => {
      const i = d.options.findIndex(o => o.card === barrier.uid && (mask & 1) || o.card === sentry.uid && (mask & 2))
      return i >= 0 ? i : label(d, /Skip/)
    })
    assert.equal(ice.zone, 'discard')
    assert.equal(g.corp.credits, 29)
    assert.equal(g.corp.clicks, 3)
    assert.equal(barrier.zone, mask & 1 ? 'hand' : 'deck')
    assert.equal(sentry.zone, mask & 2 ? 'hand' : 'deck')
  }
})

test('Slot Machine bottoms one before checking type matches and can advance a Runner card on three matches', () => {
  for (const matches of [1, 2, 3]) {
    const g = fixture(), ice = rez(g, 'slot_machine'), target = put(g, 'kati_jones')
    const before = g.corp.credits
    add(g, matches === 3 ? 'dirty_laundry' : 'corroder', 'deck')
    add(g, matches >= 2 ? 'diesel' : 'desperado', 'deck')
    add(g, 'sure_gamble', 'deck')
    const removed = add(g, 'corroder', 'deck')
    const r = run(g, ice)
    play(g.encounterIce(ice), d => {
      if (d.prompt?.includes('advancement')) {
        assert.ok(d.options.some(o => o.card === ice.uid))
        return d.options.findIndex(o => o.card === target.uid)
      }
      return next(d)
    })
    assert.equal(g.runner.deck.at(-1), removed)
    assert.equal(g.runner.credits, 27)
    assert.equal(g.corp.credits, before + (matches >= 2 ? 3 : 0))
    assert.equal(target.counters.advancement ?? 0, matches === 3 ? 3 : 0)
    assert.equal(r.ended, false)
  }
})

for (const id of ['engram_flush', 'peeping_tom', 'saisentan'])
  test(`${cards[id].title} can publicly name a nonmatching Corp card type or identity`, () => {
    for (const type of ['Agenda', 'Asset', 'Ice', 'Operation', 'Upgrade', 'Identity']) {
      const g = fixture(), ice = rez(g, id), r = run(g, ice)
      for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
      play(g.encounterIce(ice), d => {
        if (d.prompt === 'Choose a card type') return d.options.findIndex(o => o.label === type)
        return next(d)
      })
      assert.ok(g.project('runner').log.some(s => s === 'Corp chooses ' + type + ' · ' + ice.card.title))
      assert.equal(g.runner.hand.length, id === 'saisentan' ? 3 : 6)
      assert.equal(g.runner.tags, 0)
      assert.equal(r.ended, false)
    }
  })

test('Mirāju derezzes after its broken printed subroutine redirects, regardless of the jack-out decision', () => {
  for (const leave of [true, false]) {
    const g = fixture(), p = rez(g, 'miraju')
    const r = encounter(g, p, d => d.options.findIndex(o => o.answer === leave))
    assert.equal(r.server, 'archives')
    assert.equal(r.ended, leave)
    assert.ok(!p.rezzed)
  }
})

test('Builder spends a click moving to the outermost position of the chosen server and keeps its counters', () => {
  for (const destination of ['archives', 'rd', 'hq']) {
    const g = fixture(), p = rez(g, 'builder'), names: Record<string, string> = { hq: 'HQ', rd: 'R&D', archives: 'Archives' }
    const other = put(g, 'ice_wall', destination)
    p.counters.advancement = 2
    g.active = 'corp'
    play(registry.builder.abilities!(g, p, 'corp', 'action')[0].exec!(), d => d.options.findIndex(o => o.label === names[destination]))
    assert.equal(p.server, destination)
    assert.deepEqual(g.servers.find(s => s.id === destination)!.ice, [other, p])
    assert.equal(p.counters.advancement, 2)
    assert.equal(g.corp.clicks, 3)
  }
})

test('Seraph keeps the quoted tag choice across a reload even when prevention removes the middle option', () => {
  for (const version of [5, 6]) {
    let g = freshMatch()
    Object.assign(g, { cardPoolVersion: version })
    g.active = 'runner'
    start(g)
    rez(g, 'seraph')
    put(g, 'guru_davinder')
    step(g, 'credit')
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
    for (let n = 0; g.project('runner').prompt !== 'Seraph' && n < 10; n++) step(g, 'continue')
    const choices = g.project('runner').actions
    assert.equal(choices.some(a => a.mode === 'net'), version === 5)
    const tag = choices.find(a => a.mode === 'tag')!
    const credits = g.runner.credits, size = g.runner.hand.length
    g = reopen(g)
    g.apply('runner', tag.key)
    assert.equal(g.runner.tags, 1)
    assert.equal(g.runner.credits, credits)
    assert.equal(g.runner.hand.length, size)
  }
})

for (const id of ['akhet', 'slot_machine', 'clairvoyant_monitor'])
  test(`${cards[id].title} may advance either player’s installed cards, even those with no advance action`, () => {
    for (const side of ['corp', 'runner']) {
      const g = fixture(), ice = rez(g, id)
      const rig = put(g, 'corroder'), root = put(g, 'crisium_grid', 'rd')
      run(g, ice)
      play(g.encounterIce(ice), d => {
        if (d.psiBid) return d.side === 'corp' ? 1 : 0
        if (!d.prompt?.includes('advancement')) return next(d)
        return d.options.findIndex(o => o.card === (side === 'runner' ? rig : root).uid)
      })
      const amount = id === 'slot_machine' ? 3 : 1
      assert.equal(rig.counters.advancement ?? 0, side === 'runner' ? amount : 0)
      assert.equal(root.counters.advancement ?? 0, side === 'corp' ? amount : 0)
      assert.ok(!root.rezzed)
    }
  })

for (const id of ['crick', 'ablative_barrier']) test(`${cards[id].title} distinguishes a free root slot from a paid outer ice slot`, () => {
  for (const zone of ['discard', 'hand'] as const) for (const outer of [true, false]) {
    if (zone === 'hand' && id === 'crick') continue
    const g = fixture()
    const ice = id === 'crick' ? rez(g, id) : put(g, id, 'hq')
    const inner = put(g, 'palisade', 'rd')
    const wall = add(g, 'ice_wall', zone), upgrade = add(g, 'crisium_grid', zone)
    const agenda = add(g, 'project_atlas')
    const target = outer ? wall : upgrade
    const before = g.corp.credits
    g.runner.extraPoints = 3
    g.check()
    const r = run(g, ice)
    play(id === 'crick' ? g.fireSub(ice, r.subs[0]) : g.rez(ice, Infinity), d => {
      assert.ok(!d.options.some(o => o.card === agenda.uid))
      const i = d.options.findIndex(o => o.card === target.uid || o.label === 'R&D')
      return i >= 0 ? i : next(d)
    })
    const site = g.servers.find(s => s.id === 'rd')!
    assert.deepEqual(site.ice, outer ? [inner, wall] : [inner])
    assert.deepEqual(site.root, outer ? [] : [upgrade])
    assert.equal(g.corp.credits, before - Number(outer))
    assert.equal((outer ? upgrade : wall).zone, zone)
    assert.equal(agenda.zone, 'hand')
  }
})

test('Archer’s additional rez cost removes only the chosen agenda and its points', () => {
  const g = fixture(), ice = put(g, 'archer', 'hq')
  const small = add(g, 'hostile_takeover'), large = add(g, 'project_atlas')
  g.addToScore(small, 'corp')
  g.addToScore(large, 'corp')
  const before = g.corp.credits
  play(g.rez(ice), d => d.options.findIndex(o => o.card === small.uid))
  g.check()
  assert.ok(ice.rezzed)
  assert.deepEqual(g.corp.scored, [large])
  assert.equal(g.corp.points, 2)
  assert.equal(g.corp.credits, before - 4)
})

test('Bloop can pay its rez cost with a harmonic on another server and leave the local harmonic active', () => {
  const g = fixture(), local = rez(g, 'echo'), distant = rez(g, 'pulse', 'rd')
  const ice = put(g, 'bloop', 'hq')
  play(g.rez(ice), d => d.options.findIndex(o => o.card === distant.uid))
  assert.ok(ice.rezzed && local.rezzed)
  assert.ok(!distant.rezzed)
  assert.equal(distant.zone, 'installed')
})
