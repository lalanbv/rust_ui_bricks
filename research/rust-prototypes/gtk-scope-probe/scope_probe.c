#include <gtk/gtk.h>

typedef struct {
    GtkWidget *child;
    GtkWidget *popup;
    guint notifications;
    guint mixed_versions;
} TagObservation;

typedef struct {
    GtkWidget *button;
    const GdkRGBA *expected;
    const char *name;
    guint samples;
} FrameObservation;

typedef struct {
    GtkWidget *child;
    GtkWidget *popup;
    guint published_revision;
    guint first_popup_revision;
    guint popup_notifications;
    gboolean defer_reentrant;
    gboolean requested;
    gboolean pending;
} PublicationObservation;

/// <summary>在事件迴圈中等待真實視窗或彈層掛載，逾時立即結束探測。</summary>
static void wait_mapped(GtkWidget *widget, const char *name)
{
    const gint64 deadline = g_get_monotonic_time() + 5 * G_TIME_SPAN_SECOND;
    while (!gtk_widget_get_mapped(widget) && g_get_monotonic_time() < deadline) {
        g_main_context_iteration(NULL, FALSE);
        g_usleep(1000);
    }
    if (!gtk_widget_get_mapped(widget)) {
        g_error("%s did not map within five seconds", name);
    }
}

/// <summary>比對 GTK 解析出的前景色，最多允許四捨五入到一個色階的差異。</summary>
static void expect_color(GtkWidget *widget, const GdkRGBA *expected, const char *name)
{
    GdkRGBA actual;
    gtk_widget_get_color(widget, &actual);
    const float tolerance = 1.0f / 255.0f;
    if (ABS(actual.red - expected->red) > tolerance ||
        ABS(actual.green - expected->green) > tolerance ||
        ABS(actual.blue - expected->blue) > tolerance ||
        ABS(actual.alpha - expected->alpha) > tolerance) {
        char *observed = gdk_rgba_to_string(&actual);
        char *wanted = gdk_rgba_to_string(expected);
        g_error("%s: expected %s, got %s", name, wanted, observed);
    }
}

/// <summary>檢查同步通知是否能讀到兩個控制項不同版的標記。</summary>
static void observe_tags(GObject *widget, GParamSpec *property, gpointer data)
{
    (void)widget;
    (void)property;
    TagObservation *observation = data;
    observation->notifications += 1;
    if (gtk_widget_has_css_class(observation->child, "bricks-child-v2") !=
        gtk_widget_has_css_class(observation->popup, "bricks-child-v2")) {
        observation->mixed_versions += 1;
    }
}

/// <summary>在單次屬性寫入中更換投影標記，保留應用目前持有的樣式類別。</summary>
static void replace_projection_tag(GtkWidget *widget, const char *previous, const char *next)
{
    char **classes = gtk_widget_get_css_classes(widget);
    const guint count = g_strv_length(classes);
    const char **replacement = g_new0(const char *, count + 1);
    gboolean replaced = FALSE;
    g_assert_false(gtk_widget_has_css_class(widget, next));

    // 提交時才讀取類別，讓候選準備後新增的類別一起保留。
    for (guint index = 0; index < count; index++) {
        replacement[index] = classes[index];
        if (g_str_equal(classes[index], previous)) {
            replacement[index] = next;
            replaced = TRUE;
        }
    }
    g_assert_true(replaced);
    gtk_widget_set_css_classes(widget, replacement);
    g_free(replacement);
    g_strfreev(classes);
}

/// <summary>以兩個已準備的樣式投影模擬三次視窗發布。</summary>
static void publish_revision(PublicationObservation *observation, guint revision)
{
    g_assert_cmpuint(revision, ==, observation->published_revision + 1);
    const gboolean uses_v2 = revision == 2;
    const char *previous = uses_v2 ? "bricks-child-v1" : "bricks-child-v2";
    const char *next = uses_v2 ? "bricks-child-v2" : "bricks-child-v1";
    g_object_freeze_notify(G_OBJECT(observation->child));
    g_object_freeze_notify(G_OBJECT(observation->popup));
    replace_projection_tag(observation->child, previous, next);
    replace_projection_tag(observation->popup, previous, next);
    // 回復樣式可重用原投影，發布版次仍前進。
    observation->published_revision = revision;
    g_object_thaw_notify(G_OBJECT(observation->child));
    g_object_thaw_notify(G_OBJECT(observation->popup));
}

