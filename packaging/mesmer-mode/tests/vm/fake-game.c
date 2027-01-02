// fake-game SEEN SECONDS : behaves like the real ones do. Many busy threads that ask for every core themselves (Unreal does
// that, and so escapes a pinned process), new threads all the time, and a helper in a session of its own, as wineserver.
// SEEN gets one letter per core: x where one of its threads ever ran.
#define _GNU_SOURCE
#include <fcntl.h>
#include <pthread.h>
#include <sched.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
static char *seen;
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }
static void *work(void *length) {
  cpu_set_t all; memset(&all, 0xff, sizeof all); sched_setaffinity(0, sizeof all, &all);
  for (double end = now() + *(double *)length; now() < end;) seen[sched_getcpu()] = 'x';
  return 0;
}
int main(int n, char **a) {
  (void)n;
  int cores = sysconf(_SC_NPROCESSORS_CONF), f = open(a[1], O_RDWR | O_CREAT | O_TRUNC, 0644);
  if (ftruncate(f, cores)) return 2;
  seen = mmap(0, cores, PROT_READ | PROT_WRITE, MAP_SHARED, f, 0); memset(seen, '.', cores);
  static double whole, blink = .03; whole = atof(a[2]);
  if (!fork()) { setsid(); work(&whole); _exit(0); }
  pthread_t t;
  for (int i = 0; i < 12; i++) pthread_create(&t, 0, work, &whole);
  for (double end = now() + whole; now() < end; usleep(20000)) { pthread_create(&t, 0, work, &blink); pthread_detach(t); }
  return 7;
}
