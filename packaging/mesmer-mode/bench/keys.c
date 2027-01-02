// keys: presses real key codes in a test compositor (Wine reads the code, not the letter).
//   keys FIFO      then lines in FIFO: "down CODE", "up CODE" (numbers of linux/input-event-codes.h; 272 is the
//   left mouse button), "x N" and "y N" (pointer, in a picture of 1280 x 720), "turn N" (mouse N to the right)
// One keyboard stays there the whole time: a game that sees it come and go loses what is held down.
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include <xkbcommon/xkbcommon.h>
#include "vk.h"
static struct wl_seat *seat;
static struct zwp_virtual_keyboard_manager_v1 *manager;
static struct zwlr_virtual_pointer_manager_v1 *mice;
static void global(void *d, struct wl_registry *r, uint32_t id, const char *i, uint32_t v) {
  (void)d; (void)v;
  if (!strcmp(i, "wl_seat")) seat = wl_registry_bind(r, id, &wl_seat_interface, 1);
  if (!strcmp(i, "zwp_virtual_keyboard_manager_v1")) manager = wl_registry_bind(r, id, &zwp_virtual_keyboard_manager_v1_interface, 1);
  if (!strcmp(i, "zwlr_virtual_pointer_manager_v1")) mice = wl_registry_bind(r, id, &zwlr_virtual_pointer_manager_v1_interface, 1);
}
static void gone(void *d, struct wl_registry *r, uint32_t id) { (void)d; (void)r; (void)id; }
int main(int n, char **a) {
  struct wl_display *d = wl_display_connect(NULL);
  if (n < 2 || !d) return fprintf(stderr, "keys FIFO, with WAYLAND_DISPLAY set\n"), 1;
  struct wl_registry *r = wl_display_get_registry(d);
  wl_registry_add_listener(r, &(struct wl_registry_listener){global, gone}, NULL);
  wl_display_roundtrip(d);
  if (!seat || !manager || !mice) return fprintf(stderr, "no virtual keyboard here\n"), 1;
  struct zwp_virtual_keyboard_v1 *k = zwp_virtual_keyboard_manager_v1_create_virtual_keyboard(manager, seat);
  struct zwlr_virtual_pointer_v1 *m = zwlr_virtual_pointer_manager_v1_create_virtual_pointer(mice, seat);
  struct xkb_context *c = xkb_context_new(0);
  char *map = xkb_keymap_get_as_string(xkb_keymap_new_from_names(c, &(struct xkb_rule_names){.layout = "us"}, 0), XKB_KEYMAP_FORMAT_TEXT_V1);
  int fd = memfd_create("keymap", 0);
  if (write(fd, map, strlen(map) + 1) < 0) return 1;
  zwp_virtual_keyboard_v1_keymap(k, 1, fd, strlen(map) + 1);
  wl_display_roundtrip(d);
  FILE *f = fopen(a[1], "r+");
  char what[8]; int code, x = 0, y = 0;
  while (f && fscanf(f, "%7s %d", what, &code) == 2) {
    struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t);
    uint32_t now = t.tv_sec * 1000 + t.tv_nsec / 1000000;
    if (*what == 'x') x = code;
    else if (*what == 'y') zwlr_virtual_pointer_v1_motion_absolute(m, now, x, y = code, 1280, 720);
    else if (*what == 't') zwlr_virtual_pointer_v1_motion(m, now, wl_fixed_from_int(code), 0);
    else if (code >= 272) zwlr_virtual_pointer_v1_button(m, now, code, *what == 'd');
    else zwp_virtual_keyboard_v1_key(k, now, code, *what == 'd');
    zwlr_virtual_pointer_v1_frame(m);
    if (wl_display_roundtrip(d) < 0) return 1;
  }
}
