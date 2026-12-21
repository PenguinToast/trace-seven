import test from 'node:test'
import assert from 'node:assert/strict'
import { add, put, rez } from '../rulings/rigCases.ts'
import { whenOffered, board, refresh, play, run, endTurn, either, ask, take, success } from './runnerTable.ts'

for (const id of ['career_fair', 'modded', 'credit_kiting'])
  test(id + ' discounts the selected copy', () => {
    const { g, e, balance } = board(id)
    success(g)
    const target = id === 'career_fair' ? 'daily_casts' : 'torch'
    const p = add(g, target),
      held = add(g, target)
    play(g, e, p)
    assert.equal(p.zone, 'installed')
    assert.equal(held.zone, 'hand')
    assert.equal(g.runner.credits, balance - p.card.cost! + (id === 'credit_kiting' ? 8 : 3))
    assert.equal(g.runner.tags, +(id === 'credit_kiting'))
  })

for (const id of [
  'spark_of_inspiration',
  'frantic_coding',
  'the_price',
  'eureka',
  'beta_build',
  'reboot_cloudburst',
  'reboot_reverse_engineering',
]) {
  test(id + ' installs or passes without losing track of the unchosen cards', () => {
    for (const install of either) {
      const { g, e, balance } = board(id)
      const p = add(
        g,
        id === 'reboot_cloudburst'
          ? 'creeper'
          : id === 'reboot_reverse_engineering'
            ? 'hq_interface'
            : 'torch',
        'deck',
      )
      if (id === 'spark_of_inspiration') add(g, 'diesel', 'deck')
      const rest = g.runner.deck.filter((c) => c !== p)
      play(g, e, take(install, p), ...(id === 'beta_build' ? ['hq'] : []))
      const discard = ['the_price', 'eureka', 'frantic_coding'].includes(id)
      assert.equal(
        p.zone,
        install ? (id === 'beta_build' ? 'deck' : 'installed') : discard ? 'discard' : 'deck',
      )
      if (id === 'beta_build') {
        assert.equal(
          g.project('runner').events!.some((o) => o.kind === 'install' && o.id === p.id),
          install,
        )
        if (install) assert.equal(g.runner.deck[0], p)
      }
      assert.equal(
        rest.filter((c) => c.zone === 'discard').length,
        id === 'the_price' ? 3 : id === 'frantic_coding' ? 8 : 0,
      )
      if (id === 'reboot_cloudburst' && install) {
        assert.equal(e.host, p)
        assert.equal(g.strength(p), 3)
      }
      const discount =
        id === 'reboot_cloudburst'
          ? 0
          : id === 'reboot_reverse_engineering'
            ? 1
            : id === 'the_price'
              ? 3
              : id === 'frantic_coding'
                ? 5
                : 10
      assert.equal(g.runner.credits, balance - (install ? Math.max(0, p.card.cost! - discount) : 0))
    }
  })
}

for (const id of ['hostage', 'mutual_favor', 'special_order'])
  test(id + ' distinguishes failing to find, keeping the card and installing it', () => {
    for (const dest of ['deck', 'hand', ...(id === 'special_order' ? [] : ['installed'])]) {
      const { g, e, balance } = board(id)
      success(g)
      const p = add(g, id === 'hostage' ? 'kati_jones' : 'torch', 'deck')
      const install = dest === 'installed'
      play(g, e, take(dest !== 'deck', p), whenOffered(id === 'hostage' ? take(install, p) : ask(install)))
      assert.equal(p.zone, dest)
      assert.equal(g.runner.credits, balance - (install ? p.card.cost! : 0))
    }
  })

test('Rigging Up adds a power counter only if chosen', () => {
  for (const yes of either) {
    const { g, e, balance } = board('rigging_up')
    const p = add(g, 'revolver')
    add(g, 'torch')
    play(g, e, p, ask(yes))
    assert.equal(p.counters.power, 6 + Number(yes))
    assert.equal(g.runner.credits, balance - Math.max(0, p.card.cost! - 3))
  }
})

