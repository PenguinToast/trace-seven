import type { Definition, Effect, Game, Piece, Flow, Site } from '../api.ts'

import type { Side } from '../../types.ts'

import { registry, duringRun, choosePrints } from '../api.ts'

import { cards } from '../../catalog.ts'

const C = 'corp',
  R = 'runner'

const central = ['hq', 'rd', 'archives']

const centralSite = (s: Site) => central.includes(s.id)

const remote = (s: Site) => !centralSite(s)

const iced = (s: Site) => s.ice.length > 0

const main = (s: Site) => ['hq', 'rd'].includes(s.id)

const site = (g: Game) => g.servers.find((s) => s.id === g.run?.server)

const advanceable = (q: Piece) => q.card.type === 'agenda' || !!registry[q.id].advanceable

const counter = (p: Piece, n: number, key = 'advancement') => {
  p.counters[key] = (p.counters[key] || 0) + n
}

const remove = (g: Game, p: Piece) => {
  g.move(p, 'other')
  g.log(p.card.title + ' leaves the game')
}

const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

const allCentrals = (g: Game) => central.every((id) => g.flags['success:' + id])

const hasTag = (g: Game) => g.runner.tags > 0

const defended = (g: Game) => g.servers.filter((s) => remote(s) && iced(s) && s.root.length).length

const types = ['event', 'hardware', 'program', 'resource']

const hwProg = (p: Piece) => ['program', 'hardware'].includes(p.card.type)

const prog = (p: Piece) => p.card.type === 'program'

const agenda = (p: Piece) => p.card.type === 'agenda'

const root = (p: Piece) => ['asset', 'upgrade', 'agenda'].includes(p.card.type)

const ice = (p: Piece) => p.card.type === 'ice'

const bottom = (g: Game, q: Piece) => {
  g.move(q, 'deck')
  const deck = g[q.owner].deck
  deck.push(deck.shift()!)
}

function reveal(g: Game, list: Piece[]) {
  if (list.length) g.revealCards(g.active, list)
}

function sample(g: Game, pieces: Piece[], n: number) {
  const list = [...pieces],
    out: Piece[] = []
  while (out.length < n && list.length) out.push(list.splice(g.random(list.length), 1)[0])
  return out
}

function* select(
  g: Game,
  side: Side,
  msg: string,
  pieces: Piece[],
  n: number,
  optional = true,
  distinct = false,
): Flow<Piece[]> {
  const out: Piece[] = []
  const limit = Math.min(n, distinct ? new Set(pieces.map((t) => t.id)).size : pieces.length)
  while (out.length < n) {
    const q = yield* g.pick(
      side,
      msg,
      pieces.filter((c) => !out.some((o) => (distinct ? o.id === c.id : o === c))),
      optional,
      undefined,
      { progress: { picked: out.map((t) => t.uid), limit } },
    )
    if (!q) break
    out.push(q)
  }
  return out
}

function* number(g: Game, side: Side, msg: string, max: number): Flow<number> {
  if (max <= 0) return 0
  return yield* g.choose(
    side,
    msg,
    Array.from({ length: max + 1 }, (_, i) => String(i)),
  )
}

function* run(g: Game, p: Piece, filter?: (s: Site) => boolean): Flow {
  const targets = filter ? g.servers.filter(filter) : g.servers
  if (!targets.length) return
  const s =
    targets[
      yield* g.choose(
        R,
        'Choose a server',
        targets.map((t) => ({ value: t.id, label: t.label })),
        p,
      )
    ]
  yield* g.makeRun(s.id, p)
}

function* install(
  g: Game,
  side: Side,
  list: Piece[],
  discount = 0,
  optional = true,
  server?: string,
  source?: Piece,
): Flow<Piece | undefined> {
  const q = yield* g.pick(
    side,
    'Choose a card to install',
    list.filter(
      (t) => g.canInstall(t, discount) && (!server || g.destinations(t).some((s) => s.id === server)),
    ),
    optional,
    source,
    { installDiscount: discount, server },
  )
  if (q) yield* g.install(q, server, discount)
  return q
}

function* installRemote(g: Game, list: Piece[]): Flow<Piece | undefined> {
  const destinations = (t: Piece) => g.destinations(t).filter((s) => !central.includes(s.id))
  const q = yield* g.pick(
    C,
    'Install in the root of a remote server?',
    list.filter((t) => root(t) && g.canInstall(t) && destinations(t).length),
    true,
    undefined,
    { installDiscount: 0 },
  )
  if (!q) return
  yield* g.install(q, yield* g.installDestination(q, 'Choose a remote', destinations(q)))
  return q
}

function* modes(
  g: Game,
  p: Piece,
  count: number,
  choices: Record<string, { label: string; effect: Effect }>,
): Flow {
  const options = Object.entries(choices).map(([value, mode]) => ({ value, label: mode.label }))
  for (let i = 0; i < count && options.length; i++) {
    const { value } = options.splice(yield* g.choose(p.owner, p.card.title, options, p), 1)[0]
    yield* choices[value].effect(g, p)
  }
}

const draw = (side: Side, n: number): Effect =>
  function* (g) {
    yield* g.draw(side, n)
  }

const gain = (side: Side, n: number): Effect =>
  function* (g) {
    g.gain(side, n)
  }

const freeRun: Effect = function* (g, p) {
  yield* run(g, p)
}

const runAt = (id: string): Effect =>
  function* (g, p) {
    yield* g.makeRun(id, p)
  }

const additionalCost = (type: string, payout: number, draws: number): Definition => ({
  canPlay: (g) => g.rig.some((q) => q.card.type === type),
  payExtra: function* (g, p) {
    const q = yield* g.pick(
      R,
      'Trash an installed ' + type,
      g.rig.filter((t) => t.card.type === type),
      false,
      p,
    )
    if (q) yield* g.trash(q)
  },
  play: function* (g) {
    g.gain(R, payout)
    if (draws) yield* g.draw(R, draws)
  },
})

const advance = (n: number): Effect =>
  function* (g, p) {
    const q = yield* g.pick(
      C,
      'Place ' + n + ' advancement counters',
      g.installed(C).filter(advanceable),
      false,
      p,
    )
    if (q) counter(q, n)
  }

const actionChange = (g: Game, n: number) => {
  g.flags.nextClicks = (g.flags.nextClicks || 0) + n
}

export function* sabotage(g: Game, n: number, detonating?: Piece): Flow {
  const hand: Piece[] = []
  for (let i = 0; i < n; i++) {
    const rest = g.corp.hand.filter((t) => !hand.includes(t))
    if (!rest.length) break
    const q = yield* g.pick(
      C,
      'Sabotage · trash from HQ or decline to trash the rest from R&D',
      rest,
      g.corp.deck.length >= n - i,
    )
    if (!q) break
    hand.push(q)
  }
  const trash = [...hand, ...g.corp.deck.slice(0, n - hand.length)]
  // Time Bomb trashes itself and sabotages as a single instruction.
  if (detonating) {
    detonating.marks.byRunner = 1
    trash.unshift(detonating)
  }
  yield* g.trashMany(trash, C)
}

