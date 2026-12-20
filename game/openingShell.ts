// Only these exact bytes are allowed inline by the game CSP. The initial
// paint and the escape from a stalled or rejected bundle need neither bundle.
// WebKit waits even for a print stylesheet discovered during HTML parsing.
// Enable it just after the shell gets a frame, while JS is still downloading.
export const openingScript = `
addEventListener('error', e => {
  if (e.target.matches?.('link[rel="stylesheet"][media="print"], script[src^="/static/"]')) document.documentElement.classList.add('openingFailed')
}, true)
document.addEventListener('click', e => {
  if (e.target.matches?.('.openingRetry button')) location.reload()
})
const fetchStyles = () => { document.querySelector('link[rel="stylesheet"]').disabled = false }
if (document.hidden) fetchStyles()
else requestAnimationFrame(() => setTimeout(fetchStyles, 0))
`

export const openingStyle = `
:where(body) { margin:0; background:#081622; color:#edf7ff; font-family:system-ui,sans-serif }
.openingGame, .openingHome {
  width:env(viewport-segment-width 0 0,100%); min-height:env(viewport-segment-height 0 0,100dvh);
  padding:max(12px,env(safe-area-inset-top)) max(20px,env(safe-area-inset-right)) max(12px,env(safe-area-inset-bottom)) max(20px,env(safe-area-inset-left));
  box-sizing:border-box; display:grid; align-content:center; gap:16px
}
.openingGame, .loadingGate { justify-items:center; text-align:center }
.openingGame { font:15px system-ui,sans-serif; color:#edf7ff }
.openingGame svg { width:min(223px,100%); margin-bottom:12px }
.openingLabel { color:#adbdcd }
.openingHome { justify-content:center }
.openingHome nav svg { width:140px }
.openingHome h1 { margin:.2em 0; font-size:clamp(1.5rem,6vmin,3rem) }
.openingHome p { margin:0; max-width:38em; line-height:1.5 }
.openingHome a, .openingHome [role=status] { color:#73f5d7 }
.openingHome [role=status] { display:flex; align-items:center; gap:12px }
.loadingGate { display:grid; gap:1em; width:min(100%,28em) }
.loadingBar {
  display:block; width:100%; max-width:192px; height:4px; border-radius:2px;
  background:#345263; overflow:hidden
}
.loadingBar::before {
  content:''; display:block; width:36%; height:100%; background:#73f5d7;
  border-radius:inherit; transform:translateX(89%)
}
.homeLoading .loadingBar { width:62px; flex-shrink:0 }
@media(prefers-reduced-motion:no-preference) {
  .loadingBar::before { animation:loadingSweep 1.35s ease-in-out infinite alternate }
}
@keyframes loadingSweep { from { transform:translateX(0) } to { transform:translateX(178%) } }
.openingRetry { visibility:hidden; animation:openingSlow 25s step-end forwards }
.still .openingRetry { animation:openingSlow 25s step-end forwards !important }
@keyframes openingSlow { to { visibility:visible } }
.openingRetry button {
  font:inherit; padding:8px 14px; color:#73f5d7; background:transparent;
  border:1px solid currentColor; border-radius:5px; cursor:pointer
}
.openingFailed .openingRetry { visibility:visible; animation:none }
.openingFailed :is(.openingGame,.openingHome) :is(.loadingBar,.openingLabel,[role=status]) { display:none }
`
