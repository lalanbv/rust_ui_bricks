"""重驗隨預覽提供的文字證據，可在未安裝五種圖形框架的機器執行。"""
import csv
from pathlib import Path
import re
from smoke import PAGE_PROOFS, TOOLTIP_PROOFS, DETAIL_PROOFS, NATIVE_PROOFS, PALETTE_PROOFS, PROMPT_PROOFS, scenarios, validate_close
from verify_windows import verify as verify_windows

BASE = Path(__file__).resolve().parent
EVIDENCE = BASE / "evidence"


def verify_desktop(log):
    """<summary>按每個程序分段核對，避免其他框架的成功紀錄掩蓋缺失的結果。</summary>"""
    if "-CRITICAL" in log or "test result: FAILED" in log:
        raise ValueError("桌面報告包含失敗或原生嚴重錯誤")
    blocks = re.split(r"^檢查 (\w+)\n", log, flags=re.MULTILINE)
    validate_close("報告前言", blocks[0])
    if blocks[0].count("單一相依的空間預約面板通過三種視窗檢查、座位聯動、提交與紀錄搜尋") != 1:
        raise ValueError("獨立預約範例的操作證據缺失或重複")
    if blocks[0].count("附件增刪、定位提示、命令切換場地與議程重排通過") != 1:
        raise ValueError("獨立預約範例的共用元件證據缺失或重複")
    if blocks[0].count("頁籤切換、返回首頁、空白紀錄與跨頁保留選座通過") != 1:
        raise ValueError("獨立預約範例的導覽證據缺失或重複")
    expected = list(scenarios())
    if blocks[1::2] != [name for name, _, _ in expected]:
        raise ValueError("執行清單缺項、重複或順序不符")
    for (name, markers, _), body in zip(expected, blocks[2::2]):
        validate_close(name, body)
        required = list(markers)
        if name.endswith("_records"):
            required.append("已讀回單一匯出檔，共六筆，預約時間及狀態逐筆相符")
        if name.endswith("_settings"):
            required.append("已讀回港區設定、直角及緊湊間距")
        for marker in required:
            if marker not in body:
                raise ValueError(f"{name} 缺少 {marker.strip()}")
    results = re.findall(r"^test result: ok\. (\d+) passed; 0 failed;", blocks[0], re.MULTILINE)
    return sum(map(int, results))


def test_close_evidence():
    """<summary>逐行製造錯誤副本，確認重複、遺失、提前完成或錯誤來源都會讓該程序驗證失敗。</summary>"""
    log = (EVIDENCE / "desktop-macos-arm64.txt").read_text(encoding="utf-8")
    verify_desktop(log)
    cases = 0
    for match in re.finditer(r"^(?:視窗結案|GTK4 執行緒結案) .+$", log, re.MULTILINE):
        line = match.group()
        mutations = [
            "", line + "\n" + line,
            line.replace("未結案 0", "未結案 1"),
            line.replace("世代 1", "世代 2"),
        ]
        if line.startswith("視窗結案"):
            mutations.extend([
                re.sub(r"視窗結案 \S+", "視窗結案 僅收到請求", line),
                re.sub(r"資源 \d+", "資源 99", line),
                re.sub(r"訂閱 \d+", "訂閱 99", line),
            ])
        else:
            last = "宿主" if "最後確認工作者" in line else "工作者"
            count = 0 if "發布 1" in line else 1
            mutations.extend([
                re.sub(r"最後確認\S+", "最後確認" + last, line),
                re.sub(r"發布 \d+", f"發布 {count}", line),
            ])
        for changed in mutations:
            # 同一框架的兩個視窗可能輸出相同文字，按位置替換以獨立測試每份收據。
            candidate = log[:match.start()] + changed + log[match.end():]
            try:
                verify_desktop(candidate)
            except ValueError:
                cases += 1
            else:
                raise AssertionError(f"未攔截錯誤結案 {line} → {changed}")
    if cases != 94:
        raise AssertionError(f"未覆蓋十個應用與四種退出順序 {cases}")
    print(f"已拒絕 {cases} 份結案錯誤樣本")
    test_native_evidence(log)
    test_prompt_evidence(log)
    test_command_evidence(log)
    test_detail_evidence(log)
    test_tooltip_evidence(log)
    test_page_evidence(log)


