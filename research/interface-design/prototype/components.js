"use strict";
buildHeader("components");

const initialState = {
    mode: scenario.get("mode") === "dark" ? "dark" : "light",
    brand: BRAND_CHOICES.includes(scenario.get("brand")) ? scenario.get("brand") : "blue",
    surface: SURFACE_CHOICES.includes(scenario.get("surface")) ? scenario.get("surface") : "clean",
    pattern: PATTERN_CHOICES.includes(scenario.get("pattern")) ? scenario.get("pattern") : "none",
    radius: RADIUS_CHOICES.includes(scenario.get("radius")) ? scenario.get("radius") : "rounded",
    density: DENSITY_CHOICES.includes(scenario.get("density")) ? scenario.get("density") : "normal",
    dir: scenario.get("dir") === "rtl" ? "rtl" : "ltr"
};
const state = { ...initialState };

function syncWorkbench() {
    applyLook(state);
    document.documentElement.dir = state.dir;
    for (const btn of document.querySelectorAll("[data-wb]")) {
        const key = btn.dataset.wb;
        btn.setAttribute("aria-pressed", String(state[key] === btn.dataset.val));
    }
    renderSwatches();
}

for (const btn of document.querySelectorAll("[data-wb]")) {
    btn.onclick = () => {
        state[btn.dataset.wb] = btn.dataset.val;
        for (const p of document.querySelectorAll("[data-preset]")) { p.setAttribute("aria-pressed", "false"); }
        syncWorkbench();
    };
}
const STYLE_PRESETS = {
    "bento-frost": { mode: "light", brand: "frost", surface: "bento", radius: "soft", density: "comfortable", pattern: "none" },
    nordic: { mode: "light", brand: "nordic", surface: "bento", radius: "soft", density: "comfortable", pattern: "none" },
    classic: { mode: "light", brand: "blue", surface: "clean", radius: "rounded", density: "normal", pattern: "none" },
    cyberpunk: { mode: "dark", brand: "cyberpunk", surface: "neon", radius: "sharp", density: "normal", pattern: "cyber-scanlines" },
    anime: { mode: "light", brand: "anime", surface: "cel", radius: "soft", density: "comfortable", pattern: "sakura-petals" },
    manga: { mode: "light", brand: "manga", surface: "comic", radius: "sharp", density: "normal", pattern: "comic-halftone" },
    scifi: { mode: "dark", brand: "game-scifi", surface: "hud", radius: "sharp", density: "compact", pattern: "hex-mesh" },
    rpg: { mode: "light", brand: "game-rpg", surface: "gilded", radius: "rounded", density: "comfortable", pattern: "parchment-grain" },
    pixel: { mode: "dark", brand: "game-pixel", surface: "pixel", radius: "sharp", density: "normal", pattern: "pixel-grid" },
    cozy: { mode: "light", brand: "game-cozy", surface: "cel", radius: "soft", density: "comfortable", pattern: "dot-grid" },
    esports: { mode: "dark", brand: "game-esports", surface: "neon", radius: "sharp", density: "compact", pattern: "hex-mesh" },
    kyoto: { mode: "light", brand: "clay", surface: "outlined", radius: "sharp", density: "comfortable", pattern: "none" },
    ocean: { mode: "dark", brand: "teal", surface: "elevated", radius: "rounded", density: "normal", pattern: "none" }
};
for (const btn of document.querySelectorAll("[data-preset]")) {
    btn.onclick = () => {
        const cfg = STYLE_PRESETS[btn.dataset.preset];
        if (!cfg) { return; }
        Object.assign(state, cfg);
        for (const p of document.querySelectorAll("[data-preset]")) { p.setAttribute("aria-pressed", String(p === btn)); }
        syncWorkbench();
        showToast("已套用精選風格", btn.textContent, "ok");
    };
}
byId("studio-reset").onclick = () => {
    Object.assign(state, { mode: "light", brand: "blue", surface: "clean", radius: "rounded", density: "normal", pattern: "none", dir: "ltr" });
    syncWorkbench();
    showToast("已重設工坊預覽", "回到預設靛藍・澄明・標準設定。", "info");
};
window.addEventListener("bricks:look-preview", (event) => {
    Object.assign(state, event.detail);
    syncWorkbench();
});

// 分類篩選膠囊
for (const btn of document.querySelectorAll("[data-cat]")) {
    btn.onclick = () => {
        const chosen = btn.dataset.cat;
        for (const b of document.querySelectorAll("[data-cat]")) {
            b.setAttribute("aria-pressed", String(b === btn));
        }
        for (const sec of document.querySelectorAll(".gallery-stack > section")) {
            sec.hidden = chosen !== "all" && sec.dataset.group !== chosen;
        }
    };
}

