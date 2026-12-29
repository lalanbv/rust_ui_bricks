'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright-core');
const dir = path.resolve(__dirname, '../../target');
const review = pathToFileURL(path.join(dir, 'rust-ui-bricks/驗收盤點.html')).href;

/// <summary>在離線頁讀出展廳像素。取卡片內側空白帶，避開會隨字型、翻譯和應用名稱改變的文字。</summary>
async function galleryProfile(input) {
    const image=new Image();
    image.src='data:image/png;base64,'+(input===null ? data.screens[0].png : input);
    await image.decode();
    if (image.naturalWidth!==1180 || image.naturalHeight!==1910) {
        throw new Error('展廳基準須為 1180 × 1910 像素');
    }
    const canvas=document.createElement('canvas');
    canvas.width=1180;
    canvas.height=1910;
    const ctx=canvas.getContext('2d');
    ctx.drawImage(image,0,0);
    const pixels=ctx.getImageData(0,0,1180,1910).data;
    /// <summary>回傳實際像素，透明背景也會影響比對。</summary>
    function color(x,y) {
        const index=4*(1180*y+x);
        return Array.from(pixels.subarray(index,index+4)).join(',');
    }
    /// <summary>由各卡片內部雙向量測連續白色表面，包含起點與終點。</summary>
    function span(x,y,horizontal=false) {
        const white=t=>color(horizontal?t:x,horizontal?y:t)==='255,255,255,255';
        let first=horizontal?x:y;
        let last=first;
        if (!white(first)) {throw new Error('卡片缺失或內容侵入留白 '+x+','+y);}
        while (first>0 && white(first-1)) {first--;}
        while (last<(horizontal?1179:1909) && white(last+1)) {last++;}
        return [first,last];
    }
    return {
        columns:[120,440,810,1080].map(x=>span(x,240,true)),
        left:[305,585,736,920,1260].map(y=>span(33,y)),
        middle:[247,360,675,1050].map(y=>span(317,y)),
        right:[350,830].map(y=>span(744,y)),
        footer:[1340,1600].map(y=>span(717,y)),
        colors:[color(10,1080),color(30,475),color(1050,460),color(990,800)]
    };
}

/// <summary>內建基準取自圖一。可另指定本機參考圖交叉核對，檔案不寫入交付物。</summary>
async function checkGallery(page) {
    const baseline={
        columns:[[23,286],[309,713],[736,975],[996,1156]],
        left:[[230,508],[531,685],[708,786],[809,1012],[1148,1589]],
        middle:[[231,271],[295,546],[570,945],[969,1121]],
        right:[[231,511],[535,909]], footer:[[1147,1460],[1481,1787]],
        colors:['243,245,249,255','255,255,255,255','34,92,227,255','34,92,227,255']
    };
    const path=process.env.BRICKS_GALLERY_REFERENCE;
    if (path) {
        const reference=await page.evaluate(galleryProfile,fs.readFileSync(path).toString('base64'));
        assert.deepEqual(reference,baseline,'參考圖與圖一的量測位置或配色不符');
    }
    const actual=await page.evaluate(galleryProfile,null);
    assert.deepEqual(actual.colors,baseline.colors,'展廳底色、表面或品牌選取色不符');
    let maximum=0;
    // 允許圓角邊緣因光柵化相差一個像素，不將文字或標誌列入逐像素相等判定。
    for (const group of ['columns','left','middle','right','footer']) {
        const observed=actual[group].flat();
        for (const [i,edge] of baseline[group].flat().entries()) {
            const delta=Math.abs(observed[i]-edge);
            assert.ok(delta<=1,group+' 邊界 '+i+' 偏移 '+delta+' 像素');
            maximum=Math.max(maximum,delta);
        }
    }
    console.log('展廳 34 處邊界最大偏移 '+maximum+' 像素，4 處配色相符'+(path?'，本機參考圖已核對':''));
}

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

