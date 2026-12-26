// free-guard: makes a second free() of the same block a no-op, for one closed program that cannot be repaired.
//
// Canon's cnrsdrvsfp (UFR II LT driver 5.10) frees one 8-byte option value twice while it tidies up at the end of
// every print job. glibc notices, prints "double free or corruption (!prev)" and aborts the program: a core dump per
// job, although the page data is already written. This library is loaded into that one program only (see the
// cnrsdrvsfp wrapper). It remembers which blocks are currently freed and ignores a repeated free of one of them,
// which is what a correct program would have done. Nothing of Canon's is changed.
//
// Written for Mesmerize, GPL-3.0-only.
#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

extern void *__libc_malloc(size_t);
extern void __libc_free(void *);
extern void *__libc_calloc(size_t, size_t);
extern void *__libc_realloc(void *, size_t);
extern void *__libc_memalign(size_t, size_t);

// Open-addressing set of freed blocks that have not been handed out again. GONE marks a removed entry.
#define SLOTS (1u << 18)
#define GONE ((uintptr_t)1)
static uintptr_t freed[SLOTS];
static unsigned used; // filled slots including GONE ones
static unsigned long ignored;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;

static unsigned start(uintptr_t p) { return (unsigned)((p >> 4) * 2654435761u) & (SLOTS - 1); }

// Is p in the set? With take, remove it.
static int known(uintptr_t p, int take) {
  for (unsigned i = start(p); freed[i]; i = (i + 1) & (SLOTS - 1))
    if (freed[i] == p) {
      if (take) freed[i] = GONE;
      return 1;
    }
  return 0;
}

static void remember(uintptr_t p) {
  if (used >= SLOTS / 2) { // full of history: forget it all (old blocks lose the protection, nothing else changes)
    memset(freed, 0, sizeof freed);
    used = 0;
  }
  unsigned i = start(p);
  while (freed[i] > GONE) i = (i + 1) & (SLOTS - 1);
  if (!freed[i]) used++;
  freed[i] = p;
}

// A block handed out by the allocator is no longer "freed".
static void *out(void *p) {
  if (p) {
    pthread_mutex_lock(&lock);
    known((uintptr_t)p, 1);
    pthread_mutex_unlock(&lock);
  }
  return p;
}

void free(void *p) {
  if (!p) return;
  pthread_mutex_lock(&lock);
  int again = known((uintptr_t)p, 0);
  if (again) ignored++; else remember((uintptr_t)p);
  pthread_mutex_unlock(&lock);
  if (again) {
    char line[96]; // CUPS files a line starting with DEBUG: under its debug level
    int n = snprintf(line, sizeof line, "DEBUG: free-guard: ignored a second free of %p\n", p);
    if (n > 0 && write(2, line, (size_t)n) < 0) {}
    return;
  }
  __libc_free(p);
}

void *malloc(size_t n) { return out(__libc_malloc(n)); }
void *calloc(size_t a, size_t b) { return out(__libc_calloc(a, b)); }
void *memalign(size_t a, size_t n) { return out(__libc_memalign(a, n)); }
void *aligned_alloc(size_t a, size_t n) { return out(__libc_memalign(a, n)); }
void *valloc(size_t n) { return out(__libc_memalign((size_t)sysconf(_SC_PAGESIZE), n)); }

int posix_memalign(void **where, size_t a, size_t n) {
  if (a % sizeof(void *) || (a & (a - 1)) || !a) return EINVAL;
  void *p = __libc_memalign(a, n);
  if (!p) return ENOMEM;
  *where = out(p);
  return 0;
}

void *realloc(void *p, size_t n) {
  if (!p) return out(__libc_malloc(n));
  pthread_mutex_lock(&lock);
  int again = known((uintptr_t)p, 0);
  pthread_mutex_unlock(&lock);
  if (again) return out(__libc_malloc(n)); // growing a freed block: give a fresh one instead of corrupting the heap
  void *q = __libc_realloc(p, n);
  if (n == 0 && !q) { // acted as free
    pthread_mutex_lock(&lock); remember((uintptr_t)p); pthread_mutex_unlock(&lock);
    return q;
  }
  if (q && q != p) { pthread_mutex_lock(&lock); remember((uintptr_t)p); pthread_mutex_unlock(&lock); }
  return out(q);
}
