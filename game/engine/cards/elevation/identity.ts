import { unusedMemory } from '../../memory.ts'
import { needRun } from '../../activated.ts'
import { needRemovableTag } from '../../requirements.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardAlias, cardName, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  canAdvance,
  identityAbility,
  first,
  flip,
  increase,
  install,
  look,
  own,
  stamp,
  topInstall,
  trigger,
  type,
} from '../shared/characters.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { needTag, placePower } from '../shared/events.ts'

const trashToStop = 'bioroid'
const bioroids = (g: Game) =>
  g.installed(C).filter((t) => t.rezzed && type(t, trashToStop) && t.server === g.run?.server)

const gainPower = orderAs('fixed', placePower)

const cloneFilter = { look: 3, keep: 2 }
const discardInstall = ['hardware', 'program']

function untaianOrder(g: Game) {
  if (g.corp.hand.length > 3 || !g.corp.credits || !g.installed(C).some(t => !t.rezzed)) return 'unavailable'
  return 'assignment'
}

const canFlipDewi = (g: Game, back: number) =>
  back ? unusedMemory(g) > 0 : unusedMemory(g) === 0

const auCoFilter = publicQuestion({ card: 'au_co_the_gold_standard_in_clones', choose: 'spend-power-to-look-at-rd' }, {
  optionalWhen: (_g, p) => p.counters.power >= 2,
  offer: ({ g, p }) => g.yes(C, msg('Spend 2 power to look at the top 3 cards of R&D?'), p, 'draw'),
  resolve: function* ({ g, p }, answer): Flow {
    if (answer) {
      increase(p, 'power', -2)
      g.logBoard({ kind: 'counter', uid: p.uid, counter: 'power', amount: -2 }, L.corp(L.text('Corp spends {counter} to look at {server}', { counter: L.counter(2, 'power'), server: L.msg('R&D') }), L.card(p)))
      const top = g.corp.deck.slice(0, cloneFilter.look)
      look(g, p, top, { publicCount: true })
      return yield* auCoTrashCardTarget({ g, p })
    }
  },
})

