"use strict";

window.addEventListener("DOMContentLoaded", () => {
    const init = initialValue("bricks-bento-v6", {
        mode: "light",
        brand: "frost",
        surface: "bento",
        radius: "soft",
        density: "comfortable"
    });
    applyLook(init);
    buildHeader("bento");

    /* ======================================================================
       0. 頂部 Bento 氣質預設切換
       ====================================================================== */
    const lookPresets = {
        "frost-light": { mode: "light", brand: "frost", surface: "bento", radius: "soft", pattern: "none" },
        "nordic-light": { mode: "light", brand: "nordic", surface: "bento", radius: "soft", pattern: "none" },
        "frost-dark": { mode: "dark", brand: "frost", surface: "bento", radius: "soft", pattern: "none" },
        "glass-plum": { mode: "dark", brand: "plum", surface: "glass", radius: "soft", pattern: "none" }
    };
    document.querySelectorAll("[data-bento-look]").forEach((btn) => {
        btn.onclick = () => {
            const p = lookPresets[btn.dataset.bentoLook];
            if (!p) { return; }
            applyLook(p);
            document.querySelectorAll("[data-bento-look]").forEach((b) => {
                b.setAttribute("aria-pressed", String(b === btn));
            });
        };
    });

    /* ======================================================================
       1. input-otp（單一來源槽位、貼上淨化、退格與自動推進）
       ====================================================================== */
    const otpSlots = [...document.querySelectorAll("#bento-otp .otp-slot")];
    const otpHint = byId("otp-hint");
    function setOtpActive(idx) {
        otpSlots.forEach((s, i) => s.classList.toggle("is-active", i === idx));
    }
    function checkOtpDone() {
        const code = otpSlots.map((s) => s.value).join("");
        if (code.length === otpSlots.length) {
            otpHint.textContent = "驗證碼 " + code + " 驗證通過";
            showToast("簡訊驗證通過", "驗證碼 " + code + " 已自動核驗。", "ok");
        } else {
            otpHint.textContent = "簡訊驗證碼已發送 · 支援直接貼上 5 位數字";
        }
    }
    otpSlots.forEach((slot, idx) => {
        slot.addEventListener("focus", () => setOtpActive(idx));
        slot.addEventListener("input", () => {
            const cleaned = slot.value.replace(/\D/g, "");
            slot.value = cleaned.slice(-1);
            if (slot.value && idx + 1 < otpSlots.length) {
                otpSlots[idx + 1].focus();
            }
            checkOtpDone();
        });
        slot.addEventListener("keydown", (e) => {
            if (e.key === "Backspace" && !slot.value && idx > 0) {
                otpSlots[idx - 1].value = "";
                otpSlots[idx - 1].focus();
                checkOtpDone();
            } else if (e.key === "ArrowLeft" && idx > 0) {
                e.preventDefault();
                otpSlots[idx - 1].focus();
            } else if (e.key === "ArrowRight" && idx + 1 < otpSlots.length) {
                e.preventDefault();
                otpSlots[idx + 1].focus();
            }
        });
        slot.addEventListener("paste", (e) => {
            e.preventDefault();
            const digits = (e.clipboardData?.getData("text") || "").replace(/\D/g, "");
            if (!digits) { return; }
            let cur = idx;
            for (const ch of digits) {
                if (cur >= otpSlots.length) { break; }
                otpSlots[cur++].value = ch;
            }
            otpSlots[Math.min(cur, otpSlots.length - 1)].focus();
            checkOtpDone();
        });
    });

    /* ======================================================================
       2. 統一價格與 NumberFlow 滾動引擎（連動航程、直飛、日曆晚數、乘客與選座）
       ====================================================================== */
    const state = {
        trip: "round",
        directOnly: true,
        nights: 4,
        passengers: 1,
        seatFee: 60,
        seatLabel: "15A",
        displayedPrice: 1924,
        fxSwapped: false
    };
    const priceEl = byId("price-flow");
    const priceTripLabel = byId("price-trip-label");
    const priceNightsLabel = byId("price-nights-label");
    const priceTrendBadge = byId("price-trend-badge");
    let priceRaf = 0;

    function computeTotalPrice() {
        const basePerNight = state.trip === "round" ? 416 : state.trip === "oneway" ? 265 : 520;
        const directAdd = state.directOnly ? 200 : 0;
        const perPax = basePerNight * Math.max(1, state.nights) + directAdd + state.seatFee;
        return perPax * state.passengers;
    }

    function animateNumberFlow(target) {
        if (priceRaf) { cancelAnimationFrame(priceRaf); priceRaf = 0; }
        const start = state.displayedPrice;
        const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
        if (reduced || start === target) {
            state.displayedPrice = target;
            priceEl.textContent = "¥" + target.toLocaleString("en-US");
            return;
        }
        priceEl.classList.add("is-rolling");
        const t0 = performance.now();
        const dur = 280;
        function step(now) {
            const p = Math.min(1, (now - t0) / dur);
            const eased = 1 - Math.pow(1 - p, 3);
            const cur = Math.round(start + (target - start) * eased);
            state.displayedPrice = cur;
            priceEl.textContent = "¥" + cur.toLocaleString("en-US");
            if (p < 1) { priceRaf = requestAnimationFrame(step); }
            else { priceEl.classList.remove("is-rolling"); priceRaf = 0; }
        }
        priceRaf = requestAnimationFrame(step);
    }

    function syncPrice() {
        const tripNames = { round: "往返總價", oneway: "單程總價", multi: "多程總價" };
        priceTripLabel.textContent = tripNames[state.trip];
        priceNightsLabel.textContent = state.nights + " 晚";
        const total = computeTotalPrice();
        priceTrendBadge.textContent = total <= 2200 ? "↓ 比上週低" : "↗ 熱門時段";
        animateNumberFlow(total);
    }

    // Segmented Control
    document.querySelectorAll("#trip-seg .seg-btn").forEach((btn) => {
        btn.onclick = () => {
            state.trip = btn.dataset.trip;
            document.querySelectorAll("#trip-seg .seg-btn").forEach((b) => {
                b.setAttribute("aria-checked", String(b === btn));
            });
            syncPrice();
        };
    });

    // Direct Flight Switch
    const swDirect = byId("sw-direct");
    swDirect.onclick = () => {
        state.directOnly = !state.directOnly;
        swDirect.setAttribute("aria-checked", String(state.directOnly));
        syncPrice();
    };

    // Budget Slider
    const budgetRange = byId("budget-range");
    const budgetVal = byId("budget-val");
    budgetRange.oninput = () => {
        budgetVal.textContent = "¥" + Number(budgetRange.value).toLocaleString("en-US");
    };

    // Currency Swap
    byId("fx-swap-btn").onclick = () => {
        state.fxSwapped = !state.fxSwapped;
        byId("fx-left-label").textContent = state.fxSwapped ? "日元" : "人民幣";
        byId("fx-left-val").textContent = state.fxSwapped ? "10,000" : "500";
        byId("fx-right-label").textContent = state.fxSwapped ? "人民幣" : "日元";
        byId("fx-right-val").textContent = state.fxSwapped ? "500" : "10,000";
    };

    // Context Menu Card
    const menuMsgs = {
        reschedule: ["已開啟改簽視窗", "可免手續費改簽至前後 3 日航班。", "info"],
        share: ["行程連結已複製", "已產生唯讀共享連結，隨時可撤銷。", "ok"],
        calendar: ["已加入系統日曆", "12/24 – 12/28 東京行程已寫入行事曆。", "ok"],
        refund: ["退票試算完成", "起飛前 72 小時可全額退還 ¥" + state.displayedPrice.toLocaleString("en-US") + "。", "warn"]
    };
    document.querySelectorAll("[data-menu-act]").forEach((btn) => {
        btn.onclick = () => {
            const [t, d, tone] = menuMsgs[btn.dataset.menuAct];
            showToast(t, d, tone);
        };
    });

    // cmdk trigger
    byId("bento-cmd-trigger").onclick = () => {
        if (window.bricksOpenCommandPalette) { window.bricksOpenCommandPalette(); }
    };

    // Passenger Stepper + Lock Price Sonner Promise
    const paxVal = byId("pax-val");
    byId("pax-dec").onclick = () => {
        if (state.passengers > 1) { state.passengers--; paxVal.textContent = String(state.passengers); syncPrice(); }
    };
    byId("pax-inc").onclick = () => {
        if (state.passengers < 9) { state.passengers++; paxVal.textContent = String(state.passengers); syncPrice(); }
    };
    byId("btn-lock-price").onclick = () => {
        const locked = computeTotalPrice();
        showPromiseToast(
            "正在鎖定即時票價與艙位…",
            state.passengers + " 位乘客 · " + state.nights + " 晚 · 座位 " + state.seatLabel,
            520,
            () => ({
                title: "已鎖定價格 ¥" + locked.toLocaleString("en-US"),
                detail: "票價與座位 " + state.seatLabel + " 保留 15 分鐘。",
                tone: "ok"
            })
        );
    };

    /* ======================================================================
       3. embla-carousel 風景輪播
       ====================================================================== */
    const slides = [
        {
            title: "雪山",
            sub: "6天5晚",
            svg: '<svg viewBox="0 0 600 338" xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="sm-sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#c9defa"/><stop offset="100%" stop-color="#e9f2fe"/></linearGradient></defs><rect width="600" height="338" fill="url(#sm-sky)"/><circle cx="485" cy="58" r="34" fill="#ffffff" opacity=".88"/><polygon points="20,338 152,126 286,338" fill="#89a5c7"/><polygon points="152,126 116,184 152,168 186,184" fill="#ffffff" opacity=".85"/><polygon points="150,338 352,66 565,338" fill="#5e7699"/><polygon points="352,66 294,146 352,122 412,146" fill="#f8fbff"/><polygon points="340,338 486,154 620,338" fill="#465c7d"/><polygon points="486,154 452,198 486,186 520,198" fill="#eaf2ff" opacity=".9"/></svg>'
        },
        {
            title: "京都古街",
            sub: "4天3晚",
            svg: '<svg viewBox="0 0 600 338" xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="ky-sky" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#fde4cf"/><stop offset="100%" stop-color="#f7c8c8"/></linearGradient></defs><rect width="600" height="338" fill="url(#ky-sky)"/><circle cx="450" cy="84" r="46" fill="#ff9f68" opacity=".65"/><path d="M0 245 Q180 200 360 235 T600 220 L600 338 L0 338 Z" fill="#6b4458"/><path d="M180 245 h240 v18 h-240 z M210 263 v75 h20 v-75 z M370 263 v75 h20 v-75 z M165 215 Q300 202 435 215 L425 232 H175 Z" fill="#c93b3b"/></svg>'
        },
        {
            title: "沖繩海岸",
            sub: "5天4晚",
            svg: '<svg viewBox="0 0 600 338" xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="ok-sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#9bd8ff"/><stop offset="60%" stop-color="#dff4ff"/><stop offset="100%" stop-color="#22a6b3"/></linearGradient></defs><rect width="600" height="338" fill="url(#ok-sky)"/><circle cx="120" cy="76" r="32" fill="#fff7d6"/><rect y="206" width="600" height="132" fill="#1890a8"/><path d="M0 250 Q150 232 300 252 T600 244 L600 338 L0 338 Z" fill="#0d6b80"/><path d="M0 292 Q180 278 360 296 T600 288 L600 338 L0 338 Z" fill="#f5e3c6"/></svg>'
        },
        {
            title: "極光營地",
            sub: "7天6晚",
            svg: '<svg viewBox="0 0 600 338" xmlns="http://www.w3.org/2000/svg"><rect width="600" height="338" fill="#10182b"/><path d="M0 120 Q160 40 320 110 T600 70 L600 175 Q420 120 260 175 T0 155 Z" fill="#34d399" opacity=".38"/><path d="M40 85 Q240 20 420 90 T600 50 L600 125 Q400 80 200 130 T40 110 Z" fill="#60a5fa" opacity=".34"/><polygon points="0,338 180,190 360,338" fill="#1d2b44"/><polygon points="240,338 450,168 620,338" fill="#152136"/></svg>'
        }
    ];
    let slideIdx = 0;
    const track = byId("carousel-track");
    const dots = byId("car-dots");
    slides.forEach((s, i) => {
        const el = document.createElement("div");
        el.className = "car-slide";
        el.innerHTML = s.svg + '<div class="car-overlay"><strong>' + s.title + "</strong><span>" + s.sub + "</span></div>";
        track.append(el);
        const dot = document.createElement("button");
        dot.type = "button";
        dot.className = "car-dot";
        dot.setAttribute("role", "tab");
        dot.setAttribute("aria-label", "切換至第 " + (i + 1) + " 張：" + s.title);
        dot.onclick = () => goSlide(i);
        dots.append(dot);
    });
    function goSlide(next) {
        slideIdx = (next + slides.length) % slides.length;
        const rtl = document.documentElement.dir === "rtl";
        track.style.transform = "translateX(" + (rtl ? slideIdx * 100 : -slideIdx * 100) + "%)";
        [...dots.children].forEach((d, i) => d.setAttribute("aria-selected", String(i === slideIdx)));
    }
    byId("car-prev").onclick = () => goSlide(slideIdx - 1);
    byId("car-next").onclick = () => goSlide(slideIdx + 1);
    byId("carousel-viewport").addEventListener("keydown", (e) => {
        if (e.key === "ArrowLeft") { e.preventDefault(); goSlide(slideIdx - 1); }
        if (e.key === "ArrowRight") { e.preventDefault(); goSlide(slideIdx + 1); }
    });
    goSlide(0);
    document.querySelectorAll("[data-jump-slide]").forEach((btn) => {
        btn.onclick = () => {
            goSlide(Number(btn.dataset.jumpSlide));
            showToast("已切換靈感風景", slides[slideIdx].title + " · " + slides[slideIdx].sub, "info");
        };
    });

    /* ======================================================================
       4. dnd-kit 雙感測器可排序行程清單（Pointer Drag + Keyboard Space/Arrows）
       ====================================================================== */
    const times = ["06:10", "09:30", "14:00", "18:30"];
    let itinerary = [
        { id: "it-1", title: "老街早餐", sub: "走路 6 分鐘", emoji: "☕", bg: "linear-gradient(135deg,#fb923c,#ea580c)" },
        { id: "it-2", title: "美術館", sub: "地鐵 3 站", emoji: "🏛", bg: "linear-gradient(135deg,#818cf8,#4f46e5)" },
        { id: "it-3", title: "海邊騎車", sub: "租車點在碼頭", emoji: "🚲", bg: "linear-gradient(135deg,#34d399,#059669)" },
        { id: "it-4", title: "山頂看日出", sub: "纜車 5:40 首班", emoji: "🌅", bg: "linear-gradient(135deg,#fb7185,#e11d48)" }
    ];
    let kbGrabbedId = null;
    let kbSnapshot = null;
    let dragSrcIdx = -1;
    const itinList = byId("itinerary-list");
    const itinLive = byId("itinerary-live");

    function renderItinerary(focusId = null) {
        itinList.replaceChildren();
        itinerary.forEach((item, idx) => {
            const li = document.createElement("li");
            li.className = "itin-row";
            li.draggable = true;
            li.dataset.index = String(idx);
            const grabbed = kbGrabbedId === item.id;
            li.innerHTML = `
                <span class="itin-time mono">${times[idx]}</span>
                <div class="itin-item ${grabbed ? "is-grabbed" : ""}">
                    <span class="itin-badge" style="background:${item.bg}" aria-hidden="true">${item.emoji}</span>
                    <div class="itin-meta">
                        <strong>${item.title}</strong>
                        <span class="bento-caption">${item.sub}</span>
                    </div>
                    <button type="button" class="itin-handle" data-grab-id="${item.id}" aria-label="排序 ${item.title}（目前第 ${idx + 1} 位）">${icon("grip", "icon-sm")}</button>
                </div>`;
            li.addEventListener("dragstart", () => { dragSrcIdx = idx; li.querySelector(".itin-item").classList.add("is-grabbed"); });
            li.addEventListener("dragover", (e) => { e.preventDefault(); });
            li.addEventListener("drop", (e) => {
                e.preventDefault();
                if (dragSrcIdx >= 0 && dragSrcIdx !== idx) {
                    const [moved] = itinerary.splice(dragSrcIdx, 1);
                    itinerary.splice(idx, 0, moved);
                    itinLive.textContent = "已將「" + moved.title + "」移至 " + times[idx] + "（第 " + (idx + 1) + " 位）。";
                    renderItinerary();
                }
                dragSrcIdx = -1;
            });
            li.addEventListener("dragend", () => { dragSrcIdx = -1; renderItinerary(); });
            const handle = li.querySelector(".itin-handle");
            handle.addEventListener("keydown", (e) => {
                if (e.key === " " || e.key === "Enter") {
                    e.preventDefault();
                    if (kbGrabbedId === item.id) {
                        kbGrabbedId = null;
                        kbSnapshot = null;
                        itinLive.textContent = "已放下「" + item.title + "」於第 " + (idx + 1) + " 位。";
                        renderItinerary(item.id);
                    } else {
                        kbGrabbedId = item.id;
                        kbSnapshot = [...itinerary];
                        itinLive.textContent = "已拾起「" + item.title + "」，請用 ↑/↓ 調整位置，Space 放下或 Esc 還原。";
                        renderItinerary(item.id);
                    }
                } else if (kbGrabbedId === item.id && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
                    e.preventDefault();
                    const next = Math.max(0, Math.min(itinerary.length - 1, idx + (e.key === "ArrowUp" ? -1 : 1)));
                    if (next !== idx) {
                        const [m] = itinerary.splice(idx, 1);
                        itinerary.splice(next, 0, m);
                        itinLive.textContent = "預覽移動「" + m.title + "」至第 " + (next + 1) + " 位。";
                        renderItinerary(item.id);
                    }
                } else if (kbGrabbedId === item.id && e.key === "Escape") {
                    e.preventDefault();
                    if (kbSnapshot) { itinerary = kbSnapshot; }
                    kbGrabbedId = null;
                    kbSnapshot = null;
                    itinLive.textContent = "已取消排序並還原原順序。";
                    renderItinerary(item.id);
                }
            });
            itinList.append(li);
        });
        if (focusId) {
            itinList.querySelector('[data-grab-id="' + focusId + '"]')?.focus();
        }
    }
    renderItinerary();

    /* ======================================================================
       5. 價格走勢折線圖
       ====================================================================== */
    const trendData = [
        { day: "12/18", price: 2180, y: 66 },
        { day: "12/19", price: 2050, y: 56 },
        { day: "12/20", price: 2290, y: 40 },
        { day: "12/21", price: 2190, y: 48 },
        { day: "12/22", price: 2340, y: 34 },
        { day: "12/23", price: 2010, y: 24 },
        { day: "12/24", price: 1924, y: 16 }
    ];
    let activeTrendIdx = 6;
    function renderTrend() {
        const svg = byId("trend-svg");
        const stepX = 320 / (trendData.length - 1);
        const pts = trendData.map((d, i) => [20 + i * stepX, d.y]);
        const linePath = pts.map((p, i) => (i ? "L" : "M") + p[0].toFixed(1) + " " + p[1]).join(" ");
        const areaPath = linePath + " L340 84 L20 84 Z";
        const active = pts[activeTrendIdx];
        const circles = pts.map((p, i) => {
            const isAct = i === activeTrendIdx;
            return `<circle class="trend-dot-btn" data-tidx="${i}" cx="${p[0].toFixed(1)}" cy="${p[1]}" r="${isAct ? 6 : 3.5}" fill="${isAct ? "var(--surface)" : "var(--accent)"}" stroke="${isAct ? "#e11d48" : "var(--surface)"}" stroke-width="${isAct ? 3.5 : 1.5}"/>`;
        }).join("");
        svg.innerHTML = `
            <defs><linearGradient id="tr-fill" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="var(--accent)" stop-opacity=".22"/><stop offset="100%" stop-color="var(--accent)" stop-opacity="0"/></linearGradient></defs>
            <path d="${areaPath}" fill="url(#tr-fill)"/>
            <path d="${linePath}" fill="none" stroke="var(--accent)" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>
            ${circles}`;
        byId("trend-readout").textContent = trendData[activeTrendIdx].day + " · ¥" + trendData[activeTrendIdx].price.toLocaleString("en-US");
        svg.querySelectorAll("[data-tidx]").forEach((dot) => {
            dot.onclick = () => { activeTrendIdx = Number(dot.dataset.tidx); renderTrend(); };
        });
    }
    renderTrend();

    /* ======================================================================
       6. react-day-picker 區間日曆（預設 2026-12-24 ～ 2026-12-28）
       ====================================================================== */
    let calYear = 2026;
    let calMonth = 12;
    let rangeStart = "2026-12-24";
    let rangeEnd = "2026-12-28";

    function fmtIso(y, m, d) {
        return y + "-" + String(m).padStart(2, "0") + "-" + String(d).padStart(2, "0");
    }
    function daysBetween(a, b) {
        const da = Date.UTC(...a.split("-").map((v, i) => i === 1 ? Number(v) - 1 : Number(v)));
        const db = Date.UTC(...b.split("-").map((v, i) => i === 1 ? Number(v) - 1 : Number(v)));
        return Math.round(Math.abs(db - da) / 86400000);
    }
    function renderBentoCal() {
        byId("bento-cal-title").textContent = calYear + " 年 " + calMonth + " 月";
        const grid = byId("bento-cal-days");
        grid.replaceChildren();
        const first = new Date(Date.UTC(calYear, calMonth - 1, 1));
        const lead = (first.getUTCDay() + 6) % 7; // Monday = 0
        const dim = new Date(Date.UTC(calYear, calMonth, 0)).getUTCDate();
        for (let i = 0; i < lead; i++) {
            const pad = document.createElement("span");
            grid.append(pad);
        }
        for (let d = 1; d <= dim; d++) {
            const iso = fmtIso(calYear, calMonth, d);
            const btn = document.createElement("button");
            btn.type = "button";
            btn.className = "cal-day";
            btn.textContent = String(d);
            btn.dataset.iso = iso;
            const isStart = iso === rangeStart;
            const isEnd = iso === rangeEnd;
            const inRange = rangeStart && rangeEnd && iso > rangeStart && iso < rangeEnd;
            if (isStart || isEnd) { btn.classList.add("is-edge"); btn.setAttribute("aria-pressed", "true"); }
            else if (inRange) { btn.classList.add("is-in-range"); }
            btn.onclick = () => {
                if (!rangeStart || (rangeStart && rangeEnd)) {
                    rangeStart = iso;
                    rangeEnd = null;
                } else {
                    if (iso < rangeStart) { rangeEnd = rangeStart; rangeStart = iso; }
                    else { rangeEnd = iso; }
                    state.nights = Math.max(1, daysBetween(rangeStart, rangeEnd));
                    syncPrice();
                }
                renderBentoCal();
            };
            grid.append(btn);
        }
    }
    byId("bento-cal-prev").onclick = () => {
        calMonth--;
        if (calMonth < 1) { calMonth = 12; calYear--; }
        renderBentoCal();
    };
    byId("bento-cal-next").onclick = () => {
        calMonth++;
        if (calMonth > 12) { calMonth = 1; calYear++; }
        renderBentoCal();
    };
    renderBentoCal();

    /* ======================================================================
       7. 互動機艙選座矩陣（SeatMapEngine）
       ====================================================================== */
    const cols = [11, 12, 13, 14, 15, 16, 17, 18];
    const occupiedSeats = new Set(["11E", "12F", "13D", "14E", "15D", "16F", "11B", "12C", "13B", "14C", "16B", "17C", "18B"]);
    const feeForSeat = (rowChar, colNum) => (colNum === 11 ? 90 : (rowChar === "A" || rowChar === "F") ? 60 : 40);

    function renderSeatMap() {
        const mat = byId("seatmap-matrix");
        mat.replaceChildren();
        const addSeatRow = (letter) => {
            const lbl = document.createElement("span");
            lbl.className = "seat-row-label";
            lbl.textContent = letter;
            mat.append(lbl);
            cols.forEach((num) => {
                const code = num + letter;
                const btn = document.createElement("button");
                btn.type = "button";
                btn.className = "seat-cell";
                btn.dataset.seat = code;
                const occ = occupiedSeats.has(code);
                const sel = state.seatLabel === code;
                if (occ) {
                    btn.classList.add("is-occupied");
                    btn.disabled = true;
                    btn.setAttribute("aria-label", "座位 " + code + " 已售出");
                } else if (sel) {
                    btn.classList.add("is-selected");
                    btn.textContent = "✓";
                    btn.setAttribute("aria-pressed", "true");
                    btn.setAttribute("aria-label", "已選座位 " + code);
                } else {
                    btn.setAttribute("aria-pressed", "false");
                    btn.setAttribute("aria-label", "選擇座位 " + code + "（選座費 ¥" + feeForSeat(letter, num) + "）");
                }
                btn.onclick = () => {
                    state.seatLabel = code;
                    state.seatFee = feeForSeat(letter, num);
                    byId("seat-selected-label").textContent = state.seatLabel;
                    byId("seat-fee-label").textContent = "¥" + state.seatFee;
                    renderSeatMap();
                    syncPrice();
                };
                mat.append(btn);
            });
        };
        ["F", "E", "D"].forEach(addSeatRow);
        mat.append(document.createElement("span"));
        cols.forEach((num) => {
            const n = document.createElement("span");
            n.className = "seat-aisle-num mono";
            n.textContent = String(num);
            mat.append(n);
        });
        ["C", "B", "A"].forEach(addSeatRow);
    }
    byId("btn-confirm-seat").onclick = () => {
        showToast("已確認座位 " + state.seatLabel, "選座費 ¥" + state.seatFee + " 已計入往返總價。", "ok");
    };
    renderSeatMap();

    /* ======================================================================
       8. TanStack Table 無頭多欄排序、欄位顯隱（Floating UI）與分頁
       ====================================================================== */
    const tsCols = [
        { id: "flight", label: "航班編號", sortable: true, hidable: false, visible: true },
        { id: "route", label: "航線", sortable: true, hidable: true, visible: true },
        { id: "airline", label: "航空", sortable: true, hidable: true, visible: true },
        { id: "duration", label: "耗時(分)", sortable: true, hidable: true, visible: true },
        { id: "price", label: "票價", sortable: true, hidable: true, visible: true }
    ];
    const tsRows = [
        { flight: "NH-852", route: "台北 → 東京羽田", airline: "全日空", duration: 185, price: 1924 },
        { flight: "JL-098", route: "台北 → 東京羽田", airline: "日本航空", duration: 190, price: 2040 },
        { flight: "BR-198", route: "台北 → 東京成田", airline: "長榮航空", duration: 200, price: 1860 },
        { flight: "JX-800", route: "台北 → 東京成田", airline: "星宇航空", duration: 195, price: 2150 },
        { flight: "CI-220", route: "台北 → 東京羽田", airline: "中華航空", duration: 185, price: 1980 },
        { flight: "NH-824", route: "台北 → 大阪關西", airline: "全日空", duration: 165, price: 1680 },
        { flight: "JX-820", route: "台北 → 大阪關西", airline: "星宇航空", duration: 160, price: 1790 },
        { flight: "BR-116", route: "台北 → 札幌新千歲", airline: "長榮航空", duration: 235, price: 2490 }
    ];
    let tsSorts = [{ id: "price", dir: "asc" }];
    let tsQuery = "";
    let tsPage = 0;
    const tsPageSize = 4;

    function renderTsColPopover() {
        const box = byId("ts-col-checks");
        box.replaceChildren();
        const visCount = tsCols.filter((c) => c.visible).length;
        tsCols.forEach((col) => {
            const lbl = document.createElement("label");
            const cb = document.createElement("input");
            cb.type = "checkbox";
            cb.checked = col.visible;
            cb.disabled = !col.hidable || (col.visible && visCount <= 1);
            cb.onchange = () => {
                col.visible = cb.checked;
                renderTsColPopover();
                renderTsTable();
            };
            lbl.append(cb, col.label);
            box.append(lbl);
        });
    }

    function renderTsTable() {
        const visibleCols = tsCols.filter((c) => c.visible);
        const filtered = tsRows.filter((r) => {
            if (!tsQuery) { return true; }
            return (r.flight + " " + r.route + " " + r.airline).toLocaleLowerCase().includes(tsQuery);
        });
        const sorted = [...filtered].sort((a, b) => {
            for (const s of tsSorts) {
                const av = a[s.id];
                const bv = b[s.id];
                const cmp = typeof av === "number" ? av - bv : String(av).localeCompare(String(bv), "zh-Hant");
                if (cmp !== 0) { return s.dir === "asc" ? cmp : -cmp; }
            }
            return 0;
        });
        const pageCount = Math.max(1, Math.ceil(sorted.length / tsPageSize));
        tsPage = Math.min(tsPage, pageCount - 1);
        const slice = sorted.slice(tsPage * tsPageSize, (tsPage + 1) * tsPageSize);

        const thead = byId("ts-thead");
        thead.replaceChildren();
        const htr = document.createElement("tr");
        visibleCols.forEach((col) => {
            const th = document.createElement("th");
            const sIdx = tsSorts.findIndex((s) => s.id === col.id);
            const btn = document.createElement("button");
            btn.type = "button";
            btn.className = "ts-sort-btn";
            btn.dataset.sortCol = col.id;
            btn.innerHTML = col.label + (sIdx >= 0 ? ' <span class="ts-sort-badge">' + (tsSorts.length > 1 ? (sIdx + 1) : "") + (tsSorts[sIdx].dir === "asc" ? "↑" : "↓") + "</span>" : "");
            btn.onclick = (e) => {
                const multi = e.shiftKey;
                const existing = tsSorts.findIndex((s) => s.id === col.id);
                if (!multi) {
                    if (existing < 0) { tsSorts = [{ id: col.id, dir: "asc" }]; }
                    else if (tsSorts[existing].dir === "asc") { tsSorts = [{ id: col.id, dir: "desc" }]; }
                    else { tsSorts = []; }
                } else {
                    if (existing < 0) { tsSorts.push({ id: col.id, dir: "asc" }); }
                    else if (tsSorts[existing].dir === "asc") { tsSorts[existing].dir = "desc"; }
                    else { tsSorts.splice(existing, 1); }
                }
                tsPage = 0;
                renderTsTable();
            };
            th.append(btn);
            htr.append(th);
        });
        thead.append(htr);

        const tbody = byId("ts-tbody");
        tbody.replaceChildren();
        if (!slice.length) {
            const tr = document.createElement("tr");
            tr.innerHTML = '<td colspan="' + visibleCols.length + '" class="bento-caption">沒有符合條件的航班。</td>';
            tbody.append(tr);
        } else {
            slice.forEach((row) => {
                const tr = document.createElement("tr");
                visibleCols.forEach((col) => {
                    const td = document.createElement("td");
                    if (col.id === "price") { td.className = "mono"; td.textContent = "¥" + row.price.toLocaleString("en-US"); }
                    else if (col.id === "flight" || col.id === "duration") { td.className = "mono"; td.textContent = String(row[col.id]); }
                    else { td.textContent = String(row[col.id]); }
                    tr.append(td);
                });
                tbody.append(tr);
            });
        }
        byId("ts-status").textContent = "共 " + sorted.length + " 筆 · 第 " + (tsPage + 1) + " / " + pageCount + " 頁";
        byId("ts-prev").disabled = tsPage <= 0;
        byId("ts-next").disabled = tsPage + 1 >= pageCount;
    }

    byId("ts-search").oninput = (e) => { tsQuery = e.target.value.trim().toLocaleLowerCase(); tsPage = 0; renderTsTable(); };
    byId("ts-prev").onclick = () => { if (tsPage > 0) { tsPage--; renderTsTable(); } };
    byId("ts-next").onclick = () => { tsPage++; renderTsTable(); };
    const colBtn = byId("ts-col-btn");
    const colPop = byId("ts-col-pop");
    colBtn.onclick = () => {
        const nextOpen = colPop.hidden;
        colPop.hidden = !nextOpen;
        colBtn.setAttribute("aria-expanded", String(nextOpen));
        if (nextOpen) {
            const rect = colBtn.getBoundingClientRect();
            const spaceBelow = window.innerHeight - rect.bottom;
            colPop.dataset.placement = spaceBelow < 230 ? "top" : "bottom";
            colPop.dataset.align = (window.innerWidth - rect.left) < 240 ? "end" : "start";
        }
    };
    renderTsColPopover();
    renderTsTable();

    /* ======================================================================
       9. React Dropzone（拖曳深度防閃爍＋安全驗證）
       ====================================================================== */
    const dzZone = byId("bento-dropzone");
    const dzList = byId("dz-file-list");
    const dzFeedback = byId("dz-feedback");
    let dzDepth = 0;
    const dzFiles = [{ id: 1, name: "NH852-boarding-pass.pdf", size: "184 KB", status: "已完成" }];
    let dzSeq = 2;

    function renderDzFiles() {
        dzList.replaceChildren();
        dzFiles.forEach((f) => {
            const li = document.createElement("li");
            li.className = "dz-file-item";
            li.innerHTML = `<span><strong>${f.name}</strong> <span class="bento-caption mono">${f.size}</span></span>
                <span class="row"><span class="badge badge-ok">${f.status}</span><button type="button" class="quiet sm" data-dz-rm="${f.id}" aria-label="移除 ${f.name}">移除</button></span>`;
            li.querySelector("[data-dz-rm]").onclick = () => {
                const i = dzFiles.findIndex((x) => x.id === f.id);
                if (i >= 0) { dzFiles.splice(i, 1); renderDzFiles(); }
            };
            dzList.append(li);
        });
    }
    function addSafeFile(name, size) {
        if (dzFiles.length >= 4) {
            dzFeedback.textContent = "已達檔案上限（最多 4 檔），請先移除舊檔。";
            return;
        }
        dzFiles.push({ id: dzSeq++, name, size, status: "已驗證" });
        dzFeedback.textContent = "已通過魔術位元組安全檢查：" + name;
        renderDzFiles();
    }
    dzZone.addEventListener("dragenter", (e) => { e.preventDefault(); dzDepth++; dzZone.classList.add("is-accept"); });
    dzZone.addEventListener("dragover", (e) => { e.preventDefault(); });
    dzZone.addEventListener("dragleave", () => { dzDepth = Math.max(0, dzDepth - 1); if (dzDepth === 0) { dzZone.classList.remove("is-accept"); } });
    dzZone.addEventListener("drop", (e) => {
        e.preventDefault();
        dzDepth = 0;
        dzZone.classList.remove("is-accept");
        const f = e.dataTransfer?.files?.[0];
        addSafeFile(f ? f.name : "hotel-voucher.png", f ? Math.max(1, Math.round(f.size / 1024)) + " KB" : "420 KB");
    });
    dzZone.onclick = () => addSafeFile("tokyo-itinerary-" + dzSeq + ".pdf", "256 KB");
    dzZone.onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); dzZone.click(); } };
    byId("dz-sim-ok").onclick = () => addSafeFile("jr-pass-qr-" + dzSeq + ".png", "312 KB");
    byId("dz-sim-xss").onclick = () => {
        dzZone.classList.add("is-reject");
        dzFeedback.textContent = "安全攔截（UnsafeContent）：偵測到 SVG 含 <script> / onload 事件，已拒絕上傳。";
        showToast("惡意 SVG 已攔截", "對應 Rust DropzoneEngine::accept_file -> UnsafeContent。", "danger");
        setTimeout(() => dzZone.classList.remove("is-reject"), 900);
    };
    renderDzFiles();

    /* ======================================================================
       10. Floating UI 箭頭定位舞台 × Sonner 堆疊測試
       ====================================================================== */
    const tip = byId("float-demo-tip");
    const arrow = byId("float-demo-arrow");
    const tipText = byId("float-demo-text");
    function setFloatingSide(side) {
        tip.style.inset = "auto";
        arrow.style.inset = "auto";
        if (side === "top") {
            tip.style.insetBlockStart = "8px";
            tip.style.insetInlineStart = "50%";
            tip.style.transform = "translateX(-50%)";
            arrow.style.insetBlockEnd = "-4px";
            arrow.style.insetInlineStart = "calc(50% - 4px)";
            tipText.textContent = "TopCenter · arrow 0px · flip ok";
        } else if (side === "bottom") {
            tip.style.insetBlockEnd = "8px";
            tip.style.insetInlineStart = "50%";
            tip.style.transform = "translateX(-50%)";
            arrow.style.insetBlockStart = "-4px";
            arrow.style.insetInlineStart = "calc(50% - 4px)";
            tipText.textContent = "BottomCenter · arrow 0px · shift ok";
        } else if (side === "left") {
            tip.style.insetBlockStart = "50%";
            tip.style.insetInlineStart = "10px";
            tip.style.transform = "translateY(-50%)";
            arrow.style.insetInlineEnd = "-4px";
            arrow.style.insetBlockStart = "calc(50% - 4px)";
            tipText.textContent = "LeftCenter · arrow clamped";
        } else {
            tip.style.insetBlockStart = "50%";
            tip.style.insetInlineEnd = "10px";
            tip.style.transform = "translateY(-50%)";
            arrow.style.insetInlineStart = "-4px";
            arrow.style.insetBlockStart = "calc(50% - 4px)";
            tipText.textContent = "RightCenter · arrow clamped";
        }
        document.querySelectorAll("[data-fside]").forEach((b) => {
            b.setAttribute("aria-pressed", String(b.dataset.fside === side));
        });
    }
    document.querySelectorAll("[data-fside]").forEach((b) => {
        b.onclick = () => setFloatingSide(b.dataset.fside);
    });
    setFloatingSide("top");

    byId("btn-sonner-promise").onclick = () => {
        showPromiseToast("同步航班與飯店報價…", "Sonner Loading 狀態不自動超時", 500, () => ({
            title: "報價同步完成",
            detail: "同一 NotificationId 原地轉換為 Success。",
            tone: "ok"
        }));
    };
    byId("btn-sonner-burst").onclick = () => {
        showToast("機票降價提醒", "NH-852 較上週下調 ¥180。", "info");
        showToast("行程已自動備份", "第 2 天 4 個安排已保存。", "ok");
        showToast("Sonner 堆疊收合中", "滑鼠移入通知區可展開全部 3 筆。", "warn");
    };
});
