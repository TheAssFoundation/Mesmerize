/* mesmerize-widgets-feed WORD... : says the words to `mesmerize-widgets watch` and prints what comes back.
 *   sub NAME          one line of JSON now and at every change, until this ends (eww's deflisten)
 *   do ID WHAT ...    a button was pressed
 * One tiny program per running widget instead of a Python each. SPDX-License-Identifier: GPL-3.0-only */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>
#include <time.h>

int main(int n, char **word) {
  struct sockaddr_un at = {.sun_family = AF_UNIX};
  const char *own = getenv("MESMERIZE_WIDGETS_SOCKET"), *run = getenv("XDG_RUNTIME_DIR");
  if (own) snprintf(at.sun_path, sizeof at.sun_path, "%s", own);
  else snprintf(at.sun_path, sizeof at.sun_path, "%s/mesmerize-widgets/socket", run ? run : "/nonexistent");
  int s = -1;
  for (int i = 0; i < 50; i++) {        /* at login eww may be a moment earlier than the other side */
    s = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
    if (!connect(s, (struct sockaddr *)&at, sizeof at)) break;
    close(s); s = -1;
    nanosleep(&(struct timespec){0, 100000000}, NULL);
  }
  if (s < 0) { fprintf(stderr, "mesmerize-widgets watch is not running\n"); return 1; }
  char text[4096]; size_t have = 0;
  for (int i = 1; i < n; i++) {
    size_t l = strlen(word[i]);
    if (have + l + 1 >= sizeof text) return 2;
    memcpy(text + have, word[i], l); have += l;
    text[have++] = i + 1 < n ? '\t' : '\n';
  }
  if (write(s, text, have) != (ssize_t)have) return 1;
  char part[65536]; ssize_t got;
  while ((got = read(s, part, sizeof part)) > 0)
    for (ssize_t done = 0, w; done < got; done += w) if ((w = write(1, part + done, got - done)) <= 0) return 0;
  return 0;
}
