#!/usr/bin/python3 -B
# Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
"""Tests of mesmerize-step on private terminals; no root, no network. Usage: tests/test.py [NAME...]"""
import os, re, signal, subprocess, sys, tempfile, termios, time  # noqa: E401
H = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, H)
from record import ESC, record  # noqa: E402

S = os.path.join(os.path.dirname(H), 'mesmerize-step')
W = tempfile.mkdtemp(prefix='mz-step.')
os.environ.update(LANG='C.UTF-8', TERM='xterm-256color', XDG_STATE_HOME=W, HOME=W)
for k in ('LC_ALL', 'MESMERIZE_STEP_LOG', 'MESMERIZE_VERBOSE', 'NO_COLOR'):
    os.environ.pop(k, None)
tests = []


def test(f):
    tests.append(f)
    return f


def check(ok, what, got=''):
    if not ok:
        raise AssertionError(f'{what}{": " + repr(got)[-900:] if got != "" else ""}')


def run(cmd, **k):
    return record(cmd, **k)[:4]


def step(*a, **k):
    return run([S, *a], **k)


def text(out):
    return ESC.sub(b'', out).decode('utf-8', 'replace')


def screen(out, cols=100):
    """What is left on the terminal: enough of one for this program's output."""
    rows, cur, col = [], [], 0
    out = re.sub(rb'\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[()].', b'', out)
    for tok in re.findall(rb'\x1b\[[0-?]*[@-~]|\r|\n|[^\x1b\r\n]+', out):
        if tok == b'\n':
            rows.append(''.join(cur))
            cur = []
            col = 0
        elif tok == b'\r':
            col = 0
        elif tok == b'\x1b[K':
            cur = cur[:col]
        elif not tok.startswith(b'\x1b'):
            t = tok.decode('utf-8', 'replace')
            cur[col:col + len(t)] = list(t)
            col += len(t)
    return rows + [''.join(cur)]


def cursor_shown(out):
    return out.rfind(b'\x1b[?25h') > out.rfind(b'\x1b[?25l')


def alive(pid):
    try:
        with open(f'/proc/{pid}/stat') as f:
            return f.read().rpartition(')')[2].split()[0] != 'Z'
    except OSError:
        return False


@test
def silent_step_shows_spinner_and_seconds():
    code, out, gaps, _ = step('--usual', '5', 'Sleeping', '--', 'sleep', '10')
    t = text(out)
    check(code == 0, 'exit status', code)
    check(not gaps, 'no silent gap', gaps)
    check(len(set(re.findall('[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏]', t))) == 10, 'the spinner turns')
    for n in range(10):
        check(re.search(rf'Sleeping… . {n}s', t), f'second {n} shown')
    check('still working' in t and not re.search(r' [0-4]s · still working', t), 'still working only past the usual time')
    check(screen(out)[0] == 'Sleeping… done (10s)', 'result line', screen(out))


@test
def failing_step_prints_everything():
    code, out, _, _ = step('Failing', '--', 'sh', '-c', 'seq 1 300; echo to-stderr >&2; exit 7')
    s = screen(out)
    check(code == 7, 'exit status passed through', code)
    check(s[0] == 'Failing… failed, exit status 7 (0s)', 'result', s[0])
    check([x.strip() for x in s[1:301]] == [str(i) for i in range(1, 301)], 'all 300 lines printed')
    check('  to-stderr' in s, 'stderr printed')
    log = re.search(r'Full output: ~(/\S+)', text(out))
    check(log and 'to-stderr' in open(W + log[1]).read(), 'log named and complete')


@test
def success_with_an_error_line_shows_it():
    code, out, _, _ = step('Reading', '--', 'sh', '-c', 'echo fine; echo "error: odd thing"')
    s = screen(out)
    check(code == 0 and s[0] == 'Reading… done (0s)' and s[1] == '  error: odd thing' and '  fine' not in s, 'shown, not called a failure', s)