function* search(g: Game, side: Side, matches: (p: Piece) => boolean) {
  const card = yield* g.pick(side, 'Search for a card to reveal', g[side].deck.filter(matches), true)
  if (card) {
    reveal(g, [card])
    g.move(card, 'hand')
  }
  g.shuffle(side)
  return card
}

function* setAsideAccess(g: Game, n: number, twice = false) {
  const set = g.corp.deck.slice(0, n)
  for (const q of set) {
    g.move(q, 'other')
    q.marks.setAsideRD = 1
  }
  if (set.length) g.log('Set aside faceup · ' + set.map((q) => q.card.title).join(', '))
  const q = g.run?.flags.onlyAccess ? undefined : yield* g.pick(R, 'Access one of the set-aside cards', set)
  if (q) yield* g.access(q)
  if (twice && g.runner.clicks > 0) {
    const extra = yield* g.pick(
      R,
      'Spend one click to access a second card?',
      set.filter((t) => t !== q && t.zone === 'other'),
      true,
    )
    if (extra) {
      g.runner.clicks--
      yield* g.access(extra)
    }
  }
  const rest = set.filter((t) => t.zone === 'other')
  if (rest.length) {
    for (const t of rest) g.move(t, 'deck')
    g.shuffle(C)
  }
}

const coreCost: Effect = function* (g, p) {
  yield* g.damage(1, 'core', p, true)
}

const stolen = (g: Game) => !!g.flags.lastSteal

const interfered = (g: Game) => !!(g.flags.lastSteal || g.flags.lastTrash)

const lockdown = (g: Game) => !g.activeCards(C).some((c) => c.card.subtypes.includes('lockdown'))

const trashHand = (payout: Effect): Effect =>
  function* (g, p) {
    if (p.marks.trashedFromHandOrDeck && (yield* g.yes(R, 'Use ' + p.card.title + '?', p)))
      yield* payout(g, p)
  }

function* payAtThreat(g: Game, p: Piece, fee: number, benefit: string): Flow<boolean> {
  if (
    threat(g) >= 3 &&
    g.money(C) >= fee &&
    (yield* g.yes(C, 'Pay ' + fee + ' credits to ' + benefit + '?', p))
  ) {
    yield* g.fund(C, fee)
    return true
  }
  return false
}

export function mark(g: Game) {
  const existing = central.find((id) => g.flags['mark:' + id])
  if (existing) return existing
  const s = g.servers[g.random(3)]
  g.flags['mark:' + s.id] = 1
  g.log('Mark · ' + s.label)
  return s.id
}

export const charge: Effect = function* (g, p) {
  const q = yield* g.pick(
    R,
    'Charge an installed card',
    g.rig.filter((c) => c.counters.power > 0),
    true,
    p,
  )
  if (q) counter(q, 1, 'power')
}

export const link = (g: Game) =>
  g.runner.identity.card.link +
  g.mod('link', undefined, R) +
  (g.runner.identity.id === 'hoshiko_shiro_untold_protagonist' && g.runner.identity.marks.face ? 1 : 0)
