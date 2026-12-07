import { after, follow, resolved } from '../../effects.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { risk } from '../../encounterData.ts'
import { turnLimit } from '../../turnLimits.ts'
import { abilityMode, optionalWhen, orderAs, registry } from '../../api.ts'
import type { Definition, Flow, Game, Piece, Site } from '../../api.ts'
import { amounts, charge, chargeOne, identifyMark, placePower, sabotage } from '../shared/events.ts'
import { bypass } from '../shared/runs.ts'
import { spendForAccess, spendPower } from '../shared/rig.ts'
import {
  R,
  ability,
  addPowerOnce,
  both,
  breachMain,
  equipment,
  firstVirus,
  gainNine,
  loaded,
  onStart,
  own,
  ownRun,
  power,
  remote,
  thereIsRemote,
} from '../shared/resources.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const installTarget = (g: Game, p: Piece, t?: Piece) => !!t && t.owner === R && equipment(t)
const bankharSite = (g: Game, p: Piece, site?: string) => p.marks['bankhar:' + site] === g.serial
const bankharTarget = (g: Game, p: Piece) => g.servers.find(s => bankharSite(g, p, s.id) &&
  (!g.flags['encountered:' + s.id] || g.firstEncounters.some(t => t.server === s.id)))
const lunchCredits = 3
const twinningAccess = 2

