"use strict";
buildHeader("records");
const prefKey = "bricks.demo.view";
let prefs = initialValue(prefKey, { name: "印件取件紀錄", mode: "light", brand: "clay", surface: "clean", density: "normal" });
const write = createWriter(prefKey);
const prefsPanel = byId("preferences");
const prefForm = byId("prefs");
const sheetEl = byId("records-sheet");
let saving = false;
let composing = false;
const sites = ["南站 · 南區", "北站 · 河東區", "北站 · 港區"];
const states = ["待取件", "已取件", "已取消"];
const icons = ["time", "done", "stop"];
const fixtures = [
    ["潮汐誌・冬季刊", "林知予", 2, 0, "12/24 16:30"],
    ["山徑散步地圖", "陳宇安", 0, 1, "12/24 14:15"],
    ["珊瑚展覽海報", "葉晨", 1, 0, "12/24 10:20"],
    ["月光劇場節目單", "江語禾", 2, 1, "12/23 18:00"],
    ["果嶼咖啡包裝卡", "林知予", 0, 2, "12/23 15:45"],
    ["海岸線攝影集", "許澄", 1, 1, "12/23 11:10"],
    ["冬日市集明信片", "洪郁庭", 0, 0, "12/22 17:20"],
    ["松林步道指南", "葉晨", 2, 0, "12/22 13:00"],
    ["珊瑚展覽邀請卡", "葉晨", 1, 1, "12/22 11:40"],
    ["月光劇場票券", "江語禾", 2, 1, "12/21 18:30"],
    ["果嶼咖啡菜單", "林知予", 0, 1, "12/21 16:20"],
    ["夜航音樂會海報", "陳宇安", 1, 2, "12/21 12:30"],
    ["潮汐誌・秋季刊", "林知予", 2, 1, "12/20 14:10"],
    ["南境旅行手冊", "許澄", 0, 1, "12/20 09:00"]
];
const rows = fixtures.map(([title, owner, site, status, date], index) => {
    return {
        id: "PK-" + (2418 - index),
        title,
        owner,
        site: sites[site],
        status: states[status],
        symbol: icons[status],
        date,
        art: index % 6,
        eligible: status !== 2
    };
});
const selected = new Set();
const dataMode = scenario.get("data");
const unknown = dataMode === "unknown";
const pageSize = 6;
let failed = dataMode === "retry";
let statusFilter = "全部";
let station = "";
let newest = true;
let page = 0;
let anchor = null;
let current = null;
let visible = [];
let matching = [];
let activeDetailItem = null;
const result = byId("rows");
const search = byId("search");
const clearSearchBtn = byId("clear-search");
const searchWrap = search.closest(".search-wrap");
const selectionBar = byId("selection-bar");
const exportBtn = byId("export");
const all = byId("all");
const sort = byId("sort");
const next = byId("forward");
const back = byId("back");
next.insertAdjacentHTML("beforeend", icon("next"));

/// <summary>列表與卡片雙視圖即時切換，保持所有選取鍵與焦點語義不變。</summary>
function setViewMode(mode) {
    const valid = mode === "grid" ? "grid" : "list";
    sheetEl.dataset.view = valid;
    for (const btn of document.querySelectorAll(".view-switch button")) {
        btn.setAttribute("aria-pressed", String(btn.dataset.view === valid));
    }
}
byId("view-list").onclick = () => { setViewMode("list"); };
byId("view-grid").onclick = () => { setViewMode("grid"); };
if (scenario.get("view") === "grid") { setViewMode("grid"); }

