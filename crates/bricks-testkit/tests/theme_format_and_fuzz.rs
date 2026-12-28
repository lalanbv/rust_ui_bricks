//! 主題檔案格式（TH-01..TH-28）、十份金樣本、DTCG 2025.10 匯入器與對抗式模糊測試。

#![forbid(unsafe_code)]

use bricks_resolve::{
    CatalogCoveragePolicy, CatalogVersion, Decimal, DtcgValue, SNAPSHOT_HEADER_SIZE, Sha256,
    SnapshotBuildOptions, ThemeSpec, decode_binary_snapshot, encode_binary_snapshot,
    import_dtcg_2025_10, parse_bricks_theme_json,
};
use bricks_tokens::{BrandPreset, Color, Density, ErrorKind, RadiusScale, SurfaceStyle};

#[test]
fn sha256_matches_nist_fips_180_4_vectors() {
    assert_eq!(
        Sha256::to_hex(&Sha256::digest(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        Sha256::to_hex(&Sha256::digest(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        Sha256::to_hex(&Sha256::digest(
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
        )),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    // 串流分塊更新（百萬個 'a'）
    let mut h = Sha256::new();
    let chunk = [b'a'; 1000];
    for _ in 0..1000 {
        h.update(&chunk);
    }
    assert_eq!(
        Sha256::to_hex(&h.finalize()),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn decimal_normalization_and_catalog_version_th06_th18_th25() {
    // TH-06 & TH-18: 非最簡小數正規化，scale==0 保留整數末位零，零固定 (0,0)
    let a = Decimal::new(12500, 4).unwrap();
    assert_eq!((a.mantissa(), a.scale()), (125, 2));
    let b = Decimal::parse_decimal_str("1.2500").unwrap();
    assert_eq!(a, b);
    let int_zero_tail = Decimal::new(120, 0).unwrap();
    assert_eq!((int_zero_tail.mantissa(), int_zero_tail.scale()), (120, 0));
    let z = Decimal::new(0, 6).unwrap();
    assert_eq!((z.mantissa(), z.scale()), (0, 0));
    assert!(Decimal::parse_decimal_str("-0").is_err());
    assert!(Decimal::parse_decimal_str("1e3").is_err());
    assert!(Decimal::new(1, 10).is_err());

    // TH-25: 嚴格數值 major.minor 版本
    let v1_2 = CatalogVersion::parse("1.2").unwrap();
    let v1_10 = CatalogVersion::parse("1.10").unwrap();
    assert!(v1_2 < v1_10, "數值比較 1.2 必須小於 1.10（非字典序）");
    for bad in [
        "0.1",
        "01.0",
        "1.01",
        "1.0.0",
        "1.0-alpha",
        "1.",
        "",
        "99999999999.0",
    ] {
        let err = CatalogVersion::parse(bad).unwrap_err();
        assert_eq!(err.kind, ErrorKind::VersionUnsupported, "bad version={bad}");
    }
}

#[test]
fn strict_json_surrogates_and_decoded_duplicate_keys_th01_th02() {
    // TH-01: 解碼後同碼點重複鍵（"id" 與 "\u0069d"）必須拒絕
    let dup = br#"{"format":"bricks-theme","formatVersion":1,"id":"ok","\u0069d":"dup"}"#;
    assert_eq!(
        parse_bricks_theme_json(dup).unwrap_err().code,
        "json.duplicate_key"
    );

    // 合法代理對（😀 = \uD83D\uDE00）在 name 中可通過，未配對代理拒絕（TH-02）
    let valid_surrogate =
        br#"{"format":"bricks-theme","formatVersion":1,"id":"surr.ok","name":"Hi \uD83D\uDE00"}"#;
    assert!(parse_bricks_theme_json(valid_surrogate).is_ok());

    let unpaired_high =
        br#"{"format":"bricks-theme","formatVersion":1,"id":"surr.bad","name":"\uD83D"}"#;
    assert_eq!(
        parse_bricks_theme_json(unpaired_high).unwrap_err().code,
        "json.unpaired_surrogate"
    );
    let unpaired_low =
        br#"{"format":"bricks-theme","formatVersion":1,"id":"surr.bad2","name":"\uDE00"}"#;
    assert_eq!(
        parse_bricks_theme_json(unpaired_low).unwrap_err().code,
        "json.unpaired_surrogate"
    );
}

#[test]
fn ten_golden_binary_snapshots_determinism_stripping_and_forward_compat() {
    // 10 組金樣本覆蓋：5 品牌、明暗、材質/圓角/密度、診斷剝離、SourceSpans、可忽略延伸、新增目錄位址
    let golden_specs = [
        (
            "golden.blue.clean",
            BrandPreset::Blue,
            SurfaceStyle::Clean,
            RadiusScale::Rounded,
            Density::Normal,
        ),
        (
            "golden.clay.elevated",
            BrandPreset::Clay,
            SurfaceStyle::Elevated,
            RadiusScale::Sharp,
            Density::Compact,
        ),
        (
            "golden.sage.flat",
            BrandPreset::Sage,
            SurfaceStyle::Flat,
            RadiusScale::Soft,
            Density::Comfortable,
        ),
        (
            "golden.plum.glass",
            BrandPreset::Plum,
            SurfaceStyle::Glass,
            RadiusScale::Rounded,
            Density::Normal,
        ),
        (
            "golden.slate.clean",
            BrandPreset::Slate,
            SurfaceStyle::Clean,
            RadiusScale::Sharp,
            Density::Normal,
        ),
    ];

    for (id, brand, surface, radius, density) in golden_specs {
        let spec = ThemeSpec {
            default_brand: brand,
            default_surface: surface,
            default_radius: radius,
            default_density: density,
            ..ThemeSpec::default()
        };
        let opts = SnapshotBuildOptions::default_for(id);
        let (bin_a, ids_a) = encode_binary_snapshot(&spec, opts).unwrap();
        let (bin_b, ids_b) = encode_binary_snapshot(&spec, opts).unwrap();
        // TH-11: 兩次乾淨建置逐位完全相同
        assert_eq!(bin_a, bin_b);
        assert_eq!(ids_a, ids_b);
        assert!(bin_a.len() > SNAPSHOT_HEADER_SIZE);

        let loaded =
            decode_binary_snapshot(&bin_a, CatalogCoveragePolicy::RequireFullCatalog).unwrap();
        assert_eq!(loaded.theme_id, id);
        assert_eq!(loaded.ids, ids_a);
        assert_eq!(loaded.ignored_extension_count, 0);
        assert!(loaded.uncovered_addresses.is_empty());
    }

    // API-16、TH-11 & TH-21: 剝離診斷、帶 SourceSpans、不同編譯器版本、帶可忽略延伸 ->
    // 全部擁有完全相同的 ResolvedId，但各自的 SnapshotId 不同！
    let base_spec = ThemeSpec::default();
    let (raw_plain, ids_plain) = encode_binary_snapshot(
        &base_spec,
        SnapshotBuildOptions::default_for("golden.identity"),
    )
    .unwrap();

    let mut stripped_opts = SnapshotBuildOptions::default_for("golden.identity");
    stripped_opts.strip_diagnostics = true;
    let (raw_stripped, ids_stripped) = encode_binary_snapshot(&base_spec, stripped_opts).unwrap();

    let mut spans_opts = SnapshotBuildOptions::default_for("golden.identity");
    spans_opts.include_source_spans = true;
    spans_opts.compiler = "bricks-resolve/1.9.9-alt";
    let (raw_spans, ids_spans) = encode_binary_snapshot(&base_spec, spans_opts).unwrap();

    let mut ext_opts = SnapshotBuildOptions::default_for("golden.identity");
    ext_opts.ignorable_extension = Some((0x8000_0001, b"editor-hint-v1"));
    let (raw_ext, ids_ext) = encode_binary_snapshot(&base_spec, ext_opts).unwrap();

    assert_eq!(ids_plain.resolved_id, ids_stripped.resolved_id);
    assert_eq!(ids_plain.resolved_id, ids_spans.resolved_id);
    assert_eq!(ids_plain.resolved_id, ids_ext.resolved_id);

    assert_ne!(ids_plain.snapshot_id, ids_stripped.snapshot_id);
    assert_ne!(ids_plain.snapshot_id, ids_spans.snapshot_id);
    assert_ne!(ids_plain.snapshot_id, ids_ext.snapshot_id);

    let dec_stripped =
        decode_binary_snapshot(&raw_stripped, CatalogCoveragePolicy::RequireFullCatalog).unwrap();
    assert!(dec_stripped.diagnostics_stripped);
    let dec_spans =
        decode_binary_snapshot(&raw_spans, CatalogCoveragePolicy::RequireFullCatalog).unwrap();
    assert!(!dec_spans.diagnostics_stripped);
    let dec_ext =
        decode_binary_snapshot(&raw_ext, CatalogCoveragePolicy::RequireFullCatalog).unwrap();
    assert_eq!(dec_ext.ignored_extension_count, 1);
    assert_eq!(dec_ext.ids.resolved_id, ids_plain.resolved_id);

    // TH-23 & TH-28: 同 major 新增未知元件位址：AllowAdditiveCatalog 允許讀已知子集並記錄未涵蓋位址，
    // RequireFullCatalog 直接拒絕，且不影響安全驗證
    let mut additive_opts = SnapshotBuildOptions::default_for("golden.additive");
    additive_opts.catalog_components = CatalogVersion::new(1, 2).unwrap();
    additive_opts.additive_unknown_component_address = Some("components.timeline_v2.dot");
    let (raw_add, ids_add) = encode_binary_snapshot(&base_spec, additive_opts).unwrap();

    let dec_add =
        decode_binary_snapshot(&raw_add, CatalogCoveragePolicy::AllowAdditiveCatalog).unwrap();
    assert_eq!(dec_add.ids, ids_add);
    // API-17。本機重建目錄需要重新解析，拒絕把相同槽號當成跨啟動部位。
    let runtime = bricks_tokens::RuntimeId::try_from(1).unwrap();
    let known = ["components.button.label", "parts.menu.item"];
    let local = bricks_resolve::PartCatalog::bind(runtime, &dec_add, &known).unwrap();
    let button = local.resolve(dec_add.catalog_components, known[0]).unwrap();
    assert_eq!(local.address(runtime, button), Ok(known[0]));
    assert_eq!(
        local
            .resolve(dec_add.catalog_components, "components.timeline_v2.dot")
            .unwrap_err()
            .kind,
        ErrorKind::CapabilityUnavailable
    );
    assert!(
        local
            .resolve(CatalogVersion::new(1, 1).unwrap(), known[0])
            .is_err()
    );
    let again = bricks_resolve::PartCatalog::bind(runtime, &dec_add, &known).unwrap();
    assert!(again.address(runtime, button).is_err());
    assert!(
        local
            .address(bricks_tokens::RuntimeId::try_from(2).unwrap(), button)
            .is_err()
    );
    assert_ne!(
        again.resolve(dec_add.catalog_components, known[0]).unwrap(),
        button
    );
    // INV-25。新目錄不可改寫已知元件的明暗主色。
    assert_eq!(
        (dec_add.light_accent, dec_add.dark_accent),
        (dec_ext.light_accent, dec_ext.dark_accent)
    );
    assert_eq!(
        dec_add.uncovered_addresses,
        vec!["components.timeline_v2.dot"]
    );
    let err_strict =
        decode_binary_snapshot(&raw_add, CatalogCoveragePolicy::RequireFullCatalog).unwrap_err();
    assert_eq!(err_strict.kind, ErrorKind::CapabilityUnavailable);

    // TH-12 & TH-15: 尾隨位元組、未知旗標與未知 major 全部安全拒絕
    let mut with_trailing = raw_plain.clone();
    with_trailing.push(0);
    assert!(
        decode_binary_snapshot(&with_trailing, CatalogCoveragePolicy::AllowAdditiveCatalog)
            .is_err()
    );

    let mut bad_major = raw_plain.clone();
    bad_major[8..12].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(
        decode_binary_snapshot(&bad_major, CatalogCoveragePolicy::AllowAdditiveCatalog)
            .unwrap_err()
            .kind,
        ErrorKind::VersionUnsupported
    );

    // TH-19。相同主版較新的次版仍須通過完整結構驗證。
    let mut newer = raw_plain.clone();
    newer[12..16].copy_from_slice(&17u32.to_le_bytes());
    let loaded = decode_binary_snapshot(&newer, CatalogCoveragePolicy::RequireFullCatalog).unwrap();
    assert_eq!(loaded.ids.resolved_id, ids_plain.resolved_id);
    let mut bad_flags = raw_plain;
    bad_flags[20..24].copy_from_slice(&0b10u32.to_le_bytes());
    assert_eq!(
        decode_binary_snapshot(&bad_flags, CatalogCoveragePolicy::AllowAdditiveCatalog)
            .unwrap_err()
            .code,
        "snapshot.unknown_flags"
    );
}

#[test]
fn dtcg_2025_10_importer_accepts_valid_and_rejects_unsupported_th13() {
    let valid = br##"{
        "brand": {
            "$type": "color",
            "primary": { "$value": "#3154B8" },
            "accent": { "$value": "{brand.primary}" }
        },
        "space": {
            "$type": "dimension",
            "md": { "$value": "12.50px" },
            "cardPad": { "$value": "{space.md}" }
        }
    }"##;
    let imported = import_dtcg_2025_10(valid).unwrap();
    assert_eq!(
        imported.tokens.get("brand.accent"),
        Some(&DtcgValue::Color(Color::rgb(0x31, 0x54, 0xB8)))
    );
    assert_eq!(
        imported.tokens.get("space.cardPad"),
        Some(&DtcgValue::LengthPx(Decimal::new(125, 1).unwrap()))
    );

    // 拒絕 rem、$extends、跨檔 $ref、循環引用與型別錯配（TH-13）
    assert_eq!(
        import_dtcg_2025_10(br#"{"s":{"$type":"dimension","a":{"$value":"1rem"}}}"#)
            .unwrap_err()
            .code,
        "dtcg.rem_forbidden"
    );
    assert_eq!(
        import_dtcg_2025_10(br#"{"$extends":"other.json"}"#)
            .unwrap_err()
            .code,
        "dtcg.extends_forbidden"
    );
    assert_eq!(
        import_dtcg_2025_10(br#"{"a":{"$ref":"file.json#/x"}}"#)
            .unwrap_err()
            .code,
        "dtcg.cross_file_ref_forbidden"
    );
    assert_eq!(
        import_dtcg_2025_10(
            br#"{"a":{"$type":"color","$value":"{b}"},"b":{"$type":"color","$value":"{a}"}}"#
        )
        .unwrap_err()
        .code,
        "dtcg.ref_cycle"
    );
    assert_eq!(
        import_dtcg_2025_10(
            br##"{"a":{"$type":"color","$value":"#112233"},"b":{"$type":"dimension","$value":"{a}"}}"##
        )
        .unwrap_err()
        .code,
        "dtcg.ref_type_mismatch"
    );
}

#[test]
fn adversarial_fuzz_binary_snapshot_and_strict_json_never_panic_th10_th20() {
    // LC-16。確定性 xorshift64* 模糊測試：2,500 次隨機截斷、位元翻轉、極端計數與惡意 JSON，零 panic
    let (valid_bin, _) = encode_binary_snapshot(
        &ThemeSpec::default(),
        SnapshotBuildOptions::default_for("fuzz.base"),
    )
    .unwrap();

    let mut state: u64 = 0xD1B5_4A32_D192_ED03;
    let mut next_u64 = || -> u64 {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    };

    // 1. 逐位元組截斷測試
    for cut in 0..valid_bin.len() {
        let _ = decode_binary_snapshot(
            &valid_bin[..cut],
            CatalogCoveragePolicy::AllowAdditiveCatalog,
        );
    }

    // 2. 2,000 次隨機變異（單點翻轉、多點破壞、長度擴增、極端 u32/u64 注入）
    let (_, valid_ids) = encode_binary_snapshot(
        &ThemeSpec::default(),
        SnapshotBuildOptions::default_for("fuzz.base"),
    )
    .unwrap();
    for _ in 0..2_000 {
        let mut mutated = valid_bin.clone();
        let mode = next_u64() % 4;
        match mode {
            0 => {
                let idx = (next_u64() as usize) % mutated.len();
                mutated[idx] ^= ((next_u64() & 0xFF) as u8).max(1);
            }
            1 => {
                for _ in 0..6 {
                    let idx = (next_u64() as usize) % mutated.len();
                    mutated[idx] ^= ((next_u64() & 0xFF) as u8).max(1);
                }
            }
            2 => {
                // 針對 header 區間與 section count 注入極端大數測試溢位保護
                let off = ((next_u64() as usize) % 52) & !3;
                mutated[off..off + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            }
            _ => {
                let extra = ((next_u64() as usize) % 32) + 1;
                mutated.resize(mutated.len() + extra, (next_u64() & 0xFF) as u8);
            }
        }
        let res = decode_binary_snapshot(&mutated, CatalogCoveragePolicy::AllowAdditiveCatalog);
        if let Ok(loaded) = res {
            // 唯一合法通過的單點變異只能是 format_minor (12..16) 或無診斷檔的 strip flag (20 bit 0)
            let only_minor_or_strip = mutated.len() == valid_bin.len()
                && mutated
                    .iter()
                    .zip(valid_bin.iter())
                    .enumerate()
                    .all(|(i, (a, b))| {
                        a == b || (12..16).contains(&i) || (i == 20 && (*a ^ *b) == 1)
                    });
            assert!(
                only_minor_or_strip,
                "非次要版次／剝離旗標之結構破壞不得通過解碼"
            );
            assert_eq!(loaded.ids.resolved_id, valid_ids.resolved_id);
            if mutated != valid_bin {
                assert_ne!(loaded.ids.snapshot_id, valid_ids.snapshot_id);
            }
        }
    }

    // 3. 500 次隨機位元組衝擊嚴格 JSON 與 DTCG 解析器
    let mut buf = Vec::with_capacity(256);
    for _ in 0..500 {
        buf.clear();
        let len = (next_u64() as usize) % 256;
        for _ in 0..len {
            buf.push((next_u64() & 0xFF) as u8);
        }
        let _ = parse_bricks_theme_json(&buf);
        let _ = import_dtcg_2025_10(&buf);
    }
}

/// <summary>TH-09、TH-20、INV-12。大於來源、詮釋資料、快照及長度上限時，走有界錯誤出口。</summary>
#[test]
fn explicit_format_limits_and_overflow() {
    let policy = CatalogCoveragePolicy::AllowAdditiveCatalog;
    let oversized = vec![0; 64 * 1024 * 1024 + 1];
    assert_eq!(
        decode_binary_snapshot(&oversized, policy).unwrap_err().code,
        "snapshot.size_out_of_bounds"
    );
    assert_eq!(
        parse_bricks_theme_json(&oversized[..8 * 1024 * 1024 + 1])
            .unwrap_err()
            .code,
        "json.too_large"
    );
    drop(oversized);
    assert!(parse_bricks_theme_json("9".repeat(1024).as_bytes()).is_err());
    assert_eq!(
        parse_bricks_theme_json("[".repeat(1000).as_bytes())
            .unwrap_err()
            .code,
        "json.depth_exceeded"
    );
    let (mut valid, _) = encode_binary_snapshot(
        &ThemeSpec::default(),
        SnapshotBuildOptions::default_for("bounds"),
    )
    .unwrap();
    valid[48..56].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(
        decode_binary_snapshot(&valid, policy).unwrap_err().code,
        "snapshot.overflow"
    );
    valid[32..40].copy_from_slice(&(16 * 1024 * 1024 + 8u64).to_le_bytes());
    assert_eq!(
        decode_binary_snapshot(&valid, policy).unwrap_err().code,
        "snapshot.bad_metadata_size"
    );
}

/// <summary>TH-10、TH-16、TH-19、TH-22、TH-24。重算區段摘要後仍須拒絕錯誤的長度、選擇器、值型別與循環。</summary>
#[test]
fn structural_and_semantic_checks_are_independent_of_section_digests() {
    let policy = CatalogCoveragePolicy::AllowAdditiveCatalog;
    let mut opts = SnapshotBuildOptions::default_for("ranges");
    opts.include_source_spans = true;
    let (valid, _) = encode_binary_snapshot(&ThemeSpec::default(), opts).unwrap();
    let read = |off: usize| u64::from_le_bytes(valid[off..off + 8].try_into().unwrap()) as usize;
    let table = SNAPSHOT_HEADER_SIZE + read(32);
    let blob = table + read(40);
    let section = |i: usize| blob + read(table + i * 24 + 8);
    let check = |mut bytes: Vec<u8>| {
        let t = Sha256::digest(&bytes[table..blob]);
        let b = Sha256::digest(&bytes[blob..]);
        bytes[88..120].copy_from_slice(&t);
        bytes[120..152].copy_from_slice(&b);
        decode_binary_snapshot(&bytes, policy).unwrap_err().code
    };
    for i in 0..7 {
        for (delta, n) in [(4, 4), (8, 8), (16, 8)] {
            let mut changed = valid.clone();
            let at = table + 24 * i + delta;
            changed[at..at + n].fill(0xff);
            check(changed);
        }
    }
    for i in [56, 88, 120] {
        let mut corrupt = valid.clone();
        corrupt[i] ^= 1;
        assert!(
            decode_binary_snapshot(&corrupt, policy)
                .unwrap_err()
                .code
                .ends_with("_sha_mismatch")
        );
    }
    let mut unknown = valid.clone();
    unknown[table + 6 * 24..table + 6 * 24 + 4].copy_from_slice(&77u32.to_le_bytes());
    assert_eq!(check(unknown), "snapshot.unknown_general_kind");
    let mut pad = valid.clone();
    pad[section(0) + 4 + 6] = 1;
    assert_eq!(check(pad), "snapshot.nonzero_string_pad");
    let (d, v) = (section(3), section(4));
    let mut duplicate = valid.clone();
    duplicate.copy_within(d..d + 4, d + 64);
    assert_eq!(check(duplicate), "snapshot.duplicate_selector");
    for (offset, byte) in [(51, 0x80), (49, 2), (50, 99), (52, 99)] {
        let mut variant = valid.clone();
        variant[d + offset] = byte;
        check(variant);
    }
    let mut unknown_state = valid.clone();
    unknown_state[d + 47] = 128;
    unknown_state[d + 51] = 8;
    assert_eq!(check(unknown_state), "snapshot.invalid_semantic_type");
    let mut unknown_value = valid.clone();
    unknown_value[v] = 0x80;
    assert_eq!(check(unknown_value), "snapshot.invalid_value");
    for child in [8, 9] {
        let mut forward = valid.clone();
        forward[v + 7 * 80 + 40] = child;
        assert_eq!(check(forward), "snapshot.value_cycle_or_forward_ref");
    }
}

/// <summary>TH-14。主題宣告與新增位址只允許資料，拒絕可執行字串和遠端資源。</summary>
#[test]
fn theme_declarations_reject_non_catalog_input() {
    for payload in [
        "https://example.invalid/a",
        "body{display:none}",
        "<svg/>",
        "<script/>",
    ] {
        let source = format!(
            r#"{{"format":"bricks-theme","formatVersion":1,"id":"a","rawCss":"{payload}"}}"#
        );
        assert_eq!(
            parse_bricks_theme_json(source.as_bytes()).unwrap_err().code,
            "theme.unknown_field"
        );
        let mut opts = SnapshotBuildOptions::default_for("known");
        let addr = format!("components.foo.{payload}");
        opts.additive_unknown_component_address = Some(&addr);
        assert!(encode_binary_snapshot(&ThemeSpec::default(), opts).is_err());
    }
}

/// <summary>TH-03。先用同一套讀取器接受對照主題，再逐一引入非法承接、作用域循環、跨模式引用和同模式循環。</summary>
#[test]
fn invalid_declaration_graph_preserves_publication() {
    use bricks_resolve::ThemePublisher;
    let mut p = ThemePublisher::new(&ThemeSpec::default()).unwrap();
    let load = |light: &str, scopes: &str| {
        let raw = format!(
            r#"{{"format":"bricks-theme","formatVersion":1,"id":"graph","modes":{{"light":{light},"dark":{{}}}},"scopes":{scopes}}}"#
        );
        parse_bricks_theme_json(raw.as_bytes())
    };
    let good=load(r##"{"base":{"brand.primary":{"set":{"color":"#3154B8"}}},"semantic":{"primary.background":{"set":{"ref":"base.brand.primary"}}}}"##,"[]").unwrap();
    let stable = p.publish_spec(&good.spec).unwrap();
    for (light, scopes, error) in [
        (
            r#"{"semantic":{"primary.background":{"inherit":{}}}}"#,
            "[]",
            "theme.root_inherit",
        ),
        (
            "{}",
            r#"[{"id":"a","parent":"b","modes":{"light":{},"dark":{}}},{"id":"b","parent":"a","modes":{"light":{},"dark":{}}}]"#,
            "scope.cycle",
        ),
        (
            r#"{"semantic":{"primary.background":{"set":{"ref":"dark.semantic.primary.hover"}}}}"#,
            "[]",
            "theme.reference_target",
        ),
        (
            r#"{"semantic":{"primary.background":{"set":{"ref":"semantic.primary.hover"}},"primary.hover":{"set":{"ref":"semantic.primary.background"}}}}"#,
            "[]",
            "theme.reference_cycle",
        ),
    ] {
        let result = load(light, scopes).and_then(|doc| p.publish_spec(&doc.spec));
        assert_eq!(result.unwrap_err().code, error);
        assert_eq!(p.current().publication_id, stable);
        assert!(!p.has_pending_preparation());
    }
}

/// <summary>TH-17、TH-22。根部按鈕同址兩條宣告，順序互換不改變組裝。子層改寫角色後根層引用採目標值。</summary>
#[test]
fn explicit_button_paints_survive_state_recipes() {
    use bricks_resolve::{ComponentVariant, StyleQuery, ThemePublisher};
    use bricks_tokens::{ScopeId, ThemeMode};
    let default = r#"{"set":{"ref":"semantic.primary.background"}}"#;
    let hovered = r#"{"when":{"variant":"primary","states":["hover"]},"set":{"ref":"semantic.primary.hover"}}"#;
    let load = |a: &str, b: &str| {
        let mut source=r##"{"format":"bricks-theme","formatVersion":1,"id":"modes",
            "modes":{"light":{
                "semantic":{"primary.background":{"set":{"color":"#173965"}},"primary.hover":{"set":{"color":"#235672"}}},
                "parts":{"button.root.background":[FIRST,SECOND],"button.root.foreground":{"set":{"color":"#FFFFFF"}}}
            },"dark":{}},
            "scopes":[{"id":"child","parent":"root","modes":{"light":{"semantic":{"primary.hover":{"set":{"color":"#342143"}}}},"dark":{}}}]
        }"##.replace("FIRST",a);
        source = source.replace("SECOND", b);
        parse_bricks_theme_json(source.as_bytes())
    };
    assert_eq!(
        load(hovered, hovered).unwrap_err().code,
        "theme.duplicate_selector"
    );
    for (first, second) in [(default, hovered), (hovered, default)] {
        let parsed = load(first, second).unwrap();
        let publisher = ThemePublisher::new(&parsed.spec).unwrap();
        let current = publisher.current();
        let mut q = StyleQuery::button(ComponentVariant::Primary);
        for (scope, normal, hover) in [
            (None, 0x173965, 0x235672),
            (Some(ScopeId::try_from(1).unwrap()), 0x173965, 0x342143),
        ] {
            q.scope = scope;
            for (active, color) in [(false, normal), (true, hover)] {
                q.hovered = active;
                let button = current.query(q).button;
                assert_eq!(button.background, Color::hex(color));
                assert_eq!(button.foreground, Color::WHITE);
                assert_eq!(button, current.snapshot.query_button(q, current.appearance));
                assert_eq!(
                    button,
                    current
                        .snapshot
                        .scope(scope)
                        .styles(current.appearance)
                        .button(q)
                );
                let mut dark = current.appearance;
                dark.mode = ThemeMode::Dark;
                assert_ne!(
                    button.background,
                    current.snapshot.query_button(q, dark).background
                );
            }
        }
    }
}

/// <summary>TH-07、TH-16。以受信任宿主提供的合成位元組驗證資源與後備閉包，失敗時原字型與量測票繼續有效。</summary>
#[test]
fn rejected_assets_preserve_font_and_measurement() -> Result<(), bricks_tokens::BricksError> {
    use bricks_behavior::{FieldOwnership, TextField, text::EditorLayout};
    use bricks_resolve::{
        AssetCatalog, AssetInput, AssetKind, ThemePublisher, parse_bricks_theme_with_assets,
    };
    use bricks_tokens::{GeometryRevision, LayoutRevision, MountId};
    use std::sync::Arc;
    let primary: Arc<[u8]> = Arc::from(b"synthetic trusted font".as_slice());
    let secondary: Arc<[u8]> = Arc::from(b"synthetic fallback".as_slice());
    let digest = |v: &[u8]| Sha256::to_hex(&Sha256::digest(v));
    let reference = |key: &str, v: &[u8]| format!(r#"{{"key":"{key}","sha256":"{}"}}"#, digest(v));
    let a = reference("body", &primary);
    let b = reference("backup", &secondary);
    let record = |key: &str, v: &[u8], chain: &str| {
        format!(
            r#"{{"key":"{key}","sha256":"{}","format":"ttf","license":"OFL-1.1","source":"test","substitutionAllowed":true,"fallback":[{chain}],"scripts":["Hant"]}}"#,
            digest(v)
        )
    };
    let index = |fb: &str, rev: &str| {
        format!(
            r#"{{"format":"bricks-assets","formatVersion":1,"icons":[],"fonts":[{},{}]}}"#,
            record("body", &primary, fb),
            record("backup", &secondary, rev)
        )
    };
    let inputs = [
        AssetInput {
            kind: AssetKind::Font,
            key: "body",
            format: "ttf",
            license: "OFL-1.1",
            source: "test",
            bytes: primary.clone(),
        },
        AssetInput {
            kind: AssetKind::Font,
            key: "backup",
            format: "ttf",
            license: "OFL-1.1",
            source: "test",
            bytes: secondary.clone(),
        },
    ];
    let theme = |item: &str| {
        format!(
            r#"{{"format":"bricks-theme","formatVersion":1,"id":"reader","modes":{{"light":{{}},"dark":{{}}}},"resources":{{"fonts":[{item}],"icons":[]}}}}"#
        )
    };
    let golden = index(&b, "");
    let catalog = AssetCatalog::verify(golden.as_bytes(), &inputs, 128)?;
    let (doc, snapshot) = parse_bricks_theme_with_assets(theme(&a).as_bytes(), &catalog)?;
    assert_eq!(snapshot.asset(AssetKind::Font, "backup"), Some(&*secondary));
    assert!(parse_bricks_theme_json(theme(&a).as_bytes()).is_err());
    let mut publisher = ThemePublisher::new(&doc.spec)?;
    let stable = publisher.current().publication_id;
    let field = TextField::new(MountId::try_from(1)?, FieldOwnership::Local, "鏽磚")?;
    let mut layout = EditorLayout::new(&field, LayoutRevision::try_from(1)?)?;
    let g = GeometryRevision::try_from(1)?;
    let ticket = layout.measure(&field, g)?;
    let candidate = |idx: &str, allowed: &[AssetInput<'_>], item: &str| {
        let verified = AssetCatalog::verify(idx.as_bytes(), allowed, 128)?;
        parse_bricks_theme_with_assets(theme(item).as_bytes(), &verified).map(|(doc, _)| doc.spec)
    };
    let mut tampered = inputs.clone();
    tampered[0].bytes = secondary.clone();
    let mut wrong_license = inputs.clone();
    wrong_license[1].license = "not-approved";
    for (result, error) in [
        (candidate(&golden, &tampered, &a), "assets.digest"),
        (candidate(&golden, &wrong_license, &a), "assets.approval"),
        (candidate(&golden, &inputs[..1], &a), "assets.approval"),
        (
            candidate(&golden, &inputs, &reference("body", &secondary)),
            "assets.digest",
        ),
        (
            candidate(&golden, &inputs, &reference("unknown", &primary)),
            "assets.approval",
        ),
        (candidate(&index(&b, &a), &inputs, &a), "assets.cycle"),
        (candidate(&index(&a, ""), &inputs, &a), "assets.cycle"),
        (
            candidate(&index(&reference("missing", &secondary), ""), &inputs, &a),
            "assets.approval",
        ),
    ] {
        let error_received = result
            .and_then(|doc| publisher.publish_spec(&doc))
            .unwrap_err();
        assert_eq!(error_received.code, error);
        assert_eq!(publisher.current().publication_id, stable);
        assert_eq!(
            publisher.current().snapshot.asset(AssetKind::Font, "body"),
            Some(&*primary)
        );
    }
    assert!(layout.accept(ticket, &field, g));
    assert!(AssetCatalog::verify(golden.as_bytes(), &inputs, 2).is_err());
    let independent = AssetCatalog::verify(index("", "").as_bytes(), &inputs, 128)?;
    let (_, limited) = parse_bricks_theme_with_assets(theme(&a).as_bytes(), &independent)?;
    assert!(limited.asset(AssetKind::Font, "backup").is_none());
    Ok(())
}

/// <summary>TH-04、TH-09、TH-20。子層可先出現，重設不得被祖先重新覆蓋。拒絕無法保真的舊格式及超限陣列。</summary>
#[test]
fn declaration_roundtrip_preserves_resets_and_limits() -> Result<(), bricks_tokens::BricksError> {
    use bricks_resolve::{ResolvedScope, ResolvedSnapshot, serialize_bricks_theme_json};
    use bricks_tokens::ThemeMode;
    let raw = r##"{"format":"bricks-theme","formatVersion":1,"id":"doc",
    "modes":{"light":{"semantic":{"primary.background":{"set":{"color":"#102946"}}}},"dark":{"semantic":{"primary.background":{"set":{"color":"#AADAFF"}}}}},
    "scopes":[{"id":"a","parent":"b","modes":{"light":{"semantic":{"primary.background":{"inherit":{}}}},"dark":{}}},
    {"id":"b","parent":"root","modes":{"light":{"semantic":{"primary.background":{"reset":{}}}},"dark":{"semantic":{"primary.background":{"reset":{}}}}}}]}"##;
    let mut doc = parse_bricks_theme_json(raw.as_bytes())?;
    let out = serialize_bricks_theme_json(&doc.id, &doc.spec)?;
    let loaded = parse_bricks_theme_json(out.as_bytes())?;
    assert_eq!(doc, loaded);
    let layer = doc.spec.declarations.as_ref().unwrap();
    let scope = layer.scope_id("a").unwrap();
    let resolved = ResolvedSnapshot::compile(&loaded.spec)?;
    let default = ResolvedScope::preset(BrandPreset::Blue);
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        let accent = resolved.scope(Some(scope)).palette(mode).accent;
        assert_eq!(accent, default.palette(mode).accent);
        assert_ne!(accent, resolved.root.palette(mode).accent);
    }
    assert_eq!(
        encode_binary_snapshot(&doc.spec, SnapshotBuildOptions::default_for("doc"))
            .unwrap_err()
            .kind,
        ErrorKind::CapabilityUnavailable
    );
    doc.spec.scopes.clear();
    assert_eq!(
        ResolvedSnapshot::compile(&doc.spec).unwrap_err().code,
        "theme.scope_graph_changed"
    );
    for (payload, code) in [
        (format!(r#""{}""#, "a".repeat(4097)), "json.string_limit"),
        (format!("[{}1]", "0,".repeat(4096)), "json.array_limit"),
    ] {
        let text = format!(
            r#"{{"format":"bricks-theme","formatVersion":1,"id":"t","options":{{"editor.tags":{payload}}}}}"#
        );
        assert_eq!(
            parse_bricks_theme_json(text.as_bytes()).unwrap_err().code,
            code
        );
    }
    let bad = r##"{"format":"bricks-theme","formatVersion":1,"id":"bad","modes":{"light":{"parts":{"button.root.background":{"set":{"color":"#FFFFFF"}},"button.root.foreground":{"set":{"color":"#FFFFFF"}}}},"dark":{}}}"##;
    assert_eq!(
        parse_bricks_theme_json(bad.as_bytes()).unwrap_err().code,
        "contrast.button_part"
    );
    Ok(())
}

/// <summary>TH-07、TH-20。圖示的寬高、方向、資源種類、選用替代和清單容量在建立快照前驗證。</summary>
#[test]
fn icon_catalog_keeps_index_and_theme_limits_separate() -> Result<(), bricks_tokens::BricksError> {
    use bricks_resolve::{AssetCatalog, AssetInput, AssetKind, parse_bricks_theme_with_assets};
    let input = AssetInput {
        kind: AssetKind::Icon,
        key: "mark",
        format: "png",
        source: "approved",
        license: "MIT",
        bytes: b"fixture raster".as_slice().into(),
    };
    let hash = Sha256::to_hex(&Sha256::digest(&input.bytes));
    let idx=r#"{"format":"bricks-assets","formatVersion":1,"fonts":[],"icons":[{"key":"mark","format":"png","source":"approved","license":"MIT","sha256":"HASH","fallback":[],"substitutionAllowed":false,"viewBox":{"x":{"mantissa":0,"scale":0},"y":{"mantissa":0,"scale":0},"width":{"mantissa":125,"scale":2},"height":{"mantissa":2,"scale":0}},"direction":"fixed"}]}"#.replace("HASH",&hash);
    let verify = |idx: &str| AssetCatalog::verify(idx.as_bytes(), std::slice::from_ref(&input), 64);
    let catalog = verify(&idx)?;
    let data=r#"{"format":"bricks-theme","formatVersion":1,"id":"icon","modes":{"light":{},"dark":{}},"resources":{"icons":[{"key":"mark","sha256":"HASH"}]}}"#.replace("HASH",&hash);
    let (_, snapshot) = parse_bricks_theme_with_assets(data.as_bytes(), &catalog)?;
    assert_eq!(snapshot.asset(AssetKind::Icon, "mark"), Some(&*input.bytes));
    assert!(snapshot.asset(AssetKind::Font, "mark").is_none());
    assert!(
        parse_bricks_theme_with_assets(data.replace("icons", "fonts").as_bytes(), &catalog)
            .is_err()
    );
    for bad in [
        idx.replace("mantissa\":125", "mantissa\":0"),
        idx.replace("fixed", "https://example.org"),
        idx.replace("approved", "../approved"),
        idx.replace("png", "svg"),
    ] {
        assert!(verify(&bad).is_err());
    }
    for (n, error) in [(4097, "theme.object"), (16385, "json.array_limit")] {
        let list = format!(
            r#"{{"format":"bricks-assets","formatVersion":1,"fonts":[{}0],"icons":[]}}"#,
            "0,".repeat(n - 1)
        );
        assert_eq!(verify(&list).unwrap_err().code, error);
    }
    Ok(())
}
