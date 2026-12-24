"""Shared helpers for the wild structures: a voxel canvas, text plans, checks, RON output and a tiny PNG renderer."""
import math, random, re, struct, zlib

def CH(i): return chr(ord('a')+i-1) if i <= 26 else chr(ord('A')+i-27) if i <= 52 else chr(ord('0')+i-53)

# Characters of text plans. ' ' and '.' leave the world alone.
LEG = {
    '_': 'air', '#': 'stonework', 'B': 'brick', 'p': 'plank', 'P': 'pine_log', 'W': 'paleleaf_log', 'Y': 'willow_log', 'E': 'elder_log',
    't': 'thatch', 'g': 'clearpane', 'G': 'saltglass', 'D': 'door', 'H': 'ladder', 'f': 'fence', 's': 'slab', 'S': 'stairs',
    'L': 'lantern', 'i': 'torch', 'b': 'bedroll', 'h': 'hearth', 'c': 'crate', 'n': 'bench', 'k': 'kiln', 'F': 'forge', 'm': 'loom', 'R': 'resonator',
    'r': 'rubble', 'v': 'gravel', 'a': 'sand', 'o': 'loam', 'T': 'meadow_turf', 'u': 'mud', 'e': 'peat', 'y': 'clay', 'C': 'chalk', 'x': 'cobweb',
    'w': 'water', 'M': 'emberflow', 'q': 'quicksilt', 'I': 'ice', 'N': 'snow', 'O': 'stone', 'd': 'deepstone', 'l': 'wool', 'Z': 'glasstone',
    '*': 'lumen', 'K': 'keening_shard', 'X': 'harrow_ore', 'U': 'russet_ore', 'V': 'wen_ore', 'z': 'salt_crystal', 'j': 'char_seam',
    '+': 'standing_stone', 'A': 'altar', '$': 'shrine', '@': 'waystone', '!': 'bell', '^': 'cairn', '%': 'bramble', '~': 'moss', ',': 'tall_grass',
    '"': 'fern', "'": 'mushroom', ':': 'glowcap', ';': 'chert', '=': 'path', '&': 'hive', '?': 'scarecrow', '1': 'daisy', '2': 'bluebell', '3': 'poppy',
    '4': 'tilled_soil', '5': 'knobroot_ripe', '6': 'gourd_ripe', '7': 'hullgrain_ripe', '8': 'duskberry_bush_ripe', '9': 'boundary_stone', '0': 'elder_sapling',
    'J': 'paleleaf_leaves', 'Q': 'pine_leaves', '/': 'willow_leaves', '\\': 'elder_leaves', '<': 'reed', '>': 'lily', '|': 'kelp',
}

