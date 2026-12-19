import type { Face, View } from '../../types.ts'
import { abilityOffer, gainCredits, type ActionTerms } from '../actionTerms.ts'
import { counter } from '../logMessages.ts'
import { cardAlias, msg, named, type Message } from '../messages.ts'

// Presentation survives retirement of a card's executable rules. A mode
// only identifies a printed choice together with the visible source.
// A recorded move names the mode but may have no board or eligible target.
export const prototypePayouts = {
  gain: { clicks: 1, power: 1, credits: 3, returns: false },
  'return-resource': { clicks: 1, power: 5, credits: 6, returns: true },
} as const
export function prototypeReward(payout: typeof prototypePayouts[keyof typeof prototypePayouts]): ActionTerms {
  return {
    ...gainCredits(payout.credits), cue: payout.returns ? 'return' : 'credits',
    detail: payout.returns ? msg('Return a resource if possible') : undefined,
  }
}
const printedPrototype = Object.fromEntries(Object.entries(prototypePayouts).map(([mode, payout]) => [
  mode, abilityOffer(prototypeReward(payout), payout.clicks, counter(payout.power, 'power')).labelMessage,
]))

export const liabilityLabels = { publicity: msg('Take 1 bad publicity'), tag: msg('Remove 1 tag') }

// Cards where picking both commits the count AND first mode before either
// resolves. Ordinary multi-mode decisions ask again after each effect.
export const upfrontModes = {
  predictive_planogram: {
    condition: msg('Runner tagged'),
    choices: [
      { first: 'gain', both: 'gain-draw' },
      { first: 'draw', both: 'draw-gain' },
    ],
  },
} as const

export const abilityLabels = {
  arruaceiras_crew: { weaken: msg('Take 1 tag to give the ice −2 strength') },
  hannah_wheels_pilintra: { 'extra-clicks': msg('Spend 1 click and trash to gain 2 clicks and remove 1 tag') },
  pressure_spike: { 'threat-pump': msg('+{0} strength', 9) },
  revolver: { power: named('{n} power counter', { n: 1 }) },
  utae: { paid: msg('Break subroutines') },
  working_prototype: printedPrototype,
}

export const choiceLabels = {
  bahia_bands: {
    'install-at-a-1-credit-discount': msg('Install from your grip for 1₡ less'),
    'get-4-credits-for-trashing': msg('4₡ for trash costs this run'),
  },
  baker: { stay: msg('Stay on Archives') },
  bigger_picture: { tag: msg('Give 1 tag'), take: msg('Remove tags · take up to 5₡ each') },
  business_as_usual: {
    'remove-virus': msg('Remove all virus counters from 1 card'),
    'remove-virus-none': msg('Remove virus counters (none on the board)'),
  },
  caveat_emptor: {
    'gain-click': msg('Gain 10₡ · Runner gets 1 extra click'),
    'lose-click': msg('Gain 6₡ · Runner gets 1 fewer click'),
  },
  cloud_eater: {
    trash: msg('Let the Corp trash a card'), tags: msg('Take 2 tags'), net: msg('Suffer 3 net damage'),
  },
  into_the_depths: {
    'install-a-program-from-the-stack': msg('Install a program from the stack'),
    'charge-an-installed-card': msg('Charge · add 1 power counter'),
  },
  key_performance_indicators: {
    'draw-and-shuffle': msg('Draw 1, then shuffle 1 from HQ into R&D'),
    'install-ice-for-free': msg('Install ice from HQ for free'),
    'place-1-advancement-counter': msg('Place 1 advancement'),
  },
  khusyuk: { unmatched: msg('No match · No access') },
  malandragem: { remove: msg('Remove {0} from game', cardAlias('Malandragem')) },
  mindscaping: {
    'gain-4-credits-draw-2-return-1-to-r-d': msg('Gain 4₡, draw 2, then put 1 on top of R&D'),
    'deal-net-damage-per-tag-up-to-3': msg('Damage'),
  },
  mirrormorph_endless_iteration: { action: msg('Take a different action') },
  nightmare_archive: { score: msg('Add to score area · −1 point'), damage: msg('Suffer 1 core damage') },
  piranhas: liabilityLabels,
  predictive_planogram: {
    'gain-draw': msg('Gain {0}₡, then draw {1} cards', 3, 3),
    'draw-gain': msg('Draw {0} cards, then gain {1}₡', 3, 3),
  },
  privileged_access: {
    'install-a-resource': msg('Install a resource from the heap for 2₡ less'),
    'install-a-program': msg('Install a program from the heap'),
  },
  red_level_clearance: { 'install-a-non-agenda': msg('Install a non-agenda from HQ') },
  semak_samun: { damage: msg('Suffer 3 net damage') },
  seraph: { credits: msg('Lose 3 credits'), net: msg('Suffer 2 net damage'), tag: msg('Take 1 tag') },
  valentao: liabilityLabels,
  wall_to_wall: { return: msg('Return {0} to HQ', cardAlias('Wall to Wall')) },
}

// The same option can be chosen with no target. Check the actor's
// pre-move board, including hosted cards.
export function recordedMode(view: View, mode: string) {
  if (view.focus?.id !== 'business_as_usual' || mode !== 'remove-virus') return mode
  const virus = (card: Face): boolean => card.hostedState !== 'held' &&
    (!!card.counters?.virus || !!card.hosted?.some(virus))
  return view.rig.some(virus) || view.servers.some(s => s.root.some(virus) || s.ice.some(virus))
    ? mode : 'remove-virus-none'
}

export function printedMode(print: string | undefined, intent: 'choice' | 'ability', mode: string) {
  // The set-aside replacement historically offers a price without a focused card.
  if (!print) return intent === 'choice' && mode === 'unmatched' ? choiceLabels.khusyuk.unmatched : undefined
  const labels: Record<string, Record<string, Message>> = intent === 'choice' ? choiceLabels : abilityLabels
  return labels[print]?.[mode]
}
