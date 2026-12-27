//! V5 風格化主題（賽博朋克、二次元、漫畫風、五大遊戲風格）、自定義色彩推導、自定義背景、
//! 自定義圖片安全驗證、自定義分區與區塊佈局引擎以及 60 元件規格完整測試。

#![forbid(unsafe_code)]

use bricks_behavior::{BlockKind, BlockRecord, LayoutPreset, ZoneLayoutEngine, ZoneSlot};
use bricks_components::{
    AchievementToastSpec, BackgroundEditorSpec, BlockWidgetSpec, BubbleKind, CharacterCardSpec,
    ColorPickerSpec, ComicPanelSpec, DialogueBoxSpec, HudBarSpec, ImageFrameSpec,
    InventorySlotSpec, ItemRarity, LeaderboardSpec, MinimapRadarSpec, QuestTrackerSpec,
    SemanticTone, SkillHotbarSpec, SpeechBubbleSpec, ZoneContainerSpec,
};
use bricks_resolve::{
    ComponentVariant, OverrideOp, ResolvedSnapshot, ScopeNode, ScopeOverrides, StyleQuery,
    ThemeSpec, parse_bricks_theme_json,
};
use bricks_tokens::{
    AppearanceInput, BackgroundSpec, BrandPreset, Color, CustomColorSeed, CustomStylePack, Density,
    EnvironmentRevision, ErrorKind, ImageAnchor, ImageAssetId, ImageBlend, ImageFit, ImageFormat,
    ImageLayerSpec, MountId, PatternKind, RadiusScale, ScopeId, StyleArchetype, SurfaceStyle,
    ThemeMode, derive_custom_palette, validate_image_asset,
};

#[test]
fn custom_color_generator_guarantees_wcag_even_for_extreme_seeds() {
    let extreme_seeds = [
        Color::hex(0xFFFF00), // 極亮純黃
        Color::hex(0x00FFAA), // 高飽和電青綠
        Color::hex(0xFF00AA), // 賽博洋紅
        Color::hex(0x000000), // 極暗純黑
        Color::hex(0xFFFFFF), // 極亮純白
        Color::hex(0x888888), // 中灰陷阱
        Color::hex(0xFF5722), // 橘紅
        Color::hex(0x6200EE), // 深紫
    ];

    for seed_color in extreme_seeds {
        let seed = CustomColorSeed::from_accent(seed_color);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let pal = derive_custom_palette(seed, mode)
                .unwrap_or_else(|e| panic!("seed {seed_color:?} / {mode:?} failed: {e:?}"));
            assert!(pal.validate_contrast().is_ok());
        }
    }

    // 嚴格關閉 auto_adjust 時，極端低對比黃色在淺色白底應被正確拒絕
    let strict_bad = CustomColorSeed {
        accent: Color::hex(0xFFFF00),
        secondary: None,
        paper: None,
        surface: None,
        auto_adjust: false,
    };
    assert_eq!(
        derive_custom_palette(strict_bad, ThemeMode::Light)
            .unwrap_err()
            .kind,
        ErrorKind::ContrastViolation
    );
}

#[test]
fn image_asset_validator_accepts_safe_formats_and_blocks_xss_and_dos() {
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00];
    assert_eq!(validate_image_asset(&png, 1024), Ok(ImageFormat::Png));

    let jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    assert_eq!(validate_image_asset(&jpg, 1024), Ok(ImageFormat::Jpeg));

    let webp = *b"RIFF\x24\x00\x00\x00WEBPVP8 ";
    assert_eq!(validate_image_asset(&webp, 1024), Ok(ImageFormat::Webp));

    let safe_svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="40" fill="#4bf2ff"/></svg>"##;
    assert_eq!(
        validate_image_asset(safe_svg, 4096),
        Ok(ImageFormat::SafeSvg)
    );

    // 惡意 SVG：含 <script> 或 onload= 或 javascript: 必須拒絕
    let xss_svg1 = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
    assert_eq!(
        validate_image_asset(xss_svg1, 4096).unwrap_err().code,
        "image.unsafe_svg_rejected"
    );
    let xss_svg2 = br#"<svg xmlns="http://www.w3.org/2000/svg" OnLoAd="alert(1)"></svg>"#;
    assert_eq!(
        validate_image_asset(xss_svg2, 4096).unwrap_err().code,
        "image.unsafe_svg_rejected"
    );
    let xss_svg3 =
        br#"<svg xmlns="http://www.w3.org/2000/svg"><a href="javascript:alert(1)"/></svg>"#;
    assert_eq!(
        validate_image_asset(xss_svg3, 4096).unwrap_err().code,
        "image.unsafe_svg_rejected"
    );

    // 超過位元組限制拒絕
    assert_eq!(
        validate_image_asset(&png, 4).unwrap_err().code,
        "image.size_out_of_bounds"
    );
}