class S:
    def __init__(s, key, name, sx, sy, sz, sink=0, tags=("find",), story=""):
        s.key, s.name, s.sx, s.sy, s.sz, s.sink, s.tags, s.story = key, name, sx, sy, sz, sink, tuple(tags), story
        s.g = [[[None] * sx for _ in range(sz)] for _ in range(sy)]
        s.rng = random.Random(key); s.ok_loose = set(); s.ok = set()
    def inb(s, x, y, z): return 0 <= x < s.sx and 0 <= y < s.sy and 0 <= z < s.sz
    def set(s, x, y, z, b):
        if s.inb(x, y, z): s.g[y][z][x] = b
        elif not getattr(s, 'clip', False):
            s.oob = getattr(s, 'oob', 0) + 1
            if getattr(s, 'oob', 0) == 1: s.first_oob = (x, y, z, b)
    def get(s, x, y, z): return s.g[y][z][x] if s.inb(x, y, z) else None
    def box(s, x0, y0, z0, x1, y1, z1, b):
        for y in range(min(y0, y1), max(y0, y1)+1):
            for z in range(min(z0, z1), max(z0, z1)+1):
                for x in range(min(x0, x1), max(x0, x1)+1): s.set(x, y, z, b)
    def walls(s, x0, y0, z0, x1, y1, z1, b):
        for y in range(y0, y1+1):
            for z in range(z0, z1+1):
                for x in range(x0, x1+1):
                    if x in (x0, x1) or z in (z0, z1): s.set(x, y, z, b)
    def room(s, x0, y0, z0, x1, y1, z1, wall, floor=None, ceil=None):
        """Hollow box: floor at y0, ceiling at y1, air between."""
        s.box(x0, y0, z0, x1, y1, z1, wall)
        s.box(x0+1, y0+1, z0+1, x1-1, y1-1, z1-1, 'air')
        if floor: s.box(x0+1, y0, z0+1, x1-1, y0, z1-1, floor)
        if ceil: s.box(x0+1, y1, z0+1, x1-1, y1, z1-1, ceil)
    def disc(s, cx, y, cz, r, b, y1=None):
        for yy in range(y, (y if y1 is None else y1)+1):
            for z in range(int(cz-r-1), int(cz+r+2)):
                for x in range(int(cx-r-1), int(cx+r+2)):
                    if (x-cx)**2 + (z-cz)**2 <= r*r and s.inb(x, yy, z): s.set(x, yy, z, b)
    def circ(s, cx, y, cz, r, b, y1=None, t=1.0):
        for yy in range(y, (y if y1 is None else y1)+1):
            for z in range(int(cz-r-1), int(cz+r+2)):
                for x in range(int(cx-r-1), int(cx+r+2)):
                    d = (x-cx)**2 + (z-cz)**2
                    if (r-t)**2 < d <= r*r and s.inb(x, yy, z): s.set(x, yy, z, b)
    def dome(s, cx, y, cz, r, b, t=1.0, squash=1.0, fill=None):
        """Upper half of a sphere standing on layer y. squash < 1 flattens it."""
        for yy in range(y, y + int(r*squash) + 1):
            for z in range(int(cz-r-1), int(cz+r+2)):
                for x in range(int(cx-r-1), int(cx+r+2)):
                    d = (x-cx)**2 + (z-cz)**2 + ((yy-y)/squash)**2
                    if not s.inb(x, yy, z): continue
                    if (r-t)**2 < d <= r*r: s.set(x, yy, z, b)
                    elif d <= (r-t)**2 and fill: s.set(x, yy, z, fill)
    def line(s, a, c, b):
        n = max(abs(c[0]-a[0]), abs(c[1]-a[1]), abs(c[2]-a[2]), 1)
        for i in range(n+1): s.set(round(a[0]+(c[0]-a[0])*i/n), round(a[1]+(c[1]-a[1])*i/n), round(a[2]+(c[2]-a[2])*i/n), b)
    def plan(s, y, rows, x0=0, z0=0, y1=None, leg=None):
        """Stamp a text plan (rows north to south) on layers y..y1."""
        if isinstance(rows, str): rows = [r for r in rows.split('\n')]
        if rows and rows[0].strip() == '' : rows = rows[1:]
        for yy in range(y, (y if y1 is None else y1)+1):
            for dz, row in enumerate(rows):
                for dx, ch in enumerate(row):
                    if ch in ' .': continue
                    b = (leg or {}).get(ch) or LEG.get(ch)
                    if b is None: raise SystemExit("%s: unknown plan char %r" % (s.key, ch))
                    s.set(x0+dx, yy, z0+dz, b)
    def swap(s, a, b, p=1.0, box=None):
        """Replace block a by b with probability p (weathering)."""
        x0, y0, z0, x1, y1, z1 = box or (0, 0, 0, s.sx-1, s.sy-1, s.sz-1)
        for y in range(y0, y1+1):
            for z in range(z0, z1+1):
                for x in range(x0, x1+1):
                    if s.g[y][z][x] == a and s.rng.random() < p: s.g[y][z][x] = b
    def top(s, x, z, y0=0, y1=None):
        """Highest layer with a solid block in column (x, z), or -1."""
        for y in range((s.sy-1 if y1 is None else y1), y0-1, -1):
            b = s.g[y][z][x]
            if b not in (None, 'air') and b in SOLID: return y
        return -1
    def crumble(s, x0, z0, x1, z1, y_keep, p=0.5, rubble='rubble', blocks=None, maxcut=3):
        """Break the top off walls: columns lose 0..maxcut blocks above y_keep; some leave rubble at the foot."""
        for z in range(z0, z1+1):
            for x in range(x0, x1+1):
                t = s.top(x, z)
                if t <= y_keep or (blocks and s.g[t][z][x] not in blocks): continue
                if s.rng.random() < p:
                    cut = s.rng.randint(1, maxcut)
                    for y in range(t, max(y_keep, t-cut), -1): s.g[y][z][x] = 'air' if s.g[y][z][x] is not None else None
    def strew(s, y, cells, b, n):
        """Put n blocks b on free cells out of the list, on layer y."""
        cells = [c for c in cells if s.get(c[0], y, c[1]) in (None, 'air')]
        s.rng.shuffle(cells)
        for (x, z) in cells[:n]: s.set(x, y, z, b)
    def ron(s):
        pal = ['air']
        def c(b):
            if b not in pal[1:]: pal.append(b)
            return CH(pal[1:].index(b) + 1)
        L = ",\n    ".join("[" + ", ".join('"' + "".join('.' if b is None else c(b) for b in r) + '"' for r in lay) + "]" for lay in s.g)
        tags = ", ".join('"%s"' % t for t in s.tags); p = ", ".join('"%s"' % x for x in pal)
        lore = getattr(s, 'lore', None) or s.story
        return '(key: "%s", name: "%s", lore: "%s", tags: [%s], size: (%d, %d, %d), sink: %d, palette: [%s], layers: [\n    %s\n]),' % (s.key, s.name, lore.replace('"', "'"), tags, s.sx, s.sy, s.sz, s.sink, p, L)

