/* SPDX-License-Identifier: GPL-3.0-only
 * eikeys ACTION...
 * Test helper for a nested cosmic-comp on a PRIVATE session bus (like eipointer): takes the bus name
 * cosmic-comp allows (com.system76.CosmicOSK), asks it for an EI sender socket with keyboard and
 * pointer devices, and runs the actions in order:
 *   move X Y        absolute pointer to X,Y (logical)
 *   press | release left button down / up (press, move, release = a drag selection)
 *   key COMBO       e.g. ctrl+v, ctrl+shift+c, shift+F1, enter, escape, a
 *   type TEXT       letters, digits, space and - = . , / ; ' (US layout); one token
 *   wait SECONDS
 * Never point it at the real session bus: it refuses unless MZ_PRIVATE_BUS=1.
 * Copy with a super modifier (Mesmerize dist-local/tile29, 29 Dec 2026): key super+y holds the Super key.
 * Build: gcc -O2 -o eikeys eikeys.c $(pkg-config --cflags --libs libei-1.0 libsystemd)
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

static struct ei *ei;
static struct ei_device *ptr, *kbd;

static double now_s(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }

static void pump(double seconds) {
    double end = now_s() + seconds;
    do {
        struct pollfd p = { .fd = ei_get_fd(ei), .events = POLLIN };
        poll(&p, 1, 10);
        ei_dispatch(ei);
        struct ei_event *ev;
        while ((ev = ei_get_event(ei))) ei_event_unref(ev);
    } while (now_s() < end);
}

static int keycode(const char *name, int *shift) {
    static const char *letters = "abcdefghijklmnopqrstuvwxyz";
    static const int lc[] = { KEY_A, KEY_B, KEY_C, KEY_D, KEY_E, KEY_F, KEY_G, KEY_H, KEY_I, KEY_J, KEY_K,
        KEY_L, KEY_M, KEY_N, KEY_O, KEY_P, KEY_Q, KEY_R, KEY_S, KEY_T, KEY_U, KEY_V, KEY_W, KEY_X, KEY_Y, KEY_Z };
    static const int dc[] = { KEY_0, KEY_1, KEY_2, KEY_3, KEY_4, KEY_5, KEY_6, KEY_7, KEY_8, KEY_9 };
    *shift = 0;
    if (strlen(name) == 1) {
        char c = name[0];
        if (c >= 'A' && c <= 'Z') { *shift = 1; c = c - 'A' + 'a'; }
        const char *l = strchr(letters, c);
        if (l && c) return lc[l - letters];
        if (c >= '0' && c <= '9') return dc[c - '0'];
        switch (c) {
        case ' ': return KEY_SPACE; case '-': return KEY_MINUS; case '=': return KEY_EQUAL;
        case '.': return KEY_DOT; case ',': return KEY_COMMA; case '/': return KEY_SLASH;
        case ';': return KEY_SEMICOLON; case '\'': return KEY_APOSTROPHE;
        case '_': *shift = 1; return KEY_MINUS;
        }
        return -1;
    }
    if (!strcmp(name, "enter")) return KEY_ENTER;
    if (!strcmp(name, "escape")) return KEY_ESC;
    if (!strcmp(name, "space")) return KEY_SPACE;
    if (!strcmp(name, "tab")) return KEY_TAB;
    if (!strcmp(name, "backspace")) return KEY_BACKSPACE;
    if (name[0] == 'F' && atoi(name + 1) >= 1 && atoi(name + 1) <= 10) return KEY_F1 + atoi(name + 1) - 1;
    return -1;
}

static void tap(int code, int ctrl, int shift) {
    if (ctrl) { ei_device_keyboard_key(kbd, KEY_LEFTCTRL, true); ei_device_frame(kbd, ei_now(ei)); }
    if (shift) { ei_device_keyboard_key(kbd, KEY_LEFTSHIFT, true); ei_device_frame(kbd, ei_now(ei)); }
    pump(0.02);
    ei_device_keyboard_key(kbd, code, true); ei_device_frame(kbd, ei_now(ei)); pump(0.03);
    ei_device_keyboard_key(kbd, code, false); ei_device_frame(kbd, ei_now(ei)); pump(0.02);
    if (shift) { ei_device_keyboard_key(kbd, KEY_LEFTSHIFT, false); ei_device_frame(kbd, ei_now(ei)); }
    if (ctrl) { ei_device_keyboard_key(kbd, KEY_LEFTCTRL, false); ei_device_frame(kbd, ei_now(ei)); }
    pump(0.04);
}

static int combo(const char *spec) {
    char buf[64]; snprintf(buf, sizeof buf, "%s", spec);
    int ctrl = 0, shift = 0, sup = 0, code = -1, s;
    for (char *tok = strtok(buf, "+"); tok; tok = strtok(NULL, "+")) {
        if (!strcmp(tok, "ctrl")) ctrl = 1;
        else if (!strcmp(tok, "super")) sup = 1;
        else if (!strcmp(tok, "shift")) shift = 1;
        else { code = keycode(tok, &s); shift |= s; }
    }
    if (code < 0) { fprintf(stderr, "unknown key %s\n", spec); return 1; }
    if (sup) { ei_device_keyboard_key(kbd, KEY_LEFTMETA, true); ei_device_frame(kbd, ei_now(ei)); pump(0.02); }
    tap(code, ctrl, shift);
    if (sup) { ei_device_keyboard_key(kbd, KEY_LEFTMETA, false); ei_device_frame(kbd, ei_now(ei)); pump(0.02); }
    printf("key %s\n", spec);
    return 0;
}

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: eikeys ACTION...\n"); return 2; }
    if (!getenv("DBUS_SESSION_BUS_ADDRESS") || !getenv("MZ_PRIVATE_BUS")) {
        fprintf(stderr, "refusing: set MZ_PRIVATE_BUS=1 on a private bus\n"); return 2;
    }
    sd_bus *bus = NULL; sd_bus_error err = SD_BUS_ERROR_NULL; sd_bus_message *reply = NULL;
    int r = sd_bus_open_user(&bus);
    if (r < 0) { fprintf(stderr, "bus: %s\n", strerror(-r)); return 1; }
    if ((r = sd_bus_request_name(bus, "com.system76.CosmicOSK", 0)) < 0) { fprintf(stderr, "request_name: %s\n", strerror(-r)); return 1; }
    r = sd_bus_call_method(bus, "com.system76.CosmicComp", "/com/system76/CosmicComp/Ei",
                           "com.system76.CosmicComp.Ei", "GetSenderSocket", &err, &reply, "u", 3u);
    if (r < 0) { fprintf(stderr, "GetSenderSocket: %s\n", err.message ? err.message : strerror(-r)); return 1; }
    int fd; sd_bus_message_read(reply, "h", &fd); fd = dup(fd); sd_bus_message_unref(reply);
    ei = ei_new_sender(NULL);
    ei_configure_name(ei, "mz-keys-test");
    if ((r = ei_setup_backend_fd(ei, fd)) < 0) { fprintf(stderr, "ei setup: %s\n", strerror(-r)); return 1; }
    uint32_t seq = 1; double deadline = now_s() + 10;
    while (!(ptr && kbd)) {
        if (now_s() > deadline) { fprintf(stderr, "devices missing (pointer %d keyboard %d)\n", !!ptr, !!kbd); return 1; }
        struct pollfd p = { .fd = ei_get_fd(ei), .events = POLLIN };
        poll(&p, 1, 100);
        ei_dispatch(ei);
        struct ei_event *ev;
        while ((ev = ei_get_event(ei))) {
            enum ei_event_type t = ei_event_get_type(ev);
            if (t == EI_EVENT_SEAT_ADDED) {
                ei_seat_bind_capabilities(ei_event_get_seat(ev), EI_DEVICE_CAP_POINTER_ABSOLUTE,
                                          EI_DEVICE_CAP_BUTTON, EI_DEVICE_CAP_KEYBOARD, NULL);
            } else if (t == EI_EVENT_DEVICE_RESUMED) {
                struct ei_device *d = ei_event_get_device(ev);
                if (!ptr && ei_device_has_capability(d, EI_DEVICE_CAP_POINTER_ABSOLUTE)) {
                    ptr = ei_device_ref(d); ei_device_start_emulating(ptr, seq++);
                } else if (!kbd && ei_device_has_capability(d, EI_DEVICE_CAP_KEYBOARD)) {
                    kbd = ei_device_ref(d); ei_device_start_emulating(kbd, seq++);
                }
            } else if (t == EI_EVENT_DISCONNECT) {
                fprintf(stderr, "EI disconnected\n"); return 1;
            }
            ei_event_unref(ev);
        }
    }
    printf("pointer '%s' button %d, keyboard '%s'\n", ei_device_get_name(ptr),
           ei_device_has_capability(ptr, EI_DEVICE_CAP_BUTTON), ei_device_get_name(kbd));
    pump(0.2);
    for (int i = 1; i < argc; i++) {
        const char *a = argv[i];
        if (!strcmp(a, "move") && i + 2 < argc) {
            double x = atof(argv[i + 1]), y = atof(argv[i + 2]); i += 2;
            ei_device_pointer_motion_absolute(ptr, x, y); ei_device_frame(ptr, ei_now(ei)); pump(0.05);
            printf("move %.0f,%.0f\n", x, y);
        } else if (!strcmp(a, "press") || !strcmp(a, "release")) {
            ei_device_button_button(ptr, BTN_LEFT, a[0] == 'p'); ei_device_frame(ptr, ei_now(ei)); pump(0.08);
            printf("%s\n", a);
        } else if (!strcmp(a, "key") && i + 1 < argc) {
            if (combo(argv[++i])) return 1;
        } else if (!strcmp(a, "type") && i + 1 < argc) {
            const char *text = argv[++i];
            for (const char *c = text; *c; c++) {
                char one[2] = { *c, 0 }; int shift, code = keycode(one, &shift);
                if (code < 0) { fprintf(stderr, "cannot type '%c'\n", *c); return 1; }
                tap(code, 0, shift);
            }
            printf("typed %s\n", text);
        } else if (!strcmp(a, "wait") && i + 1 < argc) {
            pump(atof(argv[++i]));
        } else {
            fprintf(stderr, "bad action %s\n", a); return 1;
        }
        fflush(stdout);
    }
    pump(0.2);
    ei_device_stop_emulating(ptr); ei_device_stop_emulating(kbd);
    ei_device_unref(ptr); ei_device_unref(kbd); ei_unref(ei); sd_bus_unref(bus);
    return 0;
}