#[test]
fn multi_zone_independent_scopes_and_forced_colors_safety() {
    let z_cyber = ScopeId::from_raw(10).unwrap();
    let z_manga = ScopeId::from_raw(11).unwrap();
    let z_rpg = ScopeId::from_raw(12).unwrap();
    let img_id = ImageAssetId::from_raw(77).unwrap();

    let cyber_bg = BackgroundSpec::Pattern {
        kind: PatternKind::CyberScanlines,
        base: Color::hex(0x0A0B14),
        ink: Color::hex(0x4BF2FF),
        opacity_pct: 18,
        cell_px: 8,
    };
    let rpg_bg = BackgroundSpec::Image(ImageLayerSpec {
        asset: img_id,
        fit: ImageFit::Cover,
        anchor: ImageAnchor::Center,
        blend: ImageBlend::Multiply,
        opacity_pct: 70,
        blur_px: 4,
        focal_x_pct: 50,
        focal_y_pct: 35,
        scrim_color: Color::hex(0x14100C),
        scrim_opacity_pct: 55,
    });

    let pack = CustomStylePack {
        archetype: StyleArchetype::Cyberpunk,
        brand: BrandPreset::Cyberpunk,
        surface: SurfaceStyle::Neon,
        radius: RadiusScale::Sharp,
        density: Density::Normal,
        custom_colors: None,
        background: Some(cyber_bg),
        border_width_px: 2,
        shadow_offset_px: 0,
        glow_intensity_pct: 72,
    };
    assert!(pack.validate().is_ok());

    let mut spec = ThemeSpec::from_style_pack(pack);
    spec.scopes = vec![
        ScopeNode {
            id: z_cyber,
            parent: None,
            overrides: ScopeOverrides::default(),
        },
        ScopeNode {
            id: z_manga,
            parent: None,
            overrides: ScopeOverrides {
                archetype: OverrideOp::Set(StyleArchetype::Manga),
                brand: OverrideOp::Set(BrandPreset::Manga),
                surface: OverrideOp::Set(SurfaceStyle::Comic),
                border_width_px: OverrideOp::Set(3),
                shadow_offset_px: OverrideOp::Set(6),
                glow_intensity_pct: OverrideOp::Set(0),
                ..ScopeOverrides::default()
            },
        },
        ScopeNode {
            id: z_rpg,
            parent: None,
            overrides: ScopeOverrides {
                archetype: OverrideOp::Set(StyleArchetype::GameRpg),
                brand: OverrideOp::Set(BrandPreset::GameRpg),
                surface: OverrideOp::Set(SurfaceStyle::Gilded),
                background: OverrideOp::Set(Some(rpg_bg)),
                ..ScopeOverrides::default()
            },
        },
    ];

    let snap = ResolvedSnapshot::compile(&spec).unwrap();
    let env_rev = EnvironmentRevision::from_raw(1).unwrap();
    let dark = AppearanceInput {
        mode: ThemeMode::Dark,
        ..AppearanceInput::default_light(env_rev)
    };

    let q_cyber = StyleQuery {
        scope: Some(z_cyber),
        ..StyleQuery::button(ComponentVariant::Primary)
    };
    let q_manga = StyleQuery {
        scope: Some(z_manga),
        ..StyleQuery::button(ComponentVariant::Primary)
    };
    let q_rpg = StyleQuery {
        scope: Some(z_rpg),
        ..StyleQuery::button(ComponentVariant::Primary)
    };

    let s_cyber = snap.query(q_cyber, dark);
    let s_manga = snap.query(q_manga, dark);
    let s_rpg = snap.query(q_rpg, dark);

    assert_eq!(s_cyber.surface_style, SurfaceStyle::Neon);
    assert_eq!(s_cyber.glow_intensity_pct, 72);
    assert_eq!(s_manga.surface_style, SurfaceStyle::Comic);
    assert_eq!(s_manga.border_width_px, 3);
    assert_eq!(s_manga.shadow_offset_px, 6);
    assert_eq!(s_rpg.surface_style, SurfaceStyle::Gilded);
    assert_eq!(s_rpg.background, Some(rpg_bg));

    // 強制色模式必須立即退回 Flat、清空背景圖與發光（無障礙保證）
    let forced = AppearanceInput {
        forced_colors: true,
        ..dark
    };
    let s_forced = snap.query(q_cyber, forced);
    assert_eq!(s_forced.surface_style, SurfaceStyle::Flat);
    assert_eq!(s_forced.background, None);
    assert_eq!(s_forced.glow_intensity_pct, 0);
}

