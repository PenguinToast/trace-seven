"""Optional two-seat Chromium walkthrough. Point URL at a disposable local server."""
import json
import os
from pathlib import Path
from uuid import uuid4

from playwright.sync_api import expect, sync_playwright

URL = os.environ.get("URL", "http://127.0.0.1:4322/").rstrip("/") + "/"
TITLE = "Walk-" + uuid4().hex[:6]
errors = []


def button(page, label):
    return page.get_by_role("button", name=label, exact=True)


def press(page, label):
    button(page, label).click()


def session(browser, mobile=False):
    size = dict(width=390, height=844) if mobile else dict(width=1440, height=900)
    ctx = browser.new_context(viewport=size, has_touch=mobile, reduced_motion="reduce")
    p = ctx.new_page()
    p.set_default_timeout(8000)
    p.on("pageerror", lambda e: errors.append(str(e)))
    p.on("response", lambda r: errors.append(r.url) if r.status >= 400 else None)
    p.goto(URL)
    p.get_by_role("button", name="Multiplayer").click()
    p.locator(".homeStart .primary").click()
    expect(p.get_by_text("Connected", exact=True)).to_be_visible()
    return p


def select(page, deck):
    page.get_by_role("combobox").select_option(deck)
    expect(page.get_by_role("combobox")).to_have_value(deck)
    expect(button(page, "Ready")).to_be_enabled()


def perspectives(page, expected):
    press(page, "Replay")
    sel = page.get_by_label("Perspective")
    expect(sel.locator("option")).to_have_count(len(expected))
    assert sorted(sel.locator("option").all_text_contents()) == sorted(expected)
    return sel


def export(page):
    with page.expect_download() as pending:
        press(page, "Export")
    return json.loads(Path(pending.value.path()).read_text())


