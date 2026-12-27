// SPDX-License-Identifier: GPL-3.0-or-later
// Loaded into GTK programs together with libgtk-nocsd.so by mesmer-gtk's launcher. Three small things:
// 1. As soon as the program is connected to the display, both libraries leave LD_PRELOAD, so nothing it starts later
//    (a game from a launcher, a shell from a terminal) has them.
// 2. GTK 3 cannot ask the compositor for glass behind its windows and menus as GTK 4 can with `backdrop-filter`. This asks for
//    it (ext-background-effect-v1). It shows where the theme paints see-through colours, and nowhere else.
// 3. GTK reads the user's gtk.css once. This loads what COSMIC writes there again when it changes, so programs that are open
//    follow the theme and the switch between dark and light. The see-through colours for GTK 3 are only loaded here
//    (cosmic/dark-gtk3.css): without this library nobody would ask for the glass behind them.
// GTK is not linked: a program without GTK only gets the first part.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <gtk/gtk.h>
#include <gdk/gdkwayland.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <wayland-client.h>
#include "ext-background-effect-v1-client-protocol.h"

// Not RTLD_NEXT: libgtk-nocsd.so stands in for dlsym too, and "next" would then be counted from there and end up here again.
static void *from(const char *library, const char *name) {
    void *handle = dlopen(library, RTLD_LAZY | RTLD_NOLOAD);
    return handle ? dlsym(handle, name) : NULL;
}

static void leave_environment(void) {
    const char *all = getenv("LD_PRELOAD");
    if (!all) return;
    char *copy = strdup(all), *kept = calloc(1, strlen(all) + 2), *rest = copy;
    for (char *one; copy && kept && (one = strsep(&rest, ": "));) {
        if (!*one || strstr(one, "libmesmer-gtk.so") || strstr(one, "libgtk-nocsd.so")) continue;
        if (*kept) strcat(kept, ":");
        strcat(kept, one);
    }
    if (kept && *kept) setenv("LD_PRELOAD", kept, 1); else unsetenv("LD_PRELOAD");
    free(copy);
    free(kept);
}

// GTK 3 as the program has it.
#define G(name) static __typeof__(name) *p_##name
G(gtk_widget_get_type); G(gtk_widget_get_window); G(gtk_window_get_type); G(gtk_window_list_toplevels);
G(gtk_widget_get_mapped); G(gdk_window_get_width); G(gdk_window_get_height); G(gdk_wayland_window_get_wl_surface);
G(gdk_display_get_default); G(gdk_wayland_display_get_type); G(gdk_wayland_display_get_wl_display); G(gdk_wayland_display_get_wl_compositor);
G(gtk_widget_queue_draw); G(gdk_wayland_window_get_type); G(gtk_bin_get_child); G(gtk_widget_get_style_context); G(gtk_style_context_get);

static struct ext_background_effect_manager_v1 *manager;
static GQuark q_effect, q_shadow, q_size;

static void on_global(void *data, struct wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
    (void) data; (void) version;
    if (!manager && !strcmp(interface, ext_background_effect_manager_v1_interface.name))
        manager = wl_registry_bind(registry, name, &ext_background_effect_manager_v1_interface, 1);
}
static void on_global_remove(void *data, struct wl_registry *registry, uint32_t name) { (void) data; (void) registry; (void) name; }
static const struct wl_registry_listener registry_listener = {on_global, on_global_remove};
static void on_capabilities(void *data, struct ext_background_effect_manager_v1 *m, uint32_t flags) { (void) data; (void) m; (void) flags; }
static const struct ext_background_effect_manager_v1_listener manager_listener = {on_capabilities};

static void drop_effect(gpointer effect) { ext_background_effect_surface_v1_destroy(effect); }

// The radius the theme gives the menu in this window.
static int corner(GtkWidget *window) {
    GtkWidget *menu = p_gtk_bin_get_child((GtkBin *) window);
    int radius = 0;
    if (menu) p_gtk_style_context_get(p_gtk_widget_get_style_context(menu), GTK_STATE_FLAG_NORMAL, "border-radius", &radius, NULL);
    return radius;
}

