#!/bin/zsh
# <summary>從任意工作目錄依序建置、啟動或驗證桌面參考程式。</summary>
emulate -LR zsh
set -eu
setopt pipefail
cd "${0:A:h:h}"
export CARGO_BUILD_JOBS=1
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/native}"
if [[ -z ${CARGO_HOME:-} && -d target/native-cache/registry ]]; then
    export CARGO_HOME="$PWD/target/native-cache"
fi

# <summary>優先使用系統 GTK4，舊研究工作樹存在時可在建置目錄重建本機套件路徑。</summary>
function configure_bricks_gtk() {
    if command -v pkg-config >/dev/null && pkg-config --exists gtk4; then
        return
    fi
    local bottles="$PWD/research/rust-prototypes/work/bottles"
    local -a bins libs shares pcfiles
    bins=("$bottles"/pkgconf/*/bin(N/))
    libs=("$bottles"/*/*/lib(N/))
    shares=("$bottles"/*/*/share(N/))
    pcfiles=("$bottles"/*/*/lib/pkgconfig/*.pc(N))
    if [[ $OSTYPE != darwin* || $#bins == 0 || $#pcfiles == 0 ]]; then
        print -u2 '缺少 GTK4 開發檔案或 pkg-config，請先安裝後再執行。'
        exit 2
    fi
    local pc="$PWD/target/native-pc" file
    mkdir -p "$pc"
    for file in $pcfiles; do
        sed -E "s|^prefix=.*bottles/|prefix=$bottles/|" "$file" > "$pc/${file:t}"
    done
    export PATH="$bins[1]:$PATH"
    export XDG_DATA_DIRS="${(j.:.)shares}:/opt/homebrew/share:/usr/share${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
    export DYLD_LIBRARY_PATH="${(j.:.)libs}${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}"
    export LIBRARY_PATH="$DYLD_LIBRARY_PATH:/opt/homebrew/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
    export PKG_CONFIG_PATH="$pc:/opt/homebrew/lib/pkgconfig:/opt/homebrew/share/pkgconfig:/opt/homebrew/opt/libffi/lib/pkgconfig:/opt/homebrew/opt/gettext/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
    pkg-config --exists gtk4
}

# <summary>兩個圖形工作區各自鎖版，核心測試另用根工作區。</summary>
function verify_bricks_hosts() {
    local manifest
    for manifest in hosts/Cargo.toml hosts/bricks-tauri/Cargo.toml; do
        cargo fmt --manifest-path "$manifest" --all --check
        cargo clippy --manifest-path "$manifest" --locked --workspace --all-targets -q -- -D warnings
        cargo test --manifest-path "$manifest" --locked --workspace -q -- --test-threads=1
        cargo build --manifest-path "$manifest" --locked --workspace --examples -q
    done
    for manifest in hosts/consumers/{settings,records}/Cargo.toml; do
        cargo fmt --manifest-path "$manifest" --check
        cargo clippy --manifest-path "$manifest" --locked --all-targets -q -- -D warnings
        cargo run --manifest-path "$manifest" --locked -q
    done
    manifest=hosts/consumers/dashboard/Cargo.toml
    cargo fmt --manifest-path "$manifest" --check
    cargo clippy --manifest-path "$manifest" --locked --all-targets -q -- -D warnings
    cargo run --manifest-path "$manifest" --locked -q -- --check
}

# <summary>原生視窗劇本需要桌面工作階段，另行啟動時仍會先跑完編譯和元件測試。</summary>
function verify_bricks_windows() {
    # 系統 Python 啟動時會清除 DYLD_*，只把桌面測試所需的目錄傳給子程序。
    BRICKS_TEST_LIBS="${DYLD_LIBRARY_PATH:-}" python3 hosts/smoke.py "$CARGO_TARGET_DIR/debug/examples"
}

# <summary>在純核心與兩個獨立實驗室重跑驗收，保留各自的建置目錄。</summary>
function verify_bricks_core() {
    unset CARGO_TARGET_DIR
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --offline --locked -q -- -D warnings
    cargo test --workspace --locked --offline -q -- --test-threads=1
    cargo run --locked --offline -q -p bricks-testkit --example component_coverage > target/component-coverage.tsv
    cmp target/component-coverage.tsv hosts/evidence/component-coverage.tsv
    cargo test --release --locked --offline -p bricks-testkit --test zero_gc_proof -- --nocapture --test-threads=1
    cargo run --release --locked --offline -p bricks-testkit --example dispatch_latency
    cargo test --release --locked --offline -p bricks-testkit --test mixed_pressure -- --nocapture --test-threads=1
    local lab
    for lab in combobox-contract-lab visual-contract-lab; do
        cargo test --manifest-path "research/$lab/Cargo.toml" --offline --locked -q -- --test-threads=1
    done
    cargo test --manifest-path research/combobox-contract-lab/Cargo.toml --release --locked --offline --test navigation -- --ignored --test-threads=1
}

# <summary>獨立建置每個元件，接著逐一驗證兩種宿主和三個單一相依的消費端，全程不開視窗。</summary>
function verify_bricks_portable() {
    local host feature manifest=hosts/consumers/portable/Cargo.toml
    python3 -B hosts/verify_features.py --consumers "$@"
    cargo fmt --manifest-path "$manifest" --check
    for host in bricks-egui bricks-iced; do
        for feature in button switch badge checkbox radio_group slider select text_field textarea password combobox otp_input date_picker date_range_picker segmented_control number_stepper range_slider rate; do
            cargo clippy --manifest-path hosts/Cargo.toml --locked -p "$host" --lib --no-default-features --features "$feature" -q -- -D warnings
        done
    done
    for feature in core egui iced core,forms egui,forms iced,forms; do
        cargo clippy --manifest-path "$manifest" --locked --no-default-features --features "$feature" -q -- -D warnings
        cargo run --manifest-path "$manifest" --locked --no-default-features --features "$feature" -q
    done
    # 驗證兩個適配器同時引用時共用同一份規格，避免同名型別版本不相容。
    cargo run --manifest-path "$manifest" --locked --all-features -q
    python3 -B hosts/portable_map.py
}

case ${1:-} in
    display-egui)
        cargo build --manifest-path hosts/Cargo.toml --locked -p rust-ui-bricks --features acceptance --example pair_egui --config 'profile.dev.package.rust-ui-bricks.opt-level=2' -q
        python3 -B hosts/verify_display.py "$CARGO_TARGET_DIR/debug/examples/pair_egui" "${2:-target/egui-readback}"
        ;;
    pairs|display)
        configure_bricks_gtk
        features=acceptance,gtk,iced,gpui
        if [[ $1 == display ]]; then
            features+=,gpui-readback
        fi
        cargo build --manifest-path hosts/Cargo.toml --locked -p rust-ui-bricks --features "$features" --example pair_egui --example pair_gtk --example pair_iced --example pair_gpui -q
        cargo build --manifest-path hosts/bricks-tauri/Cargo.toml --locked --example pair_tauri -q
        if [[ $1 == display ]]; then
            BRICKS_TEST_LIBS="${DYLD_LIBRARY_PATH:-}" python3 -B hosts/verify_display.py --all "$CARGO_TARGET_DIR/debug/examples" "${2:-target/display}"
        else
            BRICKS_TEST_LIBS="${DYLD_LIBRARY_PATH:-}" python3 -B hosts/pairs.py "$CARGO_TARGET_DIR/debug/examples"
        fi
        ;;
    portable-kit)
        python3 -B hosts/portable_kit.py
        ;;
    portable)
        verify_bricks_portable "${@:2}"
        ;;
    web-sync)
        manifest=hosts/bricks-tauri/Cargo.toml
        cargo test --manifest-path "$manifest" --locked --lib -- --test-threads=1
        cargo build --manifest-path "$manifest" --locked --example tauri_settings --example tauri_records --example pair_tauri
        python3 -B hosts/verify_web_sync.py "$CARGO_TARGET_DIR/debug/examples" "${@:2}"
        ;;
    lifecycle)
        python3 -B hosts/verify_integrated.py --lifecycle
        ;;
    scenarios)
        python3 -B hosts/verify_scenarios.py "${@:2}"
        ;;
    core)
        verify_bricks_core
        ;;
    test|check)
        configure_bricks_gtk
        verify_bricks_hosts
        if [[ $1 == check ]]; then
            verify_bricks_windows
        fi
        ;;
    appearance)
        cargo run --manifest-path hosts/Cargo.toml --locked -p rust-ui-bricks --features catalog --example appearance_review -q -- "${@:2}"
        ;;
    scenes)
        cargo run --manifest-path hosts/Cargo.toml --locked -p rust-ui-bricks --example scene_previews -q -- "${@:2}"
        ;;
    ""|app|home|bento|settings|records|remote|workspace|board|surfaces|preferences|dates|catalog|dashboard|templates|studio|vector|quick-start|bento-start)
        page=${1:-app}
        if (( $# > 0 )); then
            shift
        fi
        example=egui_bento
        if [[ $page == catalog && ( ${1:-} == --new || ${1:-} == --check || ${1:-} == --export || ${1:-} == --search-previews ) ]]; then
            example=catalog
        elif [[ $page == dashboard && ${1:-} == --check ]]; then
            cargo run --manifest-path hosts/consumers/dashboard/Cargo.toml --locked -q -- "$@"
            exit
        elif [[ $page == quick-start || $page == bento-start ]]; then
            example=${page/-/_}
        elif [[ ${1:-} == --capture && $page != bento && $page != app && $page != home ]]; then
            set -- --capture-page "${3:-$page}" "$2"
        elif (( $# == 0 )) && [[ $page != app ]]; then
            set -- --page "$page"
        fi
        cargo run --manifest-path hosts/Cargo.toml --locked -p rust-ui-bricks --features catalog --example "$example" -q -- "$@"
        ;;
    kit)
        python3 -B hosts/kit.py
        ;;
    verify-svg)
        python3 -B hosts/verify_vectors.py "${@:2}"
        ;;
    mac-kit|mac-preview)
        cargo build --manifest-path hosts/Cargo.toml --locked -p rust-ui-bricks --features catalog --example egui_bento -q
        python3 -B hosts/mac_preview.py "$CARGO_TARGET_DIR/debug/examples"
        ;;
    package)
        python3 hosts/package.py
        ;;
    latency)
        configure_bricks_gtk
        out="$CARGO_TARGET_DIR/gtk4-latency"
        cargo run --locked --manifest-path hosts/Cargo.toml -p bricks-gtk4 --example gtk4_latency --quiet -- "$out"
        python3 hosts/verify_latency.py "$out"
        ;;
    windows)
        configure_bricks_gtk
        mkdir -p "$CARGO_TARGET_DIR"
        cargo run --locked --manifest-path hosts/Cargo.toml -p bricks-gtk4 --example gtk4_windows --quiet > "$CARGO_TARGET_DIR/gtk4-windows.csv"
        python3 hosts/verify_windows.py "$CARGO_TARGET_DIR/gtk4-windows.csv"
        ;;
    relm4)
        configure_bricks_gtk
        cargo run --locked --manifest-path hosts/Cargo.toml -p bricks-gtk4 --example relm4_scope
        ;;
    egui|gtk4|iced|gpui|tauri)
        if [[ $# != 2 || ( $2 != settings && $2 != records ) ]]; then
            print -u2 '請選擇 settings 或 records'
            exit 2
        fi
        manifest=hosts/Cargo.toml
        if [[ $1 == gtk4 ]]; then
            configure_bricks_gtk
        elif [[ $1 == tauri ]]; then
            manifest=hosts/bricks-tauri/Cargo.toml
        fi
        cargo run --locked --manifest-path "$manifest" -p "bricks-$1" --example "${1}_${2}"
        ;;
    *)
        print -u2 '用法  hosts/run.zsh {egui|gtk4|iced|gpui|tauri} {settings|records} 或 hosts/run.zsh {app|pairs|display|display-egui|quick-start|bento-start|home|bento|settings|records|remote|scenes|appearance|workspace|board|surfaces|preferences|dates|catalog|dashboard|vector|kit|relm4|core|lifecycle|web-sync|portable|portable-kit|test|check|windows|latency|package|mac-kit|mac-preview|verify-svg}'
        exit 2
        ;;
esac
