/* SPDX-License-Identifier: GPL-3.0-or-later
 * Checks the Mesmerize readline default against the library it is linked with:
 *   1. after rl_initialize(), Ctrl+V in the emacs (and vi insertion) keymap is an empty macro, not quoted-insert;
 *   2. an inputrc can still bind Ctrl+V (here back to quoted-insert).
 * Build: cc -o ctrl-v-default ctrl-v-default.c -lreadline   (or -I/-L against a build tree)
 * Run:   INPUTRC=/dev/null TERM=dumb ./ctrl-v-default OVERRIDE_INPUTRC
 * Prints one line per check and exits 1 on any failure.
 */
#include <stdio.h>
#include <string.h>
#include <readline/readline.h>

static int fails;

static void expect(const char *what, int ok) {
    printf("%s %s\n", ok ? "ok  " : "FAIL", what);
    if (!ok) fails++;
}

static void check_empty_macro(const char *name, Keymap map) {
    int type = -1;
    rl_command_func_t *f = rl_function_of_keyseq("\026", map, &type);
    char what[128];
    snprintf(what, sizeof what, "%s: Ctrl+V is an empty macro (type %d)", name, type);
    expect(what, type == ISMACR && f && ((const char *)f)[0] == '\0');
}

int main(int argc, char **argv) {
    if (argc != 2) { fprintf(stderr, "usage: ctrl-v-default OVERRIDE_INPUTRC\n"); return 2; }
    rl_instream = fopen("/dev/null", "r");
    rl_outstream = fopen("/dev/null", "w");
    rl_initialize();
    printf("readline %s\n", rl_library_version);
    check_empty_macro("emacs", emacs_standard_keymap);
    check_empty_macro("vi insertion", rl_get_keymap_by_name("vi-insert"));
    int type = -1;
    rl_command_func_t *q = rl_function_of_keyseq("\021", emacs_standard_keymap, &type);
    expect("emacs: Ctrl+Q is still quoted-insert", type == ISFUNC && q == rl_quoted_insert);
    rl_read_init_file(argv[1]);
    q = rl_function_of_keyseq("\026", emacs_standard_keymap, &type);
    expect("an inputrc can bind Ctrl+V back to quoted-insert", type == ISFUNC && q == rl_quoted_insert);
    return fails ? 1 : 0;
}