def test_page_evidence(log):
    """<summary>逐窗破壞步進順序、選取數、來源、次數及存在性，檢查每種錯誤都能被辨識。</summary>"""
    rejected = 0
    for name, line in PAGE_PROOFS.items():
        before, after = log.split(line, 1)
        for changed in (before + after, before + line + "\n" + line + after,
                        before + line.replace("3→4→3", "3→3") + after,
                        before + line.replace("六筆", "五筆") + after,
                        line + "\n" + before + after):
            try:
                verify_desktop(changed)
            except ValueError:
                rejected += 1
            else:
                raise AssertionError(f"未攔截錯誤步進結果 {name}")
    if rejected != 25:
        raise AssertionError(f"未覆蓋五個步進器視窗 {rejected}")
    print(f"已拒絕 {rejected} 份數字步進器錯誤樣本")


def test_tooltip_evidence(log):
    """<summary>提示與明細必須屬於同一視窗。先收提示再關閉明細才算通過。</summary>"""
    rejected = 0
    for name, line in TOOLTIP_PROOFS.items():
        detail = DETAIL_PROOFS[name]
        removed = log.replace(line, "", 1)
        for changed in (removed, log.replace(line, line + "\n" + line, 1),
                        log.replace(line, line.replace("提示位置核對通過", "顯示提示"), 1),
                        log.replace(line, line.replace("保留", "關閉"), 1),
                        line + "\n" + removed, removed.replace(detail, detail + "\n" + line, 1)):
            try:
                verify_desktop(changed)
            except ValueError:
                rejected += 1
            else:
                raise AssertionError(f"未攔截錯誤提示結果 {name}")
    if rejected != 30:
        raise AssertionError(f"未覆蓋五個工具提示視窗 {rejected}")
    print(f"已拒絕 {rejected} 份工具提示錯誤樣本")


def test_detail_evidence(log):
    """<summary>五個紀錄應用均須在自身區段完成明細查閱、複製和匯出欄位核對。</summary>"""
    rejected = 0
    for name, line in DETAIL_PROOFS.items():
        before, after = log.split(line, 1)
        candidates = (before + after, before + line + "\n" + line + after,
                      before + line.replace("2414", "2418") + after,
                      line + "\n" + before + after,
                      before + line + after.replace("，預約時間及狀態逐筆相符", "", 1))
        for changed in candidates:
            try:
                verify_desktop(changed)
            except ValueError:
                rejected += 1
            else:
                raise AssertionError(f"未攔截錯誤明細證據 {name}")
    if rejected != 25:
        raise AssertionError(f"未覆蓋五個明細視窗 {rejected}")
    print(f"已拒絕 {rejected} 份明細與匯出錯誤樣本")


def test_command_evidence(log):
    """<summary>每個執行區段皆需自己的設定或紀錄證據。逐一移除、重複、更換或挪至前言。</summary>"""
    rejected = 0
    for name, line in PALETTE_PROOFS.items():
        start = log.index(line, log.index(f"檢查 {name}\n"))
        before, after = log[:start], log[start + len(line):]
        other = line.replace("Settings", "Records") if "Settings" in line else line.replace("Records", "Settings")
        for candidate in (before + after, before + line + "\n" + line + after,
                          before + other + after, line + "\n" + before + after):
            try:
                verify_desktop(candidate)
            except ValueError:
                rejected += 1
            else:
                raise AssertionError(f"未攔截錯誤命令結果 {name}")
    if rejected != 40:
        raise AssertionError(f"未覆蓋所有命令視窗 {rejected}")
    print(f"已拒絕 {rejected} 份快速命令錯誤樣本")


def test_prompt_evidence(log):
    """<summary>復焦必須屬於相應的宿主和劇本，兩次回覆不能互換或重複。</summary>"""
    rejected = 0
    for steps in PROMPT_PROOFS.values():
        for index, line in enumerate(steps):
            missing = log.replace(line, "", 1)
            candidates = [missing, log.replace(line, line + "\n" + line, 1),
                          log.replace(line, line + " 失敗", 1), line + "\n" + missing]
            if index:
                prior = steps[index - 1]
                candidates.append(missing.replace(prior, line + "\n" + prior, 1))
            for candidate in candidates:
                try:
                    verify_desktop(candidate)
                except ValueError:
                    rejected += 1
                else:
                    raise AssertionError(f"未攔截錯誤復焦 {line}")
    if rejected != 80:
        raise AssertionError(f"未覆蓋十八筆復焦證據 {rejected}")
    print(f"已拒絕 {rejected} 份提問復焦錯誤樣本")


