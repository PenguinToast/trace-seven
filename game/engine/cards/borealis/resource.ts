import { needCounter } from '../../activated.ts'
import { ask, resolved, cardRule } from '../../effects.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { cardAlias, cardName, labeled, msg, serverName } from '../../messages.ts'
import { drawCards, income, removeTag, trashSelf } from '../shared/abilityRules.ts'
import { combinedCost } from '../../actionTerms.ts'
import * as L from '../../logMessages.ts'
import { risk } from '../../encounterData.ts'
import { turnLimit } from '../../turnLimits.ts'
import { optionalWhen, orderAs, registry } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece, Site } from '../../api.ts'
import { needTag, amounts, charge, chargeOne, identifyMark, placePower, sabotage } from '../shared/events.ts'
import { bypass, chooseRunServer, deliberateRun } from '../shared/runs.ts'
import { spendForAccess, spendPower } from '../shared/rig.ts'
import {
  needRemote,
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
  trashMode,
} from '../shared/resources.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const installTarget = (g: Game, p: Piece, t?: Piece) => !!t && t.owner === R && equipment(t)
const bankharSite = (g: Game, p: Piece, site?: string) => p.marks['bankhar:' + site] === g.serial
const bankharTarget = (g: Game, p: Piece) => g.servers.find(s => bankharSite(g, p, s.id) &&
  (!g.flags['encountered:' + s.id] || g.firstEncounters.some(t => t.server === s.id)))
const lunch = income(R, 3)
const chartRoomDraw = drawCards(R, 2)
const twinningAccess = 2

const environmentalTestingRule = cardRule('environmental_testing', function* ({ g }: { g: Game }): Flow {
  g.gain(R, 9)
}, child => child.trash)
function* environmentalTesting(g: Game, p: Piece): Flow {
  return yield* environmentalTestingRule.resolve({ g }, g.trash(p))
}

const nukaDraw = drawCards(R, 3), nukaCost = 1

const pudlatTypes = ['virus', 'weapon']
const pudlatLimit = 2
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

const fireDamage = 1
const fireCost = combinedCost(trashSelf.cost, msg('{0} core damage', fireDamage))
const fireRemote = (s: Site) => remote(s.id)

