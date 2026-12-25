/* SPDX-License-Identifier: GPL-3.0-only
 * Does the compositor pace frames? A real Wayland client using wp_fifo_v1, wp_commit_timing_v1 and
 * wp_presentation. Prints one line per check and exits 1 if one fails. Also binds the small xdg protocols
 * (system bell, toplevel icon, toplevel tag) and wp_tearing_control when asked to.
 *   frame-pacing-client [fifo] [plain] [timing] [hidden] [small] [icon]
 * icon: shows a magenta icon given as pixels, and stays for 15 s.
 * Build: tools/build-frame-pacing-client.sh OUT */
#define _GNU_SOURCE
#include <errno.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include "xdg-shell.h"
#include "fifo.h"
#include "commit-timing.h"
#include "presentation-time.h"
#include "xdg-system-bell.h"
#include "xdg-toplevel-icon.h"
#include "xdg-toplevel-tag.h"
#include "tearing-control.h"

#define W 320
#define H 200
#define N 60
#define BUFS 8
static struct wl_display *dpy;
static struct wl_compositor *comp;
static struct wl_shm *shm;
static struct xdg_wm_base *wm;
static struct wp_fifo_manager_v1 *fifom;
static struct wp_commit_timing_manager_v1 *ctm;
static struct wp_presentation *pres;
static struct xdg_system_bell_v1 *bell;
static struct xdg_toplevel_icon_manager_v1 *iconm;
static struct xdg_toplevel_tag_manager_v1 *tagm;
static struct wp_tearing_control_manager_v1 *tearm;
static struct wl_surface *surf;
static struct xdg_toplevel *top;
static struct wl_buffer *buf[BUFS];
static uint32_t *px[BUFS];
static int configured, done, shown, dropped, fails;
static uint32_t refresh_ns;
struct frame { uint64_t want, at; int ok; } fr[1000];

static uint64_t now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000000000ull + t.tv_nsec; }
static void nop() {}
static void ping(void *d, struct xdg_wm_base *b, uint32_t s) { xdg_wm_base_pong(b, s); }
static const struct xdg_wm_base_listener wml = {ping};
static void xconf(void *d, struct xdg_surface *x, uint32_t s) { xdg_surface_ack_configure(x, s); configured = 1; }
static const struct xdg_surface_listener xl = {xconf};
static const struct xdg_toplevel_listener tl = {(void *)nop, (void *)nop, (void *)nop, (void *)nop};
static void fb_presented(void *d, struct wp_presentation_feedback *f, uint32_t sh, uint32_t sl, uint32_t ns, uint32_t r, uint32_t a, uint32_t b, uint32_t fl)
{ struct frame *q = d; q->at = (((uint64_t)sh << 32) | sl) * 1000000000ull + ns; q->ok = 1; if (r) refresh_ns = r; shown++; done++; wp_presentation_feedback_destroy(f); }
static void fb_discarded(void *d, struct wp_presentation_feedback *f) { dropped++; done++; wp_presentation_feedback_destroy(f); }
static const struct wp_presentation_feedback_listener fbl = {(void *)nop, fb_presented, fb_discarded};
static void global(void *d, struct wl_registry *r, uint32_t n, const char *i, uint32_t v)
{
#define B(var, iface, ver) if (!strcmp(i, iface.name)) var = wl_registry_bind(r, n, &iface, ver)
	B(comp, wl_compositor_interface, 4); B(shm, wl_shm_interface, 1); B(wm, xdg_wm_base_interface, 1);
	B(fifom, wp_fifo_manager_v1_interface, 1); B(ctm, wp_commit_timing_manager_v1_interface, 1);
	B(pres, wp_presentation_interface, 1); B(bell, xdg_system_bell_v1_interface, 1);
	B(iconm, xdg_toplevel_icon_manager_v1_interface, 1); B(tagm, xdg_toplevel_tag_manager_v1_interface, 1);
	B(tearm, wp_tearing_control_manager_v1_interface, 1);
}
static const struct wl_registry_listener rl = {global, (void *)nop};