function contrastRatio(hexA, hexB) {
    const lum = (hex) => {
        const clean = hex.trim().slice(1);
        const channels = clean.length === 3 ? [...clean].map((x) => { return x + x; }) : clean.match(/../g);
        const rgb = channels.map((x) => {
            const v = parseInt(x, 16) / 255;
            return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
        });
        return rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.7152 * 0 + rgb[2] * 0.0722;
    };
    const a = lum(hexA);
    const b = lum(hexB);
    return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

const swatchPairs = [
    { name: "正文／表面", fg: "text", bg: "surface", min: 4.5 },
    { name: "次要文字／表面", fg: "sub", bg: "surface", min: 4.5 },
    { name: "主要動作按鈕", fg: "on", bg: "accent", min: 4.5 },
    { name: "選取文字／選取底", fg: "marked", bg: "chosen", min: 4.5 },
    { name: "已儲存回饋", fg: "ok", bg: "ok-bg", min: 4.5 },
    { name: "尚未儲存警示", fg: "warn", bg: "warn-bg", min: 4.5 },
    { name: "錯誤提示", fg: "danger", bg: "danger-bg", min: 4.5 },
    { name: "必要邊界／表面", fg: "edge", bg: "surface", min: 3.0 }
];

function renderSwatches() {
    const style = getComputedStyle(document.documentElement);
    const grid = byId("swatch-grid");
    grid.replaceChildren();
    let allPass = true;
    for (const pair of swatchPairs) {
        const fg = style.getPropertyValue("--" + pair.fg).trim();
        const bg = style.getPropertyValue("--" + pair.bg).trim();
        const ratio = contrastRatio(fg, bg);
        const ok = ratio >= pair.min;
        if (!ok) { allPass = false; }
        const card = document.createElement("div");
        card.className = "swatch";
        card.innerHTML = `
            <div class="swatch-chip" style="color:${fg};background:${bg}">
                <span>${pair.name}</span>
                <span class="mono">${ratio.toFixed(2)}:1</span>
            </div>
            <div class="swatch-meta">
                <span class="mono">${fg.toUpperCase()} / ${bg.toUpperCase()}</span>
                <span class="badge ${ok ? "badge-ok" : "badge-danger"}">${ok ? "通過" : "不足"} ≥${pair.min}</span>
            </div>`;
        grid.append(card);
    }
    const summary = byId("contrast-summary");
    summary.className = allPass ? "badge badge-ok" : "badge badge-danger";
    summary.textContent = allPass ? "全部 8 組代表配對合格" : "偵測到對比不足";
}

// 3. 按鈕忙碌守門
let demoBusy = false;
const busyToggle = byId("toggle-busy");
const demoPrimary = byId("demo-primary");
const busyLog = byId("busy-log");
let primaryClicks = 0;

busyToggle.onclick = () => {
    demoBusy = !demoBusy;
    busyToggle.textContent = demoBusy ? "結束忙碌態" : "模擬儲存中（Busy）";
    demoPrimary.setAttribute("aria-busy", String(demoBusy));
    demoPrimary.innerHTML = demoBusy
        ? '<span class="spinner" aria-hidden="true"></span><span>主要實底</span>'
        : icon("check") + "<span>主要實底</span>";
    busyLog.textContent = demoBusy
        ? "忙碌中：再次點擊「主要實底」會被守門點阻擋，按鈕尺寸與焦點保持穩定。"
        : "已恢復可操作狀態，目前共接受 " + primaryClicks + " 次有效提交。";
};
demoPrimary.onclick = () => {
    if (demoBusy) {
        busyLog.textContent = "已阻擋重複送出（忙碌守門點生效，累計仍為 " + primaryClicks + " 次）。";
        return;
    }
    primaryClicks++;
    busyLog.textContent = "已接受第 " + primaryClicks + " 次有效提交。";
};

// 4. 擴充表單：密碼顯隱、數字步進器、多行計數、Switch、半選、Chips
const pwdInput = byId("f-password");
const pwdToggle = byId("toggle-pwd");
function syncPwdToggle() {
    const shown = pwdInput.type === "text";
    pwdToggle.innerHTML = icon(shown ? "eyeOff" : "eye", "icon-sm");
    pwdToggle.setAttribute("aria-pressed", String(shown));
    pwdToggle.setAttribute("aria-label", shown ? "隱藏密碼" : "顯示密碼");
}
pwdToggle.onclick = () => { pwdInput.type = pwdInput.type === "password" ? "text" : "password"; syncPwdToggle(); };
syncPwdToggle();

const stepperInput = byId("f-stepper");
function setStepVal(next) {
    const clamped = Math.max(1, Math.min(999, next));
    stepperInput.value = String(clamped);
}
byId("step-dec").onclick = () => { setStepVal((parseInt(stepperInput.value, 10) || 1) - 1); };
byId("step-inc").onclick = () => { setStepVal((parseInt(stepperInput.value, 10) || 1) + 1); };
stepperInput.onkeydown = (event) => {
    if (event.key === "ArrowUp") { event.preventDefault(); setStepVal((parseInt(stepperInput.value, 10) || 1) + 1); }
    if (event.key === "ArrowDown") { event.preventDefault(); setStepVal((parseInt(stepperInput.value, 10) || 1) - 1); }
};

const notesEl = byId("f-notes");
notesEl.oninput = () => { byId("notes-count").textContent = nameLength(notesEl.value) + " / 120"; };

for (const sw of document.querySelectorAll('.switch:not(:disabled)')) {
    sw.onclick = () => {
        const checked = sw.getAttribute("aria-checked") === "true";
        sw.setAttribute("aria-checked", String(!checked));
    };
}
byId("indet-demo").indeterminate = true;
for (const chip of document.querySelectorAll(".demo-chip")) {
    chip.onclick = () => {
        const pressed = chip.getAttribute("aria-pressed") === "true";
        chip.setAttribute("aria-pressed", String(!pressed));
    };
}

// 5. 頁籤、分頁器、手風琴
const demoTabs = [...document.querySelectorAll('#demo-tabs [role="tab"]')];
function activateDemoTab(tab) {
    demoTabs.forEach((t) => {
        const on = t === tab;
        t.setAttribute("aria-selected", String(on));
        t.tabIndex = on ? 0 : -1;
    });
    byId("demo-tab-panel").textContent = tab.dataset.tabMsg;
}
demoTabs.forEach((tab, idx) => {
    tab.onclick = () => { activateDemoTab(tab); };
    tab.onkeydown = (event) => {
        let target = null;
        if (event.key === "ArrowRight") { target = demoTabs[(idx + 1) % demoTabs.length]; }
        else if (event.key === "ArrowLeft") { target = demoTabs[(idx - 1 + demoTabs.length) % demoTabs.length]; }
        else if (event.key === "Home") { target = demoTabs[0]; }
        else if (event.key === "End") { target = demoTabs[demoTabs.length - 1]; }
        if (target) { event.preventDefault(); activateDemoTab(target); target.focus(); }
    };
});

for (const pg of document.querySelectorAll("#demo-pager button")) {
    pg.onclick = () => {
        for (const b of document.querySelectorAll("#demo-pager button")) { b.removeAttribute("aria-current"); }
        pg.setAttribute("aria-current", "page");
    };
}

for (const btn of document.querySelectorAll("#demo-accordion .acc-trigger")) {
    btn.onclick = () => {
        const open = btn.getAttribute("aria-expanded") === "true";
        btn.setAttribute("aria-expanded", String(!open));
        byId(btn.getAttribute("aria-controls")).hidden = open;
    };
}

// 6. Toast 試發、進度條與骨架切換
const toastSamples = {
    ok: ["主題快照發佈成功", "全部 10 組明暗色盤通過 WCAG 對比檢核。"],
    info: ["已切換預覽環境", "可隨時按 ⌘K 開啟全域快速命令。"],
    warn: ["尚有未儲存變更", "切離設定頁前將先請您確認是否保留草稿。"],
    danger: ["模擬寫入失敗", "草稿已保留於本機，點擊重試可再次送出。"]
};
for (const btn of document.querySelectorAll("[data-toast-tone]")) {
    btn.onclick = () => {
        const tone = btn.dataset.toastTone;
        const [title, detail] = toastSamples[tone];
        showToast(title, detail, tone, tone === "warn" ? "檢視" : "", tone === "warn" ? () => {} : null);
    };
}

let progVal = 65;
function setProg(next) {
    progVal = Math.max(0, Math.min(100, next));
    byId("prog-label").textContent = progVal + "%";
    byId("demo-prog").setAttribute("aria-valuenow", String(progVal));
    byId("demo-prog-fill").style.setProperty("--val", progVal + "%");
}
byId("prog-dec").onclick = () => { setProg(progVal - 15); };
byId("prog-inc").onclick = () => { setProg(progVal + 15); };

let skelLoaded = false;
byId("toggle-skel").onclick = () => {
    skelLoaded = !skelLoaded;
    byId("skel-loading").hidden = skelLoaded;
    byId("skel-loaded").hidden = !skelLoaded;
    byId("toggle-skel").textContent = skelLoaded ? "切換為骨架" : "切換為實料";
};

// 7. 彈層五類示範
const overlayLog = byId("overlay-log");
const demoDialog = byId("demo-dialog");
byId("open-dialog").onclick = () => { showPanel(demoDialog, byId("dlg-cancel"), byId("open-dialog")); };
byId("dlg-cancel").onclick = () => { demoDialog.close(); overlayLog.textContent = "已取消 Dialog，焦點回到觸發按鈕。"; };
byId("x-demo-dialog").onclick = () => { demoDialog.close(); };
byId("dlg-confirm").onclick = () => { demoDialog.close(); overlayLog.textContent = "已確認發佈主題快照。"; showToast("主題快照已發佈", "所有視窗同步套用。", "ok"); };

const demoDrawer = byId("demo-drawer");
byId("open-drawer").onclick = () => { showPanel(demoDrawer, byId("drw-close"), byId("open-drawer")); };
byId("drw-close").onclick = () => { demoDrawer.close(); overlayLog.textContent = "已關閉 Drawer，焦點回到觸發按鈕。"; };
byId("x-demo-drawer").onclick = () => { demoDrawer.close(); };

const popTrigger = byId("open-popover");
const popover = byId("demo-popover");
function closePopover(restoreFocus = false) {
    if (popover.hidden) { return; }
    popover.hidden = true;
    popTrigger.setAttribute("aria-expanded", "false");
    if (restoreFocus) { popTrigger.focus(); }
}
popTrigger.onclick = () => {
    closeMenu(false);
    const opening = popover.hidden;
    popover.hidden = !opening;
    popTrigger.setAttribute("aria-expanded", String(opening));
    if (opening) { popover.querySelector("input").focus(); }
};
byId("close-popover").onclick = () => { closePopover(true); overlayLog.textContent = "已關閉 Popover。"; };
popover.onkeydown = (event) => { if (event.key === "Escape") { event.preventDefault(); closePopover(true); } };

const menuTrigger = byId("open-menu");
const menu = byId("demo-menu");
const menuItems = [...menu.querySelectorAll('[role="menuitem"]')];
function closeMenu(restoreFocus = false) {
    if (menu.hidden) { return; }
    menu.hidden = true;
    menuTrigger.setAttribute("aria-expanded", "false");
    if (restoreFocus) { menuTrigger.focus(); }
}
menuTrigger.onclick = () => {
    closePopover(false);
    const opening = menu.hidden;
    menu.hidden = !opening;
    menuTrigger.setAttribute("aria-expanded", String(opening));
    if (opening) { menuItems[0].focus(); }
};
menu.onkeydown = (event) => {
    const idx = menuItems.indexOf(document.activeElement);
    if (event.key === "Escape") { event.preventDefault(); closeMenu(true); }
    else if (event.key === "ArrowDown") { event.preventDefault(); menuItems[(idx + 1) % menuItems.length].focus(); }
    else if (event.key === "ArrowUp") { event.preventDefault(); menuItems[(idx - 1 + menuItems.length) % menuItems.length].focus(); }
    else if (event.key === "Home") { event.preventDefault(); menuItems[0].focus(); }
    else if (event.key === "End") { event.preventDefault(); menuItems[menuItems.length - 1].focus(); }
};
for (const item of menuItems) {
    item.onclick = () => {
        overlayLog.textContent = "已執行選單命令：「" + item.dataset.cmd + "」。";
        closeMenu(true);
    };
}
document.addEventListener("pointerdown", (event) => {
    if (!popover.hidden && !popover.contains(event.target) && !popTrigger.contains(event.target)) { closePopover(false); }
    if (!menu.hidden && !menu.contains(event.target) && !menuTrigger.contains(event.target)) { closeMenu(false); }
});

// 8. 直接操作：Slider, Reorder, Split Pane
const slider = byId("demo-slider");
const sliderVal = byId("slider-val");
slider.oninput = () => {
    sliderVal.textContent = slider.value + "%";
    slider.setAttribute("aria-valuetext", slider.value + "%");
};

const reorderItems = [
    { id: "st-1", label: "北站 · 港區（主取件點）" },
    { id: "st-2", label: "南站 · 南區" },
    { id: "st-3", label: "北站 · 河東區" }
];
const reorderList = byId("reorder-list");
const reorderStatus = byId("reorder-status");
let dragIndex = null;

function renderReorder(focusId = null, focusDir = null) {
    reorderList.replaceChildren();
    reorderItems.forEach((item, index) => {
        const li = document.createElement("li");
        li.className = "reorder-item";
        li.draggable = true;
        li.dataset.index = String(index);
        li.innerHTML = `
            <span class="reorder-main"><span class="reorder-grip" aria-hidden="true">${icon("grip", "icon-sm")}</span><span>${index + 1}. ${item.label}</span></span>
            <span class="reorder-btns">
                <button type="button" class="quiet" data-move="up" aria-label="將 ${item.label} 上移" ${index === 0 ? "disabled" : ""}>${icon("up", "icon-sm")}</button>
                <button type="button" class="quiet" data-move="down" aria-label="將 ${item.label} 下移" ${index === reorderItems.length - 1 ? "disabled" : ""}>${icon("down", "icon-sm")}</button>
            </span>`;
        li.querySelector('[data-move="up"]').onclick = () => { moveReorder(index, index - 1, item.id, "up"); };
        li.querySelector('[data-move="down"]').onclick = () => { moveReorder(index, index + 1, item.id, "down"); };
        li.ondragstart = () => { dragIndex = index; li.classList.add("dragging"); };
        li.ondragend = () => { dragIndex = null; li.classList.remove("dragging"); };
        li.ondragover = (event) => { event.preventDefault(); };
        li.ondrop = (event) => {
            event.preventDefault();
            if (dragIndex !== null && dragIndex !== index) { moveReorder(dragIndex, index); }
        };
        reorderList.append(li);
        if (focusId === item.id && focusDir) {
            const targetBtn = li.querySelector('[data-move="' + focusDir + '"]');
            (targetBtn && !targetBtn.disabled ? targetBtn : li.querySelector("button:not(:disabled)"))?.focus();
        }
    });
}
function moveReorder(from, to, focusId = null, focusDir = null) {
    if (to < 0 || to >= reorderItems.length) { return; }
    const [moved] = reorderItems.splice(from, 1);
    reorderItems.splice(to, 0, moved);
    reorderStatus.textContent = "已將「" + moved.label + "」移至第 " + (to + 1) + " 位。";
    renderReorder(focusId, focusDir);
}
renderReorder();

const splitPane = byId("split-pane");
const splitHandle = byId("split-handle");
const splitReadout = byId("split-readout");
let splitPercent = 40;

function setSplit(next) {
    splitPercent = Math.max(25, Math.min(75, Math.round(next)));
    splitPane.style.setProperty("--left", splitPercent + "%");
    splitHandle.setAttribute("aria-valuenow", String(splitPercent));
    splitReadout.textContent = "左欄 " + splitPercent + "% ／ 右欄 " + (100 - splitPercent) + "%";
}
splitHandle.onkeydown = (event) => {
    const rtl = document.documentElement.dir === "rtl";
    if (event.key === "ArrowLeft") { event.preventDefault(); setSplit(splitPercent + (rtl ? 5 : -5)); }
    else if (event.key === "ArrowRight") { event.preventDefault(); setSplit(splitPercent + (rtl ? -5 : 5)); }
    else if (event.key === "Home") { event.preventDefault(); setSplit(25); }
    else if (event.key === "End") { event.preventDefault(); setSplit(75); }
};
splitHandle.onpointerdown = (event) => {
    event.preventDefault();
    splitHandle.setPointerCapture(event.pointerId);
    splitHandle.classList.add("active");
    const onMove = (e) => {
        const rect = splitPane.getBoundingClientRect();
        const rtl = document.documentElement.dir === "rtl";
        const ratio = rtl ? (rect.right - e.clientX) / rect.width : (e.clientX - rect.left) / rect.width;
        setSplit(ratio * 100);
    };
    const onUp = () => {
        splitHandle.classList.remove("active");
        splitHandle.removeEventListener("pointermove", onMove);
        splitHandle.removeEventListener("pointerup", onUp);
        splitHandle.removeEventListener("pointercancel", onUp);
    };
    splitHandle.addEventListener("pointermove", onMove);
    splitHandle.addEventListener("pointerup", onUp);
    splitHandle.addEventListener("pointercancel", onUp);
};

syncWorkbench();

/* ==========================================================================
   9. 樹狀檢視與級聯核取（鏡射 Rust TreeEngine 三態與停用跳過契約）
   ========================================================================== */
const treeNodes = [
    { id: "root", parent: null, depth: 0, label: "鏽磚工作室", expanded: true, checked: false, disabled: false },
    { id: "north", parent: "root", depth: 1, label: "北區站群", expanded: true, checked: false, disabled: false },
    { id: "n-port", parent: "north", depth: 2, label: "港區站（主站）", expanded: false, checked: true, disabled: false },
    { id: "n-east", parent: "north", depth: 2, label: "河東區站", expanded: false, checked: true, disabled: false },
    { id: "n-hill", parent: "north", depth: 2, label: "山城區站（暫停服務）", expanded: false, checked: false, disabled: true },
    { id: "south", parent: "root", depth: 1, label: "南區站群", expanded: true, checked: false, disabled: false },
    { id: "s-main", parent: "south", depth: 2, label: "南站中心", expanded: false, checked: false, disabled: false }
];
const treeEl = byId("demo-tree");

function treeChildren(id) { return treeNodes.filter((n) => { return n.parent === id; }); }
function treeVisible(node) {
    let cur = node.parent;
    while (cur) {
        const p = treeNodes.find((n) => { return n.id === cur; });
        if (!p || !p.expanded) { return false; }
        cur = p.parent;
    }
    return true;
}
function treeTriState(node) {
    const kids = treeChildren(node.id).filter((k) => { return !k.disabled; });
    if (!kids.length) { return node.checked ? "checked" : "unchecked"; }
    const states = kids.map(treeTriState);
    if (states.every((s) => { return s === "checked"; })) { return "checked"; }
    if (states.every((s) => { return s === "unchecked"; })) { return "unchecked"; }
    return "indeterminate";
}
function toggleTreeNode(node) {
    if (node.disabled) { return; }
    const next = treeTriState(node) !== "checked";
    const applyDown = (n) => {
        if (n.disabled) { return; }
        n.checked = next;
        for (const child of treeChildren(n.id)) { applyDown(child); }
    };
    applyDown(node);
    renderTree(node.id);
}
function treePath(node) {
    const segs = [];
    let cur = node;
    while (cur) {
        segs.unshift(cur.label);
        cur = treeNodes.find((n) => { return n.id === cur.parent; });
    }
    return segs.join(" / ");
}
function renderTree(selectedId = "n-port") {
    treeEl.replaceChildren();
    let leafChecked = 0;
    for (const node of treeNodes) {
        if (!treeChildren(node.id).length && node.checked && !node.disabled) { leafChecked++; }
        if (!treeVisible(node)) { continue; }
        const hasKids = treeChildren(node.id).length > 0;
        const tri = treeTriState(node);
        const li = document.createElement("li");
        li.className = "tree-row" + (node.disabled ? " disabled" : "");
        li.style.setProperty("--depth", String(node.depth));
        li.setAttribute("role", "treeitem");
        li.setAttribute("aria-expanded", hasKids ? String(node.expanded) : "false");
        const expBtn = document.createElement("button");
        expBtn.type = "button";
        expBtn.className = "tree-exp" + (hasKids ? "" : " leaf");
        expBtn.setAttribute("aria-label", (node.expanded ? "收合 " : "展開 ") + node.label);
        expBtn.innerHTML = icon(node.expanded ? "down" : "next", "icon-sm");
        expBtn.onclick = () => { node.expanded = !node.expanded; renderTree(node.id); };

        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.disabled = node.disabled;
        cb.checked = tri === "checked";
        cb.indeterminate = tri === "indeterminate";
        cb.setAttribute("aria-label", "核取 " + node.label);
        cb.onchange = () => { toggleTreeNode(node); };

        const txt = document.createElement("span");
        txt.textContent = node.label;
        txt.onclick = () => { byId("cascader-path").textContent = treePath(node); };
        li.append(expBtn, cb, txt);
        treeEl.append(li);
    }
    byId("tree-count").textContent = "已選 " + leafChecked + " 項";
    const sel = treeNodes.find((n) => { return n.id === selectedId; });
    if (sel) { byId("cascader-path").textContent = treePath(sel); }
}
byId("tree-expand-all").onclick = () => {
    for (const n of treeNodes) { if (treeChildren(n.id).length) { n.expanded = true; } }
    renderTree();
};
renderTree();

/* ==========================================================================
   10. 格里曆 6×7 日期選擇器 + 星等評分 + 動態標籤
   ========================================================================== */
let calMode = "range";
let calYear = 2026;
let calMonth = 11;
let calStart = "2026-12-15";
let calEnd = "2026-12-21";

function fmtDate(y, m, d) {
    return String(y) + "-" + String(m + 1).padStart(2, "0") + "-" + String(d).padStart(2, "0");
}
function renderCalendar() {
    byId("cal-title").textContent = calYear + " 年 " + (calMonth + 1) + " 月";
    const grid = byId("cal-grid");
    grid.replaceChildren();
    const first = new Date(Date.UTC(calYear, calMonth, 1));
    const lead = (first.getUTCDay() + 6) % 7;
    for (let i = 0; i < 42; i++) {
        const dt = new Date(Date.UTC(calYear, calMonth, 1 - lead + i));
        const y = dt.getUTCFullYear();
        const m = dt.getUTCMonth();
        const d = dt.getUTCDate();
        const iso = fmtDate(y, m, d);
        const isSun = dt.getUTCDay() === 0;
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "cal-day";
        btn.textContent = String(d);
        btn.dataset.date = iso;
        if (m !== calMonth) { btn.classList.add("out"); }
        if (isSun) { btn.disabled = true; }
        const isStart = calStart === iso;
        const isEnd = calEnd === iso;
        if (isStart || isEnd) { btn.classList.add("selected"); btn.setAttribute("aria-pressed", "true"); }
        else if (calStart && calEnd && iso > calStart && iso < calEnd) { btn.classList.add("in-range"); }
        btn.onclick = () => {
            if (calMode === "single") { calStart = iso; calEnd = iso; }
            else if (calStart && !calEnd) {
                if (iso < calStart) { calEnd = calStart; calStart = iso; }
                else { calEnd = iso; }
            } else { calStart = iso; calEnd = null; }
            renderCalendar();
        };
        grid.append(btn);
    }
    byId("cal-summary").textContent = calMode === "single"
        ? "已選日期：" + (calStart || "未選") + "（週日公休停用）"
        : "已選區間：" + (calStart || "未選") + " ～ " + (calEnd || "請選結束日") + "（週日公休停用）";
}
for (const btn of document.querySelectorAll("[data-cal-mode]")) {
    btn.onclick = () => {
        calMode = btn.dataset.calMode;
        for (const b of document.querySelectorAll("[data-cal-mode]")) { b.setAttribute("aria-pressed", String(b === btn)); }
        if (calMode === "single" && calStart) { calEnd = calStart; }
        renderCalendar();
    };
}
byId("cal-prev").onclick = () => { calMonth--; if (calMonth < 0) { calMonth = 11; calYear--; } renderCalendar(); };
byId("cal-next").onclick = () => { calMonth++; if (calMonth > 11) { calMonth = 0; calYear++; } renderCalendar(); };
renderCalendar();

let rateVal = 4;
const rateRow = byId("demo-rate");
function renderRate() {
    rateRow.replaceChildren();
    for (let s = 1; s <= 5; s++) {
        const b = document.createElement("button");
        b.type = "button";
        b.className = "star-btn" + (s <= rateVal ? " lit" : "");
        b.setAttribute("role", "radio");
        b.setAttribute("aria-checked", String(s === rateVal));
        b.setAttribute("aria-label", s + " 顆星");
        b.innerHTML = icon("star", "icon-sm");
        b.onclick = () => { rateVal = s; renderRate(); };
        rateRow.append(b);
    }
    byId("rate-label").textContent = rateVal.toFixed(1) + " / 5.0";
}
renderRate();

const tags = ["0GC 核心", "WCAG 2.2", "Rust 2024"];
function renderTags() {
    const list = byId("tag-list");
    list.replaceChildren();
    tags.forEach((t, idx) => {
        const span = document.createElement("span");
        span.className = "tag-pill";
        const label = document.createElement("span");
        label.textContent = t;
        const rm = document.createElement("button");
        rm.type = "button";
        rm.setAttribute("aria-label", "移除標籤 " + t);
        rm.textContent = "×";
        rm.onclick = () => { tags.splice(idx, 1); renderTags(); };
        span.append(label, rm);
        list.append(span);
    });
    byId("tag-count").textContent = tags.length + " 個標籤";
}
function addTag() {
    const inp = byId("tag-input");
    const val = inp.value.trim();
    if (!val || tags.includes(val) || tags.length >= 8) { return; }
    tags.push(val);
    inp.value = "";
    renderTags();
}
byId("tag-add").onclick = addTag;
byId("tag-input").onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); addTag(); } };
renderTags();

