#!/usr/bin/env python3
"""One running game goes through all maps in many orders, with the picture
settings changing in between. Told are crashes, GL errors, pictures that differ
from the first visit with the same settings (a wrong ground, leftovers of the
map before) and memory that keeps growing.

  tools/map_tour.py GAME OUT [--short] [--only orders] [--seed N]

GAME is the built program, run from the folder this repository is in (it needs
assets/ and data/ beside it) on the X server of DISPLAY. OUT gets the pictures
(0000.ppm ...), the log and report.txt. Orders: up, down, pairs, mix, random,
rounds (the same round again and again, to see whether memory settles).
Ends with 1 if something is wrong.

A first, short run counts the trees and things of every map, for the orders by
size. --short leaves out most of it, for a graphics card made of software.
"""
import argparse, json, os, random, re, subprocess, sys, tempfile, time

# LIGHTING, trees, grass, view distance
SETS = {'low': (1, 1, 1, 1), 'medium': (2, 2, 2, 1), 'high': (3, 3, 3, 2), 'ultra': (4, 3, 4, 3), 'thin': (2, 0, 0, 0), 'off': (0, 2, 2, 1)}
FAR = 40        # a dot counts as different from here on, of 255
SHARE = 0.06    # so many different dots are a different picture (clouds make up to 0.04)
DONE = re.compile(r'tour: (\d+) done (\w+) things (\d+) ram (\d+) free (\d+)')
GROWTH = 120    # MB more after the last round than after the one in the middle


ROUNDS = 8


def stop(world, kind, tod=2, mode=1):
    return '/'.join(map(str, (world, *SETS[kind], tod, mode)))


def play(game, stops, out, limit):
    os.makedirs(out, exist_ok=True)
    env = dict(os.environ, BOSCO_TOUR=','.join(stops), BOSCO_TOUR_OUT=out, BOSCO_CAM='0,3,14,0,3,-40', BOSCO_NOVSYNC='1', BOSCO_NOCAL='1',
               BOSCO_NOMENU='1', BOSCO_AUTOSTART='1', BOSCO_COUNT0='1', BOSCO_MODE='1', BOSCO_MP_HOST='127.0.0.1:1', RUST_BACKTRACE='1',
               # free memory goes back at once: what still grows is held
               MALLOC_ARENA_MAX='1', MALLOC_MMAP_THRESHOLD_='65536', MALLOC_TRIM_THRESHOLD_='65536')
    # options and records of the player stay as they are
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    with tempfile.TemporaryDirectory() as home, open(f'{out}/log.txt', 'w') as log:
        for d in ('assets', 'data'):
            os.symlink(os.path.join(here, d), os.path.join(home, d))
        with open(f'{home}/options.json', 'w') as f:
            json.dump({'version': 3, 'vtx': False, 'update_check': False}, f)
        try:
            code = subprocess.run([os.path.abspath(game)], cwd=home, env=dict(env, HOME=home), stdout=log, stderr=log, timeout=limit).returncode
        except subprocess.TimeoutExpired:
            code = 'timeout'
    return code, open(f'{out}/log.txt', errors='replace').read()


def picture(path):
    b = open(path, 'rb').read()
    return b[b.index(b'\n') + 1:]


def differs(a, b):
    n = len(a) // 3
    return sum(max(abs(a[i] - b[i]), abs(a[i + 1] - b[i + 1]), abs(a[i + 2] - b[i + 2])) > FAR for i in range(0, 3 * n, 3)) / n


