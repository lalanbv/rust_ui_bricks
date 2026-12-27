'use strict';
const assert=require('node:assert/strict');
const path=require('node:path');
const fs=require('node:fs');
const configs=new Map();
const base=path.resolve(__dirname,'../../hosts');
const tsv=file=>fs.readFileSync(path.join(base,file),'utf8').trimEnd().split(/\r?\n/).slice(1).map(line=>line.split('\t'));
const contracts=new Map(tsv('元件契約.tsv').map(([key,...fields])=>[key,fields]));
const coverage=new Map(tsv('evidence/component-coverage.tsv').map(row=>[row[6]+'/'+row[0],row]));
assert.equal(contracts.size,89);
assert.equal(coverage.size,445);
const {pathToFileURL}=require('node:url');
const {chromium}=require('playwright-core');
const out=path.resolve(__dirname,'../../target/portable-kit');
const url=pathToFileURL(path.join(out,'元件接入地圖.html')).href;
const features=['badge','button','checkbox','radio_group','select','slider','switch','text_field','textarea','password','combobox','otp_input','date_picker','date_range_picker','number_stepper','segmented_control','range_slider','rate'];

/// <summary>針對每一個框架逐一操作可見按鈕，檢查接入路徑和各層證據不會混合。</summary>
async function verify(page) {
    for (const host of ['Egui','Iced','Gtk4','Gpui','Tauri']) {
        await page.locator('[data-host="'+host+'"]').click();
        const direct=['Egui','Iced'].includes(host)?features:[];
        assert.equal(await page.locator('#direct').innerText(),String(direct.length));
        const pairs=await page.locator('#list button').evaluateAll(buttons=>buttons.map(button=>{
            button.click();
            const read=id=>document.getElementById(id).textContent;
            return [button.dataset.key,read('id'),read('sample'),read('audit'),read('owner'),read('scenario'),read('expected'),read('test'),read('step'),read('flow'),read('name')];
        }));
        assert.equal(new Set(pairs.map(row=>row[0])).size,89);
        assert.equal(pairs.length,89);
        for (const [key,id,code,audit,...contract] of pairs) {
            const pkg=direct.includes(key)?'bricks-'+host.toLowerCase():'bricks-components';
            assert.equal(id,'bricks.'+key);
            const item=pkg+'/'+key;
            if (configs.has(item)) {assert.equal(configs.get(item),code);}
            configs.set(item,code);
            assert.ok(code.includes(pkg+' = {') && code.includes('default-features = false') && code.includes('["'+key+'"]'));
            const record=coverage.get(host+'/'+id);
            assert.equal(contract.pop(),record[1]);
            assert.equal(contract.pop(),record[9]);
            const operation=contract.pop();
            if (record[10]==='—') {assert.match(operation,/尚無/);} else {assert.ok(operation.includes(record[10]));}
            assert.equal(audit,record[11]);
            const test=contract.pop();
            assert.equal(Boolean(test),direct.includes(key));
            assert.deepEqual(contract,contracts.get(key));
            assert.ok(contract.every(value=>value.trim().length>0));
            assert.equal(audit,'待驗收');
        }
        await page.locator('#level').selectOption('yes');
        assert.equal(await page.locator('#list button').count(),direct.length);
        await page.locator('#level').selectOption('flow');
        const flows=host==='Egui'?40:25;
        assert.equal(await page.locator('#list button').count(),flows);
        assert.equal(await page.locator('#flows').innerText(),String(flows));
        await page.locator('#reset').click();
    }
}

/// <summary>以兩種寬度與明暗模式檢查離線呈現、空狀態、鍵盤啟用和水平溢出。</summary>
async function run(){
    const browser=await chromium.launch({executablePath:process.env.CHROMIUM_BIN});
    try {
        for (const width of [1280,375]) {
            const page=await browser.newPage({viewport:{width,height:width===375?980:960},colorScheme:width===375?'dark':'light',offline:true});
            const failures=[];
            page.on('pageerror',error=>failures.push(error.message));
            page.on('request',req=>{if(req.url()!==url){failures.push(req.url());}});
            // 只在驗收頁以測試接收器取得複製內容，保留系統剪貼簿。
            await page.addInitScript(()=>{
                Object.defineProperty(navigator,'clipboard',{value:{writeText:async text=>{window.copied=text;}}});
            });
            await page.goto(url);
            await page.locator('#list button').first().waitFor({timeout:5000});
            await verify(page);
            await page.locator('[data-host="Iced"]').click();
            await page.locator('#q').fill('bricks.slider');
            await page.locator('#list button').press('Enter');
            assert.equal(await page.locator('#id').innerText(),'bricks.slider');
            assert.match(await page.locator('#deps').innerText(),/bricks-behavior\/slider/);
            await page.locator('#q').fill('<script>');
            assert.equal(await page.locator('#detail').isVisible(),false);
            await page.locator('#reset').click();
            await page.locator('#group').selectOption('Forms');
            assert.equal(await page.locator('#list button').count(),16);
            await page.locator('[data-key="select"]').press('Enter');
            assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth));
            await page.locator('#copy').click();
            assert.equal(await page.evaluate(()=>window.copied),await page.locator('#sample').textContent());
            assert.deepEqual(failures,[]);
            await page.screenshot({path:path.join(out,'接入地圖-'+width+'.png'),fullPage:true});
            await page.close();
            console.log(width+' 點，445 組入口、鍵盤、篩選與離線檢查通過');
        }
        assert.equal(configs.size,125);
        fs.writeFileSync(path.join(out,'map-configs.json'),JSON.stringify(Object.fromEntries(configs)));
    } finally {
        await browser.close();
    }
}
run().catch(error=>{console.error(error);process.exitCode=1;});
