import type { Heist } from './model.ts'

// Public briefing text. Deck composition and the draw live on the server.
export type CorpPlan = 'assets' | 'damage' | 'rush'
export type IceClass = 'barrier' | 'code gate' | 'sentry'
export type Profile = { plan: CorpPlan; ice: IceClass }

export const corpPlans: Record<CorpPlan, { title: string; counterplay: string; summary: string; identity: string }> = {
  assets: {
    title: 'Clinic network',
    counterplay: 'Trash income assets',
    summary: 'Jinteki earns credits from assets. Trash them, starting with Public Health Portal in Server 1. Empty remotes give Flood the Market no advancement counters.',
    identity: 'jinteki_restoring_humanity',
  },
  damage: {
    title: 'Retaliation',
    counterplay: 'Keep a full grip',
    summary: 'Sting! and Fujii Asset Retrieval do net damage when scored or stolen. Keep a full grip and trash Phật Gioan Baotixita in Server 1 to stop the extra damage.',
    identity: 'jinteki_restoring_humanity',
  },
  rush: {
    title: 'Accelerated trials',
    counterplay: 'Check new installs',
    summary: 'Most agendas need just three advancements. Trash La Costa Grid in Server 1 and check new installs before Seamless Launch adds two counters.',
    identity: 'jinteki_restoring_humanity',
  },
}

const currentPlans = {
  assets: { ...corpPlans.assets,
    counterplay: '18 assets · Steal tax',
    summary: 'Empty protected remotes to weaken Flood the Market. A rezzed Magistrate Revontulet adds 3 credits to each steal. Trash it before raiding Archives for agendas sent there by Cacophony.' },
  damage: { ...corpPlans.damage,
    counterplay: '6 damage agendas',
    summary: 'Keep a full grip. Six of nine agendas deal net damage when scored or stolen. Trash the executive in Server 1 and watch for Spin Doctor rescuing agendas from Archives.' },
  rush: { ...corpPlans.rush,
    counterplay: 'Fast scores · No assets',
    summary: 'Jinteki funds fast scores with operations. La Costa Grid is its only trashable card. Challenge Server 1 early and check new installs before Seamless Launch adds two counters.' },
}

export function planFor(h: Heist) {
  const id = h.dossier?.plan
  return id && (h.edition === 3 ? corpPlans : currentPlans)[id]
}