@test
def prompt_is_visible_and_answered():
    code, out, _, ev = step('Asking', '--', 'bash', '-c',
                            'echo a-list; sleep 1; read -rp "Your name? " x; sleep 1; echo "got <$x>"; [ "$x" = Bob ]',
                            answers=[(r'^Your name\?', b'Bob\n')])
    s = screen(out)
    check(code == 0, 'the answer arrived', (code, s))
    check('a-list' in s and 'Your name? Bob' in s, 'question, its context and the answer stay visible', s)
    ask = next(t for t, d in ev if b'Your name?' in d)
    done = next(t for t, d in ev if b'Bob' in d)
    mid = b''.join(d for t, d in ev if ask < t < done)
    check(done - ask > .3 and mid == b'', 'nothing drawn while the question is open', mid)
    check(cursor_shown(out[:out.find(b'Bob')]), 'cursor shown for the answer')


@test
def slow_disk_does_not_freeze_the_line():
    fifo = os.path.join(W, 'fifo')           # a log nobody reads for 5 seconds: every write to it blocks
    os.mkfifo(fifo)
    reader = subprocess.Popen(['bash', '-c', 'exec 3<"$1"; sleep 5; cat <&3 | wc -c', '_', fifo], stdout=subprocess.PIPE)
    code, out, gaps, _ = step('--log', fifo, 'Working', '--', 'bash', '-c', 'yes 0123456789 | head -30000; sleep 3', gap=1.5)
    got = int(reader.communicate()[0])
    check(code == 0 and not gaps, 'the line keeps moving while the disk does not', gaps)
    check(b'Saving the log' in out and got > 330000, 'the log is complete at the end', got)


@test
def finished_count_goes_away():
    _, out, _, ev = step('--stages', 'build', 'Building', '--', 'bash', '-c',
                         'echo "==> Making package: demo 1-1 "; echo "==> Starting build()..."; for i in 1 2 3; do echo "[$i/3] a"; done;'
                         'sleep .5; echo "   Compiling big"; sleep 1; printf "\\e[1m\\e[96m    Building\\e[0m [==>   ] 7/9: big\\r"; sleep 1')
    late = b''.join(d for t, d in ev if t > 1)
    check(b'3 of 3' in out and b'3 of 3' not in late and b'7 of 9' in late, 'only the running count is shown', late[:300])


@test
def prompt_without_text_and_password():
    code, out, _, _ = step('Asking', '--', 'bash', '-c', 'echo "Type a word and Enter"; read x; [ "$x" = w ]',
                           answers=[(r'^Type a word', b'w\n')])
    check(code == 0 and 'Type a word and Enter' in screen(out), 'question that ends its line', screen(out))
    code, out, _, _ = step('Asking', '--', 'bash', '-c', 'read -rsp "Password: " x; echo; [ "$x" = "sec""ret" ]',
                           answers=[(r'^Password:', b'secret\n')])
    check(code == 0 and b'secret' not in out, 'password accepted and not shown')
    log = re.search(r'Full output: ~(/\S+)', text(out))
    check('secret' not in open(W + log[1]).read(), 'password not in the log')
    code, out, _, _ = step('Asking', '--', 'bash', '-c', 'read -rn1 -p "Any key " x; sleep 1; [ "$x" = k ]',
                           answers=[(r'^Any key', b'k')])
    check(code == 0, 'single key', code)


@test
def what_is_not_a_question():
    inner = "import pty,os,time\nif pty.fork()[0]==0: os.read(0,9)\ntime.sleep(4)"
    code, out, gaps, _ = step('Working', '--', 'python3', '-c', inner)
    check(not gaps and code == 0, 'a program with a terminal of its own does not ask here', gaps)
    code, out, gaps, _ = step('Working', '--', 'bash', '-c', 'read -rt 2 -p "Stop now? [y/N] " x; echo; echo going on; sleep 4')
    s = screen(out)
    check(not gaps[1:] and 'Working… done' in s[-3] + s[-4] and 'Stop now? [y/N] ' in s, 'a question that times out', (gaps, s))


