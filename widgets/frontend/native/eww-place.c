/* A GTK module for eww: moves and resizes its windows while they are on the screen.
 *
 * eww sets a window's place and size once, when it opens it. Moving one means opening it anew, which blinks. This small
 * module is loaded into eww by GTK itself (GTK_MODULES), listens on a datagram socket only this user can reach, and sets
 * the same two things eww does: the layer-shell margins and the window's size. eww itself is the stock one.
 *
 * A window is known by the style class "id-NAME" of its first widget. One command per datagram:
 *   box NAME SCREEN CORNER X Y W H FONT [WHOLE_W WHOLE_H]   corner: tl tr bl br; FONT in hundredths of a pixel: all sizes
 *                                         follow it (em); WHOLE: how large the card would have to be for its content, when it is not
 *   layer top|bottom                      above the windows while editing, on the desktop otherwise
 *   forget NAME
 *   list                                  answered with one "NAME WIDTH HEIGHT" line per window, as large as it really is
 *   need                                  the same, but the least its content can be drawn in, and how many texts are cut with dots
 * A box is remembered and given to a window of that name when it opens.
 * The text under the pointer (tooltip) is made larger than the smallest text of the widget it belongs to.
 *
 * SPDX-License-Identifier: GPL-3.0-only */
#include <gtk/gtk.h>
#include <gtk-layer-shell.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <unistd.h>

typedef struct { int screen, x, y, w, h, font, whole_w, whole_h; char corner[3]; } Box;
static GHashTable *boxes;               /* name -> Box */
static GtkLayerShellLayer layer = GTK_LAYER_SHELL_LAYER_BOTTOM;
static int sock = -1;

/* the name of an eww window, from its first widget's class; NULL for every other window. Free it. */
static char *name_of(GtkWidget *window, GtkWidget **root) {
  if (!GTK_IS_WINDOW(window) || !gtk_layer_is_layer_window(GTK_WINDOW(window))) return NULL;
  GtkWidget *child = gtk_bin_get_child(GTK_BIN(window));
  if (!child) return NULL;
  char *name = NULL;
  GList *classes = gtk_style_context_list_classes(gtk_widget_get_style_context(child));
  for (GList *c = classes; c && !name; c = c->next)
    if (g_str_has_prefix(c->data, "id-")) name = g_strdup((char *)c->data + 3);
  g_list_free(classes);
  if (name && root) *root = child;
  return name;
}

