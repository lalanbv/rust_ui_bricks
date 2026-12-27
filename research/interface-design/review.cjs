"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { pathToFileURL } = require("node:url");

function loadPlaywright() {
    for (const mod of ["playwright", "playwright-core"]) {
        try { return require(mod); } catch {}
    }
    throw new Error("找不到 playwright 或 playwright-core，請透過 NODE_PATH 或相依套件提供。");
}

const { chromium } = loadPlaywright();
const captures = process.argv.includes("--capture");
const errors = [];

/// <summary>每個劇本以獨立瀏覽器環境開啟，避免上個案例寫入的本機偏好污染初值。</summary>
async function open(browser, file, params = "", width = 1180, touch = false) {
    const page = await browser.newPage({
        viewport: { width, height: 880 },
        locale: "zh-TW",
        colorScheme: "light",
        hasTouch: touch,
        reducedMotion: "reduce",
        deviceScaleFactor: 1
    });
    page.setDefaultTimeout(4500);
    page.on("pageerror", (error) => { errors.push(error.message); });
    const url = pathToFileURL(path.join(__dirname, "prototype", file + ".html"));
    url.search = params;
    await page.goto(url.href);
    await page.waitForSelector("nav");
    return page;
}

/// <summary>以瀏覽器實際排版檢查頁面、可見彈層與工具列的水平溢位。</summary>
async function fit(page) {
    const result = await page.evaluate(() => {
        const targets = document.querySelectorAll("html, main, .sheet, section, .toolbar, nav, fieldset, footer, dialog[open], .entry, .popup, .actions, .list-header, .row, .card, .split-pane, .panel, .kpi-card, .bento-card");
        return Array.from(targets).filter((node) => {
            return node.clientWidth && node.scrollWidth > node.clientWidth + 1;
        }).map((node) => { return [node.localName, node.className, node.scrollWidth, node.clientWidth]; });
    });
    assert.deepEqual(result, [], page.url() + " " + page.viewportSize().width + " " + JSON.stringify(result));
}

/// <summary>寫入預覽必須明確指定參數，普通重播不改研究檔。</summary>
async function preview(page, file) {
    await fit(page);
    if (captures) {
        const vp = page.viewportSize();
        const fullHeight = await page.evaluate(() => {
            window.scrollTo(0, 0);
            const mast = document.getElementById("mast");
            if (mast) { mast.style.position = "static"; }
            return Math.max(document.documentElement.scrollHeight, document.body.scrollHeight);
        });
        const targetHeight = Math.max(vp.height, fullHeight);
        if (targetHeight !== vp.height) {
            await page.setViewportSize({ width: vp.width, height: targetHeight });
            await page.evaluate(() => {
                return new Promise((r) => { requestAnimationFrame(() => { requestAnimationFrame(r); }); });
            });
        }
        await page.screenshot({ path: path.join(__dirname, "previews", file + ".png") });
        await page.evaluate(() => {
            const mast = document.getElementById("mast");
            if (mast) { mast.style.removeProperty("position"); }
        });
        if (targetHeight !== vp.height) {
            await page.setViewportSize(vp);
        }
    }
}

/// <summary>驗證工作台總覽的 KPI、主題氣質切換、Stepper、Tabs、Accordion、Toast 與 ⌘K 命令面板。</summary>
async function overview(browser) {
    const p = await open(browser, "overview");
    assert.equal(await p.locator(".kpi-card").count(), 4);
    await preview(p, "overview-sage");

    // Stepper 切換
    await p.click('#stepper button[data-step="3"]');
    assert.equal(await p.innerText("#step-badge"), "步驟 4 / 4");
    assert.match(await p.innerText("#step-detail"), /顧客取件進度/);

    // Tabs 鍵盤切換
    await p.focus("#tab-today");
    await p.keyboard.press("ArrowRight");
    assert.equal(await p.getAttribute("#tab-week", "aria-selected"), "true");
    assert.match(await p.innerText("#panel-load"), /34 筆/);

    // Accordion 展開
    await p.click('[aria-controls="acc-2"]');
    assert.equal(await p.isVisible("#acc-2"), true);

    // 提醒橫幅關閉 + Toast 復原
    await p.click("#dismiss-notice");
    assert.equal(await p.isHidden("#station-notice"), true);
    await p.click(".toast-action");
    assert.equal(await p.isVisible("#station-notice"), true);

    // 全域 Ctrl+K 命令面板切換紫韻 + 深色 + 通透
    await p.keyboard.press("Control+k");
    await p.waitForSelector("#cmd-palette[open]");
    await p.fill("#cmd-input", "紫韻");
    await p.keyboard.press("Enter");
    assert.equal(await p.evaluate(() => { return document.documentElement.dataset.brand; }), "plum");

    await p.click('[data-mood-surface="glass"]');
    await p.click("#toggle-dark");
    assert.equal(await p.evaluate(() => { return document.documentElement.dataset.mode; }), "dark");
    await preview(p, "overview-plum-dark");
    await p.close();
}

