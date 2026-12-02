import { glide, type Glide } from './glide.ts'

type Slot = {
  piece: HTMLElement
  row: HTMLElement
  x: number
  y: number
  viewport: number
  glide?: Glide
}

// offsetLeft tracks the layout slot without the hand fan, hover lift
// or a glide already in progress.
export class CardRows {
  private slots = new Map<string, Slot>()
  private scrolls = new Map<HTMLElement, number>()
  private height = 0

  // Follow the player's scrolling between decisions. The difference at
  // commit is then the automatic scroll to a draw or the clamp as cards leave.
  scrolled = (event: Event) => {
    const row = event.target as HTMLElement
    if (this.scrolls.has(row)) this.scrolls.set(row, row.scrollLeft)
  }

  clear() {
    for (const slot of this.slots.values()) slot.glide?.move.cancel()
    this.slots.clear()
    this.scrolls.clear()
  }

  update(elements: HTMLElement[], animate: boolean) {
    const height = innerHeight
    const next = new Map<string, Slot>()
    const scrolls = new Map<HTMLElement, number>()
    const handled = new Set<string>()
    for (const el of elements) {
      const row = el.closest<HTMLElement>('.hand, .rig, .serverrow, .discardHand')
      if (!row) continue
      const id = el.dataset.uid!
      const piece = el.closest<HTMLElement>('.cardWrap') ?? el
      const old = this.slots.get(id)
      // Discard targets stay put when switching to or from the picker.
      if (old?.row === row || row.matches('.discardHand') || old?.row.matches('.discardHand'))
        handled.add(id)
      next.set(id, { piece, row, x: piece.offsetLeft, y: row.matches('.rig') ? piece.offsetTop : 0, viewport: row.clientWidth })
      if (!scrolls.has(row)) scrolls.set(row, row.scrollLeft)
    }

    for (const [id, old] of this.slots) {
      const slot = next.get(id)
      // Servers have their own layout motion. A resize or rewind
      // shouldn't send the row back across the mat either.
      if (!animate || height !== this.height || !slot || slot.row !== old.row || !slot.row.matches('.hand, .rig') ||
          slot.piece !== old.piece || slot.viewport !== old.viewport) {
        old.glide?.move.cancel()
        continue
      }
      const shift = scrolls.get(slot.row)! - this.scrolls.get(slot.row)!
      // Keep the whole rig moving together as the first tuck arrives or the last leaves.
      slot.glide = glide(slot.piece, old.glide, old.x - slot.x + shift, old.y - slot.y)
    }
    this.slots = next
    this.scrolls = scrolls
    this.height = height
    return handled
  }
}