def test_native_evidence(log):
    """<summary>每一行原生證據分別測試缺漏、重複、附帶失敗標記、移入其他程序及對調相鄰步驟。</summary>"""
    rejected = 0
    for steps in NATIVE_PROOFS.values():
        for index, line in enumerate(steps):
            missing = log.replace(line, "", 1)
            candidates = [
                missing,
                log.replace(line, line + "\n" + line, 1),
                log.replace(line, line + " 核對失敗", 1),
                missing.replace("檢查 egui_settings\n", "檢查 egui_settings\n" + line + "\n", 1),
            ]
            if index:
                prior = steps[index - 1]
                candidates.append(missing.replace(prior, line + "\n" + prior, 1))
            for candidate in candidates:
                try:
                    verify_desktop(candidate)
                except ValueError:
                    rejected += 1
                else:
                    raise AssertionError(f"未攔截錯誤原生證據 {line}")
    if rejected != 58:
        raise AssertionError(f"未覆蓋十二筆原生證據 {rejected}")
    print(f"已拒絕 {rejected} 份原生對話框與發布錯誤樣本")


def verify_core(log, document):
    """<summary>核對配置對照、每條路徑的四項計時和附錄，拒絕遺漏、重複或非零計數。</summary>"""
    lines = log.splitlines()
    if not lines or not lines[0].startswith("[CONTROL] ") or not lines[0].endswith(
            "positive=[1, 1, 1, 64, 64, 128, 128] empty=[0, 0, 0, 0, 0, 0, 0]"):
        raise ValueError("配置對照不完整")
    for offset, state in enumerate(("true", "false"), start=1):
        pattern = rf"\[DROP\] connected={state} iters=10000 allocs=0 reallocs=0 deallocs=(\d+)"
        match = re.fullmatch(pattern, lines[offset]) if offset < len(lines) else None
        if not match or (state == "true" and int(match[1]) != 0) or (state == "false" and int(match[1]) == 0):
            raise ValueError(f"缺少釋放時配置對照或出現額外配置 {state}")
    if len(lines) < 6 or lines[3] != "[CONTROL] nested_rejected=true host_total=[1, 0, 1, 48, 0, 0, 48]":
        raise ValueError("缺少重入拒絕和宿主配置對照")
    timings = {}
    for line in lines[4:-2]:
        found = re.fullmatch(
            r"\[0GC PROOF\] (\S+) +iters=10000 allocs=0 reallocs=0 deallocs=0 bytes=0/0/0/0 "
            r"p50=(\d+)ns p95=(\d+)ns p99=(\d+)ns max=(\d+)ns", line)
        if not found:
            raise ValueError(f"配置次數或位元組數異常，或缺少計時 {line}")
        name = found[1]
        values = list(map(int, found.groups()[1:]))
        if name in timings or sorted(values) != values:
            raise ValueError(f"量測項重複或百分位順序錯誤 {name}")
        timings[name] = values
    # 從實際測試取得必測清單，避免報告與附錄同步漏項。名稱採第一個字串引數。
    source = BASE.parent / "crates/bricks-testkit/tests/zero_gc_proof.rs"
    probes = re.findall(r'^\s*measure_zero_gc\(\s*"([^"]+)"', source.read_text(encoding="utf-8"), re.M)
    if len(probes) != len(timings) or set(probes) != timings.keys():
        raise ValueError(f"量測項與測試來源不符，缺少 {sorted(set(probes) - timings.keys())}，"
                         f"多出 {sorted(timings.keys() - set(probes))}")
    expected = [f"| `{key}` | 10000 | " + " | ".join(map(str, values)) + " |"
                for key, values in timings.items()]
    actual = [line for line in document.splitlines() if line.startswith("| `") and "| 10000 |" in line]
    if not expected or actual != expected or f"{len(expected)} 條指定路徑" not in document:
        raise ValueError("附錄和計時原始資料不一致")
    for prefix, line in zip(("正常批次 1 至 8  n=10000", "滿載 128 並拒絕第 129 筆  n=12800"), lines[-2:]):
        match = re.fullmatch(re.escape(prefix) + r"  p99=(\d+)ns  max=(\d+)ns", line)
        if not match or int(match[1]) > int(match[2]) or f"第 99 百分位 {int(match[1]):,} 奈秒" not in document:
            raise ValueError(f"佇列負載資料與說明不符 {line}")
    return len(expected)