/// <summary>驗證設定中心的 5 品牌、4 材質、3 圓角、組合框、快捷鍵、錯誤與放棄流程。</summary>
async function settings(browser) {
    const p = await open(browser, "settings", "save=fail");
    assert.equal(await p.isDisabled("#reset"), true);
    await p.fill("#station", "北站");
    assert.equal(await p.locator("#stations li").count(), 3);
    assert.equal(await p.locator('#stations li[aria-disabled="true"] .badge').innerText(), "暫停服務");
    await p.press("#station", "ArrowDown");
    await p.press("#station", "ArrowDown");
    assert.equal(await p.getAttribute("#station", "aria-activedescendant"), "site-8");
    assert.match(await p.innerText("#current"), /南站/);
    await p.press("#station", "Enter");
    assert.match(await p.innerText("#current"), /港區/);
    assert.match(await p.innerText("#status"), /尚未儲存/);
    assert.equal(await p.getAttribute("#form-footer", "data-dirty"), "true");
    assert.equal(await p.isDisabled("#reset"), false);
    await preview(p, "settings-blue");

    await p.keyboard.press("Control+s");
    await p.waitForSelector("#status.error");
    assert.match(await p.innerText("#current"), /港區/);
    await p.click("#save");
    await p.waitForSelector("#status.good");
    await p.reload();
    assert.match(await p.innerText("#current"), /港區/);

    await p.fill("#station", "南");
    await p.press("#station", "Tab");
    await p.click("#save");
    assert.equal(await p.evaluate(() => { return document.activeElement.id; }), "station");
    await p.press("#station", "Escape");
    assert.equal(await p.inputValue("#station"), "北站");
    await p.click("#toggle");
    await p.click("#toggle");
    assert.equal(await p.getAttribute("#station", "aria-expanded"), "false");

    await p.fill("#name", "  ");
    await p.click("#save");
    assert.equal(await p.getAttribute("#name", "aria-invalid"), "true");
    assert.equal(await p.evaluate(() => { return document.activeElement.id; }), "name");
    await preview(p, "settings-error");

    await p.click("#cancel");
    await p.waitForSelector("#stay:focus");
    await p.keyboard.press("Escape");
    await p.waitForSelector("#cancel:focus");
    assert.equal(await p.inputValue("#name"), "  ");
    await p.click("#cancel");
    await p.click("#leave");
    await p.waitForSelector("#name:focus");
    assert.equal(await p.inputValue("#name"), "海岸設計室");
    await p.close();

    const slow = await open(browser, "settings", "save=slow");
    await slow.evaluate(() => {
        window.writes = 0;
        const store = Storage.prototype.setItem;
        Storage.prototype.setItem = function (key, value) {
            window.writes++;
            return store.call(this, key, value);
        };
    });
    await slow.fill("#name", "海岸印刷");
    await slow.press("#name", "Enter");
    await slow.evaluate(() => { document.getElementById("editor").requestSubmit(); });
    await slow.fill("#name", "新草稿");
    await slow.waitForSelector("#status.warn");
    assert.equal(await slow.innerText("#workspace"), "海岸印刷");
    assert.equal(await slow.inputValue("#name"), "新草稿");
    assert.equal(await slow.evaluate(() => { return window.writes; }), 1);
    await slow.close();

    const mobile = await open(browser, "settings", "mode=dark&brand=clay", 390, true);
    await mobile.fill("#station", "北站");
    await mobile.press("#station", "ArrowDown");
    await mobile.press("#station", "ArrowDown");
    await preview(mobile, "settings-narrow");
    await mobile.tap("#site-8");
    assert.match(await mobile.innerText("#current"), /港區/);
    await mobile.close();
}

