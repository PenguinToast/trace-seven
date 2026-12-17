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
  const entries = Object.keys(icePreview).sort().map(id => [id, icePreview[id].subs] as const)
  const ice = Object.fromEntries(entries.map(([id, subs]) => [id, subs.map(effects)]))
  const replacement = registry.tsakhia_bankhar_gantulga.replacementSub!.effect.subEffect
  // Keep v3's six fields unchanged. Only a few cards need these additional
  // public flags for the per-subroutine facts. Preserve their row indices.
  const details = Object.fromEntries([...entries,
    ['@before', [stickAndPokeSub.subEffect]] as const, ['@after', [thunderboltSub.subEffect]] as const,
    ['@granted', [eSub.effect.subEffect]] as const, ['@replacement', [replacement]] as const,
  ].map(([id, subs]) => [id, subs.map(e => [+!!e?.core, +!!e?.returnToGrip, +!!e?.selfTrash])] as const)
    .filter(([, rows]) => rows.some(row => row.some(Boolean))))
  return {
    ice, before: effects(stickAndPokeSub.subEffect), after: effects(thunderboltSub.subEffect),
    granted: effects(eSub.effect.subEffect), replacement: effects(replacement), details,
  }
}

if (import.meta.main) {
  writeFileSync(new URL('./preview.json', import.meta.url), JSON.stringify(previews()) + '\n')
}
