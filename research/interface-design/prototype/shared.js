"use strict";

/// <summary>在目前入口讀取已掛載的具名節點。</summary>
function byId(id) { return document.getElementById(id); }
const scenario = new URLSearchParams(location.search);
const systemTheme = matchMedia("(prefers-color-scheme: dark)");
const isMac = /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent);
const modKeyLabel = isMac ? "⌘" : "Ctrl+";

const BRAND_CHOICES = [
    "blue", "clay", "sage", "plum", "slate", "teal", "rose", "amber",
    "cyberpunk", "anime", "manga", "game-scifi", "game-rpg", "game-pixel", "game-cozy", "game-esports",
    "frost", "nordic"
];
const SURFACE_CHOICES = [
    "clean", "elevated", "flat", "glass", "outlined",
    "neon", "cel", "comic", "pixel", "hud", "gilded", "bento"
];
const PATTERN_CHOICES = [
    "none", "dot-grid", "cyber-scanlines", "comic-halftone",
    "pixel-grid", "parchment-grain", "sakura-petals", "hex-mesh"
];
const RADIUS_CHOICES = ["sharp", "rounded", "soft"];
const DENSITY_CHOICES = ["comfortable", "normal", "compact"];
const MODE_CHOICES = ["light", "dark", "system"];

const paths = {
    overview: "M3 13h8V3H3v10Zm0 8h8v-6H3v6Zm10 0h8V11h-8v10Zm0-18v6h8V3h-8Z",
    settings: "M4 7h3m4 0h9M4 17h9m4 0h3M11 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0M17 17a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
    records: "M6 4h12a2 2 0 0 1 2 2v14H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2ZM8 4v16m4-11h4m-4 4h3",
    gallery: "M4 5h7v6H4ZM13 5h7v4h-7ZM13 11h7v8h-7ZM4 13h7v6H4Z",
    office: "M3 21h18M5 21V4h10v17m0-12h4v12M9 8h2m-2 4h2m-2 4h2",
    reset: "M4 4v6h6M4 10a8 8 0 1 1 1.5 7",
    pin: "M20 10c0 5-8 12-8 12S4 15 4 10a8 8 0 1 1 16 0ZM15 10a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
    down: "m6 9 6 6 6-6",
    up: "m6 15 6-6 6 6",
    next: "m9 6 6 6-6 6",
    prev: "m15 6-6 6 6 6",
    check: "m5 12 4 4L19 6",
    done: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Zm-13 0 3 3 5-6",
    time: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 7v5l3 2",
    stop: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM8 12h8",
    alert: "M12 9v4m0 4h.01M10.3 3.9 2.6 17.3A2 2 0 0 0 4.3 20h15.4a2 2 0 0 0 1.7-2.7L13.7 3.9a2 2 0 0 0-3.4 0Z",
    info: "M12 16v-4m0-4h.01M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z",
    export: "M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5",
    close: "M6 6l12 12M18 6 6 18",
    search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 6 6",
    normal: "M3 5h18M3 12h18M3 19h18",
    compact: "M3 6h18M3 10h18M3 14h18M3 18h18",
    comfortable: "M3 4h18M3 12h18M3 20h18",
    filter: "M3 5h18l-7 8v6l-4 2v-8Z",
    arrow: "M12 4v16m-6-6 6 6 6-6",
    copy: "M9 9h10v11H9ZM5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1",
    grip: "M9 6h.01M9 12h.01M9 18h.01M15 6h.01M15 12h.01M15 18h.01",
    menu: "M4 7h16M4 12h16M4 17h16",
    panel: "M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Zm10 0v14",
    grid: "M4 4h6v6H4ZM14 4h6v6h-6ZM4 14h6v6H4ZM14 14h6v6h-6Z",
    list: "M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01",
    spark: "M12 3l1.9 5.3L19 10l-5.1 1.7L12 17l-1.9-5.3L5 10l5.1-1.7L12 3Z",
    eye: "M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6Zm10-2a2 2 0 1 0 0 4 2 2 0 0 0 0-4Z",
    eyeOff: "M3 3l18 18M10.6 10.7a2 2 0 0 0 2.7 2.7M9.9 5.1A10.5 10.5 0 0 1 12 5c6.5 0 10 7 10 7a18.2 18.2 0 0 1-3.3 4.3M6.2 6.3C3.6 8.2 2 12 2 12s3.5 7 10 7a9.7 9.7 0 0 0 4.5-1.1",
    plus: "M12 5v14M5 12h14",
    minus: "M5 12h14",
    command: "M18 3a3 3 0 0 0-3 3v12a3 3 0 0 0 3 3 3 3 0 0 0 3-3 3 3 0 0 0-3-3H6a3 3 0 0 0-3 3 3 3 0 0 0 3 3 3 3 0 0 0 3-3V6a3 3 0 0 0-3-3 3 3 0 0 0-3 3 3 3 0 0 0 3 3h12a3 3 0 0 0 3-3 3 3 0 0 0-3-3Z",
    sun: "M12 3v2m0 14v2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M3 12h2m14 0h2M4.9 19.1l1.4-1.4m11.4-11.4 1.4-1.4M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z",
    moon: "M21 12.8A9 9 0 1 1 11.2 3 7 7 0 0 0 21 12.8Z",
    palette: "M12 3a9 9 0 1 0 0 18h1.5a2.5 2.5 0 0 0 0-5H12a2 2 0 0 1 0-4h4.5a4.5 4.5 0 0 0 0-9H12Z",
    folder: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z",
    file: "M6 3h8l5 5v13H6ZM14 3v5h5",
    calendar: "M4 6h16v14H4ZM8 3v4m8-4v4M4 10h16",
    upload: "M12 16V4m-5 5 5-5 5 5M4 17v3h16v-3",
    star: "M12 3l2.9 5.9 6.5.9-4.7 4.6 1.1 6.5L12 17.8 6.2 20.9l1.1-6.5L2.6 9.8l6.5-.9Z",
    swap: "M7 7h12m-4-4 4 4-4 4M17 17H5m4-4-4 4 4 4",
    trash: "M4 7h16m-2 0-1 13H7L6 7m4 0V4h4v3",
    studio: "M4 4h6v6H4ZM14 4h6v6h-6ZM4 14h6v6H4ZM14 14h6v6h-6ZM10 7h4M7 10v4M17 10v4M10 17h4",
    image: "M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Zm1 11 4-4 3 3 4-5 3 6M9 9.5a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0",
    gamepad: "M6 12h4m-2-2v4m7-2h.01M18 10h.01M6 8h12a4 4 0 0 1 3.8 5.2l-1 3.2A3 3 0 0 1 18 18.5a3 3 0 0 1-2.5-1.4L14.5 15h-5l-1 2.1A3 3 0 0 1 6 18.5a3 3 0 0 1-2.8-2.1l-1-3.2A4 4 0 0 1 6 8Z",
    layers: "M12 3 3 8l9 5 9-5-9-5ZM3 12.5l9 5 9-5M3 17l9 5 9-5",
    shield: "M12 3 5 6v6c0 4.5 3 7.8 7 9 4-1.2 7-4.5 7-9V6l-7-3Z",
    trophy: "M7 4h10v4a5 5 0 0 1-10 0V4ZM7 6H4v2a3 3 0 0 0 3 3M17 6h3v2a3 3 0 0 1-3 3M12 13v5m-4 2h8",
    bento: "M4 4h7v9H4ZM13 4h7v5h-7ZM13 11h7v9h-7ZM4 15h7v5H4Z",
    plane: "M3 11.5 21 3l-5.5 18-3.8-6.2L3 11.5Zm8.7 3.3L21 3",
    cloud: "M6.5 19h11a4.5 4.5 0 0 0 .9-8.9A6 6 0 0 0 6.8 8.3 4 4 0 0 0 6.5 19Z",
    share: "M4 12v7a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-7M12 3v12m-4-8 4-4 4 4",
    ticket: "M4 7h16v3a2 2 0 0 0 0 4v3H4v-3a2 2 0 0 0 0-4V7Zm5 0v10",
    user: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7 8a7 7 0 0 1 14 0"
};

