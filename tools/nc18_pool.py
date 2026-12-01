# SPDX-License-Identifier: GPL-3.0-or-later
import sys, collections
path = sys.argv[1]
objs = {}
sorts = collections.OrderedDict()  # window key -> list of (draw, obj, ret)
rets = collections.Counter()
for line in open(path, errors='replace'):
    if line.startswith('O\t'):
        p = line.rstrip().split('\t'); objs[int(p[1],16)] = [int(x,16) for x in p[2].split()]
    elif line.startswith('P\t'):
        p = line.rstrip().split('\t')
        pc = int(p[1],16); n = int(p[2]); ecx = int(p[3],16); ret = p[-1]
        rets[(p[1], ret)] += 1
        if pc == 0x5a4400:
            sorts.setdefault(n // 1, []).append((n, ecx, ret, p[5]))
print('probe hits by pc/ret:', rets.most_common(12))
# group consecutive draws into sort windows (gap > 300 draws = new window)
wins = []; last = -10**9
for n, lst in sorts.items():
    for it in lst:
        if n - last > 300 or not wins or wins[-1][-1][3] != it[3]: wins.append([])
        wins[-1].append(it); last = n
for w in wins:
    s = set(o for _, o, _, _ in w)
    print('window draws %d..%d: %d attitude calls, %d distinct objs, arg %s' % (w[0][0], w[-1][0], len(w), len(s), collections.Counter(a for *_, a in w).most_common(2)))
# map objects to Rust init policemen by hostility word
men = {}; rpool = []
for l in open(sys.argv[2]):
    p = l.split()
    if p[0] == 'M': men[int(p[2],16)] = (int(p[1]), int(p[3],16))
    else: rpool.append(int(p[3],16))
off = collections.Counter()
for o, ws in objs.items():
    for k, v in enumerate(ws):
        if v in men and k+1 < len(ws) and ws[k+1] == men[v][1]: off[k*4] += 1
print('hostility offset candidates', off.most_common(3))
if off:
    ho = off.most_common(1)[0][0] // 4
    for wi, w in enumerate(wins):
        order = []
        for _, o, _, _ in w:
            if o not in order: order.append(o)
        idx = [men.get(objs[o][ho], (None,))[0] if o in objs else None for o in order]
        known = sorted(i for i in idx if i is not None)
        print('sort', wi, 'n', len(idx), 'unmapped', idx.count(None), 'min/max', known[:1], known[-1:])
        print('  sorted idx', known)