function cover(index) {
    const shapes = [
        '<rect width="42" height="46" fill="#accfe7"/><circle cx="26" cy="14" r="8" fill="#fff1c4"/><path fill="#4f8bb5" d="M0 14Q26 38 42 17V46H0Z"/><path fill="#1d4a71" d="M0 34Q20 16 42 34V46H0Z"/>',
        '<rect width="42" height="46" fill="#d9e1c6"/><path fill="#75977c" d="M0 27 23 3 42 27V46H0Z"/><path fill="#27574e" d="M0 15 42 42V46H0Z"/><path fill="#f5dda0" d="m12 46 23-28-11 28Z"/>',
        '<rect width="42" height="46" fill="#ffcaad"/><circle cx="21" cy="23" r="16" fill="#d64c39"/><path fill="#89233b" d="M0 46Q36 43 42 0V46Z"/><circle cx="12" cy="15" r="5" fill="#fff2cf"/>',
        '<rect width="42" height="46" fill="#333057"/><circle cx="22" cy="19" r="14" fill="#fff1c8"/><circle cx="27" cy="14" r="12" fill="#333057"/><path fill="#8879c9" d="M0 46V24L42 44V46Z"/>',
        '<rect width="42" height="46" fill="#ffe4a7"/><circle cx="20" cy="27" r="14" fill="#eb872a"/><path fill="#527549" d="M21 14Q19 1 35 4Q32 16 21 14M21 14Q18 2 6 7Q9 15 21 14"/>',
        '<rect width="42" height="46" fill="#a1d5d1"/><path fill="#f9e6c8" d="M0 40 42 4V46H0Z"/><path fill="#266e76" d="M0 16Q20 26 42 16L0 46Z"/><path fill="#183c50" d="M0 46 42 27V46Z"/>'
    ];
    return '<svg aria-hidden="true" class="print" viewBox="0 0 42 46">' + shapes[index] + '</svg>';
}

function renderRow(item) {
    const li = document.createElement("li");
    const reason = item.eligible ? "" : "，已取消，無法匯出";
    const disabledTitle = item.eligible ? "" : ' title="已取消的紀錄無法匯出"';
    li.innerHTML = `
        <label class="pick"${disabledTitle}><input type="checkbox" aria-label="選取 ${item.id} ${item.title}${reason}" ${item.eligible ? "" : "disabled"}></label>
        <button type="button" class="entry" id="${item.id}">
            <span class="item">${cover(item.art)}<span><strong>${item.title}</strong><small><span class="record-id">${item.id}</span><span>·</span><span>${item.owner}</span></small></span></span>
            <span class="place">${item.site}</span>
            <span class="date">${item.date}</span>
            <span class="tag ${item.symbol}">${icon(item.symbol)}${item.status}</span>
            ${icon("next")}
        </button>`;
    const button = li.querySelector("button");
    const checkbox = li.querySelector("input");
    button.onclick = () => { activate(item); showDetails(item); };
    checkbox.onclick = (event) => { toggle(item, event.shiftKey); };
    li.onkeydown = (event) => { rowKey(event, item); };
    result.append(li);
}

function updateSegmentCounts() {
    const query = search.value.trim().toLocaleLowerCase();
    const pool = failed || dataMode === "empty" ? [] : rows.filter((item) => {
        return (!station || station === item.site) &&
            [item.id, item.owner, item.title].some((value) => { return value.toLocaleLowerCase().includes(query); });
    });
    const counts = { "全部": pool.length, "待取件": 0, "已取件": 0, "已取消": 0 };
    for (const item of pool) { counts[item.status] = (counts[item.status] || 0) + 1; }
    for (const btn of document.querySelectorAll(".switcher button")) {
        const label = btn.dataset.status;
        const badge = btn.querySelector(".seg-count");
        if (badge) { badge.textContent = String(counts[label] ?? 0); }
    }
}

function syncSelection() {
    let count = 0;
    let allowed = 0;
    for (const item of visible) {
        const button = byId(item.id);
        const li = button.parentElement;
        li.querySelector("input").checked = selected.has(item.id);
        const active = current === item.id;
        li.classList.toggle("current", active);
        button.setAttribute("aria-current", String(active));
        if (item.eligible) {
            allowed++;
            if (selected.has(item.id)) { count++; }
        }
    }
    all.disabled = !allowed;
    all.checked = allowed > 0 && count === allowed;
    all.indeterminate = count > 0 && count < allowed;
    const hasSelection = selected.size > 0;
    selectionBar.dataset.active = String(hasSelection);
    exportBtn.disabled = !hasSelection;
    exportBtn.innerHTML = icon("export") + (hasSelection ? "匯出已選（" + selected.size + "）" : "匯出已選");
    byId("uncheck").hidden = !hasSelection;
    const skipped = visible.length - allowed;
    const message = hasSelection
        ? "已選 " + selected.size + " 筆（本頁 " + count + " · 頁外 " + (selected.size - count) + "）"
        : "本頁可匯出 " + allowed + " 筆";
    const summary = failed ? "讀取失敗" : message + (skipped ? "　已取消 " + skipped + " 筆不可匯出" : "");
    if (byId("summary").textContent !== summary) { byId("summary").textContent = summary; }
}

