import assert from 'node:assert/strict'
import test from 'node:test'
import { installFee } from '../../engine/installPlan.ts'
import type { Slot } from '../../puzzles/types.ts'
import {
  reachEncounter, table, answer, accesses, beginTurn, burst, card, choose, counters, decline, ghost,
  hq, ids, installed, mode, next, pick, proceed, run,
} from './rigBoard.ts'
import type { Action } from '../../types.ts'
import { add, fixture, install, live, start } from '../rulings/corpRulingsHelpers.ts'
import { actions, move, reopen, save } from './driver.ts'

const label = (label: string) => (a: Action) => a.label === label
const either = [true, false]
const centrals = [['hq', 'HQ'], ['rd', 'R&D'], ['archives', 'Archives']]

for (const [server, title] of centrals) {
  test('Cyber-Cypher and Diwan restrict their effects to ' + title, () => {
    const sites = ['rd', 'archives'].map(id => ({ id, ice: ['yagura'] }))
    const g = table([], { ice: ['yagura'], sites, corp: { hand: ['ice_wall'] },
      hand: ['cyber_cypher', 'diwan'] })
    choose(g, card('diwan'), label(title), card('cyber_cypher'), label(title))
    for (const [site] of centrals) {
      assert.equal(installFee(g, g.corp.hand[0], 0, site), site === server ? 2 : 1)
      const encounter = move(reopen(g), run(site))
      const burst = actions(encounter).find(a => a.dynamic === 'auto-pump-and-break')
      assert.equal(!!burst, site === server)
      if (burst) assert.equal(move(encounter, burst).runner.credits, 19)
    }
  })
  test('Plague on ' + title + ' can decline counters after success', () => {
    const start = table([], { hand: ['plague'] })
    choose(start, card('plague'), label(title))
    for (const [other] of centrals.filter(([s]) => s !== server)) {
      const miss = choose(reopen(start), run(other), proceed)
      assert.ok(!actions(miss).some(answer(true)), 'The reward is restricted to ' + title)
    }
    choose(start, run(server), proceed)
    for (const accept of either) {
      const g = move(reopen(start), answer(accept))
      assert.equal(installed(g, 'plague').counters.virus ?? 0, accept ? 2 : 0)
    }
  })
}

test('Paintbrush grants each chosen type and Chameleon breaks the matching ice', () => {
  for (const t of ['barrier', 'code gate', 'sentry']) {
    const g = table(['paintbrush'], { ice: ['yagura', 'excalibur'], hand: ['chameleon'] })
    choose(g, card('chameleon'), mode(t), card('paintbrush'), card('excalibur'), label(t), hq)
    assert.ok(g.subtype(g.servers[0].ice[1], t))
    const pay = actions(g).find(a => a.id === 'chameleon' && !!a.breakCount)
    assert.ok(pay, 'Chameleon can break ' + t)
    move(g, pay)
    assert.equal(g.runner.credits, 21)
  }
})

for (const id of ['panchatantra', 'pelangi']) {
  test(id + ' adds exactly the selected subtype to the encountered ice', () => {
    const start = table([], { hand: [id], ice: ['yagura', 'ice_wall'] })
    choose(start, card(id), hq)
    if (id === 'pelangi') move(start, card(id))
    const branch = save(start)
    const choices = actions(start)
    const name = (a: Action) => a.label.split(' · ')[0].toLowerCase()
    const subtypes = choices.map(name).filter(t => t !== 'decline')
    for (const a of choices) {
      const g = move(branch(), a)
      const type = name(a)
      const [inner, outer] = g.servers[0].ice
      for (const t of subtypes) assert.equal(g.subtype(outer, t), t === type || outer.card.subtypes.includes(t), t)
      if (type === 'decline') assert.ok(!installed(g, id).marks.used)
      else {
        assert.equal(g.subtype(inner, type), inner.card.subtypes.includes(type))
        assert.ok(g.subtype(outer, 'barrier'))
        if (id === 'pelangi') assert.equal(installed(g, id).counters.virus, 1)
      }
    }
  })
}

test('Atman pays for permanent strength and Puffer can undo its power increase', () => {
  for (const n of [0, 3]) {
    const g = table([], { hand: ['atman', 'puffer'] })
    choose(g, card('atman'), mode(n), card('puffer'), card('puffer'), mode('add'))
    assert.equal(g.runner.credits, 17 - n)
    assert.equal(g.strength(installed(g, 'atman')), n)
    assert.equal(g.strength(installed(g, 'puffer')), 3)
    choose(g, card('puffer'), mode('remove'))
    assert.equal(g.strength(installed(g, 'puffer')), 2)
  }
})

