"""Playwright setup shared by the game walkthroughs."""
import os
from pathlib import Path


def launch_chromium(playwright):
    executable = os.getenv("CHROMIUM")
    if not executable:
        cached = list(Path.home().glob("Library/Caches/ms-playwright/*/*/chrome-headless-shell"))
        executable = str(cached[-1]) if cached else None
    return playwright.chromium.launch(executable_path=executable)


def quiet_page(browser, **options):
    page = browser.new_page(**options)
    page.context.add_init_script(path=Path(__file__).resolve().parents[1] / "tests/audit/muteAudio.js")
    return page