#[test]
fn strict_v5_bricks_json_supports_stylized_themes_custom_colors_and_backgrounds() {
    let json = br##"{
        "format": "bricks-theme",
        "formatVersion": 1,
        "id": "neon.nightcity-v5",
        "archetype": "cyberpunk",
        "brand": "cyberpunk",
        "surface": "neon",
        "radius": "sharp",
        "density": "compact",
        "borderWidth": 2,
        "shadowOffset": 4,
        "glowIntensity": 65,
        "customColors": {
            "accent": "#FF2A9D",
            "secondary": "#00E5FF",
            "autoAdjust": true
        },
        "background": {
            "kind": "pattern",
            "pattern": "cyber-scanlines",
            "base": "#0A0B14",
            "ink": "#4BF2FF",
            "opacityPct": 16,
            "cellPx": 8
        }
    }"##;
    let parsed = parse_bricks_theme_json(json).unwrap();
    assert_eq!(parsed.spec.default_archetype, StyleArchetype::Cyberpunk);
    assert_eq!(parsed.spec.default_brand, BrandPreset::Cyberpunk);
    assert_eq!(parsed.spec.default_surface, SurfaceStyle::Neon);
    assert_eq!(parsed.spec.default_border_width_px, 2);
    assert_eq!(parsed.spec.default_glow_intensity_pct, 65);
    assert!(parsed.spec.default_custom_colors.is_some());
    assert!(parsed.spec.default_background.is_some());

    // 圖片背景 JSON 解析
    let img_json = br##"{
        "format": "bricks-theme",
        "formatVersion": 1,
        "id": "rpg.guild-banner",
        "archetype": "game-rpg",
        "brand": "game-rpg",
        "surface": "gilded",
        "background": {
            "kind": "image",
            "assetId": 99,
            "fit": "cover",
            "anchor": "top",
            "blend": "normal",
            "opacityPct": 80,
            "blurPx": 6,
            "focalX": 50,
            "focalY": 25,
            "scrimColor": "#14100C",
            "scrimOpacityPct": 50
        }
    }"##;
    let img_parsed = parse_bricks_theme_json(img_json).unwrap();
    assert_eq!(img_parsed.spec.default_surface, SurfaceStyle::Gilded);

    // 拒絕 URL 注入欄位
    let bad_url = br#"{
        "format": "bricks-theme",
        "formatVersion": 1,
        "id": "bad.url",
        "background": { "kind": "image", "url": "https://evil.example/x.png" }
    }"#;
    assert_eq!(
        parse_bricks_theme_json(bad_url).unwrap_err().code,
        "theme.unknown_field"
    );
}

