import { setDerezzed } from '../../pieces.ts'
import { publishRez } from '../../effects.ts'
import { namedSub } from '../../encounterSubs.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { runChoice, turnChoice } from '../../persistentChoices.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { publicCard } from '../../projection.ts'
import { addCounters } from '../shared/counters.ts'
import {
  adv,
  advanceable,
  attacked,
  click,
  core,
  counter,
  defenses,
  eSubs,
  eligible,
  end,
  gain,
  gainThen,
  is,
  loss,
  mayDraw,
  net,
  selfTrash,
  spendOr,
  changeRunStrength,
  tag,
  trashProgram,
  trashHandFor,
  when,
} from '../shared/ice.ts'

const anemoneHit = { net: 2, trashHQ: 1 }
const envelopmentTrash = namedSub(['envelopment', 'trash-self'], { ...labeled(msg('Trash this ice.')), effect: selfTrash })

const harmonic = (g: Game) => defenses(g).filter((q) => q.rezzed && g.subtype(q, 'harmonic'))
const bioroidLock = {
  subtype: 'bioroid', label: msg('Bioroid'),
  effect: msg('The Runner can’t use paid abilities printed on bioroid ice this turn.'),
}

export const iceCards: Record<string, Definition> = {
  echo: {
    previewSubs: [end],
    printedSubs: [],

    on: {
      rez: orderAs((_g, _p, t) => is(t, 'harmonic') ? 'fixed' : 'inert', function* (g, p, t) {
        if (is(t, 'harmonic')) addCounters(g, p, 'power')
      }),
    },
    subs: (g, p) => eSubs(p.counters.power ?? 0),
  },
  hakarl_1_0: {
    ai: { rezLockClicks: bioroidLock.subtype },
    iceBreakCost: -1,
    iceAbilityLock: bioroidLock,
    rez: when(attacked, function* (g, p) {
      return yield* hakarlDerezTarget({ g, p })
    }),
    subs: [core(), end],
  },
  wave: {
    rez: when(attacked, function* (g, p) {
      return yield* waveChooseCardConfirm({ g, p })
    }),
    subs: [
      risk({ credit: true }, function* (g) {
        g.gain('corp', harmonic(g).length)
      }),
    ],
  },
  anemone: {
    ai: { rezDamage: anemoneHit },
    trashHQ: net(anemoneHit.net),
    rez: when(attacked, risk({ damage: anemoneHit.net }, trashHandFor('anemone', msg('Trash a card from HQ to do 2 net damage')))),
    subs: [net(1)],
  },
  bathynomus: { strength: (g, p) => (p.server === 'archives' ? 3 : 0), subs: [net(3)] },
  ivik: {
    ai: { discountPerIce: { subtype: 'code gate' } },
    cost: (g) => -defenses(g).filter((t) => t.rezzed && g.subtype(t, 'code gate')).length,
    subs: [net(2), end],
  },
  mestnichestvo: {
    ai: { optional: { kind: 'drain', amount: 3 } },
    advanceable: true,
    encounter: function* (g, p) {
      if (adv(p)) return yield* removeAdvancementConfirm({ g, p })
    },
    subs: [loss(3), end],
  },
  vasilisa: {
    encounter: function* (g, p) {
      if (g.money('corp') < 1) return
      return yield* vasilisaPayTarget({ g, p })
    },
    subs: [tag()],
  },
  envelopment: {
    previewSubs: [end, end, end, end, selfTrash],
    printedSubs: () => [envelopmentTrash],

    rez: orderAs('fixed', function* (g, p) {
      g.loadCounters(p, 'power', 4, 'rez')
    }),
    on: {
      turnStart: orderAs(g => g.active === 'corp' ? 'fixed' : 'inert', function* (g, p) {
        if (g.active === 'corp') addCounters(g, p, 'power', -1)
      }),
    },
    subs: (g, p) => [...eSubs(p.counters.power ?? 0), envelopmentTrash],
  },
  maskirovka: { subs: [gain(2), end] },
  stavka: {
    rez: function* (g, p) {
      return yield* stavkaTrashCardTarget({ g, p })
    },
    subs: [trashProgram, trashProgram],
  },
  bloop: {
    ai: { derezToRez: 'harmonic' },
    rezRestriction: (g, p, discount) => discount === Infinity || harmonic(g).length ? undefined : msg('Requires another rezzed harmonic ice.'),
    additionalRezCost: function* (g, p) {
      return yield* bloopDerezCostTarget({ g, p })
    },
    subs: [core(), trashProgram, trashProgram],
  },
  pulse: {
    demandsRunnerClicks: () => true,
    rez: when(attacked, click),
    subs: [
      risk({ credit: true }, function* (g, p) {
        yield* loss(harmonic(g).length)(g, p)
      }),
      spendOr('pulse', 'end'),
    ],
  },
  hafrun: {
    trashHQ: function* (g, p) {
      return yield* hafrunBlockProgramTarget({ g, p })
    },
    rez: when(attacked, trashHandFor('hafrun', msg('Trash a card to disable a breaker during this run'))),
    subs: [end],
  },
  vampyronassa: {
    subs: [
      loss(2),
      gain(2),
      net(2),
      function* (g, p) {
        return yield* vampyronassaDrawChoice({ g, p })
      },
    ],
  },
  klevetnik: {
    rez: when(attacked, function* (g, p) {
      return yield* klevetnikMuteTarget({ g, p })
    }),
    subs: [end],
  },
  unsmiling_tsarevna: {
    ai: { optionalDraw: 2 },
    rez: when(attacked, function* (g, p) {
      return yield* tsarevnaRestrictBreaksConfirm({ g, p })
    }),
    subs: [tag(), net(2), mayDraw(2)],
  },
  anvil: {
    encounter: function* (g, p) {
      return yield* anvilTrashCostTarget({ g, p })
    },
    subs: [
      gainThen(1, loss(1)),
      risk({ trash: true }, function* (g, p) {
        return yield* anvilTrashTargetTarget({ g, p })
      }),
    ],
  },
}

