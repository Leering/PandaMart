"""Build one original Motor Gallery render mesh and a compound collision source."""

import argparse
import json
import math
import struct
from collections import Counter, defaultdict
from pathlib import Path

BLUEPRINT = Path(__file__).with_name("shell.json")


def point(*xyz):
    return tuple(round(n, 6) for n in xyz)


def bounds(lo, hi):
    return dict(min=lo, max=hi,
                center=point(*((a+b)/2 for a, b in zip(lo, hi))),
                half_extents=point(*((b-a)/2 for a, b in zip(lo, hi))))


def bridge(mesh, lower, upper, material, reverse=False):
    """Join matching counterclockwise sections. Wind the inside towards the room."""
    for i, a in enumerate(lower):
        j = (i+1) % len(lower)
        face = (a, lower[j], upper[j], upper[i])
        if reverse:
            face = face[::-1]
        name = material if isinstance(material, str) else material[i]
        mesh.append((name, face[:3]))
        mesh.append((name, (face[0], face[2], face[3])))


def cap(mesh, ring, finish, up):
    center = point(0, 0, ring[0][2])
    for i, a in enumerate(ring):
        b = ring[(i+1) % len(ring)]
        mesh.append((finish, (center, a, b) if up else (center, b, a)))


def box_mesh(part):
    """Separate, closed solids for a compound shape. Keep vertices local to each box."""
    x, y, z = part["min"]
    X, Y, Z = part["max"]

    def ring(h):
        return [(x, y, h), (X, y, h), (X, Y, h), (x, Y, h)]

    mesh = []
    name = part["name"]
    bridge(mesh, ring(z), ring(Z), name)
    for a, b, c, d in (ring(z)[::-1], ring(Z)):
        mesh.extend([(name, (a, b, c)), (name, (a, c, d))])
    return mesh


def build(plan):
    sx, sy = plan["slab_half_size_m"]
    base, roof = plan["base_z_m"], plan["roof_z_m"]
    floors, height = plan["floor_z_m"], plan["clear_height_m"]
    x, dx = plan["end_wall_x_m"], plan["end_wall_thickness_m"]/2
    y, dy = plan["long_pane_y_m"], plan["long_pane_thickness_m"]/2
    window = plan["east_pane_half_width_m"]
    ix, iy, ox, oy = x-dx, y-dy, x+dx, y+dy
    if not (sx > ox > ix > .5 and sy > oy > iy > window+.5 and window > 0
            and base < -.3 and height > 0):
        raise ValueError("Invalid wall, slab or trim dimensions")
    tops = floors[1:] + [roof]
    if not floors or floors[0] != 0 or any(top <= z+height+.1 for z, top in zip(floors, tops)):
        raise ValueError("Expected a ground floor at zero and space for each ceiling slab")

    def ring(w, d, z):
        # The east jambs are the only two extra edges. Every long face
        # has just four corners, including its glass and its returns.
        return [point(a, b, z) for a, b in
                ((-w, -d), (w, -d), (w, -window), (w, window), (w, d), (-w, d))]

    def glazing(solid):
        return ["glass", solid, "glass", solid, "glass", solid]

    mesh = []
    boxes = []

    def part(name, surface, lo, hi):
        boxes.append(dict(name=name, surface=surface, **bounds(point(*lo), point(*hi))))

    def interior(z, fill, border, up):
        edge = ring(ix, iy, z)
        for offset, finish in ((border, "graphite"), (border+.025, "bronze"),
                               (border+.083, fill), (border+.092, "bronze")):
            section = ring(ix-offset, iy-offset, z)
            bridge(mesh, edge, section, finish, reverse=not up)
            edge = section
        cap(mesh, edge, fill, up)

    outer = ring(sx, sy, base)
    cap(mesh, outer, "graphite", False)
    for z, finish in ((-.25, "graphite"), (-.218, "bronze"), (0, "graphite")):
        section = ring(sx, sy, z)
        bridge(mesh, outer, section, finish)
        outer = section
    part("base", "solid", (-sx, -sy, base), (sx, sy, 0))

    # A continuous exterior surrounds three closed cavities. Each upper slab
    # serves as both the lower room's ceiling and the next room's floor.
    for i, (floor, top) in enumerate(zip(floors, tops), 1):
        ceiling = floor + height
        for w, d, z, finish in (
            (ox, oy, floor, "basalt"), (ox, oy, ceiling, glazing("graphite")),
            (sx, sy, ceiling, "soffit"), (sx, sy, ceiling+.05, "graphite"),
            (sx, sy, ceiling+.075, "bronze"), (sx, sy, top, "graphite"),
        ):
            section = ring(w, d, z)
            bridge(mesh, outer, section, finish)
            outer = section

        bridge(mesh, ring(ix, iy, floor), ring(ix, iy, ceiling), glazing("walnut"), True)
        interior(floor, "basalt", .24, True)
        interior(ceiling, "soffit", .38, False)

        slab = "roof" if i == len(floors) else f"slab_{i+1}"
        part(slab, "solid", (-sx, -sy, ceiling), (sx, sy, top))
        part(f"south_{i}", "glass", (-ox, -oy, floor), (ox, -iy, ceiling))
        part(f"north_{i}", "glass", (-ox, iy, floor), (ox, oy, ceiling))
        part(f"west_{i}", "solid", (-ox, -iy, floor), (-ix, iy, ceiling))
        part(f"east_south_{i}", "solid", (ix, -iy, floor), (ox, -window, ceiling))
        part(f"east_{i}", "glass", (ix, -window, floor), (ox, window, ceiling))
        part(f"east_north_{i}", "solid", (ix, window, floor), (ox, iy, ceiling))
    cap(mesh, outer, "graphite", True)
    collision = dict(model=plan["name"], units="m", up_axis="Z", origin=[0, 0, 0],
                     bounds=bounds(point(-sx, -sy, base), point(sx, sy, roof)),
                     boxes=boxes)
    return mesh, collision


