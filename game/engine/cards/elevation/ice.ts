import { isTagged, tagCount } from '../../requirements.ts'
import { describeSub } from '../../encounterSubs.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { choiceLabels } from '../modeLabels.ts'
import { publish } from '../../effects.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, catalogKey, labeled, msg, serverName } from '../../messages.ts'
import { serverLabel } from '../../state.ts'
import { choiceLabel, type TrashType } from '../../gameplayMessages.ts'
import { risk } from '../../encounterData.ts'
import { forfeit } from '../../agenda.ts'
import {
  arrow,
  adv,
  advanceable,
  attacked,
  canPayIceDamage,
  core,
  defenses,
  eligible,
  end,
  installFrom,
  is,
  loss,
  net,
  payOr,
  purge,
  selfTrash,
  tag,
  threat,
  trashProgram,
  mayTrashTrojan,
  when,
} from '../shared/ice.ts'

const forfeitRezDiscount = 10
const advance: Effect = function* (g, p) {
  return yield* syailendraAdvanceTarget({ g, p })
}

const fromProtectedServer = (_g: Game, p: Piece, t?: Piece) => !!t?.marks['from:' + p.server]

const trashOrEnd = (type: TrashType): Effect =>
  risk({ trash: true, end: 'run' }, function* (g, p) {
    if (!eligible(g, type).length) {
      return yield* trashOrEndNoTargetChoice({ g, p, type })
    }
    return yield* trashOrEndResolveTarget({ g, p, type })
  })

const resolveOther = (kind: 'sentry' | 'code gate') => arrow(
  (g, p) => mycowebChooseSubroutineTarget({ g, p, kind }),
  (child, ice) => {
    if (child.choice === 'ice-for-subroutine') return Reflect.get(child.selection, 'kind') === kind
    const target = child.choice === 'subroutine-to-fire' ? Reflect.get(child.selection, 'q')
      : child.mechanic === 'subroutine' && Reflect.get(child.selection, 'standaloneIce')
    // Only the code gate instruction requires another piece of ice.
    return !!target && (kind === 'sentry' || target !== ice)
  },
)

export const iceCards: Record<string, Definition> = {
  bumi_1_0: {
    ai: { rezTrash: 'trojan' },
    iceBreakCost: -1,
    rez: when(attacked, mayTrashTrojan),
    subs: [trashProgram, core()],
  },
  scatter_field: {
    strength: (g, p) => (g.servers.find((s) => s.id === p.server)?.ice.length === 1 ? 4 : 0),
    strengthLabel: (p, amount) => p.server
      ? msg(amount ? 'Only ice on {0}' : 'Other ice on {0}', serverName(serverLabel(p.server))) : undefined,
    subs: [installFrom(), end],
  },
  empiricist: {
    subs: [
      arrow(function* (g, p) {
        return yield* empiricistRule.resolve({ g, p, arrow: 1 }, g.draw('corp', 1))
      }, child => !!child.card || child.choice === 'hq-card-for-top-of-rd'),
      arrow(risk({ damage: 1, tag: true }, function* (g, p) {
        return yield* empiricistRule.resolve({ g, p, arrow: 2 }, g.damage(1, 'net', p))
      }), child => !!child.card || child.tag),
      net(2),
    ],
  },
  mycoweb: {
    subs: [
      risk({ installFrom: 'archives', iceOnly: 'outer' }, function* (g, p) {
        return yield* mycowebInstallTarget({ g, p })
      }),
      function* (g, p) {
        return yield* mycowebRezTarget({ g, p })
      },
      resolveOther('sentry'),
      resolveOther('code gate'),
    ],
  },
  semak_samun: {
    ai: { fracterOnly: true },
    maxPrintedBreak: (g, p, t) => (is(t, 'fracter') ? Infinity : 0),
    subs: [
      risk({ end: 'unless', damage: 3 }, function* (g, p) {
        if (!canPayIceDamage(g, 3, 'net')) return g.endRun()
        return yield* semakResolveSubroutineChoice({ g, p })
      }),
    ],
  },
  doomscroll: { subs: [tag(), net(1), when((g) => tagCount(g) >= 2, net(2))] },
  n_pot: { iceBreakCost: 3, subs: [end, when((g) => threat(g) >= 2, end), when((g) => threat(g) >= 4, end)] },
  biawak: {
    ai: { forfeitRezDiscount },
    rezDiscount: (g) => (g.corp.scored.some((t) => !t.marks.noForfeit) ? forfeitRezDiscount : 0),
    payRez: function* (g, p, cost) {
      return yield* biawakForfeitTarget({ g, p, cost })
    },
    subs: [trashOrEnd('program'), trashOrEnd('resource'), end],
  },
  kessleroid: { ai: { untrashable: true }, subs: [end, end], mod: { cannotTrash: (g, p, t) => Number(t === p) } },
  syailendra: {
    advanceable: true,
    encounter: when((g, p) => adv(p, g) >= 3, advance),
    subs: [advance, loss(2), net(1)],
  },
  flyswatter: { ai: { purgeOnRez: true }, rez: when(attacked, purge), subs: [end] },
  lamplighter: {
    when: { score: fromProtectedServer, steal: fromProtectedServer },
    on: { score: selfTrash, steal: selfTrash },
    subs: [payOr('lamplighter', 1, 3, 'tag'), when((g) => isTagged(g), end)],
  },
}

