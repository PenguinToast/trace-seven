"""Reproduce the opening and first run without taking screenshots. Use a throwaway DB."""
from playwright.sync_api import sync_playwright
from pathlib import Path
import os, statistics, json

probe = """() => {
  let prev
  window.sample = {frames: [], long: [], stage: 'open'}
  const tick = t => {
    if(prev) sample.frames.push([sample.stage,Math.round((t-prev)*10)/10])
    prev=t; requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
  new PerformanceObserver(list=>{
    for(let task of list.getEntries()) sample.long.push([sample.stage,task.duration])
  }).observe({type:'longtask'})
}"""

with sync_playwright() as pw:
    paths=list(Path.home().glob('Library/Caches/ms-playwright/*/*/chrome-headless-shell'))
    for trial in range(int(os.getenv('TRIALS', '5'))):
        browser=pw.chromium.launch(executable_path=str(paths[-1]) if paths else None)
        page=browser.new_page(viewport=dict(width=1440,height=900))
        page.set_default_timeout(8000)
        if os.getenv('NO_GL'):
            page.add_init_script("""const old = HTMLCanvasElement.prototype.getContext
              HTMLCanvasElement.prototype.getContext = function(kind,...opts){
                return kind.includes('webgl')?null:old.call(this,kind,...opts)
              }""")
        page.goto(os.getenv('URL','http://127.0.0.1:4326'))
        click=lambda name: page.get_by_role("button",name=name).first.click()
        click('Campaign')
        click('Begin campaign')
        click('Skip scene')
        page.get_by_label('Guide me step by step').uncheck()
        page.evaluate(probe)
        click('Play as runner')
        click('Keep hand')
        rd=page.locator('[data-site="rd"] .sitename[data-action]')
        rd.wait_for()
        page.wait_for_timeout(600)
        page.evaluate("sample.stage='inspect'")
        click('Inspect Sure Gamble')
        page.wait_for_timeout(350)
        click('Play Sure Gamble')
        page.wait_for_timeout(800)
        page.evaluate("sample.stage='run'")
        rd.click()
        page.wait_for_timeout(1700)
        data = page.evaluate('sample')
        for name in ('open','inspect','run'):
            f = sorted(t for k,t in data['frames'] if k==name)
            print(json.dumps(dict(trial=trial,stage=name,count=len(f),median=statistics.median(f),p95=f[int(0.95*len(f))],max=f[-1],over50=sum(t>=50 for t in f),tasks=[d for k,d in data['long'] if k==name])),flush=True)
        browser.close()