/// <summary>只繪製本檔固定圖示，語意由相鄰標籤或按鈕名稱提供。</summary>
function icon(name, extraClass = "") {
    const cls = extraClass ? "icon " + name + " " + extraClass : "icon " + name;
    return '<svg class="' + cls + '" viewBox="0 0 24 24" aria-hidden="true"><path d="' + (paths[name] || paths.info) + '"/></svg>';
}

/// <summary>確保頁面具有單一 Sonner 堆疊通知容器並發送非阻斷 Toast（支援懸停暫停計時與展開）。</summary>
function showToast(title, detail = "", tone = "info", actionLabel = "", onAction = null, opts = {}) {
    let stack = byId("toast-stack");
    if (!stack) {
        stack = document.createElement("div");
        stack.id = "toast-stack";
        stack.className = "toast-stack";
        stack.setAttribute("aria-live", "polite");
        document.body.append(stack);
    }
    const toast = document.createElement("div");
    toast.className = "toast";
    toast.dataset.tone = tone;
    const renderIcon = (t) => t === "loading"
        ? '<span class="spinner" aria-hidden="true"></span>'
        : icon(t === "ok" ? "done" : t === "warn" ? "time" : t === "danger" ? "alert" : "info", "icon-sm");

    toast.innerHTML = `
        <span class="toast-icon">${renderIcon(tone)}</span>
        <div class="toast-body">
            <span class="toast-title"></span>
            <span class="small toast-detail" ${detail ? "" : "hidden"}></span>
        </div>
        ${actionLabel ? '<button type="button" class="link small toast-action"></button>' : ""}
        <button type="button" class="quiet toast-close" aria-label="關閉通知">${icon("close", "icon-sm")}</button>`;
    toast.querySelector(".toast-title").textContent = title;
    if (detail) { toast.querySelector(".toast-detail").textContent = detail; }

    let timer = null;
    const duration = opts.duration === undefined ? 4600 : opts.duration;
    const dismiss = () => {
        if (timer) { clearTimeout(timer); timer = null; }
        toast.remove();
    };
    const armTimer = (ms) => {
        if (timer) { clearTimeout(timer); timer = null; }
        if (ms > 0) { timer = setTimeout(dismiss, ms); }
    };
    toast.addEventListener("mouseenter", () => { if (timer) { clearTimeout(timer); timer = null; } });
    toast.addEventListener("mouseleave", () => { if (toast.dataset.tone !== "loading" && duration > 0) { armTimer(2200); } });
    toast.querySelector(".toast-close").onclick = dismiss;
    if (actionLabel && onAction) {
        const actBtn = toast.querySelector(".toast-action");
        actBtn.textContent = actionLabel;
        actBtn.onclick = () => { onAction(); dismiss(); };
    }
    stack.prepend(toast);
    while (stack.childElementCount > 4) { stack.lastElementChild.remove(); }
    if (tone !== "loading" && duration > 0) { armTimer(duration); }

    return {
        dismiss,
        update(nextTitle, nextDetail, nextTone = "ok", nextDuration = 4200) {
            if (!toast.isConnected) { return; }
            toast.dataset.tone = nextTone;
            toast.querySelector(".toast-icon").innerHTML = renderIcon(nextTone);
            toast.querySelector(".toast-title").textContent = nextTitle;
            const detEl = toast.querySelector(".toast-detail");
            if (nextDetail) { detEl.textContent = nextDetail; detEl.hidden = false; }
            else { detEl.hidden = true; }
            armTimer(nextDuration);
        }
    };
}

