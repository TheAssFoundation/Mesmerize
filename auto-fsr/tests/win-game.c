// What a Windows game does: change the resolution, a window of that size, Direct3D 11 (through DXVK under Proton).
// usage: win-game.exe WIDTH HEIGHT SECONDS [1: HDR10, 2: scRGB]
// No C library: built with clang alone, see build-win.sh. MIT licence, see ../LICENSE.
typedef void *H; typedef unsigned U; typedef long long L; typedef unsigned long long UL; typedef unsigned short W;
typedef struct { U style; L(*proc)(H, U, UL, L); int a, b; H inst, icon, cur, bg; const char *menu, *cls; } WC; typedef struct { int l, t, r, b; } R; typedef struct { H h; U m; UL w; L l; U t; int x, y; } M;
typedef struct { char name[32]; W spec, drv, size, extra; U fields; int px, py; U orient, fixed; short color, duplex, yres, tt, collate; char form[32]; W log; U bpp, w, h, flags, freq, rest[8]; } DM;
#define I __declspec(dllimport)
I W RegisterClassA(const WC *); I H CreateWindowExA(U, const char *, const char *, U, int, int, int, int, H, H, H, H); I L DefWindowProcA(H, U, UL, L); I int PeekMessageA(M *, H, U, U, U); I L DispatchMessageA(const M *); I int ChangeDisplaySettingsA(DM *, U); I int GetSystemMetrics(int); I H GetDC(H); I int FillRect(H, const R *, H); I int GetClientRect(H, R *); I int ShowWindow(H, int); I int SetForegroundWindow(H); I int wsprintfA(char *, const char *, ...);
I H CreateSolidBrush(U); I int DeleteObject(H); I int TextOutA(H, int, int, const char *, int); I U GetTickCount(void); I void Sleep(U); I void ExitProcess(U); I char *GetCommandLineA(void); I H GetStdHandle(U); I int WriteFile(H, const void *, U, U *, void *); I H GetModuleHandleA(const char *);
typedef struct { U w, h, rn, rd, fmt, line, scale, count, quality, usage, buffers; H win; int windowed; U effect, flags; } SD; typedef struct { U l, t, f, r, b, k; } BOX;
I int D3D11CreateDeviceAndSwapChain(H, U, H, U, const U *, U, U, const SD *, H *, H *, U *, H *);
static const unsigned char TEX[16] = {0xf2, 0xaa, 0x15, 0x6f, 0x08, 0xd2, 0x89, 0x4e, 0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c}; // ID3D11Texture2D
static const unsigned char SC3[16] = {0xdb, 0x9b, 0xd9, 0x94, 0xf8, 0xf1, 0xb0, 0x4a, 0xb2, 0x36, 0x7d, 0xa0, 0x17, 0x0e, 0xda, 0xb1}; // IDXGISwapChain3
#define V(o, i) ((*(void ***)(o))[i])
static U px[1920]; static unsigned short px2[7680];
int _fltused; void *memset(void *p, int c, UL n) { volatile char *q = p; while (n--) *q++ = c; return p; }
static L proc(H h, U m, UL w, L l) { return DefWindowProcA(h, m, w, l); }
static int next(char **p) { while (**p && !(**p == ' ')) ++*p; while (**p == ' ') ++*p; int n = 0; while (**p >= '0' && **p <= '9') n = n * 10 + *(*p)++ - '0'; return n; }
static void say(const char *f, int a, int b, int c) { char s[200]; U n = wsprintfA(s, f, a, b, c), o; WriteFile(GetStdHandle(-11), s, n, &o, 0); }
void start(void) { char *p = GetCommandLineA(); if (*p == '"') { p++; while (*p && *p != '"') p++; } int w = next(&p), h = next(&p), secs = next(&p), hdr = next(&p); DM d; memset(&d, 0, sizeof d); d.size = sizeof d; d.fields = 0x180000; d.w = w; d.h = h; int r = ChangeDisplaySettingsA(&d, 4); say("mode change %d, screen now %dx%d\n", r, GetSystemMetrics(0), GetSystemMetrics(1));
  WC c; memset(&c, 0, sizeof c); c.proc = proc; c.inst = GetModuleHandleA(0); c.cls = "win-game"; RegisterClassA(&c); H x = CreateWindowExA(8, "win-game", "win game", 0x90000000, 0, 0, w, h, 0, 0, c.inst, 0); ShowWindow(x, 5); SetForegroundWindow(x); SD sd; memset(&sd, 0, sizeof sd); sd.w = w; sd.h = h; sd.fmt = hdr == 2 ? 10 : hdr ? 24 : 28; sd.count = 1; sd.usage = 0x20; sd.buffers = 2; sd.win = x; sd.windowed = 1; sd.effect = 4; H sc = 0, dev = 0, cx = 0; int e = D3D11CreateDeviceAndSwapChain(0, 1, 0, 0, 0, 0, 7, &sd, &sc, &dev, 0, &cx); if (e < 0) { say("no Direct3D %x\n", e, 0, 0); ExitProcess(1); }
  if (hdr) { H s3 = 0; ((int (*)(H, const void *, H *))V(sc, 0))(sc, SC3, &s3); U ok = 0; if (s3) { ((int (*)(H, U, U *))V(s3, 37))(s3, hdr == 2 ? 1 : 12, &ok); say("HDR supported %d, set %x\n", ok, ((int (*)(H, U))V(s3, 38))(s3, hdr == 2 ? 1 : 12), 0); } }
  U t0 = GetTickCount(), n = 0;
  while (GetTickCount() - t0 < (U)secs * 1000) { M m; while (PeekMessageA(&m, 0, 0, 0, 1)) DispatchMessageA(&m); H bb = 0, rt = 0; ((int (*)(H, U, const void *, H *))V(sc, 9))(sc, 0, TEX, &bb); ((int (*)(H, H, void *, H *))V(dev, 9))(dev, bb, 0, &rt); float k[4] = {.06f, .12f, .19f, 1}; ((void (*)(H, H, const float *))V(cx, 50))(cx, rt, k);
    for (int i = 0; i < 400; i++) { U c = hdr ? (i % 3 ? 0xc0000000u | 300 << 20 | 420 << 10 | 520 : 0xc0000000u | 640 << 20 | 560 << 10 | 330) : i % 3 ? 0xffc08040u : 0xff40c0ffu; int s = 6 + i % 40, y = (i * 53) % (h - s), z = (int)(n * (1 + i % 7) + i * 97) % (w - s); for (int q = 0; q < s; q++) px[q] = c; static const unsigned short hf[2][4] = {{0x4000, 0x3c00, 0x3400, 0x3c00}, {0x2e66, 0x3e00, 0x4400, 0x3c00}}; if (hdr == 2) for (int q = 0; q < s * 4; q++) px2[q] = hf[i % 3 == 0][q & 3]; BOX b = {z, y, 0, z + s, y + s, 1}; ((void (*)(H, H, U, const BOX *, const void *, U, U))V(cx, 48))(cx, bb, 0, &b, hdr == 2 ? (void *)px2 : px, 0, 0); }
    ((U (*)(H))V(rt, 2))(rt); ((U (*)(H))V(bb, 2))(bb); ((int (*)(H, U, U))V(sc, 8))(sc, 1, 0); n++; }
  R a; GetClientRect(x, &a); say("%d frames, window %dx%d\n", n, a.r, a.b); ChangeDisplaySettingsA(0, 0); ExitProcess(0); }