/* ==========================================================================
   11. 雙欄穿梭框與檔案上傳模擬
   ========================================================================== */
const transferItems = [
    { id: "m-tree", label: "TreeEngine 樹狀級聯", side: "src", checked: false },
    { id: "m-cal", label: "CalendarEngine 純整數曆法", side: "src", checked: false },
    { id: "m-fen", label: "Fenwick 可變虛擬視口", side: "src", checked: false },
    { id: "m-mob", label: "MobileGesture 行動手勢", side: "src", checked: false },
    { id: "m-tok", label: "BricksTokens 16 色盤", side: "dst", checked: false },
    { id: "m-ovl", label: "OverlayArbiter 5 類彈層", side: "dst", checked: false }
];
function renderTransfer() {
    const srcEl = byId("tr-src");
    const dstEl = byId("tr-dst");
    srcEl.replaceChildren();
    dstEl.replaceChildren();
    let sc = 0; let dc = 0;
    for (const item of transferItems) {
        const li = document.createElement("li");
        const lb = document.createElement("label");
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.checked = item.checked;
        cb.onchange = () => { item.checked = cb.checked; };
        lb.append(cb, document.createTextNode(item.label));
        li.append(lb);
        if (item.side === "src") { srcEl.append(li); sc++; }
        else { dstEl.append(li); dc++; }
    }
    byId("tr-src-count").textContent = String(sc);
    byId("tr-dst-count").textContent = String(dc);
}
byId("tr-to-dst").onclick = () => {
    for (const it of transferItems) { if (it.side === "src" && it.checked) { it.side = "dst"; it.checked = false; } }
    renderTransfer();
};
byId("tr-to-src").onclick = () => {
    for (const it of transferItems) { if (it.side === "dst" && it.checked) { it.side = "src"; it.checked = false; } }
    renderTransfer();
};
renderTransfer();