test('Scrounge installs one heap card and optionally bottoms a different copy', () => {
  for (const yes of either) {
    const { g, e, balance } = board('scrounge')
    const a = add(g, 'cleaver', 'discard'),
      b = add(g, 'torch', 'discard')
    play(g, e, a, take(yes, b))
    assert.equal(g.runner.credits, balance - a.card.cost!)
    assert.equal(a.zone, 'installed')
    if (yes) assert.equal(g.runner.deck.at(-1), b)
    else assert.equal(b.zone, 'discard')
  }
})

for (const id of ['rejig', 'scavenge'])
  test(id + ' pays with one installed copy and discounts a replacement', () => {
    const { g, e, balance } = board(id)
    const p = put(g, 'cleaver'),
      target = add(g, 'torch', id === 'rejig' ? 'hand' : 'discard')
    put(g, 'unity')
    play(g, e, p, target)
    assert.equal(p.zone, id === 'rejig' ? 'hand' : 'discard')
    assert.equal(target.zone, 'installed')
    assert.equal(g.runner.credits, balance - target.card.cost! + p.card.cost!)
  })

for (const id of ['mass_install', 'illumination'])
  test(id + ' can stop before or after an installation', () => {
    for (const yes of either) {
      const { g, e, balance } = board(id)
      const p = add(g, 'cleaver'),
        held = add(g, 'torch')
      play(g, e, take(yes, p), whenOffered('decline'))
      assert.equal(p.zone, yes ? 'installed' : 'hand')
      assert.equal(held.zone, 'hand')
      assert.equal(g.runner.credits, balance - (yes ? p.card.cost! - Number(id === 'illumination') : 0))
    }
  })

test('Compile returns an installed program to the stack bottom when the run ends', () => {
  for (const source of ['stack', 'heap', 'none', 'miss']) {
    const { g, e, balance } = board('compile')
    const p = add(g, 'cleaver', source === 'heap' ? 'discard' : 'deck')
    rez(g, 'ice_wall')
    add(g, 'project_atlas')
    const install = source === 'heap' || source === 'stack'
    play(
      g,
      e,
      'hq',
      source === 'heap' ? 1 : source === 'none' ? 2 : 0,
      whenOffered(take(source !== 'miss', p), 'break', 'decline'),
    )
    assert.equal(g.runner.points, install ? 2 : 0)
    assert.equal(
      g.project('runner').events!.some((o) => o.kind === 'install' && o.id === p.id),
      install,
    )
    assert.equal(p.zone, 'deck')
    if (install) assert.equal(g.runner.deck.at(-1), p)
    assert.equal(g.runner.credits, balance - Number(install))
  }
})

test('Diana’s Hunt trashes the program only if installed on encounter', () => {
  for (const yes of either) {
    const { g, e, balance } = board('dianas_hunt')
    const p = add(g, 'cleaver')
    rez(g, 'ice_wall')
    add(g, 'project_atlas')
    play(g, e, 'hq', take(yes, p), whenOffered('break'))
    assert.equal(p.zone, yes ? 'discard' : 'hand')
    assert.equal(g.runner.points, yes ? 2 : 0)
    assert.equal(g.runner.credits, balance - Number(yes))
  }
})

test('Déjà Vu recovers nothing, one non-virus, or one or two viruses', () => {
  for (const n of [-1, 0, 1, 2]) {
    const { g, e } = board('deja_vu')
    const a = add(g, 'grimoire', 'discard'),
      b = add(g, 'datasucker', 'discard'),
      c = add(g, 'conduit', 'discard')
    play(g, e, n < 0 ? a : take(n > 0, b), whenOffered(take(n === 2, c)))
    assert.deepEqual(g.runner.hand, n < 0 ? [a] : [b, c].slice(0, n))
  }
})

for (const id of ['uninstall', 'reboot_uninstall'])
  test(id + ' returns the exact cards to grip', () => {
    for (const n of id === 'uninstall' ? [1] : [0, 1, 2]) {
      const { g, e } = board(id)
      const rig = [put(g, 'cleaver'), put(g, 'akamatsu_mem_chip')]
      play(g, e, ...rig.slice(0, n), ...(id !== 'uninstall' && n < 2 ? ['decline'] : []))
      assert.deepEqual(g.runner.hand, rig.slice(0, n))
    }
  })