def cross(a, b):
    return tuple(a[i]*b[j] - a[j]*b[i] for i, j in ((1, 2), (2, 0), (0, 1)))


def normal(vertices):
    a, b, c = vertices
    n = cross([v-u for u, v in zip(a, b)], [v-u for u, v in zip(a, c)])
    length = math.hypot(*n)
    if not math.isfinite(length) or length < 1e-10:
        raise ValueError("Degenerate face")
    return point(*(v/length for v in n))


def uv(p, n, size):
    # Planar mapping in metres with consistent orientation from the visible side.
    x, y, z = p
    u, v = (n[0]*y, z) if n[0] else (-n[1]*x, z) if n[1] else (n[2]*x, y)
    return u/size, v/size


def volume(mesh):
    """Require oriented two-manifold edges and return the signed solid volume."""
    edges = Counter()
    triple = 0.
    for _, face in mesh:
        normal(face)
        a, b, c = face
        edges.update(((a, b), (b, c), (c, a)))
        triple += sum(p*q for p, q in zip(a, cross(b, c)))
    if any(count != 1 or edges[b, a] != 1 for (a, b), count in edges.items()):
        raise ValueError("Open, duplicate or miswound edge")
    return triple/6


def validate(mesh, collision):
    vertices = [p for _, face in mesh for p in face]
    for fn in (min, max):
        if tuple(map(fn, zip(*vertices))) != tuple(collision["bounds"][fn.__name__]):
            raise ValueError("Inconsistent mesh bounds")
    total = 0.
    boxes = collision["boxes"]
    for i, box in enumerate(boxes):
        expected = 8 * math.prod(box["half_extents"])
        if expected <= 0 or not math.isclose(volume(box_mesh(box)), expected, abs_tol=1e-7):
            raise ValueError(f"Invalid collision solid {box['name']}")
        total += expected
        for other in boxes[:i]:
            if all(a < d and c < b for a, b, c, d in
                   zip(box["min"], box["max"], other["min"], other["max"])):
                raise ValueError(f"Overlapping solids {box['name']} and {other['name']}")
    if not math.isclose(volume(mesh), total, abs_tol=1e-6):
        raise ValueError("Surface and compound volumes differ")


def obj(name, mesh, finishes=None):
    """One object with shared positions and independently indexed face attributes."""
    lines = ["# Metres, Z up", "o "+name]
    if finishes:
        lines.append("mtllib "+name+".mtl")
    positions, normals, uvs = {}, {}, {}
    faces = ["s off"]
    current = None
    for material, face in mesh:
        if material != current:
            faces.append(("usemtl " if finishes else "g ")+material)
            current = material
        n = normal(face)
        ni = normals.setdefault(n, len(normals)+1)
        refs = []
        for p in face:
            # Preserve independent closed hulls at coincident box corners.
            key = (None if finishes else material, p)
            vi = positions.setdefault(key, len(positions)+1)
            ti = ""
            if finishes:
                coord = uv(p, n, finishes[material]["tile_m"])
                ti = uvs.setdefault(coord, len(uvs)+1)
            refs.append(f"{vi}/{ti}/{ni}")
        faces.append("f "+" ".join(refs))
    for tag, values in (("v", (p for _, p in positions)), ("vt", uvs), ("vn", normals)):
        lines.extend(tag+" "+" ".join(f"{v:.9g}" for v in value) for value in values)
    return "\n".join(lines+faces)+"\n"


