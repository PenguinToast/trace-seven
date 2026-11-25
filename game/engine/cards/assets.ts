import * as corpTiming from './shared/corpTiming.ts'
import { abilityMode } from '../api.ts'

import type { Game, Definition, Effect, Piece, Flow } from '../api.ts'

import { registry, choosePrints } from '../api.ts'

const C = 'corp',
  R = 'runner'

const own = (g: Game) => g.active === C

const atStart = (fx: Effect): Definition => ({ when: { turnStart: own }, on: { turnStart: fx } })

const ice = (g: Game) => g.servers.flatMap((t) => t.ice)

const bare = (g: Game, p: Piece) => !g.servers.find((s) => s.id === p.server)?.ice.length

const eligible = (g: Game) =>
  g.installed(C).filter((p) => p.card.type === 'agenda' || registry[p.id].advanceable)

const plus = (p: Piece, key = 'power', n = 1) => (p.counters[key] = (p.counters[key] || 0) + n)

const adv = (p: Piece) => p.counters.advancement || 0

const gain = (n: number): Effect =>
  function* (g, p) {
    g.gain(C, n)
    g.log(p.card.title + ' · gain ' + n + ' credits')
  }

const power: Effect = function* (g, p) {
  plus(p)
}

const once = (g: Game, p: Piece) => p.marks.used !== g.serial

const mayDraw: Effect = function* (g, p) {
  if (yield* g.yes(C, 'Draw a card?', p)) yield* g.draw(C, 1)
}

const runnerTrash = (fx: Effect): Effect =>
  function* (g, p) {
    if (p.marks.runnerTrash && p.marks.wasRezzed) yield* fx(g, p)
  }

const ability =
  (
    label: string,
    n: number,
    fx: Effect,
    test: (g: Game, p: Piece) => boolean = () => true,
  ): NonNullable<Definition['abilities']> =>
  (g, p, s, phase) =>
    s === C && (!n || (phase === 'action' && g.corp.clicks >= n)) && test(g, p)
      ? [
          {
            kind: 'ability',
            label,
            exec: function* () {
              g.corp.clicks -= n
              p.marks.used = g.serial
              yield* fx(g, p)
            },
          },
        ]
      : []

function* install(
  g: Game,
  p: Piece,
  discount = 0,
  archives = false,
  optional = true,
): Flow<Piece | undefined> {
  const cs = [...g.corp.hand, ...(archives ? g.corp.discard : [])].filter((t) => g.canInstall(t, discount))
  const t = yield* g.pick(C, 'Choose a card to install', cs, optional, p, { installDiscount: discount })
  if (t) yield* g.install(t, undefined, discount)
  return t
}

const paidTrap = (cost: number, fx: Effect): Effect =>
  function* (g, p) {
    if (
      p.zone !== 'discard' &&
      g.money(C) >= cost &&
      (yield* g.yes(C, 'Pay ' + cost + ' credits to trigger ' + p.card.title + '?', p))
    ) {
      yield* g.fund(C, cost)
      yield* fx(g, p)
    }
  }

const phat: Effect = function* (g, p) {
  if (!once(g, p)) return
  p.marks.used = g.serial
  const n = yield* g.choose(
    C,
    'Remove power to increase damage',
    ['0', '1', '2'].slice(0, 1 + (p.counters.power || 0)),
    p,
  )
  plus(p, 'power', -n)
  yield* g.damage(1 + n, 'net', p)
}