const uploads = [
    { name: "coastal-theme.bricks.json", size: "14 KB", status: "已驗證" },
    { name: "winter-issue-cover.pdf", size: "4.2 MB", status: "已就緒" }
];
let uploadCounter = 1;
function renderUploads() {
    const ul = byId("upload-list");
    ul.replaceChildren();
    uploads.forEach((f, idx) => {
        const li = document.createElement("li");
        li.className = "upload-item";
        li.innerHTML = `<span class="inline">${icon("file", "icon-sm")}<span>${f.name}</span><small class="mono">${f.size}</small></span>
            <span class="inline"><span class="badge badge-ok">${f.status}</span><button type="button" class="quiet sm" aria-label="移除 ${f.name}">×</button></span>`;
        li.querySelector("button").onclick = () => { uploads.splice(idx, 1); renderUploads(); };
        ul.append(li);
    });
}
function triggerSampleUpload() {
    uploads.unshift({ name: "specimen-v4-" + uploadCounter++ + ".bricks-theme", size: "68 KB", status: "SHA-256 合格" });
    while (uploads.length > 4) { uploads.pop(); }
    renderUploads();
    showToast("檔案已通過驗算", "已加入待發佈資產清單。", "ok");
}
byId("upload-zone").onclick = triggerSampleUpload;
byId("upload-zone").onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); triggerSampleUpload(); } };
renderUploads();

