import { cardName, labeled, msg, serverName } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import type { Definition, Game, Piece } from '../../api.ts'
import { risk } from '../../encounterData.ts'
import { turnLimit } from '../../turnLimits.ts'
import { abilityMode, optionalWhen, orderAs, registry } from '../../api.ts'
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
        yield* g.trash(p)
        yield* g.damage(1, 'core', p, true)
        const sites = g.servers.filter((s) => remote(s.id))
        const s =
          sites[
            yield* g.choose(
              R,
              msg('Run a remote'),
              sites.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
              undefined,
              'run',
            )
          ]
        yield* g.makeRun(s.id, p, { flags: { blankRoot: 1, useSource: 1 } })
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
        const n = yield* g.choose(
          R,
          msg('Spend power counters for extra accesses from {0}? You have {1}.', g.run!.flags['breaching:hq'] ? msg('HQ') : msg('R&D'), power(p)),
          amounts(Math.min(twinningAccess, power(p))).map(o => ({
            ...o,
            ...labeled(msg(['Keep counters', 'Spend 1 · +1 access', 'Spend 2 · +2 accesses'][o.mode])),
          })),
          p,
        )
        spendForAccess(g, p, n)
      }),
    },
  },
  backstitching: {
    when: { turnStart: own, encounter: (g) => !!g.flags['mark:' + g.run!.server] },
    on: {
      turnStart: identifyMark,
      encounter: function* (g, p) {
        if (yield* g.yes(R, msg('Trash Backstitching to bypass?'), p)) {
          yield* g.trash(p)
          bypass(g, p)
        }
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
          yield* g.trash(p)
          g.gain(R, lunchCredits)
        }),
      ),
      abilityMode(
        'remove-tag',
        ability(
          'Trash to remove 1 tag',
          function* (g, p) {
            yield* g.trash(p)
            yield* g.removeTags(1, p)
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
          yield* g.trash(p)
          yield* g.draw(R, 2)
        }),
      ),
      abilityMode(
        'charge',
        ability(
          'Trash to charge an installed card',
          function* (g, p) {
            yield* g.trash(p)
            yield* chargeOne(g, p)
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
        const s =
          g.servers[
            yield* g.choose(
              R,
              msg('Choose a server. On the first ice you encounter there this turn, each unbroken subroutine does 1 net damage instead.'),
              [
                ...g.servers.map((t) => ({ value: t.id, ...labeled(serverName(t.label)) })),
                { value: 'decline', ...labeled(msg('Decline')) },
              ],
              p,
              'targetServer',
            )
          ]
        if (s) {
          p.marks['bankhar:' + s.id] = g.serial
          g.log(L.source('Bankhar', L.text('{server}', { server: L.server(s) })))
        }
      }),
    },
  },
  asmund_pudlat: {
    install: function* (g, p) {
      const found: Piece[] = []
      for (let i = 0; i < 2; i++) {
        const options = g.runner.deck.filter(
          (t) => (g.subtype(t, 'virus') || g.subtype(t, 'weapon')) && !found.some((o) => o.id === t.id),
        )
        const q = yield* g.pick(R, msg('Host a virus or weapon on {0}?', cardName(p.card.title)), options, true, undefined, {
          purpose: 'host',
          declineLabel: i ? 'Keep 1' : 'Host none',
          hint: i ? msg('Already chosen · {0}', cardName(found[0].card.title)) : msg('Choose up to 2 different titles. You can take 1 into your grip each turn.'),
        })
        if (!q) break
        found.push(q)
      }
      for (const q of found) g.move(q, 'other')
      g.shuffle(R)
      for (const q of found) g.host(p, q)
    },
    ...onStart(function* (g, p) {
      const q = yield* g.pick(R, msg('Take a hosted card into your grip?'), g.hosted(p), true, undefined, {
        verb: 'To grip', declineLabel: 'Leave hosted',
        hint: g.hosted(p).length === 1 ? msg('Taking the last card trashes {0}.', cardName(p.card.title)) : undefined,
      })
      if (q) g.move(q, 'hand')
      if (!g.hosted(p).length) yield* g.trash(p)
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
        if (!power(p)) yield* g.trash(p)
        yield* g.draw(R, 3)
      },
      1,
      (_g, p) => power(p) > 0,
    ),
  },
}
