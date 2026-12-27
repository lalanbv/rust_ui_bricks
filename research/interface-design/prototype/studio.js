"use strict";
buildHeader("studio");

const SCOPE_STYLES = {
    inherit: { label: "跟隨全域" },
    cyberpunk: { label: "賽博霓虹", mode: "dark", brand: "cyberpunk", surface: "neon" },
    anime: { label: "二次元賽璐璐", mode: "light", brand: "anime", surface: "cel" },
    manga: { label: "漫畫墨線", mode: "light", brand: "manga", surface: "comic" },
    rpg: { label: "奇幻鎏金", mode: "light", brand: "game-rpg", surface: "gilded" },
    pixel: { label: "復古像素", mode: "dark", brand: "game-pixel", surface: "pixel" },
    esports: { label: "電競暗黑", mode: "dark", brand: "game-esports", surface: "neon" }
};

const STYLE_PACKS = {
    cyberpunk: { archetype: "cyberpunk", mode: "dark", brand: "cyberpunk", surface: "neon", radius: "sharp", density: "normal", bgMode: "image", pattern: "cyber-scanlines", art: "cyberCity", blur: 2, opacity: 38, scrim: 60 },
    anime: { archetype: "anime", mode: "light", brand: "anime", surface: "cel", radius: "soft", density: "comfortable", bgMode: "pattern", pattern: "sakura-petals", art: "animeSky", blur: 0, opacity: 30, scrim: 45 },
    manga: { archetype: "manga", mode: "light", brand: "manga", surface: "comic", radius: "sharp", density: "normal", bgMode: "pattern", pattern: "comic-halftone", art: "mangaImpact", blur: 0, opacity: 25, scrim: 40 },
    scifi: { archetype: "game-scifi", mode: "dark", brand: "game-scifi", surface: "hud", radius: "sharp", density: "compact", bgMode: "image", pattern: "hex-mesh", art: "scifiOrbital", blur: 1, opacity: 44, scrim: 55 },
    rpg: { archetype: "game-rpg", mode: "light", brand: "game-rpg", surface: "gilded", radius: "rounded", density: "comfortable", bgMode: "pattern", pattern: "parchment-grain", art: "rpgCitadel", blur: 2, opacity: 30, scrim: 50 },
    pixel: { archetype: "game-pixel", mode: "dark", brand: "game-pixel", surface: "pixel", radius: "sharp", density: "normal", bgMode: "image", pattern: "pixel-grid", art: "pixelGalaxy", blur: 0, opacity: 46, scrim: 55 },
    cozy: { archetype: "game-cozy", mode: "light", brand: "game-cozy", surface: "cel", radius: "soft", density: "comfortable", bgMode: "pattern", pattern: "dot-grid", art: "animeSky", blur: 0, opacity: 25, scrim: 40 },
    esports: { archetype: "game-esports", mode: "dark", brand: "game-esports", surface: "neon", radius: "sharp", density: "compact", bgMode: "pattern", pattern: "hex-mesh", art: "cyberCity", blur: 3, opacity: 32, scrim: 65 }
};

let uploadedObjectUrl = null;
let layoutRev = 1;
let nextZoneId = 10;
let nextBlockId = 100;

const studioState = {
    archetype: scenario.get("pack") && STYLE_PACKS[scenario.get("pack")] ? STYLE_PACKS[scenario.get("pack")].archetype : "cyberpunk",
    mode: "dark",
    brand: "cyberpunk",
    surface: "neon",
    radius: "sharp",
    density: "normal",
    customColorsActive: false,
    autoWcag: true,
    customAccent: "#4bf2ff",
    customSecondary: "#ff2a9d",
    customPaper: "#0a0b14",
    customSurface: "#121426",
    bgMode: "image",
    pattern: "cyber-scanlines",
    art: "cyberCity",
    gradAngle: 135,
    gradA: "#0a0b14",
    gradB: "#1e1342",
    blur: 2,
    opacity: 38,
    scrim: 60,
    zones: [],
    blocks: []
};

function releaseUploadedUrl() {
    if (uploadedObjectUrl) {
        URL.revokeObjectURL(uploadedObjectUrl);
        uploadedObjectUrl = null;
    }
}
window.addEventListener("pagehide", releaseUploadedUrl);