export const resourceCards: Record<string, Definition> = {
  avgustina_ivanovskaya: firstVirus('Sabotage', function* (g) {
    yield* sabotage(g, 1)
  }),
  light_the_fire: {
    abilities: ability(
      {
        cost: fireCost, effect: msg('Run a remote'), cue: 'run',
        detail: msg('Root cards lose abilities · Trash them on success'),
      },
      deliberateRun(fireRemote, { additionalCost: fireCost },
        (g, p) => lightTheFireRule.resolve({ cost: 'trash', g, p }, trashSelf.pay(g, p))),
      1,
      needRemote,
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
      const needed = Math.ceil(runnerTiming.damageShortfall(g) / lunch.amount)
      return needed && needed <= g.rig.filter(p =>
        p.faceup && !p.marks.muted && p.id === source.id).length ? needed : 0
    },
    smartStop: ctx => ctx.option.abilityMode === 'remove-tag'
      ? runnerTiming.tagRemoval(ctx) : runnerTiming.emergencyCredits(ctx),
    onSmartPass: runnerTiming.passTagRemoval,

    abilities: both(
      trashMode('gain', { ...lunch.terms, cue: 'credits' },
        ({ ability, g }, payment) => noFreeLunchRule.resolve({ ability, g }, payment)),
      trashMode('remove-tag', removeTag.terms,
        (state, payment) => noFreeLunchRule.resolve(state, payment), 0, needTag),
    ),
  },
  daeg_first_net_cat: { on: { score: charge, steal: charge } },
  environmental_testing: {
    runnerPayoff: { credits: true },
    when: { install: installTarget, powerAdded: (g, p, t) => t === p && power(p) >= 4 },
    // Only the fourth counter opens the self-trash and payout window.
    on: {
      install: orderAs((_g, p) => power(p) < 3 ? 'fixed' : undefined, placePower),
      powerAdded: environmentalTesting,
    },
  },
  stoneship_chart_room: {
    runnerPayoff: { draw: true },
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
      trashMode('draw', chartRoomDraw.terms,
        ({ ability, g }, payment) => stoneshipChartRoomRule.resolve({ ability, g }, payment)),
      trashMode('charge', { effect: msg('Charge an installed card'), cue: 'charge' },
        (state, payment) => stoneshipChartRoomRule.resolve(state, payment), 0, g => g.rig.some(q => power(q) > 0) ? undefined : msg('Requires an installed card with a power counter.')),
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
      ...labeled(msg('{0} · 1 net damage instead.', cardAlias('Bankhar'))),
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
    hosts: { side: 'runner', installed: false, distinct: true, limit: pudlatLimit,
      accepts: c => pudlatTypes.some(type => c.subtypes.includes(type)) },
    install: function* (g, p) {
      return yield* findPudlatCard(g, p, [])
    },
    ...onStart(takeHostedCard),
  },
  info_bounty: {
    runnerPayoff: { credits: true },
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
    ai: { clickDraw: nukaDraw.amount },
    install: loaded(2, 'power'),
    abilities: ability(
      { ...nukaDraw.terms, cost: L.counter(nukaCost, 'power'), detail: msg('Trashed after the last power counter') },
      function* (g, p) {
        spendPower(g, p, nukaCost, { draw: nukaDraw.amount })
        return yield* drNukaVrolyckRule.resolve({ g }, !power(p) ? g.trash(p) : resolved())
      },
      1,
      (_g, p) => needCounter(p, 'power', nukaCost),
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
      return yield* lightTheFireRule.resolve({ cost: 'damage', g, p }, g.damage(fireDamage, 'core', p, true))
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
      ...labeled(msg((['Keep counters', 'Spend 1 · +1 access', 'Spend 2 · +2 accesses'] as const)[o.mode])),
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
  if (state.ability === 'gain') lunch.apply(state.g)
  else yield* removeTag.apply(state.g, state.p)
}, child => child.trash)

type StoneshipChartRoomProgress =
  | { g: Game; ability: 'draw' }
  | CardContext & { ability: 'charge' }
const stoneshipChartRoomRule = cardRule('stoneship_chart_room', function* (state: StoneshipChartRoomProgress): Flow {
  if (state.ability === 'draw') yield* chartRoomDraw.apply(state.g)
  else yield* chargeOne(state.g, state.p)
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
  yield* nukaDraw.apply(g)
}, child => child.trash)

const backstitchingRule = cardRule('backstitching', function* ({ g, p }: CardContext): Flow {
    bypass(g, p)
  }, child => child.trash)

const lightTheFireRunChoice = ask({ card: 'light_the_fire', choose: 'remote-to-run' },
  ({ g }: CardContext) => chooseRunServer(g, g.servers.filter(fireRemote), msg('Run a remote')),
  function* ({ g, p }, site): Flow {
    if (site) yield* g.makeRun(site.id, p, { flags: { blankRoot: 1, useSource: 1 } })
  })

function* findPudlatCard(g: Game, p: Piece, found: Piece[]): Flow {
  return yield* hostPudlatCardsTarget({ g, p, found })
}

const hostPudlatCardsTarget = ask({ card: 'asmund_pudlat', choose: 'virus-or-weapon-to-host' },
  ({ g, p, found }: { g: Game; p: Piece; found: Piece[] }) => {
    const options = g.runner.deck.filter(t => pudlatTypes.some(type => g.subtype(t, type)) && !found.some(o => o.id === t.id))
    return g.pick(R, msg('Host a virus or weapon on {0}?', cardName(p)), options, true, undefined, {
      purpose: 'host',
      declineLabel: found.length ? 'Keep 1' : 'Host none',
      hint: found.length ? msg('Already chosen · {0}', cardName(found[0])) : msg('Choose up to 2 different titles. You can take 1 into your grip each turn.'),
    })
  },
  function* ({ g, p, found }, selected?: Piece): Flow {
    if (selected) {
      found.push(selected)
      if (found.length < pudlatLimit) return yield* findPudlatCard(g, p, found)
    }
    for (const q of found) g.move(q, 'other')
    g.shuffle(R)
    for (const q of found) g.host(p, q)
  })