/* ==========================================================================
   12. 空態、下拉整理模擬、互斥滑動動作列與 ActionSheet
   ========================================================================== */
byId("empty-action").onclick = () => { showToast("已建立範例草稿", "可於紀錄瀏覽器查看新印件。", "ok"); };
let pullRefreshing = false;
byId("pull-sim").onclick = () => {
    if (pullRefreshing) { return; }
    pullRefreshing = true;
    byId("pull-status").textContent = "狀態：載入中（Refreshing · 單一在途守衛已鎖定）";
    setTimeout(() => {
        pullRefreshing = false;
        byId("pull-status").textContent = "狀態：完成（Complete）· 單一在途守衛已釋放";
        showToast("列表已重新整理", "PullRefreshEngine 單一請求結案。", "ok");
    }, 300);
};

const swipeRows = [
    { id: "sw-1", title: "PK-2418 潮汐誌・冬季刊", open: false },
    { id: "sw-2", title: "PK-2417 山徑散步地圖", open: false }
];
function renderSwipes() {
    const stack = byId("swipe-stack");
    stack.replaceChildren();
    for (const r of swipeRows) {
        const div = document.createElement("div");
        div.className = "swipe-row";
        div.dataset.open = String(r.open);
        div.innerHTML = `<span>${r.title}</span>
            <span class="swipe-actions">
                <button type="button" class="sm ${r.open ? "soft" : ""}" data-sw-toggle="${r.id}">${r.open ? "收合" : "展開動作"}</button>
                ${r.open ? '<button type="button" class="sm danger-soft" data-sw-del="' + r.id + '">歸檔</button>' : ""}
            </span>`;
        div.querySelector("[data-sw-toggle]").onclick = () => {
            const next = !r.open;
            for (const other of swipeRows) { other.open = false; }
            r.open = next;
            renderSwipes();
        };
        const del = div.querySelector("[data-sw-del]");
        if (del) {
            del.onclick = () => { r.open = false; renderSwipes(); showToast("已歸檔印件", r.title, "info"); };
        }
        stack.append(div);
    }
}
renderSwipes();

