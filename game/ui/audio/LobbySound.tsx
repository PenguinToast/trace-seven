import { useLanguage } from '../i18n/language.tsx'
import { useAlertUnlock } from '../audio.ts'
import { Icon } from '../icons.tsx'

export function LobbySound() {
  const { t } = useLanguage()
  const unlock = useAlertUnlock()
  return unlock && <button type="button" className="bare mpSoundStart" onClick={unlock}>
    <Icon name="sound" /> {t('Enable alerts')}
  </button>
}
