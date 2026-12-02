"""Exercise a large hand, keyboard navigation and refresh using the campaign."""
import os
from pathlib import Path
from playwright.sync_api import sync_playwright, expect
with sync_playwright() as pw:
    paths=list(Path.home().glob('Library/Caches/ms-playwright/*/*/chrome-headless-shell'))
    browser=pw.chromium.launch(executable_path=str(paths[-1]) if paths else None)
    for w,h,scale in [(1440,900,1),(720,450,2),(390,844,1)]:
        t=browser.new_page(viewport=dict(width=w,height=h),device_scale_factor=scale,
                             has_touch=w==390,reduced_motion='reduce' if scale==2 else 'no-preference')
        t.set_default_timeout(8000)
        errors=[]
        t.on("pageerror", lambda e: errors.append(e))
        def press(label): t.get_by_role("button",name=label, exact=False).first.click()
        t.goto(os.getenv('URL','http://127.0.0.1:4329'))
        press("Campaign")
        press("Begin campaign")
        press("Skip scene")
        t.get_by_label("Guide me step by step").uncheck()
        press("Play as runner")
        press("Keep hand")
        t.locator('[data-site="hq"] .sitename[data-action]').wait_for()
        t.keyboard.press('r')
        expect(t.locator('[data-site="hq"] .sitename')).to_be_focused()
        t.keyboard.press('ArrowRight')
        expect(t.locator('[data-site="rd"] .sitename')).to_be_focused()
        t.keyboard.press('Escape')
        t.evaluate("""() => {window.gaps=[];let prev;function tick(t){
            if(prev)gaps.push(t-prev);prev=t;requestAnimationFrame(tick)
            }requestAnimationFrame(tick)}""")
        hand=t.locator('.hand .face')
        for n in range(4):
            if n==0:
                t.get_by_role("button",name="Draw 1 card").focus()
                t.keyboard.press('Enter')
                expect(t.locator('.task')).to_be_focused()
            else: press("Draw 1 card")
            expect(hand).to_have_count(6+n)
        for f in (hand.last,hand.first,hand.nth(4)):
            f.click(modifiers=['Shift'])
            expect(t.locator('.focusCard')).to_be_visible()
            t.keyboard.press('Escape')
        intervals=sorted(t.evaluate('gaps'))
        print(w,'large hand n/p95/max',len(intervals),round(intervals[int(.95*len(intervals))],1),round(intervals[-1],1),flush=True)
        press('End turn')
        expect(t.locator('.task')).to_contain_text('Discard')
        t.locator('.hand .face.available').last.click()
        expect(t.locator('.hand .face.available')).to_have_count(8)
        t.reload()
        expect(t.locator('.hand .face.available')).to_have_count(8)
        assert not errors,errors
        t.close()
    browser.close()