const actionSheet = byId("demo-actionsheet");
byId("open-actionsheet").onclick = () => { showPanel(actionSheet, byId("as-cancel"), byId("open-actionsheet")); };
byId("as-cancel").onclick = () => { actionSheet.close(); };
byId("x-actionsheet").onclick = () => { actionSheet.close(); };
for (const b of document.querySelectorAll("[data-as]")) {
    b.onclick = () => { actionSheet.close(); showToast("已執行動作面板命令", b.dataset.as, "ok"); };
}

/* ==========================================================================
   13. 遊戲戰術 HUD（資源條、技能列與稀有度背包）
   ========================================================================== */
let hudHp = 820;
let hudShield = 640;
function syncHudBars() {
    const hpPct = Math.round((hudHp / 1000) * 100);
    const shPct = Math.round((hudShield / 800) * 100);
    byId("hud-hp-txt").textContent = hudHp + " / 1000";
    byId("hud-sh-txt").textContent = hudShield + " / 800";
    const hpBar = byId("hud-hp-bar");
    hpBar.setAttribute("aria-valuenow", String(hudHp));
    const hpFill = hpBar.firstElementChild;
    hpFill.style.inlineSize = hpPct + "%";
    hpFill.className = "seg-fill " + (hpPct <= 30 ? "danger" : hpPct <= 60 ? "warn" : "ok");
    const shBar = byId("hud-sh-bar");
    shBar.setAttribute("aria-valuenow", String(hudShield));
    shBar.firstElementChild.style.inlineSize = shPct + "%";
}
byId("hud-dmg").onclick = () => {
    hudShield = Math.max(0, hudShield - 120);
    hudHp = Math.max(80, hudHp - 180);
    syncHudBars();
};
byId("hud-heal").onclick = () => {
    hudShield = Math.min(800, hudShield + 160);
    hudHp = Math.min(1000, hudHp + 220);
    syncHudBars();
};
syncHudBars();