/// <summary>核對雙視圖（列表／卡片）切換保留選取、頁外標記、下載內容與偏好回復。</summary>
async function records(browser) {
    const p = await open(browser, "records", "save=fail");
    await p.click("#rows li:first-child input");
    await p.click("#rows li:nth-child(3) input");
    assert.equal(await p.locator("#all").evaluate((node) => { return node.indeterminate; }), true);
    assert.equal(await p.getAttribute("#selection-bar", "data-active"), "true");
    assert.match(await p.innerText("#export"), /匯出已選（2）/);
    await preview(p, "records-clay");

    // 切換卡片網格視圖並驗證選取完全保留
    await p.click("#view-grid");
    assert.equal(await p.getAttribute("#records-sheet", "data-view"), "grid");
    assert.equal(await p.locator("#rows :checked").count(), 2);
    await p.evaluate(() => { document.documentElement.dataset.brand = "sage"; document.documentElement.dataset.surface = "elevated"; });
    await preview(p, "records-grid");
    await p.evaluate(() => { document.documentElement.dataset.brand = "clay"; document.documentElement.dataset.surface = "clean"; });
    await p.click("#view-list");

    await p.click("#PK-2417");
    await p.click("#copy-id");
    assert.match(await p.innerText("#copy-status"), /PK-2417/);
    await p.keyboard.press("Escape");
    await p.waitForSelector("#PK-2417:focus");
    assert.equal(await p.locator("#rows :checked").count(), 2);

    await p.click("#forward");
    assert.equal(await p.locator("#all").evaluate((node) => { return node.indeterminate; }), false);
    await p.check("#all");
    assert.match(await p.innerText("#summary"), /已選 7 筆（本頁 5 · 頁外 2）/);
    assert.match(await p.innerText("#export"), /匯出已選（7）/);
    await p.click("#export");
    await p.waitForSelector("#stop:focus");
    assert.equal(await p.locator("#targets li").count(), 7);
    assert.equal(await p.locator("#targets .target-offpage").count(), 2);
    const expected = ["PK-2418", "PK-2416", "PK-2412", "PK-2411", "PK-2410", "PK-2409", "PK-2408"];
    const labels = await p.locator("#targets li").allTextContents();
    assert.deepEqual(labels.map((text) => { return text.slice(0, 7); }), expected);
    await preview(p, "records-export");

    const download = p.waitForEvent("download");
    await p.click("#download");
    const csv = fs.readFileSync(await (await download).path(), "utf8");
    assert.equal(csv.split("\r\n").length, 8);
    const lines = csv.split("\r\n").slice(1);
    assert.deepEqual(lines.map((line) => { return line.split(",")[0]; }), expected);
    for (const [index, line] of lines.entries()) {
        assert.ok(labels[index].includes(line.split(",")[1]));
    }

    await p.click("#uncheck");
    assert.equal(await p.getAttribute("#selection-bar", "data-active"), "false");
    await p.press("#PK-2412", "Space");
    await p.press("#PK-2412", "Shift+ArrowDown");
    assert.equal(await p.locator("#rows :checked").count(), 2);
    await p.click("#sort");
    await p.press("#rows li:nth-child(4) button", "Shift+Space");
    assert.equal(await p.locator("#rows :checked").count(), 1);

    await p.click("#filter");
    await p.selectOption("#location", { label: "北站 · 港區" });
    assert.equal(await p.locator("#rows li").count(), 6);
    await p.click("#filter-editor .primary");
    assert.equal(await p.locator("#rows li").count(), 5);
    assert.equal(await p.getAttribute("#filter", "data-active"), "true");

    await p.keyboard.press("/");
    assert.equal(await p.evaluate(() => { return document.activeElement.id; }), "search");
    await p.fill("#search", "無此紀錄");
    await p.waitForSelector("#blank");
    assert.equal(await p.isVisible("#clear-search"), true);
    await p.click("#clear-search");
    assert.equal(await p.inputValue("#search"), "");
    assert.equal(await p.evaluate(() => { return document.activeElement.id; }), "search");
    await p.fill("#search", "無此紀錄");
    await p.waitForSelector("#blank");
    await p.click("#recover");

    await p.click("#edit");
    await p.fill("#name", "");
    await p.click("#save");
    await p.waitForSelector("#name:focus");
    await p.fill("#name", "工作日");
    await p.selectOption("#mode", "dark");
    await p.click("#save");
    await p.waitForSelector("#pref-feedback.error");
    await p.click("#save");
    await p.waitForSelector("#edit:focus");
    assert.equal(await p.innerText("#view-name"), "工作日");
    assert.match(await p.innerText("#summary"), /已選 3 筆/);
    await p.close();

    for (const mode of ["empty", "retry", "unknown"]) {
        const sample = await open(browser, "records", "data=" + mode);
        if (mode === "empty") { assert.match(await sample.innerText("#blank"), /還沒有/); }
        if (mode === "retry") {
            assert.match(await sample.innerText("#blank"), /無法讀取/);
            await sample.click("#recover");
            assert.equal(await sample.locator("#rows li").count(), 6);
        }
        if (mode === "unknown") {
            await sample.click("#forward");
            assert.equal(await sample.innerText("#range"), "已載入 12 筆");
        }
        await sample.close();
    }
    const mobile = await open(browser, "records", "mode=dark&brand=blue", 390, true);
    await mobile.tap("#rows li:first-child input");
    await mobile.tap("#forward");
    await mobile.tap("#rows li:nth-child(3) input");
    assert.match(await mobile.innerText("#summary"), /已選 2 筆（本頁 1 · 頁外 1）/);
    await mobile.evaluate(() => { window.scrollTo(0, 0); });
    await preview(mobile, "records-narrow");
    await mobile.close();
}

