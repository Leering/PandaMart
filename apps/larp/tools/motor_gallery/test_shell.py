"""Offline geometry and export checks for the Motor Gallery blueprint."""

import json
import math
import struct
import unittest
from collections import defaultdict
from copy import deepcopy

import create_shell as shell


def read_obj(text):
    objects, points, normals, texcoords = [], [], [], []
    faces = []
    for line in text.splitlines():
        key, *args = line.split()
        if key == "o":
            objects.extend(args)
        elif key in ("v", "vn", "vt"):
            arrays = {"v": points, "vn": normals, "vt": texcoords}
            arrays[key].append(tuple(map(float, args)))
        elif key in ("g", "usemtl"):
            group = args[0]
        elif key == "f":
            corners, uv = [], []
            for entry in args:
                vi, ti, ni = entry.split("/")
                corners.append(points[int(vi)-1])
                if ti:
                    uv.append(texcoords[int(ti)-1])
                normal = normals[int(ni)-1]
            if normal != shell.normal(corners):
                raise ValueError("Normal does not match winding")
            if uv:
                (a, b), (c, d), (e, f) = uv
                if abs((c-a)*(f-b) - (d-b)*(e-a)) < 1e-10:
                    raise ValueError("UVs collapse to a line")
            faces.append((group, tuple(corners)))
    return objects, faces


def first_hit(faces, xyz, axis, direction):
    """Intersect an axis-aligned ray with the exported triangles in either mesh."""
    u, v = (axis+1) % 3, (axis+2) % 3
    hits = []
    for label, (a, b, c) in faces:
        du, dv = b[u]-a[u], b[v]-a[v]
        eu, ev = c[u]-a[u], c[v]-a[v]
        det = du*ev - dv*eu
        if not det:
            continue
        x, y = xyz[u]-a[u], xyz[v]-a[v]
        s, t = (x*ev-y*eu)/det, (du*y-dv*x)/det
        if s < -1e-8 or t < -1e-8 or s+t > 1+1e-8:
            continue
        hit = a[axis] + s*(b[axis]-a[axis]) + t*(c[axis]-a[axis])
        distance = direction*(hit-xyz[axis])
        if distance > 0:
            hits.append((distance, label, hit))
    return min(hits)[1:]


