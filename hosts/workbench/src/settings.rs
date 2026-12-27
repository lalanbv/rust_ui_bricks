//! 設定頁的分區、控制項和預覽值由同一份草稿產生。宿主只負責原生排版與事件。
use super::*;
use bricks_components::apps::WorkspaceSettings;
use bricks_resolve::ComponentVariant::{Primary, Secondary, Soft};
use bricks_tokens::{Color, SemanticPalette};

/// <summary>每一區都有具名位置。增減其他分區不會讓宿主遺失整個頁面。</summary>
#[derive(Debug)]
pub struct SettingsPage {
    pub stations: Group,
    pub mode: Control,
    pub brands: Group,
    pub materials: Group,
    pub radius: Group,
    pub spacing: Group,
    pub actions: Group,
    pub dirty: bool,
    pub preview: String,
}

impl SettingsPage {
    pub const WORKSPACE: &'static str = "工作區";
    pub const GEOMETRY: &'static str = "版面細節";
    pub const SEARCH: &'static str = "搜尋取件站或地區";
    pub const HINT: &'static str = "輸入站名或地區";
    pub const WEIGHTS: [u16; 2] = [288, 416];

    /// <summary>依照可用內容寬度決定雙欄與否。桌面版左右比例沿用展廳工作區。</summary>
    pub fn columns(width: f32) -> Option<(f32, f32)> {
        if width < 710. {
            return None;
        }
        let [left, right] = Self::WEIGHTS;
        // 兩側各留 20，欄間留 16，餘數歸右欄以免像素取整產生橫向捲軸。
        let inner = width - 56.;
        let first = (inner * f32::from(left) / f32::from(left + right)).floor();
        Some((first, inner - first))
    }

    /// <summary>命令搜尋和循序鍵盤導覽沿用原掛載順序。畫面不依賴這個順序。</summary>
    pub(super) fn into_groups(mut self) -> Vec<Group> {
        self.brands.controls.insert(0, self.mode);
        vec![
            self.stations,
            self.brands,
            self.materials,
            self.radius,
            self.spacing,
            self.actions,
        ]
    }
}

impl Control {
    /// <summary>直接比對正式選項值。搜尋重排不改變選擇，主要按鈕與停用狀態也不代表選中。</summary>
    pub fn selected_in(&self, draft: &WorkspaceSettings) -> bool {
        match self.action {
            Action::Station(id) => id == draft.station_id,
            Action::Surface(value) => value == draft.surface,
            Action::Brand(value) => value == draft.brand,
            Action::Radius(value) => value == draft.radius,
            Action::Density(value) => value == draft.density,
            Action::Mode => draft.mode == ThemeMode::Dark,
            _ => false,
        }
    }

    /// <summary>明暗模式由同一輪發布決定，品牌色票不依賴字串或選項序號。</summary>
    pub fn swatch(&self, mode: ThemeMode) -> Option<Color> {
        if let Action::Brand(brand) = self.action {
            return Some(SemanticPalette::preset(brand, mode).accent);
        }
        None
    }
}

impl Workbench {
    /// <summary>超長原文尚留在編輯器時仍允許放棄，不可把未接受的內容標為已同步。</summary>
    pub(super) fn settings_dirty(&self) -> bool {
        self.settings.is_dirty() || self.oversized_name.is_some()
    }

