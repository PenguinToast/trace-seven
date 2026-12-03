import { useAlertUnlock } from '../audio.ts'
import { Icon } from '../icons.tsx'

export function LobbySound() {
  const unlock = useAlertUnlock()
  return unlock && <button type="button" className="bare mpSoundStart" onClick={unlock}>
    <Icon name="sound" /> Enable alerts
  </button>
}