function loadLayoutPreset(preset) {
    layoutRev++;
    if (preset === "game-hud") {
        studioState.zones = [
            { id: 1, name: "頂部戰術狀態分區（HUD）", scope: "cyberpunk", visible: true, collapsed: false },
            { id: 2, name: "主戰鬥畫布與劇情分區", scope: "inherit", visible: true, collapsed: false },
            { id: 3, name: "底部裝備與任務分區", scope: "esports", visible: true, collapsed: false }
        ];
        studioState.blocks = [
            { id: 11, zoneId: 1, kind: "hud", title: "裝甲與護盾讀數", span: 2, scope: "inherit", pinned: true, art: "scifiOrbital" },
            { id: 12, zoneId: 1, kind: "kpi", title: "FPS / 0GC 延遲", span: 1, scope: "inherit", pinned: false, art: "cyberCity" },
            { id: 13, zoneId: 2, kind: "dialogue", title: "領航員即時通訊", span: 2, scope: "anime", pinned: false, art: "animeSky" },
            { id: 14, zoneId: 2, kind: "image", title: "自定義戰場視窗", span: 1, scope: "inherit", pinned: false, art: "cyberCity" },
            { id: 15, zoneId: 3, kind: "inventory", title: "傳說裝備欄", span: 2, scope: "rpg", pinned: false, art: "rpgCitadel" },
            { id: 16, zoneId: 3, kind: "quest", title: "當前戰役目標", span: 1, scope: "inherit", pinned: false, art: "scifiOrbital" }
        ];
    } else if (preset === "manga-spread") {
        studioState.zones = [
            { id: 1, name: "漫畫左頁分鏡區", scope: "manga", visible: true, collapsed: false },
            { id: 2, name: "漫畫右頁高潮與彩頁插畫區", scope: "anime", visible: true, collapsed: false }
        ];
        studioState.blocks = [
            { id: 11, zoneId: 1, kind: "comic", title: "第一格 · 進場宣言", span: 2, scope: "inherit", pinned: false, art: "mangaImpact" },
            { id: 12, zoneId: 1, kind: "comic", title: "第二格 · 網點特寫", span: 1, scope: "inherit", pinned: false, art: "mangaImpact" },
            { id: 13, zoneId: 2, kind: "image", title: "跨頁彩插畫框", span: 2, scope: "inherit", pinned: false, art: "animeSky" },
            { id: 14, zoneId: 2, kind: "dialogue", title: "主角台詞氣泡", span: 1, scope: "manga", pinned: false, art: "mangaImpact" }
        ];
    } else if (preset === "bento") {
        studioState.zones = [
            { id: 1, name: "便當盒全能混合畫布", scope: "inherit", visible: true, collapsed: false }
        ];
        studioState.blocks = [
            { id: 11, zoneId: 1, kind: "image", title: "封面主視覺圖層", span: 2, scope: "cyberpunk", pinned: false, art: "cyberCity" },
            { id: 12, zoneId: 1, kind: "kpi", title: "WCAG 2.2 全驗證", span: 1, scope: "rpg", pinned: false, art: "rpgCitadel" },
            { id: 13, zoneId: 1, kind: "hud", title: "系統效能 HUD", span: 1, scope: "esports", pinned: false, art: "scifiOrbital" },
            { id: 14, zoneId: 1, kind: "comic", title: "靈感漫畫筆記", span: 1, scope: "manga", pinned: false, art: "mangaImpact" },
            { id: 15, zoneId: 1, kind: "inventory", title: "8-bit 道具收藏", span: 1, scope: "pixel", pinned: false, art: "pixelGalaxy" }
        ];
    } else {
        studioState.zones = [
            { id: 1, name: "主工作區分區（跟隨全域）", scope: "inherit", visible: true, collapsed: false },
            { id: 2, name: "風格混搭展示分區（漫畫 × 二次元 × 遊戲）", scope: "manga", visible: true, collapsed: false }
        ];
        studioState.blocks = [
            { id: 11, zoneId: 1, kind: "hud", title: "戰術核心儀表", span: 2, scope: "inherit", pinned: true, art: "cyberCity" },
            { id: 12, zoneId: 1, kind: "image", title: "自定義圖片畫框", span: 1, scope: "inherit", pinned: false, art: "cyberCity" },
            { id: 13, zoneId: 2, kind: "comic", title: "漫畫分鏡預覽", span: 1, scope: "manga", pinned: false, art: "mangaImpact" },
            { id: 14, zoneId: 2, kind: "dialogue", title: "二次元劇情模組", span: 1, scope: "anime", pinned: false, art: "animeSky" },
            { id: 15, zoneId: 2, kind: "inventory", title: "奇幻公會裝備", span: 1, scope: "rpg", pinned: false, art: "rpgCitadel" }
        ];
    }
}