/* the card's own scrolled part, which could be drawn in next to nothing */
static void find_fits(GtkWidget *widget, gpointer found) {
  if (GTK_IS_SCROLLED_WINDOW(widget) && gtk_style_context_has_class(gtk_widget_get_style_context(widget), "fits")) *(GtkWidget **)found = widget;
  else if (GTK_IS_CONTAINER(widget)) gtk_container_foreach(GTK_CONTAINER(widget), find_fits, found);
}
static void put(GtkWidget *window, GtkWidget *root, const Box *b) {
  GtkWindow *w = GTK_WINDOW(window);
  gboolean left = b->corner[1] == 'l', top = b->corner[0] == 't';
  GdkMonitor *m = gdk_display_get_monitor(gtk_widget_get_display(window), b->screen);
  if (m && gtk_layer_get_monitor(w) != m) gtk_layer_set_monitor(w, m);
  gtk_layer_set_anchor(w, GTK_LAYER_SHELL_EDGE_LEFT, left);
  gtk_layer_set_anchor(w, GTK_LAYER_SHELL_EDGE_RIGHT, !left);
  gtk_layer_set_anchor(w, GTK_LAYER_SHELL_EDGE_TOP, top);
  gtk_layer_set_anchor(w, GTK_LAYER_SHELL_EDGE_BOTTOM, !top);
  gtk_layer_set_margin(w, GTK_LAYER_SHELL_EDGE_LEFT, left ? b->x : 0);
  gtk_layer_set_margin(w, GTK_LAYER_SHELL_EDGE_RIGHT, left ? 0 : b->x);
  gtk_layer_set_margin(w, GTK_LAYER_SHELL_EDGE_TOP, top ? b->y : 0);
  gtk_layer_set_margin(w, GTK_LAYER_SHELL_EDGE_BOTTOM, top ? 0 : b->y);
  if (gtk_layer_get_layer(w) != layer) gtk_layer_set_layer(w, layer);
  if (GPOINTER_TO_INT(g_object_get_data(G_OBJECT(root), "place-font")) != b->font) {
    GtkCssProvider *css = g_object_get_data(G_OBJECT(root), "place-css");
    if (!css) {
      css = gtk_css_provider_new();
      gtk_style_context_add_provider(gtk_widget_get_style_context(root), GTK_STYLE_PROVIDER(css),
                                     GTK_STYLE_PROVIDER_PRIORITY_USER + 200);
      g_object_set_data_full(G_OBJECT(root), "place-css", css, g_object_unref);
    }
    char *text = g_strdup_printf("* { font-size: %d.%02dpx; }", b->font / 100, b->font % 100);
    gtk_css_provider_load_from_data(css, text, -1, NULL);
    g_free(text);
    g_object_set_data(G_OBJECT(root), "place-font", GINT_TO_POINTER(b->font));
  }
  /* less room than the content needs: it keeps its size and scrolls, instead of being squeezed into dots */
  GtkWidget *fits = NULL;
  find_fits(root, &fits);
  if (fits && gtk_bin_get_child(GTK_BIN(fits))) {
    GtkWidget *inside = gtk_bin_get_child(GTK_BIN(gtk_bin_get_child(GTK_BIN(fits))));
    GtkRequisition card, part;
    gtk_widget_get_preferred_size(root, &card, NULL);
    gtk_widget_get_preferred_size(fits, &part, NULL);
    if (b->whole_w) gtk_widget_set_size_request(inside, MAX(1, b->whole_w - (card.width - part.width)), MAX(1, b->whole_h - (card.height - part.height)));
    else gtk_widget_set_size_request(inside, -1, -1);
  }
  int was_w, was_h;
  gtk_widget_get_size_request(window, &was_w, &was_h);
  if (was_w != b->w || was_h != b->h) {
    gtk_widget_set_size_request(window, b->w, b->h);
    gtk_window_resize(w, b->w, b->h);
  }
}

static void each(void (*what)(GtkWidget *, GtkWidget *, const char *, gpointer), gpointer data) {
  GList *all = gtk_window_list_toplevels();
  for (GList *l = all; l; l = l->next) {
    GtkWidget *root = NULL;
    char *name = name_of(l->data, &root);
    if (name) what(l->data, root, name, data);
    g_free(name);
  }
  g_list_free(all);
}
static void put_named(GtkWidget *window, GtkWidget *root, const char *name, gpointer data) {
  Box *b = g_hash_table_lookup(boxes, name);
  if (b && (!data || !strcmp(name, data))) put(window, root, b);
}
static void set_layer(GtkWidget *window, GtkWidget *root, const char *name, gpointer data) {
  (void)root; (void)name; (void)data;
  if (gtk_layer_get_layer(GTK_WINDOW(window)) != layer) gtk_layer_set_layer(GTK_WINDOW(window), layer);
}
static void say_size(GtkWidget *window, GtkWidget *root, const char *name, gpointer data) {
  (void)root;
  if (gtk_widget_get_mapped(window))
    g_string_append_printf(data, "%s %d %d\n", name, gtk_widget_get_allocated_width(window), gtk_widget_get_allocated_height(window));
}

static void count_cut(GtkWidget *widget, gpointer count) {
  if (!gtk_widget_get_visible(widget)) return;
  if (GTK_IS_LABEL(widget) && pango_layout_is_ellipsized(gtk_label_get_layout(GTK_LABEL(widget)))) ++*(int *)count;
  if (GTK_IS_CONTAINER(widget)) gtk_container_forall(GTK_CONTAINER(widget), count_cut, count);
}
static void say_need(GtkWidget *window, GtkWidget *root, const char *name, gpointer data) {
  GtkRequisition least;
  int cut = 0;
  (void)window;
  gtk_widget_get_preferred_size(root, &least, NULL);
  GtkWidget *fits = NULL;
  find_fits(root, &fits);
  if (fits && gtk_bin_get_child(GTK_BIN(fits))) {
    GtkRequisition shown, whole;
    gtk_widget_get_preferred_size(fits, &shown, NULL);
    gtk_widget_get_preferred_size(gtk_bin_get_child(GTK_BIN(gtk_bin_get_child(GTK_BIN(fits)))), &whole, NULL);
    least.width += MAX(0, whole.width - shown.width);
    least.height += MAX(0, whole.height - shown.height);
  }
  count_cut(root, &cut);
  g_string_append_printf(data, "%s %d %d %d\n", name, least.width, least.height, cut);
}