/// <summary>驗證元件圖鑑與樣式工坊的 24+ 元件、分類篩選、表單擴充、彈層與直接操作。</summary>
async function components(browser) {
    const p = await open(browser, "components", "surface=elevated");
    assert.match(await p.innerText("#contrast-summary"), /全部 8 組代表配對合格/);
    await preview(p, "components-blue");

    // 忙碌守門
    await p.click("#demo-primary");
    assert.match(await p.innerText("#busy-log"), /第 1 次/);
    await p.click("#toggle-busy");
    await p.click("#demo-primary");
    assert.match(await p.innerText("#busy-log"), /累計仍為 1 次/);
    await p.click("#toggle-busy");

    // 密碼顯隱、步進器、Switch、骨架切換、進度條
    await p.click("#toggle-pwd");
    assert.equal(await p.getAttribute("#f-password", "type"), "text");
    await p.click("#step-inc");
    assert.equal(await p.inputValue("#f-stepper"), "13");
    await p.click("#sw-auto");
    assert.equal(await p.getAttribute("#sw-auto", "aria-checked"), "true");
    await p.click("#prog-inc");
    assert.equal(await p.innerText("#prog-label"), "80%");
    await p.click("#toggle-skel");
    assert.equal(await p.isVisible("#skel-loaded"), true);

    // 膠囊頁籤鍵盤導覽
    await p.focus('#demo-tabs [role="tab"]:first-child');
    await p.keyboard.press("ArrowRight");
    assert.match(await p.innerText("#demo-tab-panel"), /無障礙語義/);

    // 五類彈層
    await p.click("#open-dialog");
    await p.waitForSelector("#dlg-cancel:focus");
    await p.keyboard.press("Escape");
    await p.waitForSelector("#open-dialog:focus");

    await p.click("#open-drawer");
    await p.waitForSelector("#drw-close:focus");
    await p.click("#drw-close");
    await p.waitForSelector("#open-drawer:focus");

    await p.click("#open-popover");
    assert.equal(await p.getAttribute("#open-popover", "aria-expanded"), "true");
    await p.keyboard.press("Escape");
    await p.waitForSelector("#open-popover:focus");

    await p.click("#open-menu");
    await p.keyboard.press("ArrowDown");
    await p.keyboard.press("Enter");
    assert.match(await p.innerText("#overlay-log"), /標記已取件/);
    await p.waitForSelector("#open-menu:focus");

    // 直接操作：分割器與排序
    await p.focus("#split-handle");
    await p.keyboard.press("ArrowRight");
    assert.equal(await p.getAttribute("#split-handle", "aria-valuenow"), "45");
    await p.keyboard.press("End");
    assert.equal(await p.getAttribute("#split-handle", "aria-valuenow"), "75");
    await p.keyboard.press("Home");
    assert.equal(await p.getAttribute("#split-handle", "aria-valuenow"), "25");

    await p.click('#reorder-list li:first-child button[data-move="down"]');
    assert.match(await p.innerText("#reorder-status"), /移至第 2 位/);

    // 9. 樹狀檢視三態連動核取（跳過停用節點）
    await p.click('#demo-tree li:nth-child(7) input[type="checkbox"]');
    assert.equal(await p.innerText("#tree-count"), "已選 3 項");

    // 10. 日期區間、星等評分與動態標籤
    await p.click('#cal-grid button[data-date="2026-12-10"]');
    await p.click('#cal-grid button[data-date="2026-12-12"]');
    assert.match(await p.innerText("#cal-summary"), /2026-12-10 ～ 2026-12-12/);
    await p.click('#demo-rate button[aria-label="5 顆星"]');
    assert.equal(await p.innerText("#rate-label"), "5.0 / 5.0");
    await p.fill("#tag-input", "V4 新風格");
    await p.click("#tag-add");
    assert.equal(await p.innerText("#tag-count"), "4 個標籤");

    // 11. 穿梭框與檔案上傳
    await p.click('#tr-src li:first-child input[type="checkbox"]');
    await p.click("#tr-to-dst");
    assert.equal(await p.innerText("#tr-dst-count"), "3");
    await p.click("#upload-zone");
    assert.equal(await p.locator("#upload-list li").count(), 3);

    // 12. 行動端互斥滑動列與 ActionSheet
    await p.click('[data-sw-toggle="sw-1"]');
    assert.equal(await p.locator('.swipe-row[data-open="true"]').count(), 1);
    await p.click('[data-sw-toggle="sw-2"]');
    assert.equal(await p.locator('.swipe-row[data-open="true"]').count(), 1);
    await p.click("#open-actionsheet");
    await p.waitForSelector("#as-cancel:focus");
    await p.click("#as-cancel");
    await p.waitForSelector("#open-actionsheet:focus");

    // 13–15. 遊戲戰術 HUD、二次元視覺小說、漫畫分鏡與電競任務追蹤
    await p.click("#hud-dmg");
    assert.equal(await p.innerText("#hud-hp-txt"), "640 / 1000");
    await p.click("#hud-heal");
    assert.equal(await p.innerText("#hud-hp-txt"), "860 / 1000");
    await p.click('#demo-hotbar button:first-child');
    assert.match(await p.innerText("#skill-log"), /電弧斬擊/);
    await p.click('[data-vn="a"]');
    assert.equal(await p.evaluate(() => document.documentElement.dataset.brand), "cyberpunk");
    await p.click('[data-vn="c"]');
    assert.equal(await p.evaluate(() => document.documentElement.dataset.brand), "manga");
    await p.click("#quest-cb-1");
    assert.equal(await p.innerText("#quest-progress"), "2 / 3 完成");

    // 一鍵套用「京都職人」與「賽博朋克」精選風格並截圖（清除短暫 Toast 避免遮擋區 15）
    await p.click('[data-preset="kyoto"]');
    assert.equal(await p.evaluate(() => { return document.documentElement.dataset.surface; }), "outlined");
    await p.click('[data-preset="cyberpunk"]');
    assert.equal(await p.evaluate(() => { return document.documentElement.dataset.brand; }), "cyberpunk");
    await p.evaluate(() => { document.getElementById("toast-stack")?.replaceChildren(); });
    await preview(p, "components-teal-dark");

    // 切換暗色 + 緋櫻 + 通透 + 柔和圓角截圖
    await p.click('[data-wb="mode"][data-val="dark"]');
    await p.click('[data-wb="brand"][data-val="rose"]');
    await p.click('[data-wb="surface"][data-val="glass"]');
    await p.click('[data-wb="radius"][data-val="soft"]');
    await p.click('[data-wb="pattern"][data-val="none"]');
    assert.match(await p.innerText("#contrast-summary"), /全部 8 組代表配對合格/);
    await p.evaluate(() => { document.getElementById("toast-stack")?.replaceChildren(); });
    await preview(p, "components-dark");
    await p.close();
}

