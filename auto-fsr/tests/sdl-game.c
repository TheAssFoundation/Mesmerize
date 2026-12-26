// What a game does: fullscreen at a resolution of its own (SDL3, Wayland or X11 by SDL_VIDEO_DRIVER). usage: sdl-game WIDTH HEIGHT SECONDS
// MIT licence, see ../LICENSE.
#include <SDL3/SDL.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
int main(int c, char **v) { if (c < 4) return 2; int w = atoi(v[1]), h = atoi(v[2]); double secs = atof(v[3]); if (!SDL_Init(SDL_INIT_VIDEO)) return puts(SDL_GetError()), 1;
  SDL_DisplayMode m; bool has = SDL_GetClosestFullscreenDisplayMode(SDL_GetPrimaryDisplay(), w, h, 0, true, &m); printf("%s, mode %s %dx%d\n", SDL_GetCurrentVideoDriver(), has ? "found" : "missing", has ? m.w : 0, has ? m.h : 0);
  SDL_Window *win = SDL_CreateWindow("sdl game", w, h, SDL_WINDOW_FULLSCREEN); if (has) SDL_SetWindowFullscreenMode(win, &m); SDL_SyncWindow(win); SDL_Renderer *r = SDL_CreateRenderer(win, NULL); if (!r) return puts(SDL_GetError()), 1; SDL_SetRenderVSync(r, 1); double t0 = SDL_GetTicks() / 1e3, t; int n = 0;
  while ((t = SDL_GetTicks() / 1e3 - t0) < secs) { SDL_Event e; while (SDL_PollEvent(&e)) { if (e.type == SDL_EVENT_QUIT) secs = 0; if (e.type == SDL_EVENT_MOUSE_MOTION) printf("mouse %.0f %.0f\n", e.motion.x, e.motion.y), fflush(stdout); } SDL_SetRenderDrawColor(r, 24, 32, 48, 255); SDL_RenderClear(r);
    for (int i = 0; i < 60; i++) { float a = i * .7f + t * .6f, cx = w * (.5f + .42f * cosf(a * .37f + i)), cy = h * (.5f + .42f * sinf(a * .53f + i * 2)), s = 20 + i; SDL_FColor k = {.4f + .5f * (i % 3) / 2, .3f + .6f * (i % 5) / 4, .9f - .6f * (i % 4) / 3, 1}; SDL_Vertex q[3]; for (int j = 0; j < 3; j++) q[j] = (SDL_Vertex){{cx + s * cosf(a + j * 2.0944f), cy + s * sinf(a + j * 2.0944f)}, k, {0, 0}}; SDL_RenderGeometry(r, NULL, q, 3, NULL, 0); SDL_SetRenderDrawColor(r, 230, 230, 240, 255); SDL_RenderLine(r, cx, cy, w / 2, h / 2); }
    SDL_SetRenderScale(r, 2, 2); SDL_RenderDebugTextFormat(r, 20, 20, "AMMO 124 / 300   HEALTH 87   frame %d", n); SDL_SetRenderScale(r, 1, 1); SDL_RenderPresent(r); n++; }
  int pw, ph; SDL_GetWindowSizeInPixels(win, &pw, &ph); printf("%d frames, %.1f per second, picture %dx%d\n", n, n / t, pw, ph); return 0; }