const skills = [
    { key: "1", name: "電弧斬擊", cd: false },
    { key: "2", name: "瞬影閃避", cd: false },
    { key: "3", name: "電磁脈衝", cd: true },
    { key: "4", name: "全息護盾", cd: false }
];
function renderHotbar() {
    const host = byId("demo-hotbar");
    host.replaceChildren();
    for (const sk of skills) {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "skill-btn";
        btn.dataset.cd = String(sk.cd);
        btn.innerHTML = `<span class="skill-key mono">${sk.key}</span><strong>${sk.name}</strong><span class="small">${sk.cd ? "冷卻中" : "就緒"}</span>`;
        btn.onclick = () => {
            sk.cd = !sk.cd;
            byId("skill-log").textContent = sk.cd ? "已施放：" + sk.name : sk.name + " 冷卻完成";
            renderHotbar();
        };
        host.append(btn);
    }
}
renderHotbar();

const invItems = [
    { name: "星輝太刀", rarity: "legendary", tag: "傳說", qty: "×1" },
    { name: "賽博核心晶片", rarity: "epic", tag: "史詩", qty: "×2" },
    { name: "軌道醫療針", rarity: "rare", tag: "稀有", qty: "×6" },
    { name: "零延遲聖遺物", rarity: "mythic", tag: "神話", qty: "×1" }
];
const invHost = byId("demo-inv");
for (const it of invItems) {
    const el = document.createElement("div");
    el.className = "inv-slot";
    el.dataset.rarity = it.rarity;
    el.innerHTML = `<div class="row between"><span class="small mono">${it.tag}</span><span class="small mono">${it.qty}</span></div><strong>${it.name}</strong>`;
    invHost.append(el);
}