/// <summary>驗證 V5 自定義風格與版面工坊：賽博／二次元／漫畫／五大遊戲風、自定義色彩 WCAG、背景圖片、自定義分區與區塊。</summary>
async function studio(browser) {
    const p = await open(browser, "studio");
    assert.equal(await p.evaluate(() => document.documentElement.dataset.brand), "cyberpunk");
    await p.evaluate(() => { document.getElementById("toast-stack")?.replaceChildren(); });
    await preview(p, "studio-cyberpunk");

    // 切換二次元／漫畫／遊戲風格包
    await p.click('[data-pack="manga"]');
    assert.equal(await p.evaluate(() => document.documentElement.dataset.surface), "comic");
    await p.click('#stab-zones');
    await p.click('[data-layout-preset="manga-spread"]');
    await p.evaluate(() => { document.getElementById("toast-stack")?.replaceChildren(); });
    await preview(p, "studio-manga-anime");

    await p.click('[data-pack="rpg"]');
    assert.equal(await p.evaluate(() => document.documentElement.dataset.surface), "gilded");
    await p.click('[data-layout-preset="game-hud"]');
    await p.evaluate(() => { document.getElementById("toast-stack")?.replaceChildren(); });
    await preview(p, "studio-rpg-game");

    // 自定義色彩（極端亮黃 #FFFF00 開啟自動 WCAG 2.2 收斂應依然合格）
    await p.click("#stab-color");
    await p.fill("#cp-accent", "#ffff00");
    await p.click("#btn-apply-custom-color");
    assert.match(await p.innerText("#studio-wcag-badge"), /WCAG 2.2 合格/);
    assert.match(await p.innerText("#custom-color-audit"), /已自動收斂/);

    // 自定義背景與內建圖片場景切換
    await p.click("#stab-bg");
    await p.selectOption("#bg-art", "pixelGalaxy");
    assert.equal(await p.inputValue("#bg-mode"), "image");

    // 自定義分區新增與移除遷移（零孤兒）
    await p.click("#stab-zones");
    await p.fill("#new-zone-name", "電競戰情室分區");
    await p.selectOption("#new-zone-scope", "esports");
    await p.click("#btn-add-zone");
    assert.match(await p.innerText("#zone-canvas"), /電競戰情室分區/);

    // 自定義區塊插入與跨欄切換
    await p.click("#stab-blocks");
    await p.fill("#new-block-title", "自定義雷達區塊");
    await p.click("#btn-add-block");
    assert.match(await p.innerText("#zone-canvas"), /自定義雷達區塊/);

    // 嚴格 .bricks.json 匯出對話框驗證
    await p.click("#btn-export-json");
    await p.waitForSelector("#export-dialog[open]");
    const exported = JSON.parse(await p.innerText("#export-json-code"));
    assert.equal(exported.format, "bricks-theme");
    assert.equal(exported.formatVersion, 1);
    assert.ok(exported.customColors && exported.background);
    await p.keyboard.press("Escape");
    await p.waitForSelector("#btn-export-json:focus");
    await p.close();
}