export const resourceCards: Record<string, Definition> = {
  avgustina_ivanovskaya: firstVirus('Sabotage', function* (g) {
    yield* sabotage(g, 1)
  }),
  light_the_fire: {
    abilities: ability(
      'Trash and suffer 1 core damage to run a remote',
      function* (g, p) {
        return yield* follow(g.trash(p), lightTheFirePayDamage, { g, p })
      },
      1,
      (g) => thereIsRemote(g),
    ),
    when: { success: ownRun },
    on: {
      success: function* (g) {
        const list = g.servers.find((s) => s.id === g.run!.server)?.root.slice() ?? []
        yield* g.trashMany(list, R)
      },
    },
  },
  the_twinning: {
    ai: { access: { cards: { counter: 'power', max: twinningAccess } } },
    turnLimits: [turnLimit('Power gain', g => g.flags.spendInstalled)],
    accessBonus: (_g, p) => Math.min(twinningAccess, power(p)),
    when: {
      spendInstalled: (g) => g.flags.spendInstalled === 1,
      breach: breachMain,
    },
    on: {
      spendInstalled: addPowerOnce,
      breach: optionalWhen((_g, p) => power(p) > 0, function* (g, p) {
        return yield* follow(g.choose(
          R,
          msg('Spend power counters for extra accesses from {0}? You have {1}.', g.run!.flags['breaching:hq'] ? msg('HQ') : msg('R&D'), power(p)),
          amounts(Math.min(twinningAccess, power(p))).map(o => ({
            ...o,
            ...labeled(msg(['Keep counters', 'Spend 1 · +1 access', 'Spend 2 · +2 accesses'][o.mode])),
          })),
          p,
        ), twinningSpendForAccess, { g, p })
      }),
    },
  },
  backstitching: {
    when: { turnStart: own, encounter: (g) => !!g.flags['mark:' + g.run!.server] },
    on: {
      turnStart: identifyMark,
      encounter: function* (g, p) {
        return yield* follow(g.yes(R, msg('Trash Backstitching to bypass?'), p), backstitchingTrashResource, { g, p })
      },
    },
  },
  no_free_lunch: {
    carryFromDiscard: option => option.abilityMode === 'remove-tag',
    emergencyGain: (g, source) => {
      const needed = Math.ceil(runnerTiming.damageShortfall(g) / lunchCredits)
      return needed && needed <= g.rig.filter(p =>
        p.faceup && !p.marks.muted && p.id === source.id).length ? needed : 0
    },
    smartStop: ctx => ctx.option.abilityMode === 'remove-tag'
      ? runnerTiming.tagRemoval(ctx) : runnerTiming.emergencyCredits(ctx),
    onSmartPass: runnerTiming.passTagRemoval,

    abilities: both(
      abilityMode(
        'gain',
        ability(msg('Trash to gain {0} credits', lunchCredits), function* (g, p) {
          return yield* follow(g.trash(p), lunchGainCredits, { g })
        }),
      ),
      abilityMode(
        'remove-tag',
        ability(
          'Trash to remove 1 tag',
          function* (g, p) {
            return yield* follow(g.trash(p), lunchRemoveTag, { g, p })
          },
          0,
          (g) => g.runner.tags > 0,
        ),
      ),
    ),
  },
  daeg_first_net_cat: { on: { score: charge, steal: charge } },
  environmental_testing: {
    when: { install: installTarget, powerAdded: (g, p, t) => t === p && power(p) >= 4 },
    // Only the fourth counter opens the self-trash and payout window.
    on: {
      install: orderAs((_g, p) => power(p) < 3 ? 'fixed' : undefined, placePower),
      powerAdded: gainNine,
    },
  },
  stoneship_chart_room: {
    carryFromDiscard: () => true,
    smartStop: ({ game: g, window, option }) => {
      const ice = g.run?.ice
      if (window === 'start-window') {
        if (g.active === 'runner')
          return option.abilityMode === 'charge' && g.rig.some(p => p.faceup && !p.marks.muted &&
            registry[p.id].chargeBefore?.(g, p, window))
        return option.abilityMode === 'draw' && !!g.runner.deck.length && g.activeCards('corp').some(p =>
          registry[p.id].threatensTurnStartDamage?.(g, p))
      }
      // Waiting until after discard lets the Runner keep the extra cards.
      if (window === 'end-window') return g.active === 'runner' && g.runner.deck.length > 0
      if (window === 'response') return g.runner.deck.length > 0
      if (window === 'approach-ice' && ice?.rezzed && option.abilityMode === 'charge' &&
          g.rig.some(p => registry[p.id].chargeBefore?.(g, p, window))) return true
      return (
        (window === 'approach-ice' && runnerTiming.encounterEffect(g, ice) && g.runner.deck.length > 0) ||
        (window === 'approach-server' &&
          (option.abilityMode === 'charge' || g.runner.deck.length > 0))
      )
    },

    abilities: both(
      abilityMode(
        'draw',
        ability('Trash to draw 2 cards', function* (g, p) {
          return yield* follow(g.trash(p), chartRoomDraw, { g })
        }),
      ),
      abilityMode(
        'charge',
        ability(
          'Trash to charge an installed card',
          function* (g, p) {
            return yield* follow(g.trash(p), chartRoomCharge, { g, p })
          },
          0,
          (g) => g.rig.some((q) => power(q) > 0),
        ),
      ),
    ),
  },
  tsakhia_bankhar_gantulga: {
    turnLimits: [turnLimit('Subroutine replacement',
      (g, p) => !bankharTarget(g, p),
      (g, p) => g.servers.some(s => bankharSite(g, p, s.id)))],
    choice: (g, p) => {
      const site = bankharTarget(g, p)
      if (!site) return
      return { server: site.id, effect: msg('First encounter here this turn. Each subroutine resolves as 1 net damage.') }
    },
    when: { turnStart: own },
    replacementSub: {
      applies: (g, p) => g.firstEncounters.some(
        ice => ice.rezzed && ice.zone === 'installed' && bankharSite(g, p, ice.server),
      ),
      ...labeled(msg('Bankhar · 1 net damage instead.')),
      effect: risk({ damage: 1, replacement: '1 net damage' }, function* (g, ice) { yield* g.damage(1, 'net', ice) }),
    },
    on: {
      turnStart: orderAs('assignment', function* (g, p) {
        return yield* follow(g.choose(
              R,
              msg('Choose a server. On the first ice you encounter there this turn, each unbroken subroutine does 1 net damage instead.'),
              [
                ...g.servers.map((t) => ({ value: t.id, ...labeled(serverName(t.label)) })),
                { value: 'decline', ...labeled(msg('Decline')) },
              ],
              p,
              'targetServer',
            ), bankharMarkServer, { g, p })
      }),
    },
  },
  asmund_pudlat: {
    install: function* (g, p) {
      return yield* findPudlatCard(g, p, [])
    },
    ...onStart(function* (g, p) {
      return yield* follow(g.pick(R, msg('Take a hosted card into your grip?'), g.hosted(p), true, undefined, {
        verb: 'To grip', declineLabel: 'Leave hosted',
        hint: g.hosted(p).length === 1 ? msg('Taking the last card trashes {0}.', cardName(p.card.title)) : undefined,
      }), pudlatTakeHosted, { g, p })
    }),
  },
  info_bounty: {
    turnLimits: [turnLimit('Mark payout', g => g.flags.endedOnMark)],
    when: { turnStart: own, runEnd: (g, p) => g.flags.endedOnMark === 1 && !!g.flags['mark:' + g.run!.server] },
    on: {
      turnStart: identifyMark,
      runEnd: orderAs(g => g.run!.flags['breach:' + g.run!.server] ? 'fixed' : 'inert', function* (g) {
        if (g.run!.flags['breach:' + g.run!.server]) g.gain(R, 2)
      }),
    },
  },
  dr_nuka_vrolyck: {
    install: loaded(2, 'power'),
    abilities: ability(
      'Spend 1 click and 1 power to draw 3 cards',
      function* (g, p) {
        spendPower(g, p, 1, { draw: 3 })
        return yield* follow(!power(p) ? g.trash(p) : resolved(), nukaDraw, { g })
      },
      1,
      (_g, p) => power(p) > 0,
    ),
  },
}

