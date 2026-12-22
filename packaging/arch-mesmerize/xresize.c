/* SPDX-License-Identifier: GPL-3.0-only
 * xresize WIDTH HEIGHT
 * Test helper for the nested stacks: resizes every mapped top-level window on $DISPLAY (there is no
 * window manager there, only the nested cosmic-comp's X11 window) to WIDTH x HEIGHT at 0,0.
 * Build: gcc -O2 -o xresize xresize.c $(pkg-config --cflags --libs xcb)
 */
#include <xcb/xcb.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    if (argc != 3) { fprintf(stderr, "usage: xresize WIDTH HEIGHT\n"); return 2; }
    uint32_t values[4] = { 0, 0, (uint32_t)atoi(argv[1]), (uint32_t)atoi(argv[2]) };
    xcb_connection_t *c = xcb_connect(NULL, NULL);
    if (xcb_connection_has_error(c)) { fprintf(stderr, "cannot open $DISPLAY\n"); return 1; }
    xcb_screen_t *screen = xcb_setup_roots_iterator(xcb_get_setup(c)).data;
    xcb_query_tree_reply_t *tree = xcb_query_tree_reply(c, xcb_query_tree(c, screen->root), NULL);
    if (!tree) { fprintf(stderr, "query_tree failed\n"); return 1; }
    xcb_window_t *children = xcb_query_tree_children(tree);
    int n = 0;
    for (int i = 0; i < xcb_query_tree_children_length(tree); i++) {
        xcb_get_window_attributes_reply_t *a =
            xcb_get_window_attributes_reply(c, xcb_get_window_attributes(c, children[i]), NULL);
        if (a && a->map_state == XCB_MAP_STATE_VIEWABLE) {
            xcb_configure_window(c, children[i],
                                 XCB_CONFIG_WINDOW_X | XCB_CONFIG_WINDOW_Y | XCB_CONFIG_WINDOW_WIDTH |
                                     XCB_CONFIG_WINDOW_HEIGHT,
                                 values);
            n++;
        }
        free(a);
    }
    free(tree);
    xcb_flush(c);
    xcb_disconnect(c);
    printf("resized %d window(s) to %ux%u\n", n, values[2], values[3]);
    return n ? 0 : 1;
}