function render(reset = true) {
    if (reset) { page = 0; }
    anchor = null;
    const rawQuery = search.value;
    const query = rawQuery.trim().toLocaleLowerCase();
    clearSearchBtn.hidden = !rawQuery.length;
    searchWrap.dataset.hasValue = String(Boolean(rawQuery.length));
    const filtered = Boolean(query || station || statusFilter !== "全部");
    matching = failed || dataMode === "empty" ? [] : rows.filter((item) => {
        return (!station || station === item.site) &&
            (statusFilter === "全部" || item.status === statusFilter) &&
            [item.id, item.owner, item.title].some((value) => { return value.toLocaleLowerCase().includes(query); });
    });
    if (!newest) { matching.reverse(); }
    const start = unknown ? 0 : page * pageSize;
    visible = matching.slice(start, (page + 1) * pageSize);
    result.replaceChildren();
    for (const item of visible) { renderRow(item); }
    updateSegmentCounts();
    syncSelection();
    byId("clear").hidden = !filtered;
    const filterBtn = byId("filter");
    filterBtn.dataset.active = String(Boolean(station));
    filterBtn.innerHTML = icon("filter") + (station || "站點");
    sort.classList.toggle("asc", !newest);
    sort.innerHTML = "預約時間" + icon("arrow");
    sort.setAttribute("aria-label", "預約時間，" + (newest ? "由新到舊。切換為由舊到新" : "由舊到新。切換為由新到舊"));
    const last = start + visible.length;
    byId("range").textContent = failed ? "" : unknown ? "已載入 " + last + " 筆" :
        (last ? "第 " + (start + 1) + "–" + last + " 筆　／　" : "") + "共 " + matching.length + " 筆";
    if (unknown) {
        all.setAttribute("aria-label", "全選已載入的可匯出紀錄");
        document.querySelector(".list-header span").textContent = "全選已載入";
        next.textContent = "載入更多";
    }
    back.hidden = unknown;
    back.disabled = page === 0;
    next.disabled = last >= matching.length;
    byId("blank").hidden = Boolean(visible.length);
    byId("empty-title").textContent = failed ? "無法讀取紀錄" : filtered ? "找不到符合的紀錄" : "還沒有取件紀錄";
    byId("empty-detail").textContent = failed ? "連線暫時中斷，請重試。" : filtered ? "請換個關鍵字或清除條件。" : "建立印件訂單後，紀錄會顯示在這裡。";
    byId("recover").textContent = failed ? "重試" : filtered ? "清除搜尋與篩選" : "重新整理";
}

function toggle(item, extend) {
    if (!item.eligible) { return; }
    const from = visible.indexOf(anchor);
    const to = visible.indexOf(item);
    const range = extend && from >= 0;
    const targets = range ? visible.slice(Math.min(from, to), Math.max(from, to) + 1) : [item];
    const remove = selected.has(item.id);
    for (const row of targets) {
        if (!row.eligible) { continue; }
        if (remove) { selected.delete(row.id); }
        else { selected.add(row.id); }
    }
    if (!range) { anchor = item; }
    else { current = item.id; }
    syncSelection();
}

function selectPage(checked) {
    for (const item of visible) {
        if (!item.eligible) { continue; }
        if (checked) { selected.add(item.id); }
        else { selected.delete(item.id); }
    }
    anchor = null;
    syncSelection();
}

function activate(item) {
    current = item.id;
    byId(item.id).focus();
    syncSelection();
}

function rowKey(event, item) {
    if (event.isComposing) { return; }
    switch (event.key) {
        case "ArrowDown":
        case "ArrowUp": {
            event.preventDefault();
            const target = visible[visible.indexOf(item) + (event.key === "ArrowDown" ? 1 : -1)];
            if (!target) { return; }
            activate(target);
            if (event.shiftKey) { toggle(target, true); }
            break;
        }
        case " ": {
            event.preventDefault();
            if (!event.repeat) { toggle(item, event.shiftKey); }
            break;
        }
        case "Enter": {
            event.preventDefault();
            if (!event.repeat) { byId(item.id).click(); }
            break;
        }
        case "Escape": { anchor = null; break; }
        case "a":
        case "A": {
            if (event.ctrlKey || event.metaKey) { event.preventDefault(); selectPage(true); }
            break;
        }
    }
}