// The part of the surface inside the shadow that GTK draws itself (menus) gets the effect.
static void put_effect(GtkWidget *widget) {
    GdkWindow *window = p_gtk_widget_get_window(widget);
    if (!manager || !window || !G_TYPE_CHECK_INSTANCE_TYPE(window, p_gdk_wayland_window_get_type())) return;
    struct wl_surface *surface = p_gdk_wayland_window_get_wl_surface(window);
    if (!surface) return;
    struct ext_background_effect_surface_v1 *effect = g_object_get_qdata(G_OBJECT(window), q_effect);
    // a menu gets a new wl_surface each time it is shown
    static GQuark q_surface;
    if (!q_surface) q_surface = g_quark_from_static_string("mesmer-gtk-surface");
    if (effect && g_object_get_qdata(G_OBJECT(window), q_surface) != surface) effect = NULL;
    const short *shadow = g_object_get_qdata(G_OBJECT(window), q_shadow);
    int left = shadow ? shadow[0] : 0, right = shadow ? shadow[1] : 0, top = shadow ? shadow[2] : 0, bottom = shadow ? shadow[3] : 0;
    int w = p_gdk_window_get_width(window) - left - right, h = p_gdk_window_get_height(window) - top - bottom;
    int size[4] = {left, top, w, h}, *old = g_object_get_qdata(G_OBJECT(window), q_size);
    if (w <= 0 || h <= 0 || (effect && old && !memcmp(size, old, sizeof size))) return;
    if (!effect) {
        effect = ext_background_effect_manager_v1_get_background_effect(manager, surface);
        g_object_set_qdata(G_OBJECT(window), q_surface, surface);
        g_object_set_qdata_full(G_OBJECT(window), q_effect, effect, drop_effect);
    }
    g_object_set_qdata_full(G_OBJECT(window), q_size, g_memdup2(size, sizeof size), g_free);
    struct wl_region *region = wl_compositor_create_region(p_gdk_wayland_display_get_wl_compositor(p_gdk_display_get_default()));
    // round corners as rows, like GTK 4 does it; a window with a title bar gets its corners from the compositor
    int radius = shadow ? corner(widget) : 0, cut = 0;
    if (radius > MIN(w, h) / 2) radius = MIN(w, h) / 2;
    for (; cut < radius; cut++) {
        double up = radius - cut - 0.5;
        int in = (int) (radius - sqrt(radius * (double) radius - up * up) + 0.5);
        if (!in) break;
        wl_region_add(region, left + in, top + cut, w - 2 * in, 1);
        wl_region_add(region, left + in, top + h - 1 - cut, w - 2 * in, 1);
    }
    wl_region_add(region, left, top + cut, w, h - 2 * cut);
    ext_background_effect_surface_v1_set_blur_region(effect, region);
    wl_region_destroy(region);
    p_gtk_widget_queue_draw(widget); // it counts from the next picture on
}

static gboolean on_change(GSignalInvocationHint *hint, guint n, const GValue *values, gpointer data) {
    (void) hint; (void) n; (void) data;
    GObject *widget = g_value_get_object(&values[0]);
    if (widget && G_TYPE_CHECK_INSTANCE_TYPE(widget, p_gtk_window_get_type()) && p_gtk_widget_get_mapped((GtkWidget *) widget))
        put_effect((GtkWidget *) widget);
    return TRUE;
}

static gboolean set_up(gpointer data) {
    (void) data;
    GdkDisplay *display = p_gdk_display_get_default();
    if (!display || !G_TYPE_CHECK_INSTANCE_TYPE(display, p_gdk_wayland_display_get_type())) return G_SOURCE_REMOVE;
    struct wl_display *wl = p_gdk_wayland_display_get_wl_display(display);
    struct wl_event_queue *queue = wl_display_create_queue(wl);
    struct wl_display *wrapped = wl_proxy_create_wrapper(wl);
    wl_proxy_set_queue((struct wl_proxy *) wrapped, queue);
    struct wl_registry *registry = wl_display_get_registry(wrapped);
    wl_proxy_wrapper_destroy(wrapped);
    wl_registry_add_listener(registry, &registry_listener, NULL);
    wl_display_roundtrip_queue(wl, queue);
    wl_registry_destroy(registry);
    if (manager) {
        ext_background_effect_manager_v1_add_listener(manager, &manager_listener, NULL);
        wl_display_roundtrip_queue(wl, queue);
        wl_proxy_set_queue((struct wl_proxy *) manager, NULL);
    }
    wl_event_queue_destroy(queue);
    if (!manager) return G_SOURCE_REMOVE;
    q_effect = g_quark_from_static_string("mesmer-gtk-effect");
    q_size = g_quark_from_static_string("mesmer-gtk-size");
    GType type = p_gtk_widget_get_type();
    gpointer class = g_type_class_ref(type);
    g_signal_add_emission_hook(g_signal_lookup("map", type), 0, on_change, NULL, NULL);
    g_signal_add_emission_hook(g_signal_lookup("size-allocate", type), 0, on_change, NULL, NULL);
    g_type_class_unref(class);
    GList *windows = p_gtk_window_list_toplevels();
    for (GList *l = windows; l; l = l->next)
        if (p_gtk_widget_get_mapped(l->data)) put_effect(l->data);
    g_list_free(windows);
    return G_SOURCE_REMOVE;
}

