"use strict";
buildHeader("overview");

const look = {
    mode: scenario.get("mode") === "dark" ? "dark" : "light",
    brand: BRAND_CHOICES.includes(scenario.get("brand")) ? scenario.get("brand") : "sage",
    surface: SURFACE_CHOICES.includes(scenario.get("surface")) ? scenario.get("surface") : "clean",
    radius: RADIUS_CHOICES.includes(scenario.get("radius")) ? scenario.get("radius") : "rounded",
    density: DENSITY_CHOICES.includes(scenario.get("density")) ? scenario.get("density") : "normal"
};

function syncMood() {
    applyLook(look);
    for (const btn of document.querySelectorAll("[data-mood-brand]")) {
        btn.setAttribute("aria-pressed", String(btn.dataset.moodBrand === look.brand));
    }
    for (const btn of document.querySelectorAll("[data-mood-surface]")) {
        btn.setAttribute("aria-pressed", String(btn.dataset.moodSurface === look.surface));
    }
    const darkBtn = byId("toggle-dark");
    darkBtn.innerHTML = icon(look.mode === "dark" ? "sun" : "moon", "icon-sm") + (look.mode === "dark" ? "淺色" : "深色");
}

for (const btn of document.querySelectorAll("[data-mood-brand]")) {
    btn.onclick = () => { look.brand = btn.dataset.moodBrand; syncMood(); };
}
for (const btn of document.querySelectorAll("[data-mood-surface]")) {
    btn.onclick = () => { look.surface = btn.dataset.moodSurface; syncMood(); };
}
byId("toggle-dark").onclick = () => {
    look.mode = look.mode === "dark" ? "light" : "dark";
    syncMood();
};
window.addEventListener("bricks:look-preview", (event) => {
    Object.assign(look, event.detail);
    syncMood();
});

byId("dismiss-notice").onclick = () => {
    byId("station-notice").hidden = true;
    showToast("已暫時收起站點提醒", "重新整理頁面或前往設定中心可再次檢視。", "info", "復原", () => {
        byId("station-notice").hidden = false;
    });
};

byId("demo-toast-btn").onclick = () => {
    showToast("印件批次已同步", "目前共 14 筆紀錄，跨頁選取契約正常運作中。", "ok");
};

// Stepper 互動
const stepInfo = [
    ["接單確認完成", "本日共核准 14 筆印件訂單，自動標記 2 筆取消件為不可匯出。"],
    ["印製校色完成", "色彩校正通過 sRGB 基準，封面與內頁無缺字或出血異常。"],
    ["站點配發中", "目前 4 筆待取件印件已分批送抵港區與河東區，待掃碼上架後將發送通知。"],
    ["顧客取件進度", "已有 8 筆完成領取，其餘 4 筆預計於 12/24 18:00 前完成核銷。"]
];
const stepBtns = [...document.querySelectorAll("#stepper .step-btn")];
stepBtns.forEach((btn, idx) => {
    btn.onclick = () => {
        stepBtns.forEach((b, i) => {
            b.dataset.state = i < idx ? "done" : i === idx ? "current" : "todo";
            if (i === idx) { b.setAttribute("aria-current", "step"); }
            else { b.removeAttribute("aria-current"); }
        });
        byId("step-badge").textContent = "步驟 " + (idx + 1) + " / 4";
        byId("step-detail").innerHTML = "<strong>" + stepInfo[idx][0] + "</strong>：" + stepInfo[idx][1];
    };
});

// Tabs + 站點負載分布
const loadData = {
    today: [
        { name: "北站 · 港區", count: "5 筆", pct: 78, tone: "" },
        { name: "南站 · 南區", count: "5 筆", pct: 64, tone: "ok" },
        { name: "北站 · 河東區", count: "4 筆", pct: 52, tone: "warn" },
        { name: "北站 · 山城區（暫停服務）", count: "0 筆", pct: 0, tone: "" }
    ],
    week: [
        { name: "北站 · 港區", count: "34 筆", pct: 86, tone: "" },
        { name: "南站 · 南區", count: "28 筆", pct: 72, tone: "ok" },
        { name: "北站 · 河東區", count: "21 筆", pct: 58, tone: "warn" },
        { name: "北站 · 山城區（暫停服務）", count: "3 筆", pct: 12, tone: "" }
    ],
    month: [
        { name: "北站 · 港區", count: "142 筆", pct: 91, tone: "" },
        { name: "南站 · 南區", count: "118 筆", pct: 76, tone: "ok" },
        { name: "北站 · 河東區", count: "95 筆", pct: 64, tone: "warn" },
        { name: "北站 · 山城區（暫停服務）", count: "24 筆", pct: 22, tone: "" }
    ]
};
const loadPanel = byId("panel-load");
const tabs = [...document.querySelectorAll('.tabs-underline [role="tab"]')];

function renderLoad(period, tabEl) {
    loadPanel.setAttribute("aria-labelledby", tabEl.id);
    loadPanel.replaceChildren();
    for (const row of loadData[period]) {
        const div = document.createElement("div");
        div.className = "load-row";
        div.innerHTML = `
            <div class="load-meta">
                <span>${row.name}</span>
                <span class="mono small">${row.count}（${row.pct}%）</span>
            </div>
            <div class="progress-track" role="progressbar" aria-valuenow="${row.pct}" aria-valuemin="0" aria-valuemax="100" aria-label="${row.name} 負載">
                <div class="progress-fill ${row.tone}" style="--val:${row.pct}%"></div>
            </div>`;
        loadPanel.append(div);
    }
}

function selectTab(tab) {
    tabs.forEach((t) => {
        const active = t === tab;
        t.setAttribute("aria-selected", String(active));
        t.tabIndex = active ? 0 : -1;
    });
    renderLoad(tab.dataset.period, tab);
}

tabs.forEach((tab, idx) => {
    tab.onclick = () => { selectTab(tab); };
    tab.onkeydown = (event) => {
        let next = null;
        if (event.key === "ArrowRight") { next = tabs[(idx + 1) % tabs.length]; }
        else if (event.key === "ArrowLeft") { next = tabs[(idx - 1 + tabs.length) % tabs.length]; }
        else if (event.key === "Home") { next = tabs[0]; }
        else if (event.key === "End") { next = tabs[tabs.length - 1]; }
        if (next) { event.preventDefault(); selectTab(next); next.focus(); }
    };
});

// Accordion 互動
for (const btn of document.querySelectorAll(".acc-trigger")) {
    btn.onclick = () => {
        const open = btn.getAttribute("aria-expanded") === "true";
        btn.setAttribute("aria-expanded", String(!open));
        byId(btn.getAttribute("aria-controls")).hidden = open;
    };
}

syncMood();
renderLoad("today", tabs[0]);