test('Customized Secretary can leave a program in the shuffled stack and install a selected hosted copy', () => {
  const id = 'customized_secretary'
  const g = table([], { hand: [id], deck: ['cache', 'chameleon', 'mimic'] })
  choose(g, card(id), card('chameleon'))
  const one = move(reopen(g), decline)
  assert.deepEqual(ids(one.runner.other), ['chameleon'])
  move(g, card('mimic'))
  assert.deepEqual(ids(g.runner.other), [], 'No cards move before the selection is complete')
  move(g, decline)
  assert.deepEqual(ids(g.runner.other), ['chameleon', 'mimic'])
  assert.deepEqual(ids(g.runner.deck), ['cache'])
  choose(g, card(id), card('chameleon'), mode('sentry'))
  assert.ok(installed(g, 'chameleon'))
  assert.deepEqual(ids(g.runner.other), ['mimic'])
})

test('Muse installs from the chosen zone, including a failed stack search', () => {
  const start = table([], { hand: ['muse', 'corroder'], deck: ['mimic'], discard: ['yog_0'] })
  move(start, card('muse'))
  for (const [zone, id] of [['hand', 'corroder'], ['deck', 'mimic'], ['discard', 'yog_0']]) {
    const g = pick(reopen(start), zone)
    assert.deepEqual(actions(g).flatMap(a => a.id ?? []), [id])
    if (zone === 'deck') {
      const fail = move(reopen(g), decline)
      assert.deepEqual(ids(fail.rig), ['muse'])
      assert.deepEqual(ids(fail.runner.deck), ['mimic'])
    }
    move(g, card(id))
    assert.equal(installed(g, id)?.host, installed(g, 'muse'))
  }
})

test('Read Write Share swaps a grip card for a draw only if it hosts one', () => {
  const id = 'read_write_share'
  const start = move(table([], { hand: [id, 'diesel'] }), card(id))
  for (const use of either) {
    const g = move(reopen(start), use ? card('diesel') : decline)
    assert.deepEqual(ids(g.runner.hand), [use ? 'sure_gamble' : 'diesel'])
    assert.deepEqual(ids(g.runner.other), use ? ['diesel'] : [])
    if (use) {
      move(g, card(id))
      assert.equal(ids(g.runner.deck).filter(id => id === 'diesel').length, 2)
    }
  }
})

for (const id of ['davinci', 'savoir_faire']) {
  test(id + ' installs a program with its own choice and pays only the applicable fees', () => {
    const g = table([counters(id, 'power', 2)], { hand: ['chameleon', 'corroder'] })
    choose(g, card(id), card('chameleon'), mode('barrier'))
    assert.equal(g.runner.credits, id === 'davinci' ? 24 : 20)
    assert.ok(installed(g, 'chameleon'))
    assert.deepEqual(ids(g.runner.hand), ['corroder'])
  })
}

test('Djinn pays to search even if the Runner fails to find a virus', () => {
  const start = move(table(['djinn'], { deck: ['cache', 'mimic', 'imp'] }), card('djinn'))
  assert.ok(!actions(start).some(card('mimic')))
  for (const take of either) {
    const g = move(reopen(start), take ? card('imp') : decline)
    assert.equal(g.runner.credits, 23)
    assert.deepEqual(ids(g.runner.hand), take ? ['imp'] : [])
    assert.equal(g.runner.deck.length, take ? 2 : 3)
  }
})

test('Trope returns only the two chosen heap cards and is removed', () => {
  const g = table([counters('trope', 'power', 2)], { discard: ['mimic', 'cache', 'imp'] })
  choose(g, card('trope'), card('imp'), card('cache'))
  assert.deepEqual(ids(g.runner.discard), ['mimic'])
  assert.deepEqual(ids(g.runner.other), ['trope'])
  assert.equal(g.runner.deck.length, 5)
})

test('Incubator can supply Hemorrhage, but the Corp chooses the discarded card', () => {
  const g = table([counters('incubator', 'virus', 3), 'hemorrhage', 'imp'], {
    corp: { hand: ['ice_wall', 'hedge_fund'] },
  })
  choose(g, card('incubator'), card('hemorrhage'), card('hemorrhage'))
  assert.equal(g.actingSeat, 'corp')
  assert.ok(!g.project('runner').actions.some(card('ice_wall')))
  move(g, card('ice_wall'))
  assert.deepEqual(ids(g.corp.discard), ['ice_wall'])
  assert.equal(installed(g, 'hemorrhage').counters.virus, 1)
})

test('Misdirection spends two clicks regardless of the number of tags removed', () => {
  for (const n of [0, 2]) {
    const g = table(['misdirection'], { tags: 3 })
    choose(g, card('misdirection'), mode(n))
    assert.equal(g.runner.credits, 24 - n)
    assert.equal(g.runner.tags, 3 - n)
    assert.equal(g.runner.clicks, 2)
  }
})

