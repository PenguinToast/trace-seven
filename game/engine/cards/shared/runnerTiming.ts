import { registry, type Game, type Piece, type SmartContext } from '../../api.ts'

// Smart passes are visible to both seats. Don't look at facedown ice,
// unknown accesses or the order of the stack to predict a useful play.
export function encounterEffect(g: Game, ice: Piece | undefined) {
  return (
    !!ice?.rezzed &&
    (!!registry[ice.id].encounter ||
      g.servers.some((s) => s.id === ice.server && s.root.some((p) => p.rezzed && p.id === 'zato_city_grid')))
  )
}

// With nothing left to break, reducing strength can still destroy or derez
// the ice. Include multiple reductions, e.g. Leech followed by Arruaceiras.
function canRemoveIce(g: Game, ice: Piece) {
  let target = -1,
    reduction = 0,
    stealth = 0
  for (const p of g.rig) {
    if (p.marks.muted) continue
    switch (p.id) {
      case 'baklan_bochkin':
        target = Math.max(target, p.counters.power || 0)
        break
      case 'arruaceiras_crew':
        if (g.money('runner') >= 2 && !g.mod('cannotTrash', ice)) target = Math.max(target, 0)
        if (p.marks.used !== g.serial) reduction += 2
        break
      case 'leech':
        reduction += p.counters.virus || 0
        break
      case 'corsair':
        if (g.subtype(ice, 'barrier')) stealth = Math.max(stealth, g.money('runner', 'stealth', p))
    }
  }
  return target >= 0 && g.strength(ice) <= target + reduction + 3 * stealth
}

export function canAffectIce({ game: g }: SmartContext): boolean {
  const r = g.run
  return !!r?.ice && (r.subs.some((s) => !s.broken && !s.fired) || canRemoveIce(g, r.ice))
}

export function installWindow(ctx: SmartContext, visibleTargets?: (ctx: SmartContext) => Piece[]): boolean {
  const { game: g, window } = ctx
  const r = g.run
  // Install before turn-start triggers and between Corp clicks (Smart
  // remembers the pass). The Runner's own actions already include installs.
  if (r?.flags.vanished) return true
  if (!r && window !== 'start-window' && window !== 'response') return false
  if (r && window !== 'approach-ice' && window !== 'approach-server') return false

  // Encounter triggers resolve before the paid window. When the source is
  // public we can tell if an install can help now or can wait for the subs.
  const candidates = visibleTargets?.(ctx)
  const setup = !candidates || candidates.some((p) => !p.card.subtypes.includes('icebreaker'))
  if (!r || window === 'approach-server') return setup
  if (!r.ice) return false
  if (!r.ice.rezzed) return !!candidates?.some((p) => p.id === 'saci' || p.id === 'pichacao')
  return (
    !candidates ||
    (setup && encounterEffect(g, r.ice)) ||
    candidates.some((p) => registry[p.id]?.on?.encounter || p.id === 'hush' || p.id === 'chromatophores')
  )
}

export const hostedInstall = (ctx: SmartContext) =>
  installWindow(ctx, ({ game, source }) => game.hosted(source))

function needsAccessCredits(g: Game) {
  const r = g.run!
  const site = g.servers.find((s) => s.id === r.server)
  if (!site || g.flags.freezePool || g.flags.noSpend) return false
  // Six covers any one printed trash cost. Budget for additional accesses
  // and known steal taxes too, without consulting the cards to be accessed.
  const fee = 6 + g.mod('stealCost')
  let cost = site.root.reduce(
    (total, p) => total + (p.rezzed ? p.card.trash || 0 : 6 + g.mod('stealCost', p)),
    0,
  )
  if (site.id === 'archives') {
    for (const p of g.corp.discard) {
      if (!p.faceup) cost += fee
      else if (p.card.type === 'agenda')
        cost += g.mod('stealCost', p) + (registry[p.id].stealFee?.(g, p) || 0)
    }
    if (r.source?.id === 'eru_ayase_pessoa' || r.source?.id === 'baker') cost += fee
  } else if (site.id === 'hq' || site.id === 'rd') {
    let accesses = 1 + r.extra + (r.flags['bonus:' + site.id] || 0) + (g.flags.nextMainAccess || 0)
    if (r.source?.id === 'conduit') accesses += r.source.counters.virus || 0
    if (site.id === 'hq' && !g.flags['breach:hq'] && g.rig.some((p) => p.id === 'docklands_pass')) accesses++
    cost += Math.max(0, accesses) * fee
  }
  return g.money('runner') < cost
}

export function emergencyCredits({ game: g, source, window }: SmartContext): boolean {
  const ice = g.run?.ice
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

export function beforeStackDraw({ game: g, window }: SmartContext): boolean {
  return (
    window === 'start-window' &&
    g.active === 'runner' &&
    ((g.runner.identity.id === 'hoshiko_shiro_untold_protagonist' && !!g.runner.identity.marks.face) ||
      g.runner.identity.id === 'muslihat_multifarious_marketeer')
  )
}