export const identityCards: Record<string, Definition> = {
  ryo_phoenix_ono_out_of_the_ashes: {
    runnerPayoff: { credits: true },
    ...first(
      'Credit and HQ trash',
      'success',
      function* (g, p) {
        g.gain(R, 1)
        return yield* ryoTrashCardTarget({ g, p })
      },
      (g) => !!g.run!.flags.resolved,
    ),
  },
  topan_ormas_leader: {
    when: { install: (_g, _p, t) => !!t?.marks.topan },
    on: {
      install: function* (g, p) {
        yield* g.damage(1, 'meat', p)
      },
    },
    ...identityAbility(
      'topan_ormas_leader',
      { caption: 'Install · suffer 1 meat', clickCost: 1, oncePerTurn: true },
      msg('Install · save 2 credits, suffer 1 meat damage'),
      function* (g, p) {
        return yield* topanInstallTarget({ g, p })
      },
      g => g.runner.hand.some(t => g.canInstall(t, 2)) ? undefined : msg('No card can be installed now'),
    ),
  },
  barry_baz_wong_tri_maf_veteran: trigger(
    'rez',
    optionalWhen(g => !!g.runner.hand.length, install('barry_baz_wong_tri_maf_veteran', (g, c) => type(c, 'resource') || type(c, 'hardware'))),
    (g, p, t) => type(t, 'ice'),
  ),
  muslihat_multifarious_marketeer: {
    readsStackAtTurnStart: () => true,
    ...trigger('turnStart', orderAs(g => g.runner.deck.length ? 'soloChoice' : 'noTargets', function* (g, p) {
      const q = g.runner.deck[0]
      if (!q) return
      look(g, p, [q], { publicCount: true })
      if (type(q, 'icebreaker') || (type(q, 'run') && type(q, 'event')))
        return yield* muslihatRevealConfirm({ g, q })
    })),
  },
  dewi_subrotoputri_pedagogical_dhalang: {
    runnerPayoff: { draw: true, credits: true },
    ...trigger('success', orderAs(
      (g, p) => canFlipDewi(g, p.marks.face) ? undefined : 'noTargets',
      function* (g, p) {
        const back = p.marks.face
        if (canFlipDewi(g, back))
          return yield* dewiFlipConfirm({ g, p })
      },
    )),
  },
  magdalene_keino_chemutai_cryptarchitect: {
    ai: { discardInstall },
    ...trigger('discard', function* (g, p) {
      return yield* magdaleneInstallTarget({ g, p })
    }),
  },
  leo_construction_labor_solutions: {
    ai: { trashToStop },
    smartStop: corpTiming.endRunWindow,

    ...identityAbility(
      'leo_construction_labor_solutions',
      { caption: 'Trash bioroid · end run', clickCost: 0, oncePerTurn: true },
      { effect: msg('End the run'), cost: msg('Trash 1 rezzed bioroid card in the root of or protecting the attacked server') },
      function* (g, p) {
        return yield* leoTrashBioroidTarget({ g, p })
      },
      g => needRun(g) ?? (bioroids(g).length ? undefined : msg('No rezzed bioroid at the attacked server.')),
    ),
  },
  poetri_luxury_brands_all_the_rage: {
    ai: { rdTop: 'look' },
    on: {
      score: optionalWhen(g => !!g.corp.deck.length, topInstall(false)),
      steal: optionalWhen(g => !!g.corp.hand.length, install('poetri_luxury_brands_all_the_rage', (g, t) => !type(t, 'agenda'))),
    },
  },
  au_co_the_gold_standard_in_clones: {
    ai: { optionalStartFilter: cloneFilter },
    oncePerTrash: true,
    when: {
      damage: (g) => !!g.flags.damageByCorp,
      trash: (g, p, t) => t?.owner === C && !!t.marks.fromHand && !!t.marks.byCorp,
      turnStart: own,
    },
    on: {
      damage: gainPower,
      trash: gainPower,
      turnStart: auCoFilter,
    },
  },
  pt_untaian_lifes_building_blocks: trigger('turnEnd', orderAs(untaianOrder, function* (g, p) {
    if (g.corp.hand.length > 3 || !g.corp.credits) return
    return yield* untaianPayTarget({ g, p })
  })),
  nebula_talent_management_making_stars: {
    turnLimits: [turnLimit('Operation click', g => g.flags['played:operation'], (_g, p) => p.marks.face)],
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
      played: orderAs('fixed', function* (g, p) {
        g.changeClicks('corp', 1, p)
      }),
      success: function* (g, p) {
        flip(g, p)
      },
    },
  },
  synapse_global_faster_than_thought: {
    turnLimits: [turnLimit('Free install', g => g.flags.removedTags)],
    ...trigger(
      'removeTag',
      optionalWhen(g => !!g.corp.hand.length, function* (g, p) {
        return yield* synapseInstallTarget({ g, p })
      }),
      (g) => g.flags.removedTags === 1,
    ),
    ...identityAbility(
      'synapse_global_faster_than_thought',
      { caption: 'Remove 1 tag · +2₡', clickCost: 1 },
      { effect: msg('Gain {0}₡', 2), creditGain: true, cost: msg('Remove 1 tag') },
      function* (g, p) {
        return yield* synapseGlobalFasterThanThoughtRule.resolve({ g }, g.removeTags(1, p))
      },
      g => g.cardPoolVersion >= 6 ? needRemovableTag(g) : needTag(g),
    ),
  },
  bangun_when_disaster_strikes: {
    when: {
      install: (g, p, t) => type(t, 'agenda'),
      access: (g, p, t) => t?.zone === 'installed' && t.faceup && type(t, 'agenda'),
    },
    on: {
      install: function* (g, p, t) {
        if (t) return yield* bangunFaceupConfirm({ g, t })
      },
      access: function* (g, p) {
        return yield* bangunWhenDisasterStrikesRule.resolve({ g }, g.damage(2, 'meat', p))
      },
    },
  },
  the_zwicky_group_invisible_hands: {
    ai: { optionalDraw: 1, drawsOnIncome: true },
    couldReact: { agendaOpCredit: g => !g.flags.agendaOpCredit },
    ...trigger(
      'agendaOpCredit',
      function* (g, p) {
        stamp(g, p)
        return yield* zwickyDrawConfirm({ g, p })
      },
      g => g.flags.agendaOpCredit === 1,
      turnLimit('Bonus draw', g => g.flags.agendaOpCredit),
    ),
  },
}

const ryoTrashCardTarget = ask({ card: 'ryo_phoenix_ono_out_of_the_ashes', choose: 'hq-card-to-trash' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash from HQ'), g.corp.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow {
    if (t) yield* g.trashMany([t], C)
  })

const topanInstallTarget = ask({ card: 'topan_ormas_leader', choose: 'discounted-install' },
  ({ g, p }: CardContext) => g.pick(
    R,
    msg('Install with a discount of 2'),
    g.runner.hand.filter((t) => g.canInstall(t, 2)),
    false,
    p,
    { installDiscount: 2 },
  ),
  function* ({ g }, answer): Flow {
    const c = answer!
    c.marks.topan = 1
    return yield* topanOrmasLeaderRule.resolve({ c }, g.install(c, undefined, 2))
  })

const magdaleneInstallTarget = ask({ card: 'magdalene_keino_chemutai_cryptarchitect', choose: 'install-discarded-card' },
  ({ g, p }: CardContext) => {
    const list = g.runner.discard.filter((c) => c.marks.discarded === g.serial && discardInstall.includes(c.card.type) && g.canInstall(c))
    return g.pick(R, msg('Install a discarded card?'), list, true, p, { installDiscount: 0 })
  },
  function* ({ g }, q): Flow {
    if (q) yield* g.install(q)
  })

const leoTrashBioroidTarget = ask({ card: 'leo_construction_labor_solutions', choose: 'bioroid-to-trash' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose a bioroid to trash'), bioroids(g), false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow {
    if (t) return yield* leoConstructionLaborSolutionsRule.resolve({ g }, g.trash(t))
  })

