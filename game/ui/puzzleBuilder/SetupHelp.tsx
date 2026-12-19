import { display } from '../i18n/slots.ts'
import type { ReactNode } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Readout } from '../table/Readout.tsx'
import './setupHelp.css'

export function SetupHelp({ label, help, heading }: { label: string; help: ReactNode; heading?: ReactNode }) {
  const { t } = useLanguage()
  return <Readout className="bare ps-help" label={label} localizedLabel heading={heading}
    aria-label={t('{0} details', { 0: display(label) })} help={<>{help}</>} preferAbove>
    <Glyph name="info" />
  </Readout>
}