/* ==========================================================================
   14. 二次元視覺小說對話框與分支預覽
   ========================================================================== */
byId("vn-banner").style.backgroundImage = `url("${ART_PRESETS.animeSky.dataUri}")`;
for (const btn of document.querySelectorAll("[data-vn]")) {
    btn.onclick = () => {
        const choice = btn.dataset.vn;
        if (choice === "a") {
            Object.assign(state, STYLE_PRESETS.cyberpunk);
            byId("vn-banner").style.backgroundImage = `url("${ART_PRESETS.cyberCity.dataUri}")`;
            byId("vn-step").textContent = "第 2 幕 · 賽博線";
            byId("vn-text").textContent = "「霓虹協議已連線！掃描線與電青邊框即時套用，所有文字依舊保持 WCAG 4.5:1 以上。」";
        } else if (choice === "b") {
            Object.assign(state, STYLE_PRESETS.anime);
            byId("vn-banner").style.backgroundImage = `url("${ART_PRESETS.animeSky.dataUri}")`;
            byId("vn-step").textContent = "第 2 幕 · 晴空線";
            byId("vn-text").textContent = "「晴空賽璐璐模式啟動！輕快圓角與硬邊光影讓介面更有二次元活力。」";
        } else {
            Object.assign(state, STYLE_PRESETS.manga);
            byId("vn-banner").style.backgroundImage = `url("${ART_PRESETS.mangaImpact.dataUri}")`;
            byId("vn-step").textContent = "第 2 幕 · 漫畫線";
            byId("vn-text").textContent = "「黑白墨線與網點背景展開！每一個控制項都像熱血少年漫畫分鏡般俐落。」";
        }
        syncWorkbench();
    };
}

/* ==========================================================================
   15. 電競積分榜、任務追蹤與傳說成就解鎖
   ========================================================================== */
const leaderboard = [
    { rank: 1, name: "KIRA · 零延遲戰隊", score: 2890, delta: "+24" },
    { rank: 2, name: "SORA · 霓虹騎士", score: 2810, delta: "+12" },
    { rank: 3, name: "REN · 漫畫分鏡師", score: 2745, delta: "-8" }
];
const lbHost = byId("demo-leaderboard");
for (const row of leaderboard) {
    const li = document.createElement("li");
    li.className = "lb-row" + (row.rank === 1 ? " top" : "");
    li.innerHTML = `<span class="inline"><span class="badge ${row.rank === 1 ? "badge-accent" : "badge-neutral"}">#${row.rank}</span><strong>${row.name}</strong></span>
        <span class="inline mono"><strong>${row.score}</strong><small class="badge ${row.delta.startsWith("+") ? "badge-ok" : "badge-danger"}">${row.delta}</small></span>`;
    lbHost.append(li);
}

const quests = [
    { title: "驗證 16 套品牌 × 32 色盤（1,056 對比）", done: true },
    { title: "於自定義工坊套用賽博或奇幻風格包", done: false },
    { title: "建立跨分區獨立風格區塊並匯出 .bricks.json", done: false }
];
function renderQuests() {
    const ul = byId("demo-quests");
    ul.replaceChildren();
    let doneCount = 0;
    quests.forEach((q, idx) => {
        if (q.done) { doneCount++; }
        const li = document.createElement("li");
        li.className = "quest-item";
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.checked = q.done;
        cb.id = "quest-cb-" + idx;
        cb.onchange = () => { q.done = cb.checked; renderQuests(); };
        const lb = document.createElement("label");
        lb.htmlFor = cb.id;
        lb.textContent = q.title;
        li.append(cb, lb);
        ul.append(li);
    });
    byId("quest-progress").textContent = doneCount + " / " + quests.length + " 完成";
}
renderQuests();
byId("trigger-ach").onclick = () => {
    showToast("成就解鎖：零延遲建築師", "神話階級 · +100 PT · 23 條熱路徑 0GC 通過", "warn");
};
if (byId("v6-sonner-demo")) {
    byId("v6-sonner-demo").onclick = () => {
        showPromiseToast("驗證 V6 十庫 0GC 狀態機…", "Sonner Loading 態等待回報", 450, () => ({
            title: "23 條熱路徑全數 0GC 通過",
            detail: "同一 NotificationId 原地轉態完成。",
            tone: "ok"
        }));
    };
}
if (byId("v6-cmdk-demo")) {
    byId("v6-cmdk-demo").onclick = () => {
        if (window.bricksOpenCommandPalette) { window.bricksOpenCommandPalette(); }
    };
}