# ---------------------------------------------------------------- block facts
BLOCKS = {}; SOLID = set(); CUBE = set()
def load_blocks(path):
    import glob, os
    src = "\n".join(open(f).read() for f in sorted(glob.glob(os.path.dirname(path) + '/*.ron'), key=lambda f: (not f.endswith('base.ron'), f)))
    for e in re.split(r'\n\s*\(key: ', src)[1:]:
        k = re.match(r'"(\w+)"', e).group(1)
        if k in BLOCKS: continue
        sh = re.search(r'\bshape: (\w+)', e); sol = re.search(r'Solid: (\d+)', e); base = re.search(r'base: 0x(\w+)', e); top = re.search(r'top: 0x(\w+)', e)
        pm = re.search(r'props: \{([^}]*)\}', e); tm = re.search(r'tags: \[([^\]]*)\]', e); role = re.search(r'\brole: (\w+)', e)
        pr = dict((a, int(v)) for a, v in re.findall(r'(\w+): (\d+)', pm.group(1))) if pm else {}
        tags = re.findall(r'"(\w+)"', tm.group(1)) if tm else []
        BLOCKS[k] = dict(shape=sh.group(1) if sh else 'Cube', solid=int(sol.group(1)) if sol else 0, col=int(base.group(1), 16) if base else 0x9A9488, top=int(top.group(1), 16) if top else None, props=pr, tags=tags, role=role.group(1) if role else '')
    for k, b in BLOCKS.items():
        if b['solid'] >= 50: SOLID.add(k)
        if b['solid'] >= 50 and b['shape'] in ('Cube', 'Slab', 'Stairs'): CUBE.add(k)

HANG = ('lantern', 'bell', 'hive')
def hangs(b): return BLOCKS.get(b, {}).get('shape') == 'Hanging'
def stands(b): return BLOCKS.get(b, {}).get('shape') in ('Cross', 'Crop', 'Tuft', 'Mushroom', 'Lump', 'Post', 'Crystal', 'Door', 'Fence') or b in ('bedroll', 'crate', 'bench')
PLANTS = ('tall_grass', 'fern', 'mushroom', 'glowcap', 'bramble', 'daisy', 'bluebell', 'poppy', 'hullgrain_crop', 'hullgrain_ripe', 'knobroot_crop', 'knobroot_ripe',
          'duskberry_bush', 'duskberry_bush_ripe', 'gourd_crop', 'gourd_ripe', 'paleleaf_sapling', 'pine_sapling', 'willow_sapling', 'elder_sapling', 'moss', 'chert', 'reed')