test('Multitasking discounts up to two installs after a successful run', () => {
  for (const n of [0, 1, 2]) {
    const { g, e, balance } = board('reboot_multitasking')
    const cards = [add(g, 'daily_casts'), add(g, 'hq_interface')]
    play(g, e, 'hq', ...cards.slice(0, n), ...(n < 2 ? ['decline'] : []))
    assert.equal(g.runner.credits, balance - [0, 1, 3][n])
    assert.equal(g.rig.length, n)
  }
})

test('Reboot installs the chosen heap card facedown if selected', () => {
  for (const yes of either) {
    const { g, e, balance } = board('reboot')
    const p = add(g, 'cleaver', 'discard')
    add(g, 'project_atlas', 'discard')
    play(g, e, take(yes, p))
    assert.equal(p.zone, yes ? 'installed' : 'discard')
    if (yes) assert.equal(g.activeCards().includes(p), false)
    assert.equal(g.runner.credits, balance)
    assert.equal(g.runner.points, 0)
    assert.ok(e.marks.removed)
  }
})

for (const id of ['reboot_bad_seed', 'contaminate', 'surge'])
  test(id + ' places virus counters on only the selected copy', () => {
    const { g, e, balance } = board(id)
    const bad = id === 'reboot_bad_seed'
    const a = bad ? put(g, 'ice_wall', 'hq') : put(g, 'datasucker')
    const b = bad ? put(g, 'ice_wall', 'rd') : put(g, 'datasucker')
    if (id === 'surge') {
      refresh(g)
      run(g, 'archives')
    }
    play(g, e, a)
    assert.equal(a.counters.virus, bad ? 1 : 3)
    assert.equal(b.counters.virus || 0, Number(id === 'surge'))
    assert.equal(g.runner.credits, balance + (bad ? 4 : 0))
  })

test('Emergent Creativity separates the discount from the optional search result', () => {
  for (const trash of either)
    for (const install of either) {
      const { g, e, balance } = board('emergent_creativity')
      const p = add(g, 'cleaver'),
        t = add(g, 'torch', 'deck')
      play(g, e, take(trash, p), take(install, t))
      assert.equal(p.zone, trash ? 'discard' : 'hand')
      assert.equal(t.zone, install ? 'installed' : 'deck')
      assert.equal(g.runner.credits, balance - (install ? 9 - (trash ? 3 : 0) : 0))
    }
})

test('Trade-In refunds half, rounded down, even without a replacement', () => {
  for (const yes of either) {
    const { g, e, balance } = board('trade_in')
    const p = put(g, 'dyson_mem_chip')
    put(g, 'akamatsu_mem_chip')
    const t = add(g, 'hq_interface', 'deck')
    play(g, e, p, take(yes, t))
    assert.equal(g.runner.credits, balance + 1)
    assert.equal(p.zone, 'discard')
    assert.equal(t.zone, yes ? 'hand' : 'deck')
  }
})

test('Planned Assault pays the printed price but waives the extra click on a nested diversion', () => {
  for (const yes of either) {
    const { g, e, balance } = board('planned_assault')
    const t = add(g, 'diversion_of_funds', 'deck')
    play(g, e, take(yes, t), whenOffered(4))
    assert.equal(g.runner.clicks, 4)
    assert.equal(g.corp.credits, 30 - (yes ? 4 : 0))
    assert.equal(g.runner.credits, balance + (yes ? 4 - t.card.cost! : 0))
    assert.equal(t.zone, yes ? 'discard' : 'deck')
  }
})

test('Meeting of Minds may skip the search, find no card or reveal the result twice', () => {
  for (const kind of ['virtual', 'connection'])
    for (const n of [0, 1, 2]) {
      const { g, e, balance } = board('meeting_of_minds')
      const type = kind === 'virtual' ? 'dreamnet' : 'kati_jones'
      const p = add(g, type),
        t = add(g, type, 'deck')
      play(g, e, kind, ask(n > 0), whenOffered(take(n === 2, t), p, t, 'decline'))
      assert.equal(g.runner.credits, balance + n)
      assert.equal(t.zone, n === 2 ? 'hand' : 'deck')
    }
})

test('In the Groove chooses a reward per paid installation', () => {
  const { g, e, balance } = board('in_the_groove')
  const a = add(g, 'akamatsu_mem_chip'),
    b = add(g, 'cleaver')
  play(g, e)
  play(g, a, 'gain-1-credit')
  play(g, b, 'draw-1-card')
  assert.equal(g.runner.credits, balance - 3)
  assert.equal(g.runner.hand.length, 1)
})

