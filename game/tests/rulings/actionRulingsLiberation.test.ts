import {
  test,
  assert,
  registry,
  fixture,
  create,
  advance,
  installed,
  label,
  choose,
  chooseAbility,
  play,
  pile,
  inRun,
  proxy,
  use,
  act,
  identity,
} from './actionCases.ts'
import { choiceValue, type Decision } from '../../engine/api.ts'

test('NRDB 844 845 1011 · Beatriz and WAKE access R&D three times on HQ for Amelia but not Conduit', () => {
  const g = fixture(),
    p = installed(g, 'beatriz_friere_gonzalez'),
    c = installed(g, 'conduit')
  create(g, 'sure_gamble')
  const wake = installed(g, 'wake_implant_v2a_jrj'),
    am = installed(g, 'amelia_earhart')
  pile(g, 'hedge_fund', 4)
  use(g, p, choose('Spend 1'))
  assert.equal(am.counters.power, 1)
  assert.equal(wake.counters.power, 0)
  assert.ok(!c.counters.virus)
  assert.ok(g.flags['success:hq'])
  assert.ok(g.flags['breach:rd'])
})
test('NRDB 846 847 · Urban Art accepts a blanked non-virus trojan on ice (Magnet fixture)', () => {
  const g = fixture(),
    ice = installed(g, 'palisade', 'hq')
  const p = installed(g, 'urban_art_vernissage'),
    a = installed(g, 'monkeywrench'),
    b = installed(g, 'botulus')
  a.marks.muted = g.serial
  assert.equal(a.host, ice)
  advance(g.emit('turnStart'), (d) => {
    if (d.focus === p) {
      assert.ok(!d.options.some((o) => o.card === b.uid))
      return label(d, 'Monkeywrench')
    }
  })
  assert.equal(p.counters.credit, 2)
  assert.equal(a.zone, 'hand')
})
test('NRDB 849 851 852 · Strike Fund pays between trash and next instruction, never for a discard (Labor Rights and Patchwork fixtures)', () => {
  const g = fixture(),
    p = create(g, 'strike_fund'),
    q = create(g, 'cleaver')
  g.move(p, 'discard')
  advance(g.emit('discard'))
  assert.equal(g.runner.credits, 20)
  g.move(p, 'deck')
  advance(g.trashMany(g.runner.deck.slice(0, 3), 'runner'))
  assert.equal(g.runner.credits, 22)
  g.move(p, 'deck')
  g.shuffle('runner')
  advance(g.draw('runner', 1))
  g.runner.credits = 0
  advance(g.trash(p))
  advance(g.install(q, undefined, 2))
  assert.equal(q.zone, 'installed')
  assert.equal(g.runner.credits, 1)
})
test('NRDB 867 869 1342 · Archives attack grants Eru and Mercury accesses in R&D and activates the Archives campus (Divide and Conquer fixture)', () => {
  for (const direct of [true, false]) {
    const g = fixture(),
      p = installed(g, 'eru_ayase_pessoa')
    identity(g, 'mercury_chrome_libertador')
    const corp = identity(g, 'melies_u_only_the_brightest')
    corp.marks.secret = 3
    g.runner.points = g.runner.extraPoints = 3
    pile(g, 'hedge_fund', 4)
    let n = 0
    const tally = (d: Decision) => {
      if (d.phase === 'access') n++
      return undefined
    }
    if (direct) {
      use(g, p, tally)
      assert.equal(corp.marks.face, 3)
      assert.equal(g.corp.hand.length, 1)
    } else {
      inRun(g, 'archives')
      advance(g.breach('rd'), tally)
    }
    assert.equal(n, 3)
  }
})
test('NRDB 871 873 · Hannah takes no tag when the remote vanishes and can cash out untagged', () => {
  const g = fixture(),
    p = installed(g, 'hannah_wheels_pilintra'),
    q = installed(g, 'nico_campaign', 'new')
  proxy(g, 'corp', {
    on: {
      runStart: function* (g) {
        yield* g.trash(q)
      },
    },
  })
  use(g, p)
  assert.equal(g.runner.tags, 0)
  assert.ok(!g.flags.success)
  use(g, p)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.clicks, 4)
})
test('NRDB 874 · Shelter can mill the last stack card even when the later draw will be empty', () => {
  const g = fixture('corp')
  installed(g, 'lago_paranoa_shelter')
  const q = create(g, 'strike_fund', 'deck')
  installed(g, 'nico_campaign', 'new')
  assert.equal(q.zone, 'discard')
  assert.equal(g.runner.credits, 22)
})
test('NRDB 887 · Ozetti cannot discount its own rez at threat four', () => {
  const g = fixture('corp'),
    p = create(g, 'vovo_ozetti')
  g.runner.points = g.runner.extraPoints = 4
  advance(g.install(p, 'hq'))
  advance(g.rez(p))
  assert.equal(g.corp.credits, 19)
})
test('NRDB 898 929 · Armed Asset counts five distinct faceup types and Digital Life excludes itself', () => {
  const g = fixture('corp')
  for (const id of [
    'offworld_office',
    'nico_campaign',
    'palisade',
    'hedge_fund',
    'hedge_fund',
    'perfect_recall',
  ])
    pile(g, id, 1, 'discard')[0].faceup = true
  play(g, 'armed_asset_protection')
  assert.equal(g.corp.credits, 28)
  pile(g, 'hedge_fund', 4, 'hand')
  play(g, 'your_digital_life')
  assert.equal(g.corp.credits, 30)
})
test('NRDB 899 900 · Pivot can play an operation but is a single action and offers no expend ability', () => {
  const g = fixture('corp')
  installed(g, 'wage_workers', 'new')
  g.runner.points = g.runner.extraPoints = 3
  create(g, 'pivot')
  create(g, 'slash_and_burn_agriculture')
  pile(g, 'hedge_fund', 3)
  act(g)
  let chose = false
  act(g, 'Pivot', (d) => {
    if (d.prompt?.includes('Play or install')) {
      chose = true
      assert.ok(!d.options.some((o) => o.kind === 'expend'))
    }
    return label(d, 'Hedge Fund')
  })
  assert.ok(chose)
  assert.equal(g.flags.actions, 1)
  assert.equal(g.flags['played:operation'], 2)
})
test('NRDB 901 902 · Angelique expends from HQ or rezzes in the last approach window before damaging on access', () => {
  const g = fixture('corp'),
    p = create(g, 'angelique_garza_correa')
  g.runner.points = g.runner.extraPoints = 3
  pile(g, 'sure_gamble', 4, 'hand')
  const expend = registry[p.id].handAbilities!(g, p, 'corp', 'action')[0]
  advance(expend.exec!())
  assert.equal(g.runner.hand.length, 3)
  g.active = 'runner'
  const t = create(g, p.id)
  advance(g.install(t, 'hq'))
  advance(g.makeRun('hq'), (d) => (d.phase === 'approach-server' ? label(d, 'Rez') : undefined))
  assert.equal(g.runner.hand.length, 1)
})
test('NRDB 903 904 905 906 1246 · Tucana splits the discount, resolves install before mandatory rez, forfeits if needed and reveals unaffordable ice (419 fixture)', () => {
  for (const scenario of ['normal', 'poor', 'forfeit']) {
    const g = fixture('corp'),
      p = installed(g, 'tucana', 'new')
    installed(g, 'palisade', 'hq')
    const q = create(g, scenario === 'forfeit' ? 'biawak' : 'colossus', 'deck')
    const a = create(g, 'offworld_office')
    if (scenario === 'forfeit') g.move(a, 'scored')
    g.corp.credits = scenario === 'normal' ? 4 : scenario === 'poor' ? 1 : 2
    let observed = false,
      revealed = false
    proxy(g, 'runner', {
      on: {
        install: function* (g, _, t) {
          observed = t === q && !q.rezzed
        },
      },
    })
    g.revealCards = (_, cards) => {
      if (cards.includes(q)) revealed = true
    }
    advance(registry[p.id].on!.score(g, p), choose(q.card.title))
    assert.ok(observed)
    assert.equal(q.rezzed, scenario !== 'poor')
    assert.equal(g.corp.credits, scenario === 'poor' ? 1 : 0)
    if (scenario === 'poor') assert.ok(revealed)
    if (scenario === 'forfeit') assert.equal(a.zone, 'other')
  }
})
test('NRDB 924 926 927 928 · Oppo resolves two distinct tag instructions, can fund the second from Reality Plus and stays terminal (No One Home fixture)', () => {
  const g = fixture('corp')
  identity(g, 'nbn_reality_plus')
  g.flags.lastSteal = 1
  g.runner.points = g.runner.extraPoints = 4
  g.corp.credits = 5
  const tags: number[] = []
  proxy(g, 'runner', {
    on: {
      tag: function* (g) {
        tags.push(g.runner.tags)
      },
    },
  })
  play(g, 'oppo_research')
  assert.deepEqual(tags, [2, 4])
  assert.equal(g.corp.credits, 0)
  assert.equal(g.corp.clicks, 0)
})
test('NRDB 957 958 · Mindscaping damage is fixed at tags capped at three and may be chosen at zero', () => {
  for (const n of [0, 1, 5]) {
    const g = fixture('corp')
    g.runner.tags = n
    pile(g, 'cleaver', 5, 'hand')
    play(g, 'mindscaping', choose('net damage'))
    assert.equal(g.runner.hand.length, 5 - Math.min(n, 3))
  }
})
test('NRDB 959 · Adrian psi limits an opponent unable to spend credits to zero (RSVP fixture)', () => {
  const g = fixture()
  installed(g, 'adrian_seis', 'hq')
  g.flags.freezePool = 1
  let bid = false
  advance(g.makeRun('hq'), (d) => {
    if (d.options[0]?.pickPurpose === 'psiBid' && d.side === 'runner') {
      assert.deepEqual(
        d.options.map((o) => o.mode),
        [0],
      )
      bid = true
    }
    return undefined
  })
  assert.ok(bid)
  const result = g.project('runner').events?.find(e => e.kind === 'psi')
  assert.ok(result?.kind === 'psi')
  assert.equal(result.runner, 0)
})
test('NRDB 960 1247 · Charm Offensive must pay Daniela with two randomly selected grip cards in sampled order', () => {
  const g = fixture(),
    d = installed(g, 'daniela_jorge_inacio', 'hq')
  pile(g, d.id, 1, 'discard')
  pile(g, 'sure_gamble', 1)
  const a = create(g, 'cleaver'),
    b = create(g, 'carmen'),
    c = create(g, 'unity')
  const ranges: number[] = []
  g.random = (n) => {
    ranges.push(n)
    return n === 3 ? 1 : 0
  }
  play(g, 'charm_offensive', choose('Daniela'))
  assert.equal(d.zone, 'discard')
  assert.deepEqual(ranges, [3, 2])
  assert.deepEqual(g.runner.deck.slice(-2), [b, c])
  assert.deepEqual(g.runner.hand, [a])
})
test('NRDB 982 983 · Eye for an Eye trashes multiple accessed operations without a printed trash cost', () => {
  const g = fixture()
  pile(g, 'sure_gamble', 2, 'hand')
  pile(g, 'hedge_fund', 2, 'hand')
  play(g, 'eye_for_an_eye', choose('Trash a card from your grip'))
  assert.equal(g.corp.discard.length, 2)
  assert.equal(g.runner.hand.length, 0)
})
test('NRDB 984 985 986 · Privileged Access installs both in chosen order at threat, only from its own tag', () => {
  for (const first of ['program', 'resource', 'ping']) {
    const g = fixture()
    g.runner.points = g.runner.extraPoints = 3
    const a = pile(g, 'cleaver', 1, 'discard')[0],
      b = pile(g, 'daily_casts', 1, 'discard')[0]
    if (first === 'ping') advance(g.install(create(g, 'ping'), 'archives'))
    play(
      g,
      'privileged_access',
      (d) =>
        label(d, 'Install a ' + first) ??
        label(d, 'Rez Ping') ??
        label(d, 'Cleaver') ??
        label(d, 'Daily Casts'),
    )
    assert.deepEqual(g.rig, first === 'ping' ? [] : first === 'program' ? [a, b] : [b, a])
    assert.equal(g.runner.tags, 1)
  }
})
test('NRDB 993 994 1031 · Crew needs an encounter, Friend works untagged, and Valentina pays for her own threat removal', () => {
  const g = fixture(),
    p = installed(g, 'arruaceiras_crew')
  assert.deepEqual(registry[p.id].abilities!(g, p, 'runner', 'action'), [])
  use(g, installed(g, 'friend_of_a_friend'))
  assert.equal(g.runner.credits, 25)
  g.runner.tags = 1
  g.runner.points = g.runner.extraPoints = 3
  advance(g.install(create(g, 'valentina_ferreira_carvalho'), undefined, Infinity), choose('Remove 1 tag'))
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, 26)
})
test('NRDB 995 1293 1385 · Manuel checks tags before Rotary or effects during access resolve', () => {
  for (const [tag, rotary, n] of [
    [0, 0, 1],
    [0, 1, 2],
    [1, 1, 3],
  ]) {
    const g = fixture()
    installed(g, 'manuel_lattes_de_moura')
    if (rotary) installed(g, 'rotary')
    g.runner.tags = tag
    pile(g, 'hedge_fund', 4)
    proxy(g, 'corp', {
      on: {
        access: function* (g) {
          yield* g.tag(1)
        },
      },
    })
    const r = inRun(g, 'rd')
    advance(g.breach('rd'))
    assert.equal(r.accessed, n)
  }
})
test('NRDB 996 · The Corp chooses the HQ card for the basic trash cost on Manuel', () => {
  const g = fixture('corp'),
    p = installed(g, 'manuel_lattes_de_moura')
  g.runner.points = g.runner.extraPoints = 3
  g.runner.tags = 1
  const a = create(g, 'hedge_fund'),
    b = create(g, 'palisade')
  advance(
    g['basics']('corp').find((o) => o.card === p.uid && o.kind === 'trash-resource')!.exec!(),
    choose('Hedge Fund'),
  )
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'hand')
  assert.equal(p.zone, 'discard')
})
test('NRDB 997 · Meeting of Minds can reveal the connection just found', () => {
  const g = fixture(),
    q = create(g, 'cybertrooper_talut', 'deck')
  play(g, 'meeting_of_minds', choose('Talut'))
  assert.equal(q.zone, 'hand')
  assert.equal(g.runner.credits, 17)
})
test('NRDB 998 · Window of Opportunity cannot use run-only Cezve credits for its preceding install', () => {
  const g = fixture(),
    p = installed(g, 'cezve'),
    q = create(g, 'cleaver')
  g.runner.credits = 2
  play(g, 'window_of_opportunity', choose('Cleaver'))
  assert.equal(p.counters.credit, 2)
  assert.equal(q.zone, 'hand')
  assert.ok(g.flags.success)
})
test('NRDB 1010 · Amelia counts root upgrades as well as the R&D card', () => {
  const g = fixture(),
    p = installed(g, 'amelia_earhart')
  pile(g, 'hedge_fund')
  installed(g, 'vovo_ozetti', 'rd')
  installed(g, 'isaac_liberdade', 'rd')
  advance(g.makeRun('rd'))
  assert.equal(p.counters.power, 1)
})
test('NRDB 1012 1013 1014 · Juli ignores paid abilities and rewards one click ability even if it trashes its source', () => {
  const g = fixture(),
    p = installed(g, 'juli_moreira_lee')
  const lunch = installed(g, 'no_free_lunch')
  const friend = installed(g, 'friend_of_a_friend')
  const distributor = installed(g, 'smartware_distributor')
  act(g)
  act(g, chooseAbility(lunch, 'gain'))
  assert.equal(p.counters.power, 4)
  act(g, chooseAbility(friend, 'remove-tag'))
  assert.equal(p.counters.power, 3)
  assert.equal(g.runner.clicks, 4)
  act(g, chooseAbility(distributor))
  assert.equal(p.counters.power, 3)
  assert.equal(g.runner.clicks, 3)
})
test('NRDB 1015 1016 · Burner controls placement and order for both revealed cards', () => {
  for (const how of [
    [0, 0],
    [1, 1],
    [0, 1],
    [1, 0],
  ]) {
    const g = fixture(),
      a = create(g, 'palisade'),
      b = create(g, 'hedge_fund'),
      c = create(g, 'tithe', 'deck')
    let step = 0
    play(g, 'burner', (d) => (d.options[0][choiceValue] === 'top' ? how[step++] : label(d, 'Hedge Fund')))
    const want = [c]
    for (const [i, q] of [b, a].entries()) how[i] ? want.push(q) : want.unshift(q)
    assert.deepEqual(g.corp.deck, want)
    assert.deepEqual(g.project('corp').log.filter(line => line.startsWith('Runner puts')), how.map(bottom =>
      bottom ? 'Runner puts a card on the bottom of R&D · Burner' : 'Runner puts a card on top of R&D · Burner'))
  }
})
test('NRDB 1017 · Spree moves only an installed trojan', () => {
  const g = fixture(),
    a = installed(g, 'palisade', 'hq'),
    b = installed(g, 'tithe', 'rd')
  const t = installed(g, 'monkeywrench'),
    fresh = create(g, t.id)
  const p = create(g, 'spree')
  p.counters.power = 1
  assert.equal(t.host, a)
  inRun(g, 'rd')
  use(g, p)
  assert.equal(t.host, b)
  assert.equal(fresh.zone, 'hand')
})
test('NRDB 1018 · Trick Shot and Arissana can resolve in either order at the end of the first run', () => {
  for (const keep of [false, true]) {
    const g = fixture()
    identity(g, 'arissana_rocha_nahu_street_artist')
    const q = create(g, 'cleaver'),
      s = installed(g, 'nico_campaign', 'new').server
    let seen = false
    proxy(g, 'corp', {
      on: {
        runStart: function* (g) {
          if (g.run!.server === s) {
            seen = true
            assert.equal(q.zone, keep ? 'installed' : 'discard')
          }
        },
      },
    })
    play(
      g,
      'trick_shot',
      (d) => label(d, 'Install a program during') ?? label(d, keep ? 'Trick Shot' : 'Arissana'),
    )
    assert.ok(seen)
    assert.equal(q.zone, 'discard')
    assert.equal(g.run, undefined)
  }
})
test('NRDB 1019 1020 · Trick Shot pays only on the first run if it succeeds on R&D (redirection fixture)', () => {
  const g = fixture()
  installed(g, 'nico_campaign', 'new')
  const recorded: number[] = []
  proxy(g, 'corp', {
    on: {
      beforeApproach: function* (g) {
        g.run!.server = g.flags.runs === 1 ? 'hq' : 'rd'
      },
      breach: function* (g) {
        recorded.push(g.run!.source!.counters.credit)
        assert.equal(g.run!.extra, 0)
      },
    },
  })
  play(g, 'trick_shot')
  assert.deepEqual(recorded, [4, 4])
})
test('NRDB 1028 1029 1030 · Pretty Mary ignores root cards but counts modified accesses in R&D (Mwanza fixture)', () => {
  for (const extra of [0, 2]) {
    const g = fixture()
    installed(g, 'pretty_mary_da_silva')
    installed(g, 'vovo_ozetti', 'rd')
    pile(g, 'hedge_fund', 6)
    const r = inRun(g, 'rd', { extra })
    advance(g.breach('rd'))
    assert.equal(r.accessed, extra ? 5 : 2)
  }
})