def check(s):
    """Problems a stamped structure would show in the world. Returns a list of strings."""
    out = []
    if getattr(s, 'oob', 0): out.append("%d writes outside the box, first %s" % (s.oob, s.first_oob))
    if max(s.sx, s.sy, s.sz) > 48: out.append("too big")
    used = set(b for lay in s.g for r in lay for b in r if b)
    if len(used) > 59: out.append("palette %d" % len(used))
    for b in used:
        if b != 'air' and b not in BLOCKS: out.append("unknown block " + b)
    wet = 'water' in s.tags; under = 'underground' in s.tags
    def solid(x, y, z): return s.get(x, y, z) in SOLID
    logs = [(x, y, z) for y in range(s.sy) for z in range(s.sz) for x in range(s.sx) if s.g[y][z][x] and s.g[y][z][x].endswith('_log')]
    for y in range(s.sy):
        for z in range(s.sz):
            for x in range(s.sx):
                b = s.g[y][z][x]
                if b in (None, 'air'): continue
                at = "%s at %d,%d,%d" % (b, x, y, z); below = s.get(x, y-1, z)
                if (x, y, z) in s.ok: continue
                if hangs(b) and not (solid(x, y+1, z) or hangs(s.get(x, y+1, z)) or s.get(x, y+1, z) in ('fence', 'chain') or BLOCKS.get(s.get(x, y+1, z), {}).get('shape') in ('Fence', 'Post')): out.append(at + " hangs from nothing")
                if b == 'ladder' and not any(s.get(x+dx, y, z+dz) in CUBE for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))): out.append(at + " has no wall")
                if b == 'torch' and not (below in SOLID or any(s.get(x+dx, y, z+dz) in CUBE for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)))) and not (below is None and y <= s.sink): out.append(at + " floats")
                if stands(b) and b != 'cobweb' and not (wet and BLOCKS[b]['shape'] in ('Cross', 'Tuft', 'Lump', 'Post')):
                    if not (below in SOLID or (BLOCKS.get(below, {}).get('shape') in ('Fence', 'Door', 'Post', 'Slab', 'Stairs', 'Pane') ) or (below == 'water' and b in ('reed', 'kelp', 'lampkelp', 'sea_fan', 'bubblewort', 'breadrush')) or (below == b and BLOCKS[b]['shape'] in ('Cross', 'Post')) or (below is None and (y <= s.sink + 1 or under))):
                        if not (BLOCKS[b]['shape'] in ('Fence', 'Post') and (s.get(x, y+1, z) in SOLID or any(s.get(x+dx, y, z+dz) in SOLID for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))))): out.append(at + " stands on nothing (%s)" % below)
                if b.endswith('_leaves') and b != 'paleleaf_leaves_x' and not any(abs(x-a)+abs(y-c)+abs(z-d) <= 5 for a, c, d in logs): out.append(at + " too far from a trunk")
                if BLOCKS.get(b, {}).get('props', {}).get('Loose') and (x, y, z) not in s.ok_loose:
                    if below == 'air' or (below is not None and below not in SOLID and BLOCKS.get(below, {}).get('props', {}).get('Fluid') is None): out.append(at + " is loose over " + str(below))
                if BLOCKS.get(b, {}).get('shape') == 'Liquid' and (x, y, z) not in s.ok_loose:
                    for dx, dy, dz in ((1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)):
                        n = s.get(x+dx, y+dy, z+dz); inside = s.inb(x+dx, y+dy, z+dz)
                        if n == 'air' or (n is None and not (wet or under or (dy == -1 and y == 0)) and not (inside and y <= s.sink and False)) or (n is not None and n not in SOLID and n != b and n != 'air' and BLOCKS[n]['shape'] != 'Liquid' and n not in ('lily', 'kelp', 'reed') and BLOCKS[n]['shape'] not in ('Carpet', 'Cross', 'Tuft') and n != 'raftleaf'):
                            out.append(at + " can leak to %s" % n); break
    return out

# ---------------------------------------------------------------- pictures
def png(path, w, h, px):
    raw = b''.join(b'\x00' + bytes(px[y*w*3:(y+1)*w*3]) for y in range(h))
    def chunk(t, d): return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d) & 0xffffffff)
    open(path, 'wb').write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw, 6)) + chunk(b'IEND', b''))

def shade(c, f): return (min(255, int((c >> 16 & 255)*f)), min(255, int((c >> 8 & 255)*f)), min(255, int((c & 255)*f)))