/// <summary>Sonner Promise 通知：原地從 Loading 狀態無閃爍轉態為 Success 或 Danger。</summary>
function showPromiseToast(loadingTitle, loadingDetail, promiseOrDelayMs, onDone) {
    const handle = showToast(loadingTitle, loadingDetail, "loading", "", null, { duration: 0 });
    const run = typeof promiseOrDelayMs === "number"
        ? new Promise((r) => setTimeout(r, promiseOrDelayMs))
        : promiseOrDelayMs;
    Promise.resolve(run).then(
        (res) => {
            const msg = onDone ? onDone(null, res) : { title: "已完成", detail: "" };
            handle.update(msg.title, msg.detail || "", msg.tone || "ok", 4200);
        },
        (err) => {
            const msg = onDone ? onDone(err, null) : { title: "操作失敗", detail: String(err) };
            handle.update(msg.title, msg.detail || "", "danger", 5200);
        }
    );
    return handle;
}

/// <summary>建立共用常駐導覽列，並掛載全域 ⌘K / Ctrl+K 命令面板。</summary>
function buildHeader(page) {
    byId("mast").innerHTML = `
        <div class="bar">
            <strong class="brand" title="鑄磚 · Rust UI Bricks（鏽磚）"><img class="brand-mark" src="../../../assets/logo/mark.svg" alt="" width="34" height="34" aria-hidden="true">Rust UI Bricks</strong>
            <nav aria-label="主要導覽">
                <a href="bento.html" id="bento">${icon("bento")}Bento 展廳</a>
                <a href="overview.html" id="overview">${icon("overview")}工作台</a>
                <a href="records.html" id="records">${icon("records")}紀錄瀏覽器</a>
                <a href="settings.html" id="settings">${icon("settings")}設定中心</a>
                <a href="components.html" id="components">${icon("gallery")}元件圖鑑</a>
                <a href="studio.html" id="studio">${icon("studio")}自定義工坊</a>
            </nav>
            <div class="mast-end">
                <button type="button" id="open-cmd" class="cmd-trigger" aria-label="開啟命令面板">
                    ${icon("command", "icon-sm")}<span>快速命令</span><kbd class="kbd kbd-desktop" aria-hidden="true">${modKeyLabel}K</kbd>
                </button>
                <span class="identity" title="目前工作區">${icon("office", "icon-sm")}<bdi id="workspace">海岸設計室</bdi></span>
            </div>
        </div>`;
    const activeLink = byId(page);
    if (activeLink) {
        activeLink.setAttribute("aria-current", "page");
        activeLink.onclick = (event) => {
            if (!event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey) { event.preventDefault(); }
        };
    }
    if (scenario.get("dir") === "rtl") { document.documentElement.dir = "rtl"; }
    for (const element of document.querySelectorAll("[data-icon]")) {
        element.insertAdjacentHTML("afterbegin", icon(element.dataset.icon));
    }
    for (const element of document.querySelectorAll("[data-mod-shortcut]")) {
        element.textContent = modKeyLabel + element.dataset.modShortcut;
    }
    installCommandPalette(page);
}

/// <summary>cmdk 風格模糊子序列評分器（對齊 Rust bricks-behavior::fuzzy_match_score）。</summary>
function cmdkFuzzyScore(query, target) {
    const q = query.trim().toLocaleLowerCase();
    if (!q) { return { score: 1, positions: [] }; }
    const t = target.toLocaleLowerCase();
    let score = 10;
    let ti = 0;
    let prevPos = -1;
    let consecutive = 0;
    const positions = [];
    for (const qch of q) {
        if (/\s/.test(qch)) { continue; }
        let found = false;
        while (ti < t.length) {
            const pos = ti++;
            if (t[pos] === qch) {
                score += 16;
                if (pos === 0) { score += 40; }
                else if (/[\s\-_/.·:（）]/.test(t[pos - 1])) { score += 25; }
                if (prevPos >= 0) {
                    if (pos === prevPos + 1) {
                        consecutive++;
                        score += 18 + Math.min(consecutive, 5) * 4;
                    } else {
                        consecutive = 0;
                        score -= Math.min(pos - prevPos, 12);
                    }
                }
                prevPos = pos;
                positions.push(pos);
                found = true;
                break;
            }
        }
        if (!found) { return null; }
    }
    return { score: score + Math.max(0, 64 - target.length), positions };
}

