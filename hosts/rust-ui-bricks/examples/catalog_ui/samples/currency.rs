use rust_ui_bricks::prelude::*;

/// <summary>交換兩側的顯示順序，報價由應用提供。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut swapped = false;
    move |ui| {
        if let Some(mount) = MountId::from_raw(1) {
            let mut quote = CurrencySwapSpec {
                mount,
                from_label: "人民幣",
                from_amount: "500",
                to_label: "日元",
                to_amount: "10,000",
                swapped,
            };
            ui.currency_swap(&mut quote);
            swapped = quote.swapped;
        }
    }
}
