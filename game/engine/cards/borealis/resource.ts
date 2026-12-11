import { ask, resolved, cardRule } from '../../effects.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import { describe, gainCredits } from '../../actionTerms.ts'
import * as L from '../../logMessages.ts'
import { risk } from '../../encounterData.ts'
import { turnLimit } from '../../turnLimits.ts'
import { abilityMode, optionalWhen, orderAs, registry } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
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
const chartRoomDraw = 2
const trashCost = msg('Trash this card')
const twinningAccess = 2

const environmentalTestingRule = cardRule('environmental_testing', function* ({ g }: { g: Game }): Flow {
  g.gain(R, 9)
}, child => child.trash)
function* environmentalTesting(g: Game, p: Piece): Flow {
  return yield* environmentalTestingRule.resolve({ g }, g.trash(p))
}

const nukaDraw = 3

const takeHostedCard = publicQuestion({ card: 'asmund_pudlat', choose: 'hosted-card-to-return-to-grip' }, {
  publicTargets: true,
  offer: ({ g, p }) => g.pick(R, msg('Take a hosted card into your grip?'), g.hosted(p), true, undefined, {
    verb: 'To grip', declineLabel: 'Leave hosted',
    hint: g.hosted(p).length === 1 ? msg('Taking the last card trashes {0}.', cardName(p)) : undefined,
  }),
  resolve: function* ({ g, p }, q): Flow {
    if (q) g.move(q, 'hand')
    if (!g.hosted(p).length) yield* g.trash(p)
  },
})