def test(browser):
    runner = session(browser, mobile=True)
    runner.get_by_label("Display name").fill(TITLE)
    press(runner, "Create room")
    runner.get_by_role("combobox").select_option("system_gateway")
    press(runner, "Create table")
    code = runner.locator("code").inner_text()
    assert code
    corp = session(browser)
    expect(corp.get_by_text(TITLE, exact=False)).to_have_count(0)
    corp.goto(URL + "?invite=" + code)
    corp.get_by_label("Display name").fill("Ines")
    press(corp, "Take seat")
    select(corp, "mirror")
    press(corp, "Ready")
    expect(button(corp, "Cancel ready")).to_be_visible()
    select(corp, "built")
    select(runner, "docklands")
    press(corp, "Ready")
    press(runner, "Ready")
    for p in [corp, runner]:
        expect(p.locator(".hand .face")).to_have_count(5)
    print("Private room, invite, seats and deck change readiness passed.")
    press(corp, "Keep hand")
    press(runner, "Keep hand")
    press(corp, "Gain 1 credit")
    expect(corp.locator(".pilot.corp .money")).to_have_text("6")
    expect(runner.locator(".pilot.corp .money")).to_have_text("6")
    corp.get_by_role("button", name="Undo").click()
    expect(runner.locator(".pilot.corp .money")).to_have_text("5")
    for money in [6, 7, 8]:
        press(corp, "Gain 1 credit")
        expect(corp.locator(".pilot.corp .money")).to_have_text(str(money))
    press(corp, "End turn")
    expect(corp.locator(".task")).to_contain_text("Discard")
    corp.locator(".hand button[data-action]").first.click()
    runner.locator('[data-site="rd"] .sitename[data-action]').tap()
    press(runner, "Approach R&D")
    expect(runner.locator(".task")).to_contain_text("Access")
    card = runner.locator(".focusCard h3").inner_text()
    expect(corp.locator(".focusCard")).to_have_count(0)
    # A message should not dismiss an inspection or change the current decision.
    corp.locator(".hand .face").first.click(modifiers=["Shift"])
    inspected=corp.locator(".focusCard h3").inner_text()
    press(runner,"Chat")
    runner.get_by_label("Table message",exact=True).fill("Can we replay the approach?")
    press(runner,"Send")
    expect(corp.get_by_text("Can we replay the approach?", exact=True)).to_be_visible()
    expect(corp.locator(".focusCard h3")).to_have_text(inspected)
    press(runner,"Close")
    press(runner,"Rewind")
    runner.locator(".historyList button").first.click()
    runner.get_by_role("button", name="Request rewind").click()
    expect(corp.get_by_text("Rewind requested", exact=True)).to_be_visible()
    corp.reload()
    expect(button(corp,"Accept rewind")).to_be_visible()
    corp.get_by_label("Table message",exact=True).fill("Yes, go ahead.")
    press(corp,"Send")
    expect(runner.locator(".chatLines")).to_contain_text("Yes, go ahead.")
    press(corp,"Accept rewind")
    press(runner,"Approach R&D")
    expect(runner.locator(".focusCard h3")).to_have_text(card)
    print("Chat, private decision history, request, reconnect and agreed rewind passed.")
    for p in [corp, runner]:
        p.reload()
        expect(p.locator(".hand")).to_be_visible()
    expect(runner.locator(".focusCard h3")).to_have_text(card)
    expect(corp.locator(".focusCard")).to_have_count(0)
    runner.locator(".commands button[data-action]").first.click()
    expect(runner.locator(".task")).to_contain_text("Use Zahya")
    press(runner, "Yes")
    expect(corp.locator(".pilot.runner .money")).to_have_text("6")
    print("Corp actions, undo, Runner access, private choice and both reloads passed.")
    press(corp, "Match")
    press(corp, "Concede")
    press(corp, "Concede match")
    expect(runner.get_by_text("Victory", exact=True)).to_be_visible()
    expect(corp.get_by_text("Defeat", exact=True)).to_be_visible()
    perspectives(runner, ["runner"])
    tape = export(runner)
    assert tape["branch"] >= 1
    assert all(not c.get("id") for v in tape["views"] for c in v["corp"]["hand"])
    assert all("deckOrder" not in v["corp"] for v in tape["views"])
    press(runner, "Back")
    press(runner, "Share all views")
    press(runner, "I agree")
    expect(button(runner, "Sharing enabled")).to_be_disabled()
    perspectives(corp, ["corp"])
    press(corp, "Back")
    press(corp, "Share all views")
    press(corp, "I agree")
    for p in [runner, corp]:
        sel = perspectives(p, ["runner", "corp", "omni"])
        sel.select_option(label="omni")
        expect(sel).to_have_value("omni")
        tape = export(p)
        assert tape["perspective"] == "omni"
        assert all(c["id"] for c in tape["views"][0]["corp"]["hand"])
        press(p, "Back")
    print("Concession, private export, mutual disclosure and full replay passed.")
    press(runner, "Rematch")
    expect(button(runner, "Rematch requested")).to_be_visible()
    press(corp, "Rematch")
    for p in [runner, corp]:
        press(p, "Return to room")
        press(p, "Ready")
    for p in [runner, corp]:
        expect(p.locator(".hand .face")).to_have_count(5)
        expect(p.locator(".overlay")).to_have_count(0)
    press(runner, "Match")
    press(runner, "Concede")
    press(runner, "Concede match")
    expect(corp.get_by_text("Victory", exact=True)).to_be_visible()
    press(corp, "NETRUNNER")
    expect(corp.locator("main.home")).to_be_visible()
    corp.reload()
    corp.locator("main.home, .table").first.wait_for()
    expect(corp.locator("main.home")).to_be_visible()
    assert not errors, errors
    print("Rematch and second result passed.")


with sync_playwright() as driver:
    paths = list(Path.home().glob("Library/Caches/ms-playwright/*/*/chrome-headless-shell"))
    browser = driver.chromium.launch(executable_path=str(paths[-1]) if paths else None)
    try:
        test(browser)
    finally:
        browser.close()
