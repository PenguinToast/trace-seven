import { useLanguage } from './i18n/language.tsx'
import { useEffect, useRef, useState } from 'react'
import { Glyph } from './icons.tsx'
import { mediaUrl } from '../mediaUrl.ts'
import { Modal } from './shared.tsx'
import { local } from './storage.ts'

const dismissed = 'homeScreenTipDismissed'

function mobileBrowser() {
  // iPadOS can request desktop sites. Touch or a narrow window alone also
  // matches laptops, so require a mobile platform in a browser tab.
  if (!isSecureContext || !matchMedia('(display-mode: browser)').matches ||
      (navigator as Navigator & { standalone?: boolean }).standalone) return
  if (/iPhone|iPad|iPod/.test(navigator.userAgent) ||
      (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)) return 'ios'
  if (/Android/.test(navigator.userAgent) && navigator.maxTouchPoints > 0) return 'android'
}

export function HomeScreenTip({ guestGames, canRegister }: { guestGames: boolean; canRegister: boolean }) {
  const { t } = useLanguage()
  const title = useRef<HTMLHeadingElement>(null)
  const [platform, show] = useState<ReturnType<typeof mobileBrowser>>()
  useEffect(() => {
    // The match menu can still be open during the render that replaces it.
    if (!local.get(dismissed) && !document.querySelector('dialog[open]')) show(mobileBrowser())
  }, [])
  function dismiss() {
    local.set(dismissed, '1')
    show(undefined)
  }
  useEffect(() => {
    if (!platform) return
    title.current?.focus({ preventScroll: true })
    window.addEventListener('appinstalled', dismiss)
    return () => window.removeEventListener('appinstalled', dismiss)
  }, [platform])
  if (!platform) return null

  const ios = platform === 'ios'
  return <Modal close={dismiss} label={t('Add Trace Seven to your home screen')}>
    <section className="homeScreenTip">
      <header>
        <img src={mediaUrl('/apple-touch-icon.png')} width="48" height="48" alt="" />
        <div><small>Trace Seven</small><h2 ref={title} tabIndex={-1}>{t('More room to play')}</h2></div>
      </header>
      <p>{t('Add Trace Seven to your home screen to play without browser bars.')}</p>
      {ios ? <ol>
        <li>{t('Tap')} <b><Glyph name="share" /> {t('Share')}</b> {t('in Safari’s toolbar or page menu.')}</li>
        <li>{t('Scroll to')} <b>{t('Add to Home Screen')}</b>{t('. If it’s missing, tap')} <b>{t('Edit Actions')}</b>.</li>
        <li>{t('Turn on')} <b>{t('Open as Web App')}</b> {t('if shown, then tap')} <b>{t('Add')}</b>.</li>
      </ol> : <ol className="android">
        <li>{t('In Chrome, tap')} <b><Glyph name="more" /> {t('More')}</b> {t('beside the address bar.')}</li>
        <li>{t('Choose')} <b>{t('Install and create shortcut')}</b> {t('or')} <b>{t('Add to Home screen')}</b>.</li>
        <li>{t('Tap')} <b>{t('Install')}</b> {t('and follow the prompts.')}</li>
      </ol>}
      {ios && guestGames && <p>{t('Guest games may stay in Safari.')}{canRegister && ' ' + t('Create an account here first to bring them along.')}</p>}
      <button className="primary" onClick={dismiss}>{t('Continue in browser')}</button>
    </section>
  </Modal>
}
