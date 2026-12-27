'use strict';
const {chromium} = require('playwright-core');
const {createHash} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const {pathToFileURL} = require('node:url');

/// <summary>從原始向量標誌取第一幀。各倍率直接由向量輸出，禁用網路及動畫計時差異。</summary>
async function render() {
    const browser = await chromium.launch({executablePath:process.env.CHROMIUM_BIN});
    const files = new Map();
    try {
        for (const name of ['mark', 'mark-dark', 'mark-app']) {
            const file = path.join(__dirname, '..', name+'.svg');
            files.set('../'+name+'.svg',fs.readFileSync(file));
            for (const size of (name==='mark-app' ? [16,32,64,128,256,512,1024] : [128])) {
                const page = await browser.newPage({offline:true, viewport:{width:128,height:128},deviceScaleFactor:size/128});
                await page.goto(pathToFileURL(file).href);
                await page.evaluate(() => {
                    for (const animation of document.getAnimations()) {
                        animation.pause();
                        animation.currentTime=0;
                    }
                });
                const bytes = await page.screenshot({omitBackground:true,scale:'device'});
                if (bytes.readUInt32BE(16)!==size || bytes.readUInt32BE(20)!==size || bytes[25]!==6) {
                    throw new Error('輸出尺寸或透明通道異常 '+name+' '+size);
                }
                files.set(name+(size===128?'':'-'+size)+'.png',bytes);
                await page.close();
            }
        }
    } finally {
        await browser.close();
    }
    const checks=[];
    for (const [name,bytes] of files) {
        if (name.endsWith('.png')) {fs.writeFileSync(path.join(__dirname,name),bytes);}
        checks.push(createHash('sha256').update(bytes).digest('hex')+'  '+name);
    }
    fs.writeFileSync(path.join(__dirname,'SHA256SUMS'),checks.join('\n')+'\n');
}
render().catch(error => {console.error(error);process.exitCode=1;});