def orders(worlds, size, rnd, short, only):
    up = sorted(worlds, key=size.get)
    down = up[::-1]
    out = []
    want = lambda n: not only or n in only
    if want('up'):
        out += [stop(w, 'medium') for w in up]
    if want('down'):
        out += [stop(w, 'medium') for w in down]
    if want('pairs'):
        # back and forth between few things and many, with the settings
        # changing on the spot
        for a, b in list(zip(up, down))[:4 if short else len(up) // 2]:
            for w, k in ((a, 'medium'), (b, 'high'), (a, 'low'), (b, 'medium')):
                out.append(stop(w, k))
            out += [stop('-', 'thin'), stop('-', 'ultra'), stop('-', 'medium')]
    if want('mix'):
        for k in ('low', 'medium') if short else ('low', 'medium', 'high', 'ultra', 'thin', 'off'):
            l = worlds[:]
            rnd.shuffle(l)
            out += [stop(w, k) for w in (l[:8] if short else l)]
    if want('rounds'):
        for _ in range(0 if short else ROUNDS):
            out += [stop(w, 'medium') for w in worlds]
    if want('random'):
        for _ in range(12 if short else 120):
            out.append(stop(rnd.choice(worlds), rnd.choice(list(SETS)), rnd.choice((2, 2, 4, 5)), rnd.choice((0, 1))))
    return out


def main():
    p = argparse.ArgumentParser()
    p.add_argument('game')
    p.add_argument('out')
    p.add_argument('--short', action='store_true')
    p.add_argument('--only', default='')
    p.add_argument('--seed', type=int, default=1)
    p.add_argument('--stops', help='these stops instead, as in src/tour.rs')
    a = p.parse_args()
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    worlds = [w['world'] for w in json.load(open(f'{here}/data/worlds.json'))]
    bad, t0 = [], time.time()
    if a.stops:
        stops = a.stops.split(',')
    else:
        code, log = play(a.game, [stop(w, 'off') for w in worlds], f'{a.out}/count', 3000)
        size = {d[1]: int(d[2]) for d in DONE.findall(log)}
        if code != 0 or len(size) != len(worlds):
            bad.append(f'the counting run ended with {code} after {len(size)} of {len(worlds)} maps')
        stops = orders([w for w in worlds if w in size], size, random.Random(a.seed), a.short, a.only.split(',') if a.only else [])
    code, log = play(a.game, stops, a.out, 100 * len(stops) + 600)
    done = {int(d[0]): (d[1], int(d[2]), int(d[3]), int(d[4])) for d in DONE.findall(log)}
    k = 0
    while k in done:
        k += 1
    if code != 0 or k != len(stops):
        bad.append(f'ended with {code} after {k} of {len(stops)} stops, at {stops[min(k, len(stops) - 1)]} after {stops[k - 1] if k else "the start"}')
        bad += [l[:200] for l in log.splitlines() if 'panicked at' in l and 'alsa' not in l][:3]
    bad += sorted(set(l for l in log.splitlines() if re.search(r'tour:.*(GL ERR|GL err|SHADER|UNFINISHED|no picture)|no memory left', l)))[:20]
    # the same map with the same settings has to look the same
    first, world, worst = {}, None, []
    for i, s in enumerate(stops[:k]):
        f = s.split('/')
        if f[0] == '-':
            f = [world[0], *f[1:5], *world[5:]]
        else:
            world = f
        key = '/'.join(f)
        if done[i][0] != f[0]:
            bad.append(f'stop {i}: {done[i][0]} instead of {f[0]}')
        pic = picture(f'{a.out}/{i:04}.ppm')
        if max(pic) < 24:
            bad.append(f'stop {i}: {key} is black')
        if key in first:
            worst.append((differs(picture(f'{a.out}/{first[key]:04}.ppm'), pic), i, first[key], key))
        else:
            first[key] = i
    worst.sort(reverse=True)
    bad += [f'stop {i} differs from stop {j} by {d:.1%} ({k}), after {stops[i - 1]}' for d, i, j, k in worst if d > SHARE]
    lines = [f'{k} stops, {len(set(d[0] for d in done.values()))} maps, {time.time() - t0:.0f} s; {len(worst)} pictures compared']
    if worst:
        lines.append(f'most different: {worst[0][0]:.2%} (stop {worst[0][1]}, {worst[0][3]}); median {worst[len(worst) // 2][0]:.2%}')
    # after every round the same map with the same settings: what is held then
    n = len(worlds)
    first_round = next((i for i in range(len(stops)) if not a.stops and stops[i:i + ROUNDS * n] == [stop(w, 'medium') for w in worlds] * ROUNDS), None)
    if first_round is not None and first_round + ROUNDS * n <= k:
        ends = [done[first_round + r * n - 1] for r in range(1, ROUNDS + 1)]
        for name, v in (('memory', [d[2] for d in ends]), ('memory of the card, free', [-d[3] for d in ends])):
            if any(v):
                lines.append(f'{name}, after each round: {" ".join(str(abs(x)) for x in v)} MB')
                if v[-1] - v[ROUNDS // 2 - 1] > GROWTH:
                    bad.append(f'{name}: {v[-1] - v[ROUNDS // 2 - 1]} MB more in the last {ROUNDS // 2} rounds')
    lines.append(f'memory at most {max((d[2] for d in done.values()), default=0)} MB')
    lines += ['WRONG: ' + b for b in bad] or ['nothing wrong']
    open(f'{a.out}/report.txt', 'w').write('\n'.join(lines) + '\n')
    print('\n'.join(lines))
    sys.exit(bool(bad))


if __name__ == '__main__':
    main()