def iso(s, u=4, cut=None, ycut=None):
    """Isometric picture looking north-west (south and east faces visible). cut = keep only z <= cut; ycut = keep only y <= ycut.
    Returns (w, h, pixels)."""
    W = (s.sx + s.sz) * u + 4; Hh = (s.sx + s.sz) * u // 2 + s.sy * u + 6
    px = bytearray([236, 232, 222] * (W * Hh))
    def put(X, Y, c):
        if 0 <= X < W and 0 <= Y < Hh: i = (Y*W + X)*3; px[i] = c[0]; px[i+1] = c[1]; px[i+2] = c[2]
    def vis(x, y, z):
        if not s.inb(x, y, z): return True
        if (cut is not None and z > cut) or (ycut is not None and y > ycut): return True
        b = s.g[y][z][x]
        return b in (None, 'air') or BLOCKS[b]['shape'] not in ('Cube',) or b in ('ice', 'saltglass')
    for d in range(s.sx + s.sz - 1):
        for x in range(max(0, d - s.sz + 1), min(s.sx, d + 1)):
            z = d - x
            if cut is not None and z > cut: continue
            for y in range(s.sy if ycut is None else min(s.sy, ycut+1)):
                b = s.g[y][z][x]
                if b in (None, 'air'): continue
                B = BLOCKS[b]; col = B['col']; sh = B['shape']
                ox = (x - z + s.sz) * u; oy = (x + z) * u // 2 + (s.sy - y) * u
                if sh in ('Cube', 'Liquid', 'Slab', 'Stairs', 'Door', 'Pane', 'Fence', 'Post', 'Hanging', 'Ladder', 'Lump', 'Crystal'):
                    thin = sh in ('Fence', 'Post', 'Ladder', 'Hanging', 'Lump', 'Crystal'); hh = u // 2 if sh in ('Slab', 'Liquid') else u
                    t, so, ea = vis(x, y+1, z), vis(x, y, z+1), vis(x+1, y, z)
                    if not (t or so or ea): continue
                    glow = 1.25 if 'Glow' in B['props'] else 1.0
                    for i in range(u):
                        if thin and not (u//3 <= i < u - u//3 + 1): continue
                        for j in range(hh):
                            if so: put(ox - u + i, oy - hh + j + i//2 + u//2 + (u - hh)//1 * 0, shade(col, 0.72*glow))
                            if ea: put(ox + i, oy - hh + j + (u - 1 - i)//2 + u//2, shade(col, 0.86*glow))
                    if t:
                        tc = B['top'] or col
                        for i in range(-u, u):
                            k = (u - abs(i + 0.5)) / 2
                            for j in range(int(-k), int(k) + 1):
                                if thin and (abs(i) > u//3 or abs(j) > u//4): continue
                                put(ox + i, oy - hh + u//2 + j, shade(tc, 1.04*glow))
                else:
                    for j in range(u//2 + 1): put(ox, oy - j + u//2, shade(col, 1.0)); put(ox - 1, oy - j + u//2, shade(col, 0.85))
    return W, Hh, px

def sheet(path, pics, cols=3, pad=6):
    """Lay several (w, h, px) pictures out on one sheet."""
    rows = [pics[i:i+cols] for i in range(0, len(pics), cols)]
    W = max(sum(p[0] + pad for p in r) for r in rows) + pad; H = sum(max(p[1] for p in r) + pad for r in rows) + pad
    px = bytearray([236, 232, 222] * (W * H)); y0 = pad
    for r in rows:
        x0 = pad
        for (w, h, p) in r:
            for y in range(h): px[((y0+y)*W + x0)*3:((y0+y)*W + x0 + w)*3] = p[y*w*3:(y+1)*w*3]
            x0 += w + pad
        y0 += max(p[1] for p in r) + pad
    png(path, W, H, px)

def text(s, layers=None):
    """Layers as text with a readable legend (first letters), for review."""
    inv = {v: k for k, v in LEG.items()}
    out = []
    for y in (layers if layers is not None else range(s.sy)):
        out.append("-- %s layer %d%s" % (s.key, y, " (ground)" if y == s.sink else ""))
        for r in s.g[y]: out.append("".join('.' if b is None else inv.get(b, '?') for b in r))
    return "\n".join(out)

def pockets(s):
    """Connected open spaces. Open = air, non-solid things, doors, ladders, stairs, slabs; and untouched cells at or above ground for surface layouts.
    Returns [(size, sample cell, touches_outside)] for every pocket, biggest first."""
    under = 'underground' in s.tags; wet = 'water' in s.tags
    def open_(x, y, z):
        b = s.g[y][z][x]
        if b is None: return (not under) and (y > s.sink or wet)
        return b == 'air' or b not in SOLID or b in ('bedroll',) or BLOCKS[b]['shape'] in ('Liquid', 'Door', 'Ladder', 'Stairs', 'Slab', 'Fence', 'Pane', 'Carpet')
    seen = set(); out = []
    for y in range(s.sy):
        for z in range(s.sz):
            for x in range(s.sx):
                if (x, y, z) in seen or not open_(x, y, z): continue
                st = [(x, y, z)]; seen.add((x, y, z)); n = 0; edge = False; real = 0
                while st:
                    a, b, c = st.pop(); n += 1
                    if s.g[b][c][a] is not None: real += 1
                    if s.g[b][c][a] is None or a in (0, s.sx - 1) or c in (0, s.sz - 1) or b == s.sy - 1: edge = True
                    for dx, dy, dz in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)):
                        p = (a + dx, b + dy, c + dz)
                        if s.inb(*p) and p not in seen and open_(*p): seen.add(p); st.append(p)
                if real: out.append((real, (x, y, z), edge))
    return sorted(out, reverse=True)
