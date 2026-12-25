"""Compile the supplied Slate COLLADA export into a Game DeVIce mesh and material.

Run from the project root with Python, NumPy and Pillow. The importer expects
the unmodified Slate ZIP. This is a build step. The player never opens a ZIP.
"""
from pathlib import Path
import hashlib
import io
import struct
import sys
import zipfile

import numpy as np
from PIL import Image

BASE = Path(__file__).parent
SOURCE = '226005693fa8d9286aa1bbe282d0dc6faf1751e11eb3979df2a160038edea6e6'
LCD = (46, 40, 420, 280)
# Each island has a rectangle in the DAE and a pixel rectangle in the
# game's 512x1024 material. Coordinates are normalized only at export.
# The rotated lens uses the full width. The keys each keep their own UVs.
TILES = [
    (1, (0, 0, .422, .619), (0, 386, 342, 502), False),
    (1, (.419, .014, .815, .61), (344, 386, 168, 228), False),
    (1, (0, .620, .384, 1), (344, 616, 168, 165), False),
    (1, (.814, 0, .892, .775), (344, 783, 168, 170), False),
    (2, (.615, 0, 1, 1), (0, 890, 342, 134), True),
    (2, (0, .807, .615, 1), (344, 955, 168, 69), False),
    (2, None, (0, 0, 512, 384), True),
]


def map_uv(tile, u, v):
    if tile == 6:
        return 46 + (v - .06119) * 420 / .67451, 40 + (u - .06016) * 280 / .45234
    _, (s, t, a, b), (x, y, w, h), rotate = TILES[tile]
    r, c = (u-s)/(a-s), (v-t)/(b-t)
    return (x + c*w, y + r*h) if rotate else (x + r*w, y + c*h)


def uv_at(part, island, u, v):
    if part == 1:
        tile = {0: 0, 58: 1, 90: 0, 590: 2}.get(island, 3)
    elif island == 2000:
        return (LCD[0]+u*LCD[2])/512, (LCD[1]+v*LCD[3])/1024
    elif island == 1256:
        tile = 6
    elif island in (653, 285, 1128, 1192):
        tile = 5
    else:
        tile = 4
    x, y = map_uv(tile, u, v)
    x0, y0, w, h = TILES[tile][2]
    assert x0 <= x <= x0+w and y0 <= y <= y0+h, (part, island, tile, u, v)
    return x/512, y/1024


def metal_finish(verts, faces):
    """Bake the metal's bevels in UV space. The host has no roughness channel."""
    data = np.asarray(verts)
    uv = data[:, 6:8] * [512, 1024] - [0, 386]
    positions = data[:, :3] * 1000
    gain = np.ones((502*4, 342*4), np.float32)
    for tri in np.asarray(faces):
        tex = uv[tri]
        if tex[:, 0].max() > 342 or tex[:, 1].min() < 0 or tex[:, 1].max() > 502:
            continue
        tex *= 4
        points = positions[tri]
        mat = np.column_stack((tex, np.ones(3)))
        if abs(np.linalg.det(mat)) < 1e-7:
            continue
        left, top = np.floor(tex.min(0)).astype(int)
        right, bottom = np.ceil(tex.max(0)).astype(int)
        y, x = np.mgrid[top:bottom, left:right]
        w = np.stack((x+.5, y+.5, np.ones_like(x)), -1) @ np.linalg.inv(mat)
        mask = w.min(-1) >= -1e-6
        depth = w[mask] @ points[:, 1]
        a, b, c = points
        n = np.cross(b-a, c-a)
        n /= max(1e-12, np.linalg.norm(n))
        # The three button recesses share the front's UV chart. The walls
        # reflect a narrow strip of light at the lower edge of each well.
        if points[:, 1].max() < 1.1 and points[:, 2].mean() < -6 and abs(points[:, 0].mean()) < 36:
            if np.ptp(points[:, 1]) > 1.9:
                shade = .16 + .23*max(n[2], 0) + 1.40*max(n[2], 0)**3 * ((depth+1.22)/2.24)**3
            elif points[:, 1].min() > .9:
                shade = .79
            else:
                shade = 1.
        else:
            shade = .29 + .71*max(-n[1], 0) + .38*max(n[2], 0)
        gain[y[mask], x[mask]] = shade
    return gain.reshape(502,4,342,4).mean(axis=(1,3))