def verify_pressure(data, document):
    """<summary>分開核對五種工作、最長等待及恢復。完成與拒絕須能逐類還原生產總數。</summary>"""
    lines = data.splitlines()
    if len(lines) != 7:
        raise ValueError("混合負載報告缺漏或含有額外紀錄")
    plan = (("control", "取消", 824, 3), ("completion", "工作完成", 1648, 3),
            ("input", "文字輸入", 3232, 1), ("dispatch", "意圖交付", 3296, 3),
            ("cleanup", "資源清理", 3360, 4))
    for line, (key, title, count, rounds) in zip(lines, plan):
        match = re.fullmatch(rf"\[MIX\] {key} count={count} max_rounds={rounds} max_ns=([1-9]\d*)", line)
        if not match or f"| {title} | {count} | {rounds} | {match[1]} |" not in document:
            raise ValueError(f"工作筆數、等候或文件不符 {title}")
    rejected = re.fullmatch(r"\[MIX\] rejected job=(\d+) text=(\d+) intent=(\d+) offered_each=6400", lines[5])
    if not rejected or any(int(value) + row[2] != 6400 for value, row in zip(rejected.groups(), plan[1:4])):
        raise ValueError("混合負載的接受和拒絕數不守恆")
    tail = re.fullmatch(r"\[MIX\] peer_close_rounds=4 recovery_rounds=5 recovery_ns=([1-9]\d*)", lines[6])
    if not tail or f"恢復耗時 {tail[1]} 奈秒" not in document:
        raise ValueError("另一視窗未按期關閉或佇列未於五輪內排空")


def test_pressure_evidence():
    """<summary>分別更動每類計數和等待，另測遺失、重複、拒絕數、關閉與恢復錯誤。</summary>"""
    document = (BASE / "驗收記錄.md").read_text(encoding="utf-8")
    data = (EVIDENCE / "mixed-pressure-macos-arm64.txt").read_text(encoding="utf-8")
    verify_pressure(data, document)
    lines = data.splitlines(keepends=True)
    samples = [data[len(lines[0]):], data + lines[0], data.replace("job=4752", "job=4751"),
               data.replace("peer_close_rounds=4", "peer_close_rounds=8"),
               data.replace("recovery_rounds=5", "recovery_rounds=6"),
               re.sub(r"recovery_ns=\d+", "recovery_ns=0", data)]
    for line in lines[:5]:
        for field in ("count", "max_rounds", "max_ns"):
            samples.append(data.replace(line, re.sub(field + r"=\d+", field + "=0", line)))
    for sample in samples:
        try:
            verify_pressure(sample, document)
        except ValueError:
            continue
        raise AssertionError("混合負載錯誤樣本未被拒絕")
    print(f"已拒絕 {len(samples)} 份混合負載錯誤樣本")


def verify_coverage(rows):
    """<summary>逐組檢查應用流程欄與操作，能力預測不得替代逐項驗收結果。</summary>"""
    hosts = {"Egui", "Gtk4", "Iced", "Gpui", "Tauri"}
    import pairs
    proof = pairs.read(pairs.FILE.read_text(encoding="utf-8"))
    seen, components, tooltip_hosts, page_hosts = set(), set(), set(), set()
    count = 0
    for row in rows:
        key, host = row["元件識別"], row["宿主"]
        if not key or host not in hosts or (key, host) in seen:
            raise ValueError(f"無效或重複的組合 {key} {host}")
        seen.add((key, host))
        components.add(key)
        trace = row["應用流程"]
        has_steps = row["可重跑操作"] not in (None, "", "—")
        if trace not in ("有對應流程", "待補證據") or (trace == "有對應流程") != has_steps:
            raise ValueError(f"步驟與流程不符 {key} {host}")
        if (row["獨立元件驗收"] != "明暗操作通過" or not has_steps or (key, host) not in proof
                or (row["可重跑操作"].startswith("共用畫布") and row["可重跑操作"] != proof[key, host])):
            raise ValueError(f"獨立驗收需另附實測依據 {key} {host}")
        if key == "bricks.number_stepper" and has_steps:
            page_hosts.add(host.lower() + "_records")
        if key == "bricks.tooltip" and has_steps:
            tooltip_hosts.add(host.lower() + "_records")
        count += int(has_steps)
    if len(components) != 89 or len(seen) != len(hosts) * len(components):
        raise ValueError("未涵蓋本版所有登錄元件與宿主")
    if page_hosts != set(PAGE_PROOFS):
        raise ValueError("數字步進器覆蓋表必須逐一對應已核對的視窗")
    if tooltip_hosts != set(TOOLTIP_PROOFS):
        raise ValueError("工具提示覆蓋表必須逐一對應已核對的視窗")
    return count, len(seen)


