// pretend FILE [speed]: the program Mesmer Mode asks to keep the screen on, or (speed, as root) the one it asks for full speed. FILE has an
// x while it holds a promise. With "pidfd CALL PID": calls GameMode's CALL with two pidfds of PID and prints the answer.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <systemd/sd-bus.h>
#include <unistd.h>
static char who[64]; static int cookies; static const char *file;
static void show(void) { FILE *f = fopen(file, "w"); if (*who) fputc('x', f); fclose(f); }
static int inhibit(sd_bus_message *m, void *u, sd_bus_error *e) { (void)u, (void)e; snprintf(who, sizeof who, "%s", sd_bus_message_get_sender(m)); show(); return sd_bus_reply_method_return(m, "u", ++cookies); }
static int uninhibit(sd_bus_message *m, void *u, sd_bus_error *e) { (void)u, (void)e; *who = 0; show(); return sd_bus_reply_method_return(m, ""); }
static int hold(sd_bus_message *m, void *u, sd_bus_error *e) { const char *profile; sd_bus_message_read(m, "s", &profile); return strcmp(profile, "performance") ? sd_bus_reply_method_errorf(m, "no.such", "%s", profile) : inhibit(m, u, e); }
static int active(sd_bus *b, const char *p, const char *i, const char *n, sd_bus_message *m, void *u, sd_bus_error *e) { (void)b, (void)p, (void)i, (void)n, (void)u, (void)e; return sd_bus_message_append(m, "s", *who ? "performance" : "balanced"); }
static int left(sd_bus_message *m, void *u, sd_bus_error *e) { (void)u, (void)e; const char *n, *o, *w; if (sd_bus_message_read(m, "sss", &n, &o, &w) >= 0 && !strcmp(n, who) && !*w) { *who = 0; show(); } return 0; }
static const sd_bus_vtable saver[] = { SD_BUS_VTABLE_START(0), SD_BUS_METHOD("Inhibit", "ss", "u", inhibit, SD_BUS_VTABLE_UNPRIVILEGED), SD_BUS_METHOD("UnInhibit", "u", "", uninhibit, SD_BUS_VTABLE_UNPRIVILEGED), SD_BUS_VTABLE_END };
static const sd_bus_vtable speed[] = { SD_BUS_VTABLE_START(0), SD_BUS_METHOD("HoldProfile", "sss", "u", hold, SD_BUS_VTABLE_UNPRIVILEGED), SD_BUS_METHOD("ReleaseProfile", "u", "", uninhibit, SD_BUS_VTABLE_UNPRIVILEGED), SD_BUS_PROPERTY("ActiveProfile", "s", active, 0, 0), SD_BUS_VTABLE_END };
int main(int n, char **a) {
  sd_bus *bus; if ((n == 3 ? sd_bus_open_system(&bus) : sd_bus_open_user(&bus)) < 0) return 1;
  if (n > 3) {
    sd_bus_message *r; sd_bus_error e = SD_BUS_ERROR_NULL; int answer, fd = syscall(SYS_pidfd_open, atoi(a[3]), 0);
    if (sd_bus_call_method(bus, "com.feralinteractive.GameMode", "/com/feralinteractive/GameMode", "com.feralinteractive.GameMode", a[2], &e, &r, "hh", fd, fd) < 0) { puts(e.message); return 1; }
    sd_bus_message_read(r, "i", &answer); printf("%d\n", answer); return 0;
  }
  file = a[1]; show();
  const char *name = n == 3 ? "org.freedesktop.UPower.PowerProfiles" : "org.freedesktop.ScreenSaver";
  sd_bus_add_object_vtable(bus, 0, n == 3 ? "/org/freedesktop/UPower/PowerProfiles" : "/org/freedesktop/ScreenSaver", name, n == 3 ? speed : saver, 0);
  sd_bus_match_signal(bus, 0, "org.freedesktop.DBus", 0, "org.freedesktop.DBus", "NameOwnerChanged", left, 0);
  if (sd_bus_request_name(bus, name, 0) < 0) return 1;
  for (;;) { int r = sd_bus_process(bus, 0); if (r < 0) return 1; if (!r) sd_bus_wait(bus, -1); }
}