def material(z, finish):
    # Sample the original diffuse, ambient occlusion and tangent-space normals.
    # The phone material accepts only a single live RGBA surface, so bake soft
    # highlights on machined edges and recessed lettering before mip reduction.
    pixels = np.zeros((1024, 512, 4), np.uint8)
    pixels[:, :, 3] = 255
    for part in (1, 2):
        def read(name):
            ext = 'png' if name == 'normal' else 'jpeg'
            src = z.read(f'textures/LP_{part}_{name}.{ext}')
            with Image.open(io.BytesIO(src)) as tex:
                assert tex.size == (4096, 4096)
                return np.asarray(tex)
        base, ao, normal = read('albedo'), read('AO'), read('normal')
        rough = read('roughness')
        for tile, (layer, src, (x, y, w, h), rotate) in enumerate(TILES):
            if part != layer:
                continue
            gy, gx = np.mgrid[:h,:w].astype(np.float32)
            rgb = np.zeros((h,w,3), np.float32)
            for a in range(4):
                for b in range(4):
                    xx, yy = gx+(a+.5)/4, gy+(b+.5)/4
                    if tile == 6:
                        u = (yy-40)*.45234/280 + .06016
                        v = (xx-46)*.67451/420 + .06119
                    else:
                        s, t, i, j = src
                        uu, vv = (yy/h, xx/w) if rotate else (xx/w, yy/h)
                        u, v = s+(i-s)*uu, t+(j-t)*vv
                    ix = (4096*u).astype(int).clip(0,4095)
                    iy = (4096*(1-v)).astype(int).clip(0,4095)
                    ns = normal[iy,ix].astype(np.float32)/127.5-1
                    slope = (ns[:,:,0]-ns[:,:,1]) * .67
                    if rotate:
                        slope = -slope
                    shade = .33 + .67 * ao[iy,ix].astype(np.float32)/255
                    tint = base[iy,ix].astype(np.float32)
                    if part == 1:
                        # Preserve the slightly cool graphite and the grain of the
                        # original metal. The narrow sides are mostly in shade.
                        tint *= [.87, .88, 1.015]
                        spec = 17 * slope + (80 - rough[iy,ix].astype(np.float32)) * .43
                        shade *= finish if tile == 0 else (.34 if tile == 3 else .7)
                    elif tile == 6:
                        tint = tint * .94 + 5
                        spec = 36 * slope
                    else:
                        tint = tint * .74 + 18
                        spec = 44 * slope
                    rgb += ((tint + spec[:,:,None])*shade[:,:,None]).clip(0,255)
            pixels[y:y+h,x:x+w,:3] = np.rint(rgb/16).astype(np.uint8)
    # Never include the supplied static LCD picture. Reserve the entire
    # aperture and a filtering gutter for the cartridge.
    x, y, w, h = LCD
    pixels[y-2:y+h+2, x-2:x+w+2, :3] = 0
    return pixels


def vertex(part, island, p, n, uv):
    x, y, z = p
    # Keep the source silhouette, grille and control positions. Thumb poses
    # use this model's measured key locations in handheld space.
    sx = .05935
    px, py, pz = -z*sx, (.108-x)*sx, y*sx-.00725
    key = 0
    if part == 2:
        key = {0: 4, 173: 3, 116: 1, 57: 2, 616: 7, 650: 7, 653: 7,
               845: 6, 879: 6, 882: 6, 256: 5, 259: 5, 268: 5, 285: 5, 293: 5,
               1128: 8, 1192: 9, 2000: 10}.get(island, 0)
    # Keep the caps recessed while allowing room for a full button press.
    if key in (1,2):
        py -= .00080
    elif key in (3,4):
        py -= .00060
    elif key == 5:
        py -= .00017
    nx, ny, nz = n
    return (px, py, pz, -nz, -nx, ny, *uv_at(part,island,*uv), key)


def compile_mesh(xml):
    from slate_reduce import reduce_model
    verts, faces = [], []
    for part,(p,n,uv,tri,tags) in enumerate(reduce_model(xml), 1):
        offset = len(verts)
        for island, pos, norm, tex in zip(tags,p,n,uv,strict=True):
            verts.append(vertex(part,island,pos,norm,tex))
        faces += [tuple(offset+i for i in t) for t in tri]
    print(f'Slate: {len(verts)} vertices, {len(faces)} triangles')
    assert 0 < len(verts) <= 1024 and 0 < len(faces) <= 1200
    data = bytearray(struct.pack('<HH',len(verts),len(faces)))
    for v in verts:
        data.extend(struct.pack('<8fB',*v))
    for f in faces:
        data.extend(struct.pack('<3H',*f))
    return data, metal_finish(verts, faces)


def main(path):
    data = Path(path).read_bytes()
    if hashlib.sha256(data).hexdigest() != SOURCE:
        raise ValueError('Expected the original game-boy-advance-sp-slate.zip export')
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        with zipfile.ZipFile(io.BytesIO(z.read('source/model.zip'))) as inner:
            mesh, finish = compile_mesh(inner.read('model/model.dae'))
        tex = material(z, finish)
    (BASE/'slate.mesh').write_bytes(mesh)
    (BASE/'slate.rgba').write_bytes(tex.tobytes())


if __name__ == '__main__':
    main(sys.argv[1])
