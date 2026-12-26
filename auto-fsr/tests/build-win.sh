#!/bin/sh
# build-win.sh OUT_DIR: win-game.exe with clang and lld alone
set -e; cd "$(dirname "$0")"; O=$1; T=x86_64-pc-windows-msvc
lib() { n=$1; shift; { echo "LIBRARY $n.dll"; echo EXPORTS; for f; do echo "$f"; done; } > "$O/$n.def"; llvm-dlltool -m i386:x86-64 -d "$O/$n.def" -l "$O/$n.lib"; }
lib user32 RegisterClassA CreateWindowExA DefWindowProcA PeekMessageA DispatchMessageA ChangeDisplaySettingsA GetSystemMetrics GetDC FillRect GetClientRect ShowWindow SetForegroundWindow wsprintfA
lib gdi32 CreateSolidBrush DeleteObject TextOutA; lib d3d11 D3D11CreateDeviceAndSwapChain; lib kernel32 GetTickCount Sleep ExitProcess GetCommandLineA GetStdHandle WriteFile GetModuleHandleA
clang --target=$T -O1 -ffreestanding -fno-stack-protector -mno-stack-arg-probe -c win-game.c -o "$O/win-game.obj"; lld-link /nodefaultlib /entry:start /subsystem:console /out:"$O/win-game.exe" "$O/win-game.obj" "$O/user32.lib" "$O/gdi32.lib" "$O/kernel32.lib" "$O/d3d11.lib"
