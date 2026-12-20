import { EncounterRow, namedSub } from '../../encounterSubs.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { cardRule } from '../../effects.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { turnLimit } from '../../turnLimits.ts'
import { arrow } from '../shared/ice.ts'
import { C, R, own } from '../shared/resources.ts'

export const stickAndPokeSub: Effect = risk({ damage: 1 }, function* (g, p) {
  return yield* stickAndPokeRule.resolve({ g }, g.damage(1, 'net', p))
})

const stickAndPoke = namedSub(['stick_and_poke', 'granted'], {
  ...labeled(msg('Do 1 net damage. The Runner draws 1 card.')),
  native: false, origin: 'before', effect: arrow(stickAndPokeSub, child => !!child.card || child.draw),
})

const hackerTypes = ['companion', 'connection']
const hackerResource = (card: Piece['card'], has: (type: string) => boolean) =>
  card.type === 'resource' && card.unique && hackerTypes.some(has)

export const resourceCards: Record<string, Definition> = {
  hackerspace: {
    hosts: { side: 'runner', installed: true, distinct: true,
      accepts: c => hackerResource(c, type => c.subtypes.includes(type)) },
    hostDiscount: (g, _p, t) => Number(hackerResource(t.card, type => g.subtype(t, type))),
    mod: {
      handSize: (g, p) =>
        hackerTypes.every((x) => g.hosted(p).some((t) => g.subtype(t, x))) ? 2 : 0,
    },
  },
  nurse_hanh: {
    runnerPayoff: { draw: true },
    when: { archivesFlipped: (g) => g.flags.archivesFlipped >= 2 },
    on: {
      archivesFlipped: function* (g) {
        yield* g.draw(R, 2)
      },
    },
  },
  stick_and_poke: {
    turnLimits: [turnLimit('Extra subroutine', g => g.flags.encounters)],
    when: { encounter: (g) => g.flags.encounters === 1 },
    on: {
      encounter: function* (g, p, ice) {
        const list = (g.run!.beforeSubs ??= [])
        list.unshift(stickAndPoke)
        if (!ice?.marks.suppressHost) g.run!.subs.unshift(new EncounterRow(stickAndPoke))
      },
    },
  },
  underdome_irregulars: {
    runnerPayoff: { draw: true },
    when: { actionEnd: own },
    on: {
      actionEnd: publicQuestion({ card: 'underdome_irregulars', choose: 'draw-or-remove-tag' }, {
        canAsk: g => !!g.flags.iceRezzed,
        otherwise: function* (g, p) { yield* g.trash(p) },
        offer: underdomeChoices,
        resolve: function* ({ g, p }, answer): Flow {
          if (answer)
            yield* g.removeTags(1, p)
          else yield* g.draw(R, 2)
        },
      }),
    },
  },
  word_on_the_street: {
    runnerPayoff: { draw: true, credits: true },
    ai: { noForfeit: true },
    scoreEffect: 'corp',
    when: {
      beforeScore: (g, p, t) => p.zone === 'installed' && t?.installed === g.serial,
      score: (g, p, t) => p.zone === 'installed' && t?.installed !== g.serial,
    },
    on: {
      beforeScore: function* (g, p) {
        g.addToScore(p, C)
        p.marks.noForfeit = 1
      },
      score: function* (g, p) {
        return yield* wordOnTheStreetRule.resolve({ g }, g.trash(p))
      },
    },
    mod: { points: (_g, p, t) => (p === t ? -1 : 0) },
  },
}

const stickAndPokeRule = cardRule('stick_and_poke', function* ({ g }: { g: Game }): Flow {
  yield* g.draw('runner', 1)
}, child => child.firing && child.damage)

function underdomeChoices({ g, p }: CardContext, mode?: 'preview') {
  return g.choose(
    R,
    mode === 'preview' ? msg('Choose a reward to finish your actions.') : cardName(p),
    [
      { value: 'draw', ...labeled(msg('Draw 2 cards')) },
      { value: 'remove-tag', ...labeled(msg('Remove 1 tag')) },
    ],
    p,
  )
}

const wordOnTheStreetRule = cardRule('word_on_the_street', function* ({ g }: { g: Game }): Flow {
  g.gain('runner', 4)
  yield* g.draw('runner', 1)
}, child => child.trash)