const vera: Effect = function* (g, p) {
  if (!g.runner.hand.length || !(yield* g.yes(C, 'Reveal the grip and trash 1 card?', p))) return
  g.revealCards(C, g.runner.hand)
  const i = yield* choosePrints(C, 'Trash 1 card', g.runner.hand, p)
  yield* g.trash(g.runner.hand[i])
}
export const assets: Record<string, Definition> = {
  anthill_excavation_contract: {
    rez: function* (g, p) {
      plus(p, 'credit', 8)
    },
    ...atStart(function* (g, p) {
      g.gain(C, Math.min(p.counters.credit, 4))
      if (plus(p, 'credit', -4) <= 0) yield* g.trash(p)
      yield* g.draw(C, 1)
    }),
  },

  byte: {
    access: paidTrap(4, function* (g, p) {
      yield* g.tag(1)
      yield* g.damage(3, 'net', p)
    }),
  },

  humanoid_resources: {
    abilities: ability('Trash · gain 4, draw 3, install and play', 3, function* (g, p) {
      yield* g.trash(p)
      g.gain(C, 4)
      yield* g.draw(C, 3)
      if (yield* install(g, p)) yield* install(g, p)
      const q = yield* g.pick(
        C,
        'Play an operation?',
        g.corp.hand.filter((t) => g.canPlay(t)),
        true,
        p,
      )
      if (q) yield* g.play(q)
    }),
  },

  idiosyncresis: {
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    ...atStart(function* (g, p) {
      const n = adv(p)
      if (yield* g.yes(C, 'Trash to gain ' + 3 * n + ' and drain ' + 2 * n + '?', p)) {
        yield* g.trash(p)
        g.gain(C, n * 3)
        g.gain(R, -2 * n)
      }
    }),
  },

  otto_campaign: {
    rez: function* (g, p) {
      plus(p, 'credit', 6)
    },
    ...atStart(function* (g, p) {
      g.gain(C, Math.min(2, p.counters.credit))
      if (plus(p, 'credit', -2) <= 0) {
        yield* g.trash(p)
        g.corp.clicks += 2
      }
    }),
  },

  phat_gioan_baotixita: {
    when: { turnEnd: own, steal: once, score: once },
    on: { turnEnd: power, score: phat, steal: phat },
  },

  plutus: {
    canRez: (g) => !!g.corp.scored.length || g.corp.hand.length >= 3,
    payRez: function* (g, p, cost) {
      const agendas = g.corp.scored.filter((c) => !c.marks.noForfeit)
      if (
        agendas.length &&
        (g.corp.hand.length < 3 || (yield* g.yes(C, 'Forfeit an agenda instead of 3 HQ cards?', p)))
      ) {
        const q = (yield* g.pick(C, 'Forfeit an agenda', agendas, false, p))!
        g.move(q, 'other')
      } else {
        if (g.corp.hand.length < 3) return -1
        const chosen: Piece[] = []
        for (let i = 0; i < 3; i++)
          chosen.push(
            (yield* g.pick(
              C,
              'Choose 3 HQ cards',
              g.corp.hand.filter((t) => !chosen.includes(t)),
              false,
              p,
            ))!,
          )
        g.revealCards(C, chosen)
        yield* g.trashMany(chosen, C, true)
      }
      return cost
    },
    ...atStart(function* (g, p) {
      const q = yield* g.pick(
        C,
        'Play a transaction from Archives?',
        g.corp.discard.filter((c) => c.card.subtypes.includes('transaction') && g.canPlay(c)),
        true,
        p,
      )
      if (q) yield* g.play(q, true)
    }),
  },

  public_access_plaza: {
    ...atStart(gain(1)),
    trash: runnerTrash(function* (g, p) {
      if (p.marks.wasRezzed && Math.max(g.corp.points, g.runner.points) >= 2) yield* g.tag(1)
    }),
  },

  b_1001: {
    smartStop: ({ game, window }) =>
      !!game.run &&
      !game.run.flags.noEtr &&
      (window === 'approach-server' || game.run.flags.passedTag !== (game.flags.tagged || 0)),
    onSmartPass: ({ game }) => {
      // Count tag events so removing one tag and gaining another restores the stop.
      if (game.run) game.run.flags.passedTag = game.flags.tagged || 0
    },

    abilities: ability(
      'Remove a tag · end the run',
      0,
      function* (g) {
        yield* g.removeTags(1)
        g.endRun()
      },
      (g, p) => !!g.run && !g.run.ended && p.server !== g.run.server && g.runner.tags > 0,
    ),
  },

  balanced_coverage: atStart(function* (g, p) {
    const t = g.corp.deck[0]
    if (!t) return
    const choices = [
      'agenda',
      'asset',
      'ice',
      'operation',
      'upgrade',
      'program',
      'resource',
      'hardware',
      'event',
      'identity',
    ]
    const i = yield* g.choose(
      C,
      'Predict the type of the top card of R&D',
      [...choices, { value: 'decline', label: 'Decline' }],
      p,
    )
    if (i === choices.length) return
    g.log('Top card · ' + t.card.title, C)
    if (t.card.type === choices[i] && (yield* g.yes(C, 'Reveal for 2 credits?', t))) {
      g.revealCards(C, [t])
      g.gain(C, 2)
    }
  }),

  bass_ch1r180g4: {
    abilities: ability('Trash · gain 2 clicks', 1, function* (g, p) {
      yield* g.trash(p)
      g.corp.clicks += 2
    }),
  },

  behold: {
    access: paidTrap(4, function* (g) {
      yield* g.tag(2)
    }),
  },

  bladderwort: atStart(function* (g, p) {
    yield* gain(1)(g, p)
    if (g.corp.credits <= 4) yield* g.damage(1, 'net', p)
  }),

  calvin_b4l3y: {
    abilities: ability(
      'Draw 2',
      1,
      function* (g) {
        yield* g.draw(C, 2)
      },
      once,
    ),
    trash: runnerTrash(function* (g, p) {
      if (yield* g.yes(C, 'Draw 2 cards?', p)) yield* g.draw(C, 2)
    }),
  },

  cerebral_overwriter: {
    advanceable: true,
    access: function* (g, p) {
      if (p.zone === 'installed')
        yield* paidTrap(3, function* (g, p) {
          yield* g.damage(adv(p), 'core', p)
        })(g, p)
    },
  },

  charlotte_cacador: {
    usesAdvancementsAtTurnStart: true,
    smartStop: corpTiming.threatened,

    advanceable: true,
    ...atStart(function* (g, p) {
      if (adv(p) && (yield* g.yes(C, 'Remove an advancement to gain 4 and draw 1?', p))) {
        plus(p, 'advancement', -1)
        g.gain(C, 4)
        yield* g.draw(C, 1)
      }
    }),
    abilities: ability(
      'Trash · gain 3',
      0,
      function* (g, p) {
        yield* g.trash(p)
        g.gain(C, 3)
      },
      (g, p) => adv(p) > 0,
    ),
  },

  chekist_scion: {
    advanceable: true,
    access: function* (g, p) {
      if (p.zone === 'installed') yield* g.tag(1 + adv(p))
    },
  },

  cohort_guidance_program: atStart(function* (g, p) {
    const cards = [...g.corp.hand, ...g.corp.discard.filter((t) => !t.faceup)]
    const t = yield* g.pick(
      C,
      'Trash from HQ for money and a draw, or reveal in Archives for advancement?',
      cards,
      true,
      p,
    )
    if (t?.zone === 'hand') {
      yield* g.trash(t)
      g.gain(C, 2)
      yield* g.draw(C, 1)
    } else if (t) {
      t.faceup = true
      const q = yield* g.pick(C, 'Place 1 advancement', [...g.installed(C), ...g.rig], false, p)
      if (q) plus(q, 'advancement')
    }
  }),

  csr_campaign: atStart(mayDraw),

  cybersand_harvester: {
    smartStop: (ctx) => !!ctx.source.counters.credit && corpTiming.threatened(ctx),

    creditFor: (g, p, use) => use === 'install',
    when: { rez: (g, p, t) => t?.card.type === 'ice' },
    on: {
      rez: function* (g, p) {
        plus(p, 'credit', 2)
      },
    },
    abilities: ability('Trash · take all credits', 0, function* (g, p) {
      const n = p.counters.credit || 0
      yield* g.trash(p)
      g.gain(C, n)
    }),
  },

  daily_quest: {
    canRez: (g) => own(g) && !!g.flags.actionPhase,
    when: {
      success: (g, p) => g.run!.server === p.server,
      turnStart: (g, p) => own(g) && !g.flags['lastSuccess:' + p.server],
    },
    on: {
      success: function* (g) {
        g.gain(R, 2)
      },
      turnStart: gain(3),
    },
  },

  dr_vientiane_keeling: {
    rez: power,
    ...atStart(power),
    mod: { opposingHandSize: (g, p) => -(p.counters.power || 0) },
  },

  drago_ivanov: {
    smartStop: () => false,

    advanceable: true,
    abilities: ability(
      'Spend 2 advancements · tag the Runner',
      0,
      function* (g, p) {
        plus(p, 'advancement', -2)
        yield* g.tag(1)
      },
      (g, p) => own(g) && adv(p) >= 2,
    ),
  },

  esca: {
    access: function* (g, p) {
      g.gain(R, -1)
      if (g.runner.tags) yield* g.damage(1, 'net', p)
    },
  },

  federal_fundraising: atStart(function* (g, p) {
    if (g.corp.deck.length && (yield* g.yes(C, 'Look at and arrange the top 3 of R&D?', p))) {
      const list = g.corp.deck.slice(0, 3)
      g.log('R&D · ' + list.map((q) => q.card.title).join(', '), C)
      for (let i = 0; list.length; i++) {
        const q =
          list.length === 1
            ? list[0]
            : (yield* g.pick(C, 'Position ' + (i + 1) + ' from top', list, false, p))!
        list.splice(list.indexOf(q), 1)
        g.corp.deck.splice(g.corp.deck.indexOf(q), 1)
        g.corp.deck.splice(i, 0, q)
      }
    }
    if (bare(g, p)) yield* mayDraw(g, p)
  }),

  front_company: {
    canRez: own,
    mod: { 'runCost:remote': (g) => (g.flags.runs ? 0 : Infinity) },
    when: { runStart: (g, p) => g.run?.server === 'archives' && g.flags['ran:archives'] === 1 },
    on: {
      runStart: function* (g, p) {
        if (bare(g, p)) yield* g.damage(2, 'net', p)
      },
    },
  },

  gaslight: atStart(function* (g, p) {
    if (!(yield* g.yes(C, 'Trash Gaslight to search for an operation?', p))) return
    yield* g.trash(p)
    const t = yield* g.pick(
      C,
      'Reveal an operation',
      g.corp.deck.filter((t) => t.card.type === 'operation'),
      true,
      p,
    )
    if (t) {
      g.revealCards(C, [t])
      g.move(t, 'hand')
    }
    g.shuffle(C)
  }),

  hearts_and_minds: atStart(function* (g, p) {
    const t = yield* g.pick(
      C,
      'Move 1 advancement from a card?',
      [...g.installed(C), ...g.rig].filter(adv),
      true,
      p,
    )
    if (t) {
      const q = yield* g.pick(
        C,
        'Move the advancement to',
        eligible(g).filter((c) => c !== t),
        false,
        p,
      )
      if (q) {
        plus(t, 'advancement', -1)
        plus(q, 'advancement')
      }
    }
    if (bare(g, p)) {
      const q = yield* g.pick(C, 'Place 1 advancement?', eligible(g), true, p)
      if (q) plus(q, 'advancement')
    }
  }),

  hostile_architecture: {
    oncePerTrash: true,
    when: { trash: (g, p, t) => !!t?.marks.runnerTrash && !!t?.marks.fromInstalled && once(g, p) },
    on: {
      trash: function* (g, p) {
        p.marks.used = g.serial
        yield* g.damage(2, 'meat', p)
      },
    },
  },

  janaina_jk_dumont_kindelan: {
    ...atStart(function* (g, p) {
      plus(p, 'credit', 3)
    }),
    abilities: ability('Return to HQ · take all credits and install', 1, function* (g, p) {
      g.gain(C, p.counters.credit || 0)
      g.move(p, 'hand')
      yield* install(g, p)
    }),
  },

  luana_campos: atStart(function* (g, p) {
    if (g.corp.badPub && (yield* g.yes(C, 'Host 1 bad publicity, gain 3 and draw 1?', p))) {
      g.corp.badPub--
      plus(p, 'hostedBadPub')
      g.gain(C, 3)
      yield* g.draw(C, 1)
    }
  }),

  magistrate_revontulet: {
    mod: { stealCost: () => 3 },
    on: {
      score: function* (g) {
        g.gain(R, -3)
      },
    },
  },

  moon_pool: {
    smartStop: (ctx) => {
      if (corpTiming.beforeDraw(ctx)) return !ctx.game.corp.deck.length || corpTiming.earlyAdvance(ctx.game)
      return corpTiming.approachingCentral(ctx) || corpTiming.threatened(ctx)
    },

    abilities: ability('Remove · recycle cards and advance', 0, function* (g, p) {
      g.move(p, 'other')
      for (let i = 0; i < 2; ++i) {
        const c = yield* g.pick(C, 'Trash a card from HQ?', g.corp.hand, true, p)
        if (!c) break
        yield* g.trash(c)
      }
      let agendas = 0
      for (let i = 0; i < 2; ++i) {
        const c = yield* g.pick(
          C,
          'Reveal a facedown card and shuffle it into R&D?',
          g.corp.discard.filter((t) => !t.faceup),
          true,
          p,
        )
        if (!c) break
        g.revealCards(C, [c])
        if (c.card.type === 'agenda') agendas++
        g.move(c, 'deck')
      }
      g.shuffle(C)
      for (let i = 0; i < agendas; i++) {
        const t = yield* g.pick(C, 'Place an advancement?', [...g.installed(C), ...g.rig], true, p)
        if (t) plus(t, 'advancement')
      }
    }),
  },

  nanoetching_matrix: {
    abilities: ability('Gain 2 credits', 1, gain(2), once),
    trash: runnerTrash(function* (g, p) {
      if (yield* g.yes(C, 'Gain 2 credits?', p)) g.gain(C, 2)
    }),
  },

  nightmare_archive: {
    access: function* (g, p) {
      if (
        yield* g.choose(
          R,
          'Nightmare Archive',
          [
            { value: 'score', label: 'Add to score area · −1 point' },
            { value: 'damage', label: 'Suffer 1 core damage' },
          ],
          p,
        )
      ) {
        g.move(p, 'other')
        yield* g.damage(1, 'core', p)
      } else {
        g.move(p, 'scored', R)
        p.marks.bonusPoints = -1
      }
    },
  },

  nihilo_agent: {
    rez: function* (g, p) {
      plus(p, 'power', 3)
    },
    when: { turnStart: own, turnEnd: own },
    on: {
      turnStart: function* (g) {
        yield* g.removeTags(1)
        yield* g.badPublicity(-1)
      },
      turnEnd: function* (g, p) {
        yield* g.tag(1)
        yield* g.badPublicity(1)
        if (plus(p, 'power', -1) <= 0) yield* g.trash(p)
      },
    },
  },

  prana_condenser: {
    when: { beforeDamage: (g) => g.flags['damage:net'] > 0 },
    on: {
      beforeDamage: function* (g, p) {
        if (
          g.flags['damage:net'] > 0 &&
          (yield* g.yes(C, 'Prevent 1 net damage for 3 credits and a power counter?', p))
        ) {
          g.flags['damage:net']--
          plus(p)
          g.gain(C, 3)
        }
      },
    },
    abilities: ability('Trash · deal net damage equal to power', 2, function* (g, p) {
      const n = p.counters.power || 0
      yield* g.trash(p)
      yield* g.damage(n, 'net', p)
    }),
  },

  public_health_portal: atStart(function* (g) {
    g.revealCards(C, g.corp.deck.slice(0, 1))
    g.gain(C, 2)
  }),

  reaper_function: atStart(function* (g, p) {
    if (yield* g.yes(C, 'Trash to do 2 net damage?', p)) {
      yield* g.trash(p)
      yield* g.damage(2, 'net', p)
    }
  }),

  refuge_campaign: atStart(gain(2)),

  roughneck_repair_squad: {
    abilities: ability('Gain 6 and remove bad publicity', 3, function* (g, p) {
      g.gain(C, 6)
      if (g.corp.badPub && (yield* g.yes(C, 'Remove 1 bad publicity?', p))) g.corp.badPub--
    }),
  },

  storgotic_resonator: {
    oncePerTrash: true,
    when: {
      trash: (g, p, t) =>
        p.marks.trigger !== g.serial &&
        !g.runner.identity.card.faction.startsWith('neutral') &&
        t?.card.faction === g.runner.identity.card.faction &&
        !!t.marks.byCorp,
    },
    on: {
      trash: function* (g, p) {
        p.marks.trigger = g.serial
        plus(p)
      },
    },
    abilities: ability(
      'Spend 1 power · 1 net damage',
      1,
      function* (g, p) {
        plus(p, 'power', -1)
        yield* g.damage(1, 'net', p)
      },
      (g, p) => p.counters.power > 0,
    ),
  },

  superdeep_borehole: {
    rez: function* (g, p) {
      plus(p, 'badPub', 6)
    },
    ...atStart(function* (g, p) {
      yield* g.badPublicity(1)
      if (plus(p, 'badPub', -1) === 0) g.finish(C, p.card.title)
    }),
  },

  svyatogor_excavator: atStart(function* (g, p) {
    const t = yield* g.pick(
      C,
      'Trash another card for 3 credits?',
      g.installed(C).filter((q) => q !== p),
      true,
      p,
    )
    if (t) {
      yield* g.trash(t)
      g.gain(C, 3)
    }
  }),

  synchrocyclotron: {
    mod: {
      playClicks: (g, p, t) =>
        t?.owner === C && t.card.subtypes.includes('double') && !g.flags.double ? -1 : 0,
    },
  },

  the_powers_that_be: {
    on: {
      score: function* (g, p) {
        yield* install(g, p, Infinity, true)
      },
    },
  },

  tiered_subscription: { when: { runStart: (g) => g.flags.runs === 1 }, on: { runStart: gain(1) } },

  trieste_model_bioroids: {
    rez: function* (g, p) {
      const t = yield* g.pick(
        C,
        'Choose a rezzed bioroid',
        ice(g).filter((t) => t.rezzed && g.subtype(t, 'bioroid')),
        false,
        p,
      )
      for (const key of Object.keys(p.marks)) if (key.startsWith('trieste:')) delete p.marks[key]
      if (t) p.marks['trieste:' + t.uid] = 1
    },
    mod: { preventBreak: (g, p, t) => p.marks['trieste:' + t?.uid] || 0 },
  },

  ubiquitous_vig: {
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    ...atStart(function* (g, p) {
      g.gain(C, adv(p))
    }),
  },

  vaporframe_fabricator: {
    abilities: ability(
      'Install from HQ ignoring costs',
      1,
      function* (g, p) {
        yield* install(g, p, Infinity, false, false)
      },
      (g, p) => once(g, p) && g.corp.hand.some((t) => g.canInstall(t, Infinity)),
    ),
    trash: runnerTrash(function* (g, p) {
      const t = yield* g.pick(
        C,
        'Install from HQ ignoring costs?',
        g.corp.hand.filter((t) => g.canInstall(t, Infinity)),
        true,
        p,
        { installDiscount: Infinity },
      )
      if (!t) return
      const locations = g.destinations(t).filter((s) => t.card.type === 'ice' || s.id !== p.server)
      if (locations.length)
        yield* g.install(t, yield* g.installDestination(t, 'Choose a server', locations, Infinity), Infinity)
    }),
  },

  vera_ivanovna_shuyskaya: { on: { score: vera, steal: vera } },

  wage_workers: {
    when: { action: (g) => own(g) && g.flags.actionRepeat === 3 },
    on: {
      action: function* (g) {
        g.corp.clicks++
      },
    },
  },

  wall_to_wall: atStart(function* (g, p) {
    const count = g.activeCards(C).some((t) => t.card.type === 'asset' && t !== p) ? 1 : 3
    const modes = [
      { value: 'draw', label: 'Draw 1' },
      { value: 'gain', label: 'Gain 1 credit' },
      ...(ice(g).length ? [{ value: 'advance', label: 'Advance ice' }] : []),
      { value: 'return', label: 'Return to HQ' },
    ]
    for (let i = 0; i < count; i++) {
      const k = yield* g.choose(
        C,
        'Choose an effect',
        count === 1 ? modes : [...modes, { value: 'done', label: 'Done' }],
        p,
      )
      const mode = modes.splice(k, 1)[0]
      if (!mode) break
      if (mode.value === 'draw') yield* g.draw(C, 1)
      if (mode.value === 'gain') g.gain(C, 1)
      if (mode.value === 'advance') {
        const q = yield* g.pick(C, 'Place an advancement on ice', ice(g), false, p)
        if (q) plus(q, 'advancement')
      }
      if (mode.value === 'return') g.move(p, 'hand')
    }
  }),

  warm_reception: atStart(function* (g, p) {
    const t = yield* install(g, p)
    if (t) t.marks.noScore = g.serial
    if (bare(g, p)) {
      const q = yield* g.pick(
        C,
        'Derez Warm Reception and another card?',
        g.installed(C).filter((t) => t.rezzed && t !== p),
        true,
        p,
      )
      if (q) {
        p.rezzed = false
        q.rezzed = false
        yield* g.emit('derez', p)
        yield* g.emit('derez', q)
      }
    }
  }),

  working_prototype: {
    on: { rez: power },
    abilities: (...args) => [
      ...abilityMode(
        'gain',
        ability(
          'Spend 1 power · gain 3',
          1,
          function* (g, p) {
            plus(p, 'power', -1)
            g.gain(C, 3)
          },
          (g, p) => p.counters.power >= 1,
        ),
      )(...args),
      ...abilityMode(
        'return-resource',
        ability(
          'Spend 5 power · gain 6 and return a resource',
          1,
          function* (g, p) {
            plus(p, 'power', -5)
            g.gain(C, 6)
            const t = yield* g.pick(
              C,
              'Return a resource to the top of the stack',
              g.rig.filter((t) => t.card.type === 'resource'),
              false,
              p,
            )
            if (t) g.move(t, 'deck')
          },
          (g, p) => p.counters.power >= 5,
        ),
      )(...args),
    ],
  },
}
