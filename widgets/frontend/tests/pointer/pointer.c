/* A pointer for a test desktop that has none. Reads one command a line and plays it as a pointer would:
 *
 *   m X Y W H    move to X, Y on a desktop W wide and H high
 *   d            left button down
 *   u            left button up
 *
 * and answers "ok" once the compositor has taken it. Needs a compositor with wlr-virtual-pointer (Sway and other
 * wlroots ones; not COSMIC). Built by rig.py with wayland-scanner from the protocol file beside it.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wayland-client.h>
#include "wlr-virtual-pointer-unstable-v1-client-protocol.h"

#define LEFT_BUTTON 0x110

static struct zwlr_virtual_pointer_manager_v1 *manager;

static void global(void *data, struct wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
    if (!strcmp(interface, zwlr_virtual_pointer_manager_v1_interface.name))
        manager = wl_registry_bind(registry, name, &zwlr_virtual_pointer_manager_v1_interface, 1);
}

static void global_remove(void *data, struct wl_registry *registry, uint32_t name) {}

static const struct wl_registry_listener listener = {global, global_remove};

static uint32_t now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint32_t)(t.tv_sec * 1000 + t.tv_nsec / 1000000);
}

int main(void) {
    struct wl_display *display = wl_display_connect(NULL);
    if (!display) {
        fprintf(stderr, "pointer: no Wayland display\n");
        return 2;
    }
    struct wl_registry *registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &listener, NULL);
    wl_display_roundtrip(display);
    if (!manager) {
        fprintf(stderr, "pointer: this compositor has no wlr-virtual-pointer\n");
        return 2;
    }
    struct zwlr_virtual_pointer_v1 *pointer = zwlr_virtual_pointer_manager_v1_create_virtual_pointer(manager, NULL);
    wl_display_roundtrip(display);
    puts("ok");
    fflush(stdout);

    char line[128];
    while (fgets(line, sizeof line, stdin)) {
        unsigned x, y, w, h;
        if (sscanf(line, "m %u %u %u %u", &x, &y, &w, &h) == 4)
            zwlr_virtual_pointer_v1_motion_absolute(pointer, now(), x, y, w, h);
        else if (line[0] == 'd' || line[0] == 'u')
            zwlr_virtual_pointer_v1_button(pointer, now(), LEFT_BUTTON,
                                           line[0] == 'd' ? WL_POINTER_BUTTON_STATE_PRESSED : WL_POINTER_BUTTON_STATE_RELEASED);
        else {
            puts("what?");
            fflush(stdout);
            continue;
        }
        zwlr_virtual_pointer_v1_frame(pointer);
        wl_display_roundtrip(display);
        puts("ok");
        fflush(stdout);
    }
    return 0;
}