class GalleryTests(unittest.TestCase):
    # Expected heights and supporting solids, independent of the blueprint.
    rooms = [(0., 3.6, "base", "slab_2"), (3.9, 7.5, "slab_2", "slab_3"),
             (7.8, 11.4, "slab_3", "roof")]

    @classmethod
    def setUpClass(cls):
        cls.plan = json.loads(shell.BLUEPRINT.read_text(encoding="utf-8"))
        cls.mesh, cls.collision = shell.build(cls.plan)
        cls.name = cls.plan["name"]
        cls.objects, cls.faces = read_obj(shell.obj(cls.name, cls.mesh, cls.plan["finishes"]))
        hulls = [face for box in cls.collision["boxes"] for face in shell.box_mesh(box)]
        cls.groups, cls.hulls = read_obj(shell.obj(cls.name+"_collision", hulls))

    def test_compound(self):
        self.assertEqual(self.objects, ["pm_motor_gallery_03"])
        self.assertEqual(self.groups, ["pm_motor_gallery_03_collision"])
        self.assertEqual(self.faces, self.mesh)
        self.assertEqual(self.collision["origin"], [0, 0, 0])
        self.assertEqual(self.collision["bounds"]["min"], (-18.81, -12.555, -4.05))
        self.assertEqual(self.collision["bounds"]["max"], (18.81, 12.555, 11.7))
        self.assertEqual(self.collision["bounds"]["center"], (0., 0., 3.825))
        self.assertEqual(self.collision["bounds"]["half_extents"], (18.81, 12.555, 7.875))
        shell.validate(self.faces, self.collision)
        hulls = defaultdict(list)
        for face in self.hulls:
            hulls[face[0]].append(face)
        self.assertEqual(len(hulls), 22)
        for box in self.collision["boxes"]:
            faces = hulls[box["name"]]
            self.assertEqual(len(faces), 12)
            self.assertAlmostEqual(shell.volume(faces), 8*math.prod(box["half_extents"]))
            axes = list(zip(*(p for _, tri in faces for p in tri)))
            self.assertEqual(tuple(map(min, axes)), box["min"])
            self.assertEqual(tuple(map(max, axes)), box["max"])

    def contact(self, xyz, axis, direction, expected, part):
        material, visible = first_hit(self.faces, xyz, axis, direction)
        label, physical = first_hit(self.hulls, xyz, axis, direction)
        self.assertEqual(label, part)
        self.assertEqual(material == "glass", part.rsplit("_", 1)[0] in {"north", "south", "east"})
        self.assertAlmostEqual(physical, expected)
        self.assertAlmostEqual(visible, physical)

    def test_landing_aisle_and_six_turntables_per_floor(self):
        points = [(-16.8, 0), (-17.73, 0), (0, 0), (17.5, 0)]
        for x in (-11, 0, 11):
            for y in (-6.2, 6.2):
                points.append((x, y))
                for angle in range(0, 360, 45):
                    theta = math.radians(angle)
                    points.append((x+4.6*math.cos(theta), y+4.6*math.sin(theta)))
        for i, (floor, ceiling, lower, upper) in enumerate(self.rooms, 1):
            with self.subTest(level=i):
                for x, y in points:
                    self.contact((x, y, floor+1), 2, -1, floor, lower)
                    self.contact((x, y, floor+1), 2, 1, ceiling, upper)
                self.contact((-17.73, 0., floor+1), 0, -1, -17.86, f"west_{i}")
        self.contact((0, 0, 12.), 2, -1, 11.7, "roof")

    def test_three_continuous_windows_per_floor(self):
        glass = [tri for finish, tri in self.faces if finish == "glass"]
        self.assertEqual(len(glass), 9*2*2)  # nine panes, two sides, two triangles each
        for i, (floor, ceiling, _, _) in enumerate(self.rooms, 1):
            with self.subTest(level=i):
                for y in (-12.39, -12.35, 12.35, 12.39):
                    width = 17.92 if abs(y) == 12.39 else 17.86
                    pane = [tri for tri in glass if all(p[1] == y and floor <= p[2] <= ceiling for p in tri)]
                    self.assertEqual(len(pane), 2)
                    self.assertEqual({p for tri in pane for p in tri},
                                     {(x, y, z) for x in (-width, width) for z in (floor, ceiling)})
                for z in (floor+.001, floor+.3, floor+1.6, floor+3.3, ceiling-.001):
                    for x in (-17.859, -17., -10., 0., 10., 17., 17.859):
                        self.contact((x, 0, z), 1, 1, 12.35, f"north_{i}")
                        self.contact((x, 0, z), 1, -1, -12.35, f"south_{i}")
                    for y in (-12.349, -5.961, -5.959, 0., 5.959, 5.961, 12.349):
                        part = "east_south" if y < -5.96 else "east_north" if y > 5.96 else "east"
                        self.contact((0, y, z), 0, 1, 17.86, f"{part}_{i}")
                        self.contact((0, y, z), 0, -1, -17.86, f"west_{i}")

    def test_requires_separate_floors_and_a_roof_slab(self):
        for levels in ([], [1], [0, 3.6], [0, 3.9, 8.1]):
            with self.subTest(levels=levels), self.assertRaises(ValueError):
                shell.build(dict(self.plan, floor_z_m=levels))

    def test_glb(self):
        data = shell.glb(self.name, self.mesh, self.plan["finishes"], self.collision)
        magic, version, size, length, tag = struct.unpack_from("<4sIII4s", data)
        self.assertEqual((magic, version, size, tag), (b"glTF", 2, len(data), b"JSON"))
        doc = json.loads(data[20:20+length])
        binary_size, binary_tag = struct.unpack_from("<I4s", data, 20+length)
        self.assertEqual((binary_size, binary_tag), (len(data)-28-length, b"BIN\0"))
        node, = doc["nodes"]
        self.assertEqual((node["name"], node["mesh"]), (self.name, 0))
        embedded = node["extras"]["pandamart_collision"]
        self.assertEqual((embedded["version"], embedded["units"], embedded["up_axis"]), (1, "m", "Y"))
        self.assertEqual(len(embedded["boxes"]), 22)
        for source, box in zip(self.collision["boxes"], embedded["boxes"]):
            self.assertEqual((box["name"], box["surface"]), (source["name"], source["surface"]))
            a, b = box["min"], box["max"]
            self.assertEqual((a[0], -b[2], a[1]), source["min"])
            self.assertEqual((b[0], -a[2], b[1]), source["max"])
            self.assertEqual(shell.bounds(a, b)["center"], tuple(box["center"]))
            self.assertEqual(shell.bounds(a, b)["half_extents"], tuple(box["half_extents"]))
        self.assertEqual(len(doc["meshes"]), 1)
        count = 0
        for primitive in doc["meshes"][0]["primitives"]:
            mat = doc["materials"][primitive["material"]]
            self.assertEqual(mat["alphaMode"] == "BLEND", mat["name"] == "glass")
            attrs = primitive["attributes"]
            self.assertEqual(set(attrs), {"POSITION", "NORMAL", "TEXCOORD_0"})
            acc = doc["accessors"][attrs["POSITION"]]
            view = doc["bufferViews"][acc["bufferView"]]
            self.assertEqual(view["byteLength"], acc["count"]*32)
            self.assertLessEqual(view["byteOffset"]+view["byteLength"], binary_size)
            count += acc["count"]
        self.assertEqual(count, 3*len(self.mesh))

    def test_mismatched_model_cannot_use_another_building_collider(self):
        with self.assertRaises(ValueError):
            shell.glb("other_building", self.mesh, self.plan["finishes"], self.collision)

    def test_validation_rejects_missing_face_or_duplicate_box(self):
        with self.assertRaises(ValueError):
            shell.validate(self.mesh[:-1], self.collision)
        duplicate = deepcopy(self.collision)
        duplicate["boxes"].append(duplicate["boxes"][0])
        with self.assertRaises(ValueError):
            shell.validate(self.mesh, duplicate)


if __name__ == "__main__":
    unittest.main()
