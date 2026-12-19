#!/usr/bin/env python3
"""A stand-in for cadrt's `serve` (docs/PROTOCOL.md in cadrt) for the client's tests: it writes
each request to $FAKE_LOG and answers from a fixed table."""
import os, struct, sys

def hx(x):
    return format(struct.unpack('<Q', struct.pack('<d', x))[0], 'x')

log = open(os.environ['FAKE_LOG'], 'a')
version = os.environ.get('FAKE_VERSION', '1')
for line in sys.stdin:
    words = line.split()
    log.write(line); log.flush()
    op = words[0] if words else ''
    if op == 'hello':
        out = f'ok cadrt {version}'
    elif op in ('block', 'join', 'cut', 'moved', 'shell'):
        out = 'ok 7'
    elif op == 'mass':
        out = 'ok ' + ' '.join(hx(x) for x in [52.0, 24.0, 1.0, 1.5, 2.0] + [float(i) for i in range(9)])
    elif op == 'bounds':
        out = 'ok ' + ' '.join(hx(x) for x in [0, 0, 0, 2, 3, 4])
    elif op == 'faces':
        f = [hx(x) for x in [6.0, 0, 0, 0, 2, 3, 0, 0, 0, 0, 0, 0, -1, 1, 0, 0, 0]]
        out = 'ok 1\nplane ' + ' '.join(f)
    elif op == 'edges':
        e = [hx(x) for x in [0, 0, 0, 1, 0, 0, 2, 0, 0]]
        out = 'ok 1\nline ' + ' '.join(e) + ' 0 3'
    elif op == 'chamfer':
        out = 'ok 8'
    elif op == 'free':
        out = 'ok'
    elif op == 'fillet':
        out = 'no failed a ball of that radius finds nowhere to roll'
    else:
        out = f'no unsupported the request {op}'
    sys.stdout.write(out + '\n'); sys.stdout.flush()
