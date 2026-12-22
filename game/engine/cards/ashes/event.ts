import { cards } from '../../../catalog.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { choiceLabels } from '../modeLabels.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardAlias, cardName, joinMessages, msg, serverName } from '../../messages.ts'
import { describe } from '../../actionTerms.ts'
import * as L from '../../logMessages.ts'
import { selectCards, trashFromHand } from '../shared/selection.ts'
import { bypass, replaceBreach } from '../shared/runs.ts'
import { def, printed, trashDiscount } from '../../pieces.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece, Site } from '../../api.ts'
import {
  C,
  R,
  additionalCost,
  drawMode,
  incomeMode,
  hwProg,
  needFirstAction,
  iced,
  defineInstall,
  defineModes,
  remove,
  freeRun,
  runOn,
  runAt,
  setAsideAccess,
} from '../shared/events.ts'

const inTheGrooveModes = defineModes('in_the_groove', 'install', (g, p) => ({
  'gain-1-credit': incomeMode(R, 1),
  'draw-1-card': drawMode(g, R, 1),
}))

const bravado = { after: 6, perIce: 1 }
const matchCostLimit = 6

export const eventCards: Record<string, Definition> = {
  isolation: additionalCost('resource', 7, 0),
  always_have_a_backup_plan: {
    choice: (g, p) => {
      if (!p.marks.retry || g.run?.source !== p) return
      const card = g.installed(C).find(t => t.marks['retry:' + p.uid])
      if (card) return { card, effect: msg('Bypass this ice if you encounter it again this run.') }
    },
    play: freeRun,
    when: {
      runEnd: (g, p) => g.run?.source === p && !p.marks.retry && !g.run.successful,
      encounter: (g, p, q) => g.run?.source === p && !!p.marks.retry && !!q?.marks['retry:' + p.uid],
    },
    on: {
      encounter: function* (g, p) {
        bypass(g, p)
      },
      runEnd: function* (g, p) {
        const retry = g.servers.find((s) => s.id === g.run!.server)
        if (!retry) return
        const last = g.installed(C).find(t => t.marks === g.run!.lastEncountered)
        return yield* backupPlanRetryRunConfirm({ g, p, last, retry })
      },
    },
  },
  blueberry_diesel: {
    runnerPayoff: { draw: true },
    play: function* (g, p) {
      const list = g.runner.deck.slice(0, 2)
      if (list.length) g.lookAtTop(R, list, { publicCount: true })
      return yield* blueberryDrawTarget({ g, p })
    },
  },
  in_the_groove: {
    runnerPayoff: { draw: true, credits: true },
    ai: { firstAction: true },
    modes: inTheGrooveModes,
    playRestriction: needFirstAction,
    play: function* (g, p) {
      p.marks.untilEndOfTurn = 1
    },
    when: { install: (_g, _p, t) => t?.owner === R && (t.card.cost ?? 0) > 0 },
    on: {
      install: orderAs('soloChoice', function* (g, p) {
        yield* inTheGrooveModes(g, p, 1)
      }),
    },
  },
  khusyuk: {
    ai: { matchCostLimit },
    interrupted: (_, child) => !child.access,
    breachPreview: {
      from: 'rd', single: 'rd',
      canAccess: g => !!g.corp.deck.length && g.rig.some(p => (printed(p)?.cost ?? 0) > 0),
    },
    play: runAt('rd'),
    when: { replaceBreach: g => g.run?.server === 'rd' },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        return yield* khusyukAccessChoice({ g })
      },
    },
  },
  spec_work: additionalCost('program', 4, 2),
  direct_access: {
    blanksIdentities: true,
    play: runOn('direct_access', undefined, {
      runEnd: cardRule('direct_access', (source: CardContext) => directAccessShuffleBackConfirm(source), { owns: child => child.running }),
    }),
  },
  rejig: {
    interrupted: (_, child) => child.choice !== 'free-memory',
    payExtraRestriction: g => g.rig.some(hwProg) ? undefined : msg('Requires an installed program or piece of hardware.'),
    payExtra: function* (g, p) {
      return yield* rejigReturnCardTarget({ g, p })
    },
    play: function* (g, p) {
      yield* rejigInstall({ g, p })
    },
  },
  moshing: {
    runnerPayoff: { draw: true, credits: true },
    // The discount interrupt resolves, including any resulting draws,
    // before the additional play cost must be paid.
    canDiscountWith: (g, p, q) => {
      const drawn = Math.min(def(q).gripTrashDraw ?? 0, g.runner.deck.length, g.runnerDrawLimit())
      return g.runner.hand.length - 1 + drawn >= 3 + Number(p.zone === 'hand')
    },
    payExtraRestriction: (g, p) => g.runner.hand.length >= 3 + Number(p.zone === 'hand') || trashDiscount(g, p)
      ? undefined : msg('Requires 3 other cards in your grip.'),
    payExtra: function* (g, p) {
      yield* moshingTrash({ g, p })
    },
    play: function* (g) {
      g.gain(R, 3)
      yield* g.draw(R, 3)
    },
  },
  bravado: {
    ai: { runIncome: bravado },
    play: runOn('bravado', iced, { empty: msg('No server has ice.') }),
    on: {
      runEnd: orderAs('fixed', function* (g) {
        g.gain(R, bravado.after + bravado.perIce * Object.keys(g.run!.flags).filter((key) => key.startsWith('passed:')).length)
      }),
    },
  },
  harmony_ar_therapy: {
    play: function* (g, p) {
      return yield* harmonyCards({ g, p })
    },
  },
}