function showDetails(item) {
    activeDetailItem = item;
    byId("detail-cover").innerHTML = cover(item.art);
    byId("item-title").textContent = item.title;
    byId("detail-badge").innerHTML = `<span class="tag ${item.symbol}">${icon(item.symbol)}${item.status}</span><span class="mono small">${item.id}</span>`;
    byId("data").innerHTML = `
        <dt>編號</dt><dd class="mono">${item.id}</dd>
        <dt>取件人</dt><dd>${item.owner}</dd>
        <dt>取件站</dt><dd>${item.site}</dd>
        <dt>預約時間</dt><dd>${item.date}</dd>
        <dt>狀態</dt><dd>${item.status}${item.eligible ? "" : "（無法匯出）"}</dd>`;
    byId("copy-status").hidden = true;
    showPanel(byId("detail"), byId("close-detail"), search);
}

byId("copy-id").onclick = () => {
    if (!activeDetailItem) { return; }
    const id = activeDetailItem.id;
    const statusEl = byId("copy-status");
    if (navigator.clipboard?.writeText) {
        navigator.clipboard.writeText(id).catch(() => {});
    }
    statusEl.innerHTML = icon("done", "icon-sm");
    statusEl.append("已複製編號 " + id);
    statusEl.hidden = false;
};

function prepareExport() {
    const targets = rows.filter((item) => { return selected.has(item.id) && item.eligible; });
    if (!targets.length) { return; }
    const outside = targets.filter((item) => { return !visible.includes(item); }).length;
    byId("scope").textContent = "共 " + targets.length + " 筆，含頁外 " + outside + " 筆。已排除本頁 " +
        visible.filter((item) => { return !item.eligible; }).length + " 筆已取消紀錄。";
    const content = [["編號", "印件", "取件人", "取件站", "預約時間", "狀態"]];
    byId("targets").replaceChildren();
    for (const item of targets) {
        const isOffPage = !visible.includes(item);
        const li = document.createElement("li");
        const idSpan = document.createElement("span");
        idSpan.className = "target-id";
        idSpan.textContent = item.id;
        const titleSpan = document.createElement("span");
        titleSpan.className = "target-title";
        titleSpan.textContent = "　" + item.title;
        li.append(idSpan, titleSpan);
        if (isOffPage) {
            const offBadge = document.createElement("span");
            offBadge.className = "badge badge-warn target-offpage";
            offBadge.textContent = "頁外";
            li.append(offBadge);
        }
        byId("targets").append(li);
        content.push([item.id, item.title, item.owner, item.site, item.date, item.status]);
    }
    const csv = content.map((row) => { return row.join(","); }).join("\r\n");
    const url = URL.createObjectURL(new Blob(["\uFEFF", csv], { type: "text/csv;charset=utf-8" }));
    const panel = byId("batch");
    const link = byId("download");
    link.href = url;
    panel.addEventListener("close", () => { URL.revokeObjectURL(url); link.removeAttribute("href"); }, { once: true });
    link.onclick = () => {
        panel.close();
        showToast("已匯出取件紀錄", "共 " + targets.length + " 筆已下載為 CSV 檔案。", "ok");
    };
    showPanel(panel, byId("stop"), search);
}

all.onchange = () => { selectPage(all.checked); };
byId("uncheck").onclick = () => {
    selected.clear();
    anchor = null;
    syncSelection();
    (all.disabled ? search : all).focus();
};
exportBtn.onclick = prepareExport;
byId("stop").onclick = () => { byId("batch").close(); };
byId("x-batch").onclick = () => { byId("batch").close(); };
byId("close-detail").onclick = () => { byId("detail").close(); };
byId("x-detail").onclick = () => { byId("detail").close(); };
sort.onclick = () => { newest = !newest; render(); };
back.onclick = () => { page--; render(false); if (back.disabled) { next.focus(); } };
next.onclick = () => {
    const firstNew = visible.length;
    page++;
    render(false);
    if (unknown) { activate(visible[firstNew]); }
    else if (next.disabled) { back.focus(); }
};

