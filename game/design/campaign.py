"""Drive a fresh profile through the whole campaign using only live seat views.
Run against a throwaway database with AI_DELAY=65. Retry lost chapters on easy."""
from playwright.sync_api import sync_playwright
from pathlib import Path
import os, json, subprocess, statistics

url = os.environ.get("URL","http://127.0.0.1:4323/")
node = subprocess.Popen(['node','--experimental-strip-types','--input-type=module','-e',"""
import {createInterface} from 'node:readline'
import {choose} from './ai.ts'
const memory = {}
for await (const l of createInterface({input:process.stdin})){
  const {view:v, brief:b, decklist} = JSON.parse(l)
  v.decklist=decklist
  console.log(choose(v,'hard',memory[b.id]??={}))
}
"""], stdin=subprocess.PIPE, stdout=subprocess.PIPE,text=True)
try:
 with sync_playwright() as s:
    paths=list(Path.home().glob('Library/Caches/ms-playwright/*/*/chrome-headless-shell'))
    browser=s.chromium.launch(executable_path=str(paths[-1]) if paths else None)
    t=browser.new_page(viewport=dict(width=1440,height=900))
    t.set_default_timeout(5000)
    t.on('pageerror',lambda e: print('Browser error',e,flush=True))
    snapshots=[]
    def message(data):
        j=json.loads(data)
        if 'snapshot' in j:snapshots.append(j['snapshot'])
    t.on('websocket',lambda ws:ws.on('framereceived',message))
    t.goto(url)
    def click(label):
        t.get_by_role('button',name=label,exact=False).first.click()
    def follow_guide(rev, keyboard):
        # Selecting a card can highlight a server or ability before submitting a move.
        table=t.locator(f'.table[data-revision="{rev}"]')
        while table.count():
            target=table.locator('button[data-guide]')
            previous=target.element_handle()
            if keyboard:
                target.press('Enter')
                keyboard=False
            else:
                target.click()
            t.wait_for_function("""([before, revision]) => {
                const table = document.querySelector('.table')
                if (table?.dataset.revision !== revision || document.querySelector('dialog[open]')) return true
                const next = table.querySelector('button[data-guide]')
                return next && next !== before && !table.querySelector('.commands').disabled
            }""",arg=[previous,str(rev)])
            previous.dispose()
            if t.locator('dialog[open]').count():
                click('Replace and install')
                break
    click('Campaign')
    click('Begin campaign')
    for chapter in range(1,11):
        click('Skip scene')
        for attempt in range(20):
            snapshots.clear()
            if attempt:t.locator('select').last.select_option('0')
            click('Retry' if attempt else 'Play as')
            if chapter==1:
                t.evaluate("""() => {window.framesMs=[];let prev;function tick(t){
                if(prev)framesMs.push(t-prev);prev=t;
                if(framesMs.length<360)requestAnimationFrame(tick)}requestAnimationFrame(tick)}""")
            rev=-1
            waits=0
            clicks=0
            while True:
                t.wait_for_timeout(18)
                if not snapshots or rev==snapshots[-1]['brief']['revision']:
                    waits+=1
                    if waits>600:raise Exception(t.locator('body').inner_text())
                    continue
                waits=0
                frame=snapshots[-1]
                rev=frame['brief']['revision']
                v=frame['view']
                if v.get('winner'):break
                if not v['actions']:continue
                node.stdin.write(json.dumps(frame)+'\n')
                node.stdin.flush()
                pick=node.stdout.readline().strip()
                t.wait_for_selector('[data-revision="'+str(rev)+'"]')
                t.wait_for_function("!document.querySelector('.commands').disabled")
                if frame.get('instruction'):
                    follow_guide(rev,chapter==1 and clicks==0)
                    clicks+=1
                    continue
                a=next(x for x in v['actions'] if x['key']==pick)
                btn=t.locator(f'.table button[data-action="{pick}"]')
                if not btn.count() and a.get('card'):
                    card=t.locator(f'.table button[data-uid="{a["card"]}"]')
                    if not card.count():
                        for owner in ('corp','runner'):
                            if any(f['uid']==a['card'] for f in v[owner]['discard']):
                                t.locator(f'.zones button[data-discard="{owner}"]').click()
                                card.wait_for()
                                break
                    if card.count():
                        # Reveal alternate abilities and install destinations without quick-playing.
                        card.click(modifiers=['Shift'])
                if not btn.count() and t.get_by_role('button',name='More options').count():
                    click('More options')
                btn.first.click()
                if a.get('replaces'):
                    click('Replace and install')
                clicks+=1
            print(chapter,attempt+1,v['side'],v['winner'],v['reason'],clicks,flush=True)
            if chapter==1:
                frames=t.evaluate('framesMs')
                print('rAF frames, median, 95th, worst ms',len(frames),statistics.median(frames),sorted(frames)[int(len(frames)*.95)],max(frames),flush=True)
                click('Settings')
                t.get_by_text("Reduce motion",exact=False).click()
                t.keyboard.press("Escape")
            if v['winner']==v['side']:break
            click('Retry briefing')
        else:raise Exception('Too many retries')
        click('Continue story')
        click('Skip scene')
        if chapter in [1,2,4,7,9]:
            t.reload()  # check choice restoration
            options=t.locator('.choice button:first-child')
            (options.last if os.environ.get('ALT') else options.first).click()
            click('Continue')
    t.wait_for_selector('text=End of campaign')
    print('End reached',flush=True)
finally:
    node.terminate()

