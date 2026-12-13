import type { ReactNode } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { routeUrl } from '../routeUrl.ts'

export function ProfileName({ name, profileKey, children }: { name: string; profileKey?: string; children?: ReactNode }) {
  const { t } = useLanguage()
  const label = <>{children}<bdi>{name}</bdi></>
  return profileKey ? <a className="profileName" href={routeUrl({ page: 'profile', playerKey: profileKey })}
    aria-label={t('Player profile') + ' · ' + name} target="_blank" rel="noreferrer">{label}</a> : label
}