def mtl(finishes):
    lines = []
    for name, style in finishes.items():
        r, g, b, a = style["rgba"]
        lines.extend([f"newmtl {name}", f"Kd {r} {g} {b}", f"d {a}",
                      f"Pm {style['metallic']}", f"Pr {style['roughness']}", ""])
    return "\n".join(lines)


def glb(name, mesh, finishes, collision):
    """One mesh and its static collision recipe, both in glTF coordinates."""
    validate(mesh, collision)
    if collision["model"] != name or collision["units"] != "m" or collision["up_axis"] != "Z":
        raise ValueError("Collider and drawable must use the same model and source space")
    data = bytearray()
    views, accessors, materials, primitives = [], [], [], []
    batches = defaultdict(list)
    for material, face in mesh:
        n = normal(face)
        for p in face:
            x, y, z = p
            u, v = uv(p, n, finishes[material]["tile_m"])
            # Z up -> glTF Y up, preserving handedness. Flip the texture origin.
            batches[material].append((x, z, -y, n[0], n[2], -n[1], u, 1-v))
    for i, (material, batch) in enumerate(batches.items()):
        style = finishes[material]
        pbr = dict(baseColorFactor=style["rgba"], metallicFactor=style["metallic"],
                   roughnessFactor=style["roughness"])
        mode = "BLEND" if style["rgba"][3] < 1 else "OPAQUE"
        materials.append(dict(name=material, pbrMetallicRoughness=pbr, alphaMode=mode))
        views.append(dict(buffer=0, byteOffset=len(data), byteLength=32*len(batch),
                          byteStride=32, target=34962))
        for row in batch:
            data.extend(struct.pack("<8f", *row))
        attrs = {}
        for attr, offset, kind in (("POSITION", 0, "VEC3"), ("NORMAL", 12, "VEC3"),
                                   ("TEXCOORD_0", 24, "VEC2")):
            attrs[attr] = len(accessors)
            acc = dict(bufferView=i, byteOffset=offset, componentType=5126,
                       count=len(batch), type=kind)
            if attr == "POSITION":
                axes = list(zip(*batch))[:3]
                acc.update(min=list(map(min, axes)), max=list(map(max, axes)))
            accessors.append(acc)
        primitives.append(dict(attributes=attrs, material=i, mode=4))

    # Non-rendering metadata on the same node. Keep this in mesh space so
    # scaling/rotating the node also transforms its collider as one unit.
    shapes = []
    for box in collision["boxes"]:
        x, y, z = box["min"]
        X, Y, Z = box["max"]
        shapes.append(dict(name=box["name"], surface=box["surface"],
                           **bounds((x, z, -Y), (X, Z, -y))))
    physics = dict(version=1, units="m", up_axis="Y", boxes=shapes)
    node = dict(name=name, mesh=0, extras={"pandamart_collision": physics})
    doc = dict(asset={"version": "2.0"}, scene=0, scenes=[{"nodes": [0]}],
               nodes=[node], meshes=[dict(name=name, primitives=primitives)],
               materials=materials, buffers=[{"byteLength": len(data)}],
               bufferViews=views, accessors=accessors)
    content = json.dumps(doc, separators=(",", ":"), allow_nan=False).encode()
    content += b" " * (-len(content) % 4)
    return (struct.pack("<4sIII4s", b"glTF", 2, 28+len(content)+len(data), len(content), b"JSON")
            + content + struct.pack("<I4s", len(data), b"BIN\0") + data)


def generate(plan, out):
    name = plan["name"]
    if not name or not all(c.isascii() and (c.isalnum() or c == "_") for c in name):
        raise ValueError("Expected a simple asset name")
    finishes = plan["finishes"]
    mesh, collision = build(plan)
    validate(mesh, collision)
    hulls = [face for box in collision["boxes"] for face in box_mesh(box)]
    files = {
        ".obj": obj(name, mesh, finishes).encode(),
        ".mtl": mtl(finishes).encode(),
        ".glb": glb(name, mesh, finishes, collision),
        ".collision.obj": obj(name+"_collision", hulls).encode(),
        ".collision.json": (json.dumps(collision, indent=2, allow_nan=False)+"\n").encode(),
    }
    out.mkdir(parents=True, exist_ok=True)
    for suffix, data in files.items():
        (out / (name+suffix)).write_bytes(data)
    return len(mesh), len(collision["boxes"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--blueprint", type=Path, default=BLUEPRINT)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    source = json.loads(args.blueprint.read_text(encoding="utf-8"))
    triangles, boxes = generate(source, args.out)
    print(f"{source['name']} | {triangles} render triangles | {boxes} closed collision boxes")