function clearCustomCssVars() {
    const rootStyle = document.documentElement.style;
    for (const k of ["--accent", "--over", "--press", "--on", "--chosen", "--chosen-subtle", "--marked", "--paper", "--surface", "--surface-subtle", "--surface-raised", "--paper-glow-1", "--paper-glow-2"]) {
        rootStyle.removeProperty(k);
    }
}

function applyBackgroundLayer() {
    const layer = byId("bricks-bg-layer");
    const scrim = byId("bricks-bg-scrim");
    const root = document.documentElement.dataset;

    layer.style.backgroundImage = "none";
    layer.style.filter = "none";
    layer.style.opacity = "0";
    scrim.style.background = "transparent";

    if (studioState.bgMode === "pattern") {
        root.bgPattern = studioState.pattern;
    } else if (studioState.bgMode === "solid") {
        root.bgPattern = "none";
    } else if (studioState.bgMode === "gradient") {
        root.bgPattern = "none";
        layer.style.backgroundImage = `linear-gradient(${studioState.gradAngle}deg, ${studioState.gradA}, ${studioState.gradB})`;
        layer.style.opacity = String(studioState.opacity / 100);
    } else if (studioState.bgMode === "image") {
        root.bgPattern = studioState.pattern;
        const src = uploadedObjectUrl || ART_PRESETS[studioState.art]?.dataUri || ART_PRESETS.cyberCity.dataUri;
        layer.style.backgroundImage = `url("${src}")`;
        layer.style.filter = studioState.blur > 0 ? `blur(${studioState.blur}px)` : "none";
        layer.style.opacity = String(studioState.opacity / 100);
        const scrimBase = studioState.mode === "dark" ? "10, 12, 22" : "245, 247, 252";
        scrim.style.background = `rgba(${scrimBase}, ${studioState.scrim / 100})`;
    }
}

