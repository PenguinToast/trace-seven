import type { CardContext, Definition, Flow, Piece } from '../../api.ts'
import { cardRule } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { breakers } from '../historical/ice.ts'
import { faustBreaker } from '../historical/iceSanSan.ts'
import { runner } from '../historical/runner.ts'
import { savoirFaire } from '../historical/spinRunner.ts'
import { R } from '../shared/events.ts'
import { exposeChoice } from '../shared/expose.ts'
import { click, gain, load } from '../shared/gateway.ts'
import { runOn } from '../shared/runs.ts'
import { selectCards } from '../shared/selection.ts'
import { viruses } from '../shared/viruses.ts'

const expose = exposeChoice('reboot_lemuria_codecracker')
const delivery = selectCards('reboot_express_delivery', ({ g, p }: CardContext) => ({
  side: R, prompt: msg('Choose a card for the Runner to take'), verb: 'Select', focus: p,
  pieces: g.runner.deck.slice(0, 6), count: 2,
}), function* ({ g }, picked) {
  for (const q of picked) g.move(q, 'hand')
  g.shuffle(R)
})
const returnSecond = cardRule('reboot_uninstall', function* ({ g, p, t }: CardContext & { t?: Piece }): Flow {
  if (t?.zone === 'installed') return yield* returnSecond.resolve({ g, p }, g.uninstall(t, 'hand'))
}, { owns: child => child.uninstall })
const uninstall = selectCards('reboot_uninstall', ({ g, p }: CardContext) => ({
  side: R, prompt: msg('Return a card to the grip'), verb: 'Return', focus: p,
  pieces: g.rig.filter(t => t.faceup && (t.card.type === 'program' || t.card.type === 'hardware')),
  count: 2, optional: true,
}), function* ({ g, p }, [first, second]) {
  if (!first) return
  if (!second) return yield* returnSecond.resolve({ g, p }, g.uninstall(first, 'hand'))
  // Return a selected hosted card before its host leaves play.
  for (let h = second.host; h; h = h.host) if (h === first) {
    return yield* returnSecond.resolve({ g, p, t: first }, g.uninstall(second, 'hand'))
  }
  return yield* returnSecond.resolve({ g, p, t: second }, g.uninstall(first, 'hand'))
})

function rates(id: string, changes: Partial<NonNullable<Definition['breaker']>>): Definition {
  const original = breakers[id]
  return { ...original, breaker: { ...original.breaker!, ...changes } }
}

function refill(credits: number, draw: number): Definition {
  return {
    ai: { refill: { credits, draw } },
    play: function* (g, p) { g.gain(R, credits, p); return yield* g.draw(R, draw) },
  }
}

const host = runner.progenitor

// Changes to printed stats alone use the original definition. Continuations
// shared by both designs read the exact source piece even after it leaves play.
export const runnerPatches: Record<string, Definition> = {
  reboot_aurora: rates('aurora', { breaks: 2 }),
  reboot_ninja: rates('ninja', { pumpCost: 2 }),
  reboot_pipeline: rates('pipeline', { pump: 2 }),
  reboot_leviathan: rates('leviathan', { pumpCost: 1 }),
  reboot_gingerbread: rates('gingerbread', { pumpCost: 1 }),
  reboot_faust: faustBreaker(3),
  reboot_darwin: { ...breakers.darwin, strength: (g, p) => 1 + viruses(g, p) },
  reboot_lemuria_codecracker: {
    ai: { clickExpose: true },
    abilities: click(msg('Expose'), undefined, (g, p) => expose({ g, p }),
      g => g.flags['success:hq'] ? undefined : msg('Requires a successful run on HQ this turn.')),
  },
  reboot_desperado: { ...runner.desperado, mod: undefined },
  reboot_armitage_codebusting: { ...runner.armitage_codebusting, install: load(16, 'install') },
  reboot_muresh_bodysuit: { ...runner.muresh_bodysuit, ai: { meatShield: { amount: 2, once: true } }, on: {
    beforeDamage: function* (g) { g.flags['damage:meat'] = Math.max(0, g.flags['damage:meat'] - 2) },
  } },
  reboot_chaos_theory_wunderkind: { mod: { mu: () => 2 } },
  reboot_deep_thought: { ...runner.deep_thought, ai: { ...runner.deep_thought.ai, peekAfterRD: 2, rdTop: 'look' }, when: {
    ...runner.deep_thought.when, turnStart: (g, p) => g.active === R && viruses(g, p) >= 2,
  } },
  reboot_exile_streethawk: { ...runner.exile_streethawk, ai: { heapInstallDraw: 2 }, on: { install: g => g.draw(R, 2) } },
  reboot_borrowed_satellite: { ai: { linkBonus: 1, handLimit: 3 }, mod: { ...runner.borrowed_satellite.mod, handSize: () => 3 } },
  reboot_bishop: { ...runner.bishop, ai: { hostStrengthLoss: 3 }, mod: { strength: (_g, p, t) => t?.card.type === 'ice' && t === p.host ? -3 : 0 } },
  reboot_blackmail: {
    ai: { maxIceRezzes: 1 },
    playRestriction: runner.blackmail.playRestriction,
    play: runOn('reboot_blackmail', undefined, { iceRezzesRemaining: 1 }),
  },
  reboot_savoir_faire: savoirFaire(1),
  reboot_express_delivery: { ai: { selectFromStack: { look: 6, take: 2 } }, play: function* (g, p) {
    g.lookAtTop(R, g.runner.deck.slice(0, 6), { publicCount: true })
    return yield* delivery({ g, p })
  } },
  reboot_collective_consciousness: { ...runner.collective_consciousness, ai: { iceRezDraw: 2 }, on: { rez: g => g.draw(R, 2) } },
  reboot_angel_arena: {
    ...runner.angel_arena,
    variableInstall: { ...runner.angel_arena.variableInstall, heading: msg('Install cost') },
    install: function* (g, p) {
      if (!p.marks.x) return yield* g.trash(p)
      g.loadCounters(p, 'power', 2 * p.marks.x, 'install')
    },
  },
  reboot_progenitor: {
    ...host,
    ai: { virusHost: { maxMemory: 1 } },
    hosts: { ...host.hosts!, accepts: (t, p) => (t.memory ?? 0) <= 1 && host.hosts!.accepts!(t, p) },
    programHost: (g, p, t) => (t.card.memory ?? 0) <= 1 && host.programHost!(g, p, t),
  },
  reboot_day_job: { ...runner.day_job, ai: { refill: { credits: 11 } }, play: gain(11) },
  reboot_uninstall: { ai: { returnInstalled: 2 }, play: (g, p) => uninstall({ g, p }) },
  reboot_clot: { ...runner.clot, on: { purge: (g, p) => g.uninstall(p, 'removed') } },
  reboot_synthetic_blood: { ...runner.synthetic_blood, ai: { damageDraw: 2 }, on: { damage: g => g.draw(R, 2) } },
  reboot_brain_cage: { ...runner.brain_cage, ai: { selfCore: 1, handLimit: 4 }, mod: { handSize: () => 4 } },
  reboot_build_script: refill(2, 2),
  reboot_process_automation: refill(3, 1),
}