// --- the stylesheet ---
static gpointer provider; // a GtkCssProvider of either GTK
static int gtk_version;
static void (*p_load)(gpointer, const char *, GError **);

static char *stylesheet(void) {
    char *link = g_strdup_printf("%s/gtk-%d.0/gtk.css", g_get_user_config_dir(), gtk_version);
    char *cosmic = g_build_filename(g_get_user_config_dir(), "gtk-4.0", "cosmic", NULL);
    char *real = realpath(link, NULL), *ours = realpath(cosmic, NULL), *sheet = NULL;
    if (real && ours && g_str_has_prefix(real, ours) && g_str_has_suffix(real, ".css")) {
        if (gtk_version == 3) {
            char *glass = g_strdup_printf("%.*s-gtk3.css", (int) strlen(real) - 4, real);
            if (g_file_test(glass, G_FILE_TEST_EXISTS)) sheet = glass; else g_free(glass);
        }
        if (!sheet) sheet = g_strdup(real);
    }
    free(real);
    free(ours);
    g_free(link);
    g_free(cosmic);
    return sheet;
}

// A window of libhandy that gets new styles can come out with only its background painted; the next full picture is right.
static gboolean paint_again(gpointer data) {
    (void) data;
    GList *windows = p_gtk_window_list_toplevels();
    for (GList *l = windows; l; l = l->next) p_gtk_widget_queue_draw(l->data);
    g_list_free(windows);
    return G_SOURCE_REMOVE;
}

static guint waiting;
static gboolean load(gpointer data) {
    (void) data;
    waiting = 0;
    char *sheet = stylesheet();
    p_load(provider, sheet ? sheet : "/dev/null", NULL);
    g_free(sheet);
    if (gtk_version == 3 && p_gtk_window_list_toplevels && p_gtk_widget_queue_draw) {
        g_timeout_add(40, paint_again, NULL);
        g_timeout_add(250, paint_again, NULL);
    }
    return G_SOURCE_REMOVE;
}

// The files are written one after the other: once, when it is quiet.
static void on_file(GFileMonitor *monitor, GFile *file, GFile *other, GFileMonitorEvent event, gpointer data) {
    (void) monitor; (void) file; (void) other; (void) event; (void) data;
    if (waiting) g_source_remove(waiting);
    waiting = g_timeout_add(150, load, NULL);
}

static void watch(const char *folder, const char *sub) {
    char *path = g_build_filename(g_get_user_config_dir(), folder, sub, NULL);
    GFile *file = g_file_new_for_path(path);
    GFileMonitor *monitor = g_file_monitor_directory(file, G_FILE_MONITOR_WATCH_MOVES, NULL, NULL);
    if (monitor) g_signal_connect(monitor, "changed", G_CALLBACK(on_file), NULL); // kept until the program ends
    g_object_unref(file);
    g_free(path);
}

