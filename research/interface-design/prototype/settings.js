"use strict";
buildHeader("settings");
const defaults = { name: "海岸設計室", station: 0, mode: "light", brand: "blue", surface: "clean", radius: "rounded", density: "normal" };
const stations = [
    { id: 0, name: "南站", area: "南區" },
    { id: 7, name: "北站", area: "河東區" },
    { id: 4, name: "北站", area: "山城區", paused: true },
    { id: 8, name: "北站", area: "港區" }
];
const key = "bricks.demo.workspace";
const write = createWriter(key);
const form = byId("editor");
const titleField = byId("name");
const field = byId("station");
const popup = byId("choices");
const list = byId("stations");
const footer = byId("form-footer");
let baseline = initialValue(key, defaults);
let confirmed;
let unresolved = false;
let active = null;
let composing = false;
let saving = false;
let failure = "";
let saved = false;
let resetApplied = false;

/// <summary>五套品牌各自對應專屬海岸晝夜色票與置中微縮介面卡，插畫不承擔操作語意。</summary>
function landscape(night) {
    const brand = form.elements.brand.value;
    const palettes = {
        blue: night
            ? ["#152142", "#f6e5bd", "#384b87", "#5c71b8", "#223466", "#1a212d", "#a8b9ff"]
            : ["#d2e1ff", "#fff7dc", "#97b2f2", "#597fd9", "#2e4fa8", "#ffffff", "#3154b8"],
        clay: night
            ? ["#2d2030", "#f9bd97", "#733c4b", "#9e5140", "#4d2b38", "#211c1a", "#ffb996"]
            : ["#ffe3cc", "#fff9e2", "#e2a281", "#bc613e", "#7d3a36", "#ffffff", "#9c4b27"],
        sage: night
            ? ["#132620", "#dff5c8", "#2b5949", "#44856d", "#1c3f33", "#18231f", "#8ae0bd"]
            : ["#d7f0e4", "#fff9df", "#8dc9af", "#419172", "#1a6b4f", "#ffffff", "#1a6b4f"],
        plum: night
            ? ["#211738", "#f4defa", "#523880", "#7b58b0", "#342254", "#1e1a28", "#d2b3ff"]
            : ["#e9dcfb", "#fff7e5", "#b798e5", "#8358c2", "#59328a", "#ffffff", "#6b3fa0"],
        slate: night
            ? ["#161920", "#e6ecf5", "#353c48", "#545e70", "#222731", "#191c21", "#e2e8f0"]
            : ["#dfe4ec", "#ffffff", "#a3aebf", "#647084", "#2f3746", "#ffffff", "#232a36"],
        teal: night
            ? ["#0f2329", "#d6f6f7", "#23535c", "#397f8a", "#16383f", "#162226", "#7ce0e8"]
            : ["#cfeef2", "#fffbe6", "#7fc6d0", "#2d8d98", "#0e6b74", "#ffffff", "#0e6b74"],
        rose: night
            ? ["#291521", "#fde2ec", "#6b314d", "#964a6d", "#451e32", "#241920", "#ffabc9"]
            : ["#f9dce7", "#fff8ea", "#df95b2", "#bd4d78", "#8e2049", "#ffffff", "#a62958"],
        amber: night
            ? ["#261e11", "#fdf0cf", "#694d23", "#946f35", "#423015", "#211d16", "#f6c67a"]
            : ["#faecd1", "#fffdf0", "#dfba7c", "#b87c29", "#8c500b", "#ffffff", "#8c500b"]
    };
    const colors = palettes[brand] || palettes.blue;
    return `<rect width="220" height="100" fill="${colors[0]}"/>
        <circle cx="154" cy="33" r="17" fill="${colors[1]}"/>
        ${night ? '<circle cx="161" cy="27" r="14" fill="' + colors[0] + '"/><path d="M36 18h2m28 11h2m114-12h2M96 13h2M22 36h2" stroke="#fff" stroke-width="2" opacity=".85"/>' : ""}
        <path d="M0 54 51 31 131 67 192 43 220 50V100H0Z" fill="${colors[2]}"/>
        <path d="M0 78Q43 54 94 62T220 55V100H0Z" fill="${colors[3]}"/>
        <path d="M0 86Q38 74 103 80T220 67V100H0Z" fill="${colors[4]}"/>
        <path d="M121 70h28m-10 5h26m-8-9h18" stroke="${colors[1]}" stroke-width="1.5" opacity=".82"/>
        <rect x="66" y="54" width="88" height="34" rx="6" fill="${colors[5]}" opacity=".95"/>
        <rect x="75" y="63" width="38" height="4.5" rx="2.25" fill="${colors[6]}"/>
        <rect x="75" y="72" width="66" height="3.5" rx="1.75" fill="${colors[2]}" opacity=".75"/>
        <rect x="75" y="79" width="28" height="4" rx="2" fill="${colors[6]}" opacity=".85"/>`;
}

