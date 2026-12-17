/** Run `bun bench/rust/preview.ts` from game/ after updating public ice rules. */
import { writeFileSync } from 'node:fs'
import { icePreview, registry } from '../../registry.ts'
import { thunderboltSub } from '../../engine/cards/liberation/identity.ts'
import { eSub } from '../../engine/cards/shared/ice.ts'
import { stickAndPokeSub } from '../../engine/cards/vantage_point/resource.ts'
import { effects } from './live.ts'

// No rule callbacks are evaluated. Echo, Envelopment and Winchester use
// the public preview as a template for their live row counts.
export function previews() {
  const ice = Object.fromEntries(Object.keys(icePreview).sort().map(id =>
    [id, icePreview[id].subs.map(effects)]))
  return {
    ice, before: effects(stickAndPokeSub.subEffect), after: effects(thunderboltSub.subEffect),
    granted: effects(eSub.effect.subEffect),
    replacement: effects(registry.tsakhia_bankhar_gantulga.replacementSub!.effect.subEffect),
  }
}

if (import.meta.main) {
  writeFileSync(new URL('./preview.json', import.meta.url), JSON.stringify(previews()) + '\n')
}