test('Window of Opportunity separates optional install and free rez', () => {
  for (const install of either)
    for (const freeRez of either) {
      const { g, e, balance } = board('window_of_opportunity')
      const p = add(g, 'cleaver')
      const ice = rez(g, 'ice_wall')
      rez(g, 'ice_wall')
      play(g, e, take(install, p), 'hq', ice, ask(freeRez))
      assert.equal(g.runner.credits, balance - (install ? 3 : 0))
      assert.equal(ice.rezzed, freeRez)
      assert.equal(g.corp.credits, 30)
      assert.equal(p.zone, install ? 'installed' : 'hand')
    }
})

test('Test Run returns a free install to the top of the stack at turn end', () => {
  for (const source of ['heap', 'stack'])
    for (const yes of source === 'heap' ? [true] : either) {
      const { g, e, balance } = board('test_run')
      const a = add(g, 'torch', 'discard'),
        b = add(g, 'cleaver', 'deck')
      add(g, 'unity', 'discard')
      const p = source === 'heap' ? a : b
      const before = p.zone
      play(g, e, source, whenOffered(take(yes, p), a, b))
      assert.equal(g.runner.credits, balance)
      assert.equal(p.zone, yes ? 'installed' : before)
      endTurn(g)
      if (yes) assert.equal(g.runner.deck[0], p)
      else assert.equal(p.zone, before)
    }
})

test('Privileged Access can install either heap card independently at Threat 3', () => {
  for (const resource of either)
    for (const program of either) {
      const { g, e, balance } = board('privileged_access')
      g.move(add(g, 'project_atlas'), 'scored')
      g.move(add(g, 'hostile_takeover'), 'scored')
      const r = add(g, 'daily_casts', 'discard'),
        p = add(g, 'cleaver', 'discard')
      play(
        g,
        e,
        ...(program
          ? ['install-a-program', p, take(resource, r)]
          : ['install-a-resource', take(resource, r), 'decline']),
      )
      assert.equal(g.runner.tags, 1)
      assert.equal(g.runner.credits, balance - Number(resource) - 3 * Number(program))
      assert.equal(p.zone, program ? 'installed' : 'discard')
      assert.equal(r.zone, resource ? 'installed' : 'discard')
    }
})

test('Rebirth changes the Runner identity but preserves lingering protection', () => {
  const { g, e } = board('rebirth')
  g.switchIdentity('noise_hacker_extraordinaire')
  g.runner.identity.marks.preventDamage = 1
  play(g, e, (a) => a.id === 'alice_merchant_clan_agitator')
  assert.equal(g.runner.identity.id, 'alice_merchant_clan_agitator')
  assert.equal(g.runner.identity.marks.preventDamage, 1)
  assert.ok(e.marks.removed)
})

test('Spree moves the chosen trojan to the chosen ice while keeping counters', () => {
  const { g, e } = board('spree')
  const a = rez(g, 'ice_wall', 'rd')
  const p = put(g, 'botulus'),
    q = put(g, 'botulus')
  const target = put(g, 'ice_wall', 'hq')
  put(g, 'enigma', 'hq')
  play(g, e, 'hq', (o) => o.kind === 'ability' && o.card === e.uid, p, target)
  assert.equal(p.host, target)
  assert.equal(q.host, a)
  assert.equal(p.counters.virus, 1)
})

test('Privileged Access spends scarce credits on the first chosen install', () => {
  for (const program of either) {
    const { g, e } = board('privileged_access')
    g.move(add(g, 'project_atlas'), 'scored')
    g.move(add(g, 'hostile_takeover'), 'scored')
    const a = add(g, 'daily_casts', 'discard'),
      b = add(g, 'cleaver', 'discard')
    g.runner.credits = e.card.cost! + 3
    play(g, e, program ? 'install-a-program' : 'install-a-resource', whenOffered(a, b))
    assert.equal(g.runner.tags, 1)
    assert.equal(g.runner.credits, program ? 0 : 2)
    assert.equal(a.zone, program ? 'discard' : 'installed')
    assert.equal(b.zone, program ? 'installed' : 'discard')
  }
})
