/* SPDX-License-Identifier: GPL-3.0-only
 * eipointer X Y HOLD_SECONDS
 * Test helper for a nested cosmic-comp on a PRIVATE session bus: takes a bus
 * name cosmic-comp allows (com.system76.CosmicOSK), asks it for an EI sender
 * socket (com.system76.CosmicComp.Ei.GetSenderSocket, pointer devices), and
 * moves the virtual absolute pointer to X,Y (logical), then 8 px right/down,
 * and keeps the device for HOLD_SECONDS. Never point it at the real session bus.
 * Optional, for UI tests: MZ_SCROLL=DY scrolls by DY logical pixels there first,
 * MZ_CLICK=1 then clicks the left button there (MZ_CLICK=right: the right button).
 * Build: gcc -O2 -o eipointer eipointer.c $(pkg-config --cflags --libs libei-1.0 libsystemd)
 */
#include <libei.h>
#include <linux/input-event-codes.h>
#include <systemd/sd-bus.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static double now_s(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }

int main(int argc, char **argv) {
    if (argc != 4) { fprintf(stderr, "usage: eipointer X Y HOLD_SECONDS\n"); return 2; }
    double x = atof(argv[1]), y = atof(argv[2]), hold = atof(argv[3]);
    const char *addr = getenv("DBUS_SESSION_BUS_ADDRESS");
    if (!addr || !getenv("MZ_PRIVATE_BUS")) { fprintf(stderr, "refusing: set MZ_PRIVATE_BUS=1 on a private bus\n"); return 2; }
    sd_bus *bus = NULL; sd_bus_error err = SD_BUS_ERROR_NULL; sd_bus_message *reply = NULL;
    int r = sd_bus_open_user(&bus);
    if (r < 0) { fprintf(stderr, "bus: %s\n", strerror(-r)); return 1; }
    r = sd_bus_request_name(bus, "com.system76.CosmicOSK", 0);
    if (r < 0) { fprintf(stderr, "request_name: %s\n", strerror(-r)); return 1; }
    r = sd_bus_call_method(bus, "com.system76.CosmicComp", "/com/system76/CosmicComp/Ei",
                           "com.system76.CosmicComp.Ei", "GetSenderSocket", &err, &reply, "u", 2u);
    if (r < 0) { fprintf(stderr, "GetSenderSocket: %s\n", err.message ? err.message : strerror(-r)); return 1; }
    int fd; sd_bus_message_read(reply, "h", &fd); fd = dup(fd); sd_bus_message_unref(reply);
    struct ei *ei = ei_new_sender(NULL);
    ei_configure_name(ei, "mz-cursor-test");
    if ((r = ei_setup_backend_fd(ei, fd)) < 0) { fprintf(stderr, "ei setup: %s\n", strerror(-r)); return 1; }
    struct ei_device *abs = NULL; int moved = 0; uint32_t seq = 1;
    double deadline = now_s() + 10, end = 0;
    while (1) {
        double t = now_s();
        if (!moved && t > deadline) { fprintf(stderr, "no absolute pointer device\n"); return 1; }
        if (moved && t > end) break;
        struct pollfd p = { .fd = ei_get_fd(ei), .events = POLLIN };
        poll(&p, 1, 100);
        ei_dispatch(ei);
        struct ei_event *ev;
        while ((ev = ei_get_event(ei))) {
            switch (ei_event_get_type(ev)) {
            case EI_EVENT_SEAT_ADDED:
                ei_seat_bind_capabilities(ei_event_get_seat(ev), EI_DEVICE_CAP_POINTER_ABSOLUTE,
                                          EI_DEVICE_CAP_BUTTON, EI_DEVICE_CAP_SCROLL, NULL);
                break;
            case EI_EVENT_DEVICE_RESUMED: {
                struct ei_device *d = ei_event_get_device(ev);
                if (!moved && ei_device_has_capability(d, EI_DEVICE_CAP_POINTER_ABSOLUTE)) {
                    abs = ei_device_ref(d);
                    ei_device_start_emulating(abs, seq++);
                    ei_device_pointer_motion_absolute(abs, x, y);
                    ei_device_frame(abs, ei_now(ei));
                    ei_device_pointer_motion_absolute(abs, x + 8, y + 8);
                    ei_device_frame(abs, ei_now(ei));
                    const char *scroll = getenv("MZ_SCROLL");
                    if (scroll && ei_device_has_capability(abs, EI_DEVICE_CAP_SCROLL)) {
                        double dy = atof(scroll);
                        for (int i = 0; i < 20; i++) {
                            ei_device_scroll_delta(abs, 0, dy / 20);
                            ei_device_frame(abs, ei_now(ei));
                        }
                        ei_device_scroll_stop(abs, false, true);
                        ei_device_frame(abs, ei_now(ei));
                        printf("scrolled %.0f\n", dy);
                    } else if (scroll) {
                        fprintf(stderr, "device cannot scroll\n");
                    }
                    if (getenv("MZ_CLICK") && ei_device_has_capability(abs, EI_DEVICE_CAP_BUTTON)) {
                        int button = strcmp(getenv("MZ_CLICK"), "right") == 0 ? BTN_RIGHT : BTN_LEFT;
                        ei_device_button_button(abs, button, true);
                        ei_device_frame(abs, ei_now(ei));
                        ei_device_button_button(abs, button, false);
                        ei_device_frame(abs, ei_now(ei));
                        printf("clicked\n");
                    } else if (getenv("MZ_CLICK")) {
                        fprintf(stderr, "device has no buttons\n");
                    }
                    ei_device_stop_emulating(abs);
                    printf("moved to %.0f,%.0f via EI device '%s'\n", x + 8, y + 8, ei_device_get_name(abs));
                    fflush(stdout);
                    moved = 1; end = now_s() + hold;
                }
                break;
            }
            case EI_EVENT_DISCONNECT:
                fprintf(stderr, "EI disconnected\n"); return 1;
            default: break;
            }
            ei_event_unref(ev);
        }
    }
    if (abs) ei_device_unref(abs);
    ei_unref(ei); sd_bus_unref(bus);
    return 0;
}