/// <summary>全域 cmdk 命令面板（⌘K / Ctrl+K）：模糊評分、高光標記、分組與巢狀子頁（Backspace 退回）。</summary>
function installCommandPalette(currentPage) {
    if (byId("cmd-palette")) { return; }
    const dlg = document.createElement("dialog");
    dlg.id = "cmd-palette";
    dlg.setAttribute("aria-label", "快速命令面板");
    dlg.innerHTML = `
        <div class="cmd-search-bar">
            ${icon("search")}
            <span class="cmd-breadcrumb" id="cmd-crumb" hidden></span>
            <input type="search" id="cmd-input" placeholder="搜尋頁面、切換主題或表面風格…" autocomplete="off" aria-label="搜尋快速命令">
            <button type="button" class="quiet icon-btn" id="cmd-close" aria-label="關閉命令面板">${icon("close", "icon-sm")}</button>
        </div>
        <ul class="cmd-list" id="cmd-list" role="listbox" aria-label="可用命令"></ul>
        <div class="cmd-footer">
            <span>↑ ↓ 選擇 · Enter 執行 · Backspace 退回子頁 · Esc 關閉</span>
            <span class="mono">Rust UI Bricks V6 · cmdk</span>
        </div>`;
    document.body.append(dlg);

    let pageStack = [];
    const pageNames = { brands: "18 套品牌色系", surfaces: "12 種表面材質" };

    const commands = [
        { page: "", group: "前往頁面", id: "go-bento", label: "前往 Bento 美學展廳（十庫互動 × 差旅儀表）", keywords: "bento travel sonner cmdk dnd otp numberflow embla daypicker dropzone floating tanstack", icon: "bento", hint: "V6", run: () => { if (currentPage !== "bento") { location.assign("bento.html"); } } },
        { page: "", group: "前往頁面", id: "go-overview", label: "前往工作台總覽", keywords: "overview dashboard kpi", icon: "overview", run: () => { if (currentPage !== "overview") { location.assign("overview.html"); } } },
        { page: "", group: "前往頁面", id: "go-records", label: "前往紀錄瀏覽器", keywords: "records table list", icon: "records", run: () => { if (currentPage !== "records") { location.assign("records.html"); } } },
        { page: "", group: "前往頁面", id: "go-settings", label: "前往設定中心", keywords: "settings form combobox", icon: "settings", run: () => { if (currentPage !== "settings") { location.assign("settings.html"); } } },
        { page: "", group: "前往頁面", id: "go-components", label: "前往元件圖鑑（16 區 74 規格）", keywords: "components gallery catalog", icon: "gallery", run: () => { if (currentPage !== "components") { location.assign("components.html"); } } },
        { page: "", group: "前往頁面", id: "go-studio", label: "前往自定義工坊（色彩／背景／圖片／分區）", keywords: "studio custom theme layout", icon: "studio", run: () => { if (currentPage !== "studio") { location.assign("studio.html"); } } },
        { page: "", group: "子頁探索（cmdk 巢狀頁）", id: "sub-brands", label: "瀏覽全部 18 套品牌色盤…", keywords: "brand palette color frost nordic", icon: "palette", hint: "→", keepOpen: true, run: () => { pageStack.push("brands"); input.value = ""; renderCommands(); } },
        { page: "", group: "子頁探索（cmdk 巢狀頁）", id: "sub-surfaces", label: "瀏覽全部 12 種表面材質…", keywords: "surface bento glass neon", icon: "layers", hint: "→", keepOpen: true, run: () => { pageStack.push("surfaces"); input.value = ""; renderCommands(); } },
        { page: "", group: "即時外觀預覽", id: "mode-light", label: "切換為淺色模式", keywords: "light bright", icon: "sun", run: () => { quickStyle({ mode: "light" }, "已預覽淺色模式"); } },
        { page: "", group: "即時外觀預覽", id: "mode-dark", label: "切換為深色模式", keywords: "dark night", icon: "moon", run: () => { quickStyle({ mode: "dark" }, "已預覽深色模式"); } },
        { page: "", group: "精選主題風格包", id: "theme-bento-frost", label: "V6 冰川清透 · 匠藝 Bento（Frost + Bento）", keywords: "frost bento apple clean light", icon: "bento", hint: "V6", run: () => { quickStyle({ mode: "light", brand: "frost", surface: "bento", radius: "soft", pattern: "none" }, "已套用 V6 冰川清透 Bento 風格"); } },
        { page: "", group: "精選主題風格包", id: "theme-nordic", label: "V6 北歐原木 · 靜謐 Bento（Nordic + Bento）", keywords: "nordic craft warm stone", icon: "spark", hint: "V6", run: () => { quickStyle({ mode: "light", brand: "nordic", surface: "bento", radius: "soft", pattern: "none" }, "已套用 V6 北歐原木風格"); } },
        { page: "", group: "精選主題風格包", id: "theme-cyberpunk", label: "賽博朋克 · 霓虹夜城（Cyberpunk + Neon）", keywords: "cyberpunk neon dark", icon: "spark", run: () => { quickStyle({ mode: "dark", brand: "cyberpunk", surface: "neon", radius: "sharp", pattern: "cyber-scanlines" }, "已套用賽博朋克霓虹風格"); } },
        { page: "", group: "精選主題風格包", id: "theme-anime", label: "二次元晴空 · 賽璐璐（Anime + Cel）", keywords: "anime cel sakura", icon: "spark", run: () => { quickStyle({ mode: "light", brand: "anime", surface: "cel", radius: "soft", pattern: "sakura-petals" }, "已套用二次元賽璐璐風格"); } },
        { page: "", group: "精選主題風格包", id: "theme-manga", label: "黑白漫畫 · 網點墨韻（Manga + Comic）", keywords: "manga comic ink", icon: "spark", run: () => { quickStyle({ mode: "light", brand: "manga", surface: "comic", radius: "sharp", pattern: "comic-halftone" }, "已套用漫畫網點墨韻風格"); } },
        { page: "", group: "精選主題風格包", id: "theme-scifi", label: "科幻戰術 HUD（Sci-Fi + HUD）", keywords: "scifi hud game", icon: "gamepad", run: () => { quickStyle({ mode: "dark", brand: "game-scifi", surface: "hud", radius: "sharp", pattern: "hex-mesh" }, "已套用科幻戰術 HUD 風格"); } },
        { page: "", group: "精選主題風格包", id: "theme-rpg", label: "奇幻史詩 RPG（Fantasy + Gilded）", keywords: "rpg gilded fantasy", icon: "shield", run: () => { quickStyle({ mode: "light", brand: "game-rpg", surface: "gilded", radius: "rounded", pattern: "parchment-grain" }, "已套用奇幻史詩 RPG 風格"); } },
        { page: "", group: "精選主題風格包", id: "theme-pixel", label: "復古像素街機（8-bit Pixel）", keywords: "pixel 8bit retro", icon: "gamepad", run: () => { quickStyle({ mode: "dark", brand: "game-pixel", surface: "pixel", radius: "sharp", pattern: "pixel-grid" }, "已套用復古 8-bit 像素風格"); } },
        { page: "", group: "精選主題風格包", id: "theme-cozy", label: "治癒休閒小島（Cozy + Cel）", keywords: "cozy island mint", icon: "spark", run: () => { quickStyle({ mode: "light", brand: "game-cozy", surface: "cel", radius: "soft", pattern: "dot-grid" }, "已套用治癒休閒遊戲風格"); } },
        { page: "", group: "精選主題風格包", id: "theme-esports", label: "電競競技對戰（Esports + Neon）", keywords: "esports arena dark", icon: "trophy", run: () => { quickStyle({ mode: "dark", brand: "game-esports", surface: "neon", radius: "sharp", pattern: "hex-mesh" }, "已套用電競競技風格"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-frost", label: "品牌：冰川清透（Frost Bento）", keywords: "frost bento blue", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "frost", pattern: "none" }, "已套用冰川清透品牌預覽"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-nordic", label: "品牌：北歐原木（Nordic Craft）", keywords: "nordic green stone", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "nordic", pattern: "none" }, "已套用北歐原木品牌預覽"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-blue", label: "品牌：靛藍（Indigo）", keywords: "blue indigo", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "blue", pattern: "none" }, "已套用靛藍品牌預覽"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-clay", label: "品牌：陶土（Terracotta）", keywords: "clay warm", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "clay", pattern: "none" }, "已套用陶土品牌預覽"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-sage", label: "品牌：松綠（Forest Sage）", keywords: "sage green", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "sage", pattern: "none" }, "已套用松綠品牌預覽"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-plum", label: "品牌：紫韻（Royal Plum）", keywords: "plum purple", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "plum", pattern: "none" }, "已套用紫韻品牌預覽"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-slate", label: "品牌：墨石（Obsidian Slate）", keywords: "slate mono", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "slate", pattern: "none" }, "已套用墨石品牌預覽"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-teal", label: "品牌：海青（Oceanic Teal）", keywords: "teal ocean", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "teal", pattern: "none" }, "已套用海青品牌預覽"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-rose", label: "品牌：緋櫻（Crimson Rose）", keywords: "rose pink", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "rose", pattern: "none" }, "已套用緋櫻品牌預覽"); } },
        { page: "", group: "經典與現代品牌色系", id: "brand-amber", label: "品牌：琥珀（Warm Amber）", keywords: "amber gold", icon: "palette", alsoIn: "brands", run: () => { quickStyle({ brand: "amber", pattern: "none" }, "已套用琥珀品牌預覽"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-bento", label: "材質：匠藝 Bento（大圓角柔霧浮卡）", keywords: "bento apple card", icon: "bento", alsoIn: "", run: () => { quickStyle({ surface: "bento", radius: "soft" }, "已套用匠藝 Bento 表面材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-clean", label: "材質：澄明（Clean）", keywords: "clean", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "clean" }, "已套用澄明表面材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-elevated", label: "材質：浮雕（Elevated）", keywords: "elevated shadow", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "elevated" }, "已套用浮雕立體材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-flat", label: "材質：平實（Flat Editorial）", keywords: "flat", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "flat" }, "已套用平實極簡材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-glass", label: "材質：通透（Frosted Glass）", keywords: "glass blur", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "glass" }, "已套用通透毛玻璃材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-outlined", label: "材質：精雕（Crisp Outlined）", keywords: "outlined", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "outlined" }, "已套用精雕建築線框材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-neon", label: "材質：賽博霓虹（Neon）", keywords: "neon", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "neon" }, "已套用賽博霓虹發光材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-cel", label: "材質：二次元賽璐璐（Cel）", keywords: "cel", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "cel" }, "已套用二次元賽璐璐材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-comic", label: "材質：漫畫墨線（Comic）", keywords: "comic", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "comic" }, "已套用漫畫粗墨外框材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-pixel", label: "材質：復古像素（Pixel）", keywords: "pixel", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "pixel" }, "已套用復古 8-bit 像素材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-hud", label: "材質：戰術裝甲（HUD）", keywords: "hud", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "hud" }, "已套用科幻戰術 HUD 材質"); } },
        { page: "surfaces", group: "表面材質風格（12 種）", id: "surf-gilded", label: "材質：奇幻鎏金（Gilded）", keywords: "gilded", icon: "spark", alsoIn: "", run: () => { quickStyle({ surface: "gilded" }, "已套用奇幻鎏金雙框材質"); } }
    ];

    function quickStyle(patch, notice) {
        const root = document.documentElement.dataset;
        const next = {
            mode: patch.mode || root.mode || "light",
            brand: patch.brand || root.brand || "blue",
            density: patch.density || root.density || "normal",
            surface: patch.surface || root.surface || "clean",
            radius: patch.radius || root.radius || "rounded",
            pattern: patch.pattern !== undefined ? patch.pattern : (root.bgPattern || "none")
        };
        applyLook(next);
        window.dispatchEvent(new CustomEvent("bricks:look-preview", { detail: next }));
        showToast(notice, "透過 cmdk 快速命令即時預覽外觀。", "ok");
    }

    const input = byId("cmd-input");
    const list = byId("cmd-list");
    const crumb = byId("cmd-crumb");
    let visibleCmds = [];
    let selectedIndex = 0;

    function highlightLabel(label, positions) {
        const span = document.createElement("span");
        if (!positions || !positions.length) { span.textContent = label; return span; }
        const set = new Set(positions);
        for (let i = 0; i < label.length; i++) {
            if (set.has(i)) {
                const m = document.createElement("mark");
                m.textContent = label[i];
                span.append(m);
            } else {
                span.append(label[i]);
            }
        }
        return span;
    }

    function renderCommands() {
        const q = input.value.trim();
        const curPage = pageStack[pageStack.length - 1] || "";
        if (curPage) {
            crumb.textContent = pageNames[curPage] || curPage;
            crumb.hidden = false;
        } else {
            crumb.hidden = true;
        }
        const pool = commands.filter((c) => c.page === curPage || c.alsoIn === curPage);
        const scored = [];
        pool.forEach((c, idx) => {
            if (!q) {
                scored.push({ cmd: c, score: 1, positions: [], idx });
                return;
            }
            const mLabel = cmdkFuzzyScore(q, c.label);
            const mKw = cmdkFuzzyScore(q, (c.keywords || "") + " " + c.group);
            if (mLabel || mKw) {
                const score = Math.max(mLabel ? mLabel.score : 0, mKw ? mKw.score - 4 : 0);
                scored.push({ cmd: c, score, positions: mLabel ? mLabel.positions : [], idx });
            }
        });
        if (q) { scored.sort((a, b) => (b.score - a.score) || (a.idx - b.idx)); }
        visibleCmds = scored.map((s) => s.cmd);
        selectedIndex = 0;
        list.replaceChildren();
        let lastGroup = "";
        scored.forEach(({ cmd, positions }, idx) => {
            if (!q && cmd.group !== lastGroup) {
                lastGroup = cmd.group;
                const grp = document.createElement("li");
                grp.className = "cmd-group-label";
                grp.setAttribute("role", "presentation");
                grp.textContent = lastGroup;
                list.append(grp);
            }
            const li = document.createElement("li");
            li.setAttribute("role", "none");
            const btn = document.createElement("button");
            btn.type = "button";
            btn.className = "cmd-item";
            btn.setAttribute("role", "option");
            btn.setAttribute("aria-selected", String(idx === 0));
            btn.dataset.cmdIdx = String(idx);
            const main = document.createElement("span");
            main.className = "cmd-item-main";
            main.insertAdjacentHTML("beforeend", icon(cmd.icon, "icon-sm"));
            main.append(highlightLabel(cmd.label, positions));
            btn.append(main);
            if (cmd.hint) {
                const end = document.createElement("span");
                end.className = "cmd-item-end";
                end.innerHTML = '<kbd class="kbd">' + cmd.hint + "</kbd>";
                btn.append(end);
            }
            btn.onclick = () => {
                if (!cmd.keepOpen) { dlg.close(); }
                cmd.run();
            };
            li.append(btn);
            list.append(li);
        });
        if (!visibleCmds.length) {
            const empty = document.createElement("li");
            empty.className = "cmd-group-label";
            empty.textContent = "找不到符合的命令。";
            list.append(empty);
        }
    }

    function updateSelected(nextIdx) {
        const btns = [...list.querySelectorAll(".cmd-item")];
        if (!btns.length) { return; }
        selectedIndex = (nextIdx + btns.length) % btns.length;
        btns.forEach((b, i) => { b.setAttribute("aria-selected", String(i === selectedIndex)); });
        btns[selectedIndex].scrollIntoView({ block: "nearest" });
    }

    function openPalette() {
        if (document.querySelector("dialog[open]")) { return; }
        pageStack = [];
        input.value = "";
        renderCommands();
        showPanel(dlg, input, byId("open-cmd"));
    }

    window.bricksOpenCommandPalette = openPalette;
    byId("open-cmd").onclick = openPalette;
    byId("cmd-close").onclick = () => { dlg.close(); };
    input.oninput = renderCommands;
    input.onkeydown = (event) => {
        if (event.isComposing) { return; }
        if (event.key === "Backspace" && !input.value && pageStack.length) {
            event.preventDefault();
            pageStack.pop();
            renderCommands();
            return;
        }
        if (event.key === "ArrowDown") { event.preventDefault(); updateSelected(selectedIndex + 1); }
        else if (event.key === "ArrowUp") { event.preventDefault(); updateSelected(selectedIndex - 1); }
        else if (event.key === "Home") { event.preventDefault(); updateSelected(0); }
        else if (event.key === "End") { event.preventDefault(); updateSelected(visibleCmds.length - 1); }
        else if (event.key === "Enter" && visibleCmds[selectedIndex]) {
            event.preventDefault();
            const chosen = visibleCmds[selectedIndex];
            if (!chosen.keepOpen) { dlg.close(); }
            chosen.run();
        }
    };
    window.addEventListener("keydown", (event) => {
        if (event.isComposing) { return; }
        if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
            event.preventDefault();
            if (dlg.open) { dlg.close(); }
            else { openPalette(); }
        }
    });
}

/// <summary>明暗、品牌、材質、圓角、密度與紋理只調整呈現，保留編輯器、列鍵與焦點。</summary>
function applyLook(value) {
    const root = document.documentElement.dataset;
    root.mode = value.mode === "system" ? (systemTheme.matches ? "dark" : "light") : (value.mode || "light");
    root.brand = BRAND_CHOICES.includes(value.brand) ? value.brand : "blue";
    root.density = DENSITY_CHOICES.includes(value.density) ? value.density : "normal";
    root.surface = SURFACE_CHOICES.includes(value.surface) ? value.surface : "clean";
    root.radius = RADIUS_CHOICES.includes(value.radius) ? value.radius : "rounded";
    if (value.pattern !== undefined) {
        root.bgPattern = PATTERN_CHOICES.includes(value.pattern) ? value.pattern : "none";
    }
}

/// <summary>內建安全程式化向量美術圖庫（離線零外連、零腳本注入，供背景與圖片區塊即時使用）。</summary>
const ART_PRESETS = {
    cyberCity: {
        name: "賽博霓虹夜城",
        dataUri: "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#090a1a"/><stop offset="55%" stop-color="#191138"/><stop offset="100%" stop-color="#092136"/></linearGradient></defs><rect width="640" height="360" fill="url(#g)"/><circle cx="510" cy="86" r="54" fill="#ff2a9d" opacity=".45"/><path d="M0 280h640v80H0z" fill="#070914"/><g stroke="#4bf2ff" stroke-opacity=".28" stroke-width="1"><path d="M0 280l640 0M0 302h640M0 328h640M80 280L0 360M200 280l-60 80M320 280v80M440 280l60 80M560 280l80 80"/></g><g fill="#121633" stroke="#4bf2ff" stroke-opacity=".5"><rect x="34" y="138" width="58" height="142"/><rect x="108" y="96" width="72" height="184"/><rect x="200" y="156" width="64" height="124"/><rect x="286" y="74" width="84" height="206"/><rect x="394" y="124" width="76" height="156"/><rect x="492" y="146" width="96" height="134"/></g><g fill="#ff8cc4"><rect x="122" y="114" width="14" height="6"/><rect x="148" y="114" width="14" height="6"/><rect x="304" y="94" width="22" height="6"/><rect x="336" y="94" width="16" height="6"/></g><g fill="#4bf2ff"><rect x="304" y="116" width="48" height="4"/><rect x="410" y="144" width="40" height="5"/><rect x="50" y="162" width="26" height="5"/></g></svg>')
    },
    animeSky: {
        name: "二次元晴空雲海",
        dataUri: "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#4e7ef7"/><stop offset="58%" stop-color="#92c2ff"/><stop offset="100%" stop-color="#ffd9ee"/></linearGradient></defs><rect width="640" height="360" fill="url(#s)"/><circle cx="515" cy="76" r="36" fill="#fff7d6"/><g fill="#ffffff" opacity=".92"><ellipse cx="140" cy="240" rx="110" ry="44"/><ellipse cx="230" cy="215" rx="84" ry="48"/><ellipse cx="470" cy="250" rx="130" ry="52"/><ellipse cx="560" cy="222" rx="76" ry="42"/></g><path d="M0 300 Q180 262 340 296 T640 286 L640 360 L0 360 Z" fill="#ba246e" opacity=".18"/><g fill="#fff"><circle cx="90" cy="64" r="2.5"/><circle cx="152" cy="96" r="2"/><circle cx="340" cy="54" r="3"/></g></svg>')
    },
    mangaImpact: {
        name: "漫畫速度衝擊線",
        dataUri: "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><rect width="640" height="360" fill="#f7f6f2"/><g stroke="#141414" stroke-width="2.5" opacity=".82"><line x1="0" y1="0" x2="250" y2="150"/><line x1="80" y1="0" x2="275" y2="140"/><line x1="180" y1="0" x2="295" y2="132"/><line x1="320" y1="0" x2="320" y2="128"/><line x1="460" y1="0" x2="345" y2="132"/><line x1="560" y1="0" x2="365" y2="140"/><line x1="640" y1="0" x2="390" y2="150"/><line x1="0" y1="180" x2="230" y2="180"/><line x1="640" y1="180" x2="410" y2="180"/><line x1="0" y1="360" x2="250" y2="210"/><line x1="120" y1="360" x2="285" y2="222"/><line x1="320" y1="360" x2="320" y2="232"/><line x1="520" y1="360" x2="355" y2="222"/><line x1="640" y1="360" x2="390" y2="210"/></g><circle cx="320" cy="180" r="64" fill="#ffffff" stroke="#141414" stroke-width="4"/></svg>')
    },
    rpgCitadel: {
        name: "奇幻秘境鎏金城",
        dataUri: "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><defs><linearGradient id="r" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#1b140e"/><stop offset="60%" stop-color="#3c2a18"/><stop offset="100%" stop-color="#7a5220"/></linearGradient></defs><rect width="640" height="360" fill="url(#r)"/><circle cx="320" cy="118" r="66" fill="#f5c45e" opacity=".28"/><path d="M0 300 L140 210 L260 280 L410 185 L540 270 L640 220 L640 360 L0 360 Z" fill="#18120c"/><path d="M274 260 V152 L294 126 L314 152 V260 M326 260 V134 L348 102 L370 134 V260" fill="#2b2015" stroke="#f5c45e" stroke-width="2"/></svg>')
    },
    pixelGalaxy: {
        name: "復古 8-bit 星海",
        dataUri: "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360" shape-rendering="crispEdges"><rect width="640" height="360" fill="#0d0e1c"/><g fill="#ffe047"><rect x="64" y="48" width="8" height="8"/><rect x="192" y="96" width="8" height="8"/><rect x="448" y="64" width="12" height="12"/><rect x="544" y="128" width="8" height="8"/></g><g fill="#6ed9ff"><rect x="128" y="144" width="8" height="8"/><rect x="336" y="72" width="8" height="8"/><rect x="512" y="208" width="8" height="8"/></g><g fill="#ff8cc4"><rect x="272" y="144" width="96" height="16"/><rect x="256" y="160" width="128" height="32"/><rect x="288" y="192" width="64" height="16"/></g><g fill="#161830"><rect x="288" y="168" width="16" height="16"/><rect x="336" y="168" width="16" height="16"/></g></svg>')
    },
    scifiOrbital: {
        name: "軌道雷達矩陣",
        dataUri: "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><rect width="640" height="360" fill="#0a1016"/><g fill="none" stroke="#6ed9ff" stroke-opacity=".3"><circle cx="320" cy="180" r="56"/><circle cx="320" cy="180" r="112"/><circle cx="320" cy="180" r="168"/><line x1="120" y1="180" x2="520" y2="180"/><line x1="320" y1="12" x2="320" y2="348"/></g><path d="M320 180 L432 96 A140 140 0 0 1 460 180 Z" fill="#6ed9ff" opacity=".18"/><circle cx="392" cy="134" r="5" fill="#5ff59e"/><circle cx="256" cy="218" r="4" fill="#ff8cc4"/></svg>')
    }
};

/// <summary>WCAG 2.2 相對亮度與對比比值計算（與 Rust bricks-tokens::color 嚴格對齊）。</summary>
function bricksContrastRatio(hexA, hexB) {
    const lum = (hex) => {
        const clean = hex.trim().replace(/^#/, "");
        if (!/^[0-9a-fA-F]{3}$|^[0-9a-fA-F]{6}$/.test(clean)) { return 0; }
        const full = clean.length === 3 ? [...clean].map((c) => c + c).join("") : clean;
        const rgb = [0, 2, 4].map((i) => {
            const v = parseInt(full.slice(i, i + 2), 16) / 255;
            return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
        });
        return rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722;
    };
    const a = lum(hexA);
    const b = lum(hexB);
    return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

/// <summary>以 8 位元 sRGB 權重混合兩個 #RRGGBB 不透明色。</summary>
function bricksBlendHex(baseHex, overHex, weight255) {
    const parse = (h) => {
        const s = h.trim().replace(/^#/, "");
        return [parseInt(s.slice(0, 2), 16), parseInt(s.slice(2, 4), 16), parseInt(s.slice(4, 6), 16)];
    };
    const [r1, g1, b1] = parse(baseHex);
    const [r2, g2, b2] = parse(overHex);
    const inv = 255 - weight255;
    const ch = (a, b) => Math.round((a * inv + b * weight255) / 255).toString(16).padStart(2, "0");
    return "#" + ch(r1, r2) + ch(g1, g2) + ch(b1, b2);
}

/// <summary>由種子色確定性推導合格前景與懸停／按壓態（對應 Rust derive_custom_palette）。</summary>
function deriveAccessibleAccent(seedHex, mode, surfaceHex, autoFix) {
    const states = (hex) => mode === "dark"
        ? { accent: hex, over: bricksBlendHex(hex, "#ffffff", 28), press: bricksBlendHex(hex, "#000000", 26) }
        : { accent: hex, over: bricksBlendHex(hex, "#000000", 28), press: bricksBlendHex(hex, "#000000", 54) };
    const pickFg = (st) => {
        for (const fg of ["#ffffff", "#151e39", "#000000"]) {
            if (Math.min(bricksContrastRatio(fg, st.accent), bricksContrastRatio(fg, st.over), bricksContrastRatio(fg, st.press)) >= 4.5) {
                return fg;
            }
        }
        return null;
    };
    const ok = (hex) => {
        const st = states(hex);
        const fg = pickFg(st);
        return fg && bricksContrastRatio(hex, surfaceHex) >= 4.55 ? { ...st, on: fg } : null;
    };
    const direct = ok(seedHex);
    if (direct || !autoFix) {
        const st = states(seedHex);
        return direct || { ...st, on: bricksContrastRatio("#ffffff", seedHex) >= bricksContrastRatio("#000000", seedHex) ? "#ffffff" : "#000000", adjusted: false, pass: false };
    }
    const target = mode === "dark" ? "#f5f8ff" : "#0b1020";
    for (let step = 1; step <= 16; step++) {
        const cand = bricksBlendHex(seedHex, target, Math.min(255, step * 16));
        const res = ok(cand);
        if (res) { return { ...res, adjusted: true, pass: true }; }
    }
    const fb = mode === "dark" ? "#93c5fd" : "#1e3a8a";
    return { ...states(fb), on: mode === "dark" ? "#151e39" : "#ffffff", adjusted: true, pass: true };
}

/// <summary>測試參數只覆寫本次開啟的初值，不寫入儲存來源。</summary>
function initialValue(key, defaults) {
    let value = { surface: "clean", radius: "rounded", ...defaults };
    try {
        const saved = JSON.parse(localStorage.getItem(key));
        if (saved && typeof saved.name === "string" && saved.name.trim()) {
            value.name = saved.name;
            if ([0, 7, 8].includes(saved.station)) { value.station = saved.station; }
        }
        const choices = {
            mode: MODE_CHOICES,
            brand: BRAND_CHOICES,
            density: DENSITY_CHOICES,
            surface: SURFACE_CHOICES,
            radius: RADIUS_CHOICES
        };
        for (const [field, values] of Object.entries(choices)) {
            for (const item of [saved?.[field], scenario.get(field)]) {
                if (values.includes(item)) { value[field] = item; }
            }
        }
    } catch {
        // 儲存區不可讀時仍能預覽，真正寫入另行回報結果。
    }
    return value;
}

/// <summary>以獨立副本模擬延遲與首次失敗，呼叫端負責保留較新的草稿。</summary>
function createWriter(key) {
    let failOnce = scenario.get("save") === "fail";
    return async (snapshot) => {
        const serialized = JSON.stringify(snapshot);
        await new Promise((finish) => { setTimeout(finish, scenario.get("save") === "slow" ? 2200 : 480); });
        if (failOnce) {
            failOnce = false;
            throw new Error("暫時無法儲存。請重試。");
        }
        try { localStorage.setItem(key, serialized); }
        catch { throw new Error("無法寫入本機。請允許儲存後重試。"); }
    };
}

/// <summary>把字形叢集作為示例名稱的計數單位，避免分開計算結合符號。</summary>
function nameLength(text) {
    return Array.from(new Intl.Segmenter("zh-Hant", { granularity: "grapheme" }).segment(text)).length;
}

/// <summary>錯誤直接與欄位連結，同時顯示圖示與文案，保留可見的鍵盤焦點外環。</summary>
function fieldError(field, output, message) {
    field.setAttribute("aria-invalid", String(Boolean(message)));
    if (message) {
        output.innerHTML = icon("alert", "icon-sm");
        output.append(message);
        output.hidden = false;
    } else {
        output.textContent = "";
        output.hidden = true;
    }
}

/// <summary>以相同規則驗證工作區與檢視名稱，不更改使用者輸入。</summary>
function validateName(field, output) {
    let reason = "";
    if (!field.value.trim()) { reason = "請輸入名稱，不能只填空格。"; }
    else if (nameLength(field.value) > 24) { reason = "名稱過長，請縮短至 24 個字以內。"; }
    fieldError(field, output, reason);
    return !reason;
}

/// <summary>把偏好寫回現有表單節點，避免重新建立正在使用的文字欄。</summary>
function fillForm(form, value) {
    for (const field of ["name", "mode", "brand", "density", "surface", "radius"]) {
        const ctrl = form.elements.namedItem(field);
        if (ctrl && value[field] !== undefined) { ctrl.value = value[field]; }
    }
}

/// <summary>共用模態。優先回到觸發點，若已停用則改到可用的流程目標。</summary>
function showPanel(panel, focus, fallback) {
    const trigger = document.activeElement;
    panel.addEventListener("close", () => {
        if (!panel.open && !document.querySelector("dialog[open]")) {
            if (trigger?.isConnected && !trigger.disabled && trigger.getClientRects().length) { trigger.focus(); }
            else { fallback?.focus(); }
        }
    }, { once: true });
    panel.showModal();
    focus.focus();
}

/// <summary>判斷目前事件目標是否位於文字輸入情境，避免全域快捷鍵搶走編輯輸入。</summary>
function isEditingTarget(target) {
    if (!target) { return false; }
    const tag = target.tagName;
    return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}