def verify_gallery(kit, rows):
    """<summary>只承認搬移後的展廳測試，避免把其他宿主的同名記錄或未執行的測試當作證據。</summary>"""
    cases = re.findall(r"^展廳通過 ([a-z_]+)$", kit, re.M)
    if len(cases) != 13 or len(set(cases)) != len(cases):
        raise ValueError("展廳的具名測試缺漏或重複")
    paired = set()
    for row in rows:
        steps = row["可重跑操作"]
        if not steps.startswith("展廳 · "):
            continue
        key = row["元件識別"]
        if (row["宿主"] != "Egui" or row["應用流程"] != "有對應流程" or key in paired
                or steps.rsplit(" · ", 1)[-1] not in cases):
            raise ValueError(f"展廳操作缺少對應測試 {key}")
        paired.add(key)
    if len(paired) != 15:
        raise ValueError("缺少展廳對應的元件流程")


def verify_catalog(log):
    """<summary>分開計算歷史日誌中的圖形工作區與開發包測試，避免把子集合重複計入，也不把視窗逾時算成已通過。</summary>"""
    commands = ["check", "catalog --check", "kit", "mac-kit", "mac-preview"]
    blocks = re.split(r"^hosts/run\.zsh (.+)\n", log, flags=re.MULTILINE)
    if blocks[1::2] != commands or blocks[0] or "FAILED" in log or "逾時" in log:
        raise ValueError("圖鑑報告的執行順序、結果或標記異常")
    tests, catalog, kit, preview, complete = blocks[2::2]
    with (EVIDENCE / "component-coverage.tsv").open(encoding="utf-8", newline="") as file:
        verify_gallery(kit, csv.DictReader(file, delimiter="\t"))
    # 元件數量與套件檔案數分開統計。新增原始檔時只需重新產生證據。
    counts = re.findall(r"^單一相依開發包通過，([1-9]\d*) 個檔案$", kit, re.M)
    if len(counts) != 1:
        raise ValueError("缺少唯一的開發包檔案計數")
    # 實際開窗與純元件重播分開核對。四應用版本還必須有獨立紀錄視窗的完整結案。
    latest = verify_desktop(tests)
    for sample, names in ((preview, ["egui_settings"]), (complete, ["egui_settings", "egui_records"])):
        sections = re.split(r"^檢查 (\w+)\n", sample, flags=re.MULTILINE)
        if sections[1::2] != names:
            raise ValueError("封裝版的應用清單不符")
        for name, body in zip(names, sections[2::2]):
            validate_close(name, body)
            marker = ("已讀回港區設定、直角及緊湊間距" if name == "egui_settings"
                      else "已讀回單一匯出檔，共六筆，預約時間及狀態逐筆相符")
            if body.splitlines().count(marker) != 1:
                raise ValueError(f"封裝版缺失讀回結果 {name}")
    # 既有交付紀錄保留原數量。只接受同一代的圖鑑與外部工程證據，兩者不可混用。
    copied, programs = (89, 63) if "圖鑑排版 63 份" in catalog else (118, 118)
    if catalog.strip().splitlines() != [f"圖鑑 89 個登錄項目，{copied} 項複製內容一致", f"圖鑑排版 {programs} 份原生範例，360、700、1120 點"]:
        raise ValueError("圖鑑的複製或寬度檢查證據缺失")
    for block, marker in [
        (tests, "單一相依的空間預約面板通過三種視窗檢查、座位聯動、提交與紀錄搜尋"),
        (kit, f"外部專案僅依賴原生元件庫，{programs} 份圖鑑範例全部完成建置"),
        (kit, "九個範本共用編譯目錄，交替建置後各自保留獨立執行檔"),
        (kit, "航程分段與整數步進器已各自用圖鑑建立單一相依專案"),
        (kit, "日期範本已用單一相依建置，未引入設定工作台"),
        (kit, "旅程偏好、搜尋式單選、可儲存工作台與工作區均由圖鑑建立單一相依專案並完成建置"),
        (kit, "獨立材質範例已停用設定頁，未引入工作台"),
        (kit, "完整展廳與內嵌圖鑑搬移重建通過，含測試各僅一個直接相依，展廳重播 13 項通過"),
        (kit, "共用編譯快取重建雙欄工作台通過，直接相依指向搬移副本"),
        (kit, f"兩份元件庫逐檔一致，含清單共 {counts[0]} 個檔案，起始工程入口和展廳模組與範例相符"),
        (complete, "行程工作台 (2240, 1760)"),
        (preview, "行程工作台 (2240, 1760)"),
        (complete, "澄序展廳 (1180, 1910)"),
        (complete, "澄序空間預約 (2240, 1520)"),
        (preview, "澄序展廳 (1180, 1910)"),
        (preview, "澄序空間預約 (2240, 1520)"),
        (preview, "已讀回港區設定、直角及緊湊間距"),
    ]:
        if block.splitlines().count(marker) != 1:
            raise ValueError(f"圖鑑證據缺漏或重複 {marker}")
    return latest, sum(map(int, re.findall(r"^test result: ok\. (\d+) passed; 0 failed;", kit, re.MULTILINE)))


