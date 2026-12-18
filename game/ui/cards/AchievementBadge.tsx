import type { AnimationAchievement } from '../../achievements.ts'

const marks: Record<AnimationAchievement['id'], string> = {
  full_house: 'M21 18h22v28H21z M17 23l-6 2 6 18m30-20 6 2-6 18 M32 25l5 7-5 7-5-7z',
  all_in: 'M32 15a17 17 0 1 1-.01 0z M32 20a12 12 0 1 1-.01 0z M32 16v4m0 24v4M16 32h4m24 0h4 M36 26h-8v6h5a3 3 0 0 1 0 6h-5',
  bull_run: 'M16 36l10-11 9 7 13-13m-9 0h9v9M21 40v4m7-10v10m7-6v6m7-12v12',
  triple_lock: 'M32 17l15 8v14l-15 8-15-8V25z M32 25a7 7 0 1 1-.01 0z M32 17v8m6 10 9 4m-21-4-9 4 M32 30v4',
  rock_bottom: 'M26 17h12v20l-6 8-6-8z M26 26l12-6m-12 14 12-6 M14 26h7m22 0h7 M14 34h7m22 0h7 M18 41h5l4 5m19-5h-5l-4 5',
  junk_bonds: 'M15 22l11 11 6-5 15 15m-9 0h9v-9 M35 22l5-3 5 3 M18 32v10m7-3v3m7-7v7',
  full_palette: 'M23 29l4-6h10l4 6v18H23z M23 29h18M29 23v-6h6v6 M40 18l5-3m-5 5 7 2 M32 34q-7 8 0 9 7-1 0-9z',
  nothing_to_lose: 'M16 23l29-6 4 18-29 6z M32 39l2 10 5-1-2-10 M31 24l1 5m1 4v.3',
  hat_trick: 'M25 34L46 17l-3 11-12 12z M25 34l-9 8 6 6 9-8 M28 37l11-10 M16 24l5 5m0-10 5 5m0-10 5 5',
  cold_calculation: 'M16 29v-7h7m18 0h7v7m0 6v7h-7m-18 0h-7v-7 M14 32h11l3-8 5 15 4-7h13',
  burn_after_reading: 'M20 17h24v13l-9 3 2-7-17 8z M20 41l11-6-2 6 15-6v12H20z M25 23h10 M13 31l4 3m30-4 5 3',
  double_dip: 'M17 27l7-4 7 4v12l-7 4-7-4z M33 27l7-4 7 4v12l-7 4-7-4z M18 27l6 4 6-4m-6 4v11 M34 27l6 4 6-4m-6 4v11 M32 13v9m-5-5 5 5 5-5',
  ground_control: 'M13 27l10-7 5 8-10 7z M31 15l9-6 5 8-9 6z M26 19l3-2 5 8-3 2z M32 29l9 11 M20 49q11-11 30-10 M40 34v11m-6-5h12',
  no_refunds: 'M32 12l5 9 10-4-4 10 9 5-9 5 4 10-10-4-5 9-5-9-10 4 4-10-9-5 9-5-4-10 10 4z M32 31a4 4 0 1 1 0-8 4 4 0 1 1 0 8 5 5 0 1 1 0 10 5 5 0 1 1 0-10z',
}

export function Badge({ id }: { id: AnimationAchievement['id'] }) {
  return <svg className="achievementBadge" aria-hidden="true" viewBox="0 0 64 64" fill="none" stroke="currentColor">
    <path d="M32 2 59 17v30L32 62 5 47V17z" fill="currentColor" fillOpacity=".09" />
    <path d="M9 28v-9L32 6l23 13v9M9 36v9l23 13 23-13v-9" opacity=".55" />
    <path d={marks[id]} strokeWidth="2.2" strokeLinejoin="round" strokeLinecap="round" />
  </svg>
}
