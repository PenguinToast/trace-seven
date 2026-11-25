import type { Definition, Game, Piece } from '../../api.ts'
import { C, R, own } from '../shared/resources.ts'

const compatible = (g: Game, p: Piece, t: Piece) =>
  t.card.type === 'resource' && t.card.unique && ['companion', 'connection'].some((x) => g.subtype(t, x))
    ? 1
    : 0

export const resourceCards: Record<string, Definition> = {
  hackerspace: {
    hostDiscount: compatible,
    mod: {
      handSize: (g, p) =>
        ['companion', 'connection'].every((x) => g.hosted(p).some((t) => g.subtype(t, x))) ? 2 : 0,
    },
  },
  nurse_hanh: {
    when: { archivesFlipped: (g) => g.flags.archivesFlipped >= 2 },
    on: {
      archivesFlipped: function* (g) {
        yield* g.draw(R, 2)
      },
    },
  },
  stick_and_poke: {
    when: { encounter: (g) => g.flags.encounters === 1 },
    on: {
      encounter: function* (g) {
        g.run!.subs.unshift({
          label: 'Do 1 net damage. The Runner draws 1 card.',
          broken: false,
          fired: false,
          effect: function* (g, p) {
            yield* g.damage(1, 'net', p)
            yield* g.draw(R, 1)
          },
        })
      },
    },
  },
  underdome_irregulars: {
    when: { actionEnd: own },
    on: {
      actionEnd: function* (g, p) {
        if (!g.flags.iceRezzed) {
          yield* g.trash(p)
          return
        }
        if (
          yield* g.choose(
            R,
            p.card.title,
            [
              { value: 'draw', label: 'Draw 2 cards' },
              { value: 'remove-tag', label: 'Remove 1 tag' },
            ],
            p,
          )
        )
          yield* g.removeTags(1, p)
        else yield* g.draw(R, 2)
      },
    },
  },
  word_on_the_street: {
    when: {
      beforeScore: (g, p, t) => p.zone === 'installed' && t?.installed === g.serial,
      score: (g, p, t) => p.zone === 'installed' && t?.installed !== g.serial,
    },
    on: {
      beforeScore: function* (g, p) {
        g.move(p, 'scored', C)
        p.marks.noForfeit = 1
      },
      score: function* (g, p) {
        yield* g.trash(p)
        g.gain(R, 4)
        yield* g.draw(R, 1)
      },
    },
    mod: { points: (_g, p, t) => (p === t ? -1 : 0) },
  },
}