for (const id of ['bishop', 'rook', 'knight', 'ika', 'hush']) {
  test(id + ' attaches to the chosen ice across servers', () => {
    const rig = id === 'hush' ? [] : [id]
    const g = table(rig, { ice: [{ id: 'yagura', hosted: rig.length ? [] : [id] }, 'ice_wall'],
      sites: [{ id: 'rd', ice: ['vanilla', 'lotus_field'] }] })
    choose(g, card(id), card('vanilla'))
    assert.equal(installed(g, id).host?.id, 'vanilla')
    assert.equal(installed(g, id).host?.server, 'rd')
  })
}

test('Pawn on innermost ice promotes a Caïssa from the heap or grip for free', () => {
  const start = table(['pawn'], { hand: ['knight'], discard: ['bishop'], ice: ['ice_wall'],
    sites: [{ id: 'rd', ice: ['yagura'] }] })
  choose(start, card('pawn'), card('ice_wall'), run('archives'), proceed)
  for (const id of ['knight', 'bishop']) {
    const g = move(reopen(start), card(id))
    assert.ok(installed(g, id))
    assert.ok(ids(g.runner.discard).includes('pawn'))
    assert.equal(g.runner.credits, 24)
  }
})

for (const [id, cost, clicks] of [['algernon', 2, 1], ['hyperdriver', 0, 3]] as const) {
  test(id + ' at turn start trades its cost for extra clicks only on acceptance', () => {
    const start = beginTurn([id])
    for (const use of either) {
      const g = move(reopen(start), answer(use))
      assert.equal(g.runner.credits, 24 - (use ? cost : 0))
      assert.equal(g.runner.clicks, 4 + (use ? clicks : 0))
      assert.equal(!!installed(g, id), id === 'algernon' || !use)
    }
  })
}

test('Optional morning counters charge the chosen amount and Trypano destroys its host at five', () => {
  for (const use of either) {
    const n = use ? 3 : 0
    const mammon = move(beginTurn(['mammon']), mode(n))
    assert.equal(mammon.runner.credits, 24 - n)
    assert.equal(installed(mammon, 'mammon').counters.power ?? 0, n)
    const darwin = move(beginTurn(['darwin']), answer(use))
    assert.equal(darwin.runner.credits, use ? 23 : 24)
    assert.equal(darwin.strength(installed(darwin, 'darwin')), use ? 1 : 0)
    const trypano = move(beginTurn([], [{ id: 'ice_wall', hosted: [counters('trypano', 'virus', 4)] }]), answer(use))
    assert.deepEqual(ids(trypano.corp.discard), use ? ['ice_wall'] : [])
    assert.deepEqual(ids(trypano.runner.discard), use ? ['trypano'] : [])
  }
})

test('Tracker creates a paid run only on the chosen central', () => {
  const start = beginTurn(['tracker'])
  const skip = pick(reopen(start), 'skip')
  assert.ok(!actions(skip).some(card('tracker')))
  for (const [site] of centrals) {
    const g = move(pick(reopen(start), site), card('tracker'))
    assert.equal(g.runner.credits, 22)
    assert.equal(g.run?.server, site)
  }
})

test('Deep Thought looks privately whereas Bug pays to reveal a Corp draw publicly', () => {
  for (const use of either) {
    const g = move(beginTurn([counters('deep_thought', 'virus', 3)]), answer(use))
    const bug = choose(table(['bug'], { active: 'corp' }), a => a.kind === 'draw', answer(use))
    assert.equal(bug.runner.credits, use ? 22 : 24)
    for (const seat of ['corp', 'runner'] as const) {
      assert.equal(g.project(seat).events!.some(e => e.kind === 'look' && e.ids?.includes('hedge_fund')), use && seat === 'runner')
      assert.equal(bug.project(seat).events!.some(e => e.kind === 'reveal' && e.ids?.includes('hedge_fund')), use)
    }
  }
})

for (const id of ['medium', 'nerve_agent', 'cupellation']) {
  test(id + ' adds the selected number of central accesses', () => {
    const hq = ['hedge_fund', 'beanstalk_royalties', 'ice_wall']
    const paid = id === 'cupellation'
    const start = table([paid ? { id, hosted: ['pad_campaign'] } : counters(id, 'virus', 2)], { corp: { hand: hq } })
    choose(start, run(id === 'medium' ? 'rd' : 'hq'), proceed)
    for (const n of [0, 2]) {
      const g = move(reopen(start), paid ? answer(n > 0) : mode(n))
      for (let i = 0; i < 3 && g.decisionState().choice.choose === 'access-card'; i++) pick(g, 'leave')
      assert.ok(!g.run)
      assert.equal(accesses(g).length, n + 1)
      assert.equal(new Set(accesses(g).map(a => a.id)).size, n + 1)
      if (paid) {
        assert.equal(g.runner.credits, n ? 23 : 24)
        assert.equal(!!installed(g, id), !n)
      } else assert.equal(installed(g, id).counters.virus, 3)
    }
  })
}

