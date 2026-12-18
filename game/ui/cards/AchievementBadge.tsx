import type { AnimationAchievement } from '../../achievements.ts'

const marks: Record<AnimationAchievement['id'], string> = {
  full_house: 'M21 18h22v28H21z M17 23l-6 2 6 18m30-20 6 2-6 18 M32 25l5 7-5 7-5-7z',
  all_in: 'M32 15a17 17 0 1 1-.01 0z M32 20a12 12 0 1 1-.01 0z M32 16v4m0 24v4M16 32h4m24 0h4 M36 26h-8v6h5a3 3 0 0 1 0 6h-5',
  bull_run: 'M16 36l10-11 9 7 13-13m-9 0h9v9M21 40v4m7-10v10m7-6v6m7-12v12',
  triple_lock: 'M32 17l15 8v14l-15 8-15-8V25z M32 25a7 7 0 1 1-.01 0z M32 17v8m6 10 9 4m-21-4-9 4 M32 30v4',
}

export function Badge({ id }: { id: AnimationAchievement['id'] }) {
  return <svg className="achievementBadge" aria-hidden="true" viewBox="0 0 64 64" fill="none" stroke="currentColor">
    <path d="M32 2 59 17v30L32 62 5 47V17z" fill="currentColor" fillOpacity=".09" />
    <path d="M9 28v-9L32 6l23 13v9M9 36v9l23 13 23-13v-9" opacity=".55" />
    <path d={marks[id]} strokeWidth="2.2" strokeLinejoin="round" strokeLinecap="round" />
  </svg>
}