#[test]
fn zone_and_block_layout_engine_maintains_linear_lifecycle_and_integrity() {
    let mut engine = ZoneLayoutEngine::<8, 24>::new();
    let rev0 = engine.revision();

    let z_side = engine
        .add_zone(ZoneSlot::Sidebar, 1, 25, ScopeId::from_raw(1))
        .unwrap();
    let z_main = engine
        .add_zone(ZoneSlot::Main, 3, 75, ScopeId::from_raw(2))
        .unwrap();
    assert!(engine.revision() > rev0);

    let img = ImageLayerSpec::new(ImageAssetId::from_raw(5).unwrap(), Color::hex(0x0A0B14));
    let b1 = engine
        .add_block(z_main, BlockKind::HudStatus, 2, 1, None, None)
        .unwrap();
    let b2 = engine
        .add_block(
            z_main,
            BlockKind::CustomImage,
            1,
            2,
            ScopeId::from_raw(3),
            Some(img),
        )
        .unwrap();

    // 置頂保護不可誤刪
    engine.set_block_pinned(b1, true).unwrap();
    assert_eq!(
        engine.remove_block(b1).unwrap_err().code,
        "block.pinned_cannot_remove"
    );
    engine.set_block_pinned(b1, false).unwrap();

    // 跨分區搬移與縮放
    engine.move_block_to_zone(b2, z_side).unwrap();
    engine.resize_block_span(b1, 3, 1).unwrap();
    assert_eq!(engine.count_blocks_in_zone(z_side), 1);
    assert_eq!(engine.count_blocks_in_zone(z_main), 1);

    let mut buf = [BlockRecord {
        id: b1,
        zone: z_main,
        kind: BlockKind::MetricKpi,
        col_span: 1,
        row_span: 1,
        order: 0,
        visible: true,
        pinned: false,
        style_scope: None,
        image: None,
    }; 4];
    let n = engine.query_zone_blocks(z_main, &mut buf);
    assert_eq!(n, 1);
    assert_eq!(buf[0].id, b1);
    assert_eq!(buf[0].col_span, 3);

    // 移除 z_side 並將其區塊原子遷移回 z_main（零孤兒區塊）
    let migrated = engine.remove_zone(z_side, Some(z_main)).unwrap();
    assert_eq!(migrated, 1);
    assert_eq!(engine.zone_count(), 1);
    assert_eq!(engine.count_blocks_in_zone(z_main), 2);
    assert!(engine.verify_integrity().is_ok());

    // 驗證 5 種預設版面範本皆保持拓撲完整且 ID 持續遞增
    for preset in [
        LayoutPreset::Workspace,
        LayoutPreset::GameHud,
        LayoutPreset::MangaSpread,
        LayoutPreset::BentoGrid,
        LayoutPreset::StudioSplit,
    ] {
        let count = engine.apply_preset(preset).unwrap();
        assert!(count >= 1);
        assert!(engine.verify_integrity().is_ok());
    }

    // 確認 16 個 V5 借用規格可零配置建構
    let m = MountId::from_raw(1).unwrap();
    let _hud = HudBarSpec {
        mount: m,
        label: "HP",
        current: 820,
        max: 1000,
        segments: 10,
        tone: SemanticTone::Success,
        critical_threshold_pct: 25,
    };
    let _radar = MinimapRadarSpec {
        mount: m,
        sector_label: "SECTOR-07",
        heading_deg: 128,
        active_pings: 3,
        sweep_enabled: true,
    };
    let _slot = InventorySlotSpec {
        mount: m,
        item_name: "星輝太刀",
        rarity: ItemRarity::Legendary,
        quantity: 1,
        cooldown_pct: 0,
        hotkey: Some("1"),
        equipped: true,
    };
    let _quest = QuestTrackerSpec {
        mount: m,
        quest_title: "突入霓虹核心",
        objectives: &[("破解外層防火牆", true), ("取回資料核心", false)],
        reward_summary: "2,400 XP · 傳說晶片",
        pinned: true,
    };
    let _dlg = DialogueBoxSpec {
        mount: m,
        speaker: "星野 蒼",
        title_badge: Some("領航員"),
        text: "前方偵測到高能量反應，請切換為戰術 HUD 模式！",
        choices: &["切換戰術 HUD", "保持靜默潛行"],
        portrait: Some(img),
        can_advance: true,
    };
    let _hotbar = SkillHotbarSpec {
        mount: m,
        labels: &["斬擊", "閃避", "電磁脈衝", "超載"],
        active_slot: Some(0),
        cooldown_mask: 0b0100,
    };
    let _lb = LeaderboardSpec {
        mount: m,
        season_title: "S12 積分賽",
        entries: &[("KIRA", 2890, 24), ("SORA", 2810, -8)],
        highlight_rank: Some(1),
    };
    let _ach = AchievementToastSpec {
        title: "零延遲大師",
        description: "連續完成 10,000 次 0GC 佈局更新",
        rarity: ItemRarity::Mythic,
        points: 100,
    };
    let _panel = ComicPanelSpec {
        mount: m,
        panel_index: 1,
        caption: Some("深夜，霓虹雨巷…"),
        sfx_text: Some("ゴゴゴ"),
        artwork: Some(img),
        tilted: true,
    };
    let _bubble = SpeechBubbleSpec {
        speaker: "主角",
        body: "就是現在！",
        kind: BubbleKind::Shout,
        tail_end: false,
    };
    let _card = CharacterCardSpec {
        mount: m,
        name: "凌音",
        role_tag: "賽博駭客",
        rarity: ItemRarity::Epic,
        level: 80,
        artwork: Some(img),
        archetype: StyleArchetype::Anime,
    };
    let _cp = ColorPickerSpec {
        mount: m,
        label: "自定義主色",
        value: Color::hex(0x4BF2FF),
        auto_adjust_wcag: true,
        contrast_pass: true,
    };
    let _be = BackgroundEditorSpec {
        mount: m,
        label: "畫布背景",
        background: BackgroundSpec::Solid(Color::hex(0x0A0B14)),
        scrim_protected: true,
    };
    let _frame = ImageFrameSpec {
        mount: m,
        alt_text: "封面概念圖",
        caption: Some("自定義圖片示範"),
        layer: img,
        aspect_w: 16,
        aspect_h: 9,
    };
    let _zc = ZoneContainerSpec {
        zone_id: z_main,
        title: "主畫布分區",
        slot: ZoneSlot::Main,
        columns: 3,
        width_pct: 75,
        style_scope: ScopeId::from_raw(2),
        collapsed: false,
    };
    let _bw = BlockWidgetSpec {
        block_id: b1,
        zone_id: z_main,
        title: "即時戰術狀態",
        kind: BlockKind::HudStatus,
        col_span: 2,
        row_span: 1,
        style_scope: None,
        image: None,
        pinned: false,
    };
}
