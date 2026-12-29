// pace.c: does the screen miss pictures while the wallpaper changes? A 2x2 dot in the corner (clicks go through) is drawn anew for every
// refresh; the compositor says when each was shown. pace FLUX_PID SECONDS. Only reads /proc of Flux.
// Build: wayland-scanner client-header and private-code for wlr-layer-shell-unstable-v1.xml (layer.h, layer.c), presentation-time.xml
// (presentation.h, presentation.c) and xdg-shell.xml (xdg.c), then gcc -O2 -I. pace.c layer.c presentation.c xdg.c -lwayland-client
#define _GNU_SOURCE
#include <dirent.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include "layer.h"
#include "presentation.h"
static struct wl_compositor *comp; static struct wl_shm *shm; static struct zwlr_layer_shell_v1 *shell; static struct wp_presentation *pres;
static struct wl_surface *s; static struct wl_buffer *buf[2]; static int turn, ready; static char tasks[64];
static uint64_t last; static double refresh_ms; static struct { long shown, missed, late, dropped; double worst; } r[2]; static int fading;
static int is_fading(void) { DIR *d = opendir(tasks); int n = 0; if (!d) return 0; while (readdir(d)) n++; closedir(d); return n - 2 >= 19; }
static void fb_sync(void *d, struct wp_presentation_feedback *f, struct wl_output *o) {}
static void fb_shown(void *d, struct wp_presentation_feedback *f, uint32_t hi, uint32_t lo, uint32_t ns, uint32_t refresh, uint32_t sh, uint32_t sl, uint32_t fl) {
  uint64_t t = (((uint64_t)hi << 32) | lo) * 1000000000ull + ns; wp_presentation_feedback_destroy(f); fading = is_fading();
  if (refresh) refresh_ms = refresh / 1e6;
  if (last && refresh_ms) { double g = (t - last) / 1e6; int m = (int)(g / refresh_ms + .5) - 1; r[fading].shown++; if (m > 0) { r[fading].missed += m; r[fading].late++; } if (g > r[fading].worst) r[fading].worst = g; }
  last = t; }
static void fb_drop(void *d, struct wp_presentation_feedback *f) { r[fading].dropped++; wp_presentation_feedback_destroy(f); }
static const struct wp_presentation_feedback_listener fbl = {fb_sync, fb_shown, fb_drop};
static void draw(void);
static void tick(void *d, struct wl_callback *c, uint32_t t) { wl_callback_destroy(c); draw(); }
static const struct wl_callback_listener tl = {tick};
static void draw(void) {
  wl_callback_add_listener(wl_surface_frame(s), &tl, 0); wp_presentation_feedback_add_listener(wp_presentation_feedback(pres, s), &fbl, 0);
  wl_surface_attach(s, buf[turn ^= 1], 0, 0); wl_surface_damage_buffer(s, 0, 0, 2, 2); wl_surface_commit(s); }
static void conf(void *d, struct zwlr_layer_surface_v1 *l, uint32_t serial, uint32_t w, uint32_t h) { zwlr_layer_surface_v1_ack_configure(l, serial); if (!ready) { ready = 1; draw(); } }
static void closed(void *d, struct zwlr_layer_surface_v1 *l) { exit(3); }
static const struct zwlr_layer_surface_v1_listener ll = {conf, closed};
static void glob(void *d, struct wl_registry *g, uint32_t n, const char *i, uint32_t v) {
  if (!strcmp(i, "wl_compositor")) comp = wl_registry_bind(g, n, &wl_compositor_interface, 4);
  else if (!strcmp(i, "wl_shm")) shm = wl_registry_bind(g, n, &wl_shm_interface, 1);
  else if (!strcmp(i, "zwlr_layer_shell_v1")) shell = wl_registry_bind(g, n, &zwlr_layer_shell_v1_interface, 1);
  else if (!strcmp(i, "wp_presentation")) pres = wl_registry_bind(g, n, &wp_presentation_interface, 1); }
static void gone(void *d, struct wl_registry *g, uint32_t n) {}
static const struct wl_registry_listener rl = {glob, gone};
int main(int c, char **v) {
  if (c < 3) return 2; snprintf(tasks, sizeof tasks, "/proc/%d/task", atoi(v[1])); double end = atof(v[2]);
  struct wl_display *d = wl_display_connect(0); if (!d) return 1;
  wl_registry_add_listener(wl_display_get_registry(d), &rl, 0); wl_display_roundtrip(d); if (!comp || !shm || !shell || !pres) { puts("a protocol is missing"); return 1; }
  int fd = memfd_create("pace", 0); if (ftruncate(fd, 32)) return 1; uint32_t *p = mmap(0, 32, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
  for (int i = 0; i < 8; i++) p[i] = i < 4 ? 0x02000000 : 0x02020202;
  struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, 32); for (int i = 0; i < 2; i++) buf[i] = wl_shm_pool_create_buffer(pool, i * 16, 2, 2, 8, WL_SHM_FORMAT_ARGB8888);
  s = wl_compositor_create_surface(comp); struct wl_region *none = wl_compositor_create_region(comp); wl_surface_set_input_region(s, none);
  struct zwlr_layer_surface_v1 *l = zwlr_layer_shell_v1_get_layer_surface(shell, s, 0, ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY, "pace");
  zwlr_layer_surface_v1_set_size(l, 2, 2); zwlr_layer_surface_v1_set_anchor(l, ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP | ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT);
  zwlr_layer_surface_v1_set_exclusive_zone(l, -1); zwlr_layer_surface_v1_add_listener(l, &ll, 0); wl_surface_commit(s);
  struct timespec a, b; clock_gettime(CLOCK_MONOTONIC, &a);
  do { wl_display_flush(d); struct pollfd pf = {wl_display_get_fd(d), POLLIN, 0}; if (poll(&pf, 1, 500) > 0 && wl_display_dispatch(d) < 0) return 1; clock_gettime(CLOCK_MONOTONIC, &b); } while (b.tv_sec - a.tv_sec < end);
  printf("screen: one picture every %.2f ms\n", refresh_ms);
  for (int i = 1; i >= 0; i--) if (r[i].shown) printf("%s: %ld shown, %ld missed (%.2f %%) in %ld gaps, longest gap %.1f ms, never shown %ld\n", i ? "fade" : "between", r[i].shown, r[i].missed, 100. * r[i].missed / (r[i].shown + r[i].missed), r[i].late, r[i].worst, r[i].dropped); }