for (const [id, prompt, counter] of [['upya', 'optional-reward', 'power'], ['bankroll', 'store', 'credit'], ['conduit', 'add-virus-counter', 'virus']]) {
  test(id + ' can decline or collect its successful-run reward', () => {
    const start = move(table([id]), id === 'conduit' ? card(id) : run(id === 'bankroll' ? 'archives' : 'rd'))
    if (id === 'conduit') pick(next(start, 'access-card'), 'leave')
    next(start, prompt)
    for (const use of either) {
      const g = move(reopen(start), answer(use))
      assert.equal(installed(g, id).counters[counter] ?? 0, use ? 1 : 0)
    }
  })
}

test('Nga spends its last counter to sabotage, or keeps it without touching HQ', () => {
  const start = choose(table([counters('nga', 'power', 1)]), run('rd'), proceed)
  for (const use of either) {
    const g = move(reopen(start), answer(use))
    assert.equal(!!installed(g, 'nga'), !use)
    if (use) move(g, card('hedge_fund'))
    assert.equal(g.corp.hand.length, use ? 0 : 1)
  }
})

test('Equivocation can decline the reveal, leave the card on top, or force a draw before access', () => {
  const start = choose(table(['equivocation']), run('rd'), proceed)
  for (const action of ['decline', 'leave', 'draw']) {
    const g = move(reopen(start), answer(action !== 'decline'))
    assert.equal(g.project('corp').events!.some(e => e.kind === 'reveal'), action !== 'decline')
    if (action !== 'decline') move(g, answer(action === 'draw'))
    assert.equal(g.corp.hand.length, action === 'draw' ? 2 : 1)
    assert.equal(accesses(g)[0].id, action === 'draw' ? 'ice_wall' : 'hedge_fund')
  }
})

test('RNG Key pays the chosen prize only for the matching printed cost', () => {
  const start = choose(table(['rng_key']), run('rd'), proceed)
  for (const claim of ['draw', 'gain', 'miss', 'decline']) {
    const g = move(reopen(start), claim === 'decline' ? label('Decline') : mode(claim === 'miss' ? 0 : 5))
    const hit = claim === 'gain' || claim === 'draw'
    assert.equal(g.decisionState().choice.choose === 'prize', hit)
    if (hit) pick(g, claim)
    assert.equal(g.runner.credits, claim === 'gain' ? 27 : 24)
    assert.equal(g.runner.hand.length, claim === 'draw' ? 2 : 0)
    const revealed = g.project('corp').events!.flatMap(e => e.kind === 'reveal' ? e.ids ?? [] : [])
    assert.deepEqual(revealed, claim === 'decline' ? [] : ['hedge_fund'])
  }
  const zero = choose(table(['rng_key'], { corp: { deck: ['beanstalk_royalties'] } }), run('rd'), proceed, mode(0))
  pick(zero, 'gain')
  assert.equal(zero.runner.credits, 27)
})

test('World Tree can stop before or after trashing the old program, or install at a discount', () => {
  const start = choose(table(['world_tree', 'cache'], { deck: ['darwin', 'sure_gamble'] }), hq, proceed)
  for (const action of ['keep', 'fail', 'install']) {
    const g = move(reopen(start), action === 'keep' ? decline : card('cache'))
    assert.equal(!!installed(g, 'cache'), action === 'keep')
    if (action !== 'keep') move(g, action === 'fail' ? decline : card('darwin'))
    assert.equal(!!installed(g, 'darwin'), action === 'install')
    assert.equal(g.runner.credits, 24)
  }
})

for (const id of ['keyhole', 'stargate']) {
  test(id + ' replaces the breach, trashes the selected R&D card and may feed Consume', () => {
    const start = choose(table([id, 'consume']), card(id), proceed, card('ice_wall'))
    for (const use of either) {
      const g = move(reopen(start), answer(use))
      assert.deepEqual(ids(g.corp.discard), ['ice_wall'])
      assert.equal(installed(g, 'consume').counters.virus ?? 0, use ? 1 : 0)
      assert.equal(accesses(g).length, 0)
    }
  })
}

