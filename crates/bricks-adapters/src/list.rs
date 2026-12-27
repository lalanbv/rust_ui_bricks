//! 五種宿主從相同核心讀取語義。命令採固定長度、無文字的獨立列表版本，不改舊橋接標頭。
use super::HostAdapter;
use bricks_components::{
    CapabilityFlags,
    list::{
        ListCommand, ListNavKey, ListStore, QueryState, RowAccess, RowSemantics, SelectionScope,
    },
};
use bricks_tokens::{BricksError, CollectionId, RequestId};

/// <summary>導覽是首版唯一可用命令。附加動作要兩端明確協商，不從宿主類別或語言列舉的順序推測。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListProtocol {
    #[default]
    Navigation,
    Actions,
}
impl ListProtocol {
    /// <summary>連線握手時只接受已知主要版本。次要版本向下協商，任一方未選擇時不傳送額外動作。</summary>
    pub fn negotiate(self, peer: [u8; 2]) -> Result<Self, BricksError> {
        if peer[0] != 1 {
            return Err(BricksError::protocol("list.major_version"));
        }
        Ok(if self == Self::Actions && peer[1] >= 1 {
            Self::Actions
        } else {
            Self::Navigation
        })
    }
    /// <summary>前兩位是必要版本，最後一位是固定命令碼。新增動作不佔用原本導覽代碼。</summary>
    pub fn encode(self, command: ListCommand) -> Result<[u8; 3], BricksError> {
        use ListCommand::*;
        use ListNavKey::*;
        let (minor, code) = match command {
            Navigate(k) => (
                0,
                match k {
                    Up => 1,
                    Down => 2,
                    Home => 3,
                    End => 4,
                    ToggleCurrent => 5,
                    ExtendUp => 6,
                    ExtendDown => 7,
                },
            ),
            ExtendHere => (1, 8),
            SelectAll(SelectionScope::CurrentPage) => (1, 9),
            SelectAll(SelectionScope::Filtered) => (1, 10),
            SelectAll(SelectionScope::All) => (1, 11),
            Activate => (1, 12),
            Escape => (1, 13),
            _ => return Err(BricksError::protocol("list.unknown_command")),
        };
        if minor > 0 && self != Self::Actions {
            return Err(BricksError::protocol("list.opt_in_required"));
        }
        Ok([1, minor, code])
    }
    /// <summary>保留碼與非正規標頭一律拒絕。舊讀取器不能把新動作當成相似的舊導覽。</summary>
    pub fn decode(self, bytes: [u8; 3]) -> Result<ListCommand, BricksError> {
        use ListCommand::*;
        use ListNavKey::*;
        let cmd = match bytes[2] {
            1 => Navigate(Up),
            2 => Navigate(Down),
            3 => Navigate(Home),
            4 => Navigate(End),
            5 => Navigate(ToggleCurrent),
            6 => Navigate(ExtendUp),
            7 => Navigate(ExtendDown),
            8 => ExtendHere,
            9 => SelectAll(SelectionScope::CurrentPage),
            10 => SelectAll(SelectionScope::Filtered),
            11 => SelectAll(SelectionScope::All),
            12 => Activate,
            13 => Escape,
            _ => return Err(BricksError::protocol("list.unknown_command")),
        };
        if self.encode(cmd)? != bytes {
            return Err(BricksError::protocol("list.command_version"));
        }
        Ok(cmd)
    }
}

/// <summary>單次借用的列發布，只含可序列化的版次、邏輯位置與旗標。宿主不得回填自己的選取值。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowPublication {
    pub collection: CollectionId,
    pub data: u64,
    pub order: u64,
    pub navigation: u64,
    pub selection: u64,
    pub condition: u64,
    pub request: Option<RequestId>,
    pub query: QueryState,
    pub row: RowSemantics,
}

/// <summary>按實際能力決定是否允許虛擬列表。分頁大小由呼叫端給定，無效參數不得交給畫面。</summary>
pub fn access(
    host: &dyn HostAdapter,
    requested: RowAccess,
    page_size: usize,
) -> Result<RowAccess, BricksError> {
    let caps = host.capability_record();
    let access = if matches!(requested, RowAccess::Virtual { .. })
        && (caps.fallback_virtual_to_paged
            || !caps
                .flags
                .has(CapabilityFlags::VIRTUAL_LIST_A11Y | CapabilityFlags::ACCESSIBILITY_TREE))
    {
        RowAccess::Paged { size: page_size }
    } else {
        requested
    };
    if matches!(
        access,
        RowAccess::Paged { size: 0 } | RowAccess::Virtual { height: 0, .. }
    ) {
        return Err(BricksError::invalid("list.view_size"));
    }
    Ok(access)
}

/// <summary>五種宿主共用同一權威。每次取得同一發布的完整版本，能力差異僅影響視口。</summary>
pub fn publish<const N: usize>(
    store: &ListStore<u64, N>,
    key: u64,
) -> Result<RowPublication, BricksError> {
    let row = store
        .row_semantics(key)
        .ok_or_else(|| BricksError::stale("list.row_missing"))?;
    Ok(RowPublication {
        collection: store.collection_id,
        data: store.collection_revision(),
        order: store.order_revision(),
        navigation: store.navigation_publication(),
        selection: store.selection_revision(),
        condition: store.condition_revision(),
        request: store.current_query().map(|t| t.request),
        query: store.query_state(),
        row,
    })
}
