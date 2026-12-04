import { def, encounterAbility } from '../../pieces.ts'
import { accessRoots, approachServers } from '../../approach.ts'
import { needsAccessCredits } from './accessTiming.ts'
import { registry, type Game, type Piece, type SmartContext } from '../../api.ts'
import { cards } from '../../../catalog.ts'

// A routine credit click shouldn't repeat a pass. Check the public damage
// thresholds it could unlock, even if HQ is entirely harmless.
export function newlyFundedDamage(g: Game, before: number, canDraw: boolean) {
  if (!g.corp.clicks || !g.corp.hand.length || g.corp.credits <= before) return false
  const grip = g.runner.hand.length
  const funded = (id: string) => {
    const cost = cards[id].cost!
    return before < cost && cost <= g.corp.credits
  }
  if (g.runner.tags && (
    (grip < 1 && funded('hypoxia')) ||
    (grip < Math.min(g.runner.tags, 3) && funded('mindscaping')) ||
    (grip < 4 && funded('end_of_the_line'))
  )) return true
  if (!canDraw) return false
  if (g.flags.scoredPoints > grip && funded('neurospike')) return true
  return !!g.flags.lastSuccess && (
    (g.runner.points >= 3 && funded('complete_image')) ||
    (Math.max(g.runner.points, g.corp.points) >= 4 && grip < 4 && g.money('runner') < 8 && funded('measured_response'))
  )
}

// Measured Response checks for 8 credits during resolution. There is no
// paid window then. Count only active copies and recalculate after each use.
export function gainsForDamage(g: Game) {
  if (g.active !== 'corp' || !g.corp.clicks || !g.corp.hand.length || !g.flags.lastSuccess ||
      Math.max(g.runner.points, g.corp.points) < 4 || g.runner.hand.length >= 4 ||
      g.corp.credits < cards.measured_response.cost! || g.flags.freezePool || g.flags.noSpend) return 0
  const needed = Math.ceil((8 - g.money('runner')) / 3)
  return needed > 0 && needed <= g.rig.filter(p =>
    p.faceup && !p.marks.muted && p.id === 'no_free_lunch').length ? needed : 0
}

// Smart passes are visible to both seats. Don't look at facedown ice,
// unknown accesses or the order of the stack to predict a useful play.
export function encounterEffect(g: Game, ice: Piece | undefined) {
  return (
    !!ice?.rezzed &&
    (!!encounterAbility(g, ice) ||
      g.servers.some((s) => s.id === ice.server && s.root.some((p) => p.rezzed && p.id === 'zato_city_grid')))
  )
}

export function jackOut({ game: g, window, afterOpponent }: SmartContext) {
  if (window === 'approach-ice') return encounterEffect(g, g.run?.ice)
  // The free jack-out already covered the public board. Give the Runner
  // another chance if the Corp reveals a threat after that decision.
  if (window !== 'approach-server' || !afterOpponent) return false
  const approaching = approachServers(g), roots = accessRoots(g)
  return g.activeCards('corp').some(p => {
    if (!p.rezzed || !p.server) return false
    const d = def(p)
    return (d.on?.approachServer && approaching.includes(p.server)) ||
      (d.access && roots.some(s => s.root.includes(p)))
  })
}

// With nothing left to break, reducing strength can still destroy or derez
// the ice. Include multiple reductions, e.g. Leech followed by Arruaceiras.
function canRemoveIce(g: Game, ice: Piece) {
  let target = -1,
    reduction = 0,
    stealthReduction = 0
  for (const p of g.rig) {
    if (p.marks.muted) continue
    const effect = registry[p.id].iceRemoval?.(g, p, ice)
    if (!effect) continue
    target = Math.max(target, effect.threshold ?? -1)
    reduction += effect.reduction ?? 0
    stealthReduction = Math.max(stealthReduction, effect.stealthReduction ?? 0)
  }
  return target >= 0 && g.strength(ice) <= target + reduction + stealthReduction
}

export function canAffectIce({ game: g }: SmartContext): boolean {
  const r = g.run
  return !!r?.ice && (r.subs.some((s) => !s.broken && !s.fired) || canRemoveIce(g, r.ice))
}

export function installWindow(ctx: SmartContext): boolean {
  const { game: g, window } = ctx
  const r = g.run
  // Install before turn-start triggers and between Corp clicks (Smart
  // remembers the pass). The Runner's own actions already include installs.
  if (!r && window !== 'start-window' && window !== 'response') return false
  if (r && !r.flags.vanished && window !== 'approach-ice' && window !== 'approach-server') return false

  // Encounter triggers resolve before the paid window. When the source is
  // public we can tell if an install can help now or can wait for the subs.
  const targets = def(ctx.source).responseInstall
  const candidates = typeof targets === 'function' ? targets(g, ctx.source) : undefined
  if (candidates && !candidates.length) return false
  if (r?.flags.vanished) return true
  const setup = !candidates || candidates.some((p) => !p.card.subtypes.includes('icebreaker'))
  if (!r || window === 'approach-server') return setup
  if (!r.ice) return false
  if (!r.ice.rezzed)
    return !ctx.afterOpponent && !!candidates?.some(p =>
      registry[p.id]?.mod?.rezCost || p.id === 'saci' || p.id === 'pichacao')
  return (
    !candidates ||
    (setup && encounterEffect(g, r.ice)) ||
    candidates.some((p) => registry[p.id]?.on?.encounter || p.id === 'hush' || p.id === 'chromatophores')
  )
}

export function emergencyCredits({ game: g, source, window }: SmartContext): boolean {
  const ice = g.run?.ice
  if (window === 'response' && source.id === 'no_free_lunch') return !!gainsForDamage(g)
  // A card installed from this discard by Magdalene missed the action window.
  if (window === 'end-window' && source.marks.discarded === g.serial) return true
  if (window === 'approach-server') return needsAccessCredits(g)
  if (window !== 'approach-ice' || !ice?.rezzed) return false
  if (encounterEffect(g, ice) && g.money('runner') < 3) return true
  return (
    !g.subtype(ice, 'barrier') &&
    g.rig.some(
      (p) =>
        p.id === 'physarum_entangler' &&
        p.host === ice &&
        g.money('runner', 'ability', p) < g.subs(ice).length,
    )
  )
}

// A tag can turn on an immediate Corp response like B-1001. Give the Runner
// first refusal once per run, and again after any new tag.
export function tagRemoval({ game: g, window }: SmartContext): boolean {
  if (!g.runner.tags) return false
  if (g.run) return g.run.flags.passedRemoval !== (g.flags.tagged || 0)
  return window === 'response' || (window === 'end-window' && g.active === 'runner')
}

export function passTagRemoval({ game: g }: SmartContext) {
  if (g.run && g.runner.tags > 0) g.run.flags.passedRemoval = g.flags.tagged || 0
}

export function beforeStackDraw({ game: g, window, source }: SmartContext): boolean {
  if (window === 'start-window' && g.active === 'runner')
    return g.activeCards('runner').some(p => p !== source && def(p).readsStackAtTurnStart?.(g, p))
  if (window !== 'approach-server' || g.run?.flags.noSuccess || g.mod('noSuccess')) return false
  return g.activeCards('runner').some(p => def(p).readsStackOnSuccess?.(g, p))
}