static gboolean on_command(GIOChannel *channel, GIOCondition condition, gpointer data) {
  (void)channel; (void)condition; (void)data;
  char text[512], name[128], corner[3];
  struct sockaddr_un from; socklen_t size = sizeof from;
  ssize_t n;
  while ((n = recvfrom(sock, text, sizeof text - 1, MSG_DONTWAIT, (struct sockaddr *)&from, &size)) >= 0) {
    text[n] = 0;
    Box b = {0};
    if (sscanf(text, "box %127s %d %2s %d %d %d %d %d %d %d", name, &b.screen, corner, &b.x, &b.y, &b.w, &b.h, &b.font, &b.whole_w, &b.whole_h) >= 8
        && strchr("tb", corner[0]) && corner[1] && strchr("lr", corner[1])
        && b.w > 0 && b.h > 0 && b.w <= 16384 && b.h <= 16384 && b.font >= 100 && b.font <= 40000
        && b.whole_w >= 0 && b.whole_h >= 0 && b.whole_w <= 16384 && b.whole_h <= 16384) {
      memcpy(b.corner, corner, 3);
      g_hash_table_replace(boxes, g_strdup(name), g_memdup2(&b, sizeof b));
      each(put_named, name);
    } else if (sscanf(text, "forget %127s", name) == 1) g_hash_table_remove(boxes, name);
    else if (!strncmp(text, "layer ", 6)) {
      layer = !strncmp(text + 6, "top", 3) ? GTK_LAYER_SHELL_LAYER_TOP : GTK_LAYER_SHELL_LAYER_BOTTOM;
      each(set_layer, NULL);
    } else if ((!strncmp(text, "list", 4) || !strncmp(text, "need", 4)) && size > sizeof(sa_family_t)) {
      GString *answer = g_string_new("");
      each(text[0] == 'l' ? say_size : say_need, answer);
      sendto(sock, answer->str, answer->len, MSG_DONTWAIT, (struct sockaddr *)&from, size);
      g_string_free(answer, TRUE);
    }
    size = sizeof from;
  }
  return G_SOURCE_CONTINUE;
}

/* The text under the pointer: HINT times the smallest text (0.875em) of the widget it is about, so that it can be read by those
 * who cannot read that. GTK asks a widget for its text just before it shows it. Long words are broken, and a line is never
 * longer than most of the screen. */