/// <summary>第一個子控件回呼驗證發布記錄，並提出下一次換膚。</summary>
static void request_from_notification(GObject *widget, GParamSpec *property, gpointer data)
{
    (void)widget;
    (void)property;
    PublicationObservation *observation = data;
    if (observation->requested) {
        return;
    }
    g_assert_cmpuint(observation->published_revision, ==, 2);
    g_assert_true(gtk_widget_has_css_class(observation->child, "bricks-child-v2"));
    g_assert_true(gtk_widget_has_css_class(observation->popup, "bricks-child-v2"));
    observation->requested = TRUE;
    if (observation->defer_reentrant) {
        observation->pending = TRUE;
        return;
    }
    publish_revision(observation, 3);
}

/// <summary>記錄彈層第一次收到通知時能看到哪個已發布版次。</summary>
static void observe_popup_publication(GObject *widget, GParamSpec *property, gpointer data)
{
    (void)widget;
    (void)property;
    PublicationObservation *observation = data;
    const gboolean uses_v2 = observation->published_revision == 2;
    g_assert_cmpint(gtk_widget_has_css_class(observation->child, "bricks-child-v2"), ==, uses_v2);
    g_assert_cmpint(gtk_widget_has_css_class(observation->popup, "bricks-child-v2"), ==, uses_v2);
    observation->popup_notifications += 1;
    if (observation->first_popup_revision == 0) {
        observation->first_popup_revision = observation->published_revision;
    }
}

/// <summary>對照立即重入、批次後重入以及應用額外暫停通知的情況。</summary>
static void expect_publication_order(GtkWidget *child, GtkWidget *popup,
                                     gboolean defer_reentrant, gboolean app_freezes_popup)
{
    PublicationObservation observation = {
        .child = child, .popup = popup, .published_revision = 1,
        .defer_reentrant = defer_reentrant,
    };
    const gulong child_handler = g_signal_connect(
        child, "notify::css-classes", G_CALLBACK(request_from_notification), &observation);
    const gulong popup_handler = g_signal_connect(
        popup, "notify::css-classes", G_CALLBACK(observe_popup_publication), &observation);
    if (app_freezes_popup) {
        // 應用在適配器外巢狀暫停同一物件的屬性通知。
        g_object_freeze_notify(G_OBJECT(popup));
    }
    publish_revision(&observation, 2);
    g_assert_true(observation.requested);
    if (defer_reentrant) {
        g_assert_true(observation.pending);
        g_assert_cmpuint(observation.published_revision, ==, 2);
        g_assert_cmpuint(observation.first_popup_revision, ==, app_freezes_popup ? 0 : 2);
        publish_revision(&observation, 3);
        if (app_freezes_popup) {
            g_assert_cmpuint(observation.popup_notifications, ==, 0);
            // 同一屬性的兩次通知只派送一次，回呼讀到目前的第 3 版。
            g_object_thaw_notify(G_OBJECT(popup));
            g_assert_cmpuint(observation.popup_notifications, ==, 1);
            g_assert_cmpuint(observation.first_popup_revision, ==, 3);
        }
    } else {
        g_assert_cmpuint(observation.first_popup_revision, ==, 3);
    }
    g_assert_cmpuint(observation.published_revision, ==, 3);
    g_signal_handler_disconnect(child, child_handler);
    g_signal_handler_disconnect(popup, popup_handler);
    g_print("PASS publication callback ordering: next request=%s app freeze=%s "
            "first popup revision=%u popup notifications=%u\n",
            defer_reentrant ? "deferred" : "immediate", app_freezes_popup ? "yes" : "no",
            observation.first_popup_revision, observation.popup_notifications);
}

/// <summary>在 GDK 幀處理結束時讀取計算色，核對宿主是否仍保有期望樣式。</summary>
static void observe_frame(GdkFrameClock *clock, gpointer data)
{
    (void)clock;
    FrameObservation *observation = data;
    expect_color(observation->button, observation->expected, observation->name);
    observation->samples += 1;
}

