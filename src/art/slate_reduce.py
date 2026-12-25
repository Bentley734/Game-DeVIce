"""Fit the Slate COLLADA model to the Windows 1,024-vertex phone display.

This is specific to the two LP_1 / LP_2 meshes in the supplied Slate model.
The converter keeps the source axes, winding, normals and COLLADA UV convention.
Only the two LCD faces receive independent, top-down 0..1 UVs (tag 2000).
"""
from collections import Counter, defaultdict
from heapq import heappop, heappush
from math import atan2, sqrt
from xml.etree import ElementTree


# Corner order from the front. Source +X points towards the player.
LCD = {1321: (0., 0.), 1330: (1., 0.), 1265: (1., 1.), 1307: (0., 1.)}
LCD_TAG = 2000
PARTS = (
    (((0, 58, 90, 575, 578, 590, 602, 619), 636),),  # shell, recessed lip, back
    (
        ((0,), 36), ((57,), 50), ((116,), 50), ((173,), 36),  # Start, B, A, Select
        ((256, 259, 268, 285, 293), 120),                      # D-pad
        ((616, 650, 653), 72), ((845, 879, 882), 72),          # right and left shoulders
        ((1128,), 22), ((1192,), 26),                          # LEDs
        ((1256,), 80),                                         # glass and LCD
    ),
)


def _rows(values, width):
    return list(zip(*[iter(values)] * width, strict=True))


def _islands(vertex_count, triangles):
    """Group connected triangles by the smallest original vertex in each UV island."""
    parent = list(range(vertex_count))

    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for a, b, c in triangles:
        for j in (b, c):
            x, y = root(a), root(j)
            parent[max(x, y)] = min(x, y)
    groups = defaultdict(list)
    for tri in triangles:
        groups[root(tri[0])].append(tri)
    return groups, [root(i) for i in range(vertex_count)]


def _sub(a, b):
    return a[0] - b[0], a[1] - b[1], a[2] - b[2]


def _cross(a, b):
    return (a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0])


def _dot(a, b):
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2]


def _vertices(faces):
    return sorted({v for tri in faces for v in tri})


def _reduce(pos, uv, triangles, budget, pinned):
    """Endpoint quadric collapse. A seam's duplicate vertices move as a unit.

    Each vertex retains its original UV and normal. Faces are checked in both
    texture and object space before collapsing to prevent folds in the surface.
    """
    def normal(face):
        a, b, c = (pos[j] for j in face)
        return _cross(_sub(b, a), _sub(c, a))

    def area(face):
        a, b, c = (uv[j] for j in face)
        return (b[0]-a[0])*(c[1]-a[1]) - (c[0]-a[0])*(b[1]-a[1])

    # The DAE stores separate vertices at a texture seam, occasionally with
    # sub-micron floating-point differences. Merge only for geometric adjacency.
    seen = {}
    weld = [seen.setdefault(tuple(round(x, 5) for x in point), i) for i, point in enumerate(pos)]
    fixed = {weld[v] for v in pinned}
    faces = dict(enumerate(triangles))
    incident, planes = defaultdict(set), defaultdict(list)
    for i, f in faces.items():
        n = normal(f)
        scale = max(1e-10, sqrt(_dot(n, n)))
        n = tuple(x / scale for x in n)
        for v in f:
            incident[weld[v]].add(i)
            planes[weld[v]].append((n, _dot(n, pos[v])))

    def neighbours(a):
        return {weld[v] for i in incident[a] for v in faces[i]} - {a}

    border = {a for a in incident if any(len(incident[a] & incident[b]) == 1 for b in neighbours(a))}
    heap, revision = [], Counter()

    def push(a, b):
        if a in fixed or (a in border and b not in border):
            return
        delta = _sub(pos[a], pos[b])
        cost = sum((_dot(pos[b], n) - d)**2 for n, d in planes[a]) + .02 * _dot(delta, delta)
        heappush(heap, (cost, a, b, revision[a], revision[b]))

    def replacement(a, b, shared):
        # Only move a seam if there is a corresponding edge for each UV copy.
        mapping = {}
        for i in shared:
            old, new = (next(v for v in faces[i] if weld[v] == end) for end in (a, b))
            if mapping.setdefault(old, new) != new:
                return None
        changed = {}
        for i in incident[a] - shared:
            f = faces[i]
            g = tuple(mapping.get(v, v) for v in f)
            if f == g or area(f) * area(g) <= 0:
                return None
            m, n = normal(f), normal(g)
            if _dot(m, n) <= .25 * sqrt(_dot(m, m) * _dot(n, n)):
                return None
            changed[i] = g
        return changed

    for a in incident:
        for b in neighbours(a):
            push(a, b)
    while heap and len(faces) > budget:
        _, a, b, ra, rb = heappop(heap)
        if revision[a] != ra or revision[b] != rb or not incident[a] or not incident[b]:
            continue
        shared = incident[a] & incident[b]
        if not shared or len(neighbours(a) & neighbours(b)) != len(shared):
            continue
        changed = replacement(a, b, shared)
        if changed is None:
            continue
        for i in shared:
            for v in faces.pop(i):
                incident[weld[v]].remove(i)
        incident[b].update(incident[a])
        incident[a].clear()
        faces.update(changed)
        planes[b].extend(planes[a])
        revision[a] += 1
        revision[b] += 1
        for other in neighbours(b):
            push(b, other)
            push(other, b)
    return list(faces.values())