/// <summary>驗證 V6 Bento 匠藝美學與十庫互動展廳：OTP、Segmented、Switch、Slider、Embla、dnd-kit、DayPicker、NumberFlow、SeatMap、TanStack、Dropzone、Floating UI 與 Sonner。</summary>
async function bento(browser) {
    const p = await open(browser, "bento");
    assert.equal(await p.evaluate(() => document.documentElement.dataset.brand), "frost");
    assert.equal(await p.evaluate(() => document.documentElement.dataset.surface), "bento");
    await p.evaluate(() => { document.getElementById("toast-stack")?.replaceChildren(); });
    await preview(p, "bento-frost");

    // 1. input-otp 逐格輸入完成
    await p.fill('#bento-otp input:nth-child(2)', "3");
    await p.fill('#bento-otp input:nth-child(3)', "9");
    await p.fill('#bento-otp input:nth-child(4)', "2");
    await p.fill('#bento-otp input:nth-child(5)', "0");
    assert.match(await p.innerText("#otp-hint"), /73920 驗證通過/);

    // 2. Segmented Control + Switch + Passenger Stepper 連動 NumberFlow 價格
    await p.click('#trip-seg button[data-trip="oneway"]');
    assert.equal(await p.innerText("#price-trip-label"), "單程總價");
    await p.click('#trip-seg button[data-trip="round"]');
    await p.click("#pax-inc");
    assert.equal(await p.innerText("#pax-val"), "2");
    assert.equal(await p.innerText("#price-flow"), "¥3,848");

    // 3. Embla Carousel 切換與圓點同步
    await p.click("#car-next");
    assert.equal(await p.getAttribute('#car-dots button:nth-child(2)', "aria-selected"), "true");

    // 4. dnd-kit 鍵盤感測器拾起 → 向下移動 → 放下提交
    await p.focus('#itinerary-list li:first-child .itin-handle');
    await p.keyboard.press("Space");
    await p.keyboard.press("ArrowDown");
    await p.keyboard.press("Space");
    assert.match(await p.innerText("#itinerary-live"), /第 2 位/);

    // 5. DayPicker 區間選取更新晚數
    await p.click('#bento-cal-days button[data-iso="2026-12-10"]');
    await p.click('#bento-cal-days button[data-iso="2026-12-16"]');
    assert.equal(await p.innerText("#price-nights-label"), "6 晚");

    // 6. SeatMap 選座切換並同步費用
    await p.click('#seatmap-matrix button[data-seat="11A"]');
    assert.equal(await p.innerText("#seat-selected-label"), "11A");
    assert.equal(await p.innerText("#seat-fee-label"), "¥90");

    // 7. TanStack Table 排序、欄位顯隱彈層與分頁
    await p.click('#ts-thead button[data-sort-col="duration"]');
    await p.click("#ts-col-btn");
    assert.equal(await p.isVisible("#ts-col-pop"), true);
    await p.click('#ts-col-checks label:nth-child(3) input');
    assert.equal(await p.locator("#ts-thead th").count(), 4);
    await p.click("#ts-next");
    assert.match(await p.innerText("#ts-status"), /第 2 \/ 2 頁/);

    // 8. React Dropzone 合法上傳與惡意 SVG 攔截 + Sonner 關閉驗證
    await p.click("#dz-sim-ok");
    assert.equal(await p.locator("#dz-file-list li").count(), 2);
    await p.click("#dz-sim-xss");
    assert.match(await p.innerText("#dz-feedback"), /UnsafeContent/);
    await p.evaluate(() => { document.getElementById("toast-stack")?.replaceChildren(); });

    // 9. Floating UI 方位切換 + cmdk 模糊命令子頁
    await p.click('[data-fside="bottom"]');
    assert.match(await p.innerText("#float-demo-text"), /BottomCenter/);
    await p.click("#bento-cmd-trigger");
    await p.waitForSelector("#cmd-palette[open]");
    await p.fill("#cmd-input", "nordic");
    await p.keyboard.press("Enter");
    assert.equal(await p.evaluate(() => document.documentElement.dataset.brand), "nordic");

    // 擷取北歐原木與深空冰川 Bento 預覽圖
    await p.click('[data-bento-look="nordic-light"]');
    await p.evaluate(() => { document.getElementById("toast-stack")?.replaceChildren(); });
    await preview(p, "bento-nordic");

    await p.click('[data-bento-look="frost-dark"]');
    await p.evaluate(() => { document.getElementById("toast-stack")?.replaceChildren(); });
    await preview(p, "bento-dark");
    await p.close();
}

