"""Exercise the actual file:// bundle in offline Chromium."""
import os, json, re
from pathlib import Path
from playwright.sync_api import sync_playwright
html=Path('studio/index.html').resolve()
assert not re.search(r'https?://|fetch\s*\(|<script[^>]+src=|<link[^>]+href="(?!data:)',html.read_text(),re.I)
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.getenv('CHROMIUM_PATH'))
    page=browser.new_page(viewport={'width':1440,'height':960})
    errors=[]
    page.on('pageerror',lambda e: errors.append(str(e)))
    page.on('request',lambda r: errors.append(r.url) if r.url.startswith(('http:','https:')) else None)
    page.context.set_offline(True)
    page.goto(html.as_uri())
    page.click('#labOpen')
    def result():
        try:
            page.wait_for_selector('#labRead[data-result]',timeout=20000)
        except Exception:
            print(errors,page.inner_text('#labNote'))
            raise
        assert page.locator('#labPlot circle').count()>=4
        return json.loads(page.get_attribute('#labRead','data-result'))
    base=result()
    sliders=set()
    for i in range(5):
        page.locator('#labTabs button').nth(i).click()
        result()
        for el in page.locator('#labControls input').all():
            sliders.add(el.get_attribute('id'))
            el.press('ArrowLeft' if el.get_attribute('id')=='lab_max_usd_per_task' else 'ArrowRight')
            result()
    assert len(sliders)==9
    for i in range(5):
        page.locator('#labFaults button').nth(i).click()
        r=result()
        print(i,r['requests'],r['errors'],r['p99'],r['cost'],r['burn'],flush=True)
        assert [r['errors']>base['errors'],r['metrics']['reconnect_handshakes']>0,r['metrics']['impacted_tenant_pct']>0,r['requests']>base['requests'],(r['agent'] or {}).get('kill_switch_trips',0)>0][i]
    page.locator('#lab_max_steps').press('ArrowLeft')
    r=result()
    assert r['agent']['agent_p99_steps']==9
    link=page.url
    assert '#lab=' in link
    page.reload()
    assert result()==r and page.url==link
    assert not errors,errors
    print('Offline WASM round trip identical, 9 sliders, 5 faults, zero network requests')
    browser.close()