/// <summary>在視窗與彈層對應的幀時鐘上各取至少兩次計算色樣本。</summary>
static void expect_frame_colors(GtkWidget *child, GtkWidget *popup, const GdkRGBA *expected)
{
    FrameObservation window_sample = { child, expected, "window frame color", 0 };
    FrameObservation popup_sample = { popup, expected, "popover frame color", 0 };
    GdkFrameClock *window_clock = gtk_widget_get_frame_clock(child);
    GdkFrameClock *popup_clock = gtk_widget_get_frame_clock(popup);
    g_assert_nonnull(window_clock);
    g_assert_nonnull(popup_clock);
    const gulong window_handler = g_signal_connect(
        window_clock, "after-paint", G_CALLBACK(observe_frame), &window_sample);
    const gulong popup_handler = g_signal_connect(
        popup_clock, "after-paint", G_CALLBACK(observe_frame), &popup_sample);
    const gint64 deadline = g_get_monotonic_time() + 5 * G_TIME_SPAN_SECOND;
    gtk_widget_queue_draw(child);
    gtk_widget_queue_draw(popup);
    while ((window_sample.samples < 2 || popup_sample.samples < 2) &&
           g_get_monotonic_time() < deadline) {
        const guint window_before = window_sample.samples;
        const guint popup_before = popup_sample.samples;
        g_main_context_iteration(NULL, FALSE);
        if (window_sample.samples == 1 && window_before == 0) {
            gtk_widget_queue_draw(child);
        }
        if (popup_sample.samples == 1 && popup_before == 0) {
            gtk_widget_queue_draw(popup);
        }
        g_usleep(1000);
    }
    g_signal_handler_disconnect(window_clock, window_handler);
    g_signal_handler_disconnect(popup_clock, popup_handler);
    g_assert_cmpuint(window_sample.samples, >=, 2);
    g_assert_cmpuint(popup_sample.samples, >=, 2);
    g_print("PASS frame-clock samples: window=%u popover=%u clocks=%s\n",
            window_sample.samples, popup_sample.samples,
            window_clock == popup_clock ? "shared" : "distinct");
}

/// <summary>記錄由 GTK 通知的語法錯誤，讓呼叫端能決定是否註冊候選樣式。</summary>
static void record_css_error(GtkCssProvider *provider, GtkCssSection *section,
                             const GError *error, gpointer data)
{
    (void)provider;
    (void)section;
    guint *count = data;
    *count += 1;
    g_print("CSS diagnostic: %s\n", error->message);
}

