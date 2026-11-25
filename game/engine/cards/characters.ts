import * as runnerTiming from './shared/runnerTiming.ts'
import * as corpTiming from './shared/corpTiming.ts'
import type { Game, Definition, Effect, Piece } from '../api.ts'

import { registry } from '../api.ts'

import { sabotage } from './events.ts'

const C = 'corp',
  R = 'runner'

const own = (g: Game, p: Piece) => p.owner === g.active

const canAdvance = (c: Piece) => c.card.type === 'agenda' || registry[c.id].advanceable

const central = ['hq', 'rd', 'archives']

const type = (p: Piece | undefined, t: string) => p?.card.type === t || !!p?.card.subtypes.includes(t)

const increase = (p: Piece, k = 'power', n = 1) => (p.counters[k] = (p.counters[k] || 0) + n)

const once = (g: Game, p: Piece) => p.marks.used !== g.serial

const stamp = (g: Game, p: Piece) => (p.marks.used = g.serial)

const flip = (g: Game, p: Piece) => {
  p.marks.face = +!p.marks.face
  g.log('Identity · ' + (p.marks.face ? p.card.faces[0].title : p.card.title))
}

const trigger = (
  event: string,
  fx: Effect,
  when: (g: Game, p: Piece, t?: Piece) => boolean = own,
): Definition => ({
  on: { [event]: fx },
  when: { [event]: when },
})

const clicks =
  (
    label: string,
    n: number,
    fx: Effect,
    test: (g: Game, p: Piece) => boolean = () => true,
  ): Definition['abilities'] =>
  (g, p, s, phase) =>
    p.owner === s && (!n || (phase === 'action' && g[s].clicks >= n)) && test(g, p)
      ? [
          {
            kind: 'ability',
            label,
            exec: function* () {
              g[s].clicks -= n
              stamp(g, p)
              yield* fx(g, p)
            },
          },
        ]
      : []

const install = (test: (g: Game, c: Piece) => boolean, discount = 0): Effect =>
  function* (g, p) {
    const t = yield* g.pick(
      p.owner,
      'Install from hand?',
      g[p.owner].hand.filter((c) => test(g, c) && g.canInstall(c, discount)),
      true,
      p,
      { installDiscount: discount },
    )
    if (t) yield* g.install(t, undefined, discount)
  }

const look = (g: Game, p: Piece, arr: Piece[]) => {
  if (arr.length) g.log(p.card.title + ' · ' + arr.map((c) => c.card.title).join(' · '), p.owner)
}

const first = (
  event: string,
  fx: Effect,
  test: (g: Game, p: Piece, t?: Piece) => boolean = () => true,
): Definition =>
  trigger(
    event,
    function* (g, p, t) {
      stamp(g, p)
      yield* fx(g, p, t)
    },
    (g, p, t) => once(g, p) && test(g, p, t),
  )

const inspectTop: Effect = function* (g, p) {
  look(g, p, g.corp.deck.slice(0, 1))
}

const nuvem: Effect = function* (g, p) {
  const q = g.corp.deck[0]
  if (q && (yield* g.yes(C, 'Trash ' + q.card.title + ' from R&D?', q))) yield* g.trash(q)
}

const epiphany: Effect = function* (g, p) {
  if (p.marks.powerTurn !== g.serial) {
    increase(p)
    p.marks.powerTurn = g.serial
  }
}

const topInstall = (allowAgenda: boolean): Effect =>
  function* (g, p) {
    const top = g.corp.deck.slice(0, 3)
    look(g, p, top)
    const q = yield* g.pick(
      C,
      'Install from top of R&D?',
      top.filter((t) => (allowAgenda || !type(t, 'agenda')) && g.canInstall(t)),
      true,
      p,
      { installDiscount: 0 },
    )
    if (q) {
      g.log('Corp installs card ' + (top.indexOf(q) + 1) + ' from the top of R&D')
      yield* g.install(q)
    }
  }

const az = (t?: Piece) => type(t, 'job') || type(t, 'connection') || type(t, 'hardware')

const bioroids = (g: Game) =>
  g.installed(C).filter((t) => t.rezzed && type(t, 'bioroid') && t.server === g.run?.server)