export const events: Record<string, Definition> = {
  charm_offensive: {
    play: runAt('archives'),
    on: {
      access: function* (g, p, q) {
        if (q?.zone === 'discard') p.marks[q.id] = 1
      },
      runEnd: function* (g, p) {
        const q = yield* g.pick(
          R,
          'Trash a rezzed copy?',
          g
            .installed(C)
            .filter((t) => t.rezzed && p.marks[t.id] && g.mod('trashGrip', t) <= g.runner.hand.length),
          true,
          p,
        )
        if (q) {
          q.marks.byRunner = 1
          yield* g.trash(q)
        }
      },
    },
  },

  scrounge: {
    play: function* (g) {
      yield* install(g, R, g.runner.discard.filter(prog), 0, false)
      const q = yield* g.pick(
        R,
        'Put a program on the bottom of the stack?',
        g.runner.discard.filter(prog),
        true,
      )
      if (q) bottom(g, q)
    },
  },

  shred: {
    play: freeRun,
    mod: { interceptEndRun: (_g, p) => (p.marks.used ? 0 : 1) },
    on: {
      wouldEndRun: function* (g, p) {
        p.marks.used = 1
        const n = site(g)?.root.length ?? 0
        if (
          n <= g.corp.hand.length &&
          (yield* g.yes(C, 'Reveal and trash ' + n + ' random cards from HQ to end the run?', p))
        ) {
          const set = sample(g, g.corp.hand, n)
          reveal(g, set)
          yield* g.trashMany(set, C, true)
        } else g.run!.flags.preventEnd = 1
      },
    },
  },

  clean_getaway: { play: freeRun, on: { success: gain(R, 6) } },

  lie_low: {
    play: function* (g, p) {
      if (
        (yield* g.choose(
          R,
          p.card.title,
          [
            { value: 'draw', label: 'Draw 4 cards' },
            { value: 'remove-tags', label: 'Remove up to 2 tags' },
          ],
          p,
        )) === 0
      )
        yield* g.draw(R, 4)
      else yield* g.removeTags(yield* number(g, R, 'How many tags?', Math.min(g.runner.tags, 2)))
    },
  },

  maintenance_access: {
    play: runAt('archives'),
    on: {
      beforeApproach: function* (g) {
        if (g.run?.server === 'archives') {
          g.run.server = 'hq'
          g.log('Runner redirects the run to HQ')
        }
      },
    },
  },

  transfer_of_wealth: {
    when: { success: (g) => g.run?.server === 'hq' },
    play: runAt('hq'),
    on: {
      success: function* (g) {
        const loss = Math.min(3, g.corp.credits)
        g.gain(C, -loss)
        yield* g.tag(1)
        g.gain(R, 2 * loss)
      },
    },
  },

  illumination: {
    when: { success: (g) => g.run?.server === 'rd' },
    play: runAt('rd'),
    on: {
      success: function* (g) {
        for (let i = 0; i < 3; i++) if (!(yield* install(g, R, g.runner.hand, 1))) break
      },
    },
  },

  ritual: {
    play: function* (g) {
      yield* g.draw(R, g.runner.clicks)
    },
  },

  nanomanagement: {
    play: function* (g) {
      g.corp.clicks += 2
    },
  },

  top_down_solutions: {
    play: function* (g) {
      yield* g.draw(C, 2)
      if (yield* install(g, C, g.corp.hand)) yield* install(g, C, g.corp.hand)
    },
  },

  peer_review: {
    play: function* (g, p) {
      const q = yield* g.pick(C, 'Keep one card hidden', g.corp.hand)
      reveal(
        g,
        g.corp.hand.filter((t) => t !== q),
      )
      g.gain(C, 7)
      yield* g.emit('agendaOpCredit', p)
      yield* installRemote(g, g.corp.hand)
    },
  },

  bigger_picture: {
    canPlay: hasTag,
    play: function* (g, p) {
      if (
        !(yield* g.choose(
          C,
          p.card.title,
          [
            { value: 'tag', label: 'Give 1 tag' },
            { value: 'take', label: 'Remove tags and take credits' },
          ],
          p,
        ))
      )
        yield* g.tag(1)
      else {
        const n = yield* number(g, C, 'Remove how many tags?', g.runner.tags)
        const loss = Math.min(g.runner.credits, 5 * n)
        yield* g.removeTags(n)
        g.gain(R, -loss)
        g.gain(C, loss)
      }
    },
  },

  ip_enforcement: {
    variableCost: (g, p, mod) =>
      number(g, C, 'Pay X credits and remove X tags', Math.min(g.runner.tags, g.money(C, 'play', p) - mod)),
    payExtra: function* (g, p) {
      yield* g.removeTags(p.marks.x)
    },
    play: function* (g, p) {
      const n = p.marks.x
      const q = yield* g.pick(
        C,
        'Install a stolen agenda',
        g.runner.scored.filter((t) => t.card.points === n),
      )
      if (q) {
        yield* g.uninstall(q, 'other')
        yield* g.install(q)
        if (g.runner.tags) counter(q, 1)
      }
    },
  },

  touch_ups: {
    play: function* (g) {
      const q = yield* g.pick(C, 'Place 2 advancement counters', g.installed(C).filter(advanceable))
      if (!q) return
      counter(q, 2)
      const type = types[yield* g.choose(C, 'Choose a Runner card type', types)]
      reveal(g, g.runner.hand)
      // Revealed cards are known for this choice, without making the grip public afterwards.
      const candidates = g.runner.hand.filter((c) => c.card.type === type)
      const chosen: Piece[] = []
      while (chosen.length < 2 && candidates.length) {
        const i = yield* choosePrints(C, 'Shuffle into the stack?', candidates, undefined, 'Done')
        if (i === candidates.length) break
        chosen.push(candidates.splice(i, 1)[0])
      }
      for (const card of chosen) g.move(card, 'deck')
      if (chosen.length) g.shuffle(R)
    },
  },

  key_performance_indicators: {
    play: function* (g, p) {
      yield* modes(g, p, 2, {
        'draw-1-card': { label: 'Draw 1 card', effect: draw(C, 1) },
        'shuffle-1-card-from-hq-into-r-d': {
          label: 'Shuffle 1 card from HQ into R&D',
          effect: function* (g) {
            const q = yield* g.pick(C, 'Shuffle into R&D', g.corp.hand)
            if (q) {
              g.move(q, 'deck')
              g.shuffle(C)
            }
          },
        },
        'install-ice-for-free': {
          label: 'Install ice for free',
          effect: function* (g) {
            yield* install(g, C, g.corp.hand.filter(ice), Infinity, false)
          },
        },
        'place-1-advancement-counter': { label: 'Place 1 advancement counter', effect: advance(1) },
        'gain-2-credits': { label: 'Gain 2 credits', effect: gain(C, 2) },
      })
    },
  },

  measured_response: {
    canPlay: (g) => threat(g) >= 4 && !!g.flags.lastSuccess,
    play: function* (g, p) {
      if (g.money(R) >= 8 && (yield* g.yes(R, 'Pay 8 credits to prevent 4 meat damage?', p)))
        yield* g.fund(R, 8)
      else yield* g.damage(4, 'meat', p)
    },
  },

  petty_cash: {
    canPlay: (g) => !g.flags.acted,
    play: function* (g, p) {
      g.gain(C, 5)
      if (p.marks.replay) g.corp.clicks++
    },
    discardAbilities: (g, p) =>
      g.canPlay(p) && g.corp.clicks > 0
        ? [
            {
              kind: 'play',
              card: p.uid,
              id: p.id,
              dynamic: 'discard-action',
              label: 'Play Petty Cash from Archives · ' + g.playCost(p) + ' cr',
              exec: function* () {
                g.corp.clicks--
                yield* g.play(p, true)
              },
            },
          ]
        : [],
  },

  chain_reaction: {
    canPlay: allCentrals,
    play: function* (g) {
      const targets = yield* select(g, R, 'Trash 2 installed Corp cards', g.installed(C), 2, false)
      yield* g.trashMany(targets, R)
      const q = yield* g.pick(C, 'Trash an installed Runner card', g.rig)
      if (q) yield* g.trashMany([q], C)
    },
  },

  take_a_dive: {
    when: { success: (g) => g.run?.server === 'rd' || g.run?.server === 'hq' },
    play: function* (g, p) {
      yield* run(g, p, main)
      remove(g, p)
    },
    on: {
      success: function* (g) {
        if (g.run?.flags.resolved) yield* g.badPublicity(1)
      },
    },
  },

  kompromat: {
    canPlay: (g) => g.servers.some(iced),
    play: function* (g, p) {
      yield* run(g, p, iced)
      remove(g, p)
    },
    on: {
      runEnd: function* (g, p) {
        if (!g.run?.successful) return
        const q = yield* g.pick(
          C,
          'Derez ice to avoid 1 bad publicity?',
          site(g)?.ice.filter((c) => c.rezzed) ?? [],
          true,
          p,
        )
        if (q) {
          q.rezzed = false
          yield* g.emit('derez', q)
        } else yield* g.badPublicity(1)
      },
    },
  },

  sell_out: additionalCost('resource', 4, 2),

  tailgate: {
    cost: (g) => -g.servers[0].ice.length,
    play: runAt('hq'),
    on: {
      success: function* (g) {
        if (g.run?.server === 'hq') g.run.extra += 2
      },
    },
  },

  aircheck: {
    creditFor: () => true,
    play: function* (g, p) {
      g.flags.freezePool = 1
      p.counters.credit = 4
      yield* run(g, p, main)
      if (p.marks.success && g.servers.some(remote) && (yield* g.yes(R, 'Run a remote server?', p)))
        yield* run(g, p, remote)
      g.flags.freezePool = 0
    },
    on: {
      runEnd: function* (g, p) {
        p.marks.success = Number(g.run!.successful)
      },
    },
  },

  beta_build: {
    play: function* (g, p) {
      const q = yield* install(
        g,
        R,
        g.runner.deck.filter((c) => prog(c) && !c.card.subtypes.includes('virus')),
        Infinity,
        true,
      )
      if (q) q.marks['beta:' + p.uid] = 1
      g.shuffle(R)
      yield* run(g, p)
    },
    when: { runEnd: (g, p) => g.run?.source === p },
    on: {
      runEnd: function* (g, p) {
        const q = g.rig.find((q) => q.marks['beta:' + p.uid])
        if (q) yield* g.uninstall(q, 'deck')
      },
    },
  },

  caveat_emptor: {
    play: function* (g, p) {
      const more = yield* g.choose(
        C,
        p.card.title,
        [
          { value: 'lose-click', label: 'Gain 6 · Runner loses a click next turn' },
          { value: 'gain-click', label: 'Gain 10 · Runner gains a click next turn' },
        ],
        p,
      )
      g.gain(C, more ? 10 : 6)
      actionChange(g, more ? 1 : -1)
    },
  },

  realloc: {
    play: function* (g) {
      const targets = yield* select(
        g,
        C,
        'Refund and derez 2 ice',
        g.installed(C).filter((c) => ice(c) && c.rezzed),
        2,
        false,
      )
      for (const q of targets) {
        g.gain(C, q.card.cost ?? 0)
        q.rezzed = false
        yield* g.emit('derez', q)
      }
    },
  },

  retirement_plan: {
    play: function* (g) {
      yield* install(
        g,
        C,
        g.corp.discard.filter((c) => c.card.type !== 'upgrade'),
        0,
        false,
      )
    },
  },

  cultivate: {
    play: function* (g) {
      const list = g.corp.deck.slice(0, 5)
      if (!list.length) return
      g.log('Top of R&D · ' + list.map((q) => q.card.title).join(', '), C)
      const discarded = yield* g.pick(C, 'Trash a card from R&D', list)
      if (discarded) yield* g.trash(discarded)
      const q = yield* g.pick(
        C,
        'Add a card to HQ',
        list.filter((t) => t.zone === 'deck'),
      )
      if (q) g.move(q, 'hand')
      const order = yield* select(
        g,
        C,
        'Arrange R&D · choose the top card first',
        list.filter((t) => t.zone === 'deck'),
        3,
        false,
      )
      for (const t of order.reverse()) g.move(t, 'deck')
    },
  },

  unleash: {
    canPlay: hasTag,
    payExtra: function* (g) {
      yield* g.removeTags(1)
    },
    play: function* (g) {
      const q = yield* g.pick(
        C,
        'Rez a piece of ice for free',
        g.installed(C).filter((t) => ice(t) && !t.rezzed),
      )
      if (!q) return
      yield* g.rez(q, Infinity)
      const subs = g.subs(q)
      if (q.rezzed && subs.length) {
        const i = yield* g.choose(
          C,
          'Resolve one subroutine?',
          [...subs.map((s, i) => ({ value: i, label: s.label })), { value: 'decline', label: 'Decline' }],
          q,
        )
        if (subs[i]) yield* g.fireSub(q, subs[i])
      }
    },
  },

  flood_the_market: {
    play: function* (g, p) {
      yield* advance(defended(g))(g, p)
    },
  },

  scapegoat: {
    play: function* (g, p) {
      if (
        !(yield* g.choose(
          R,
          p.card.title,
          [
            { value: 'publicity', label: 'Remove 2 bad publicity' },
            { value: 'shuffle', label: 'Corp chooses one of your installed cards to shuffle away' },
          ],
          p,
        ))
      )
        yield* g.badPublicity(-2)
      else {
        const q = yield* g.pick(C, 'Shuffle a Runner card into the stack', g.rig)
        if (q) {
          yield* g.uninstall(q, 'deck')
          g.shuffle(R)
        }
      }
    },
  },

  myoshu: {
    canPlay: (g) => !!g.flags.scoredOlder,
    play: function* (g, p) {
      g.move(p, 'scored')
    },
    mod: { points: (_g, p, t) => (t === p ? 2 : 0) },
  },

  reanimation_protocol: {
    play: function* (g) {
      const q = yield* g.pick(C, 'Install and rez ice from Archives', g.corp.discard.filter(ice))
      if (!q) return
      yield* g.installAndRez(q, 10)
      if (q.rezzed && !q.card.subtypes.includes('liability')) yield* g.badPublicity(1)
    },
  },

  vulture_fund: {
    play: function* (g) {
      g.gain(C, 14)
      yield* g.badPublicity(1)
    },
  },

  isolation: additionalCost('resource', 7, 0),

  spec_work: additionalCost('program', 4, 2),

  always_have_a_backup_plan: {
    play: function* (g, p) {
      yield* run(g, p)
      const retry = g.servers.find((s) => p.marks['server:' + s.id])
      if (retry && (yield* g.yes(R, 'Run ' + retry.label + ' again?', p))) {
        p.marks.retry = 1
        yield* g.makeRun(retry.id, p, { flags: { freeRun: 1 } })
      }
    },
    on: {
      encounter: function* (g, p, q) {
        if (!q) return
        if (p.marks.retry) {
          if (p.marks[q.uid]) g.run!.flags.bypass = 1
        } else {
          for (const t of g.installed(C)) delete p.marks[t.uid]
          p.marks[q.uid] = 1
        }
      },
      runEnd: function* (g, p) {
        if (!g.run?.successful) p.marks['server:' + g.run!.server] = 1
      },
    },
  },

  blueberry_diesel: {
    play: function* (g) {
      const list = g.runner.deck.slice(0, 2)
      if (list.length) g.log('Top of stack · ' + list.map((c) => c.card.title).join(', '), R)
      const q = yield* g.pick(R, 'Put one on the bottom?', list, true)
      if (q) bottom(g, q)
      yield* g.draw(R, 2)
    },
  },

  in_the_groove: {
    canPlay: (g) => !g.flags.acted,
    play: function* (g, p) {
      p.marks.untilEndOfTurn = 1
    },
    when: { install: (_g, _p, t) => t?.owner === R && (t.card.cost ?? 0) > 0 },
    on: {
      install: function* (g, p) {
        yield* modes(g, p, 1, {
          'gain-1-credit': { label: 'Gain 1 credit', effect: gain(R, 1) },
          'draw-1-card': { label: 'Draw 1 card', effect: draw(R, 1) },
        })
      },
    },
  },

  khusyuk: {
    play: runAt('rd'),
    on: {
      replaceBreach: function* (g) {
        if (g.run?.server !== 'rd') return
        g.run.flags.noBreach = 1
        const costs = [...new Set(g.rig.map((q) => q.card.cost || 0).filter((n) => n > 0))].sort(
          (a, b) => a - b,
        )
        const label = [...costs.map((n) => String(n)), 'Unmatched cost']
        const cost =
          costs[
            yield* g.choose(
              R,
              'Choose an install cost',
              label.map((label, i) => ({ value: costs[i] ?? 'unmatched', label })),
            )
          ]
        yield* setAsideAccess(g, Math.min(6, g.rig.filter((t) => t.card.cost === cost).length))
      },
    },
  },

  direct_access: {
    payExtra: function* (g) {
      g.flags.blank = 1
    },
    play: function* (g, p) {
      yield* run(g, p)
      if (yield* g.yes(R, 'Shuffle Direct Access into the stack?', p)) {
        g.move(p, 'deck')
        g.shuffle(R)
      }
      g.flags.blank = 0
      yield* g.emit('unblanked')
    },
  },

  rejig: {
    canPlay: (g) => g.rig.some(hwProg),
    play: function* (g) {
      const q = (yield* g.pick(R, 'Return a card to the grip', g.rig.filter(hwProg)))!
      yield* g.uninstall(q, 'hand')
      while (g.memory() > g.maxMemory()) {
        const old = yield* g.pick(
          R,
          'Free memory · Trash a program',
          g.rig.filter((t) => t.card.type === 'program'),
        )
        if (!old) break
        yield* g.trash(old)
      }
      yield* install(g, R, g.runner.hand.filter(hwProg), q.card.cost ?? 0, false)
    },
  },

  fully_operational: {
    play: function* (g, p) {
      const options = {
        'gain-2-credits': { label: 'Gain 2 credits', effect: gain(C, 2) },
        'draw-2-cards': { label: 'Draw 2 cards', effect: draw(C, 2) },
      }
      yield* modes(g, p, 1, options)
      const count = defended(g)
      for (let i = 0; i < count; i++) yield* modes(g, p, 1, options)
    },
  },

  red_level_clearance: {
    play: function* (g, p) {
      yield* modes(g, p, 2, {
        'gain-2-credits': { label: 'Gain 2 credits', effect: gain(C, 2) },
        'draw-2-cards': { label: 'Draw 2 cards', effect: draw(C, 2) },
        'gain-1-click': {
          label: 'Gain 1 click',
          effect: function* (g) {
            g.corp.clicks++
          },
        },
        'install-a-non-agenda': {
          label: 'Install a non-agenda',
          effect: function* (g) {
            yield* install(
              g,
              C,
              g.corp.hand.filter((t) => !agenda(t)),
              0,
              false,
            )
          },
        },
      })
    },
  },

  complete_image: {
    canPlay: (g) => g.runner.points >= 3 && !!g.flags.lastSuccess,
    play: function* (g, p) {
      // The menu comes from the public library, never the actual opponent list.
      const all = Object.values(cards).filter((c) => c.side === R && c.type !== 'identity')
      for (;;) {
        const c = all[yield* choosePrints(C, 'Name a card', all, p)]
        g.log('Corp names ' + c.title)
        if (!(yield* g.damage(1, 'net', p)).some((q) => q.id === c.id)) break
      }
    },
  },

  focus_group: {
    canPlay: (g) => !!g.flags.lastSuccess,
    play: function* (g) {
      const type = types[yield* g.choose(C, 'Choose a Runner card type', types)]
      reveal(g, g.runner.hand)
      const n = yield* number(
        g,
        C,
        'Pay for how many advancements?',
        Math.min(g.corp.credits, g.runner.hand.filter((q) => q.card.type === type).length),
      )
      if (!n) return
      const q = yield* g.pick(C, 'Place ' + n + ' advancement counters', g.installed(C))
      if (q) {
        yield* g.fund(C, n)
        counter(q, n)
      }
    },
  },

  game_over: {
    canPlay: stolen,
    play: function* (g) {
      const type = types[yield* g.choose(C, 'Choose a Runner card type', types)]
      const targets = g.rig.filter((q) => q.card.type === type && !g.subtype(q, 'icebreaker'))
      const spared: Piece[] = []
      while (g.money(R) >= 3) {
        const q = yield* g.pick(
          R,
          'Pay 3 credits to save this card?',
          targets.filter((t) => !spared.includes(t)),
          true,
        )
        if (!q) break
        yield* g.fund(R, 3)
        spared.push(q)
      }
      yield* g.trashMany(
        targets.filter((t) => !spared.includes(t) && t.zone === 'installed'),
        C,
      )
      yield* g.badPublicity(1)
    },
  },

  secure_and_protect: {
    play: function* (g) {
      const q = yield* g.pick(C, 'Search R&D for ice', g.corp.deck.filter(ice), true)
      if (q) {
        reveal(g, [q])
        g.move(q, 'other')
      }
      g.shuffle(C)
      if (q) {
        const sites = central.map((id) => g.servers.find((s) => s.id === id)!)
        yield* g.install(q, yield* g.installDestination(q, 'Protect a central', sites, 3), 3)
      }
    },
  },

  moshing: {
    canPlay: (g, p) => g.runner.hand.length >= 3 + Number(p.zone === 'hand'),
    payExtra: function* (g) {
      yield* g.trashMany(yield* select(g, R, 'Trash 3 cards', g.runner.hand, 3, false), R)
    },
    play: function* (g) {
      g.gain(R, 3)
      yield* g.draw(R, 3)
    },
  },

  bravado: {
    canPlay: (g) => g.servers.some(iced),
    play: function* (g, p) {
      yield* run(g, p, iced)
    },
    on: {
      runEnd: function* (g) {
        g.gain(R, 6 + Object.keys(g.run!.flags).filter((key) => key.startsWith('passed:')).length)
      },
    },
  },

  harmony_ar_therapy: {
    play: function* (g, p) {
      const targets = yield* select(
        g,
        R,
        'Shuffle up to five different cards into the stack',
        g.runner.discard,
        5,
        true,
        true,
      )
      for (const q of targets) g.move(q, 'deck')
      g.shuffle(R)
      remove(g, p)
    },
  },

  next_activation_command: {
    canPlay: lockdown,
    mod: { strength: (_g, _p, t) => (t && ice(t) ? 2 : 0), nonBreaker: () => 1 },
  },

  hyoubu_precog_manifold: {
    canPlay: lockdown,
    play: function* (g, p) {
      const s =
        g.servers[
          yield* g.choose(
            C,
            'Choose a server',
            g.servers.map((s) => ({ value: s.id, label: s.label })),
          )
        ]
      p.marks[s.id] = 1
      g.log('Corp selects ' + s.label)
    },
    when: { success: (g, p) => !!p.marks[g.run!.server] },
    on: {
      success: function* (g) {
        // No visible deduction until both votes are in.
        const corp = yield* number(g, C, 'Secret Psi bid', Math.min(g.money(C), 2))
        const runner = yield* number(g, R, 'Secret Psi bid', Math.min(g.money(R), 2))
        yield* g.fund(C, corp)
        yield* g.fund(R, runner)
        g.log('Psi bids · Corp ' + corp + ' / Runner ' + runner)
        if (corp !== runner) g.endRun()
      },
    },
  },

  kakurenbo: {
    play: function* (g, p) {
      const list = yield* select(g, C, 'Trash cards from HQ?', g.corp.hand, g.corp.hand.length)
      yield* g.trashMany(list, C)
      for (const t of g.corp.discard.slice()) {
        t.faceup = false
        g.move(t, 'discard')
      }
      const q = yield* installRemote(g, g.corp.discard)
      if (q) counter(q, 2)
      remove(g, p)
    },
  },

  sync_rerouting: {
    canPlay: lockdown,
    on: {
      runStart: function* (g, p) {
        if (g.money(R) >= 4 && (yield* g.yes(R, 'Pay 4 credits to avoid 1 tag?', p))) yield* g.fund(R, 4)
        else yield* g.tag(1)
      },
    },
  },

  argus_crackdown: {
    canPlay: lockdown,
    on: {
      success: function* (g, p) {
        if (site(g)?.ice.length) yield* g.damage(2, 'meat', p)
      },
    },
  },

  napd_cordon: {
    canPlay: lockdown,
    mod: { stealCost: (_g, _p, t) => 4 + 2 * (t?.counters.advancement ?? 0) },
  },

  digital_rights_management: {
    canPlay: (g) => g.serial > 1 && !g.flags.lastHQ,
    play: function* (g) {
      g.flags.noScore = 1
      yield* search(g, C, agenda)
      yield* installRemote(g, g.corp.hand)
    },
  },

  chastushka: {
    play: runAt('hq'),
    on: {
      replaceBreach: function* (g) {
        if (g.run?.server === 'hq') {
          g.run.flags.noBreach = 1
          yield* sabotage(g, 4)
        }
      },
    },
  },

  running_hot: {
    payExtra: coreCost,
    play: function* (g) {
      g.runner.clicks += 3
    },
  },

  steelskin_scarring: {
    when: { selfTrash: (_g, p) => !!p.marks.trashedFromHandOrDeck },
    play: draw(R, 3),
    trash: trashHand(draw(R, 2)),
  },

  carpe_diem: {
    play: function* (g, p) {
      const s = mark(g)
      g.gain(R, 4)
      if (yield* g.yes(R, 'Run your mark?', p)) yield* g.makeRun(s, p)
    },
  },

  pinhole_threading: {
    play: freeRun,
    on: {
      replaceBreach: function* (g) {
        const r = g.run!
        r.flags.noBreach = 1
        if (r.flags.onlyAccess) return
        const q = yield* g.pick(
          R,
          'Access a card in the root of another server',
          g.servers.filter((s) => s.id !== r.server).flatMap((s) => s.root),
        )
        if (q) {
          r.flags.blockAgenda = 1
          yield* g.access(q)
          r.flags.blockAgenda = 0
        }
      },
    },
  },

  deep_dive: {
    canPlay: allCentrals,
    play: function* (g) {
      yield* setAsideAccess(g, 8, true)
    },
  },

  into_the_depths: {
    play: freeRun,
    on: {
      success: function* (g, p) {
        yield* modes(g, p, g.run!.flags.passed || 0, {
          'gain-4-credits': { label: 'Gain 4 credits', effect: gain(R, 4) },
          'install-a-program-from-the-stack': {
            label: 'Install a program from the stack',
            effect: function* (g) {
              yield* install(g, R, g.runner.deck.filter(prog))
              g.shuffle(R)
            },
          },
          'charge-an-installed-card': { label: 'Charge an installed card', effect: charge },
        })
      },
    },
  },

  rigging_up: {
    play: function* (g, p) {
      const q = yield* install(g, R, g.runner.hand.filter(hwProg), 3, false)
      if (q && q.counters.power > 0 && (yield* g.yes(R, 'Charge ' + q.card.title + '?', p)))
        counter(q, 1, 'power')
    },
  },

  big_deal: {
    play: function* (g, p) {
      const q = yield* g.pick(C, 'Place 4 advancement counters', g.installed(C))
      if (q) {
        counter(q, 4)
        if (g.canScore(q) && (yield* g.yes(C, 'Score ' + q.card.title + '?', p))) yield* g.score(q)
      }
      remove(g, p)
    },
  },

  mitosis: {
    canPlay: (g) => g.corp.hand.some((t) => g.canInstall(t) && g.destinations(t).some((s) => s.id === 'new')),
    play: function* (g) {
      for (let i = 0; i < 2; i++) {
        const q = yield* install(g, C, g.corp.hand, 0, true, 'new')
        if (!q) break
        q.marks.noScoreRez = g.serial
        counter(q, 2)
      }
    },
  },

  backroom_machinations: {
    canPlay: hasTag,
    play: function* (g, p) {
      yield* g.removeTags(1)
      g.move(p, 'scored')
    },
    mod: { points: (_g, p, t) => (t === p ? 1 : 0) },
  },

  extract: {
    play: function* (g) {
      g.gain(C, 6)
      const q = yield* g.pick(C, 'Trash a card for 3 more credits?', g.installed(C), true)
      if (q) {
        yield* g.trash(q)
        g.gain(C, 3)
      }
    },
  },

  mutually_assured_destruction: {
    play: function* (g) {
      const list = g.installed(C).filter((t) => t.rezzed)
      const targets = yield* select(g, C, 'Trash rezzed cards for tags', list, list.length)
      yield* g.trashMany(targets, C)
      if (targets.length) yield* g.tag(targets.length)
    },
  },

  trust_operation: {
    canPlay: hasTag,
    play: function* (g) {
      const q = yield* g.pick(
        C,
        'Trash a resource',
        g.rig.filter((t) => t.card.type === 'resource'),
      )
      if (q) yield* g.trash(q)
      const card = yield* install(g, C, g.corp.discard, Infinity, false)
      if (card) yield* g.rez(card, Infinity)
    },
  },

  finality: {
    payExtra: coreCost,
    play: function* (g, p) {
      yield* g.makeRun('rd', p)
    },
    on: {
      success: function* (g) {
        if (g.run?.server === 'rd') g.run.extra += 3
      },
    },
  },

  katorga_breakout: {
    play: freeRun,
    on: {
      success: function* (g) {
        const q = yield* g.pick(R, 'Return a card to the grip', g.runner.discard)
        if (q) g.move(q, 'hand')
      },
    },
  },

  raindrops_cut_stone: {
    play: freeRun,
    on: {
      fire: function* (g, p) {
        counter(p, 1, 'power')
      },
      runEnd: function* (g, p) {
        if (p.counters.power) yield* g.draw(R, p.counters.power)
        g.gain(R, 3)
      },
    },
  },

  concerto: {
    creditFor: (g, p) => duringRun(g) && g.run!.source === p,
    play: function* (g, p) {
      const q = g.runner.deck[0]
      if (q) {
        reveal(g, [q])
        g.move(q, 'hand')
      }
      p.counters.credit = q?.card.cost ?? 0
      yield* run(g, p)
    },
  },

  reprise: {
    canPlay: (g) => !!g.flags.steal,
    play: function* (g, p) {
      const q = yield* g.pick(R, 'Return a Corp card to HQ', g.installed(C))
      if (q) {
        yield* g.uninstall(q, 'hand')
      }
      if (yield* g.yes(R, 'Run a server?', p)) yield* run(g, p)
    },
  },

  spark_of_inspiration: {
    play: function* (g) {
      const set: Piece[] = []
      while (g.runner.deck.length) {
        const q = g.runner.deck[0]
        set.push(q)
        g.move(q, 'other')
        if (prog(q)) break
      }
      reveal(g, set)
      yield* install(g, R, set.filter(prog), 10)
      for (const t of set) if (t.zone === 'other') g.move(t, 'deck')
      if (set.length) g.shuffle(R)
    },
  },

  distributed_tracing: {
    canPlay: stolen,
    play: function* (g) {
      yield* g.tag(1)
    },
  },

  hypoxia: {
    canPlay: hasTag,
    play: function* (g, p) {
      yield* g.damage(1, 'core', p)
      actionChange(g, -1)
      remove(g, p)
    },
  },

  simulation_reset: {
    play: function* (g, p) {
      const list = yield* select(g, C, 'Trash up to 5 cards in HQ', g.corp.hand, 5)
      yield* g.trashMany(list, C)
      const saved = yield* select(
        g,
        C,
        'Shuffle cards from Archives into R&D',
        g.corp.discard,
        list.length,
        false,
      )
      for (const c of saved) g.move(c, 'deck')
      g.shuffle(C)
      if (list.length) yield* g.draw(C, list.length)
      remove(g, p)
    },
  },

  nonequivalent_exchange: {
    play: function* (g, p) {
      g.gain(C, 5)
      if (yield* g.yes(C, 'Give both players 2 credits?', p)) {
        g.gain(C, 2)
        g.gain(R, 2)
      }
    },
  },

  shipment_from_vladisibirsk: {
    canPlay: (g) => g.runner.tags >= 2,
    play: function* (g, p) {
      for (let i = 0; i < 4; i++) yield* advance(1)(g, p)
    },
  },

  end_of_the_line: {
    canPlay: hasTag,
    payExtra: function* (g) {
      yield* g.removeTags(1)
    },
    play: function* (g, p) {
      yield* g.damage(4, 'meat', p)
    },
  },

  strike_fund: {
    when: { selfTrash: (_g, p) => !!p.marks.trashedFromHandOrDeck },
    play: gain(R, 4),
    trash: trashHand(gain(R, 2)),
  },

  the_price: {
    play: function* (g, p) {
      const set = g.runner.deck.slice(0, 4)
      yield* g.trashMany(set, R)
      yield* install(
        g,
        R,
        set.filter((t) => t.zone === 'discard'),
        3,
        true,
        undefined,
        p,
      )
    },
  },

  chrysopoeian_skimming: {
    play: function* (g) {
      const q = yield* g.pick(C, 'Reveal an agenda?', g.corp.hand.filter(agenda), true)
      if (q) {
        reveal(g, [q])
        g.runner.clicks++
        yield* g.draw(R, 1)
      } else
        g.log(
          'Top of R&D · ' +
            g.corp.deck
              .slice(0, 3)
              .map((c) => c.card.title)
              .join(', '),
          R,
        )
    },
  },

  s_dobrado: {
    play: function* (g, p) {
      yield* run(g, p, centralSite)
    },
    on: {
      encounter: function* (g, p) {
        p.marks.encounters = (p.marks.encounters || 0) + 1
        if (p.marks.encounters === 1) g.run!.flags.bypass = 1
        if (
          p.marks.encounters === 2 &&
          threat(g) >= 4 &&
          g.runner.clicks &&
          (yield* g.yes(R, 'Spend 1 click to bypass?', p))
        ) {
          g.runner.clicks--
          g.run!.flags.bypass = 1
        }
      },
    },
  },

  joy_ride: {
    when: { success: (g) => g.run?.server === 'rd' },
    play: runAt('rd'),
    on: { success: draw(R, 5) },
  },

  bahia_bands: {
    creditFor: (_g, _p, k) => k === 'trash',
    play: freeRun,
    on: {
      success: function* (g, p) {
        yield* modes(g, p, 2, {
          'draw-2-cards': { label: 'Draw 2 cards', effect: draw(R, 2) },
          'install-at-a-1-credit-discount': {
            label: 'Install at a 1-credit discount',
            effect: function* (g) {
              yield* install(g, R, g.runner.hand, 1, false)
            },
          },
          'remove-1-tag': {
            label: 'Remove 1 tag',
            effect: function* (g) {
              yield* g.removeTags(1)
            },
          },
          'get-4-credits-for-trashing': {
            label: 'Get 4 credits for trashing',
            effect: function* (g, p) {
              p.counters.credit = 4
            },
          },
        })
      },
    },
  },

  greasing_the_palm: {
    play: function* (g, p) {
      g.gain(C, 5)
      const q = yield* install(g, C, g.corp.hand)
      if (q && hasTag(g) && (yield* g.yes(C, 'Remove a tag for an advancement?', p))) {
        yield* g.removeTags(1)
        counter(q, 1)
      }
    },
  },

  mindscaping: {
    play: function* (g, p) {
      yield* modes(g, p, 1, {
        'gain-4-credits-draw-2-return-1-to-r-d': {
          label: 'Gain 4 credits, draw 2, return 1 to R&D',
          effect: function* (g) {
            g.gain(C, 4)
            yield* g.draw(C, 2)
            yield* g.emit('agendaOpCredit', p)
            const q = yield* g.pick(C, 'Put on top of R&D', g.corp.hand)
            if (q) g.move(q, 'deck')
          },
        },
        'deal-net-damage-per-tag-up-to-3': {
          label: 'Deal net damage per tag, up to 3',
          effect: function* (g, p) {
            yield* g.damage(Math.min(g.runner.tags, 3), 'net', p)
          },
        },
      })
    },
  },

  oppo_research: {
    canPlay: interfered,
    play: function* (g, p) {
      yield* g.tag(2)
      if (yield* payAtThreat(g, p, 5, 'give 2 more tags')) yield* g.tag(2)
    },
  },

  your_digital_life: {
    play: function* (g) {
      g.gain(C, g.corp.hand.length)
    },
  },

  armed_asset_protection: {
    play: function* (g) {
      const types = new Set(g.corp.discard.filter((t) => t.faceup).map((t) => t.card.type))
      g.gain(C, 3 + types.size + (types.has('agenda') ? 2 : 0))
    },
  },

  pivot: {
    play: function* (g) {
      yield* search(g, C, (t) => agenda(t) || t.card.type === 'operation')
      if (threat(g) < 3) return
      const q = yield* g.pick(
        C,
        'Play or install from HQ?',
        g.corp.hand.filter((t) => g.canPlay(t) || g.canInstall(t)),
        true,
      )
      if (q) {
        if (q.card.type === 'operation') yield* g.play(q)
        else yield* g.install(q)
      }
    },
  },

  eye_for_an_eye: {
    when: { success: (g) => g.run?.server === 'hq' },
    canPlay: (g) => !hasTag(g),
    play: runAt('hq'),
    on: {
      success: function* (g) {
        yield* g.tag(1)
        if (g.run?.server === 'hq') g.run.extra++
      },
    },
    accessAbilities: (g, p, t) =>
      g.runner.hand.length > g.mod('trashGrip', t)
        ? [
            {
              kind: 'choice',
              label: 'Trash a card from your grip to trash this card',
              exec: function* () {
                const q = yield* g.pick(R, 'Trash from the grip', g.runner.hand)
                if (q) {
                  yield* g.trash(q)
                  yield* g.trash(t, true)
                }
              },
            },
          ]
        : [],
  },

  privileged_access: {
    canPlay: (g) => !hasTag(g),
    play: runAt('archives'),
    on: {
      replaceBreach: function* (g) {
        if (g.run?.server !== 'archives') return
        g.run.flags.noBreach = 1
        const count = g.flags.tagged || 0
        yield* g.tag(1)
        if ((g.flags.tagged || 0) <= count) return
        const options = {
          'install-a-resource': {
            label: 'Install a resource',
            effect: function* () {
              yield* install(
                g,
                R,
                g.runner.discard.filter((q) => q.card.type === 'resource'),
                2,
              )
            },
          },
          'install-a-program': {
            label: 'Install a program',
            effect: function* () {
              yield* install(g, R, g.runner.discard.filter(prog))
            },
          },
        }
        if (threat(g) >= 3) yield* modes(g, g.run.source!, 2, options)
        else yield* options['install-a-resource'].effect()
      },
    },
  },

  meeting_of_minds: {
    play: function* (g, p) {
      const sub = (yield* g.choose(
        R,
        'Choose a subtype',
        [
          { value: 'connection', label: 'Connection' },
          { value: 'virtual', label: 'Virtual' },
        ],
        p,
      ))
        ? 'virtual'
        : 'connection'
      if (yield* g.yes(R, 'Search your stack?', p))
        yield* search(g, R, (q) => q.card.type === 'resource' && g.subtype(q, sub))
      const list = yield* select(
        g,
        R,
        'Reveal cards for credits',
        g.runner.hand.filter((q) => g.subtype(q, sub)),
        g.runner.hand.length,
      )
      reveal(g, list)
      g.gain(R, list.length)
    },
  },

  window_of_opportunity: {
    play: function* (g, p) {
      yield* install(g, R, g.runner.hand.filter(hwProg))
      yield* run(g, p)
    },
    on: {
      runStart: function* (g, p) {
        const q = yield* g.pick(R, 'Derez protecting ice', site(g)?.ice.filter((t) => t.rezzed) ?? [])
        if (q) {
          p.marks[q.uid] = 1
          q.rezzed = false
          yield* g.emit('derez', q)
        }
      },
      runEnd: function* (g, p) {
        const q = g.installed(C).find((t) => p.marks[t.uid] && !t.rezzed)
        if (q && (yield* g.yes(C, 'Rez ' + q.card.title + ' for free?', p))) yield* g.rez(q, Infinity)
      },
    },
  },

  burner: {
    play: runAt('hq'),
    on: {
      replaceBreach: function* (g) {
        if (g.run?.server !== 'hq') return
        g.run.flags.noBreach = 1
        const list = sample(g, g.corp.hand, 3)
        reveal(g, list)
        for (let i = 0; i < 2 && list.length; i++) {
          const idx = yield* choosePrints(R, 'Put a revealed card in R&D', list)
          const q = list.splice(idx, 1)[0]
          if (
            yield* g.choose(R, 'Place in R&D', [
              { value: 'top', label: 'Top' },
              { value: 'bottom', label: 'Bottom' },
            ])
          )
            bottom(g, q)
          else g.move(q, 'deck')
        }
      },
    },
  },

  spree: {
    smartStop: ({ game: g, window }) => {
      const ice = g.run?.ice
      return (
        window === 'approach-ice' &&
        !!ice &&
        g.rig.some(
          (p) =>
            g.subtype(p, 'trojan') &&
            p.host !== ice &&
            (ice.rezzed || p.id === 'saci' || p.id === 'pichacao'),
        )
      )
    },

    play: function* (g, p) {
      counter(p, 3, 'power')
      yield* run(g, p)
    },
    abilities: (g, p, s) =>
      s === R && p.counters.power > 0 && site(g)?.ice.length && g.rig.some((t) => g.subtype(t, 'trojan'))
        ? [
            {
              kind: 'ability',
              label: 'Move an installed trojan',
              exec: function* () {
                const q = yield* g.pick(
                  R,
                  'Choose a trojan',
                  g.rig.filter((t) => g.subtype(t, 'trojan')),
                )
                if (q) {
                  counter(p, -1, 'power')
                  q.host = yield* g.pick(R, 'Host on ice', site(g)!.ice)
                }
              },
            },
          ]
        : [],
  },

  trick_shot: {
    creditFor: duringRun,
    play: function* (g, p) {
      p.counters.credit = 4
      yield* g.makeRun('rd', p)
    },
    when: { runEnd: (g, p) => g.run?.source === p && !p.marks.again && g.servers.some(remote) },
    on: {
      runEnd: function* (g, p) {
        if (yield* g.yes(R, 'Run a remote server?', p)) {
          p.marks.again = 1
          yield* run(g, p, remote)
        }
      },
      success: function* (g, p) {
        if (!p.marks.again && g.run!.server === 'rd') {
          p.counters.credit += 2
          g.run!.extra++
        }
      },
    },
  },

  ashen_epilogue: {
    play: function* (g, p) {
      for (const q of [...g.runner.hand, ...g.runner.discard]) g.move(q, 'deck')
      g.shuffle(R)
      for (const q of g.runner.deck.slice(0, 5)) remove(g, q)
      yield* g.draw(R, 5)
      remove(g, p)
    },
  },

  active_policing: {
    canPlay: interfered,
    play: function* (g, p) {
      yield* install(g, C, g.corp.hand)
      actionChange(g, -1)
      if (yield* payAtThreat(g, p, 2, 'remove another click')) actionChange(g, -1)
    },
  },

  corporate_hospitality: {
    play: function* (g) {
      g.gain(C, 6)
      yield* g.draw(C, 2)
      const q = yield* g.pick(C, 'Return a card to HQ', g.corp.discard)
      if (q) g.move(q, 'hand')
    },
  },

  bring_them_home: {
    canPlay: interfered,
    play: function* (g, p) {
      const list = sample(g, g.runner.hand, 2)
      reveal(g, list)
      if (list.length === 2 && g.random(2)) list.reverse()
      for (const t of list) g.move(t, 'deck')
      if (g.runner.hand.length && (yield* payAtThreat(g, p, 2, 'shuffle another card away'))) {
        const set = sample(g, g.runner.hand, 1)
        reveal(g, set)
        g.move(set[0], 'deck')
        g.shuffle(R)
      }
    },
  },

  sudden_commandment: {
    play: function* (g, p) {
      const first = g.flags.mandates === 1
      yield* g.draw(C, 2)
      const q = yield* g.pick(
        C,
        'Play a non-terminal operation?',
        g.corp.hand.filter((t) => g.canPlay(t) && !g.subtype(t, 'terminal')),
        true,
      )
      if (q) yield* g.play(q)
      if (first && (yield* payAtThreat(g, p, 3, 'gain a click'))) g.corp.clicks++
    },
  },

  business_as_usual: {
    play: function* (g, p) {
      const opts: Effect[] = [
        function* (g) {
          for (const t of yield* select(
            g,
            C,
            'Add an advancement counter',
            g.installed(C).filter(advanceable),
            2,
          ))
            counter(t, 1)
        },
        function* (g) {
          const q = yield* g.pick(
            C,
            'Remove virus counters',
            [...g.installed(C), ...g.rig].filter((t) => t.counters.virus > 0),
          )
          if (q) delete q.counters.virus
        },
      ]
      const i = yield* g.choose(
        C,
        p.card.title,
        [
          { value: 'advance', label: 'Add advancements' },
          { value: 'remove-virus', label: 'Remove virus counters' },
        ],
        p,
      )
      yield* opts[i](g, p)
      if (threat(g) >= 3 && (yield* g.yes(C, 'Resolve the other mode?', p))) yield* opts[1 - i](g, p)
    },
  },

  scapenet: {
    canPlay: (g) => !!g.flags.lastSuccess,
    play: function* (g, p) {
      g.flags.trace = 7
      yield* g.emit('beforeTrace', p)
      const base = g.flags.trace
      const raise = yield* number(g, C, 'Trace ' + base + ' · spend how many credits?', g.money(C))
      yield* g.fund(C, raise)
      const resist = yield* number(
        g,
        R,
        'Trace ' + (base + raise) + ' vs ' + link(g) + ' link · spend how many credits?',
        g.money(R),
      )
      yield* g.fund(R, resist)
      if (base + raise <= link(g) + resist) return
      const q = yield* g.pick(
        C,
        'Remove a chip or virtual card',
        g.rig.filter((t) => g.subtype(t, 'chip') || g.subtype(t, 'virtual')),
      )
      if (q) yield* g.uninstall(q, 'other')
    },
  },
}