/// <summary>只更新裝飾圖與外觀權杖，控制項及焦點留在原位。</summary>
function preview() {
    applyLook(draft());
    const day = landscape(false);
    const night = landscape(true);
    const split = day + '<svg x="110" width="110" height="100" viewBox="110 0 110 100">' + night + '</svg>' +
        '<line x1="110" y1="0" x2="110" y2="100" stroke="#ffffff" stroke-opacity=".55" stroke-width="1.5"/>';
    document.querySelectorAll(".art").forEach((art, index) => {
        art.innerHTML = '<svg viewBox="0 0 220 100" preserveAspectRatio="xMidYMid slice">' + [day, night, split][index] + '</svg>';
    });
}

/// <summary>送出只取確認的站點鍵，未確認文字由提交守門條件另行阻擋。</summary>
function draft() {
    return { ...Object.fromEntries(new FormData(form)), station: confirmed.id };
}

/// <summary>判斷目前草稿是否與出廠預設值完全一致，用於控制恢復預設按鈕狀態。</summary>
function isAtDefaults() {
    const current = draft();
    return !unresolved && Object.keys(defaults).every((id) => { return current[id] === defaults[id]; });
}

/// <summary>鍵 0 合法。只有明確接受候選才替換表單目前的確認值。</summary>
function accept(station) {
    if (!station || station.paused) { return; }
    confirmed = station;
    field.value = station.name;
    unresolved = false;
    byId("current").textContent = "目前選擇　" + station.name + " · " + station.area;
    byId("restore").hidden = true;
    fieldError(field, byId("station-error"), "");
    closeChoices();
}

/// <summary>初次開啟、恢復預設與放棄變更共用單次表單更新。</summary>
function loadSettings(value) {
    fillForm(form, value);
    accept(stations.find((item) => { return item.id === value.station; }));
    fieldError(titleField, byId("name-error"), "");
    preview();
    updateStatus();
}

/// <summary>以欄位比對保留送出後的新編輯，不以完成通知覆寫草稿。</summary>
function changed() {
    const current = draft();
    return unresolved || Object.keys(defaults).some((id) => { return current[id] !== baseline[id]; });
}

/// <summary>送出期間維持焦點與標籤，停用重送和捨棄入口。</summary>
function updateStatus() {
    const dirty = changed();
    const status = byId("status");
    const len = nameLength(titleField.value);
    const counter = byId("counter");
    byId("workspace").textContent = baseline.name;
    counter.textContent = len + " / 24";
    counter.classList.toggle("over-limit", len > 24);
    byId("reset").disabled = saving || isAtDefaults();
    byId("cancel").disabled = saving || !dirty;
    byId("save").setAttribute("aria-busy", String(saving));
    byId("save").setAttribute("aria-disabled", String(saving || !dirty));
    footer.dataset.dirty = String(dirty && !saving);
    if (!dirty) { failure = ""; resetApplied = false; }
    const text = saving
        ? "正在儲存…"
        : failure || (dirty ? (resetApplied ? "已套用預設值（尚未儲存）" : "尚未儲存") : saved ? "已儲存" : "目前設定");
    if (status.dataset.lastText === text) { return; }
    status.dataset.lastText = text;
    status.className = saving ? "" : failure ? "error" : dirty ? "warn" : saved ? "good" : "muted";
    status.innerHTML = saving
        ? '<span class="spinner" aria-hidden="true"></span>'
        : icon(failure ? "alert" : dirty ? "time" : "done", "icon-sm");
    status.append(text);
}