function unblank(program: Definition, effect: Effect): Definition {
  return { ...program, on: { ...program.on, unblanked: effect } }
}
export const characters: Record<string, Definition> = {
  ampere_cybernetics_for_anyone: {},

  nova_initiumia_catalyst_impetus: {},

  az_mccaffrey_mechanical_prodigy: {
    mod: { installCost: (g, p, t) => (once(g, p) && az(t) ? -1 : 0) },
    ...trigger(
      'install',
      function* (g, p) {
        stamp(g, p)
      },
      (g, p, t) => az(t),
    ),
  },

  lat_ethical_freelancer: trigger('turnEnd', function* (g, p) {
    if (g.runner.hand.length === g.corp.hand.length && (yield* g.yes(R, 'Draw a card?', p)))
      yield* g.draw(R, 1)
  }),

  au_co_the_gold_standard_in_clones: {
    oncePerTrash: true,
    when: {
      damage: (g) => !!g.flags.damageByCorp,
      trash: (g, p, t) => t?.owner === C && !!t.marks.fromHand && !!t.marks.byCorp,
      turnStart: own,
    },
    on: {
      damage: function* (g, p) {
        increase(p)
      },
      trash: function* (g, p) {
        increase(p)
      },
      turnStart: function* (g, p) {
        if (
          p.counters.power >= 2 &&
          (yield* g.yes(C, 'Spend 2 power to look at the top 3 cards of R&D?', p))
        ) {
          increase(p, 'power', -2)
          const top = g.corp.deck.slice(0, 3)
          look(g, p, top)
          const t = yield* g.pick(C, 'Trash 1 and add the rest to HQ', top, false, p)
          if (t) {
            g.log('Corp trashes card ' + (top.indexOf(t) + 1) + ' from the top of R&D')
            yield* g.trash(t)
          }
          for (const c of top) if (c !== t) g.move(c, 'hand')
        }
      },
    },
  },

  bangun_when_disaster_strikes: {
    when: {
      install: (g, p, t) => type(t, 'agenda'),
      access: (g, p, t) => t?.zone === 'installed' && t.faceup && type(t, 'agenda'),
    },
    on: {
      install: function* (g, p, t) {
        if (t && (yield* g.yes(C, 'Install ' + t.card.title + ' faceup?', t))) {
          t.faceup = true
          g.log('Faceup · ' + t.card.title)
        }
      },
      access: function* (g, p) {
        yield* g.damage(2, 'meat', p)
        yield* g.tag(1)
      },
    },
  },

  barry_baz_wong_tri_maf_veteran: trigger(
    'rez',
    install((g, c) => type(c, 'resource') || type(c, 'hardware')),
    (g, p, t) => type(t, 'ice'),
  ),

  dewi_subrotoputri_pedagogical_dhalang: trigger('success', function* (g, p) {
    const back = p.marks.face
    if (
      (back ? g.memory() < g.maxMemory() : g.memory() === g.maxMemory()) &&
      (yield* g.yes(R, 'Flip Dewi and ' + (back ? 'draw a card?' : 'gain a credit?'), p))
    ) {
      flip(g, p)
      if (back) yield* g.draw(R, 1)
      else g.gain(R, 1)
    }
  }),

  leo_construction_labor_solutions: {
    smartStop: corpTiming.endRunWindow,

    abilities: clicks(
      'Trash a bioroid · end the run',
      0,
      function* (g, p) {
        const t = yield* g.pick(C, 'Choose a bioroid to trash', bioroids(g), false, p)
        if (t) {
          yield* g.trash(t)
          g.endRun()
        }
      },
      (g, p) => !!g.run && once(g, p) && !!bioroids(g).length,
    ),
  },

  magdalene_keino_chemutai_cryptarchitect: trigger('discard', function* (g, p) {
    const list = g.runner.discard.filter(
      (c) =>
        c.marks.discarded === g.serial && ['hardware', 'program'].includes(c.card.type) && g.canInstall(c),
    )
    const q = yield* g.pick(R, 'Install a discarded card?', list, true, p, { installDiscount: 0 })
    if (q) yield* g.install(q)
  }),

  muslihat_multifarious_marketeer: trigger('turnStart', function* (g, p) {
    const q = g.runner.deck[0]
    if (!q) return
    look(g, p, [q])
    if (
      (type(q, 'icebreaker') || (type(q, 'run') && type(q, 'event'))) &&
      (yield* g.yes(R, 'Reveal ' + q.card.title + ' and add it to your grip?', q))
    ) {
      g.log('Runner reveals ' + q.card.title)
      g.move(q, 'hand')
    }
  }),

  nebula_talent_management_making_stars: {
    when: {
      actionEnd: (g, p) => own(g, p) && !p.marks.face && !!g.flags['played:operation'],
      played: (g, p, t) => !!p.marks.face && type(t, 'operation') && g.flags['played:operation'] === 1,
      success: (g, p) => !!p.marks.face && ['hq', 'rd'].includes(g.run!.server),
    },
    on: {
      actionEnd: function* (g, p) {
        g.gain(C, 1)
        flip(g, p)
      },
      played: function* (g) {
        g.corp.clicks++
      },
      success: function* (g, p) {
        flip(g, p)
      },
    },
  },

  poetri_luxury_brands_all_the_rage: {
    on: { score: topInstall(false), steal: install((g, t) => !type(t, 'agenda')) },
  },

  pt_untaian_lifes_building_blocks: trigger('turnEnd', function* (g, p) {
    if (g.corp.hand.length > 3 || !g.corp.credits) return
    const t = yield* g.pick(
      C,
      'Pay 1 to place an advancement?',
      g.installed(C).filter((c) => !c.rezzed && canAdvance(c)),
      true,
      p,
    )
    if (t) {
      yield* g.fund(C, 1)
      increase(t, 'advancement')
    }
  }),

  ryo_phoenix_ono_out_of_the_ashes: first(
    'success',
    function* (g, p) {
      g.gain(R, 1)
      const t = yield* g.pick(C, 'Trash from HQ', g.corp.hand, false, p)
      if (t) yield* g.trashMany([t], C)
    },
    (g) => !!g.run!.flags.resolved,
  ),

  synapse_global_faster_than_thought: {
    ...trigger(
      'removeTag',
      function* (g, p) {
        const c = yield* g.pick(
          C,
          'Reveal and install from HQ for free?',
          g.corp.hand.filter((t) => g.canInstall(t, Infinity)),
          true,
          p,
          { installDiscount: Infinity },
        )
        if (c) {
          g.revealCards('corp', [c])
          yield* g.install(c, undefined, Infinity)
        }
      },
      (g) => g.flags.removedTags === 1,
    ),
    abilities: clicks(
      'Remove a tag · gain 2 credits',
      1,
      function* (g) {
        yield* g.removeTags(1)
        g.gain(C, 2)
      },
      (g) => !!g.runner.tags,
    ),
  },

  the_zwicky_group_invisible_hands: first('agendaOpCredit', function* (g, p) {
    if (yield* g.yes(C, 'Draw 1 card?', p)) yield* g.draw(C, 1)
  }),

  topan_ormas_leader: {
    when: { install: (_g, _p, t) => !!t?.marks.topan },
    on: {
      install: function* (g, p) {
        yield* g.damage(1, 'meat', p)
      },
    },
    abilities: clicks(
      'Install · save 2 credits, suffer 1 meat damage',
      1,
      function* (g, p) {
        const c = (yield* g.pick(
          R,
          'Install with a discount of 2',
          g.runner.hand.filter((t) => g.canInstall(t, 2)),
          false,
          p,
          { installDiscount: 2 },
        ))!
        c.marks.topan = 1
        yield* g.install(c, undefined, 2)
        delete c.marks.topan
      },
      (g, p) => once(g, p) && g.runner.hand.some((t) => g.canInstall(t, 2)),
    ),
  },

  captain_padma_isbister_intrepid_explorer: trigger(
    'runStart',
    function* (g, p) {
      const c = yield* g.pick(
        R,
        'Charge a card?',
        g.rig.filter((t) => t.counters.power > 0),
        true,
        p,
      )
      if (c) increase(c)
    },
    (g) => g.run!.server === 'rd' && g.flags['ran:rd'] === 1,
  ),

  esa_afontov_eco_insurrectionist: first(
    'damage',
    function* (g, p) {
      if (yield* g.yes(R, 'Draw 1 card and sabotage 2?', p)) {
        yield* g.draw(R, 1)
        yield* sabotage(g, 2)
      }
    },
    (g) => !!g.flags.coreDamage,
  ),

  nyusha_sable_sintashta_symphonic_prodigy: {
    when: { turnStart: own, success: (g, p) => !!g.flags['mark:' + g.run!.server] && once(g, p) },
    on: {
      turnStart: function* (g) {
        if (!central.some((s) => g.flags['mark:' + s])) {
          const s = central[g.random(3)]
          g.flags['mark:' + s] = 1
          g.log('Mark · ' + g.servers.find((t) => t.id === s)!.label)
        }
      },
      success: function* (g, p) {
        stamp(g, p)
        g.runner.clicks++
      },
    },
  },

  pravdivost_consulting_political_solutions: trigger(
    'success',
    function* (g, p) {
      const t = yield* g.pick(C, 'Place 1 advancement?', g.installed(C).filter(canAdvance), true, p)
      if (t) increase(t, 'advancement')
    },
    (g) => g.flags.success === 1,
  ),

  issuaq_adaptics_sustaining_diversity: {
    mod: { goal: (g, p) => -(p.counters.power || 0) },
    ...trigger(
      'score',
      function* (g, p) {
        increase(p)
      },
      (g, p, t) => !!t && t.installed !== g.serial && t.marks.lastAdvance !== g.serial,
    ),
  },

  thule_subsea_safety_below: {
    on: {
      steal: function* (g, p) {
        if (
          g.runner.clicks &&
          g.money(R) >= 2 &&
          (yield* g.yes(R, 'Spend 1 click and 2 credits to avoid 1 core damage?', p))
        ) {
          g.runner.clicks--
          yield* g.fund(R, 2)
        } else yield* g.damage(1, 'core', p)
      },
    },
  },

  nuvem_sa_law_of_the_land: {
    oncePerTrash: true,
    when: {
      action: (g) => !!g.flags.expend,
      play: (g, p, t) => type(t, 'operation'),
      trash: (g, p, t) => own(g, p) && !!t?.marks.fromDeck && t.owner === C && once(g, p),
    },
    on: {
      action: nuvem,
      play: nuvem,
      trash: function* (g, p) {
        stamp(g, p)
        g.gain(C, 2)
      },
    },
  },

  sebastiao_souza_pessoa_activist_organizer: {
    mod: { trashResource: (g, p, t) => +type(t, 'connection') },
    ...trigger(
      'tag',
      install((g, c) => type(c, 'connection'), 2),
      (g) => !g.flags.beforeTags,
    ),
  },

  thunderbolt_armaments_peace_through_power: {
    when: {
      rez: (g, p, t) => !!g.run && type(t, 'ice') && (type(t, 'ap') || type(t, 'destroyer')),
      encounter: (g, p, t) => !!g.run?.flags['thunder:' + t?.uid],
    },
    on: {
      rez: function* (g, p, t) {
        g.run!.flags['thunder:' + t!.uid] = 1
        g.run!.flags['strength:' + t!.uid] = 1
      },
      encounter: function* (g) {
        g.run!.subs.push({
          label: 'End the run unless the Runner trashes an installed card',
          broken: false,
          fired: false,
          effect: function* (g, p) {
            const q = yield* g.pick(R, 'Trash to continue the run?', g.rig, true, p)
            if (q) yield* g.trashMany([q], R)
            else g.endRun()
          },
        })
      },
    },
  },

  arissana_rocha_nahu_street_artist: {
    smartStop: (ctx) => {
      // Act before the Corp can pass on unrezzed ice, without disclosing what is in the grip.
      if (ctx.window === 'approach-ice' && ctx.game.run?.ice && !ctx.game.run.ice.rezzed) return true
      return runnerTiming.installWindow(ctx)
    },

    abilities: clicks(
      'Install a program during the run',
      0,
      function* (g, p) {
        const q = (yield* g.pick(
          R,
          'Install a program',
          g.runner.hand.filter((t) => type(t, 'program') && g.canInstall(t)),
          false,
          p,
          { installDiscount: 0 },
        ))!
        yield* g.install(q)
        if (!type(q, 'trojan')) g.run!.flags['arissana:' + q.uid] = 1
      },
      (g, p) => !!g.run && once(g, p) && g.runner.hand.some((t) => type(t, 'program') && g.canInstall(t)),
    ),
    on: {
      runEnd: function* (g) {
        for (const q of g.rig.slice()) if (g.run!.flags['arissana:' + q.uid]) yield* g.trash(q)
      },
    },
  },

  epiphany_analytica_nations_undivided: {
    oncePerTrash: true,
    when: { trash: (g, p, t) => !!t?.marks.runnerTrash },
    on: { steal: epiphany, trash: epiphany },
    abilities: clicks(
      'Spend power · install from top 3 of R&D',
      1,
      function* (g, p) {
        increase(p, 'power', -1)
        yield* topInstall(true)(g, p)
      },
      (g, p) => p.counters.power > 0,
    ),
  },

  mercury_chrome_libertador: trigger(
    'breach',
    function* (g, p) {
      if (yield* g.yes(R, 'Access 1 additional card this breach?', p)) {
        stamp(g, p)
        g.run!.extra++
      }
    },
    (g, p) =>
      once(g, p) &&
      !g.run!.flags.offRun &&
      !g.run!.flags.broken &&
      !!(g.run!.flags['breaching:rd'] || g.run!.flags['breaching:hq']),
  ),

  earth_station_sea_headquarters: unblank(
    {
      mod: {
        remoteLimit: () => 1,
        'runCost:hq': (g, p) => +!p.marks.face,
        'runCost:remote': (g, p) => (p.marks.face ? 6 : 0),
      },
      abilities: clicks(
        'Flip Earth Station',
        1,
        function* (g, p) {
          flip(g, p)
        },
        (g, p) => !p.marks.face,
      ),
      ...trigger(
        'success',
        function* (g, p) {
          flip(g, p)
        },
        (g, p) => !!p.marks.face && g.run!.server === 'hq',
      ),
    },
    function* (g, p) {
      const remotes = g.servers.filter((s) => !central.includes(s.id))
      if (remotes.length < 2) return
      const keep = yield* g.choose(
        C,
        'Keep one remote server',
        remotes.map((s) => ({ value: s.id, label: s.label })),
        p,
      )
      yield* g.trashMany(
        remotes.filter((_, i) => i !== keep).flatMap((s) => [...s.root, ...s.ice]),
        'game',
      )
    },
  ),

  hoshiko_shiro_untold_protagonist: {
    when: { turnStart: (g, p) => own(g, p) && !!p.marks.face, turnEnd: own },
    on: {
      turnStart: function* (g) {
        yield* g.draw(R, 1)
        g.gain(R, -1)
      },
      turnEnd: function* (g, p) {
        if (!!g.flags.accessed !== !!p.marks.face) {
          if (!p.marks.face) g.gain(R, 2)
          flip(g, p)
        }
      },
    },
  },

  editorial_division_ad_nihilum: first('badPub', function* (g, p) {
    if (yield* g.yes(C, 'Search R&D?', p)) {
      const c = yield* g.pick(
        C,
        'Reveal a card',
        g.corp.deck.filter(
          (c) => !type(c, 'agenda') && (type(c, 'black ops') || type(c, 'gray ops') || type(c, 'liability')),
        ),
        true,
        p,
      )
      if (c) {
        g.revealCards('corp', [c])
        g.move(c, 'hand')
      }
      g.shuffle(C)
    }
  }),

  hiram_0mission_svensson_shadow_of_the_past: {
    when: {
      install: (g, p, t) => type(t, 'hardware'),
      trash: (g, p, t) => !t?.marks.byCorp && !t?.marks.byGame && type(t, 'hardware'),
    },
    on: { install: inspectTop, trash: inspectTop },
  },

  virtual_intelligence_p_i_you_can_call_me_vic: {
    abilities: clicks(
      'Pay 1 · draw 1 and remove 1 tag',
      1,
      function* (g) {
        yield* g.fund(R, 1)
        yield* g.draw(R, 1)
        yield* g.removeTags(1)
      },
      (g, p) => once(g, p) && g.money(R) >= 1,
    ),
  },

  hyoubu_institute_absolute_clarity: {
    mod: { revealCredit: () => 1 },
    abilities: clicks(
      'Reveal a card in the grip or stack',
      1,
      function* (g, p) {
        const choices = [
          ...(g.runner.hand.length ? [{ value: 'grip', label: 'Grip' }] : []),
          ...(g.runner.deck.length ? [{ value: 'stack', label: 'Stack' }] : []),
        ]
        const fromGrip = choices[yield* g.choose(C, 'Reveal from', choices, p)].value === 'grip'
        const t = fromGrip ? g.runner.hand[g.random(g.runner.hand.length)] : g.runner.deck[0]
        g.revealCards('corp', [t])
      },
      (g) => g.runner.hand.length + g.runner.deck.length > 0,
    ),
  },

  mirrormorph_endless_iteration: trigger(
    'action',
    function* (g, p) {
      if (g.flags.terminal) {
        g.gain(C, 1)
        return
      }
      if (
        yield* g.choose(
          C,
          'After 3 different actions',
          [
            { value: 'gain', label: 'Gain 1 credit' },
            { value: 'action', label: 'Take a different action' },
          ],
          p,
        )
      ) {
        g.flags.mirror = 1
        g.corp.clicks++
      } else g.gain(C, 1)
    },
    (g) => g.active === C && g.flags.actions === 3 && g.flags.distinct === 3,
  ),

  ob_superheavy_logistics_extract_export_excel: trigger(
    'trash',
    function* (g, p, t) {
      if (!once(g, p) || !(yield* g.yes(C, 'Search, install and rez a cheaper card?', p))) return
      stamp(g, p)
      const cost = (t!.card.cost ?? 0) - 1
      const c = yield* g.pick(
        C,
        'Choose a card costing ' + cost,
        g.corp.deck.filter(
          (c) => c.card.type !== 'agenda' && c.card.cost === cost && g.canInstall(c, Infinity),
        ),
        true,
        p,
        { installDiscount: Infinity },
      )
      if (c) g.move(c, 'other')
      g.shuffle(C)
      if (c) {
        yield* g.install(c, undefined, Infinity)
        const nonCredit = ['piranhas', 'valentao', 'plutus'].includes(c.id)
        if (!nonCredit || (yield* g.yes(C, 'Pay the additional rez cost?', c)))
          yield* g.rez(c, nonCredit ? 999 : Infinity)
        if (c.zone === 'installed' && !c.rezzed) g.revealCards(C, [c])
      }
    },
    (g, p, t) => once(g, p) && !!t?.marks.wasRezzed && !!t.marks.byCorp && !g.flags.installTrash,
  ),

  a_teia_ip_recovery: unblank(
    {
      mod: { remoteLimit: () => 2 },
      ...first(
        'install',
        function* (g, p, t) {
          const server = g.servers.find((s) => !central.includes(s.id) && s.id !== t!.server)?.id ?? 'new'
          const q = yield* g.pick(
            C,
            'Install in the other remote for free?',
            g.corp.hand.filter(
              (c) => g.canInstall(c, Infinity) && g.destinations(c).some((s) => s.id === server),
            ),
            true,
            p,
            { installDiscount: Infinity, server },
          )
          if (!q) return
          yield* g.install(q, server, Infinity)
          q.marks.noScore = g.serial
        },
        (g, p, t) => t?.owner === C && !central.includes(t.server ?? ''),
      ),
    },
    function* (g, p) {
      const remotes = g.servers.filter((s) => !central.includes(s.id))
      if (remotes.length <= 2) return
      for (let i = 0; i < 2; i++) {
        const keep = yield* g.choose(
          C,
          'Keep remote ' + (i + 1) + ' of 2',
          remotes.map((s) => ({ value: s.id, label: s.label })),
          p,
        )
        remotes.splice(keep, 1)
      }
      yield* g.trashMany(
        remotes.flatMap((s) => [...s.root, ...s.ice]),
        'game',
      )
    },
  ),

  gamenet_where_dreams_are_real: { mod: { corpDemand: () => 1 } },

  melies_u_only_the_brightest: {
    when: {
      success: (g, p) => !p.marks.face && central.includes(g.run!.server),
      actionEnd: (g, p) => g.active === R && !p.marks.face,
    },
    on: {
      turnEnd: function* (g, p) {
        if (g.active === R) p.marks.face = 0
        else
          p.marks.secret =
            1 +
            (yield* g.choose(
              C,
              'Secretly choose a campus',
              p.card.faces.map((f, i) => ({
                value: i,
                label: f.title + ' · ' + ['HQ', 'R&D', 'Archives'][i],
              })),
              p,
            ))
      },
      success: function* (g, p) {
        p.marks.face = p.marks.secret || 1
        g.log('Méliès flips to ' + p.card.faces[p.marks.face - 1].title)
        if (g.run!.server !== central[p.marks.face - 1] || !g.corp.deck.length) return
        const top = g.corp.deck[0]
        if (yield* g.yes(C, 'Trash ' + top.card.title + ' from R&D?', top)) {
          yield* g.trash(top)
          const t = yield* g.pick(C, 'Return a card to HQ', g.corp.discard, false, p)
          if (t) g.move(t, 'hand')
        }
      },
      actionEnd: function* (g) {
        g.gain(C, 1)
      },
    },
  },
}