def _order(faces):
    """Prefer nearby faces in each fixed-size block used by body::meshlets."""
    remaining = dict(enumerate(faces))
    ordered, seen, count = [], set(), 0
    while remaining:
        key = max(remaining, key=lambda i: len(seen.intersection(remaining[i])))
        face = remaining.pop(key)
        if count == 120 or len(seen.union(face)) > 120:
            seen.clear()
            count = 0
        seen.update(face)
        ordered.append(face)
        count += 1
    return ordered


def _part(g, index):
    def channel(name, width):
        node = g.find(f'.//source[@id="meshId{index}-{name}"]/float_array')
        if node is None:
            raise ValueError(f"Missing Slate channel {index}/{name}")
        return _rows(map(float, node.text.split()), width)

    pos, normal, uv = channel("positions", 3), channel("normals", 3), channel("tex0", 2)
    poly = g.find(".//polylist")
    if poly is None or set(poly.findtext("vcount").split()) != {"3"} or any(
            int(i.get("offset", 0)) != 0 for i in poly.findall("input")):
        raise ValueError("Expected triangular Slate geometry with one shared index")
    triangles = _rows(map(int, poly.findtext("p").split()), 3)
    if (len(pos), len(triangles)) != [(1027, 1552), (1362, 1862)][index] or not (
            len(pos) == len(normal) == len(uv)):
        raise ValueError("Unexpected Slate model revision")
    groups, tags = _islands(len(pos), triangles)
    if set(groups) != {group for islands, _ in PARTS[index] for group in islands}:
        raise ValueError("Unexpected Slate UV islands")

    reduced = []
    for islands, goal in PARTS[index]:
        faces = [f for island in islands for f in groups[island]]
        if index == 0:
            # Keep the entire front shell recess, including its seam vertices.
            pinned = _vertices(groups[90])
            # The two straight side seams meet the back at intermediate
            # points. Pin both ends on both halves so the seam stays closed.
            pinned += [i for i,(x,_,z) in enumerate(pos) if abs(z) > .6646 and abs(x-.01215) < .0005]
            # In the front view the A/B and Start/Select recesses lose
            # their continuous curves before the outer shell loses detail.
            pinned += [i for i, (x,y,z) in enumerate(pos) if x > .128 and (
                (-.97 < y < -.055 and -.60 < z < -.03) or
                (-.97 < y < -.58 and abs(z) < .29))]
        elif islands == (1256,):
            pinned = list(LCD) + [v for v in _vertices(faces) if pos[v][0] < .110]
        elif len(islands) == 1:
            # Preserve a regular top ring on each round key and indicator.
            vertices = _vertices(faces)
            top = max(pos[v][0] for v in vertices)
            rim = [v for v in vertices if pos[v][0] == top]
            y, z = (sum(a) / len(a) for a in zip(*(pos[v][1:] for v in rim)))
            rim.sort(key=lambda v: atan2(pos[v][2] - z, pos[v][1] - y))
            pinned = rim[::4 if islands[0] == 1128 else 2]
        else:
            pinned = []
        reduced.extend(_reduce(pos, uv, faces, goal, pinned))

    if index == 1:
        # Split the live screen from the bezel at exactly its four original corners.
        new = {}
        for old, coord in LCD.items():
            new[old] = len(pos)
            pos.append(pos[old])
            normal.append(normal[old])
            uv.append(coord)
            tags.append(LCD_TAG)
        if sum(all(j in LCD for j in f) for f in reduced) != 2:
            raise ValueError("Slate LCD triangles not found")
        reduced = [tuple(new[j] for j in f) if all(j in LCD for j in f) else f for f in reduced]
    used = _vertices(reduced)
    compact = {old: new for new, old in enumerate(used)}
    p, n, uv, ids = ([channel[j] for j in used] for channel in (pos, normal, uv, tags))
    faces = _order([tuple(compact[j] for j in f) for f in reduced])
    return p, n, uv, faces, ids


def reduce_model(xml_bytes):
    """Return (positions, normals, UVs, triangles, source island IDs) per material."""
    tree = ElementTree.fromstring(xml_bytes)
    for element in tree.iter():
        element.tag = element.tag.rsplit("}", 1)[-1]
    geometries = tree.findall(".//geometry")
    if len(geometries) != 2:
        raise ValueError("Expected Slate LP_1 and LP_2")
    result = [_part(g, i) for i, g in enumerate(geometries)]
    vertices, count, blocks, used = 0, 0, 1, set()
    for pos, _, _, faces, _ in result:
        for f in faces:
            indices = {vertices + j for j in f}
            if count == 120 or len(used | indices) > 120:
                blocks += 1
                count = 0
                used.clear()
            used.update(indices)
            count += 1
        vertices += len(pos)
    if vertices > 1024 or blocks > 10:
        raise ValueError(f"Slate geometry exceeds display capacity ({vertices} vertices, {blocks} meshlets)")
    return result
