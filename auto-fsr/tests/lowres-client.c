// A fullscreen window with a picture smaller than the screen, enlarged by the compositor (wp_viewport), as a game
// at a lower resolution has. usage: lowres-client WIDTH HEIGHT FRAMES [APP_ID] [REFERENCE.ppm] [KEEP_MS]
// The picture moves for FRAMES frames and then stands still; REFERENCE gets the last one drawn at the full size.
// Prints when frames were shown (once a second). MIT licence, see ../LICENSE.
#define _GNU_SOURCE
#include <math.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include "viewporter.h"
#include "xdg-shell.h"
static struct wl_compositor *comp; static struct wl_shm *shm; static struct xdg_wm_base *wm; static struct wp_viewporter *vp;
static struct wl_surface *surf; static struct wp_viewport *view; static struct wl_display *dpy;
enum { MAX = 64 }; static int B = 4, loop; // LOOP=N in the environment: N frames drawn beforehand and shown forth and back, for speed
static int w, h, W, H, frames, n, done, busy[MAX]; static struct wl_buffer *buf[MAX]; static uint32_t *px[MAX]; static const char *ref; static double t0;
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }
static void rel(void *d, struct wl_buffer *b) { busy[(intptr_t)d] = 0; }
static const struct wl_buffer_listener bl = {rel};
// moves 6 and 2 full-size pixels per frame; thin lines, discs and slanted edges
static uint32_t at(double x, double y, int k) { x -= 6. * k; y -= 2. * k; double cx = fmod(fmod(x, 160) + 160, 160) - 80, cy = fmod(fmod(y, 160) + 160, 160) - 80, r = hypot(cx, cy); long tx = floor(x / 160), ty = floor(y / 160); unsigned s = (unsigned)(tx * 73856093) ^ (unsigned)(ty * 19349663);
  double v = .15 + .1 * (s % 7) / 7.; if (r < 60) v = .85; if (r < 52) v = .3 + .4 * ((s >> 4) % 5) / 5; if (fabs(cx * .37 + cy) < 2.2) v = .95; if (fabs(cx) < 1.6) v = .05; if (fmod(fabs(cy) + 200, 16) < 2 && r > 60) v = .55;
  int g = v * 255, b = (v * .7 + .3 * ((s >> 7) % 4) / 4) * 255, q = (.9 - .6 * v) * 255; return 0xff000000u | g << 16 | b << 8 | q; }
static void draw(uint32_t *p, int pw, int ph, int k, int aa) { double s = (double)W / pw, sy = (double)H / ph;
#pragma omp parallel for
  for (int y = 0; y < ph; y++) for (int x = 0; x < pw; x++) { if (aa == 1) { p[y * pw + x] = at((x + .5) * s, (y + .5) * sy, k); continue; } int c[3] = {0}; for (int i = 0; i < aa * aa; i++) { uint32_t v = at((x + (i % aa + .5) / aa) * s, (y + (i / aa + .5) / aa) * sy, k); c[0] += v >> 16 & 255; c[1] += v >> 8 & 255; c[2] += v & 255; } p[y * pw + x] = 0xff000000u | c[0] / (aa * aa) << 16 | c[1] / (aa * aa) << 8 | c[2] / (aa * aa); } }
static void frame(void);
static void fcb(void *d, struct wl_callback *c, uint32_t t) { wl_callback_destroy(c); frame(); }
static const struct wl_callback_listener fl = {fcb};
static void frame(void) { if (n >= frames) { if (!done) { done = 1; printf("still after %d frames\n", n); fflush(stdout); if (ref) { uint32_t *r = malloc((size_t)W * H * 4); draw(r, W, H, n - 1, 4); FILE *f = fopen(ref, "wb"); fprintf(f, "P6\n%d %d\n255\n", W, H); for (int i = 0; i < W * H; i++) { uint8_t c[3] = {r[i] >> 16, r[i] >> 8, r[i]}; fwrite(c, 3, 1, f); } fclose(f); free(r); } } return; }
  int i = 0; if (loop) { i = n % (2 * B - 2); if (i >= B) i = 2 * B - 2 - i; } else while (i < B && busy[i]) i++; struct wl_callback *cb = wl_surface_frame(surf); wl_callback_add_listener(cb, &fl, 0);
  if (i < B) { if (!loop) draw(px[i], w, h, n, 2); busy[i] = 1; wl_surface_attach(surf, buf[i], 0, 0); wl_surface_damage_buffer(surf, 0, 0, w, h); n++; if (n % 60 == 0) { printf("%d frames, %.1f per second\n", n, 60e3 / (now() - t0)); fflush(stdout); t0 = now(); } }
  wl_surface_commit(surf); }