@test
def piped_output_has_no_control_characters():
    f = os.path.join(W, 'piped')
    with open(f, 'w') as o:
        code = subprocess.run([S, 'Piped', '--', 'sh', '-c', r'printf "\033[31mred\033[0m\r50%%\r"; sleep 3; echo x'],
                              stdout=o, stdin=subprocess.DEVNULL).returncode
    d = open(f, 'rb').read()
    check(code == 0 and not re.search(rb'[\x00-\x09\x0b-\x1f\x7f]', d), 'no control characters', d)
    check(d.decode().splitlines()[:2] == ['Piped…', 'Piped… done (3s)'], 'plain start and end lines', d)
    r = subprocess.run([S, 'Piped', '--', 'sh', '-c', r'printf "\033[31mbad\033[0m\n"; exit 3'], capture_output=True)
    check(r.returncode == 3 and b'  bad\n' in r.stdout and b'\x1b' not in r.stdout, 'failure in a pipe', r.stdout)


@test
def ctrl_c_restores_and_stops_the_child():
    f = os.path.join(W, 'pid')
    code, out, _, _ = step('Stopping', '--', 'bash', '-c', f'echo $$ > {f}; sleep 60 & echo $! >> {f}; wait',
                           keys=[(1.5, b'\x03')], limit=20)
    pids = [int(x) for x in open(f).read().split()]
    time.sleep(.2)
    check(code == -signal.SIGINT, 'ends by the same signal', code)
    check(cursor_shown(out), 'cursor shown')
    check('Stopping… stopped' in screen(out)[0], 'said so', screen(out))
    check(len(pids) == 2 and not any(alive(p) for p in pids), 'child and grandchild gone', pids)


@test
def ctrl_c_stops_a_child_that_ignores_it():
    f = os.path.join(W, 'pid2')
    code, out, _, _ = step('Stubborn', '--', 'bash', '-c', f'trap "" INT TERM; echo $$ > {f}; while :; do sleep 1; done',
                           keys=[(1.5, b'\x03')], limit=20)
    check(code == -signal.SIGINT and cursor_shown(out) and not alive(int(open(f).read())), 'gone after 5 s', code)


@test
def terminal_settings_come_back():
    for how in ('INT', 'TERM', 'KILL'):
        cmd = (f'a=$(stty -g); trap : INT; "{S}" Working -- sleep 30; sleep .5; b=$(stty -g); '
               '[ "$a" = "$b" ] && echo SAME || echo DIFFERENT')
        hit = []

        def tick(t, pid, fd, out):
            if t > 1.5 and not hit:                               # the wrapper is the shell's only child
                hit.append(open(f'/proc/{pid}/task/{pid}/children').read().split()[0])
                os.kill(int(hit[0]), getattr(signal, 'SIG' + how))
        code, out, _, _ = run(['bash', '-c', cmd], limit=20, on_tick=tick)
        check('SAME' in text(out), f'stty after SIG{how}', text(out))
        check(cursor_shown(out), f'cursor after SIG{how}')


@test
def protected_step_survives_everything():
    f = os.path.join(W, 'prot')
    script = f'sleep 4; echo finished > {f}'
    code, out, _, _ = step('--protect', 'Rebuilding', '--', 'bash', '-c', script, keys=[(1, b'\x03')])
    check(code == 0 and open(f).read() == 'finished\n', 'Ctrl+C does not reach it', code)
    check('cannot be stopped safely' in text(out), 'and says so')
    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGKILL):
        os.unlink(f)
        hit = []

        def tick(t, pid, fd, out):
            if t > 1 and not hit:
                hit.append(1)
                os.kill(pid, sig)
        step('--protect', 'Rebuilding', '--', 'bash', '-c', 'echo x; ' + script, on_tick=tick)
        time.sleep(4)
        check(os.path.exists(f), f'finishes although the wrapper got {sig.name}')
    os.unlink(f)
    # the terminal window is closed
    pid, fd = os.forkpty()
    if pid == 0:
        os.execv(S, [S, '--protect', 'Rebuilding', '--', 'bash', '-c', 'for i in 1 2 3 4; do echo $i; sleep 1; done; ' + script])
    time.sleep(1.5)
    os.close(fd)
    time.sleep(8)
    check(os.path.exists(f), 'finishes although the terminal was closed')
    os.waitpid(pid, 0)


