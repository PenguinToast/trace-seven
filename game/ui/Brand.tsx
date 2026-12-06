import { useLanguage } from './i18n/language.tsx'

function Seven() {
  return <>
    <path fill="#73f5d7" d="M10 4h35L20 44H9l20-32H5Z" />
    <path fill="#ffa46e" d="M10 19h16l5 4h11l-3 5H29l-5-4H7z" />
  </>
}

export function Mark() {
  return (
    <svg viewBox="0 0 48 48" width="43" aria-hidden="true">
      <Seven />
    </svg>
  )
}

export function Wordmark({ caption = false }: { caption?: boolean }) {
  const { t } = useLanguage()
  return (
    <span className="wordmark">
      <svg viewBox="8 3 223 51" role="img" aria-label="Trace Seven">
        <g transform="translate(10 14) skewX(-11)" fill="currentColor">
          <path d="M0 0h34v8H21v32h-9V8H0z" />
          <path fillRule="evenodd" d="M39 40V0h24l8 8v11l-7 7 8 14H62l-8-14h-6v14zm9-32v10h11l3-3v-4l-3-3z" />
          <path d="M75 40 90 0h11l14 40h-10l-3-9H90l3-8h7l-5-15-11 32z" />
          <path d="M117 9l9-9h23l-3 8h-16l-4 4v16l4 4h19l-3 8h-20l-9-9z" />
          <path d="M154 0h30l-3 8h-18v8h17l-2 8h-15v8h21l-3 8h-27z" />
        </g>
        <g transform="translate(195 0) scale(.8)"><Seven /></g>
      </svg>
      {caption && <span>{t('Unofficial Netrunner game')}</span>}
    </span>
  )
}
