import type { Deck } from '../catalog.ts'
import { substitutePlaysets } from './scoringLists.ts'

// Use legal playsets outside the regular league. Keep the original
// identities so we can compare different answers to the same rig.
export function virusLists(): Record<string, Deck> {
  return {
    'mavirus-jinteki': substitutePlaysets('spar-jinteki', { anoetic_void: 'mavirus' }),
    'mavirus-hb': substitutePlaysets('spar-hb', { manegarm_skunkworks: 'mavirus' }),
    'sandbox-hb': substitutePlaysets('spar-hb', { project_ingatan: 'cyberdex_sandbox' }, 'open'),
    'knowledge-jinteki': substitutePlaysets('adv-jinteki', { diviner: 'knowledge_seeker' }),
    'heliamphora-shaper': substitutePlaysets('spar-shaper', { fermenter: 'heliamphora' }),
    'nihilist-anarch': substitutePlaysets('adv-anarch', { daily_casts: 'the_nihilist' }),
    'hantu-anarch': substitutePlaysets('spar-anarch', { carmen: 'hantu' }),
    'chisel-anarch': substitutePlaysets('spar-anarch', { gourmand: 'chisel' }),
    'tranquilizer-criminal': substitutePlaysets('spar-criminal', { vrcation: 'tranquilizer' }),
  }
}
