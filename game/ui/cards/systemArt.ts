import { systemPrintings, type SystemPrinting } from '../../heist/physical.ts'
import { styleCatalog } from '../../cardStyles.ts'
import { mediaUrl } from '../../mediaUrl.ts'

const byArt = new Map<string, SystemPrinting>()
const byId = new Map(systemPrintings.map(p => [p.card.id, p]))
function register(path: string, printing: SystemPrinting) {
  byArt.set(path, printing)
  byArt.set(mediaUrl(path), printing)
}
for (const print of systemPrintings) register(print.card.art, print)
for (const style of styleCatalog.values()) {
  for (const { card, art, motion } of style.prints) {
    const print = byId.get(card)
    if (!print) continue
    register(art, print)
    if (motion) register(motion, print)
  }
}
export const systemPrintingForArt = (art: string) => byArt.get(art)
export const systemPrintingForId = (id: string) => byId.get(id)