function highlight(item) {
    active?.setAttribute("aria-selected", "false");
    active = item;
    field.removeAttribute("aria-activedescendant");
    if (item) {
        item.setAttribute("aria-selected", "true");
        field.setAttribute("aria-activedescendant", item.id);
        item.scrollIntoView({ block: "nearest" });
    }
}

function closeChoices() {
    highlight(null);
    byId("pick-status").hidden = true;
    popup.hidden = true;
    field.setAttribute("aria-expanded", "false");
    byId("toggle").setAttribute("aria-expanded", "false");
    byId("toggle").setAttribute("aria-label", "展開取件站");
}

function positionChoices() {
    if (popup.hidden) { return; }
    const box = field.getBoundingClientRect();
    const below = innerHeight - box.bottom;
    popup.classList.toggle("above", below < popup.offsetHeight + 12 && box.top > below);
    const headingHeight = document.querySelector(".station-heading").offsetHeight;
    popup.style.setProperty("--label-height", headingHeight + "px");
}

function openChoices() {
    if (composing) { return; }
    highlight(null);
    byId("pick-status").hidden = true;
    list.replaceChildren();
    for (const item of stations) {
        if (unresolved && !(item.name + item.area).includes(field.value.trim())) { continue; }
        const option = document.createElement("li");
        option.id = "site-" + item.id;
        option.setAttribute("role", "option");
        option.setAttribute("aria-disabled", String(Boolean(item.paused)));
        option.setAttribute("aria-selected", "false");

        const main = document.createElement("span");
        main.className = "opt-main";
        const nameEl = document.createElement("span");
        nameEl.className = "opt-name";
        nameEl.textContent = item.name;
        const areaEl = document.createElement("span");
        areaEl.className = "opt-area";
        areaEl.textContent = "· " + item.area;
        main.append(nameEl, areaEl);
        option.append(main);

        const meta = document.createElement("span");
        meta.className = "opt-meta";
        if (item.paused) {
            const badge = document.createElement("span");
            badge.className = "badge badge-neutral";
            badge.textContent = "暫停服務";
            meta.append(badge);
        } else if (confirmed && confirmed.id === item.id) {
            const currentBadge = document.createElement("span");
            currentBadge.className = "badge badge-accent";
            currentBadge.innerHTML = icon("check", "icon-sm") + "目前";
            meta.append(currentBadge);
        }
        if (meta.childElementCount) { option.append(meta); }
        list.append(option);
    }
    byId("empty").hidden = list.childElementCount > 0;
    popup.hidden = false;
    popup.scrollTop = 0;
    field.setAttribute("aria-expanded", "true");
    byId("toggle").setAttribute("aria-expanded", "true");
    byId("toggle").setAttribute("aria-label", "收起取件站");
    positionChoices();
}

function choose(option) {
    if (!option || popup.hidden || !list.contains(option) || composing) { return; }
    const item = stations.find((station) => { return option.id === "site-" + station.id; });
    if (!item || item.paused) { return; }
    resetApplied = false;
    accept(item);
    updateStatus();
    field.focus();
}

function searchStation() {
    resetApplied = false;
    unresolved = true;
    byId("restore").textContent = "恢復" + confirmed.name + "（" + confirmed.area + "）";
    byId("restore").hidden = false;
    fieldError(field, byId("station-error"), "");
    openChoices();
    updateStatus();
}