/// <summary>把測試用提供器裝到顯示裝置，樣式匹配由 GTK 自身執行。</summary>
static void add_provider(GdkDisplay *display, GtkCssProvider *provider)
{
    gtk_style_context_add_provider_for_display(
        display, GTK_STYLE_PROVIDER(provider), GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
}

/// <summary>撤下已註冊的提供器，保留呼叫端的參照以便反向重跑。</summary>
static void remove_provider(GdkDisplay *display, GtkCssProvider *provider)
{
    gtk_style_context_remove_provider_for_display(display, GTK_STYLE_PROVIDER(provider));
}

/// <summary>跑巢狀品牌、跨掛載彈層、候選樣式與提供器清理的回歸劇本。</summary>
int main(void)
{
    if (!gtk_init_check()) {
        g_printerr("GTK display unavailable\n");
        return 1;
    }
    g_print("GTK %u.%u.%u, display=%s\n", gtk_get_major_version(),
            gtk_get_minor_version(), gtk_get_micro_version(),
            G_OBJECT_TYPE_NAME(gdk_display_get_default()));

    GtkWidget *window_a = gtk_window_new();
    GtkWidget *window_b = gtk_window_new();
    gtk_window_set_title(GTK_WINDOW(window_a), "Rust UI Bricks — A");
    gtk_window_set_title(GTK_WINDOW(window_b), "Rust UI Bricks — B");
    gtk_window_set_default_size(GTK_WINDOW(window_a), 390, 220);
    gtk_window_set_default_size(GTK_WINDOW(window_b), 280, 100);

    GtkWidget *window_content = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    GtkWidget *parent_scope = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    GtkWidget *child_scope = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    GtkWidget *parent = gtk_button_new_with_label("Parent brand");
    GtkWidget *child = gtk_button_new_with_label("Child brand");
    GtkWidget *foreign = gtk_button_new_with_label("Unmanaged control");
    GtkWidget *managed_label = gtk_label_new("Managed label");
    GtkWidget *foreign_label = gtk_label_new("Unmanaged label");
    GtkWidget *other = gtk_button_new_with_label("Window B shares child projection");
    GtkWidget *menu = gtk_menu_button_new();
    GtkWidget *popover = gtk_popover_new();
    GtkWidget *popup_button = gtk_button_new_with_label("Child source, separate container");
    gtk_window_set_child(GTK_WINDOW(window_a), window_content);
    gtk_window_set_child(GTK_WINDOW(window_b), other);
    gtk_box_append(GTK_BOX(window_content), parent_scope);
    gtk_box_append(GTK_BOX(parent_scope), parent);
    gtk_box_append(GTK_BOX(parent_scope), child_scope);
    gtk_box_append(GTK_BOX(child_scope), child);
    gtk_box_append(GTK_BOX(child_scope), foreign);
    gtk_box_append(GTK_BOX(child_scope), managed_label);
    gtk_box_append(GTK_BOX(child_scope), foreign_label);
    // 彈層的宿主掛在作用域樹外，僅部位標記將子品牌帶入彈層。
    gtk_box_append(GTK_BOX(window_content), menu);
    gtk_menu_button_set_label(GTK_MENU_BUTTON(menu), "Open child popover");
    gtk_popover_set_autohide(GTK_POPOVER(popover), FALSE);
    gtk_popover_set_child(GTK_POPOVER(popover), popup_button);
    gtk_menu_button_set_popover(GTK_MENU_BUTTON(menu), popover);

    gtk_widget_add_css_class(parent_scope, "bricks-legacy-parent");
    gtk_widget_add_css_class(child_scope, "bricks-managed-container");
    gtk_widget_add_css_class(managed_label, "bricks-managed-label");
    gtk_widget_add_css_class(parent, "bricks-parent-v1");
    const char *v1_classes[] = { "bricks-child-v1", "app-owned-class", NULL };
    const char *v2_classes[] = { "bricks-child-v2", "app-owned-class", NULL };
    gtk_widget_set_css_classes(child, v1_classes);
    gtk_widget_add_css_class(other, "bricks-child-v1");
    gtk_widget_set_css_classes(popup_button, v1_classes);
    gtk_window_present(GTK_WINDOW(window_b));
    gtk_window_present(GTK_WINDOW(window_a));
    wait_mapped(window_b, "window B");
    wait_mapped(window_a, "window A");
    gtk_menu_button_popup(GTK_MENU_BUTTON(menu));
    wait_mapped(popover, "child popover");
    wait_mapped(popup_button, "popover button");
    GdkDisplay *display = gtk_widget_get_display(window_a);
    g_assert(gtk_widget_get_display(window_b) == display);
    g_assert(!gtk_widget_is_ancestor(popup_button, parent_scope));
    GdkRGBA host_color;
    const GdkRGBA blue = { 0, 0, 1, 1 };
    const GdkRGBA red = { 1, 0, 0, 1 };
    const GdkRGBA green = { 0, 1, 0, 1 };
    const GdkRGBA magenta = { 1, 0, 1, 1 };
    GdkRGBA label_baseline;
    gtk_widget_get_color(foreign, &host_color);
    gtk_widget_get_color(foreign_label, &label_baseline);

    guint errors = 0;
    GtkCssProvider *legacy = gtk_css_provider_new();
    GtkCssProvider *container = gtk_css_provider_new();
    GtkCssProvider *label_part = gtk_css_provider_new();
    GtkCssProvider *parent_v1 = gtk_css_provider_new();
    GtkCssProvider *child_v1 = gtk_css_provider_new();
    GtkCssProvider *child_v2 = gtk_css_provider_new();
    GtkCssProvider *invalid = gtk_css_provider_new();
    GtkCssProvider *providers[] = {
        legacy, container, label_part, parent_v1, child_v1, child_v2, invalid,
    };
    for (guint index = 0; index < G_N_ELEMENTS(providers); index++) {
        g_signal_connect(providers[index], "parsing-error", G_CALLBACK(record_css_error), &errors);
    }
    gtk_css_provider_load_from_string(legacy,
        ".bricks-legacy-parent button { color: blue; transition: none; }");
    gtk_css_provider_load_from_string(container,
        "box.bricks-managed-container { color: #ff00ff; transition: none; }");
    gtk_css_provider_load_from_string(label_part,
        "box.bricks-managed-container > label.bricks-managed-label "
        "{ color: #ff00ff; transition: none; }");
    gtk_css_provider_load_from_string(parent_v1,
        "button.bricks-parent-v1 { color: blue; transition: none; }");
    gtk_css_provider_load_from_string(child_v1,
        "button.bricks-child-v1 { color: red; transition: none; }");
    gtk_css_provider_load_from_string(child_v2,
        "button.bricks-child-v2 { color: #00ff00; transition: none; }");
    g_assert_cmpuint(errors, ==, 0);

    add_provider(display, legacy);
    expect_color(child, &blue, "legacy paints child scope");
    expect_color(foreign, &blue, "legacy paints unmanaged button");
    remove_provider(display, legacy);
    g_print("PASS ancestor selector leaks into nested and unmanaged buttons\n");

    // 選擇器只命中容器本身，可繼承的文字色仍會到達未標記的子節點。
    g_assert(magenta.red != label_baseline.red || magenta.green != label_baseline.green ||
             magenta.blue != label_baseline.blue);
    add_provider(display, container);
    expect_color(child_scope, &magenta, "tagged container");
    expect_color(foreign_label, &magenta, "unmanaged label inherits container color");
    remove_provider(display, container);
    expect_color(foreign_label, &label_baseline, "unmanaged label restores host baseline");
    g_print("PASS container-only rule leaks inheritable color into an unmanaged label\n");

    // 將相同文字色限定到具名標籤部位，在同一容器檢查旁邊的原生控制項。
    add_provider(display, label_part);
    expect_color(managed_label, &magenta, "managed label matches its part rule");
    expect_color(foreign_label, &label_baseline, "sibling label keeps host baseline");
    expect_color(foreign, &host_color, "unmanaged button keeps host baseline");
    remove_provider(display, label_part);
    g_print("PASS explicitly tagged label part preserves unmanaged siblings\n");

    // 交換同優先度提供器的註冊順序，確認每個按鈕只命中來源投影。
    for (guint order = 0; order < 2; order++) {
        GtkCssProvider *first = order == 0 ? parent_v1 : child_v1;
        GtkCssProvider *second = order == 0 ? child_v1 : parent_v1;
        add_provider(display, first);
        add_provider(display, second);
        expect_color(parent, &blue, "parent projection");
        expect_color(child, &red, "child projection");
        expect_color(foreign, &host_color, "unmanaged control");
        expect_color(foreign_label, &label_baseline, "unmanaged label");
        expect_color(other, &red, "independent window");
        expect_color(popup_button, &red, "source theme in visible popover");
        remove_provider(display, second);
        remove_provider(display, first);
    }
    g_print("PASS tagged controls, unmanaged baseline, peer window and mapped popover in both orders\n");

    add_provider(display, parent_v1);
    add_provider(display, child_v1);
    add_provider(display, child_v2);
    expect_color(child, &red, "staging leaves the child on v1");
    expect_color(popup_button, &red, "staging leaves the popover on v1");
    g_print("PASS prepared provider stays inactive until the publishing widgets change tags\n");

    TagObservation tags = { child, popup_button, 0, 0 };
    const gulong child_handler = g_signal_connect(
        child, "notify::css-classes", G_CALLBACK(observe_tags), &tags);
    const gulong popup_handler = g_signal_connect(
        popup_button, "notify::css-classes", G_CALLBACK(observe_tags), &tags);
    // 不讓事件迴圈輪轉，仍可從同步通知觀察到逐個控制項切換的中間狀態。
    gtk_widget_set_css_classes(child, v2_classes);
    gtk_widget_set_css_classes(popup_button, v2_classes);
    g_assert_cmpuint(tags.notifications, ==, 2);
    g_assert_cmpuint(tags.mixed_versions, ==, 1);
    g_print("PASS unbatched CSS-class notifications expose a mixed revision\n");

    gtk_widget_set_css_classes(child, v1_classes);
    gtk_widget_set_css_classes(popup_button, v1_classes);
    // 候選已註冊後，模擬應用在兩個目標加入各自的樣式類別。
    gtk_widget_add_css_class(child, "app-late-child-class");
    gtk_widget_add_css_class(popup_button, "app-late-popup-class");
    tags.notifications = 0;
    tags.mixed_versions = 0;
    // 先更新全部目標，再解除各自的屬性通知暫停；僅檢查此屬性通知。
    g_object_freeze_notify(G_OBJECT(child));
    g_object_freeze_notify(G_OBJECT(popup_button));
    replace_projection_tag(child, "bricks-child-v1", "bricks-child-v2");
    replace_projection_tag(popup_button, "bricks-child-v1", "bricks-child-v2");
    g_object_thaw_notify(G_OBJECT(child));
    g_object_thaw_notify(G_OBJECT(popup_button));
    g_assert_cmpuint(tags.notifications, ==, 2);
    g_assert_cmpuint(tags.mixed_versions, ==, 0);
    g_print("PASS deferred CSS-class notifications observe both tags on the same revision\n");
    g_signal_handler_disconnect(child, child_handler);
    g_signal_handler_disconnect(popup_button, popup_handler);

    g_assert(gtk_widget_get_mapped(popup_button));
    g_assert(gtk_widget_has_css_class(child, "app-owned-class"));
    g_assert(gtk_widget_has_css_class(popup_button, "app-owned-class"));
    g_assert(gtk_widget_has_css_class(child, "app-late-child-class"));
    g_assert(gtk_widget_has_css_class(popup_button, "app-late-popup-class"));
    g_assert_false(gtk_widget_has_css_class(child, "bricks-child-v1"));
    g_assert_false(gtk_widget_has_css_class(popup_button, "bricks-child-v1"));
    g_print("PASS tag replacement preserves app classes added after provider preparation\n");
    expect_color(parent, &blue, "parent after child update");
    expect_color(child, &green, "child has switched to v2");
    expect_color(popup_button, &green, "open popover has switched to v2");
    expect_color(other, &red, "peer window still using v1");
    expect_color(foreign, &host_color, "unmanaged after update");
    expect_frame_colors(child, popup_button, &green);

    // 故意讓合法宣告與錯誤並存。GTK 可能保留部分 CSS，先擋下這份候選。
    gtk_css_provider_load_from_string(invalid,
        "button.bricks-child-v2 { color: red; bricks-invalid-property: 1; }");
    g_assert_cmpuint(errors, ==, 1);
    expect_color(child, &green, "invalid candidate leaves child on v2");
    expect_color(popup_button, &green, "invalid candidate leaves popover on v2");
    g_print("PASS detected invalid candidate without registering it\n");

    // 反證候選確實會影響畫面。暫以更高優先度掛上，避開同優先度順序的干擾。
    gtk_style_context_add_provider_for_display(display, GTK_STYLE_PROVIDER(invalid),
        GTK_STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    expect_color(child, &red, "invalid provider retains its valid declaration");
    expect_color(popup_button, &red, "partially parsed rule reaches the popover");
    remove_provider(display, invalid);
    expect_color(child, &green, "removing the negative control restores v2");
    g_print("PASS negative control: registering invalid CSS applies its valid declaration\n");

    replace_projection_tag(child, "bricks-child-v2", "bricks-child-v1");
    replace_projection_tag(popup_button, "bricks-child-v2", "bricks-child-v1");
    expect_publication_order(child, popup_button, FALSE, FALSE);
    expect_publication_order(child, popup_button, TRUE, FALSE);
    expect_publication_order(child, popup_button, TRUE, TRUE);
    expect_color(child, &red, "revision 3 reuses the original child projection");
    expect_color(popup_button, &red, "revision 3 reuses the original popover projection");
    expect_color(other, &red, "window B keeps the shared projection");

    gtk_menu_button_popdown(GTK_MENU_BUTTON(menu));
    gtk_window_destroy(GTK_WINDOW(window_a));
    remove_provider(display, child_v2);
    remove_provider(display, parent_v1);
    expect_color(other, &red, "peer retains the old projection after window A closes");
    gtk_window_destroy(GTK_WINDOW(window_b));
    remove_provider(display, child_v1);
    for (guint index = 0; index < G_N_ELEMENTS(providers); index++) {
        g_object_unref(providers[index]);
    }
    g_print("PASS window A cleanup leaves the shared v1 provider for window B\n");
    return 0;
}