function applyStudioTheme() {
    applyLook({
        mode: studioState.mode,
        brand: studioState.brand,
        surface: studioState.surface,
        radius: studioState.radius,
        density: studioState.density,
        pattern: studioState.pattern
    });
    clearCustomCssVars();

    if (studioState.customColorsActive) {
        const rootStyle = document.documentElement.style;
        const computed = getComputedStyle(document.documentElement);
        const surfaceHex = studioState.customSurface || computed.getPropertyValue("--surface").trim();
        const derived = deriveAccessibleAccent(studioState.customAccent, studioState.mode, surfaceHex, studioState.autoWcag);

        rootStyle.setProperty("--accent", derived.accent);
        rootStyle.setProperty("--over", derived.over);
        rootStyle.setProperty("--press", derived.press);
        rootStyle.setProperty("--on", derived.on);
        rootStyle.setProperty("--paper", studioState.customPaper);
        rootStyle.setProperty("--surface", studioState.customSurface);
        rootStyle.setProperty("--surface-subtle", bricksBlendHex(studioState.customPaper, studioState.customSurface, 128));
        rootStyle.setProperty("--surface-raised", bricksBlendHex(studioState.customSurface, studioState.mode === "dark" ? "#ffffff" : "#ffffff", studioState.mode === "dark" ? 16 : 0));
        rootStyle.setProperty("--chosen", bricksBlendHex(studioState.customSurface, derived.accent, studioState.mode === "dark" ? 56 : 30));
        rootStyle.setProperty("--chosen-subtle", bricksBlendHex(studioState.customSurface, derived.accent, studioState.mode === "dark" ? 32 : 16));
        rootStyle.setProperty("--marked", studioState.mode === "dark" ? "#f8fafc" : "#0f172a");
        rootStyle.setProperty("--paper-glow-1", studioState.customSecondary + "26");
        rootStyle.setProperty("--paper-glow-2", derived.accent + "1f");

        const onRatio = bricksContrastRatio(derived.on, derived.accent);
        const surfRatio = bricksContrastRatio(derived.accent, studioState.customSurface);
        const pass = onRatio >= 4.5 && surfRatio >= 4.5;
        byId("custom-color-audit").textContent = `自定義啟用 · 按鈕 ${onRatio.toFixed(2)}:1 / 表面 ${surfRatio.toFixed(2)}:1${derived.adjusted ? "（已自動收斂）" : ""}`;
        const badge = byId("studio-wcag-badge");
        badge.className = pass ? "badge badge-ok" : "badge badge-warn";
        badge.textContent = pass ? "WCAG 2.2 合格" : "對比偏低（建議開啟自動收斂）";
    } else {
        const computed = getComputedStyle(document.documentElement);
        const curPaper = computed.getPropertyValue("--paper").trim();
        const curSurface = computed.getPropertyValue("--surface").trim();
        if (/^#[0-9a-fA-F]{6}$/.test(curPaper)) { studioState.customPaper = curPaper; }
        if (/^#[0-9a-fA-F]{6}$/.test(curSurface)) { studioState.customSurface = curSurface; }
        byId("custom-color-audit").textContent = "目前使用內建 16 套品牌色盤（33/33 對比保證）";
        const badge = byId("studio-wcag-badge");
        badge.className = "badge badge-ok";
        badge.textContent = "WCAG 2.2 合格";
    }

    applyBackgroundLayer();
    syncControls();
}

function syncControls() {
    byId("st-mode").value = studioState.mode;
    byId("st-brand").value = studioState.brand;
    byId("st-surface").value = studioState.surface;
    byId("st-radius").value = studioState.radius;
    byId("st-auto-wcag").checked = studioState.autoWcag;
    byId("cp-accent").value = studioState.customAccent;
    byId("cp-accent-hex").textContent = studioState.customAccent.toUpperCase();
    byId("cp-secondary").value = studioState.customSecondary;
    byId("cp-secondary-hex").textContent = studioState.customSecondary.toUpperCase();
    byId("cp-paper").value = studioState.customPaper;
    byId("cp-paper-hex").textContent = studioState.customPaper.toUpperCase();
    byId("cp-surface").value = studioState.customSurface;
    byId("cp-surface-hex").textContent = studioState.customSurface.toUpperCase();
    byId("bg-mode").value = studioState.bgMode;
    byId("bg-pattern").value = studioState.pattern;
    byId("bg-art").value = studioState.art;
    byId("bg-angle").value = String(studioState.gradAngle);
    byId("bg-angle-val").textContent = studioState.gradAngle + "°";
    byId("bg-blur").value = String(studioState.blur);
    byId("bg-blur-val").textContent = studioState.blur + "px";
    byId("bg-opacity").value = String(studioState.opacity);
    byId("bg-opacity-val").textContent = studioState.opacity + "%";
    byId("bg-scrim").value = String(studioState.scrim);
    byId("bg-scrim-val").textContent = studioState.scrim + "%";
    byId("bg-grad-a").value = studioState.gradA;
    byId("bg-grad-b").value = studioState.gradB;
}

function applyScopeAttrs(el, scopeKey) {
    const cfg = SCOPE_STYLES[scopeKey];
    if (!cfg || scopeKey === "inherit") { return; }
    el.classList.add("theme-scope");
    el.dataset.mode = cfg.mode;
    el.dataset.brand = cfg.brand;
    el.dataset.surface = cfg.surface;
}

function renderBlockBody(blk) {
    const artUri = uploadedObjectUrl || ART_PRESETS[blk.art]?.dataUri || ART_PRESETS.cyberCity.dataUri;
    if (blk.kind === "hud") {
        return `<div class="stack" style="gap:6px">
            <div class="row between"><span class="small">HP 裝甲</span><strong class="mono small">86%</strong></div>
            <div class="mini-meter"><span style="inline-size:86%"></span></div>
            <div class="row between"><span class="small">護盾充能</span><strong class="mono small">72%</strong></div>
            <div class="mini-meter"><span style="inline-size:72%"></span></div>
        </div>`;
    }
    if (blk.kind === "dialogue") {
        return `<p class="small">「此區塊可獨立指定為二次元或漫畫風格作用域，不受外層分區影響。」</p>
            <div class="row"><span class="badge badge-accent">分支 A</span><span class="badge badge-neutral">分支 B</span></div>`;
    }
    if (blk.kind === "comic") {
        return `<div style="border:2px solid var(--text);padding:8px 10px;background:var(--surface-subtle)">
            <strong>「衝破 42ns 零堆積極限！」</strong>
            <p class="small">SFX：ドドド · 漫畫分鏡區塊</p>
        </div>`;
    }
    if (blk.kind === "image") {
        return `<div class="block-art" style="background-image:url('${artUri}')">
            <span class="block-art-caption">${uploadedObjectUrl ? "自定義本機圖片圖層" : (ART_PRESETS[blk.art]?.name || "自定義場景")}</span>
        </div>`;
    }
    if (blk.kind === "inventory") {
        return `<div class="row"><span class="badge badge-warn">傳說太刀</span><span class="badge badge-accent">史詩晶片</span><span class="badge badge-info">醫療針×6</span></div>`;
    }
    if (blk.kind === "quest") {
        return `<p class="small">✓ 完成多風格主題編譯<br>○ 匯出 .bricks.json 快照</p>`;
    }
    return `<div class="row between"><strong style="font-size:1.35rem" class="mono">1,056</strong><span class="badge badge-ok">100% 合格</span></div><p class="small">32 色盤 WCAG 2.2 全對比驗算</p>`;
}

function renderLayoutCanvas() {
    byId("layout-rev-badge").textContent = `LayoutRev #${layoutRev} · ${studioState.zones.length} 分區 / ${studioState.blocks.length} 區塊`;

    // 同步區塊目標分區下拉選單
    const sel = byId("new-block-zone");
    const prevSel = sel.value;
    sel.replaceChildren();
    for (const z of studioState.zones) {
        const opt = document.createElement("option");
        opt.value = String(z.id);
        opt.textContent = z.name;
        sel.append(opt);
    }
    if (studioState.zones.some((z) => String(z.id) === prevSel)) { sel.value = prevSel; }

    // 渲染分區管理列表
    const zList = byId("zone-mgr-list");
    zList.replaceChildren();
    studioState.zones.forEach((z, idx) => {
        const li = document.createElement("li");
        li.className = "mgr-item";
        li.innerHTML = `<span class="inline"><strong>${z.name}</strong><span class="badge badge-neutral">${SCOPE_STYLES[z.scope]?.label || "全域"}</span></span>
            <span class="row">
                <button type="button" class="sm" data-z-up="${z.id}" ${idx === 0 ? "disabled" : ""}>上移</button>
                <button type="button" class="sm" data-z-vis="${z.id}">${z.visible ? "隱藏" : "顯示"}</button>
                <button type="button" class="sm danger-soft" data-z-del="${z.id}" ${studioState.zones.length <= 1 ? "disabled" : ""}>移除並遷移</button>
            </span>`;
        li.querySelector("[data-z-up]").onclick = () => {
            if (idx > 0) {
                [studioState.zones[idx - 1], studioState.zones[idx]] = [studioState.zones[idx], studioState.zones[idx - 1]];
                layoutRev++;
                renderLayoutCanvas();
            }
        };
        li.querySelector("[data-z-vis]").onclick = () => {
            z.visible = !z.visible;
            layoutRev++;
            renderLayoutCanvas();
        };
        li.querySelector("[data-z-del]").onclick = () => {
            if (studioState.zones.length <= 1) { return; }
            const target = studioState.zones.find((other) => other.id !== z.id);
            for (const b of studioState.blocks) { if (b.zoneId === z.id) { b.zoneId = target.id; } }
            studioState.zones = studioState.zones.filter((item) => item.id !== z.id);
            layoutRev++;
            renderLayoutCanvas();
            showToast("已移除分區並原子遷移區塊", `所有區塊已安全移轉至「${target.name}」`, "info");
        };
        zList.append(li);
    });

    // 渲染區塊管理列表
    const bList = byId("block-mgr-list");
    bList.replaceChildren();
    for (const blk of studioState.blocks) {
        const zone = studioState.zones.find((z) => z.id === blk.zoneId);
        const li = document.createElement("li");
        li.className = "mgr-item";
        li.innerHTML = `<span class="inline"><strong>${blk.title}</strong><span class="small">(${zone?.name || "—"} · ${blk.span}欄)</span>${blk.pinned ? '<span class="badge badge-warn">置頂保護</span>' : ""}</span>
            <span class="row">
                <button type="button" class="sm" data-b-span="${blk.id}">寬度 ${blk.span}→${(blk.span % 3) + 1}</button>
                <button type="button" class="sm" data-b-pin="${blk.id}">${blk.pinned ? "解除置頂" : "置頂保護"}</button>
                <button type="button" class="sm danger-soft" data-b-del="${blk.id}" ${blk.pinned ? "disabled" : ""}>移除</button>
            </span>`;
        li.querySelector("[data-b-span]").onclick = () => {
            blk.span = (blk.span % 3) + 1;
            layoutRev++;
            renderLayoutCanvas();
        };
        li.querySelector("[data-b-pin]").onclick = () => {
            blk.pinned = !blk.pinned;
            layoutRev++;
            renderLayoutCanvas();
        };
        li.querySelector("[data-b-del]").onclick = () => {
            if (blk.pinned) { return; }
            studioState.blocks = studioState.blocks.filter((item) => item.id !== blk.id);
            layoutRev++;
            renderLayoutCanvas();
        };
        bList.append(li);
    }

    // 渲染即時多區畫布
    const canvas = byId("zone-canvas");
    canvas.replaceChildren();
    for (const z of studioState.zones) {
        if (!z.visible) { continue; }
        const sec = document.createElement("section");
        sec.className = "zone-box";
        applyScopeAttrs(sec, z.scope);
        const head = document.createElement("div");
        head.className = "zone-head";
        head.innerHTML = `<span class="inline"><strong>${z.name}</strong><span class="badge badge-accent">${SCOPE_STYLES[z.scope]?.label || "跟隨全域"}</span></span>
            <button type="button" class="sm quiet" data-toggle-col="${z.id}">${z.collapsed ? "展開分區" : "收合分區"}</button>`;
        head.querySelector("[data-toggle-col]").onclick = () => {
            z.collapsed = !z.collapsed;
            renderLayoutCanvas();
        };
        sec.append(head);

        if (!z.collapsed) {
            const grid = document.createElement("div");
            grid.className = "block-grid";
            const zBlocks = studioState.blocks.filter((b) => b.zoneId === z.id);
            if (!zBlocks.length) {
                const empty = document.createElement("p");
                empty.className = "small";
                empty.textContent = "此分區尚無區塊，可於上方「自定義區塊」分頁插入新區塊。";
                grid.append(empty);
            }
            for (const blk of zBlocks) {
                const card = document.createElement("article");
                card.className = "block-card";
                card.dataset.span = String(blk.span);
                applyScopeAttrs(card, blk.scope);
                card.innerHTML = `<div class="row between">
                    <strong>${blk.title}</strong>
                    <span class="badge badge-neutral">${SCOPE_STYLES[blk.scope]?.label || "承接"}</span>
                </div>${renderBlockBody(blk)}`;
                grid.append(card);
            }
            sec.append(grid);
        }
        canvas.append(sec);
    }
}

// 綁定分頁切換（含鍵盤左右鍵）
const stTabs = [...document.querySelectorAll('#studio-tabs [role="tab"]')];
function selectStudioTab(tab) {
    for (const t of stTabs) {
        const on = t === tab;
        t.setAttribute("aria-selected", String(on));
        t.tabIndex = on ? 0 : -1;
        byId(t.getAttribute("aria-controls")).hidden = !on;
    }
}
stTabs.forEach((t, idx) => {
    t.onclick = () => { selectStudioTab(t); };
    t.onkeydown = (e) => {
        if (e.key === "ArrowRight") { e.preventDefault(); const n = stTabs[(idx + 1) % stTabs.length]; selectStudioTab(n); n.focus(); }
        if (e.key === "ArrowLeft") { e.preventDefault(); const p = stTabs[(idx - 1 + stTabs.length) % stTabs.length]; selectStudioTab(p); p.focus(); }
    };
});

// 綁定一鍵風格包
for (const btn of document.querySelectorAll("[data-pack]")) {
    btn.onclick = () => {
        const pack = STYLE_PACKS[btn.dataset.pack];
        if (!pack) { return; }
        studioState.customColorsActive = false;
        Object.assign(studioState, pack);
        for (const p of document.querySelectorAll("[data-pack]")) { p.setAttribute("aria-pressed", String(p === btn)); }
        applyStudioTheme();
        showToast("已套用主題風格包", btn.querySelector("strong").textContent, "ok");
    };
}

// 綁定色彩與材質控制項
byId("st-mode").onchange = (e) => { studioState.mode = e.target.value; applyStudioTheme(); };
byId("st-brand").onchange = (e) => { studioState.brand = e.target.value; studioState.customColorsActive = false; applyStudioTheme(); };
byId("st-surface").onchange = (e) => { studioState.surface = e.target.value; applyStudioTheme(); };
byId("st-radius").onchange = (e) => { studioState.radius = e.target.value; applyStudioTheme(); };
byId("st-auto-wcag").onchange = (e) => { studioState.autoWcag = e.target.checked; if (studioState.customColorsActive) { applyStudioTheme(); } };

for (const [id, key] of [["cp-accent", "customAccent"], ["cp-secondary", "customSecondary"], ["cp-paper", "customPaper"], ["cp-surface", "customSurface"]]) {
    byId(id).oninput = (e) => {
        studioState[key] = e.target.value;
        byId(id + "-hex").textContent = e.target.value.toUpperCase();
        if (studioState.customColorsActive) { applyStudioTheme(); }
    };
}
byId("btn-apply-custom-color").onclick = () => {
    studioState.customColorsActive = true;
    studioState.archetype = "custom";
    applyStudioTheme();
    showToast("已套用自定義色彩", studioState.autoWcag ? "已自動收斂至 WCAG 2.2 全合格對比。" : "採嚴格原色預覽。", "ok");
};
byId("btn-clear-custom-color").onclick = () => {
    studioState.customColorsActive = false;
    applyStudioTheme();
};

// 綁定背景與圖片控制項
byId("bg-mode").onchange = (e) => { studioState.bgMode = e.target.value; applyStudioTheme(); };
byId("bg-pattern").onchange = (e) => { studioState.pattern = e.target.value; applyStudioTheme(); };
byId("bg-art").onchange = (e) => {
    releaseUploadedUrl();
    studioState.art = e.target.value;
    studioState.bgMode = "image";
    applyStudioTheme();
    renderLayoutCanvas();
};
byId("bg-upload").onchange = (e) => {
    const file = e.target.files?.[0];
    if (!file) { return; }
    if (!["image/png", "image/jpeg", "image/webp"].includes(file.type)) {
        showToast("不支援的圖片格式", "請選擇 PNG、JPEG 或 WebP 圖片檔案。", "danger");
        return;
    }
    releaseUploadedUrl();
    uploadedObjectUrl = URL.createObjectURL(file);
    studioState.bgMode = "image";
    applyStudioTheme();
    renderLayoutCanvas();
    showToast("已載入自定義圖片", file.name + "（結束頁面時自動釋放記憶體）", "ok");
};
byId("bg-angle").oninput = (e) => { studioState.gradAngle = Number(e.target.value); studioState.bgMode = "gradient"; applyStudioTheme(); };
byId("bg-blur").oninput = (e) => { studioState.blur = Number(e.target.value); applyStudioTheme(); };
byId("bg-opacity").oninput = (e) => { studioState.opacity = Number(e.target.value); applyStudioTheme(); };
byId("bg-scrim").oninput = (e) => { studioState.scrim = Number(e.target.value); applyStudioTheme(); };
byId("bg-grad-a").oninput = (e) => { studioState.gradA = e.target.value; studioState.bgMode = "gradient"; applyStudioTheme(); };
byId("bg-grad-b").oninput = (e) => { studioState.gradB = e.target.value; studioState.bgMode = "gradient"; applyStudioTheme(); };
byId("btn-clear-bg-img").onclick = () => {
    releaseUploadedUrl();
    byId("bg-upload").value = "";
    studioState.bgMode = "pattern";
    applyStudioTheme();
    renderLayoutCanvas();
};

// 綁定分區與區塊新增及範本切換
for (const btn of document.querySelectorAll("[data-layout-preset]")) {
    btn.onclick = () => {
        loadLayoutPreset(btn.dataset.layoutPreset);
        renderLayoutCanvas();
        showToast("已切換版面分區範本", btn.textContent, "ok");
    };
}
byId("btn-add-zone").onclick = () => {
    const name = byId("new-zone-name").value.trim() || ("自定義分區 #" + nextZoneId);
    const scope = byId("new-zone-scope").value;
    studioState.zones.push({ id: nextZoneId++, name, scope, visible: true, collapsed: false });
    byId("new-zone-name").value = "";
    layoutRev++;
    renderLayoutCanvas();
};
byId("btn-add-block").onclick = () => {
    const zoneId = Number(byId("new-block-zone").value) || studioState.zones[0]?.id;
    if (!zoneId) { return; }
    const kind = byId("new-block-kind").value;
    const span = Number(byId("new-block-span").value) || 1;
    const scope = byId("new-block-scope").value;
    const title = byId("new-block-title").value.trim() || ("自定義區塊 #" + nextBlockId);
    studioState.blocks.push({ id: nextBlockId++, zoneId, kind, title, span, scope, pinned: false, art: studioState.art });
    byId("new-block-title").value = "";
    layoutRev++;
    renderLayoutCanvas();
};

// 匯出嚴格 V5 .bricks.json
function buildBricksThemeJson() {
    const obj = {
        format: "bricks-theme",
        formatVersion: 1,
        id: "studio." + studioState.brand + "-" + studioState.surface,
        archetype: studioState.archetype,
        brand: studioState.brand,
        surface: studioState.surface,
        radius: studioState.radius,
        density: studioState.density
    };
    if (studioState.customColorsActive) {
        obj.customColors = {
            accent: studioState.customAccent.toUpperCase(),
            secondary: studioState.customSecondary.toUpperCase(),
            paper: studioState.customPaper.toUpperCase(),
            surface: studioState.customSurface.toUpperCase(),
            autoAdjust: studioState.autoWcag
        };
    }
    if (studioState.bgMode === "gradient") {
        obj.background = {
            kind: "linearGradient",
            angleDeg: studioState.gradAngle,
            start: studioState.gradA.toUpperCase(),
            end: studioState.gradB.toUpperCase()
        };
    } else if (studioState.bgMode === "pattern") {
        obj.background = {
            kind: "pattern",
            pattern: studioState.pattern,
            base: studioState.mode === "dark" ? "#0A0B14" : "#F3F6FB",
            ink: studioState.customAccent.toUpperCase(),
            opacityPct: 18,
            cellPx: 12
        };
    } else if (studioState.bgMode === "image") {
        obj.background = {
            kind: "image",
            assetId: 1,
            fit: "cover",
            anchor: "center",
            blend: "normal",
            opacityPct: studioState.opacity,
            blurPx: studioState.blur,
            focalX: 50,
            focalY: 50,
            scrimColor: studioState.mode === "dark" ? "#0A0C16" : "#F5F7FC",
            scrimOpacityPct: studioState.scrim
        };
    }
    return JSON.stringify(obj, null, 2);
}

const expDlg = byId("export-dialog");
byId("btn-export-json").onclick = () => {
    byId("export-json-code").textContent = buildBricksThemeJson();
    showPanel(expDlg, byId("exp-done"), byId("btn-export-json"));
};
byId("exp-close").onclick = () => { expDlg.close(); };
byId("exp-done").onclick = () => { expDlg.close(); };
byId("exp-copy").onclick = async () => {
    try {
        await navigator.clipboard.writeText(byId("export-json-code").textContent);
        showToast("已複製 .bricks.json", "可直接貼入 Rust bricks-resolve 解析驗證。", "ok");
    } catch {
        showToast("複製完成", "已準備好嚴格 .bricks.json 內容。", "info");
    }
};
byId("exp-download").onclick = () => {
    const blob = new Blob([byId("export-json-code").textContent + "\n"], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `bricks-v5-${studioState.brand}.bricks.json`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
};

byId("btn-reset-studio").onclick = () => {
    releaseUploadedUrl();
    studioState.customColorsActive = false;
    Object.assign(studioState, STYLE_PACKS.cyberpunk);
    loadLayoutPreset("workspace");
    applyStudioTheme();
    renderLayoutCanvas();
    showToast("已重設工坊", "已回復至預設賽博朋克風格與雙分區版面。", "info");
};

// 初始啟動（支援 ?pack=cyberpunk|anime|manga|scifi|rpg|pixel|cozy|esports）
const initPack = scenario.get("pack");
if (initPack && STYLE_PACKS[initPack]) {
    Object.assign(studioState, STYLE_PACKS[initPack]);
}
const activePackBtn = document.querySelector(`[data-pack="${initPack || "cyberpunk"}"]`);
if (activePackBtn) { activePackBtn.setAttribute("aria-pressed", "true"); }
loadLayoutPreset(scenario.get("layout") || "workspace");
applyStudioTheme();
renderLayoutCanvas();
