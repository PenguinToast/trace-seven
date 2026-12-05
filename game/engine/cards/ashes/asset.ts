import { turnLimit } from '../../turnLimits.ts'
import { drawWarning, modes } from '../shared/events.ts'
import { encounterRez } from '../shared/corpTiming.ts'
import { click } from '../shared/gateway.ts'
import { orderAs, type Definition, type Game } from '../../api.ts'
import {
  C,
  R,
  ability,
  adv,
  atStart,
  gain,
  ice,
  install,
  mayDraw,
  once,
  own,
  paidTrap,
  plus,
  power,
  runnerTrash,
} from '../shared/assets.ts'

const runnerHasFaction = (g: Game) => !g.runner.identity.card.faction.startsWith('neutral')

export const assetCards: Record<string, Definition> = {
  calvin_b4l3y: {
    turnLimits: [turnLimit('Draw 2')],
    abilities: click(
      'Draw 2',
      function* (g) {
        yield* g.draw(C, 2)
      },
      once,
    ),
    trash: runnerTrash(function* (g, p) {
      if (yield* g.yes(C, 'Draw 2 cards?', p, 'draw')) yield* g.draw(C, 2)
    }),
  },
  nanoetching_matrix: {
    turnLimits: [turnLimit('Gain 2 credits')],
    abilities: click('Gain 2 credits', gain(2), once),
    trash: runnerTrash(function* (g, p) {
      if (yield* g.yes(C, 'Gain 2 credits?', p)) g.gain(C, 2)
    }),
  },
  public_health_portal: atStart(orderAs('revealRD', function* (g) {
    g.revealCards(C, g.corp.deck.slice(0, 1))
    g.gain(C, 2)
  })),
  storgotic_resonator: {
    turnLimits: [turnLimit('Power gain', g => g.flags.firstFactionTrash, runnerHasFaction)],
    oncePerTrash: true,
    when: {
      trash: (g, p, t) =>
        t?.marks.trashBatch === g.flags.firstFactionTrash &&
        runnerHasFaction(g) &&
        t?.card.faction === g.runner.identity.card.faction &&
        !!t.marks.byCorp,
    },
    on: { trash: power },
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
  daily_quest: {
    canRez: (g) => own(g) && !!g.flags.actionPhase,
    when: {
      success: (g, p) => g.run!.server === p.server,
      turnStart: (g, p) => own(g) && !g.flags['lastSuccess:' + p.server],
    },
    on: {
      success: orderAs('fixed', function* (g) {
        g.gain(R, 2)
      }),
      turnStart: gain(3),
    },
  },
  tiered_subscription: {
    turnLimits: [turnLimit('First run credit', g => g.flags.runs)],
    smartRez: ({ game, window }) => own(game) && window === 'end-window',
    when: { runStart: (g) => g.flags.runs === 1 },
    on: { runStart: gain(1) },
  },
  roughneck_repair_squad: {
    abilities: ability('Gain 6 and remove bad publicity', 3, function* (g, p) {
      g.gain(C, 6)
      if (g.corp.badPub && (yield* g.yes(C, 'Remove 1 bad publicity?', p))) yield* g.badPublicity(-1)
    }),
  },
  csr_campaign: { ...atStart(orderAs('optionalCorpDraw', mayDraw)), orderText: { turnStart: 'You may draw 1 card.' } },
  bass_ch1r180g4: {
    abilities: ability('Trash · gain 2 clicks', 1, function* (g, p) {
      yield* g.trash(p)
      g.changeClicks('corp', 2, p)
    }),
  },
  cerebral_overwriter: {
    advanceable: true,
    when: { access: (g, p) => p.zone === 'installed' && (adv(p) > 0 || g.manualTiming(C)) },
    access: paidTrap(3, function* (g, p) {
      yield* g.damage(adv(p), 'core', p)
    }),
  },
  vaporframe_fabricator: {
    turnLimits: [turnLimit('Free install')],
    abilities: click(
      'Install from HQ ignoring costs',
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
  prana_condenser: {
    ...encounterRez('remote', (g, ice) => ice.rezzed && g.subs(ice).some(({ effect: { subEffect: hit } }) =>
      (!!hit?.damage && !hit.core) || (!!hit?.damagePerTag && g.runner.tags > 0))),
    when: { beforeDamage: (g) => g.flags['damage:net'] > 0 },
    on: {
      beforeDamage: function* (g, p) {
        if (
          g.flags['damage:net'] > 0 &&
          (yield* g.yes(C, {
            prompt: 'Prevent 1 to gain 3₡ and add 1 power counter?',
            yes: 'Prevent 1', no: 'Decline',
          }, p))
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
  wall_to_wall: atStart(function* (g, p) {
    const count = g.activeCards(C).some((t) => t.card.type === 'asset' && t !== p) ? 1 : 3
    yield* modes(g, p, count, {
      draw: { label: 'Draw 1 card', warning: drawWarning(g, 1), effect: function* () { yield* g.draw(C, 1) } },
      gain: { label: 'Gain 1₡', effect: function* () { g.gain(C, 1) } },
      ...(ice(g).length && {
        advance: {
          label: 'Place 1 advancement on ice',
          effect: function* () {
            const q = yield* g.pick(C, 'Place an advancement on ice', ice(g), false, p, { purpose: 'advance' })
            if (q) g.placeAdvancement(q, 1, p)
          },
        },
      }),
      return: { label: 'Return Wall to Wall to HQ', effect: function* () { g.move(p, 'hand') } },
    }, {
      first: count === 1 ? 'Another asset is rezzed. Choose one effect.' : 'Choose up to 3 different effects',
      optional: count > 1,
    })
  }),
}
