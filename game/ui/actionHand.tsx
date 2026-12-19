import { createContext, useContext, useLayoutEffect, type ReactNode } from 'react'
import { useLanguage } from './i18n/language.tsx'
import { Select } from './Select.tsx'
import { SettingsHelp } from './SettingsHelp.tsx'
import { useStored } from './storage.ts'

type Hand = 'right' | 'left'
const Preference = createContext<readonly [Hand, (hand: Hand) => void]>(['right', () => {}])

export function ActionHandProvider({ children }: { children: ReactNode }) {
  const [saved, set] = useStored<Hand>('actionHand', 'right')
  const hand = saved === 'left' ? 'left' : 'right'
  useLayoutEffect(() => {
    document.documentElement.dataset.actionHand = hand
  }, [hand])
  return <Preference value={[hand, set]}>{children}</Preference>
}

// Keep the choice available on the cover screen before unfolding.
export function ActionHandSettings() {
  const { t } = useLanguage()
  const [hand, set] = useContext(Preference)
  return <>
    <span className="settingName">
      <label htmlFor="action-hand">{t('Square screens')}</label>
      <SettingsHelp id="action-hand" label={t('Square screens')}
        help={t('On a flat, nearly square screen, place actions near this hand. Cards and text keep their reading order.')} />
    </span>
    <Select id="action-hand" value={hand} aria-describedby="action-hand-note"
      onChange={e => set(e.target.value as Hand)}>
      <option value="right">{t('Right hand')}</option>
      <option value="left">{t('Left hand')}</option>
    </Select>
  </>
}