static void xs(void *d, struct xdg_surface *s, uint32_t serial) { xdg_surface_ack_configure(s, serial); if (!W) return; wp_viewport_set_destination(view, W, H); struct wl_region *r = wl_compositor_create_region(comp); wl_region_add(r, 0, 0, W, H); wl_surface_set_opaque_region(surf, r); wl_region_destroy(r); static int started; if (!started++) { if (loop) for (int i = 0; i < B; i++) draw(px[i], w, h, i, 2); t0 = now(); frame(); } else wl_surface_commit(surf); }
static const struct xdg_surface_listener xsl = {xs};
static void tc(void *d, struct xdg_toplevel *t, int32_t a, int32_t b, struct wl_array *s) { if (a > 0) { if (a != W || b != H) printf("window %dx%d\n", a, b), fflush(stdout); W = a; H = b; } }
static void cl(void *d, struct xdg_toplevel *t) { exit(0); }
static void cb2(void *d, struct xdg_toplevel *t, int32_t a, int32_t b) {} static void wc(void *d, struct xdg_toplevel *t, struct wl_array *a) {}
static const struct xdg_toplevel_listener tl = {tc, cl, cb2, wc};
static void ping(void *d, struct xdg_wm_base *b, uint32_t s) { xdg_wm_base_pong(b, s); } static const struct xdg_wm_base_listener wl = {ping};
static void reg(void *d, struct wl_registry *r, uint32_t id, const char *i, uint32_t v) { if (!strcmp(i, "wl_compositor")) comp = wl_registry_bind(r, id, &wl_compositor_interface, 4); if (!strcmp(i, "wl_shm")) shm = wl_registry_bind(r, id, &wl_shm_interface, 1); if (!strcmp(i, "xdg_wm_base")) { wm = wl_registry_bind(r, id, &xdg_wm_base_interface, 1); xdg_wm_base_add_listener(wm, &wl, 0); } if (!strcmp(i, "wp_viewporter")) vp = wl_registry_bind(r, id, &wp_viewporter_interface, 1); }
static void rr(void *d, struct wl_registry *r, uint32_t i) {} static const struct wl_registry_listener rl = {reg, rr};
int main(int c, char **v) { if (c < 4) return 2; w = atoi(v[1]); h = atoi(v[2]); frames = atoi(v[3]); ref = c > 5 && *v[5] ? v[5] : 0; double keep = c > 6 ? atof(v[6]) : 1e9;
  if (!(dpy = wl_display_connect(0))) return 1; wl_registry_add_listener(wl_display_get_registry(dpy), &rl, 0); wl_display_roundtrip(dpy); if (!comp || !shm || !wm || !vp) return 1; if (getenv("LOOP")) { loop = 1; B = atoi(getenv("LOOP")); if (B < 2 || B > MAX) return 2; } size_t sz = (size_t)w * h * 4; int fd = memfd_create("lowres", 0); if (ftruncate(fd, sz * B)) return 1; uint8_t *m = mmap(0, sz * B, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0); struct wl_shm_pool *p = wl_shm_create_pool(shm, fd, sz * B);
  for (intptr_t i = 0; i < B; i++) { px[i] = (uint32_t *)(m + sz * i); buf[i] = wl_shm_pool_create_buffer(p, sz * i, w, h, w * 4, WL_SHM_FORMAT_XRGB8888); wl_buffer_add_listener(buf[i], &bl, (void *)i); }
  surf = wl_compositor_create_surface(comp); view = wp_viewporter_get_viewport(vp, surf); struct xdg_surface *x = xdg_wm_base_get_xdg_surface(wm, surf); xdg_surface_add_listener(x, &xsl, 0); struct xdg_toplevel *t = xdg_surface_get_toplevel(x); xdg_toplevel_add_listener(t, &tl, 0); xdg_toplevel_set_app_id(t, c > 4 && *v[4] ? v[4] : "lowres.game"); xdg_toplevel_set_title(t, "lowres"); xdg_toplevel_set_fullscreen(t, 0); wl_surface_commit(surf);
  double start = now(); while (now() - start < keep) { while (wl_display_prepare_read(dpy)) wl_display_dispatch_pending(dpy); wl_display_flush(dpy); struct pollfd f = {wl_display_get_fd(dpy), POLLIN, 0}; if (poll(&f, 1, 100) > 0) wl_display_read_events(dpy); else wl_display_cancel_read(dpy); if (wl_display_dispatch_pending(dpy) < 0) return 1; } return 0; }