test('Analog Dreamers only replaces the breach when shuffling an unrezzed root card', () => {
  const id = 'analog_dreamers'
  const start = choose(table([id], { sites: [{ id: 'remote1', root: ['pad_campaign'] }] }), card(id), proceed)
  for (const use of either) {
    const g = pick(reopen(start), use ? '#target' : 'decline')
    assert.equal(ids(g.corp.deck).includes('pad_campaign'), use)
    assert.equal(accesses(g).length, use ? 0 : 1)
  }
})

test('Expert Schedule Analyzer trades the access for revealing HQ', () => {
  const id = 'expert_schedule_analyzer'
  const start = choose(table([id]), card(id), proceed)
  for (const use of either) {
    const g = move(reopen(start), answer(use))
    assert.equal(g.project('runner').events!.some(e => e.kind === 'reveal' && e.ids?.includes('hedge_fund')), use)
    assert.equal(accesses(g).length, use ? 0 : 1)
  }
})

test('Baker redirects the approach for one stealth credit or stays on Archives for free', () => {
  const initial = choose(table(['baker', ghost(2)]), card('baker'), proceed, proceed)
  for (const dest of ['stay', 'rd', 'hq']) {
    const g = pick(reopen(initial), dest)
    const site = dest === 'stay' ? 'archives' : dest
    assert.equal(installed(g, 'ghost_runner').counters.credit, dest === 'stay' ? 2 : 1)
    assert.ok(g.project('runner').events!.some(e => e.kind === 'successfulRun' && e.outcome?.server === site))
  }
})

test('At threat four Malandragem can remove itself to bypass ice too strong for its counters', () => {
  const id = 'malandragem'
  const g = move(table([counters(id, 'power', 2)], { ice: ['wall_of_thorns'],
    corp: { scored: ['send_a_message', 'project_atlas'] } }), hq)
  assert.ok(!actions(g).some(mode('spend')))
  move(g, mode('remove'))
  assert.equal(g.run?.phase, 'movement')
  assert.ok(ids(g.runner.other).includes(id))
})

for (const id of ['engolo', 'laamb', 'panchatantra', 'malandragem', 'heliamphora']) {
  test(id + ' declines both interchangeable copies without paying either cost', () => {
    // Ordinary matches may collapse interchangeable sources. Puzzles keep
    // the authored copies separate even when their visible stats agree.
    const g = fixture()
    g.active = 'runner'
    g.runner.credits = 10
    install(g, id)
    install(g, id)
    const archives = id === 'heliamphora'
    if (archives) add(g, 'hedge_fund', 'discard')
    else live(g, 'rototurret', 'hq')
    start(g)
    const credits = g.runner.credits
    move(g, run(archives ? 'archives' : 'hq'))
    if (archives) move(g, proceed)
    move(g, mode(archives ? 'skip-card' : 'skip-encounter'))
    assert.equal(g.runner.credits, credits)
    assert.equal(ids(g.rig).filter(k => k === id).length, 2)
    if (archives) assert.deepEqual(ids(g.corp.discard), ['hedge_fund'])
    else {
      assert.equal(g.run?.phase, 'encounter-ice')
      assert.ok(!g.subtype(g.servers[0].ice[0], 'code gate'))
      assert.ok(!g.subtype(g.servers[0].ice[0], 'barrier'))
      assert.ok(!g.rig.some(p => p.marks.used))
    }
  })
}

for (const [id, type] of [['laamb', 'barrier'], ['engolo', 'code gate']]) {
  test(id + ' buys its subtype for two credits and only then offers a break', () => {
    const initial = move(table([id], { ice: ['rototurret'] }), hq)
    for (const use of either) {
      const g = move(reopen(initial), answer(use))
      assert.equal(g.subtype(g.servers[0].ice[0], type), use)
      assert.equal(g.runner.credits, use ? 22 : 24)
      assert.equal(actions(g).some(a => !!a.breakCount), use)
    }
  })
}

for (const id of ['afterimage', 'curupira', 'laser_pointer', 'femme_fatale', 'physarum_entangler']) {
  test(id + ' bypasses only on acceptance and spends the appropriate resource', () => {
    const target = id === 'curupira' ? 'ice_wall' : 'rototurret'
    const marked = id === 'femme_fatale', hosted = id === 'physarum_entangler'
    const rig: Slot[] = marked || hosted ? [] : [id === 'curupira' ? counters(id, 'power', 3) : id]
    if (id === 'afterimage') rig.push(ghost(3))
    const initial = table(rig, { ice: ['vanilla', { id: target, hosted: hosted ? [id] : [] }], hand: marked ? [id] : [] })
    if (marked) choose(initial, card(id), card(target))
    move(initial, hq)
    for (const use of either) {
      const g = move(reopen(initial), answer(use))
      assert.equal(g.run?.phase, use ? 'movement' : 'encounter-ice')
      assert.equal(g.runner.credits, initial.runner.credits - ((marked || hosted) && use ? 2 : 0))
      if (id === 'curupira') assert.equal(installed(g, id).counters.power, use ? 0 : 3)
      if (id === 'afterimage') assert.equal(installed(g, 'ghost_runner').counters.credit, use ? 1 : 3)
      if (id === 'laser_pointer') assert.equal(!!installed(g, id), !use)
    }
  })
}

