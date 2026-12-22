import { rebootCorpSpecial } from './corpSpecial.ts'
import { rebootCorpAgendas } from './corpAgendas.ts'
import { rebootCorpOps } from './corpOps.ts'
import type { CardContext, Definition, Game, Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { accessOrigin } from '../../pieces.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { isTagged } from '../../requirements.ts'
import { atStart } from '../shared/assets.ts'
import { flip } from '../shared/characters.ts'
import { canInstallFromDiscard } from '../shared/events.ts'
import { gain, mayDraw, net, payEnd, tag } from '../shared/ice.ts'
import { rebootCorpIce } from './corpIce.ts'

const echo = cardRule('reboot_echo_memvaults_reality_reimagined',
  function* ({ g, p }: CardContext) { flip(g, p) }, child => child.damage)

const thistle = optionalQuestion({ card: 'reboot_thistle', choose: 'install' }, {
  ready: canInstallFromDiscard,
  offer: ({ g, p }) => g.yes('corp', msg('Install'), p, 'optional'),
  resolve: function* ({ g, p }, yes) {
    if (yes) return yield* g.installRevealed(p)
  },
})
const kampala = ask({ card: 'reboot_kampala_city_grid', choose: 'return' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Add to HQ'), p, 'optional'),
  function* ({ g, p }, yes) {
    if (!yes || p.zone !== 'discard') return
    if (!p.faceup) g.revealCards('corp', [p])
    g.move(p, 'hand')
  })

const recycling = cardRule('reboot_recycling_plant', function* ({ g, p }: CardContext) {
  g.gain('corp', 1, p)
  return yield* g.draw('corp', 1)
}, child => child.trash)
const recycle = ask({ card: 'reboot_recycling_plant', choose: 'trash' },
  ({ g, p }: CardContext) => g.pick('corp', joinMessages([msg('Trash'), msg('Gain {0}₡', 1), msg('Draw')]),
    g.corp.hand, true, p, { purpose: 'trash' }),
  function* (d, t) { if (t) return yield* recycling.resolve(d, d.g.trashAsCost(t)) })

const kaede = cardRule('reboot_kaede_ueno', ({ g, p }: CardContext) => gain(2)(g, p), child => child.uninstall)
const unrezzedRoot = (g: Game, p: Piece) =>
  g.installed('corp').filter(t => t.server === p.server && !t.rezzed && !t.host && t.card.type !== 'ice')
const sisters = ask({ card: 'reboot_the_sisters', choose: 'root' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Top of R&D'), unrezzedRoot(g, p), true, p),
  function* ({ g }, t) { if (t) return yield* g.uninstall(t, 'deck') })

const flood = ask({ card: 'reboot_flood_the_zone', choose: 'reveal' },
  ({ g, p }: CardContext) => g.yes('corp', { prompt: cardName(p), yes: msg('Reveal') }, p, 'optional'),
  function* ({ g, p }, yes) {
    if (!yes) return
    g.revealCards('corp', [p])
    p.marks.revealedFlood = 1
  })
const floodDraw = cardRule('reboot_flood_the_zone', ({ g }: CardContext) => g.draw('corp', 1),
  child => child.event === 'agendaOpCredit')

const draw = mayDraw()
export const rebootCorp: Record<string, Definition> = {
  ...rebootCorpIce, ...rebootCorpOps, ...rebootCorpAgendas, ...rebootCorpSpecial,
  reboot_echo_memvaults_reality_reimagined: {
    ai: { coreThenProtect: 2 },
    reverseIdentity: { link: 0, subtypes: ['division', 'digital'] },
    when: { turnEnd: (g, p) => g.active === 'runner' && !p.marks.face },
    on: { turnEnd: (g, p) => echo.resolve({ g, p }, g.damage(2, 'core', p, false, false)) },
    mod: { cannotFlatline: (_g, p) => p.marks.face || 0 },
  },
  reboot_sizzler_igniting_the_discourse: {
    ai: { distinctScoreReward: true },
    when: { score: (g, _p, t) => !!t && !g.corp.scored.some(q => q !== t && q.card.title === t.card.title) },
    on: { score: function* (g, p) { g.gain('corp', 1, p); g.removeBadPublicity(1, p) } },
  },
  reboot_gandiva_therapeutics_tailored_security: {
    ai: { slowScorePoints: 2 },
    mod: {
      advancement: (g, _p, t) => t?.card.points === 2 && !g.subtype(t, 'initiative') ? -1 : 0,
      blockFastScore: (_g, _p, t) => +(t?.card.points === 2),
    },
  },
  reboot_thistle: {
    ai: { startIncome: { credits: 1 }, installedTrashNet: 1 },
    discardTriggers: ['score'],
    when: {
      turnStart: g => g.active === 'corp',
      selfTrash: (_g, p) => !!p.marks.runnerTrash && !!p.marks.fromInstalled,
      score: (_g, p) => p.zone === 'discard',
    },
    on: { turnStart: gain(1), score: thistle },
    trash: net(1),
  },
  reboot_kampala_city_grid: {
    ai: { serverTax: { credits: 4 } },
    discardTriggers: ['turnStart'],
    runCost: (_g, p, server) => server === p.server ? 4 : 0,
    when: {
      runStart: (g, p) => p.server === g.run?.server,
      turnStart: (g, p) => g.active === 'corp' && p.zone === 'discard' && isTagged(g),
    },
    on: { runStart: (g, p) => g.trash(p), turnStart: (g, p) => kampala({ g, p }) },
  },
  reboot_nootropics_campaign: { ai: { startIncome: { credits: 1, largerHQ: true, drawAtSurplus: 3 } }, ...atStart(function* (g, p) {
    const surplus = g.corp.hand.length - g.runner.hand.length
    if (surplus > 0) g.gain('corp', 1, p)
    if (surplus >= 3) return yield* draw(g, p)
  }) },
  reboot_recycling_plant: { ...atStart((g, p) => recycle({ g, p })), ai: { cycleHand: true } },
  reboot_cdo_portfolio: { ai: { startIncome: { credits: 1, stored: true, drawWhenEmpty: true } }, ...atStart(function* (g, p) {
    if (p.counters.credit) g.withdraw(p, 1, 'poolFirst')
    else {
      g.store(p, 1)
      return yield* draw(g, p)
    }
  }) },
  reboot_engagement_metrics: {
    ai: { startPayout: 2 },
    rez: function* (g, p) { g.store(p, 8, 'rez') },
    when: {
      turnStart: (g, p) => g.active === 'corp' && !p.marks.untilEndOfTurn,
      turnEnd: (_g, p) => !!p.marks.untilEndOfTurn,
    },
    on: {
      turnStart: function* (g, p) {
        if (!g.withdraw(p, 2, 'poolFirst')) {
          g.delayForTurn(p)
          return yield* g.trash(p)
        }
      },
      turnEnd: tag(),
    },
  },
  reboot_rasmin_bridger: {
    ai: { serverTax: { perIce: 1 } },
    when: { passIce: (_g, p, t) => !!t && t.server === p.server },
    on: { passIce: payEnd('reboot_rasmin_bridger', 1, 1) },
  },
  reboot_kaede_ueno: {
    ai: { accessDamage: { cost: 0, base: 1, installedOrRD: true }, startIncome: { credits: 2 } },
    revealFromRD: true,
    when: { access: (_g, p) => accessOrigin(p) === 'rd' || p.zone === 'installed', turnStart: g => g.active === 'corp' },
    access: net(1),
    on: { turnStart: (g, p) => kaede.resolve({ g, p }, g.uninstall(p, 'hand')) },
  },
  reboot_the_sisters: {
    ai: { rescueOnSuccess: true },
    when: { success: (g, p) => g.run?.server === p.server && unrezzedRoot(g, p).length > 0 },
    on: { success: (g, p) => sisters({ g, p }) },
  },
  reboot_flood_the_zone: {
    ai: { revealToCycle: 2 },
    inactiveTriggers: { hand: ['turnEnd', 'turnStart'] },
    when: {
      turnEnd: (g, p) => g.active === 'corp' && p.zone === 'hand',
      turnStart: (g, p) => g.active === 'corp' && p.zone === 'hand' && !!p.marks.revealedFlood,
    },
    on: {
      turnEnd: (g, p) => flood({ g, p }),
      turnStart: function* (g, p) {
        g.move(p, 'deck', 'corp', 'shuffle')
        g.shuffle('corp')
        return yield* floodDraw.resolve({ g, p }, g.gainFrom(p, 2))
      },
    },
  },
  reboot_cerevue_campaign: {
    ai: { deferredIncome: true },
    when: { turnEnd: g => g.active === 'corp' },
    on: { turnEnd: function* (g, p) { if (!g.flags.firstCorpIncome) g.gain('corp', 2, p) } },
  },
}
