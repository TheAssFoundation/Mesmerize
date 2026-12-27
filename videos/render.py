#!/usr/bin/env python3
"""Renders the looping videos that come with Mesmerize from the shaders in scenes/. Needs moderngl, numpy, ffmpeg and a GPU.
usage: render.py SCENE OUT.mp4 [SECONDS] [WIDTH HEIGHT] [CRF]      or: render.py SCENE OUT.png AT(0..1) [WIDTH HEIGHT]
Every scene is a function of t, which goes once from 0 to 1 and only appears in whole turns: the last picture leads to the first."""
import re, subprocess, sys
from pathlib import Path
import moderngl, numpy as np
D = Path(__file__).resolve().parent; name, out = sys.argv[1:3]; still = out.endswith(".png")
arg = lambda i, d: type(d)(sys.argv[i]) if len(sys.argv) > i else d
src = (D / "scenes" / f"{name}.frag").read_text(); of = lambda key, d: int((re.search(rf"//.*\b{key}: (\d+)", src) or [0, d])[1]); samples = of("samples", 8)
at = arg(3, 0.0 if still else float(of("seconds", 12))); w, h, crf, fps = arg(4, 3840), arg(5, 2160), arg(6, of("crf", 20)), 60
ctx = moderngl.create_standalone_context(backend="egl", require=430)
prog = ctx.program(vertex_shader="#version 430\nvoid main(){ gl_Position=vec4(vec2[3](vec2(-1,-1),vec2(3,-1),vec2(-1,3))[gl_VertexID],0,1); }",
    fragment_shader="#version 430\n" + (D / "scenes/common.glsl").read_text() + src + """
void main(){ vec2 f=gl_FragCoord.xy+jitter; col=vec4(scene((2.*f-size)/size.y,t),1.); }""")
last = ctx.program(vertex_shader="#version 430\nvoid main(){ gl_Position=vec4(vec2[3](vec2(-1,-1),vec2(3,-1),vec2(-1,3))[gl_VertexID],0,1); }",
    fragment_shader="#version 430\nuniform sampler2D s; uniform float n; out vec4 o; void main(){ vec3 c=texelFetch(s,ivec2(gl_FragCoord.xy),0).rgb/n; o=vec4(pow(clamp(c,0.,1.),vec3(1./2.2)),1.); }")
sum_ = ctx.texture((w, h), 4, dtype="f4"); acc = ctx.framebuffer([sum_]); fin = ctx.texture((w, h), 4, dtype="u2"); fb = ctx.framebuffer([ctx.renderbuffer((w, h), 4, dtype="f4")]); va = ctx.vertex_array(prog, []); vb = ctx.vertex_array(last, [])
halton = lambda i, b: next(r for r in [0.0] if True) if i == 0 else sum(((i // b**k) % b) / b**(k + 1) for k in range(12))
def picture(t, step):
    acc.use(); acc.clear(); ctx.enable(moderngl.BLEND); ctx.blend_func = moderngl.ONE, moderngl.ONE; prog["size"] = (w, h)
    for i in range(samples):  # spread over the pixel and over half the time a picture is shown
        prog["jitter"] = (halton(i + 1, 2) - .5, halton(i + 1, 3) - .5); prog["t"] = (t + step * .5 * i / samples) % 1; va.render(vertices=3); ctx.finish()
    ctx.disable(moderngl.BLEND); fb.use(); sum_.use(0); last["n"] = samples; vb.render(vertices=3); a = np.frombuffer(fb.read(components=3, dtype="f4"), "f4").reshape(h, w, 3)[::-1]
    return a
if still:
    from PIL import Image
    Image.fromarray((picture(at, 1 / 720) * 255 + .5).astype(np.uint8)).save(out); sys.exit()
n = round(at * fps); enc = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb48le", "-s", f"{w}x{h}", "-r", str(fps), "-i", "-", "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p10le",
    "-c:v", "libx265", "-preset", "slow", "-crf", str(crf), "-x265-params", "log-level=error:keyint=120:aq-mode=3:pools=12", "-tag:v", "hvc1", "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-movflags", "+faststart",
    "-metadata", f"title=Mesmerize: {name}", "-metadata", "copyright=TheAssFoundation, CC0-1.0", out], stdin=subprocess.PIPE)
for i in range(n): enc.stdin.write((picture(i / n, 1 / n) * 65535 + .5).astype("<u2").tobytes())
enc.stdin.close(); sys.exit(enc.wait())