def test_catalog_evidence():
    """<summary>逐一移除五框架視窗、起始工程搬移結果和兩個預覽包的讀回證據，防止借用其他程序的輸出。</summary>"""
    original = (EVIDENCE / "catalog-macos-arm64.txt").read_text(encoding="utf-8")
    verify_catalog(original)
    count = 0
    for match in re.finditer(r"^(?:檢查 |已讀回|展廳通過 |九個範本共用編譯目錄|航程分段與整數步進器|完整展廳與內嵌圖鑑|共用編譯快取重建雙欄工作台|兩份元件庫逐檔一致|單一相依開發包通過|澄序展廳 |行程工作台 |澄序空間預約 ).+$", original, re.M):
        try:
            verify_catalog(original[:match.start()] + original[match.end():])
        except ValueError:
            count += 1
        else:
            raise AssertionError(f"未攔截缺漏 {match.group()}")
    print(f"已拒絕 {count} 份圖鑑、搬移與視窗錯誤樣本")


def verify():
    """<summary>僅核對既有證據的一致性。重新開窗和計時分別由 check 和 core 執行。</summary>"""
    document = (BASE / "驗收記錄.md").read_text(encoding="utf-8")
    paths = verify_core((EVIDENCE / "core-macos-arm64.txt").read_text(encoding="utf-8"), document)
    verify_pressure((EVIDENCE / "mixed-pressure-macos-arm64.txt").read_text(encoding="utf-8"), document)
    verify_windows(EVIDENCE / "gtk4-windows-macos-arm64.csv")
    tests = verify_desktop((EVIDENCE / "desktop-macos-arm64.txt").read_text(encoding="utf-8"))
    with (EVIDENCE / "component-coverage.tsv").open(encoding="utf-8", newline="") as file:
        traces, combinations = verify_coverage(csv.DictReader(file, delimiter="\t"))
    latest, kit = verify_catalog((EVIDENCE / "catalog-macos-arm64.txt").read_text(encoding="utf-8"))
    for claim in (f"| 圖形工作區 | {latest} 項通過", f"| 圖鑑整合與精簡開發包 | {kit} 項通過",
                  f"| 上一輪完整圖形工作區 | {tests} 項通過", f"共 {traces} 個組合", f"其餘 {combinations-traces} 個待補"):
        if claim not in document:
            raise ValueError(f"驗收記錄與報告不符 {claim}")
    print(f"歷史報告一致。配置量測 {paths} 條，圖形工作區 {latest} 項，含開發包 {kit} 項，上輪完整桌面測試 {tests} 項，現版含對應流程 {traces}/{combinations} 個組合。")


if __name__ == "__main__":
    verify()
