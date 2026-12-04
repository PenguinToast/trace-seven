import type { ReplayInput } from '../engine/replay.ts'
import type { Frame } from '../types.ts'

// Older boards carry their own questions and original deck order. Recognize
// only rules fingerprints and prompts verified against those source builds.
export function historicalInput(build: string, input: ReplayInput, frame: Frame): ReplayInput {
  if (input.legacyRule || !('choice' in input)) return input
  if (build === 'last-address/2-d4f2f0f9eaae5eb2') {
    // The old encounter matched Curupira only with three power counters.
    // Resolving an unfunded copy now adds an extra trigger-order decision.
    const v = frame.runner
    if (v.run?.phase === 'encounter-ice' && v.run.ice && v.rig.some(p => p.id === 'curupira' && (p.counters?.power ?? 0) < 3) &&
        v.servers.some(s => s.ice.some(p => p.uid === v.run!.ice && p.iceTypes?.includes('barrier')))) {
      const choice: unknown = JSON.parse(input.choice)
      if ((v.phase === 'encounter-ice' && Array.isArray(choice) && choice[4] === 'rez' && choice[5] === v.run.ice) ||
          (v.phase === 'choice' && v.focus?.id === 'malandragem'))
        return { ...input, legacyRule: 'funded-curupira' }
    }
  }
  if (build === 'last-address/2-9684444a0bd060b6') {
    const v = frame.corp
    if (v.decision === 'corp' && v.actions.some(a => a.pickPurpose === 'recycle') &&
        ((v.focus?.id === 'sprint' && v.prompt === 'Shuffle a card from HQ into R&D?') ||
         (v.focus?.id === 'spin_doctor' && v.prompt === 'Shuffle a card from Archives into R&D?'))) {
      return { ...input, legacyRule: 'sequential-recycle' }
    }
  }
  if (build === 'last-address/2-1505c86197bdf94d' || build === 'last-address/2-d4f2f0f9eaae5eb2') {
    const v = frame.runner
    const orderPrompt = build === 'last-address/2-1505c86197bdf94d'
      ? v.prompt === 'Choose the next card to access' : /^Archives · Choose access \d+( of \d+)?$/.test(v.prompt ?? '')
    if (v.decision === 'runner' && v.run?.server === 'archives' && v.run.phase === 'breach' &&
        orderPrompt && v.actions.length > 1 &&
        v.actions.every(a => a.pickPurpose === 'access')) return { ...input, legacyRule: 'archives-order' }
  }
  return input
}