byId("restore").onclick = () => { accept(confirmed); updateStatus(); field.focus(); };
byId("toggle").onmousedown = (event) => { event.preventDefault(); };
byId("toggle").onclick = () => {
    field.focus();
    if (popup.hidden) { openChoices(); }
    else { closeChoices(); }
};
field.onclick = () => { if (!popup.hidden) { highlight(null); } else { openChoices(); } };
field.oninput = (event) => { if (!event.isComposing && !composing) { searchStation(); } };
field.onblur = () => {
    closeChoices();
    if (unresolved) { fieldError(field, byId("station-error"), "請選擇站點，或恢復" + confirmed.name + "。"); }
};
list.onmousedown = (event) => { event.preventDefault(); };
list.onclick = (event) => { choose(event.target.closest("li")); };
window.addEventListener("resize", positionChoices);
window.addEventListener("scroll", positionChoices);
field.onkeydown = (event) => {
    if (event.isComposing || composing) { return; }
    const key = event.key;
    if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(key)) { highlight(null); }
    if (key === "Escape" && (unresolved || !popup.hidden)) {
        event.preventDefault();
        accept(confirmed);
        updateStatus();
    }
    if (key === "Enter" && (unresolved || !popup.hidden)) {
        event.preventDefault();
        if (active) { choose(active); }
        else {
            if (popup.hidden) { openChoices(); }
            if (list.childElementCount) {
                byId("pick-status").textContent = list.querySelector('[aria-disabled="false"]')
                    ? "請用方向鍵或點選站點。"
                    : "符合的站點都已暫停服務。";
                byId("pick-status").hidden = false;
                positionChoices();
            }
        }
    }
    if (key !== "ArrowUp" && key !== "ArrowDown") { return; }
    event.preventDefault();
    if (popup.hidden) {
        openChoices();
        if (unresolved) { return; }
    }
    byId("pick-status").hidden = true;
    const available = [...list.querySelectorAll('[aria-disabled="false"]')];
    if (!available.length) { return; }
    const delta = key === "ArrowDown" ? 1 : -1;
    const next = active ? available.indexOf(active) + delta : (delta > 0 ? 0 : available.length - 1);
    if (available[next]) { highlight(available[next]); }
};

form.addEventListener("compositionstart", () => { composing = true; closeChoices(); });
form.addEventListener("compositionend", (event) => {
    composing = false;
    if (event.target === field && event.data) { searchStation(); }
    updateStatus();
});
titleField.oninput = () => {
    resetApplied = false;
    if (!composing && !byId("name-error").hidden) { validateName(titleField, byId("name-error")); }
    updateStatus();
};
form.onchange = (event) => {
    if (event.target.type === "radio") { resetApplied = false; preview(); updateStatus(); }
};
systemTheme.addEventListener("change", () => { applyLook(draft()); });
window.addEventListener("bricks:look-preview", (event) => {
    for (const f of ["mode", "brand", "surface", "radius", "density"]) {
        if (event.detail[f] && form.elements.namedItem(f)) {
            form.elements.namedItem(f).value = event.detail[f];
        }
    }
    preview();
    updateStatus();
});

form.onsubmit = async (event) => {
    event.preventDefault();
    if (saving || composing || !changed()) { return; }
    const valid = validateName(titleField, byId("name-error"));
    if (unresolved) { fieldError(field, byId("station-error"), "請先確認取件站，或恢復" + confirmed.name + "。"); }
    if (!valid || unresolved) { (valid ? field : titleField).focus(); return; }
    const snapshot = draft();
    saving = true;
    failure = "";
    updateStatus();
    try {
        await write(snapshot);
        baseline = snapshot;
        saved = true;
        resetApplied = false;
        showToast("工作區設定已儲存", snapshot.name + " · 已寫入本機偏好。", "ok");
    } catch (error) { failure = error.message; }
    saving = false;
    updateStatus();
};

window.addEventListener("keydown", (event) => {
    if (event.isComposing || composing) { return; }
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (!document.querySelector("dialog[open]") && changed() && !saving) {
            form.requestSubmit();
        }
    }
});

byId("reset").onclick = () => {
    failure = "";
    resetApplied = true;
    loadSettings(defaults);
};

function confirmDiscard(targetHref) {
    const panel = byId("discard");
    const closePanel = () => { panel.close(); };
    byId("stay").onclick = closePanel;
    byId("close-discard").onclick = closePanel;
    byId("leave").onclick = () => {
        panel.close();
        failure = "";
        resetApplied = false;
        loadSettings(baseline);
        if (targetHref) { location.assign(targetHref); }
    };
    showPanel(panel, byId("stay"), titleField);
}
byId("cancel").onclick = () => { confirmDiscard(null); };
for (const navId of ["overview", "records", "components"]) {
    const navLink = byId(navId);
    if (!navLink) { continue; }
    navLink.onclick = (event) => {
        if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) { return; }
        if (saving) { event.preventDefault(); return; }
        if (changed()) { event.preventDefault(); confirmDiscard(navLink.href); }
    };
}
window.addEventListener("beforeunload", (event) => {
    if (changed() || saving) { event.preventDefault(); event.returnValue = true; }
});
loadSettings(baseline);