const untaianPayTarget = ask({ card: 'pt_untaian_lifes_building_blocks', choose: 'pay-to-advance' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Pay 1 to place an advancement?'),
    g.installed(C).filter((c) => !c.rezzed && canAdvance(c)),
    true,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, t): Flow {
    if (t) return yield* ptUntaianLifesBuildingBlocksRule.resolve({ g, p, target: t }, g.fund(C, 1))
  })

const synapseInstallTarget = ask({ card: 'synapse_global_faster_than_thought', choose: 'reveal-and-install-from-hq' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Reveal and install from HQ for free?'),
    g.corp.hand.filter((t) => g.canInstall(t, Infinity)),
    true,
    p,
    { installDiscount: Infinity },
  ),
  function* ({ g }, c): Flow {
    if (c) {
      g.revealCards('corp', [c])
      yield* g.installRevealed(c, undefined, Infinity)
    }
  })

const synapseGlobalFasterThanThoughtRule = cardRule('synapse_global_faster_than_thought', function* ({ g }: { g: Game }): Flow {
  g.gain('corp', 2)
}, { owns: child => child.event === 'removeTag' })

const bangunWhenDisasterStrikesRule = cardRule('bangun_when_disaster_strikes', function* ({ g }: { g: Game }): Flow {
  yield* g.tag(1)
}, { owns: child => child.damage })

const zwickyDrawConfirm = ask({ card: 'the_zwicky_group_invisible_hands', choose: 'draw' },
  ({ g, p }: CardContext) => g.yes(C, msg('Draw {0} card?', 1), p, 'draw'),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.draw(C, 1)
  })

const topanOrmasLeaderRule = cardRule('topan_ormas_leader', function* ({ c }: { c: Piece }): Flow {
    delete c.marks.topan
  }, { owns: child => child.install })

const leoConstructionLaborSolutionsRule = cardRule('leo_construction_labor_solutions', function* ({ g }: { g: Game }): Flow {
  g.endRun()
}, child => child.trash)

const auCoTrashCardTarget = ask({ card: 'au_co_the_gold_standard_in_clones', choose: 'rd-card-to-trash' },
  ({ g, p }: CardContext) => {
    const top = g.corp.deck.slice(0, cloneFilter.look)
    return g.pick(C, msg('Trash 1 and add the rest to HQ'), top, false, p, { purpose: 'trash', fromTop: top })
  },
  function* ({ g }, t): Flow {
    const top = g.corp.deck.slice(0, cloneFilter.look)
    if (t) {
      g.log(L.corp(L.text('Corp trashes card {n} from the top of {server}', { n: top.indexOf(t) + 1, server: L.msg('R&D') })))
      return yield* auCoTheGoldStandardInClonesRule.resolve({ g, cards: top.filter(c => c !== t) }, g.trash(t))
    }
    for (const c of top) g.move(c, 'hand')
  })

const ptUntaianLifesBuildingBlocksRule = cardRule('pt_untaian_lifes_building_blocks', function* ({ g, p, target }: { g: Game; p: Piece; target: Piece }): Flow {
  g.placeAdvancement(target, 1, p)
}, child => child.pays('corp', undefined, 1))

const muslihatRevealConfirm = ask({ card: 'muslihat_multifarious_marketeer', choose: 'reveal-and-add-to-grip' },
  ({ g, q }: { g: Game; q: Piece }) => g.yes(R, msg('Reveal {0} and add it to your grip?', cardName(q)), q),
  function* ({ g, q }, reveal): Flow {
    if (!reveal) return
    g.revealCards(R, [q], { capitalized: true })
    g.move(q, 'hand')
  })

const dewiFlipConfirm = ask({ card: 'dewi_subrotoputri_pedagogical_dhalang', choose: 'flip-identity' },
  ({ g, p }: CardContext) => g.yes(R, p.marks.face ? msg('Flip {0} and draw a card?', cardAlias('Dewi')) : msg('Flip {0} and gain a credit?', cardAlias('Dewi')), p),
  function* ({ g, p }, accepted): Flow {
    if (!accepted) return
    const draw = p.marks.face
    flip(g, p)
    if (draw) yield* g.draw(R, 1)
    else g.gain(R, 1)
  })

const bangunFaceupConfirm = ask({ card: 'bangun_when_disaster_strikes', choose: 'install-faceup' },
  ({ g, t }: { g: Game; t: Piece }) => g.yes(C, msg('Install {0} faceup?', cardName(t)), t),
  function* ({ g, t }, faceup): Flow {
    if (!faceup) return
    t.faceup = true
    g.disclose()
    g.logBoard({ kind: 'flip', uid: t.uid }, L.event(L.msg('Faceup'), L.card(t)))
  })

const auCoTheGoldStandardInClonesRule = cardRule('au_co_the_gold_standard_in_clones', function* ({ g, cards }: { g: Game; cards: Piece[] }): Flow {
    for (const c of cards) g.move(c, 'hand')
  }, child => child.trash)