    /// <summary>建立效果、版面和動作的共同快照，搜尋時保留停用站點和取消入口。</summary>
    pub fn settings_page(&self) -> SettingsPage {
        let button = |id: u64, action: Action, label: &str, variant| Control {
            key: bricks_tokens::MountId::from_raw(id).unwrap_or(bricks_tokens::MountId::INVALID),
            action,
            label: label.into(),
            variant,
            enabled: self.enabled(action),
            cells: Vec::new(),
        };
        let d = &self.settings.draft;
        let dirty = self.settings_dirty();
        let options = self.stations();
        let active = self.settings.combobox.active_index();
        let mut stations: Vec<_> = options
            .iter()
            .enumerate()
            .map(|(index, s)| {
                let marker = if active == Some(index) { "→ " } else { "" };
                button(
                    100 + s.id,
                    Action::Station(s.id),
                    &format!("{marker}{} · {}", s.label, s.secondary),
                    if s.id == d.station_id {
                        Primary
                    } else {
                        Secondary
                    },
                )
            })
            .collect();
        let station_title = if !self.settings.combobox.is_unresolved() {
            "取件站".into()
        } else {
            stations.push(button(70, Action::ResetStation, "取消搜尋", Soft));
            if options.is_empty() {
                "沒有符合的取件站，請修改或取消搜尋".into()
            } else {
                format!("{} 個結果，請選取站點或取消搜尋後再儲存", options.len())
            }
        };
        let mut brands = Vec::new();
        for (id, brand, name) in [
            (20, BrandPreset::Blue, "靛藍"),
            (21, BrandPreset::Clay, "陶土"),
            (22, BrandPreset::Sage, "松綠"),
            (23, BrandPreset::Plum, "紫韻"),
            (24, BrandPreset::Frost, "冰川"),
            (25, BrandPreset::Slate, "墨石"),
            (26, BrandPreset::Teal, "海青"),
            (27, BrandPreset::Rose, "緋櫻"),
            (28, BrandPreset::Amber, "琥珀"),
            (29, BrandPreset::Nordic, "北歐原木"),
            (50, BrandPreset::Cyberpunk, "霓虹"),
            (51, BrandPreset::Anime, "二次元"),
            (52, BrandPreset::Manga, "漫畫"),
            (53, BrandPreset::GameScifi, "科幻戰術"),
            (54, BrandPreset::GameRpg, "奇幻史詩"),
            (55, BrandPreset::GamePixel, "復古像素"),
            (56, BrandPreset::GameCozy, "治癒休閒"),
            (57, BrandPreset::GameEsports, "電競競技"),
        ] {
            brands.push(button(
                id,
                Action::Brand(brand),
                name,
                if d.brand == brand { Primary } else { Secondary },
            ));
        }
        let mut materials = Vec::new();
        for (id, surface, name) in bricks_components::apps::WORKSPACE_SURFACES {
            materials.push(button(
                id,
                Action::Surface(surface),
                name,
                if d.surface == surface {
                    Primary
                } else {
                    Secondary
                },
            ));
        }
        // 只從本輪已選項取預覽名稱，避免畫面另存一份名稱對照表。
        let mut preview = String::new();
        for control in brands.iter().chain(&materials) {
            if control.selected_in(d) {
                if !preview.is_empty() {
                    preview.push_str(" · ");
                }
                preview.push_str(&control.label);
            }
        }
        SettingsPage {
            preview,
            mode: self.mode_control(),
            dirty,
            stations: Group {
                title: station_title,
                controls: stations,
            },
            brands: Group {
                title: "外觀與品牌".into(),
                controls: brands,
            },
            materials: Group {
                title: "表面材質".into(),
                controls: materials,
            },
            radius: Group {
                title: "圓角".into(),
                controls: [
                    (60, RadiusScale::Sharp, "直角"),
                    (61, RadiusScale::Rounded, "圓角"),
                    (62, RadiusScale::Soft, "柔和"),
                ]
                .map(|(id, value, label)| {
                    button(
                        id,
                        Action::Radius(value),
                        label,
                        if value == d.radius {
                            Primary
                        } else {
                            Secondary
                        },
                    )
                })
                .into(),
            },
            spacing: Group {
                title: "間距".into(),
                controls: [
                    (63, Density::Compact, "緊湊"),
                    (64, Density::Normal, "標準"),
                    (65, Density::Comfortable, "寬鬆"),
                ]
                .map(|(id, value, label)| {
                    button(
                        id,
                        Action::Density(value),
                        label,
                        if value == d.density {
                            Primary
                        } else {
                            Secondary
                        },
                    )
                })
                .into(),
            },
            actions: Group {
                title: if dirty {
                    "尚未儲存".into()
                } else {
                    "設定已同步".into()
                },
                controls: vec![
                    button(40, Action::Discard, "放棄變更", Secondary),
                    button(41, Action::Save, "儲存設定", Primary),
                ],
            },
        }
    }
}