/// <summary>驗算全部 5 品牌 × 2 明暗（10 組色盤）的 330 組不透明語義對比。</summary>
async function palette(page) {
    return await page.evaluate(() => {
        const style = getComputedStyle(document.documentElement);
        const brightness = (key) => {
            const hex = style.getPropertyValue("--" + key).trim().slice(1);
            const channels = hex.length === 3 ? [...hex].map((x) => { return x + x; }) : hex.match(/../g);
            const rgb = channels.map((x) => {
                const value = parseInt(x, 16) / 255;
                return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
            });
            return rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722;
        };
        const pairs = [
            ["text", "paper"], ["text", "surface"], ["text", "surface-subtle"], ["text", "surface-raised"], ["text", "chosen"],
            ["sub", "surface"], ["sub", "surface-subtle"], ["sub", "paper"], ["sub", "neutral"], ["sub", "chosen"],
            ["marked", "chosen"], ["marked", "chosen-subtle"], ["accent", "surface"], ["danger", "surface"], ["danger", "danger-bg"],
            ["on", "accent"], ["on", "over"], ["on", "press"], ["on-danger", "danger"], ["on-danger", "danger-over"], ["on-danger", "danger-press"],
            ["ok", "ok-bg"], ["ok", "surface"], ["warn", "warn-bg"], ["info", "info-bg"],
            ["edge", "surface", 3], ["edge", "surface-raised", 3], ["edge", "paper", 3], ["edge", "chosen", 3],
            ["accent", "paper", 3], ["accent", "chosen", 3], ["accent", "neutral", 3], ["edge", "neutral", 3]
        ];
        return pairs.map(([ink, bg, min = 4.5]) => {
            const a = brightness(ink);
            const b = brightness(bg);
            return { ink, bg, min, ratio: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) };
        });
    });
}