const lightTheFirePayDamage = after('light_the_fire', 'pay-damage',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.damage(1, 'core', p, true), lightTheFireChooseRemote, { g, p })
  })

const twinningSpendForAccess = after('the_twinning', 'spend-for-access',
  function* ({ g, p }: { g: Game; p: Piece }, n: number): Flow {
    spendForAccess(g, p, n)
  })

const backstitchingTrashResource = after('backstitching', 'trash-resource',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) return yield* follow(g.trash(p), backstitchingBypass, { g, p })
  })

const lunchGainCredits = after('no_free_lunch', 'gain-credits',
  function* ({ g }: { g: Game }): Flow {
    g.gain(R, lunchCredits)
  })

const lunchRemoveTag = after('no_free_lunch', 'remove-tag',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.removeTags(1, p)
  })

const chartRoomDraw = after('stoneship_chart_room', 'draw',
  function* ({ g }: { g: Game }): Flow {
    yield* g.draw(R, 2)
  })

const chartRoomCharge = after('stoneship_chart_room', 'charge',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* chargeOne(g, p)
  })

const bankharMarkServer = after('tsakhia_bankhar_gantulga', 'mark-server',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    const s = g.servers[answer]
    if (s) {
      p.marks['bankhar:' + s.id] = g.serial
      g.log(L.source('Bankhar', L.text('{server}', { server: L.server(s) })))
    }
  })

const pudlatTakeHosted = after('asmund_pudlat', 'take-hosted',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) g.move(q, 'hand')
    if (!g.hosted(p).length) yield* g.trash(p)
  })

const nukaDraw = after('dr_nuka_vrolyck', 'draw',
  function* ({ g }: { g: Game }): Flow {
    yield* g.draw(R, 3)
  })

const lightTheFireChooseRemote = after('light_the_fire', 'choose-remote',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    const sites = g.servers.filter((s) => remote(s.id))
    return yield* follow(g.choose(
          R,
          msg('Run a remote'),
          sites.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
          undefined,
          'run',
        ), lightTheFireRun, { g, p, sites })
  })

const backstitchingBypass = after('backstitching', 'bypass',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    bypass(g, p)
  })

const lightTheFireRun = after('light_the_fire', 'run',
  function* ({ g, p, sites }: { g: Game; p: Piece; sites: Site[] }, answer: number): Flow {
    const s = sites[answer]
    yield* g.makeRun(s.id, p, { flags: { blankRoot: 1, useSource: 1 } })
  })

function* findPudlatCard(g: Game, p: Piece, found: Piece[]): Flow {
  const options = g.runner.deck.filter(
    (t) => (g.subtype(t, 'virus') || g.subtype(t, 'weapon')) && !found.some((o) => o.id === t.id),
  )
  return yield* follow(g.pick(R, msg('Host a virus or weapon on {0}?', cardName(p.card.title)), options, true, undefined, {
    purpose: 'host',
    declineLabel: found.length ? 'Keep 1' : 'Host none',
    hint: found.length ? msg('Already chosen · {0}', cardName(found[0].card.title)) : msg('Choose up to 2 different titles. You can take 1 into your grip each turn.'),
  }), hostPudlatCards, { g, p, found })
}

const hostPudlatCards = after('asmund_pudlat', 'host-cards',
  function* ({ g, p, found }: { g: Game; p: Piece; found: Piece[] }, selected?: Piece): Flow {
    if (selected) {
      found.push(selected)
      if (found.length < 2) return yield* findPudlatCard(g, p, found)
    }
    for (const q of found) g.move(q, 'other')
    g.shuffle(R)
    for (const q of found) g.host(p, q)
  })