const backupPlanRetryRunConfirm = ask({ card: 'always_have_a_backup_plan', choose: 'repeat-run' },
  ({ g, p, last, retry }: { g: Game; p: Piece; last: Piece | undefined; retry: Site }) => {
    const question = msg('Run {0} again for free?', serverName(retry.label))
    const prompt = last?.rezzed
      ? joinMessages([question, msg('Bypass {0} if you encounter it again.', cardName(last))], ' ') : question
    return g.yes(R, prompt, p)
  },
  function* ({ g, p, last, retry }, answer): Flow {
    if (answer) {
      p.marks.retry = 1
      if (last) last.marks['retry:' + p.uid] = 1
      return yield* alwaysHaveABackupPlanRule.resolve({ p, last }, g.makeRun(retry.id, p, { flags: { freeRun: 1 } }))
    }
  })

const blueberryDrawTarget = ask({ card: 'blueberry_diesel', choose: 'card-to-bottom-of-stack' },
  ({ g, p }: CardContext) => {
    const list = g.runner.deck.slice(0, 2)
    return g.pick(R, msg('Put one on the bottom of the stack?'), list, true, p, {
      purpose: 'discard', verb: 'Move to bottom', fromTop: list, declineLabel: 'Keep on top', hint: msg('Then draw 2 cards.'),
    })
  },
  function* ({ g }, q): Flow {
    if (q) placeOnDeck(g, q, 'bottom')
    yield* g.draw(R, 2)
  })

function khusyukCosts(g: Game) {
  const counts = new Map<number, number>()
  for (const t of g.rig) {
    const cost = printed(t)?.cost ?? 0
    if (cost > 0) counts.set(cost, (counts.get(cost) ?? 0) + 1)
  }
  return [...counts].sort(([a], [b]) => a - b).map(([value, matches]) => {
    const count = Math.min(matchCostLimit, matches, g.corp.deck.length)
    const effect = msg('{0}₡', value)
    const detail = msg('Set aside {0}', count)
    return { value, count, ...describe(joinMessages([effect, detail]), { effect, detail }) }
  })
}

const khusyukAccessChoice = ask({ card: 'khusyuk', choose: 'printed-cost-to-match' },
  ({ g }: { g: Game }) => {
    const costs = khusyukCosts(g)
    const prompt = !costs.length
      ? msg('{0} needs an installed card with a printed cost above 0₡. You can’t access any cards.', cardAlias('Khusyuk'))
      : msg('Match a printed cost in your rig without paying it. {0}', g.run!.flags.onlyAccess
        ? msg('You can set cards aside but not access them.') : msg('Access 1 of the cards set aside.'))
    return g.choose(R, prompt, [...costs, { value: 'unmatched', ...describe(choiceLabels.khusyuk.unmatched, {
      effect: msg('No match'), detail: msg('Access no cards'),
    }) }], undefined, 'mode')
  },
  function* ({ g }, selected): Flow {
    const cost = khusyukCosts(g)[selected]
    if (cost) yield* setAsideAccess(g, cost.count)
    else g.log(L.source(cards.khusyuk, L.msg('No matching cost chosen. No cards accessed.')))
  })

const directAccessShuffleBackConfirm = ask({ card: 'direct_access', choose: 'shuffle-into-stack' },
  ({ g, p }: CardContext) => g.yes(R, msg('Shuffle {0} into the stack?', cardName(p)), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      g.move(p, 'deck')
      g.shuffle(R)
    }
    g.flags.blank = 0
    yield* g.emit('unblanked')
  })

const rejigReturnCardTarget = ask({ card: 'rejig', choose: 'card-to-return-to-grip' },
  ({ g, p }: CardContext) => g.pick(R, msg('Return a card to the grip'), g.rig.filter(hwProg), false, undefined, {
    visibleVerb: 'returnCost',
    hint: msg('{0} discounts your next install by the printed cost. You can reinstall the same card.', cardName(p)),
  }),
  function* ({ g, p }, answer): Flow {
    const q = answer!
    p.marks.discount = q.card.cost ?? 0
    yield* g.uninstall(q, 'hand')
  })

const harmonyCards = selectCards('harmony_ar_therapy',
  ({ g, p }: CardContext) => ({
    side: R, pieces: g.runner.discard, count: 5,
    prompt: msg('Shuffle up to five different cards into the stack'),
    optional: true, distinctTitles: true, verb: 'Shuffle', purpose: 'recover',
    hint: msg('Choose one copy per title. Remove {0} from the game afterward.', cardName(p)),
  }),
  function* ({ g, p }: CardContext, targets: Piece[]): Flow {
    for (const q of targets) g.move(q, 'deck')
    g.shuffle(R, { from: 'discard', count: targets.length })
    remove(g, p)
  })

const alwaysHaveABackupPlanRule = cardRule('always_have_a_backup_plan', function* ({ p, last }: { p: Piece; last: Piece | undefined }): Flow {
    if (last) delete last.marks['retry:' + p.uid]
  }, { owns: child => child.origin === 'trigger' && child.running,
    allows: child => child.running })

const rejigInstall = defineInstall('rejig', R, ({ g, p }: CardContext) => ({
  cards: g.runner.hand.filter(hwProg), discount: p.marks.discount ?? 0, optional: false,
}))

const moshingTrash = trashFromHand('moshing', () => ({ count: 3, hint: msg('Then gain 3₡ and draw 3 cards.') }))