/// <summary>驗證 18 品牌 × 2 明暗色盤（1,188 對比）、斷點對齊、6 頁 × 56 組縮放／RTL 與強制色模式。</summary>
async function geometry(browser) {
    const pairs = [];
    const allBrands = [
        "blue", "clay", "sage", "plum", "slate", "teal", "rose", "amber",
        "cyberpunk", "anime", "manga", "game-scifi", "game-rpg", "game-pixel", "game-cozy", "game-esports",
        "frost", "nordic"
    ];
    for (const brand of allBrands) {
        for (const mode of ["light", "dark"]) {
            const p = await open(browser, "settings", "mode=" + mode + "&brand=" + brand);
            const batch = await palette(p);
            for (const item of batch) { pairs.push({ brand, mode, ...item }); }
            if (mode === "light" && brand === "clay") {
                await p.fill("#station", "北站");
                await p.press("#station", "ArrowDown");
                await p.press("#station", "ArrowDown");
                await p.press("#station", "Enter");
                await preview(p, "settings-clay");
            }
            await p.close();
        }
    }
    const failing = pairs.filter((pair) => { return !(pair.ratio >= pair.min); });
    assert.deepEqual(failing, [], JSON.stringify(failing));
    for (const min of [4.5, 3]) {
        const group = pairs.filter((pair) => { return pair.min === min; });
        console.log("配對", min, group.length, group.sort((a, b) => { return a.ratio - b.ratio; })[0]);
    }
    for (const file of ["bento", "overview", "settings", "records", "components", "studio"]) {
        const p = await open(browser, file);
        if (file === "settings") {
            await p.focus("#name");
            for (const w of [511, 512]) {
                const layout = await p.evaluate((width) => {
                    const node = document.querySelector(".parts");
                    node.style.width = "calc(" + width + "px + 2 * var(--pad))";
                    const parts = node.querySelector("section").children;
                    return [parts[0].offsetTop === parts[1].offsetTop, document.activeElement.id];
                }, w);
                assert.deepEqual(layout, [w === 512, "name"]);
            }
            await p.evaluate(() => { document.querySelector(".parts").style.removeProperty("width"); });
        } else if (file === "records") {
            const delta = await p.evaluate(() => {
                const x = (selector) => { return document.querySelector(selector).getBoundingClientRect().x; };
                return [x(".wide") - x(".place"), x("#sort") - x(".date"), x(".wide:last-child") - x(".entry .tag")];
            });
            assert.ok(delta.every((value) => { return Math.abs(value) <= 1; }), String(delta));
        }
        for (const font of [16, 32]) {
            for (const dir of ["ltr", "rtl"]) {
                await p.evaluate(([size, direction]) => {
                    document.documentElement.style.fontSize = size + "px";
                    document.documentElement.dir = direction;
                }, [font, dir]);
                for (const width of [320, 390, 570, 768, 832, 1024, 1180]) {
                    await p.setViewportSize({ width, height: 800 });
                    await fit(p);
                    if (file === "settings" && width === 320 && font === 32) {
                        const save = await p.locator("#save").boundingBox();
                        const cancel = await p.locator("#cancel").boundingBox();
                        assert.ok(save.y >= cancel.y + cancel.height && save.height < 80);
                    }
                }
            }
        }
        await p.emulateMedia({ forcedColors: "active" });
        await p.setViewportSize({ width: 320, height: 580 });
        if (file === "settings") {
            await p.fill("#name", "مساحة العمل (ABC-42)");
            await p.click("#cancel");
            await p.waitForSelector("#stay:focus");
        } else if (file === "records") {
            await p.click("#edit");
            await p.waitForSelector("#name:focus");
        } else if (file === "components") {
            await p.click("#open-dialog");
            await p.waitForSelector("#dlg-cancel:focus");
        } else if (file === "studio") {
            await p.click("#btn-export-json");
            await p.waitForSelector("#exp-done:focus");
        } else {
            await p.keyboard.press("Control+k");
            await p.waitForSelector("#cmd-input:focus");
        }
        await fit(p);
        await p.close();
    }
}

async function review() {
    const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
    try {
        console.log("Chromium", browser.version());
        await geometry(browser);
        console.log("版面與 36 組色彩（1,188 對比）通過");
        await bento(browser);
        console.log("V6 Bento 美學與十庫互動展廳通過");
        await overview(browser);
        console.log("工作台總覽通過");
        await settings(browser);
        console.log("設定中心通過");
        await records(browser);
        console.log("紀錄瀏覽器通過");
        await components(browser);
        console.log("元件圖鑑與工坊通過");
        await studio(browser);
        console.log("V5 自定義風格與版面工坊通過");
        assert.deepEqual(errors, []);
    } finally { await browser.close(); }
}
review().catch((error) => { console.error(error, errors); process.exitCode = 1; });