for (const [id, ice] of [['paperclip', 'wall_of_static'], ['mkultra', 'rototurret'], ['black_orchestra', 'yagura']]) {
  test(id + ' can stay in the heap or pay to join an encounter', () => {
    const initial = move(table([], { ice: [ice], discard: [id] }), hq)
    for (const use of either) {
      const g = move(reopen(initial), answer(use))
      assert.equal(!!installed(g, id), use)
      assert.equal(g.runner.credits, 24 - (use ? installed(g, id).card.cost! : 0))
      if (use && id === 'paperclip') {
        const strength = g.strength(installed(g, id))
        choose(g, card(id), mode(1))
        assert.equal(g.strength(installed(g, id)), strength + 1)
        assert.ok(!g.run!.subs[0].by)
      }
    }
  })
}

test('Fawkes funds the first point from stealth and optional additional strength from the pool', () => {
  const initial = choose(table(['fawkes', ghost(1)], { ice: ['rototurret'] }), hq, card('fawkes'))
  for (const n of [1, 3]) {
    const g = move(reopen(initial), mode(n))
    assert.equal(g.runner.credits, 25 - n)
    assert.ok(ids(g.runner.discard).includes('ghost_runner'))
    assert.equal(g.strength(installed(g, 'fawkes')), g.rig[0].card.strength! + n)
  }
})

const devas = ['aghora', 'sadyojata', 'vamadeva']
for (const id of devas) {
  test(id + ' swaps with the selected deva without paying an install fee', () => {
    const hand = devas.filter(d => d !== id)
    const g = choose(table([id], { hand }), card(id), card(hand[1]))
    assert.equal(g.runner.credits, 22)
    assert.deepEqual(ids(g.rig), [hand[1]])
    assert.deepEqual(new Set(ids(g.runner.hand)), new Set([hand[0], id]))
  })
}

test('God of War can take a tag at turn start for two virus counters', () => {
  const initial = beginTurn(['god_of_war'])
  for (const take of either) {
    const g = move(reopen(initial), answer(take))
    assert.equal(g.runner.tags, take ? 1 : 0)
    assert.equal(installed(g, 'god_of_war').counters.virus ?? 0, take ? 2 : 0)
  }
})

for (const id of ['yusuf', 'musaazi']) {
  test(id + ' can earn a virus and spend either its own or another program’s counters', () => {
    const initial = next(move(table([id]), run('archives')), 'gain-virus-counter')
    for (const take of either) {
      const g = move(reopen(initial), answer(take))
      assert.equal(installed(g, id).counters.virus ?? 0, take ? 1 : 0)
    }
    const g = table([counters(id, 'virus', 2), counters('imp', 'virus', 2)], { ice: ['ice_wall'] })
    move(g, hq)
    reachEncounter(g)
    const strength = g.strength(installed(g, id))
    move(g, a => a.id === id && a.label.includes('+1 strength'))
    for (const source of [id, 'imp']) {
      const paid = move(reopen(g), card(source))
      assert.equal(paid.strength(installed(paid, id)), strength + 1)
      assert.equal(installed(paid, id).counters.virus, source === id ? 1 : 2)
      assert.equal(installed(paid, 'imp').counters.virus, source === id ? 2 : 1)
    }
  })
}

test('Abaasy can replace a grip card on its first full break', () => {
  const initial = choose(table(['abaasy'], { ice: ['quandary'], hand: ['diesel'] }), hq, burst('abaasy'))
  for (const use of either) {
    const g = pick(reopen(initial), use ? '#target' : 'decline')
    assert.deepEqual(ids(g.runner.hand), [use ? 'sure_gamble' : 'diesel'])
    assert.deepEqual(ids(g.runner.discard), use ? ['diesel'] : [])
  }
})

test('Brahman returns itself or another non-virus program to the top of the stack', () => {
  const initial = choose(table(['brahman', 'imp', 'corroder'], { ice: ['ice_wall'] }), hq, burst('brahman'))
  assert.ok(!actions(initial).some(card('imp')))
  for (const id of ['corroder', 'brahman']) {
    const g = move(reopen(initial), card(id))
    assert.ok(!installed(g, id))
    assert.equal(g.runner.deck[0].id, id)
  }
})

