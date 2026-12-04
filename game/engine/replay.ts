import type { MovePlan, Side, View } from '../types.ts'

// An off-turn player may change preferences while the other player is
// choosing. Only the final settings accompany that next recorded input.
export type PendingTiming = {
  side: Side
  settings: Pick<View, 'holding' | 'manualFunding' | 'manualWindows' | 'stops' | 'prepared'>
  forget?: Partial<Record<Side, Side[]>>
  preparation?: import('./preparedResponse.ts').Prepared | null
}

// Server-private. A step includes every automatic timing decision between
// one player input and the next prompt. Never include this in a seat's view.
type QuoteSite = 'carry/approach' | 'keep/turn'
type Point = [site: string, taken: boolean] | [site: 'order' | QuoteSite, identity: string]
// These tags are persisted in schema 4 inputs. Each applies to one move
// and participates in the answer hash even after its effect has finished.
export type HistoricalRule = 'sequential-recycle' | 'archives-order' | 'funded-curupira'
export type ReplayInput = (
  | (Omit<MovePlan, 'pickKeys' | 'orderKeys'> & { choice: string; picks?: string[]; order?: string[]; trashIce?: string[] }) // trashIce is read-only legacy input
  | { control: string; trashInstalled?: never; trashIce?: never; breakPlan?: never; discards?: never; passOnApproach?: never; keepTurnPass?: never }
) & { route: Point[]; timing?: PendingTiming; legacyRule?: HistoricalRule }

/** While restoring, advance only through the recorded decisions. A different
 * rules path must not consume a saved pass intended for another window. */
export class TimingRoute {
  readonly points: Point[]
  readonly restoring: boolean
  readonly legacyRule?: HistoricalRule
  private cursor = 0

  constructor(saved?: Point[], legacyRule?: HistoricalRule) {
    this.restoring = saved !== undefined
    this.points = saved ?? []
    this.legacyRule = legacyRule
  }

  decide(site: string, current: () => boolean): boolean {
    if (!this.restoring) {
      const taken = current()
      this.points.push([site, taken])
      return taken
    }
    const point = this.points[this.cursor++]
    if (point?.[0] !== site || typeof point[1] !== 'boolean') throw Error('Incompatible timing history')
    return point[1]
  }

  // A newly remembered pass changes the recovery state. Older recordings
  // have no marker here and must retain their original pass.
  remember(site: string, current: () => boolean = () => true) {
    if (this.restoring ? this.points[this.cursor]?.[0] !== site : !current()) return false
    return this.decide(site, () => true)
  }

  // Keep the original quote across a restart. Recomputing it with today's
  // menu could silently decline a new play. Unmarked interruptions expire.
  carry(site: QuoteSite, quote?: string) {
    if (!this.restoring) {
      if (quote) this.points.push([site, quote])
      return quote
    }
    const point = this.points[this.cursor]
    if (point?.[0] !== site) return
    if (typeof point[1] !== 'string' || !point[1]) throw Error('Invalid saved pass')
    this.cursor++
    return point[1]
  }

  // A manual order ends the step at a normal menu, including in recordings
  // made before Smart ordering. Only an automatic pick needs a route entry.
  order(current: () => number | undefined, identities: () => string[]) {
    if (!this.restoring) {
      const index = current()
      if (index !== undefined) this.points.push(['order', identities()[index]])
      return index
    }
    const point = this.points[this.cursor]
    if (!point) return
    if (point[0] !== 'order' || typeof point[1] !== 'string') throw Error('Incompatible trigger order')
    const index = identities().indexOf(point[1])
    if (index < 0) throw Error('Missing ordered ability')
    this.cursor++
    return index
  }

  finish() {
    if (this.restoring && this.cursor !== this.points.length) throw Error('Incomplete timing replay')
  }
}

/** Map pending wire keys back to the generator's original option indices.
 * Never reorder a Decision in place: the suspended generator may retain a
 * parallel array of effects, targets, payments or subroutines. */
export function wireOrder(saved: string[], current: string[]): number[] | undefined {
  if (!Array.isArray(saved) || saved.length !== current.length) throw Error('Incompatible saved menu')
  if (current.every((id, i) => id === saved[i])) return
  const indices = new Map(current.map((id, i) => [id, i]))
  return Array.from(saved, (id) => {
    const index = indices.get(id)
    if (index === undefined) throw Error('Incompatible saved menu')
    indices.delete(id)
    return index
  })
}
