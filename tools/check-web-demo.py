"""Offline smoke test: python tools/check-web-demo.py (requires Playwright + Chromium)."""
import json
import os
import subprocess
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
PAGE = (ROOT / "docs/index.html").as_uri()
# Keep these expectations independent of trail.js. If the demo evidence changes,
# update the pinned revision, paths, line numbers, IDs and quotes together.
FIXTURE_REVISION = "1bb09318ed6a4f7663a2c0496b9674d6facab342"
FIXTURES = (
    ("codex/sessions/rollout-demo-403.jsonl", 5, "demo-403-m3"),
    ("codex/sessions/rollout-demo-child.jsonl", 4, "demo-child-m2"),
    ("claude/retry.jsonl", 2, "retry-m2"),
)


def fixture_quote(path, line, record_id):
    # Read the cited revision, not the possibly changed working-tree fixture.
    try:
        raw = subprocess.check_output(
            ["git", "show", f"{FIXTURE_REVISION}:fixtures/providers/{path}"],
            cwd=ROOT,
        )
    except subprocess.CalledProcessError as exc:
        raise AssertionError(
            f"Fixture revision {FIXTURE_REVISION} is unavailable; fetch that commit first."
        ) from exc
    record = json.loads(raw.decode("utf-8").splitlines()[line - 1])
    payload = record.get("payload") or record["message"]
    assert (payload.get("id") or record.get("uuid")) == record_id
    return payload["content"][0]["text"]


def check(page, english):
    if english:
        page.locator("#demo-language").click()
        page.wait_for_url(PAGE + "?demo=en#demo")
    else:
        page.goto(PAGE + "#demo")
    field = page.locator("#search")
    matches = page.locator("#matches button")
    action = page.locator("#detail .accept")
    query = "upload 403" if english else "上传 403"
    assert field.input_value() == query
    field.fill(query.upper())
    assert matches.count() == len(FIXTURES)
    for i, (path, line, record_id) in enumerate(FIXTURES):
        matches.nth(i).click()
        assert action.inner_text().strip() == ("Save as knowledge" if english else "采纳为知识")
        action.click()
        assert action.inner_text().strip() == ("Open source message" if english else "回到原始证据")
        action.click()
        link = page.locator("#detail a.source").get_attribute("href")
        assert link == (
            f"https://github.com/clickyotter/loretrail/blob/{FIXTURE_REVISION}"
            f"/fixtures/providers/{path}#L{line}"
        )
        quote = fixture_quote(path, line, record_id)
        assert quote in page.locator("#detail blockquote").inner_text()
        assert page.locator("#demo").evaluate("el => el.scrollWidth <= el.clientWidth")
        action.click()
        page.locator("#remove").click()
        assert not page.locator("#matches .saved").count()
    field.fill("no such session")
    assert matches.count() == 0
    page.locator("#detail button.source").click()
    assert matches.count() == len(FIXTURES)
    page.locator("#reset").click()
    assert field.input_value() == query


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.getenv("CHROMIUM_PATH"))
        for width in (360, 1280):
            tab = browser.new_page(viewport={"width": width, "height": 850}, offline=True,
                                   reduced_motion="reduce")
            errors = []
            tab.on("pageerror", lambda err: errors.append(str(err)))
            check(tab, False)
            check(tab, True)
            assert not errors, errors
            tab.close()
        browser.close()
        print("Chinese and English demo checks passed.")