test('Crypsis can keep itself installed by spending a virus after a break', () => {
  const initial = choose(table([counters('crypsis', 'virus', 1)], { ice: ['ice_wall'] }), hq, burst('crypsis'))
  const keep = pick(reopen(initial), 'virus')
  assert.equal(installed(keep, 'crypsis')?.counters.virus, 0)
  assert.deepEqual(ids(pick(initial, 'trash').runner.discard), ['crypsis'])
})

test('Endless Hunger can pay with its own copy and still break the subroutine', () => {
  const id = 'endless_hunger'
  const initial = choose(table([id, 'imp'], { ice: ['ice_wall'] }), hq, card(id))
  for (const payment of [id, 'imp']) {
    const g = move(reopen(initial), card(payment))
    assert.deepEqual(ids(g.runner.discard), [payment])
    assert.equal(g.run?.subs[0].by?.id, id)
    assert.equal(g.run?.phase, 'movement')
  }
})

test('Umbrella offers the Runner and Corp independent draws after one break', () => {
  const initial = choose(table(['umbrella'], { ice: [{ id: 'quandary', hosted: ['botulus'] }] }), hq, burst('umbrella'))
  for (const runner of either) for (const corp of either) {
    const g = move(reopen(initial), answer(runner))
    assert.equal(g.actingSeat, 'corp')
    move(g, answer(corp))
    assert.equal(g.runner.hand.length, runner ? 1 : 0)
    assert.equal(g.corp.hand.length, corp ? 2 : 1)
  }
})

test('Takobi can accept a second counter to spend on a different breaker', () => {
  const initial = choose(table([counters('takobi', 'power', 1), 'corroder', 'mimic'], { ice: ['ice_wall'] }), hq, burst('corroder'))
  const declined = move(reopen(initial), answer(false))
  assert.equal(installed(declined, 'takobi').counters.power, 1)
  // Keep the encounter open to observe the boost before it expires.
  const g = move(initial, answer(true))
  assert.equal(installed(g, 'takobi').counters.power, 2)
  g.apply('runner', 'stop/encounter-ice/always')
  choose(g, card('takobi'), card('mimic'))
  assert.equal(installed(g, 'takobi').counters.power, 0)
  assert.equal(g.strength(installed(g, 'mimic')), 6)
})

test('Pichação can grant a click after passing its host', () => {
  const initial = choose(table(['corroder'], { ice: [{ id: 'ice_wall', hosted: ['pichacao'] }] }), hq, burst('corroder'))
  for (const take of either) {
    const g = move(reopen(initial), answer(take))
    assert.equal(g.runner.clicks, take ? 4 : 3)
    assert.equal(installed(g, 'pichacao').host?.id, 'ice_wall')
  }
})

for (const id of ['sipa', 'inversificator', 'cordyceps']) {
  test(id + ' moves the selected ice between servers only on acceptance', () => {
    const own = id === 'inversificator'
    const ice = own ? 'quandary' : 'ice_wall'
    const initial = table(own ? [id] : [counters(id, 'virus', 1), 'corroder'], {
      ice: [ice], sites: [{ id: 'rd', ice: ['rototurret', 'vanilla'] }],
    })
    choose(initial, hq, burst(own ? id : 'corroder'))
    if (id === 'cordyceps') move(initial, proceed)
    for (const use of either) {
      const g = reopen(initial)
      if (use) {
        if (id === 'cordyceps') {
          move(g, card(ice))
          assert.equal(accesses(g).length, 0, 'The swap must finish before HQ access')
        }
        move(g, card('rototurret'))
      } else pick(g, 'decline')
      assert.deepEqual(ids(g.servers[0].ice), [use ? 'rototurret' : ice])
      assert.deepEqual(ids(g.servers.find(s => s.id === 'rd')!.ice), [use ? ice : 'rototurret', 'vanilla'])
      if (id === 'cordyceps') {
        assert.equal(installed(g, id).counters.virus, use ? 0 : 1)
        assert.deepEqual(accesses(g).map(a => a.id), ['hedge_fund'])
      }
    }
  })
}

test('Copycat switches the run to the chosen matching copy, or stays installed on decline', () => {
  const initial = table(['copycat', 'corroder'], { ice: ['ice_wall'],
    sites: ['rd', 'archives'].map(id => ({ id, ice: ['ice_wall'] })) })
  choose(initial, hq, burst('corroder'))
  for (const use of either) {
    const g = move(reopen(initial), answer(use))
    assert.equal(!!installed(g, 'copycat'), !use)
    if (use) move(g, a => a.card === g.servers.find(s => s.id === 'rd')!.ice[0].uid)
    assert.equal(g.run?.server, use ? 'rd' : 'hq')
    assert.equal(g.run?.phase, 'movement')
  }
})

