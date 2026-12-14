import { rigLandings } from './rigDrag.ts'
import { glide, type Glide } from './glide.ts'
import { cancelCardFlip } from './motionElements.ts'

type Slot = {
  piece: HTMLElement
  art: Element | null
  row: HTMLElement
  x: number
  y: number
  width: number
  height: number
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
      const row = el.closest<HTMLElement>('.hand, .opponentHand, .rig, .serverrow, .discardHand')
      if (!row) continue
      const id = el.dataset.uid ?? el.dataset.opponentUid!
      const piece = el.closest<HTMLElement>('.cardWrap') ?? el
      const old = this.slots.get(id)
      // Discard targets stay put when switching to or from the picker.
      if (old?.row === row || row.matches('.discardHand') || old?.row.matches('.discardHand'))
        handled.add(id)
      const rig = row.matches('.rig')
      // Reordering a stack can detach and reinsert a surviving image.
      // Browsers restart its CSS entrance, even though it never left play.
      // Preserve flips for a genuinely new face and any already in progress.
      const art = rig || el.closest('.roots') ? el.firstElementChild : null
      if (art && art === old?.art) cancelCardFlip(art, true)
      next.set(id, { piece, art, row, x: piece.offsetLeft, y: rig ? piece.offsetTop : 0, viewport: row.clientWidth,
        width: rig ? piece.offsetWidth : 0, height: rig ? piece.offsetHeight : 0 })
      if (!scrolls.has(row)) scrolls.set(row, row.scrollLeft)
    }

    for (const [id, old] of this.slots) {
      const slot = next.get(id)
      const landing = slot && rigLandings.get(slot.piece)
      if (slot && landing) rigLandings.delete(slot.piece)
      // Servers have their own layout motion. A resize or rewind
      // shouldn't send the row back across the mat either.
      if (!animate || height !== this.height || !slot || slot.row !== old.row || !slot.row.matches('.hand, .opponentHand, .rig') ||
          slot.piece !== old.piece || slot.viewport !== old.viewport) {
        old.glide?.move.cancel()
        continue
      }
      if (landing) {
        old.glide?.move.cancel()
        const end = slot.piece.getBoundingClientRect()
        slot.glide = glide(slot.piece, undefined, landing.x - end.x + (landing.width - end.width) / 2,
          landing.y - end.y + (landing.height - end.height) / 2, 145, landing.height / end.height)
        continue
      }
      const shift = scrolls.get(slot.row)! - this.scrolls.get(slot.row)!
      // The first or last hosted strip can also resize the entire rig.
      // Scale around each card's center, keeping the leading edge of a
      // duplicate in place even when its exposed strip changes width.
      const zoom = slot.height && old.height ? old.height / slot.height : 1
      const x = old.x - slot.x + shift + (zoom - 1) * slot.width / 2
      const y = old.y - slot.y + (zoom - 1) * slot.height / 2
      slot.glide = glide(slot.piece, old.glide, x, y, undefined, zoom)
    }
    this.slots = next
    this.scrolls = scrolls
    this.height = height
    return handled
  }
}
