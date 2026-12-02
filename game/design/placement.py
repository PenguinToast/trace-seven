"""Walk through Corp placement on a disposable server. Each deal uses a fresh profile."""
import json
import os
import re
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

url = os.getenv("URL", "http://127.0.0.1:4330/")
catalog = Path(__file__).resolve().parents[1] / "data/cards.json"
types = {c["title"]: c["type"] for c in json.loads(catalog.read_text())}


def exercise(t, phone):
    t.set_default_timeout(8000)
    errors = []
    t.on("pageerror", lambda err: errors.append(err))

    def press(b):
        if phone:
            b.tap()
        else:
            b.click()

    def button(label):
        return t.get_by_role("button", name=label).first

    def clicks(n):
        expect(t.locator(".pilot.corp .clicks")).to_have_attribute("aria-label", f"{n} clicks")

    t.goto(url)
    press(button("Skirmish"))
    press(button("Set up game"))
    press(t.locator(".segments .corp"))
    press(button("Start match"))
    press(button("Keep hand"))
    clicks(3)
    hand = t.locator(".hand")
    expect(hand.locator(".face")).to_have_count(6)
    anchors, walls = [], []
    for face in hand.locator(".face").all():
        name = face.get_attribute("aria-label")
        uid = face.get_attribute("data-uid")
        if types.get(name) in ["agenda", "asset"]:
            anchors.append((uid, name))
        if types.get(name) == "ice":
            walls.append((uid, name))
    if len(anchors) < 2 or not walls:
        assert not errors, errors
        return False

    (first, old), (second, new) = anchors[:2]
    wall, ice_name = walls[0]
    remote = t.locator('[data-site="remote1"]')
    root = remote.locator(".roots .face")
    ice = remote.locator(".icebank .face")

    def place(uid, site, dest):
        source = hand.locator(f'[data-uid="{uid}"]')
        if phone:
            source.tap()
            expect(t.locator(f'[data-site="{site}"].target')).to_be_visible()
            dest.tap()
            return
        # The new-remote drop target is created only *after* dragstart.
        source.hover()
        b = source.bounding_box()
        t.mouse.down()
        t.mouse.move(b["x"] + b["width"] / 2, b["y"] + b["height"] / 2 - 16, steps=4)
        expect(t.locator(f'[data-site="{site}"].target')).to_be_visible()
        dest.hover()
        dest.hover()  # Chromium needs a second move to deliver dragover.
        expect(t.locator(f'[data-site="{site}"].aimed')).to_be_visible()
        t.mouse.up()

    place(first, "new", t.locator('[data-site="new"]'))
    # The face label may include its direct action, e.g. "Advance Offworld Office".
    expect(root).to_have_attribute("aria-label", re.compile(re.escape(old)))
    original = root.get_attribute("data-uid")
    clicks(2)
    place(wall, "remote1", root)
    expect(ice).to_have_attribute("aria-label", re.compile(re.escape(ice_name)))
    installed = ice.get_attribute("data-uid")
    clicks(1)
    place(second, "remote1", root)
    dialog = t.get_by_role("dialog")
    expect(dialog).to_contain_text(f"Installing {new} will trash {old}")
    press(dialog.get_by_role("button", name="Cancel"))
    expect(dialog).not_to_be_visible()
    expect(root).to_have_attribute("data-uid", original)
    expect(hand.locator(f'[data-uid="{second}"]')).to_be_visible()
    clicks(1)
    expect(remote.locator(".siteVerb")).to_contain_text("Replace")
    press(root)
    expect(dialog).to_contain_text(f"Installing {new} will trash {old}")
    press(dialog.get_by_role("button", name="Replace and install"))
    expect(root).not_to_have_attribute("data-uid", original)
    expect(root).to_have_attribute("aria-label", re.compile(re.escape(new)))
    expect(ice).to_have_attribute("data-uid", installed)
    expect(t.locator('[data-site="archives"] .sitename small')).to_have_text("1")
    expect(hand.locator(".face")).to_have_count(3)
    clicks(0)
    assert not errors, errors
    return True


with sync_playwright() as pw:
    paths = list(Path.home().glob("Library/Caches/ms-playwright/*/*/chrome-headless-shell"))
    browser = pw.chromium.launch(executable_path=str(paths[-1]) if paths else None)
    for w, h in [(1440, 900), (390, 844)]:
        phone = w == 390
        for attempt in range(20):
            page = browser.new_page(viewport=dict(width=w, height=h), has_touch=phone)
            try:
                if exercise(page, phone):
                    print(w, "passed new remote, ice, canceled and confirmed replacement", flush=True)
                    break
            finally:
                page.close()
        else:
            raise AssertionError("No opening hand with two root cards and ice")
    browser.close()
