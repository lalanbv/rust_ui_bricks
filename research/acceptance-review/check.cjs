'use strict';
const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright-core');
const dir = path.resolve(__dirname, '../../target');
const review = pathToFileURL(path.join(dir, 'distribution/驗收盤點.html')).href;

/// <summary>逐頁檢查完整清單，避免換頁時重複或跳過資料。頁內結果由使用者可見的摘要讀取。</summary>
async function countUnique(page, expected) {
    const rows = new Set();
    while (true) {
        const labels = await page.locator('summary').allTextContents();
        for (const label of labels) {
            assert.ok(!rows.has(label), label);
            rows.add(label);
        }
        if (await page.isDisabled('#next')) {break;}
        await page.locator('#next').click();
        assert.equal(await page.evaluate(() => {return document.activeElement.id;}), 'results');
    }
    assert.equal(rows.size, expected);
    await page.locator('#back').click();
    assert.ok(await page.isEnabled('#next'));
    await page.locator('#reset').click();
}

/// <summary>在兩種尺寸實際操作篩選器、鍵盤與分頁，並拒絕任何額外連線與網頁錯誤。</summary>
async function inspect(browser, width, scheme) {
    const page = await browser.newPage({viewport:{width, height:900}, colorScheme:scheme, offline:true});
    const issues=[];
    page.on('pageerror', error => {issues.push(error.message);});
    page.on('console', line => {if (line.type()==='error') {issues.push(line.text());}});
    page.on('request', request => {if (request.url()!==review) {issues.push(request.url());}});
    await page.goto(review);
    assert.deepEqual(issues, []);
    assert.deepEqual(await page.locator('.facts b').allTextContents(), ['140 / 445','305','445','36']);
    assert.match(await page.textContent('#count'), /89 種元件.+445 筆/);
    if (width>1000) {await countUnique(page,445);}
    await page.selectOption('#proof','待補證據');
    assert.match(await page.textContent('#count'),/64 種元件.+305 筆/);
    await page.selectOption('#host','GTK4');
    assert.match(await page.textContent('#count'), /共 64 筆/);
    await page.selectOption('#category','表單');
    await page.fill('#query','多行文字區');
    assert.equal(await page.locator('summary').count(),1);
    await page.locator('summary').press('Enter');
    assert.match(await page.textContent('details[open] dl'),/目前沒有登錄可重跑流程/);
    await page.fill('#query','查無此操作');
    assert.equal(await page.textContent('#count'),'沒有符合的條目');
    assert.ok(await page.isDisabled('#next') && await page.isDisabled('#back'));
    await page.click('#reset');
    await page.selectOption('#proof','有對應流程');
    assert.match(await page.textContent('#count'), /40 種元件.+140 筆/);
    await page.fill('#query','quote_and_seat');
    assert.match(await page.textContent('#count'),/2 種元件.+2 筆/);
    await page.locator('summary').first().press('Enter');
    assert.match(await page.textContent('details[open] dl'),/展廳 · .+quote_and_seat.+待驗收/);
    await page.fill('#query','數字步進器');
    assert.match(await page.textContent('#count'),/1 種元件.+5 筆/);
    await page.locator('summary').first().press('Enter');
    assert.match(await page.textContent('details[open] dl'),/增至四筆再減回三筆.+待驗收/);
    await page.fill('#query','2414');
    assert.match(await page.textContent('#count'),/2 種元件.+10 筆/);
    await page.locator('summary').first().press('Space');
    assert.match(await page.textContent('details[open] dl'),/PK-2414.+待驗收/);
    await page.screenshot({path:path.join(dir,'review-'+width+'.png')});
    await checkWidth(page);
    await page.click('#openScreens');
    assert.equal(await page.evaluate(()=>{return document.activeElement.id;}),'screenPicker');
    const pixelSizes=[[1180,1910],[2240,1760],[2240,1520],[2240,1520],[2240,1640],[2240,1380],[2240,1520],[1520,1440],[1520,1440],[1520,1440],[1520,1440],[680,800],[680,800],[680,800],[680,800]];
    assert.equal(await page.locator('#screenPicker option').count(),pixelSizes.length);
    for(const [index,size] of pixelSizes.entries()){
        await page.selectOption('#screenPicker',String(index));
        const actual=await page.locator('#screenImage').evaluate(async img=>{
            await img.decode();
            const viewer=img.closest('dialog');
            return [img.naturalWidth,img.naturalHeight,viewer.scrollWidth-viewer.clientWidth];
        });
        assert.deepEqual(actual,[...size,0]);
    }
    await page.keyboard.press('Escape');
    await page.waitForSelector('#viewer',{state:'hidden'});
    await page.waitForFunction(()=>{return document.activeElement.id==='openScreens';});
    assert.equal(await page.inputValue('#query'),'2414');
    await page.click('#openScreens');
    await page.click('#closeScreens');
    assert.ok(await page.isHidden('#viewer'));
    await page.click('#cases');
    assert.match(await page.textContent('#count'),/共 36 筆/);
    assert.ok(await page.isHidden('#host') && await page.isHidden('#proof'));
    await countUnique(page,36);
    await page.fill('#query','arch-34');
    assert.equal(await page.locator('summary').count(),1);
    await page.locator('summary').press('Enter');
    assert.match(await page.textContent('details[open]'), /清理無飢餓.+拒絕率及恢復時間.+待驗證/);
    await checkWidth(page);
    await page.click('#components');
    assert.equal(await page.inputValue('#query'),'2414');
    assert.equal(await page.inputValue('#proof'),'有對應流程');
    await page.click('#cases');
    assert.equal(await page.inputValue('#query'),'arch-34');
    await page.click('#reset');
    await page.selectOption('#category','效能');
    assert.match(await page.textContent('#count'),/共 4 筆/);
    await page.screenshot({path:path.join(dir,'cases-'+width+'.png')});
    await checkWidth(page);
    assert.deepEqual(issues,[]);
    await page.close();
    console.log('離線驗證通過',width,scheme);
}

/// <summary>展開長欄位後檢查文件沒有橫向捲動。</summary>
async function checkWidth(page) {
    const extra=await page.evaluate(() => {return document.documentElement.scrollWidth - window.innerWidth;});
    assert.equal(extra,0);
}

/// <summary>所有視窗依序操作，失敗時也同步釋放瀏覽器。</summary>
async function main() {
    const browser=await chromium.launch({executablePath:process.env.CHROMIUM_BIN,headless:true});
    try {
        await inspect(browser,1440,'light');
        await inspect(browser,320,'dark');
    } finally {
        await browser.close();
    }
}
main().catch(error => {console.error(error);process.exitCode=1;});