#define HINT 1.3
static int chars = 50, lines = 20;      /* the longest line, in letters of usual width, and how many lines the screen has room for */
static void fit_line(GtkLabel *label) { /* GTK sets this anew with every text, before it measures the window */
  int now = gtk_label_get_max_width_chars(label);
  /* a wide letter (W) takes nearly twice the usual room */
  gboolean endless = g_utf8_strlen(gtk_label_get_text(label), -1) * 2 / chars > lines;
  gtk_label_set_ellipsize(label, endless ? PANGO_ELLIPSIZE_END : PANGO_ELLIPSIZE_NONE);
  gtk_label_set_lines(label, endless ? lines : -1);
  if (now < 0 || now > chars) gtk_label_set_max_width_chars(label, chars);
}
static void fit_hint(GtkWidget *widget, gpointer data) {
  if (GTK_IS_LABEL(widget)) {
    gtk_label_set_line_wrap(GTK_LABEL(widget), TRUE);
    gtk_label_set_line_wrap_mode(GTK_LABEL(widget), PANGO_WRAP_WORD_CHAR);
    if (!g_object_get_data(G_OBJECT(widget), "place-hint")) {
      g_object_set_data(G_OBJECT(widget), "place-hint", GINT_TO_POINTER(1));
      g_signal_connect(widget, "notify::max-width-chars", G_CALLBACK(fit_line), NULL);
    }
    fit_line(GTK_LABEL(widget));
  } else if (GTK_IS_CONTAINER(widget)) gtk_container_forall(GTK_CONTAINER(widget), fit_hint, data);
}
static gboolean on_hint(GSignalInvocationHint *hint, guint n, const GValue *values, gpointer data) {
  static GtkCssProvider *css;
  static int now;
  (void)hint; (void)n; (void)data;
  GtkWidget *widget = g_value_get_object(values), *root = NULL, *window = gtk_widget_get_toplevel(widget);
  char *name = window ? name_of(window, &root) : NULL;
  int font = name ? GPOINTER_TO_INT(g_object_get_data(G_OBJECT(root), "place-font")) : 0;
  g_free(name);
  if (font) {
    int size = (int)(font * 0.875 * HINT + 0.5);        /* hundredths of a pixel */
    GdkMonitor *monitor = gdk_display_get_monitor_at_window(gtk_widget_get_display(window), gtk_widget_get_window(window));
    GdkRectangle whole = {.width = 1280, .height = 720};
    if (monitor) gdk_monitor_get_geometry(monitor, &whole);
    chars = CLAMP((int)(whole.width * 0.8 / (size / 100.0 * 0.6)), 10, 50);
    lines = MAX(2, (int)(whole.height * 0.4 / (size / 100.0 * 1.4)));      /* GTK puts it above or below the pointer: one of them has this much */
    if (size != now) {
      if (!css) {
        css = gtk_css_provider_new();
        gtk_style_context_add_provider_for_screen(gtk_widget_get_screen(window), GTK_STYLE_PROVIDER(css), GTK_STYLE_PROVIDER_PRIORITY_USER + 200);
      }
      char *text = g_strdup_printf("tooltip label { font-size: %d.%02dpx; }", size / 100, size % 100);
      gtk_css_provider_load_from_data(css, text, -1, NULL);
      g_free(text);
      now = size;
    }
    GList *all = gtk_window_list_toplevels();           /* the tooltip's own window is there already, and not yet measured */
    for (GList *l = all; l; l = l->next)
      if (gtk_window_get_type_hint(GTK_WINDOW(l->data)) == GDK_WINDOW_TYPE_HINT_TOOLTIP) fit_hint(l->data, NULL);
    g_list_free(all);
  }
  return TRUE;
}

/* eww realizes a window before it shows it: the place is right from the first picture on */
static gboolean on_realize(GSignalInvocationHint *hint, guint n, const GValue *values, gpointer data) {
  (void)hint; (void)n; (void)data;
  GtkWidget *root = NULL, *window = g_value_get_object(values);
  char *name = GTK_IS_WINDOW(window) ? name_of(window, &root) : NULL;
  if (name) put_named(window, root, name, NULL);
  g_free(name);
  return TRUE;
}

G_MODULE_EXPORT void gtk_module_init(gint *argc, gchar ***argv) {
  (void)argc; (void)argv;
  const char *path = g_getenv("MESMERIZE_EWW_PLACE");
  struct sockaddr_un at = {.sun_family = AF_UNIX};
  if (!path || strlen(path) >= sizeof at.sun_path) return;
  strcpy(at.sun_path, path);
  g_unsetenv("MESMERIZE_EWW_PLACE");    /* programs started from eww are none of this */
  if ((sock = socket(AF_UNIX, SOCK_DGRAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0)) < 0) return;
  unlink(at.sun_path);
  mode_t old = umask(0177);
  int bad = bind(sock, (struct sockaddr *)&at, sizeof at);
  umask(old);
  if (bad) { g_warning("eww-place: %s cannot be used", at.sun_path); close(sock); return; }
  boxes = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, g_free);
  GIOChannel *channel = g_io_channel_unix_new(sock);
  g_io_add_watch(channel, G_IO_IN, on_command, NULL);
  g_type_class_unref(g_type_class_ref(GTK_TYPE_WIDGET));
  g_signal_add_emission_hook(g_signal_lookup("realize", GTK_TYPE_WIDGET), 0, on_realize, NULL, NULL);
  g_signal_add_emission_hook(g_signal_lookup("query-tooltip", GTK_TYPE_WIDGET), 0, on_hint, NULL, NULL);
}
