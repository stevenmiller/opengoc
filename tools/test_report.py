# SPDX-License-Identifier: GPL-3.0-or-later
"""Count what a set of Rust test binaries actually did: passed, ran, skipped, failed.

usage: python tools/test_report.py <binary> [<binary> ...]
       python tools/test_report.py --from list.txt
       python tools/test_report.py --cargo -- -p sim --release      (build then run, uses cargo)

"passed" is libtest's own figure. A test that finds its input missing prints a "skipped" line and returns;
libtest still reports it as passed, so a green suite can be a suite that compared nothing. This tool runs each
binary once with `--nocapture --test-threads=1`, reads the skip lines, and keeps the two apart:

  ran      = passed tests that printed no skip line        (a lower bound: a test may skip one case of its loop
                                                           and still compare the others)
  skipped  = passed tests that printed at least one skip line
  skip_lines = skip lines printed (a loop can skip many cases in one test)

A skip line is a line whose last word is "skipped" (optionally followed by . ! , ;) or that holds
"skipped: ...". Statistics lines such as "(3 emulator stops skipped), 4 differences" are not skip lines.

Needs the same environment the test needs (e.g. OPENGOC_GAME_DIR). Prints counts only, never test content.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys

# libtest prints "test <name> ... " when the test starts (single-threaded, --nocapture), then its output, then the
# verdict. Old/new libtest both print "test <name> ... ok" for a short test, so a skip line can sit on either side.
START = re.compile(r'^test (\S+) \.\.\.(.*)$')
SUMMARY = re.compile(r'^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored')
SKIP_END = re.compile(r'\bskipped[.!;,]?$', re.I)
SKIP_COLON = re.compile(r'\bskipped:\s', re.I)


def is_skip_line(line):
    s = line.strip()
    return bool(SKIP_END.search(s) or SKIP_COLON.search(s))


def run_binary(path, timeout):
    """Runs one test binary and returns (passed, failed, ignored, ran, skipped, skip_lines, measured_passed)."""
    cmd = [path, '--nocapture', '--test-threads=1']
    try:
        # stderr merged into stdout by the OS: the test name lines (stdout) and skip notices (stderr) keep their order.
        p = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=timeout,
                           encoding='utf-8', errors='replace')
    except subprocess.TimeoutExpired:
        return None, cmd
    out = p.stdout or ''
    passed = failed = ignored = 0
    seen_summary = False
    events = []  # ('start', name) / ('close', name) / ('skip', name-or-None)
    current = None
    for line in out.splitlines():
        m = SUMMARY.match(line)
        if m:
            passed, failed, ignored = int(m.group(1)), int(m.group(2)), int(m.group(3))
            seen_summary = True
            continue
        m = START.match(line)
        if m:
            name, rest = m.group(1), m.group(2).strip()
            if rest in ('ok', 'FAILED', 'ignored'):
                events.append(('close', name))
                current = None
                continue
            current = name
            events.append(('start', name))
            # The prefix is printed without a newline, so a test's first output line (often its skip notice) can be
            # glued onto it: "test foo ... <notice>".
            if is_skip_line(rest):
                events.append(('skip', name))
            continue
        if line.strip() in ('ok', 'FAILED', 'ignored'):  # a short test's verdict on its own line
            current = None
            continue
        if is_skip_line(line):
            events.append(('skip', current))
    skips = {}
    skip_lines = 0
    for i, (kind, name) in enumerate(events):
        if kind != 'skip':
            continue
        skip_lines += 1
        if name is None:  # written before any start line: give it to the next test that starts
            name = next((n for k, n in events[i + 1:] if k == 'start'), '?')
        skips[name] = skips.get(name, 0) + 1
    skipped = len([n for n, c in skips.items() if c and n != '?'])
    if not seen_summary:
        # A binary that died (panic outside a test, bad flag) has no summary; report it as an error upstream.
        return None, cmd
    ran = max(0, passed - skipped)
    return (passed, failed, ignored, ran, skipped, skip_lines, p.returncode), cmd


def binaries_from_cargo(args):
    """Builds the tests with cargo and returns the test executables it printed (`--no-run --message-format=json`)."""
    import json
    cmd = ['cargo', 'test', '--no-run', '--message-format=json'] + args
    print('running: ' + ' '.join(cmd), file=sys.stderr)
    p = subprocess.run(cmd, capture_output=True, text=True, encoding='utf-8', errors='replace')
    if p.returncode != 0:
        sys.stderr.write(p.stderr or p.stdout)
        sys.exit('cargo test --no-run failed')
    out = []
    for line in p.stdout.splitlines():
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get('reason') == 'compiler-artifact' and msg.get('executable') and msg.get('target', {}).get('test'):
            out.append(msg['executable'])
    return out


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('binaries', nargs='*', help='test executables (one per test target)')
    ap.add_argument('--from', dest='from_file', help='file with one test executable per line')
    ap.add_argument('--cargo', nargs=argparse.REMAINDER,
                    help='build the tests with cargo first; the rest of the command line goes to cargo')
    ap.add_argument('--timeout', type=float, default=1800.0, help='seconds per binary (default 1800)')
    ap.add_argument('--dir', help='working directory for the runs (default: current)')
    a = ap.parse_args(argv)

    bins = list(a.binaries)
    if a.from_file:
        with open(a.from_file, encoding='utf-8') as f:
            bins += [ln.strip() for ln in f if ln.strip()]
    if a.cargo is not None:
        bins += binaries_from_cargo([x for x in a.cargo if x != '--'])
    if not bins:
        ap.error('no test binaries: give paths, --from FILE or --cargo -- <cargo args>')

    cwd = a.dir
    rows = []
    errors = 0
    for b in bins:
        path = b if os.path.isabs(b) else os.path.join(cwd or os.getcwd(), b)
        if not os.path.exists(path):
            print(f'{b}\tmissing', file=sys.stderr)
            errors += 1
            continue
        res, cmd = run_binary(path, a.timeout)
        if res is None:
            print(f'{os.path.basename(b)}\tno result (timeout or the binary died): ' + ' '.join(cmd), file=sys.stderr)
            errors += 1
            continue
        passed, failed, ignored, ran, skipped, skip_lines, _rc = res
        rows.append((os.path.basename(b), passed + failed + ignored, passed, ran, skipped, failed, ignored, skip_lines))

    head = f"{'binary':38s} {'tests':>6s} {'passed':>6s} {'ran':>6s} {'skipped':>7s} {'failed':>6s} {'ignored':>7s} {'skip_lines':>10s}"
    print(head, flush=True)
    print('-' * len(head), flush=True)
    tot = [0] * 8
    for b in bins:
        path = b if os.path.isabs(b) else os.path.join(cwd or os.getcwd(), b)
        if not os.path.exists(path):
            print(f'{b}\tmissing', file=sys.stderr, flush=True)
            errors += 1
            continue
        res, cmd = run_binary(path, a.timeout)
        if res is None:
            print(f'{os.path.basename(b)}\tno result (timeout or the binary died): ' + ' '.join(cmd), file=sys.stderr, flush=True)
            errors += 1
            continue
        passed, failed, ignored, ran, skipped, skip_lines, _rc = res
        r = (os.path.basename(b), passed + failed + ignored, passed, ran, skipped, failed, ignored, skip_lines)
        print(f'{r[0][:38]:38s} {r[1]:6d} {r[2]:6d} {r[3]:6d} {r[4]:7d} {r[5]:6d} {r[6]:7d} {r[7]:10d}', flush=True)
        tot = [x + y for x, y in zip(tot, r[1:])]
    print('-' * len(head), flush=True)
    print(f"{'TOTAL':38s} {tot[0]:6d} {tot[1]:6d} {tot[2]:6d} {tot[3]:7d} {tot[4]:6d} {tot[5]:7d} {tot[6]:10d}", flush=True)
    print('\nran = passed tests with no skip line (lower bound: a test can skip one case and compare the others)')
    return 1 if errors or tot[4] else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