test('Surfer follows the same barrier after an inward or outward swap', () => {
  const g = table(['surfer', 'corroder'], { ice: ['ice_wall', 'wall_of_static', 'vanilla'] })
  choose(g, hq, burst('corroder'), proceed, proceed, card('surfer'))
  for (const inward of either) {
    const after = move(reopen(g), card(inward ? 'ice_wall' : 'vanilla'))
    assert.equal(after.run?.position, inward ? 1 : 3)
    assert.equal(after.servers[0].ice[inward ? 0 : 2].id, 'wall_of_static')
    assert.equal(after.runner.credits, 21)
  }
})

const katana = { hand: ['diesel', 'sure_gamble', 'dirty_laundry'], ice: ['neural_katana'] }
test('Persephone may trade one stack card for one R&D card after the damage subroutine resolves', () => {
  const initial = choose(table(['persephone'], katana), hq, proceed)
  assert.equal(initial.runner.hand.length, 0)
  for (const use of either) {
    const g = move(reopen(initial), answer(use))
    assert.equal(g.runner.discard.length, use ? 4 : 3)
    assert.deepEqual(ids(g.corp.discard), use ? ['hedge_fund'] : [])
  }
})

test('Net Shield spends credits to save one card while Deus X trashes itself to prevent the chosen amount', () => {
  for (const id of ['net_shield', 'deus_x']) {
    const initial = choose(table([id], katana), hq, proceed)
    const shield = id === 'net_shield'
    for (const n of shield ? [0, 1] : [0, 1, 3]) {
      const g = move(reopen(initial), shield ? answer(n > 0) : mode(n))
      assert.equal(g.runner.hand.length, n)
      assert.equal(g.runner.credits, shield ? 24 - n : 24)
      assert.equal(!!installed(g, id), shield || !n)
    }
  }
})

test('Disrupter reduces the base of Shadow’s trace before either player bids', () => {
  const initial = choose(table(['disrupter'], { ice: ['shadow'] }), hq, proceed)
  for (const use of either) {
    const g = choose(reopen(initial), answer(use), mode(0), mode(0))
    assert.equal(g.runner.tags, use ? 0 : 1)
    assert.equal(!!installed(g, 'disrupter'), !use)
  }
})

const hidden = (id: string) => ({ id, rezzed: false })
test('Snitch can decline to expose, or jack out after seeing the ice', () => {
  const initial = move(table(['snitch'], { ice: [hidden('ice_wall')] }), hq)
  for (const act of ['decline', 'expose', 'escape']) {
    const g = move(reopen(initial), answer(act !== 'decline'))
    assert.equal(g.project('runner').events!.some(e => e.kind === 'reveal' && e.ids?.includes('ice_wall')), act !== 'decline')
    if (act !== 'decline') move(g, answer(act === 'escape'))
    assert.equal(!!g.run, act !== 'escape')
  }
})

test('False Echo forces the Corp to pay for the passed ice or return it to HQ', () => {
  const initial = choose(table(['false_echo'], { ice: [hidden('ice_wall')] }), hq, proceed)
  for (const act of ['decline', 'rez', 'return']) {
    const g = move(reopen(initial), answer(act !== 'decline'))
    if (act !== 'decline') {
      assert.equal(g.actingSeat, 'corp')
      move(g, answer(act === 'rez'))
    }
    assert.equal(!!installed(g, 'false_echo'), act === 'decline')
    assert.equal(g.corp.credits, act === 'rez' ? 11 : 12)
    assert.equal(ids(g.corp.hand).includes('ice_wall'), act === 'return')
  }
})

test('Wari hides all three ice titles until exposure and returns only a matching subtype', () => {
  const initial = choose(table(['wari'], { sites: [{ id: 'rd',
    ice: ['ice_wall', 'rototurret', 'yagura'].map(hidden) }] }), hq, proceed)
  const no = move(reopen(initial), answer(false))
  assert.ok(installed(no, 'wari'))
  assert.equal(no.corp.hand.length, 1)
  for (const type of ['barrier', 'code gate', 'sentry']) {
    const used = move(reopen(initial), answer(true))
    assert.ok(!installed(used, 'wari'))
    const named = pick(used, type)
    assert.ok(actions(named).every(a => !a.id))
    for (const matched of either) {
      const g = pick(reopen(named), matched ? '#match' : '#miss')
      assert.ok(!installed(g, 'wari'))
      assert.equal(g.corp.hand.length, matched ? 2 : 1)
      if (matched) assert.ok(g.corp.hand.some(p => p.card.subtypes.includes(type)))
    }
  }
})