const hakarlDerezTarget = ask({ card: 'hakarl_1_0', choose: 'card-to-derez-for-bioroid-lock' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Derez a card to prevent bioroid click breaks'),
    g.installed('corp').filter((t) => t !== p && t.rezzed),
    true,
    p,
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      setDerezzed(g, q, 'corp')
      const blocked = g.blockedIceSubtypes ??= new Set()
      blocked.add(bioroidLock.subtype)
      turnChoice(g, p, { rule: 'bioroidLock' })
      g.logBoard({ kind: 'derez', uid: q.uid }, L.corp(L.text('Corp derezzes {card}', { card: L.card(q) }), L.card(p), bioroidLock.effect))
      yield* g.emit('derez', q)
    }
  })

const waveChooseCardConfirm = ask({ card: 'wave', choose: 'search-rd-for-ice' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Search R&D for ice?'), p),
  function* ({ g, p }, answer): Flow {
    if (!answer) return
    return yield* waveRevealTarget({ g, p })
  })

const vasilisaPayTarget = ask({ card: 'vasilisa', choose: 'card-to-advance' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Pay {0} credit to place an advancement counter', 1),
    g.installed('corp').filter(advanceable),
    true,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* vasilisaRule.resolve({ g, p, target: q }, g.fund('corp', 1))
  })

const stavkaTrashCardTarget = ask({ card: 'stavka', choose: 'card-to-trash-for-strength' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Trash another installed card for +5 strength this run'),
    g.installed('corp').filter((t) => t !== p),
    true,
    p,
    { purpose: 'trash' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* stavkaRule.resolve({ g, p }, g.trash(q))
  })

const bloopDerezCostTarget = ask({ card: 'bloop', choose: 'harmonic-ice-to-derez' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Derez another harmonic ice'), harmonic(g), false, p),
  function* (_, q): Flow<{ kind: 'derez'; card: Piece; }> {
    return publishRez({ kind: 'derez', card: q! })
  })

const hafrunBlockProgramTarget = ask({ card: 'hafrun', choose: 'card-to-prevent-from-breaking' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Prevent this card from breaking subroutines'),
    g.installed('runner'),
    false,
    p,
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      g.run!.flags['noBreak' + q.uid] = 1
      runChoice(g, p, { card: q, rule: 'breakLock' })
      const target = publicCard(q) ? L.card(q) : L.msg('A facedown card')
      g.log(L.source(p, target, L.msg('Can’t break subroutines this run')))
    }
  })

const vampyronassaDrawChoice = ask({ card: 'vampyronassa', choose: 'cards-to-draw' },
  ({ g, p }: CardContext) => g.choose(
    'corp',
    msg('How many cards?'),
    [
      { value: 'none', mode: 0, ...labeled(msg('None')) },
      { value: 'draw-1', mode: 1, ...labeled(msg('Draw 1')) },
      { value: 'draw-2', mode: 2, ...labeled(msg('Draw 2')) },
    ],
    p,
    'draw',
  ),
  function* ({ g }, n): Flow {
    if (n) yield* g.draw('corp', n)
  })

const klevetnikMuteTarget = ask({ card: 'klevetnik', choose: 'resource-to-blank' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Give the Runner 2 credits to blank a resource'),
    eligible(g, 'resource'),
    true,
    p,
  ),
  function* ({ g, p }, t): Flow {
    if (t) {
      g.gain('runner', 2)
      t.marks.muted = g.serial + (g.active === 'runner' ? 1 : 2)
      turnChoice(g, p, {
        card: t, rule: 'mute', turn: g.turn + 1,
      }, t.marks.muted)
      g.log(L.line(t.owner, 'other', L.text('{card} loses its abilities until the end of the next Corp turn',
        { card: L.card(t) }), L.card(p)))
    }
  })

const tsarevnaRestrictBreaksConfirm = ask({ card: 'unsmiling_tsarevna', choose: 'pay-runner-to-restrict-breaks' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Give the Runner 2 credits to limit them to breaking 1 printed subroutine per encounter this run?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      g.gain('runner', 2)
      g.run!.flags['printedLimit:' + p.uid] = 1
      g.log(L.source(p, L.text('Runner can break only {n} printed subroutine per encounter this run', { n: 1 })))
    }
  })

const anvilTrashCostTarget = ask({ card: 'anvil', choose: 'card-to-trash-for-protection' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Trash another installed card to protect {0}’s printed subroutines this encounter', cardName(p)),
    g.installed('corp').filter((t) => t !== p),
    true,
    p,
    { purpose: 'trash' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* anvilRule.resolve({ g, p }, g.trash(q))
  })

const anvilTrashTargetTarget = ask({ card: 'anvil', choose: 'runner-card-to-trash' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash one installed card'), g.installed('runner'), false, p, { purpose: 'trash' }),
  function* ({ g }, q): Flow {
    if (q) yield* g.trashMany([q], 'runner')
  })

const waveRevealTarget = ask({ card: 'wave', choose: 'ice-to-reveal' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Reveal ice and add it to HQ'),
    g.corp.deck.filter((t) => is(t, 'ice')),
    true,
    p,
  ),
  function* ({ g }, q): Flow {
    if (q) {
      g.revealCards('corp', [q])
      g.move(q, 'hand')
    }
    g.shuffle('corp')
  })

const vasilisaRule = cardRule('vasilisa', function* ({ g, p, target }: { g: Game; p: Piece; target: Piece }): Flow {
  g.placeAdvancement(target, 1, p)
}, child => child.pays('corp', undefined, 1))

const stavkaRule = cardRule('stavka', function* ({ g, p }: CardContext): Flow {
    changeRunStrength(g, p, p, 5)
    if (duringRun(g)) g.log(L.line('corp', 'ice', L.text('{card} gains {n} strength this run', { card: L.card(p), n: 5 })))
  }, { owns: child => child.trash })

const anvilRule = cardRule('anvil', function* ({ g, p }: CardContext): Flow {
    g.run!.boosts['printedLimit:' + p.uid] = 0
    g.log(L.source(p, L.msg('Runner can’t break printed subroutines this encounter')))
  }, child => child.trash)

const removeAdvancementConfirm = ask({ card: 'mestnichestvo', choose: 'spend-advancement-to-drain-credits' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Remove 1 advancement to drain 3 credits?'), p, 'optional'),
  function* ({ g, p }, accepted): Flow {
    if (!accepted) return
    counter(p, 'advancement', -1)
    g.logBoard({ kind: 'counter', uid: p.uid, counter: 'advancement', amount: -1 }, L.corp(L.text('Corp removes {counter}', { counter: L.counter(1, 'advancement') }), L.card(p)))
    yield* loss(3)(g, p)
  })
