#!/usr/bin/bash
# test.sh GUARD.so: the guard ignores a repeated free, and changes nothing for a program without the fault.
set -euo pipefail
guard=$(realpath "$1"); t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cat > "$t/t.c" <<'C'
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
int main(int c, char **v) {
  (void)v; prctl(PR_SET_DUMPABLE, 0); // the expected abort must not leave a core dump in the journal
  enum { K = 20000 }; static char *b[K]; unsigned s = 1; // blocks freed and handed out again: contents must survive
  for (int r = 0; r < 60; r++) for (int i = 0; i < K; i++) { s = s * 1103515245u + 12345u; size_t n = 1 + (s >> 16) % 600;
    if (b[i]) { if (b[i][0] != (char)i) return 2; if (s & 1) { free(b[i]); b[i] = 0; continue; } b[i] = realloc(b[i], n); }
    else b[i] = (s & 2) ? calloc(1, n) : malloc(n);
    if (b[i]) memset(b[i], (char)i, n); }
  void *al; if (posix_memalign(&al, 64, 1000)) return 3; free(al);
  char *d = malloc(8); strcpy(d, "A4"); char *big = malloc(5000); free(big); free(d);
  void (*volatile again)(void *) = free;
  if (c > 1) { again(d); again(big); } // the fault
  puts("clean exit"); return 0;
}
C
gcc -O1 -fno-builtin -o "$t/t" "$t/t.c"
cd "$t"
test "$(./t)" = "clean exit"
if ./t fault >/dev/null 2>&1; then echo "the fault did not abort without the guard: test proves nothing"; exit 1; fi
test "$(LD_PRELOAD=$guard ./t)" = "clean exit"
test "$(LD_PRELOAD=$guard ./t fault 2>err)" = "clean exit"
test "$(grep -c 'free-guard: ignored a second free' err)" = 2
echo "free-guard: 4 checks passed"