static gboolean set_up_style(gpointer data) {
    (void) data;
    const char *lib = gtk_version == 3 ? "libgtk-3.so.0" : "libgtk-4.so.1";
    gpointer (*make)(void) = from(lib, "gtk_css_provider_new");
    gpointer (*display)(void) = gtk_version == 3 ? from("libgdk-3.so.0", "gdk_screen_get_default") : from(lib, "gdk_display_get_default");
    void (*add)(gpointer, gpointer, guint) =
        from(lib, gtk_version == 3 ? "gtk_style_context_add_provider_for_screen" : "gtk_style_context_add_provider_for_display");
    p_load = from(lib, "gtk_css_provider_load_from_path");
    if (!make || !display || !add || !p_load || !display()) return G_SOURCE_REMOVE;
    provider = make();
    load(NULL);
    add(display(), provider, GTK_STYLE_PROVIDER_PRIORITY_USER + 1);
    watch(gtk_version == 3 ? "gtk-3.0" : "gtk-4.0", NULL);
    watch("gtk-4.0", "cosmic");
    return G_SOURCE_REMOVE;
}

// The first thing the program's main loop does. Not earlier: Python opens the display before it loads GTK.
static gboolean start(gpointer data) {
    (void) data;
    gtk_version = from("libgtk-3.so.0", "gtk_init") ? 3 : from("libgtk-4.so.1", "gtk_init") ? 4 : 0;
    void *gtk = dlopen("libgtk-3.so.0", RTLD_LAZY | RTLD_NOLOAD), *gdk = dlopen("libgdk-3.so.0", RTLD_LAZY | RTLD_NOLOAD);
    if (gtk_version == 4) set_up_style(NULL);
    if (!gtk || !gdk) return G_SOURCE_REMOVE;
#define GET(lib, name) if (!(p_##name = dlsym(lib, #name))) return G_SOURCE_REMOVE
    GET(gtk, gtk_widget_get_type); GET(gtk, gtk_widget_get_window); GET(gtk, gtk_window_get_type); GET(gtk, gtk_window_list_toplevels);
    GET(gtk, gtk_widget_get_mapped); GET(gtk, gtk_widget_queue_draw); GET(gtk, gtk_bin_get_child);
    GET(gtk, gtk_widget_get_style_context); GET(gtk, gtk_style_context_get); GET(gdk, gdk_window_get_width); GET(gdk, gdk_window_get_height);
    GET(gdk, gdk_wayland_window_get_wl_surface); GET(gdk, gdk_display_get_default); GET(gdk, gdk_wayland_display_get_type);
    GET(gdk, gdk_wayland_display_get_wl_display); GET(gdk, gdk_wayland_display_get_wl_compositor); GET(gdk, gdk_wayland_window_get_type);
    set_up(NULL);
    set_up_style(NULL);
    return G_SOURCE_REMOVE;
}

static void connected(void) {
    static gboolean done;
    if (done) return;
    done = TRUE;
    leave_environment();
    if (!from("libgdk-3.so.0", "gdk_display_open") && !from("libgtk-4.so.1", "gtk_init")) return;
    q_shadow = g_quark_from_static_string("mesmer-gtk-shadow");
    g_idle_add_full(G_PRIORITY_HIGH, start, NULL, NULL);
}

// GTK 3 tells GDK how wide the shadow around a menu or window is, and there is no way to ask for it later.
__attribute__((visibility("default")))
void gdk_window_set_shadow_width(GdkWindow *window, gint left, gint right, gint top, gint bottom) {
    static void (*real)(GdkWindow *, gint, gint, gint, gint);
    if (!real) real = from("libgdk-3.so.0", "gdk_window_set_shadow_width");
    if (!real) return;
    if (q_shadow) {
        short all[4] = {(short) left, (short) right, (short) top, (short) bottom};
        g_object_set_qdata_full(G_OBJECT(window), q_shadow, g_memdup2(all, sizeof all), g_free);
    }
    real(window, left, right, top, bottom);
}

__attribute__((visibility("default")))
struct wl_display *wl_display_connect(const char *name) {
    static struct wl_display *(*real)(const char *);
    if (!real) real = from("libwayland-client.so.0", "wl_display_connect");
    struct wl_display *display = real ? real(name) : NULL;
    if (display) connected();
    return display;
}

// On X11 there is only the first part to do.
typedef struct _XDisplay Display;
__attribute__((visibility("default")))
Display *XOpenDisplay(const char *name) {
    static Display *(*real)(const char *);
    if (!real) real = from("libX11.so.6", "XOpenDisplay");
    Display *display = real ? real(name) : NULL;
    if (display) leave_environment();
    return display;
}