@test
def limit_ends_the_command():
    f = os.path.join(W, 'lim')
    code, out, _, _ = step('--limit', '2', '--on-limit', 'keeping the old list', 'Finding the fastest mirrors', '--',
                           'bash', '-c', f'trap "" TERM; echo $$ > {f}; sleep 60')
    check(code == 124, 'status 124', code)
    check(re.fullmatch(r'Finding the fastest mirrors… took too long, keeping the old list \([234]s\)', screen(out)[0]), 'one line', screen(out))
    check(not alive(int(open(f).read())), 'command gone')


@test
def dead_child_is_reported_at_once():
    t = time.monotonic()
    code, out, _, _ = step('Dying', '--', 'bash', '-c', 'sleep 30 & sleep 1; kill -9 $$')
    check(time.monotonic() - t < 4, 'does not go on spinning for a dead process', time.monotonic() - t)
    check(code == 137 and 'ended by signal 9 (SIGKILL)' in text(out), 'says how it ended', screen(out))
    hit = []

    def tick(t, pid, fd, out):
        kids = open(f'/proc/{pid}/task/{pid}/children').read().split() if t > 1 and len(hit) < 2 else []
        for k in kids:
            if open(f'/proc/{k}/comm').read().strip() == 'sleep':
                os.kill(int(k), signal.SIGSTOP if not hit else signal.SIGCONT) if not hit or t > 2.5 else None
                if not hit or t > 2.5:
                    hit.append(1)
    code, out, _, _ = step('Paused', '--', 'sleep', '4', on_tick=tick)
    check('paused' in text(out) and code == 0, 'a stopped process is called paused', screen(out))


@test
def data_passes_through_capture():
    r = subprocess.run([S, '--capture', '--ok', '2', 'Reading', '--', 'sh', '-c', r'printf "a\tb\n\001"; echo noise >&2; exit 2'], capture_output=True)
    check(r.stdout == b'a\tb\n\x01' and r.returncode == 2, 'stdout exact, status passed on', r)
    check(b'noise' not in r.stderr and b'done' in r.stderr, 'step shown on stderr', r.stderr)
    big = subprocess.run([S, '--capture', 'Reading', '--', 'head', '-c', '5000000', '/dev/zero'], capture_output=True)
    check(len(big.stdout) == 5000000, 'large output complete', len(big.stdout))
    r = subprocess.run(['sh', '-c', f'echo input | "{S}" --capture In -- cat'], capture_output=True)
    check(r.stdout == b'input\n', 'piped input reaches the command', r)


@test
def capture_on_a_terminal_keeps_the_data_whole():
    code, out, _, _ = step('--capture', 'Reading', '--', 'sh', '-c', 'printf "half a li"; sleep 1; echo ne; sleep 1; echo two')
    s = screen(out)
    check(code == 0 and s[:3] == ['Reading… done (2s)', 'half a line', 'two'], 'data after the step', s)


@test
def lock_on_an_open_file_is_kept():
    f = os.path.join(W, 'lock')
    r = subprocess.run(['bash', '-c', f'exec 9>>{f}; "{S}" Waiting -- flock 9; flock -n {f} true && echo free || echo held'],
                       capture_output=True, text=True)
    check('held' in r.stdout, 'open files are passed on to the command', r)


@test
def fast_steps_stay_quiet_with_after():
    code, out, _, _ = step('--after', '1', 'Quick', '--', 'true')
    check(not text(out).strip(), 'nothing shown', out)
    code, out, _, _ = step('--after', '1', 'Quick', '--', 'false')
    check(code == 1 and 'failed' in text(out), 'a failure is always shown', out)


@test
def verbose_shows_raw_output():
    code, out, gaps, _ = step('--verbose', 'Loud', '--', 'sh', '-c', r'printf "\033[31mred\033[0m\n"; sleep 4; echo end')
    check(b'\x1b[31mred\x1b[0m' in out and not gaps, 'raw, and still no silent gap', gaps)
    check([x for x in screen(out) if x][:4] == ['Loud…', 'red', 'end', 'Loud… done (4s)'], 'lines', screen(out))
    os.environ['MESMERIZE_VERBOSE'] = '1'
    r = subprocess.run([S, 'Loud', '--', 'echo', 'hi'], capture_output=True, text=True)
    del os.environ['MESMERIZE_VERBOSE']
    check('hi\n' in r.stdout, 'also through the environment', r.stdout)


