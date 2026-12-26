#!/usr/bin/python3 -B
# Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
"""Run a command on a private terminal, record it, and list every gap without output.

  record.py [--gap 2] [--size COLSxROWS] [--cast FILE] [--stall SECONDS] [--key SECONDS:TEXT]... [--answer REGEX=TEXT]... -- COMMAND...

--answer sends TEXT when the last line matches REGEX (each match once); --key sends TEXT at that time. \\n, \\x03 work.
--cast writes an asciicast v2 file. --stall gives up when nothing was printed for that long. Prints the gaps, then the exit status as the last line, and passes it on."""
import codecs, fcntl, json, os, pty, re, select, struct, sys, termios, time  # noqa: E401

ESC = re.compile(rb'\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07]*\x07|\x1b.')


def last_line(b):
    parts = [p for p in re.split(rb'[\r\n]+', ESC.sub(b'', b[-4000:])) if p.strip()]
    return parts[-1].decode('utf-8', 'replace').strip() if parts else ''


def record(cmd, gap=2.0, size=(100, 30), keys=(), answers=(), limit=7200, on_tick=None, env=None, stall=0):
    """-> (exit status, output bytes, [(start, seconds, line before the gap)], [(time, text)], seconds)"""
    pid, fd = pty.fork()
    if pid == 0:
        if os.environ.get('TERM', 'dumb') == 'dumb':
            os.environ['TERM'] = 'xterm-256color'   # this is a terminal, also when started by a service
        os.environ.update(env or {})
        try:
            os.execvp(cmd[0], cmd)
        except OSError as e:
            print(f'cannot start {cmd[0]}: {e.strerror}', flush=True)
        os._exit(127)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', size[1], size[0], 0, 0))
    t0 = last = time.monotonic()
    out, gaps, events, keys, seen = b'', [], [], sorted(keys), 0
    status = None
    while True:
        r = select.select([fd], [], [], 0.05)[0]
        now = time.monotonic()
        if r:
            try:
                d = os.read(fd, 65536)
            except OSError:
                d = b''
            if not d:
                break
            if now - last > gap:
                gaps.append((last - t0, now - last, last_line(out)))
            last = now
            out += d
            events.append((now - t0, d))
        while keys and now - t0 >= keys[0][0]:
            os.write(fd, keys.pop(0)[1])
        if now - last > 0.4:
            for rx, text in answers:
                m = re.search(rx, last_line(out[seen:]))
                if m:
                    seen = len(out)
                    os.write(fd, text)
                    break
        if on_tick:
            on_tick(now - t0, pid, fd, out)
        if status is None:
            p, s = os.waitpid(pid, os.WNOHANG)
            if p:
                status = s
        if status is not None and not r:
            break
        if stall and now - last > stall:
            print(f'STALLED at: {last_line(out)}')
            limit = 0
        if now - t0 > limit:
            os.kill(pid, 9)
            break
    if status is None:
        status = os.waitpid(pid, 0)[1]
    end = time.monotonic()                      # silence up to the very end counts as well
    if end - last > gap:
        gaps.append((last - t0, end - last, last_line(out)))
    os.close(fd)
    return os.waitstatus_to_exitcode(status), out, gaps, events, end - t0


def main():
    a, gap, size, cast, keys, answers, stall = sys.argv[1:], 2.0, (100, 30), None, [], [], 0
    un = lambda s: s.encode().decode('unicode_escape').encode('latin-1')  # noqa: E731
    while a and a[0] != '--':
        k, v = a.pop(0), a.pop(0)
        if k == '--gap': gap = float(v)  # noqa: E701
        elif k == '--size': size = tuple(int(x) for x in v.split('x'))  # noqa: E701
        elif k == '--stall': stall = float(v)  # noqa: E701
        elif k == '--cast': cast = v  # noqa: E701
        elif k == '--key': keys.append((float(v.split(':', 1)[0]), un(v.split(':', 1)[1])))  # noqa: E701
        elif k == '--answer': answers.append((v.rsplit('=', 1)[0], un(v.rsplit('=', 1)[1])))  # noqa: E701
        else: sys.exit(__doc__)  # noqa: E701
    code, out, gaps, events, took = record(a[1:], gap, size, keys, answers, stall=stall)
    if cast:                       # at the end: waiting for the disk in between would look like a silent program
        utf = codecs.getincrementaldecoder('utf-8')('replace')
        with open(cast, 'w') as f:
            for x in [{'version': 2, 'width': size[0], 'height': size[1]}] + [[round(t, 3), 'o', utf.decode(d)] for t, d in events]:
                f.write(json.dumps(x) + '\n')
    for s, n, line in gaps:
        print(f'{n:7.1f} s silent at {s:7.1f} s after: {line[:120]}')
    print(f'{len(gaps)} gaps over {gap:g} s, longest {max([g[1] for g in gaps], default=0):.1f} s, '
          f'run {took:.1f} s, exit status {code}')
    sys.exit(code if 0 <= code < 256 else 128 - code)


if __name__ == '__main__':
    main()