function setStatus(label) {
    statusFilter = label;
    for (const button of document.querySelectorAll(".switcher button")) {
        button.setAttribute("aria-pressed", String(label === button.dataset.status));
    }
}
for (const button of document.querySelectorAll(".switcher button")) {
    button.onclick = () => { setStatus(button.dataset.status); render(); };
}
search.oninput = (event) => { if (!event.isComposing) { render(); } };
search.oncompositionend = () => { render(); };
search.onkeydown = (event) => {
    if (event.key === "Escape" && search.value && !event.isComposing) {
        event.preventDefault();
        search.value = "";
        render();
    }
};
clearSearchBtn.onclick = () => {
    search.value = "";
    render();
    search.focus();
};

window.addEventListener("keydown", (event) => {
    if (event.isComposing || event.metaKey || event.ctrlKey || event.altKey) { return; }
    if (event.key === "/" && !isEditingTarget(event.target) && !document.querySelector("dialog[open]")) {
        event.preventDefault();
        search.focus();
        search.select();
    }
});

const filter = byId("filter");
const filterEditor = byId("filter-editor");
function hideFilter() {
    filterEditor.hidden = true;
    filter.setAttribute("aria-expanded", "false");
    filter.focus();
}
filter.onclick = () => {
    if (!filterEditor.hidden) { hideFilter(); return; }
    byId("location").value = station;
    filterEditor.hidden = false;
    filter.setAttribute("aria-expanded", "true");
    byId("location").focus();
};
byId("dismiss").onclick = hideFilter;
filterEditor.onkeydown = (event) => { if (event.key === "Escape") { hideFilter(); } };
filterEditor.onsubmit = (event) => {
    event.preventDefault();
    station = byId("location").value;
    hideFilter();
    render();
};
byId("clear").onclick = () => {
    search.value = "";
    station = "";
    setStatus("全部");
    hideFilter();
    render();
    search.focus();
};
byId("recover").onclick = () => {
    if (failed) { failed = false; render(); search.focus(); }
    else if (!byId("clear").hidden) { byId("clear").click(); }
    else { render(); search.focus(); }
};

function applyPrefs() {
    byId("view-name").textContent = prefs.name;
    applyLook(prefsPanel.open ? Object.fromEntries(new FormData(prefForm)) : prefs);
}
byId("edit").onclick = () => {
    fillForm(prefForm, prefs);
    fieldError(byId("name"), byId("name-error"), "");
    byId("pref-feedback").hidden = true;
    showPanel(prefsPanel, byId("name"), search);
};
byId("cancel").onclick = () => { if (!saving) { prefsPanel.close(); } };
byId("x-prefs").onclick = () => { if (!saving) { prefsPanel.close(); } };
prefsPanel.oncancel = (event) => { if (saving || composing) { event.preventDefault(); } };
prefsPanel.onclose = () => { composing = false; applyPrefs(); };
prefForm.onchange = applyPrefs;
systemTheme.addEventListener("change", applyPrefs);
prefForm.addEventListener("compositionstart", () => { composing = true; });
prefForm.addEventListener("compositionend", () => { composing = false; });
prefForm.onsubmit = async (event) => {
    event.preventDefault();
    if (saving || composing) { return; }
    if (!validateName(byId("name"), byId("name-error"))) { byId("name").focus(); return; }
    saving = true;
    const feedback = byId("pref-feedback");
    const snapshot = Object.fromEntries(new FormData(prefForm));
    feedback.hidden = false;
    feedback.className = "message";
    feedback.innerHTML = '<span class="spinner" aria-hidden="true"></span>正在儲存…';
    byId("save").setAttribute("aria-busy", "true");
    byId("save").setAttribute("aria-disabled", "true");
    byId("cancel").disabled = true;
    try {
        await write(snapshot);
        prefs = snapshot;
        applyPrefs();
        if (Object.keys(prefs).every((key) => { return !prefForm.elements.namedItem(key) || prefs[key] === prefForm.elements.namedItem(key).value; })) {
            prefsPanel.close();
            syncSelection();
            byId("summary").prepend("偏好已儲存　");
            showToast("檢視偏好已更新", snapshot.name + " · 已套用至紀錄瀏覽器。", "ok");
        } else { feedback.textContent = "先前偏好已儲存，仍有新變更。"; }
    } catch (error) {
        feedback.className = "message error";
        feedback.innerHTML = icon("alert", "icon-sm");
        feedback.append(error.message);
    } finally {
        saving = false;
        byId("save").setAttribute("aria-busy", "false");
        byId("save").removeAttribute("aria-disabled");
        byId("cancel").disabled = false;
    }
};
applyPrefs();
render();