PAC = r'''
p() { printf '%b\n' "$1"; sleep "${2:-0}"; }
p ':: Synchronizing package databases...'; printf ' core   10 KiB  45%%\r'; sleep .5; p ' core 20 KiB 100%'
p ':: Starting full system upgrade...'; p 'resolving dependencies...'; p 'Packages (2) linux-7.4  zlib-2'
printf ':: Proceed with installation? [Y/n] '; read -r a; [ "$a" = y ] || exit 1
p ':: Retrieving packages...' .6; p 'checking package integrity...' .3
p ':: Running pre-transaction hooks...'; p '(1/2) Remove upgraded DKMS modules' .2; p '(2/2) Removing linux initcpios...' .2
p ':: Processing package changes...'; printf '(1/2) upgrading linux  [####----]  50%%\r'; sleep .5
p '(1/2) upgrading linux  [########] 100%'; p '(2/2) upgrading zlib [########] 100%' .3; p 'Please read the wiki.'
p ':: Running post-transaction hooks...'; p '(1/3) Reloading things...' .2
p '(2/3) Updating linux initcpios...' .2; p '==> Building image' 1.5; [ -z "$FAIL" ] || p '==> ERROR: module not found: xyz'
p '==> WARNING: Possibly missing firmware'; p '(3/3) Install DKMS modules' .5
'''


@test
def package_manager_becomes_plain_steps():
    code, out, _, _ = step('--stages', 'pacman', 'Starting the update', '--', 'bash', '-c', PAC, answers=[(r'installation\?', b'y\n')])
    s = [re.sub(r' \(\d+s\)$', '', x) for x in screen(out)]
    check(code == 0, 'status', (code, s))
    for x in ('Getting the package lists… done', '  Please read the wiki.', 'Packages (2) linux-7.4  zlib-2', 'Installing packages… done',
              'Removing old kernel modules… done', 'Removing the old boot image… done', 'Rebuilding the boot image… done', '  ==> WARNING: Possibly missing firmware', 'Rebuilding kernel modules… done'):
        check(x in s, x, s)
    check(':: Proceed with installation? [Y/n] y' in s, 'question', s)
    check('Installing packages… 1 of 2' in text(out), 'progress instead of a spinner')


@test
def package_manager_in_a_pipe():
    r = subprocess.run(['bash', '-c', f'echo y | "{S}" --stages pacman Starting -- bash -c "$0"', PAC.replace('(1/2) upgrading linux  [########] 100%', 'upgrading linux...')],
                       capture_output=True, text=True)
    check(r.returncode == 0 and 'Downloading packages… done' in r.stdout and '  upgrading' not in r.stdout and '\x1b' not in r.stdout, 'plain lines', r.stdout)


@test
def broken_boot_image_is_not_called_done():
    code, out, _, _ = step('--stages', 'pacman', 'Starting the update', '--', 'bash', '-c', 'FAIL=1;' + PAC, answers=[(r'installation\?', b'y\n')])
    s = screen(out)
    check(any(x.startswith('Rebuilding the boot image… finished with errors') for x in s), 'said so', s)
    check('  ==> ERROR: module not found: xyz' in s and any('Do not restart' in x for x in s), 'error and warning shown', s)
    check(code == 1, 'not a success although pacman exits 0', code)


@test
def narrow_terminal_does_not_wrap():
    code, out, _, _ = step('--usual', '1', 'A rather long label for a very narrow terminal window', '--', 'sleep', '2', size=(30, 10))
    for part in re.split(rb'\r', out):
        t = text(part)
        if ' 1s' in t or '⠋' in t:
            check(len(t.rstrip('\n')) < 30, 'fits', t)


if __name__ == '__main__':
    want, bad = sys.argv[1:], 0
    for f in tests:
        if want and f.__name__ not in want:
            continue
        t = time.monotonic()
        try:
            f()
            print(f'PASS  {f.__name__} ({time.monotonic() - t:.1f} s)', flush=True)
        except Exception as e:
            bad += 1
            print(f'FAIL  {f.__name__}: {type(e).__name__}: {e}', flush=True)
    subprocess.run(['rm', '-rf', '--', W])
    print(f'{bad} failed')
    sys.exit(bool(bad))
