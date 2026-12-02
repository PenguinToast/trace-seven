from playwright.sync_api import sync_playwright
from pathlib import Path
import os
url=os.environ.get("URL","http://127.0.0.1:4321/")
with sync_playwright() as s:
    paths=list(Path.home().glob('Library/Caches/ms-playwright/*/*/chrome-headless-shell'))
    browser=s.chromium.launch(executable_path=str(paths[-1]) if paths else None)
    for w,h in [(1440,900),(390,844)]:
        t=browser.new_page(viewport=dict(width=w,height=h),has_touch=(w==390))
        t.set_default_timeout(8000)
        t.on("pageerror", lambda e: print("Error",e))
        t.on("response", lambda r: print("Bad",r.url) if r.status>=400 else None)
        def shot(name):
            t.wait_for_timeout(1450 if name in ("game","run") else 600)
            t.screenshot(path=f'design/{name}{w}.jpg',quality=90)
        def press(label):
            b=t.get_by_role("button",name=label,exact=False).first
            if w==390: b.tap()
            else: b.click()
        t.goto(url)
        shot('home')
        press("Campaign")
        press("Begin campaign");shot("scene")
        press("Skip scene");shot("brief")
        t.get_by_label("Guide me step by step").uncheck()
        press("Play as runner")
        t.wait_for_selector(".hand")
        shot("start")
        press("Keep hand")
        rd=t.locator('[data-site="rd"] .sitename[data-action]')
        rd.wait_for()
        shot("game")
        if w==1440:
            t.evaluate("""() => {window.frameTimes=[];let prev;function tick(t){
              if(prev)frameTimes.push(t-prev);prev=t;
              if(frameTimes.length<500)requestAnimationFrame(tick)}requestAnimationFrame(tick)}""")
        press('Inspect Sure Gamble')
        shot("inspector")
        t.locator('.task').get_by_role('button',name='Back').click()
        press('Play Sure Gamble')
        if w==390: rd.tap()
        else: rd.click()
        shot('run')
        if w==1440:
            frames=sorted(t.evaluate('window.frameTimes'))
            print("Warm frame interval ms (median / 95th / max)",len(frames),frames[len(frames)//2],frames[int(len(frames)*0.95)],frames[-1])
        t.reload()
        t.wait_for_selector('.hand')
        t.get_by_role('button',name='Match',exact=True).click()
        press('Concede')
        press('Concede match')
        shot('result')
        press('Replay')
        shot('replay')
        press('NETRUNNER')
        press('Deck workshop')
        shot('deck')
        press('NETRUNNER')
        press('Multiplayer')
        t.locator('.homeStart .primary').click()
        shot('lobby')
        t.close()