static void check(int ok, const char *what) { printf("  %s: %s\n", ok ? "ok  " : "FAIL", what); if (!ok) fails++; }
static void draw(int i)
{
	int b = i % BUFS;
	for (int k = 0; k < W * H; k++) px[b][k] = 0xff000000 | ((i * 4 & 255) << 16) | ((k % W < i * 5 % W) ? 0xb0 : 0x20) << 8 | 0x40;
	wl_surface_attach(surf, buf[b], 0, 0); wl_surface_damage_buffer(surf, 0, 0, W, H);
}
/* until `n` answers or `ms` have passed */
static void wait_done(int n, int ms)
{
	uint64_t end = now() + ms * 1000000ull;
	while (done < n && now() < end) {
		while (wl_display_prepare_read(dpy)) wl_display_dispatch_pending(dpy);
		wl_display_flush(dpy);
		struct pollfd p = {wl_display_get_fd(dpy), POLLIN, 0};
		if (poll(&p, 1, 20) > 0) wl_display_read_events(dpy); else wl_display_cancel_read(dpy);
		if (wl_display_dispatch_pending(dpy) < 0) { fprintf(stderr, "connection lost: %s\n", strerror(errno)); exit(1); }
	}
}
static void reset(void) { done = shown = dropped = 0; memset(fr, 0, sizeof fr); }
static void commit_frame(int i, struct wp_fifo_v1 *f, struct wp_commit_timer_v1 *t, uint64_t at)
{
	draw(i); fr[i].want = at;
	wp_presentation_feedback_add_listener(wp_presentation_feedback(pres, surf), &fbl, &fr[i]);
	if (f) { wp_fifo_v1_set_barrier(f); wp_fifo_v1_wait_barrier(f); }
	if (t) wp_commit_timer_v1_set_timestamp(t, (at / 1000000000ull) >> 32, at / 1000000000ull, at % 1000000000ull);
	wl_surface_commit(surf);
}
static int cmp(const void *a, const void *b) { double x = *(double *)a, y = *(double *)b; return (x > y) - (x < y); }