/// <summary>在暫存下載目錄驗證五種檔名與版本。每筆選擇不同結果，經正式解析器檢查後立即釋放檔案。</summary>
async function checkRecords(page,width) {
    const hosts=[['egui','Egui'],['GTK4','Gtk4'],['iced','Iced'],['GPUI','Gpui'],['Tauri','Tauri']];
    const files=[];
    await page.click('#reset');
    await page.fill('#query','bricks.dialog');
    await page.selectOption('#category','浮層');
    await page.selectOption('#proof','尚未實測');
    const inputs=page.locator('#fieldChecks input');
    const options=page.locator('#fieldChecks select');
    for(const [display,host] of hosts){
        await page.selectOption('#host',display);
        if(!await page.locator('summary').count()){continue;}
        await page.locator('summary').press('Enter');
        await page.locator('.record').press('Enter');
        assert.equal(await page.evaluate(()=>document.activeElement.id),'deviceName');
        assert.equal(await page.inputValue('#deviceName'),'');
        assert.equal(await options.count(),5);
        assert.ok(await inputs.first().isDisabled());
        assert.deepEqual(await options.evaluateAll(fields=>fields.map(f=>f.value)),Array(5).fill(''));
        await page.click('#exportRecord');
        assert.match(await page.textContent('#recordError'),/至少一項/);
        await options.first().selectOption('通過');
        await options.nth(1).selectOption('未通過');
        await page.click('#exportRecord');
        assert.equal(await page.evaluate(()=>document.activeElement.id),'deviceName');
        await page.fill('#deviceName','隔離測試 '+host);
        await page.fill('#fontName','測試字型 16');
        await page.fill('#assistive','測試工具');
        await inputs.first().fill('鍵盤測試，記錄 A');
        await inputs.nth(1).fill('讀屏\t測試');
        await page.click('#exportRecord');
        assert.equal(await inputs.nth(1).getAttribute('aria-invalid'),'true');
        await inputs.nth(1).fill('無回應，記錄 B');
        await page.keyboard.press('Escape');
        await page.waitForFunction(()=>document.activeElement.classList.contains('record'));
        await page.locator('.record').click();
        assert.equal(await inputs.nth(1).inputValue(),'無回應，記錄 B');
        assert.equal(await options.nth(1).inputValue(),'未通過');
        assert.equal(await page.locator('#observation').evaluate(el=>el.scrollWidth-el.clientWidth),0);
        if(width>1000){
            assert.equal(await page.locator('#observation').evaluate(el=>el.scrollHeight-el.clientHeight),0);
        }
        if(host==='Gtk4'){
            await page.screenshot({path:path.join(dir,'observation-'+width+'.png')});
        }
        const pending=page.waitForEvent('download');
        await page.click('#exportRecord');
        const download=await pending;
        try{
            assert.equal(download.suggestedFilename(),host+'-bricks.dialog.tsv');
            const text=fs.readFileSync(await download.path(),'utf8');
            assert.equal(text.split('\n')[1].split('\t')[0],'隔離測試 '+host);
            assert.deepEqual(text.split('\n').slice(2),['鍵盤\t通過\t鍵盤測試，記錄 A','讀屏\t未通過\t無回應，記錄 B','']);
            files.push([host,text]);
        }finally{await download.delete();}
        await page.click('#closeRecord');
        await page.waitForFunction(()=>document.activeElement.classList.contains('record'));
        await checkWidth(page);
        assert.match(await page.textContent('summary'),/尚未實測/);
        if(host==='Egui'){
            // 在同一次按鍵迴圈內重開並等待舊的關閉事件，確定它不能清除新的草稿。
            await page.evaluate(async()=>{
                const trigger=document.querySelector('details[open] .record');
                trigger.click();
                const closed=new Promise(resolve=>recordDialog.addEventListener('close',resolve,{once:true}));
                byId('closeRecord').click();
                trigger.click();
                await closed;
            });
            assert.equal(await page.inputValue('#deviceName'),'隔離測試 '+host);
            await page.click('#closeRecord');
        }
    }
    // 正式紀錄已存在時保留原檔，僅驗證尚未收件的組合。
    assert.equal(files.length,await page.evaluate(()=>data.items.filter(row=>row[0]==='bricks.dialog'&&row[13]==='尚未實測').length));
    for(const [host] of files){
        await page.selectOption('#host',hosts.find(pair=>pair[1]===host)[0]);
        await page.locator('summary').press('Enter');
        await page.locator('.record').click();
        assert.equal(await page.inputValue('#deviceName'),'隔離測試 '+host);
        await page.click('#clearRecord');
        assert.equal(await page.inputValue('#deviceName'),'');
        assert.equal(await options.first().inputValue(),'');
        await page.click('#closeRecord');
        await page.waitForFunction(()=>document.activeElement.classList.contains('record'));
    }
    execFileSync('python3',['-B','-c',`
import json,sys,verify_support
build=verify_support.fingerprint()
for host,text in json.load(sys.stdin):
    stamp=verify_support.identity("bricks.dialog",host,build)
    if verify_support.missing(stamp,text)!=verify_support.CHECKS[1:]:
        raise ValueError("未通過與未測項目未正確保留")
`],{cwd:path.join(__dirname,'../../hosts'),input:JSON.stringify(files)});
    console.log('觀察單匯出並回讀',files.length,'份，未更動原始證據');
    await page.click('#reset');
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
    const measured=await page.evaluate(()=>{
        const rows=data.items.map(row=>data.display[row[3]][row[0]]);
        return [new Set(rows.map(row=>row.layer)).size,rows.filter(row=>row.samples.length===4).length,
                rows.flatMap(row=>row.samples).length];
    });
    assert.deepEqual(measured,[5,445,1780]);
    if (width>1000) {
        await checkGallery(page);
        await countUnique(page,445);
        const verified=await page.evaluate(async()=>{
            // PNG 解碼後按原生畫布相同的位元組順序計算 FNV-1a。高低 32 位分開以免失去精度。
            const canvas=document.createElement('canvas');
            canvas.width=560;
            canvas.height=620;
            const ctx=canvas.getContext('2d',{willReadFrequently:true});
            let count=0;
            let minimum=Infinity;
            const unique=new Set();
            for (const [key,frame] of Object.entries(data.frames)){
                let before;
                if (![0,4].includes(frame.images.length)) {throw new Error(key+' 畫布缺漏');}
                let group=[];
                for(const [i,png] of frame.images.entries()){
                    const image=new Image();
                    image.src='data:image/png;base64,'+png;
                    await image.decode();
                    if (image.naturalWidth!==560 || image.naturalHeight!==620) {throw new Error(key+' 畫布尺寸不符');}
                    group.push(image);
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
                    if(unique.has(digest)){throw new Error(key+' 重複使用其他畫面');}
                    unique.add(digest);
                    // 命令、對話框和抽屜展開時會壓暗底色，只有抽屜和底部面板可貼邊。
                    const overlay=i%2===1 && ['bricks.command_palette','bricks.dialog','bricks.alert_dialog',
                        'bricks.drawer','bricks.action_sheet'].includes(key);
                    const edgeAllowed=overlay && ['bricks.drawer','bricks.action_sheet'].includes(key);
                    const base=i<2 ? [243,245,249] : [13,17,23];
                    if (!base.every((value,c)=>overlay ? rgba[c]<value : rgba[c]===value)) {
                        throw new Error(key+' 明暗底色或遮罩不符');
                    }
                    let changed=0;
                    for (let j=0;j<rgba.length;j+=4) {
                        const p=j/4;
                        if (rgba[j+3]!==255) {throw new Error(key+' 畫布未完成合成');}
                        if (!edgeAllowed && (p<2240 || p>=560*616 || p%560<4 || p%560>=556)
                                && (rgba[j]!==rgba[0] || rgba[j+1]!==rgba[1] || rgba[j+2]!==rgba[2])) {
                            throw new Error(key+' 畫布邊緣被佔用');
                        }
                        if (i%2===1 && Math.max(Math.abs(rgba[j]-before[j]), Math.abs(rgba[j+1]-before[j+1]),
                                Math.abs(rgba[j+2]-before[j+2]))>=32) {changed++;}
                    }
                    // 排除單點噪聲。兩種配色各自驗證，不允許把明暗切換當作輸入反饋。
                    if (i%2===0) {before=rgba;}
                    else {
                        const height=previewHeight(group,i>1?1:0);
                        if(overlay&&height!==620){throw new Error(key+' 遮罩被裁切');}
                        for(const picture of [before,rgba]){
                            for(let j=(height===620?620:height-20)*560*4;j<picture.length;j++){
                                if(picture[j]!==picture[j%4]){throw new Error(key+' 元件被裁切');}
                            }
                        }
                        group=[];
                        if (changed<16) {throw new Error(key+' 操作前後僅 '+changed+' 個明顯差異像素');}
                        minimum=Math.min(changed,minimum);
                    }
                    count++;
                }
            }
            return {count,minimum};
        });
        assert.ok(verified.count===0||verified.count===356);
        console.log('核對 '+verified.count+' 張元件畫布'+(verified.count?'，每次操作最少 '+verified.minimum+' 個明顯差異像素':''));
    }
    await checkRecords(page,width);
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
    assert.match(await page.textContent('details[open] dl'),/繪製讀回GSK 圖片節點 · 1120 × 1240 像素 · 4 張 · 最大通道差 [012]\/255/);
    assert.match(await page.textContent('details[open] dl'),/GTK4 0\.11\.5 · macOS 27\.3\.1 arm64.+實機觀察/);
    const expectedStatus=await page.evaluate(()=>data.items.find(row=>row[1]==='多行文字區'&&row[3]==='GTK4')[14]);
    assert.ok((await page.textContent('details[open] dl')).includes(expectedStatus));
    await checkWidth(page);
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
            const start=theme==='淺色畫布'?0:2;
            const expected=await page.locator('details[open]').evaluate((detail,index)=>{
                const host=detail.querySelector('summary strong').textContent.split('·　').pop();
                const key=detail.querySelector('summary small').textContent;
                return data.display[host][key].samples.slice(index,index+2).map(frame=>frame.pixels);
            },start);
            const labels=await page.locator('details[open] figcaption small').allTextContents();
            assert.deepEqual(labels.map(value=>value.split('指紋 ').pop()),expected);
            const expand=page.getByRole('button',{name:'顯示全圖'});
            await expand.waitFor({state:'visible'});
            const picture=page.locator('details[open] .frames img').first();
            const compact=(await picture.boundingBox()).height;
            await expand.click();
            assert.ok((await picture.boundingBox()).height>compact);
            await page.getByRole('button',{name:'收合留白'}).click();
            assert.equal((await picture.boundingBox()).height,compact);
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
    await page.fill('#query','four_presentations_preserve_one_frozen_write');
    assert.equal(await page.locator('summary').count(),1);
    await page.locator('summary').press('Enter');
    assert.equal(await page.textContent('details[open] code'),'hosts/run.zsh scenarios ARCH-01');
    assert.equal(await page.locator('.steps tbody tr').count(),8);
    assert.deepEqual(await page.locator('.steps tbody tr').nth(5).locator('td').allTextContents(),
        ['丙','3','乙','可儲存','2','1']);
    assert.equal(await page.locator('.steps tr[data-pending]').count(),2);
    assert.equal(await page.locator('.steps tbody tr').first().evaluate(row=>{
        return getComputedStyle(row).display;
    }), width<=470?'grid':'table-row');
    await checkWidth(page);
    await page.locator('details[open]').screenshot({path:path.join(dir,'scenario-'+width+'.png')});
    await page.fill('#query','one_input_one_intent_and_one_terminal');
    assert.equal(await page.locator('summary').count(),3);
    await page.fill('#query','ARCH-23');
    await page.locator('summary').press('Enter');
    assert.equal((await page.textContent('details[open] .tests')).split('\n').length,5);
    await checkWidth(page);
    await page.fill('#query','arch-34');
    assert.equal(await page.locator('summary').count(),1);
    await page.locator('summary').press('Enter');
    assert.match(await page.textContent('details[open]'), /清理無飢餓.+拒絕率及恢復時間.+待驗證/);
    assert.equal(await page.locator('details[open] .tests').count(),0);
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
    for (const id of ['INV-20','OVL-36']){
        await page.fill('#query',id);
        await page.locator('summary').filter({hasText:id}).first().press('Enter');
        assert.match(await page.textContent('details[open]'),/實機待核對.+test_distribution\.py#\d+.+只測同版證據/);
        await checkWidth(page);
    }
    await page.click('#reset');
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
    // 逐列核對來源與行號。內部單元測試只從緊貼測試標記的文件註解取得。
    await page.selectOption('#category','表單驗證');
    assert.match(await page.textContent('#count'), /共 26 筆/);
    for (const [id, source] of [
        ...['03','07','09','10','11','21','26'].map(n=>['FORM-'+n,/bricks-testkit\/tests\/form_contract[.]rs#\d+/]),
        ['FORM-18',/rust-ui-bricks\/tests\/fields[.]rs#\d+/],
        ['FORM-24',/workbench\/src\/save\/tests[.]rs#\d+/],
        ['FORM-25',/desktop\/layout_tests[.]rs#\d+/],
    ]) {
        await page.fill('#query',id);
        await page.locator('summary').filter({hasText:id}).first().press('Enter');
        assert.match(await page.textContent('details[open]'),source);
        await checkWidth(page);
    }
    await page.click('#reset');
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
    await page.click('#reset');
    await page.selectOption('#category','公開介面');
    assert.match(await page.textContent('#count'), /共 52 筆/);
    // 逐項展開直接引用，寬窄兩種視窗都核對來源和橫向溢出。
    const references = {
        activation:[1,12],form_lifecycle:[2,22],fixed_text:[3,4],dialog:[5,6,15],
        list_contract:[7,8,25,26,27,28,29,30],window_cleanup:[9,19],runtime_ledger:[10],
        invariants:[11],zero_gc_proof:[13],portable:[14],theme_format_and_fuzz:[16,17],
        recovery:[18],form_contract:[20,21,23,24],overlay_session:[31,32,33,34,35,39,40,41,42,43,44],
        anchored_geometry:[36,37,38],manipulation_contract:[45,46,47,48,49,50],
        drag_preview:[51],geometry_contract:[52]
    };
    assert.equal(new Set(Object.values(references).flat()).size,52);
    for(const [name,ids] of Object.entries(references)){
        for(const n of ids){
            const id='API-'+String(n).padStart(2,'0');
            await page.fill('#query',id);
            await page.locator('summary').filter({hasText:id}).first().press('Enter');
            assert.match(await page.textContent('details[open]'),new RegExp('/'+name+'[.]rs#[0-9]+'));
            await checkWidth(page);
        }
    }
    await page.click('#reset');
    await page.selectOption('#category','浮層');
    assert.match(await page.textContent('#count'), /共 54 筆/);
    for (const [id,source] of [
            ...['01','02','05','06','10','12','14','16','17','18','22','27','29','30','31','32','33','34','35','A','E','F','H','L','M','P','Q','R'].map(n=>['OVL-'+n,/overlay_session[.]rs#\d+/]),
            ...['20','23','24','26'].map(n=>['OVL-'+n,/anchored_geometry[.]rs#\d+/])]) {
        await page.fill('#query',id);
        await page.locator('summary').filter({hasText:id}).first().press('Enter');
        assert.match(await page.textContent('details[open]'),source);
        await checkWidth(page);
    }
    await page.click('#reset');
    await page.selectOption('#category','資料列表');
    assert.match(await page.textContent('#count'), /共 51 筆/);
    for (const [id, source] of [
            ...['03','10','11','14','15','16','17','18','20','26','29','30','32','35','36','E','I'].map(n=>['LIST-'+n,/list_policies[.]rs#\d+/]),
            ['LIST-27', /compose[.]rs#\d+/], ['LIST-O', /rows[.]rs#\d+/], ['LIST-34', /zero_gc_proof[.]rs#\d+/],
            ['LIST-13', /list_contract\.rs#\d+/], ['LIST-33', /prompts\.rs#\d+/],
            ['LIST-N', /list_contract\.rs#\d+/]]) {
        await page.fill('#query',id);
        await page.locator('summary').filter({hasText:id}).first().press('Enter');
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
