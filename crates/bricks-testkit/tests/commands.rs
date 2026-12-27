//! 命令列由呼叫端提供，確認時不能沿用上一頁或被換掉的命令鍵。
use bricks_behavior::{CommandItemRef, CommandPaletteEngine, RankedCommand};
use bricks_tokens::{BricksError, CommandId};

/// <summary>外部保留的名次在命令替換、群組改變和切頁後都不能冒充新命令。</summary>
#[test]
fn stale_rank_cannot_select_a_different_action() -> Result<(), BricksError> {
    let mut engine = CommandPaletteEngine::<2>::new();
    engine.open();
    let mut commands = [
        CommandItemRef {
            id: CommandId::try_from(1)?,
            label: "上一頁",
            keywords: "",
            page_id: 0,
            group_id: 2,
            disabled: false,
        },
        CommandItemRef {
            id: CommandId::try_from(2)?,
            label: "下一頁",
            keywords: "",
            page_id: 0,
            group_id: 2,
            disabled: false,
        },
    ];
    let mut ranked = [RankedCommand::EMPTY; 2];
    assert_eq!(engine.filter_and_rank("頁", &commands, &mut ranked), 2);
    let original = commands;
    commands[0].id = CommandId::try_from(3)?;
    assert_eq!(engine.confirm_active(&ranked, &commands), None);
    assert_eq!(engine.move_home(&ranked, &commands), Some(1));
    commands[1].group_id = 3;
    assert_eq!(engine.move_end(&ranked, &commands), None);
    assert_eq!(engine.move_next(&ranked, &commands), None);
    assert_eq!(engine.move_prev(&ranked, &commands), None);
    engine.push_page(2)?;
    assert_eq!(engine.move_home(&ranked, &original), None);
    assert_eq!(engine.confirm_active(&ranked, &original), None);
    assert!(engine.pop_page());
    assert_eq!(engine.move_next(&ranked, &original), Some(0));
    assert_eq!(
        engine.confirm_active(&ranked, &original),
        Some(original[0].id)
    );
    // 預留緩衝的空格採用合法的示例鍵，不能與真的第一筆資料混為一談。
    let group_zero = [CommandItemRef {
        group_id: 0,
        ..original[0]
    }];
    assert_eq!(engine.move_home(&[RankedCommand::EMPTY], &group_zero), None);
    assert_eq!(
        engine.move_prev(
            &[RankedCommand {
                item_index: usize::MAX,
                ..ranked[0]
            }],
            &original
        ),
        None
    );
    engine.close();
    assert_eq!(engine.move_end(&ranked, &original), None);
    assert_eq!(engine.move_prev(&ranked, &original), None);
    Ok(())
}

/// <summary>末尾更好的結果能進入有限緩衝。停用頁不可沿用前頁的活動命令。</summary>
#[test]
fn unicode_top_k_and_disabled_page() -> Result<(), BricksError> {
    let mut engine = CommandPaletteEngine::<1>::new();
    let first = CommandItemRef {
        id: CommandId::try_from(1)?,
        label: "切換紫韻",
        keywords: "plum",
        page_id: 0,
        group_id: 2,
        disabled: true,
    };
    let items = [
        first,
        CommandItemRef {
            id: CommandId::try_from(2)?,
            ..first
        },
        CommandItemRef {
            id: CommandId::try_from(3)?,
            label: "紫韻",
            disabled: false,
            ..first
        },
    ];
    let mut ranked = [RankedCommand::EMPTY; 2];
    assert_eq!(engine.filter_and_rank("紫韻", &items, &mut ranked), 0);
    engine.open();
    assert_eq!(engine.filter_and_rank("紫 韻", &items, &mut ranked), 2);
    assert_eq!(ranked.map(|r| r.item_index), [2, 0]);
    assert_eq!(engine.move_to_page(&ranked, &items, 1..2), None);
    assert_eq!(engine.confirm_active(&ranked, &items), None);
    assert_eq!(engine.move_to_page(&ranked, &items, 0..1), Some(0));
    assert_eq!(engine.move_to_page(&ranked, &items, 1..3), None);
    assert_eq!(engine.filter_and_rank("PLUM", &items, &mut ranked), 2);
    assert_eq!(ranked.map(|r| r.item_index), [0, 1]);
    assert_eq!(engine.active_result_index(), None);
    assert_eq!(engine.filter_and_rank("", &items, &mut []), 0);
    Ok(())
}