int main(int argc, char **argv)
{
	setvbuf(stdout, NULL, _IOLBF, 0);
	if (!(dpy = wl_display_connect(NULL))) { fputs("no display\n", stderr); return 1; }
	struct wl_registry *reg = wl_display_get_registry(dpy);
	wl_registry_add_listener(reg, &rl, NULL); wl_display_roundtrip(dpy);
	if (!comp || !shm || !wm || !pres) { fputs("basic globals missing\n", stderr); return 1; }
	int fd = memfd_create("fp", 0), sz = W * H * 4; if (ftruncate(fd, sz * BUFS)) return 1;
	struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, sz * BUFS);
	uint32_t *mem = mmap(NULL, sz * BUFS, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
	if (mem == MAP_FAILED) return 1;
	for (int i = 0; i < BUFS; i++) {
		px[i] = mem + i * W * H;
		buf[i] = wl_shm_pool_create_buffer(pool, i * sz, W, H, W * 4, WL_SHM_FORMAT_XRGB8888);
	}
	xdg_wm_base_add_listener(wm, &wml, NULL);
	surf = wl_compositor_create_surface(comp);
	struct xdg_surface *xs = xdg_wm_base_get_xdg_surface(wm, surf); xdg_surface_add_listener(xs, &xl, NULL);
	top = xdg_surface_get_toplevel(xs); xdg_toplevel_add_listener(top, &tl, NULL);
	xdg_toplevel_set_title(top, "frame pacing"); xdg_toplevel_set_app_id(top, "frame-pacing-client");
	wl_surface_commit(surf); while (!configured) wl_display_dispatch(dpy);
	draw(0); wl_surface_commit(surf); reset(); wait_done(1, 1500); /* map, and let the opening animation end */

	for (int a = 1; a < argc; a++) {
		reset();
		if (!strcmp(argv[a], "plain")) {
			for (int i = 0; i < N; i++) commit_frame(i, NULL, NULL, 0);
			wait_done(N, 4000);
			printf("plain: %d frames at once without fifo: %d shown, %d skipped\n", N, shown, dropped);
			check(dropped > N / 2, "most are skipped (so the fifo check below means something)");
		} else if (!strcmp(argv[a], "fifo")) {
			if (!fifom) { check(0, "wp_fifo_manager_v1 is offered"); continue; }
			struct wp_fifo_v1 *f = wp_fifo_manager_v1_get_fifo(fifom, surf);
			uint64_t t0 = now(); for (int i = 0; i < N; i++) commit_frame(i, f, NULL, 0);
			wait_done(N, 8000);
			double gap[N]; int n = 0, order = 1;
			for (int i = 1; i < N; i++) if (fr[i].ok && fr[i - 1].ok) { if (fr[i].at <= fr[i - 1].at) order = 0; gap[n++] = (double)(fr[i].at - fr[i - 1].at) / 1e6; }
			qsort(gap, n, sizeof *gap, cmp);
			printf("fifo: %d frames at once: %d shown, %d skipped in %.0f ms; gap median %.2f ms, longest %.2f (refresh %.2f)\n", N, shown, dropped,
			       (now() - t0) / 1e6, n ? gap[n / 2] : 0, n ? gap[n - 1] : 0, refresh_ns / 1e6);
			check(shown == N, "every frame is shown"); check(order, "in order, never two in one refresh");
			wp_fifo_v1_destroy(f); wl_surface_commit(surf);
		} else if (!strcmp(argv[a], "timing")) {
			if (!ctm) { check(0, "wp_commit_timing_manager_v1 is offered"); continue; }
			struct wp_commit_timer_v1 *t = wp_commit_timing_manager_v1_get_timer(ctm, surf);
			uint64_t t0 = now() + 100000000ull; int m = 40, early = 0, n = 0; double err[40];
			for (int i = 0; i < m; i++) commit_frame(i, NULL, t, t0 + i * 50000000ull);
			wait_done(m, 8000);
			for (int i = 0; i < m; i++) if (fr[i].ok) { double e = ((double)fr[i].at - (double)fr[i].want) / 1e6; err[n++] = e; if (e < -1.0) early++; }
			qsort(err, n, sizeof *err, cmp);
			printf("timing: %d frames, one every 50 ms: %d shown; shown after the wanted time by %.2f ms (median), %.2f to %.2f\n", m, shown, n ? err[n / 2] : 0, n ? err[0] : 0, n ? err[n - 1] : 0);
			check(shown == m, "every frame is shown"); check(!early, "none more than 1 ms early");
			check(n && err[n * 9 / 10] < 2.2 * refresh_ns / 1e6, "nine in ten within two refreshes");
			wp_commit_timer_v1_destroy(t); wl_surface_commit(surf);
		} else if (!strcmp(argv[a], "hidden")) {
			if (!fifom) { check(0, "wp_fifo_manager_v1 is offered"); continue; }
			struct wp_fifo_v1 *f = wp_fifo_manager_v1_get_fifo(fifom, surf);
			xdg_toplevel_set_minimized(top); wl_display_roundtrip(dpy); usleep(600000);
			uint64_t t0 = now(); for (int i = 0; i < N; i++) commit_frame(i, f, NULL, 0);
			wait_done(N - 1, 9000); double s = (now() - t0) / 1e9;
			printf("hidden: %d frames of a minimised window went through in %.2f s (%.0f a second)\n", done, s, done / s);
			check(done >= N - 1, "a hidden window is not stuck"); check(done / s < 70, "and does not run at full speed");
			wp_fifo_v1_destroy(f); wl_surface_commit(surf);
		} else if (!strcmp(argv[a], "small")) {
			check(!!bell, "xdg_system_bell_v1 is offered"); check(!!iconm, "xdg_toplevel_icon_manager_v1 is offered");
			check(!!tagm, "xdg_toplevel_tag_manager_v1 is offered");
			check(!!tearm, "wp_tearing_control_manager_v1 is offered");
			for (int i = 0; bell && i < 50; i++) xdg_system_bell_v1_ring(bell, i & 1 ? surf : NULL); /* one sound */
			for (int i = 0; tearm && i < 2; i++) { /* a second object is fine once the first is gone */
				struct wp_tearing_control_v1 *tc = wp_tearing_control_manager_v1_get_tearing_control(tearm, surf);
				wp_tearing_control_v1_set_presentation_hint(tc, WP_TEARING_CONTROL_V1_PRESENTATION_HINT_ASYNC);
				draw(i); wl_surface_commit(surf); wl_display_roundtrip(dpy);
				wp_tearing_control_v1_destroy(tc); wl_surface_commit(surf);
			}
			if (tagm) { xdg_toplevel_tag_manager_v1_set_toplevel_tag(tagm, top, "main window"); xdg_toplevel_tag_manager_v1_set_toplevel_description(tagm, top, "Test window"); }
			if (iconm) {
				struct xdg_toplevel_icon_v1 *ic = xdg_toplevel_icon_manager_v1_create_icon(iconm);
				xdg_toplevel_icon_v1_set_name(ic, "utilities-terminal"); xdg_toplevel_icon_manager_v1_set_icon(iconm, top, ic);
				wl_surface_commit(surf); xdg_toplevel_icon_v1_destroy(ic);
			}
			check(wl_display_roundtrip(dpy) >= 0, "and used without a protocol error"); usleep(1500000);
		} else if (!strcmp(argv[a], "icon")) {
			if (!iconm) { check(0, "xdg_toplevel_icon_manager_v1 is offered"); continue; }
			int e = 48; int f2 = memfd_create("icon", 0); if (ftruncate(f2, e * e * 4)) return 1;
			uint32_t *ip = mmap(NULL, e * e * 4, PROT_READ | PROT_WRITE, MAP_SHARED, f2, 0);
			for (int k = 0; k < e * e; k++) ip[k] = 0xffff00ff;
			struct wl_shm_pool *ipool = wl_shm_create_pool(shm, f2, e * e * 4);
			struct wl_buffer *ib = wl_shm_pool_create_buffer(ipool, 0, e, e, e * 4, WL_SHM_FORMAT_ARGB8888);
			struct xdg_toplevel_icon_v1 *ic = xdg_toplevel_icon_manager_v1_create_icon(iconm);
			xdg_toplevel_icon_v1_add_buffer(ic, ib, 1); xdg_toplevel_icon_manager_v1_set_icon(iconm, top, ic);
			wl_surface_commit(surf); wait_done(1, 15000);
		}
		if (wl_display_roundtrip(dpy) < 0) { fprintf(stderr, "protocol error\n"); return 1; }
	}
	printf("%s\n", fails ? "FAILED" : "all passed");
	return !!fails;
}
