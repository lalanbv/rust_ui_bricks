'use strict';
const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright-core');
const dir = path.resolve(__dirname, '../../target');
const review = pathToFileURL(path.join(dir, 'rust-ui-bricks/驗收盤點.html')).href;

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
    assert.deepEqual(await page.locator('.facts b').allTextContents(), ['445 / 445','0','0','36']);
    assert.match(await page.textContent('#count'), /89 種元件.+445 筆/);
    if (width>1000) {
        await countUnique(page,445);
        const verified=await page.evaluate(async()=>{
            // PNG 解碼後按原生畫布相同的位元組順序計算 FNV-1a。高低 32 位分開以免失去精度。
            const canvas=document.createElement('canvas');
            canvas.width=560;
            canvas.height=620;
            const ctx=canvas.getContext('2d',{willReadFrequently:true});
            let count=0;
            for (const [key,frame] of Object.entries(data.frames)){
                for(const [i,png] of frame.images.entries()){
                    const image=new Image();
                    image.src='data:image/png;base64,'+png;
                    await image.decode();
                    ctx.clearRect(0,0,560,620);
                    ctx.drawImage(image,0,0);
                    const rgba=ctx.getImageData(0,0,560,620).data;
                    let hi=0xcbf29ce4,lo=0x84222325;
                    for(let j=0;j<rgba.length;j++){
                        lo=(lo^rgba[j])>>>0;
                        hi=(Math.imul(hi,435)+Math.imul(lo,256)+Math.floor((lo*435)/4294967296))>>>0;
                        lo=Math.imul(lo,435)>>>0;
                    }
                    const digest=hi.toString(16).padStart(8,'0')+lo.toString(16).padStart(8,'0');
                    if(digest!==frame.hashes[i]){throw new Error(key+' 畫布 '+i+' 不符');}
                    count++;
                }
            }
            return count;
        });
        assert.ok(verified===0||verified===356);
        console.log('核對 '+verified+' 張元件畫布');
    }
    await page.selectOption('#proof','待補證據');
    assert.equal(await page.textContent('#count'),'沒有符合的條目');
    assert.equal(await page.locator('summary').count(),0);
    await page.selectOption('#proof','有對應流程');
    await page.selectOption('#host','GTK4');
    assert.match(await page.textContent('#count'), /共 89 筆/);
    await page.selectOption('#category','表單');
    await page.fill('#query','多行文字區');
    assert.equal(await page.locator('summary').count(),1);
    await page.locator('summary').press('Enter');
    assert.match(await page.textContent('details[open] dl'),/旅程備註.+山景.+明暗操作通過/);
    await page.fill('#query','查無此操作');
    assert.equal(await page.textContent('#count'),'沒有符合的條目');
    assert.ok(await page.isDisabled('#next') && await page.isDisabled('#back'));
    await page.click('#reset');
    await page.selectOption('#proof','有對應流程');
    assert.match(await page.textContent('#count'), /89 種元件.+445 筆/);
    await page.fill('#query','quote_and_seat');
    assert.match(await page.textContent('#count'),/2 種元件.+2 筆/);
    await page.locator('summary').first().press('Enter');
    assert.match(await page.textContent('details[open] dl'),/展廳 · .+quote_and_seat.+明暗操作通過/);
    await page.fill('#query','數字步進器');
    assert.match(await page.textContent('#count'),/1 種元件.+5 筆/);
    await page.locator('summary').first().press('Enter');
    assert.match(await page.textContent('details[open] dl'),/增至四筆再減回三筆.+明暗操作通過/);
    await page.fill('#query','2414');
    assert.match(await page.textContent('#count'),/3 種元件.+15 筆/);
    await page.locator('summary').first().press('Space');
    assert.match(await page.textContent('details[open] dl'),/PK-2414.+明暗操作通過/);
    if(await page.evaluate(()=>data.frames['bricks.button'].images.length)){
        for (const theme of ['淺色畫布','深色畫布']){
            await page.getByRole('button',{name:theme}).click();
            assert.equal(await page.locator('details[open] .frames img').count(),2);
            await checkWidth(page);
        }
    }
    await page.screenshot({path:path.join(dir,'review-'+width+'.png')});
    await checkWidth(page);
    await page.click('#openScreens');
    assert.equal(await page.evaluate(()=>{return document.activeElement.id;}),'screenPicker');
    const pixelSizes=[[1180,1910],...Array(6).fill([2360,1520]),...Array(3).fill([900,1520])];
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
    await page.click('#rules');
    assert.match(await page.textContent('#count'), /共 423 筆/);
    if(width>1000){await countUnique(page,423);}
    await page.selectOption('#category','主題相容');
    assert.match(await page.textContent('#count'), /共 40 筆/);
    await page.fill('#query','TH-01');
    await page.locator('summary').first().press('Enter');
    assert.match(await page.textContent('details[open]'),/theme_format_and_fuzz.rs/);
    await checkWidth(page);
    await page.click('#reset');
    await page.selectOption('#category','生命週期');
    assert.match(await page.textContent('#count'), /共 56 筆/);
    for(const [id,source] of [['LC-01',/window_cleanup[.]rs/],['LC-02',/activation[.]rs/],
        ['LC-04',/submission[.]rs/],['LC-11',/dialog[.]rs/],['LC-13',/invariants[.]rs/],
        ['LC-14',/replay[.]rs/],['LC-15',/window_cleanup[.]rs/],['LC-18',/zero_gc_proof[.]rs/],
        ['LC-19',/workbench\/tests\/native[.]rs/],['LC-24',/zero_gc_proof[.]rs/],
        ['LC-27',/window_cleanup[.]rs/],['LC-28',/zero_gc_proof[.]rs/],['LC-30',/window_cleanup[.]rs/]]){
        await page.fill('#query',id);
        await page.locator('summary').first().press('Enter');
        assert.match(await page.textContent('details[open]'),source);
        await checkWidth(page);
    }
    await page.click('#reset');
    // 跨視窗和同一欄亂序回覆都有 FORM-08。展開後必須能找到新測試的原始檔及行號。
    for(const [group,ids] of [
        ['表單驗證',['FORM-01','FORM-02','FORM-04','FORM-06','FORM-08','FORM-12','FORM-13','FORM-14',
            'FORM-15','FORM-16','FORM-17','FORM-19','FORM-20','FORM-22']],
        ['生命週期',['LC-31','LC-32','LC-33','LC-34','LC-36']],
        ['公開介面',['API-02','API-22']],['不變條件',['INV-28','INV-29','INV-30']]]) {
        await page.selectOption('#category',group);
        for (const id of ids) {
            await page.fill('#query',id);
            const row = page.locator('summary').filter({hasText:id}).first();
            await row.press('Enter');
            assert.match(await page.textContent('details[open]'),/hosts\/workbench\/tests\/form_lifecycle[.]rs#\d+/);
            await checkWidth(page);
        }
        await page.click('#reset');
    }
    await page.selectOption('#category','搜尋單選');
    assert.match(await page.textContent('#count'), /共 24 筆/);
    for(const [id, source] of [['CMB-06', /combobox_delivery\.rs/], ['CMB-15', /combobox-contract-lab\/src\/lib\.rs/],
        ['CMB-16', /combobox_selection\.rs/], ['CMB-17', /combobox_selection\.rs/],
        ['CMB-18', /combobox_selection\.rs/], ['CMB-19', /bricks-egui\/tests\/input\.rs/],
        ['CMB-20', /bricks-egui\/tests\/input\.rs/], ['CMB-21', /bricks-egui\/tests\/input\.rs/],
        ['CMB-22', /bricks-egui\/tests\/input\.rs/], ['CMB-23', /combobox_selection\.rs/], ['CMB-24', /station_filter\.rs/]]){
        await page.fill('#query',id);
        await page.locator('summary').first().press('Enter');
        assert.match(await page.textContent('details[open]'),source);
        await checkWidth(page);
    }
    await page.click('#cases');
    assert.equal(await page.inputValue('#category'),'效能');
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