const syailendraAdvanceTarget = ask({ card: 'syailendra', choose: 'card-to-advance' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Place 1 advancement counter'),
    g.installed('corp').filter(advanceable),
    true,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const trashOrEndResolveTarget = ask({ card: 'biawak', choose: 'trash-or-end-run' },
  ({ g, p, type }: { g: Game; p: Piece; type: 'program' | 'resource' }) => g.pick('corp', msg('Trash a {0} or end the run', msg(type)), eligible(g, type), true, p,
    { purpose: 'trash', declineLabel: 'End the run' }),
  function* ({ g }, q): Flow {
    if (q) yield* g.trash(q)
    else g.endRun()
  })

const mycowebChooseSubroutineTarget = ask({ card: 'mycoweb', choose: 'ice-for-subroutine' },
  ({ g, p, kind }: { g: Game; p: Piece; kind: string }) => {
    const opts = defenses(g).filter(
      t => t.rezzed && g.subtype(t, kind) && g.subs(t).length && (kind !== 'code gate' || t !== p),
    )
    return g.pick('corp', msg('Resolve a subroutine on a {0}', msg(catalogKey(kind))), opts, false, p)
  },
  function* ({ g }, q): Flow {
    if (!q) return
    return yield* mycowebFireSubroutineChoice({ g, q })
  })

const empiricistRule = cardRule('empiricist', function* ({ g, p, arrow }: CardContext & { arrow: 1 | 2 }): Flow {
  if (arrow === 1) return yield* empiricistReturnCardTarget({ g, p })
  return yield* g.tag(1)
}, child =>
  !child.firing ? false :
  child.draw ? { arrow: 1 } :
  child.damage ? { arrow: 2 } :
  false)

const mycowebInstallTarget = ask({ card: 'mycoweb', choose: 'install-ice-from-archives' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Install ice from Archives at no cost'),
    g.corp.discard.filter((t) => is(t, 'ice')),
    true,
    p,
    { installDiscount: Infinity },
  ),
  function* ({ g }, q): Flow {
    if (q) yield* g.install(q, undefined, Infinity)
  })

const mycowebRezTarget = ask({ card: 'mycoweb', choose: 'ice-to-rez' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Rez ice for 2 credits less'),
    defenses(g).filter((t) => !t.rezzed),
    true,
    p,
  ),
  function* ({ g }, q): Flow {
    if (q) yield* g.rez(q, 2)
  })

const semakResolveSubroutineChoice = ask({ card: 'semak_samun', choose: 'end-run-or-take-damage' },
  ({ g, p }: CardContext) => g.choose(
    'runner',
    cardName(p),
    [
      { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
      { value: 'damage', ...labeled(choiceLabels.semak_samun.damage), subEffect: { damage: 3 } },
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, answer): Flow {
    if (answer === 0)
      g.endRun()
    else yield* g.damage(3, 'net', p, true)
  })

const biawakForfeitTarget = ask({ card: 'biawak', choose: 'forfeit-for-rez-discount' },
  ({ g, p, cost }: { g: Game; p: Piece; cost: number }) => g.pick(
    'corp',
    msg('Forfeit an agenda to reduce the rez cost by 10'),
    g.corp.scored.filter((t) => !t.marks.noForfeit),
    g.money('corp', 'rez', p) >= cost,
    p,
    { purpose: 'forfeit', verb: 'Forfeit' },
  ),
  function* ({ g, cost }, q): Flow<number> {
    if (!q) {
      publish({ kind: 'rez-quote', cost })
      return cost
    }
    return yield* biawakRule.resolve({ cost, agenda: q }, forfeit(g, q))
  })

const mycowebFireSubroutineChoice = ask({ card: 'mycoweb', choose: 'subroutine-to-fire' },
  ({ g, q }: { g: Game; q: Piece }) => g.choose(
    'corp',
    msg('Choose a subroutine'),
    g.subs(q).map((s, i) => ({ value: i, mode: i, ...describeSub(s) })),
    q, 'fireSub',
  ),
  function* ({ g, q }, i): Flow {
    yield* g.fireSub(q, g.subs(q)[i])
  })

const empiricistReturnCardTarget = ask({ card: 'empiricist', choose: 'hq-card-for-top-of-rd' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Return an HQ card to the top of R&D'),
    g.corp.hand,
    true,
    p,
    { purpose: 'returnToDeck' },
  ),
  function* ({ g }, q): Flow {
    if (q) placeOnDeck(g, q, 'top')
  })

const biawakRule = cardRule('biawak', function* ({ cost, agenda }: { cost: number; agenda?: Piece }): Flow<number> {
    const reduced = Math.max(0, cost - forfeitRezDiscount)
    publish({ kind: 'rez-quote', cost: reduced,
      discount: agenda && { payment: { kind: 'forfeit', card: agenda }, amount: cost - reduced } })
    return reduced
  }, child => child.event === 'forfeit')

const trashOrEndNoTargetChoice = ask({ card: 'biawak', choose: 'end-run-or-decline-trash' },
  ({ g, p, type }: { g: Game; p: Piece; type: 'program' | 'resource' }) => g.choose(
    'corp',
    cardName(p),
    [
      { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
      { value: 'trash', ...choiceLabel({ kind: 'noTarget', type }),
        terms: { effect: msg('Trash an installed {0}', msg(type)), detail: msg('No target') } },
    ],
    p,
    'mode',
  ),
  function* ({ g }, choice): Flow {
    if (choice === 0) g.endRun()
  })