export const resourceCards: Record<string, Definition> = {
  avgustina_ivanovskaya: firstVirus('Sabotage', function* (g) {
    yield* sabotage(g, 1)
  }),
  light_the_fire: {
    abilities: ability(
      'Trash and suffer 1 core damage to run a remote',
      function* (g, p) {
        return yield* lightTheFireRule.resolve({ cost: 'trash', g, p }, g.trash(p))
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
    creditReward: g => !g.flags.spendInstalled,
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
        return yield* twinningSpendForAccessChoice({ g, p })
      }),
    },
  },
  backstitching: {
    declineRest: { timing: 'encounter', hint: msg('Trash this resource to bypass the ice.') },
    ai: { optional: { kind: 'bypass', cost: 'trash' } },
    when: { turnStart: own, encounter: (g) => !!g.flags['mark:' + g.run!.server] },
    on: {
      turnStart: identifyMark,
      encounter: function* (g, p) {
        return yield* backstitchingTrashResourceConfirm({ g, p })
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
        ability(describe(msg('Trash to gain {0} credits', lunchCredits), {
          ...gainCredits(lunchCredits), cue: 'credits', cost: trashCost,
        }), function* (g, p) {
          return yield* noFreeLunchRule.resolve({ ability: 'gain', g }, g.trash(p))
        }),
      ),
      abilityMode(
        'remove-tag',
        ability(
          describe('Trash to remove 1 tag', { effect: msg('Remove 1 tag'), cue: 'tag', cost: trashCost }),
          function* (g, p) {
            return yield* noFreeLunchRule.resolve({ ability: 'remove-tag', g, p }, g.trash(p))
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
      powerAdded: environmentalTesting,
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
        ability(describe('Trash to draw 2 cards', {
          effect: msg('Draw {0} cards', chartRoomDraw), cue: 'draw', cost: trashCost,
        }), function* (g, p) {
          return yield* stoneshipChartRoomRule.resolve({ ability: 'draw', g }, g.trash(p))
        }),
      ),
      abilityMode(
        'charge',
        ability(
          describe('Trash to charge an installed card', {
            effect: msg('Charge an installed card'), cue: 'charge', cost: trashCost,
          }),
          function* (g, p) {
            return yield* stoneshipChartRoomRule.resolve({ ability: 'charge', g, p }, g.trash(p))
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
      turnStart: publicQuestion({ card: 'tsakhia_bankhar_gantulga', choose: 'server-to-replace-subroutines' }, {
        order: 'assignment',
        offer: bankharChoices,
        resolve: function* ({ g, p }, answer): Flow {
          const s = g.servers[answer]
          if (s) {
            p.marks['bankhar:' + s.id] = g.serial
            g.log(L.source(p, L.text('{server}', { server: L.server(s) })))
          }
        },
      }),
    },
  },
  asmund_pudlat: {
    install: function* (g, p) {
      return yield* findPudlatCard(g, p, [])
    },
    ...onStart(takeHostedCard),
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
    ai: { clickDraw: nukaDraw },
    install: loaded(2, 'power'),
    abilities: ability(
      'Spend 1 click and 1 power to draw 3 cards',
      function* (g, p) {
        spendPower(g, p, 1, { draw: nukaDraw })
        return yield* drNukaVrolyckRule.resolve({ g }, !power(p) ? g.trash(p) : resolved())
      },
      1,
      (_g, p) => power(p) > 0,
    ),
  },
}

type LightTheFireProgress =
  | CardContext & { cost: 'trash' }
  | CardContext & { cost: 'damage' }
const lightTheFireRule = cardRule('light_the_fire', function* (state: LightTheFireProgress): Flow {
  switch (state.cost) {
    case 'trash': {
      const { g, p } = state
      return yield* lightTheFireRule.resolve({ cost: 'damage', g, p }, g.damage(1, 'core', p, true))
    }
    case 'damage': {
      const { g, p } = state
      return yield* lightTheFireRunChoice({ g, p })
    }
  }
}, (child, state) =>
  state.cost === 'trash' && (child.trash) ||
  state.cost === 'damage' && (child.damage))

const twinningSpendForAccessChoice = ask({ card: 'the_twinning', choose: 'power-counters-for-extra-access' },
  ({ g, p }: CardContext) => g.choose(
    R,
    msg('Spend power counters for extra accesses from {0}? You have {1}.', g.run!.flags['breaching:hq'] ? msg('HQ') : msg('R&D'), power(p)),
    amounts(Math.min(twinningAccess, power(p))).map(o => ({
      ...o,
      ...labeled(msg(['Keep counters', 'Spend 1 · +1 access', 'Spend 2 · +2 accesses'][o.mode])),
    })),
    p,
  ),
  function* ({ g, p }, n): Flow {
    spendForAccess(g, p, n)
  })

const backstitchingTrashResourceConfirm = ask({ card: 'backstitching', choose: 'trash-to-bypass-ice' },
  ({ g, p }: CardContext) => g.yes(R, msg('Trash {0} to bypass this ice?', cardName(p)), p, 'optional'),
  function* ({ g, p }, answer): Flow {
    if (answer) return yield* backstitchingRule.resolve({ g, p }, g.trash(p))
  })

type NoFreeLunchProgress =
  | { g: Game; ability: 'gain' }
  | { g: Game; p: Piece; ability: 'remove-tag' }
const noFreeLunchRule = cardRule('no_free_lunch', function* (state: NoFreeLunchProgress): Flow {
  switch (state.ability) {
    case 'gain': {
      const { g } = state
      g.gain('runner', lunchCredits)
      return
    }
    case 'remove-tag': {
      const { g, p } = state
      yield* g.removeTags(1, p)
      return
    }
  }
}, child => child.trash)

type StoneshipChartRoomProgress =
  | { g: Game; ability: 'draw' }
  | CardContext & { ability: 'charge' }
const stoneshipChartRoomRule = cardRule('stoneship_chart_room', function* (state: StoneshipChartRoomProgress): Flow {
  switch (state.ability) {
    case 'draw': {
      const { g } = state
      yield* g.draw('runner', chartRoomDraw)
      return
    }
    case 'charge': {
      const { g, p } = state
      yield* chargeOne(g, p)
      return
    }
  }
}, child => child.trash)

function bankharChoices({ g, p }: CardContext, mode?: 'preview') {
  return g.choose(
    R,
    mode === 'preview' ? msg('First encounter here this turn. Each subroutine resolves as 1 net damage.')
      : msg('Choose a server. On the first ice you encounter there this turn, each unbroken subroutine does 1 net damage instead.'),
    [
      ...g.servers.map((t) => ({ value: t.id, ...labeled(serverName(t.label)) })),
      { value: 'decline', ...labeled(msg('Decline')) },
    ],
    p,
    'targetServer',
  )
}

const drNukaVrolyckRule = cardRule('dr_nuka_vrolyck', function* ({ g }: { g: Game }): Flow {
  yield* g.draw('runner', nukaDraw)
}, child => child.trash)

const backstitchingRule = cardRule('backstitching', function* ({ g, p }: CardContext): Flow {
    bypass(g, p)
  }, child => child.trash)

const fireTargets = (g: Game) => g.servers.filter(s => remote(s.id))
const lightTheFireRunChoice = ask({ card: 'light_the_fire', choose: 'remote-to-run' },
  ({ g }: CardContext) => {
    const sites = fireTargets(g)
    return g.choose(
      R,
      msg('Run a remote'),
      sites.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
      undefined,
      'run',
    )
  },
  function* ({ g, p }, answer): Flow {
    const s = fireTargets(g)[answer]
    yield* g.makeRun(s.id, p, { flags: { blankRoot: 1, useSource: 1 } })
  })

function* findPudlatCard(g: Game, p: Piece, found: Piece[]): Flow {
  return yield* hostPudlatCardsTarget({ g, p, found })
}

const hostPudlatCardsTarget = ask({ card: 'asmund_pudlat', choose: 'virus-or-weapon-to-host' },
  ({ g, p, found }: { g: Game; p: Piece; found: Piece[] }) => {
    const options = g.runner.deck.filter((t) => (g.subtype(t, 'virus') || g.subtype(t, 'weapon')) && !found.some((o) => o.id === t.id))
    return g.pick(R, msg('Host a virus or weapon on {0}?', cardName(p)), options, true, undefined, {
      purpose: 'host',
      declineLabel: found.length ? 'Keep 1' : 'Host none',
      hint: found.length ? msg('Already chosen · {0}', cardName(found[0])) : msg('Choose up to 2 different titles. You can take 1 into your grip each turn.'),
    })
  },
  function* ({ g, p, found }, selected?: Piece): Flow {
    if (selected) {
      found.push(selected)
      if (found.length < 2) return yield* findPudlatCard(g, p, found)
    }
    for (const q of found) g.move(q, 'other')
    g.shuffle(R)
    for (const q of found) g.host(p, q)
  })
