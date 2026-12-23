# Motor Gallery shell

`shell.json` defines the dimensions and finishes for one three-storey showroom.
Run these commands from this directory with Python 3.9 or newer. Choose a scratch
output directory outside the repository.

```powershell
python -B create_shell.py --out <scratch-directory>
python -B test_shell.py -v
```

All outputs use the basename `pm_motor_gallery_03`. Use `--blueprint` to supply
another design with the same layout. Distances are in metres. The origin is
the centre of the ground floor. The OBJ and collision
files use Z up. The GLB preview uses Y up, with positions mapped to (X, Z, −Y).

| File suffix | Contents |
| --- | --- |
| `.obj`, `.mtl` | One named object with separate finishes, planar UVs and flat normals |
| `.glb` | One node with the complete mesh, six finishes and embedded collision data |
| `.collision.obj` | 22 closed, independently indexed box groups for one compound collider |
| `.collision.json` | Local bounds, centres, half extents and solid or glass classification |

For a single authoring file, keep the GLB. Read
`nodes[0].extras.pandamart_collision` for the 22 boxes. Version 1 stores
their bounds in metres in the same Y-up space as the mesh. Apply the same
node transform to both. This is PandaMart metadata. A viewer can render
the model without implementing physics. The separate collision files are
Z-up alternatives for tools that discard glTF extras.

The plinth reaches −4.05 m. Each of the two middle slabs supports the next
storey. A single compound collider leaves 3.60 m of headroom on each floor.

| Level | Floor | Ceiling | Slab top |
| --- | ---: | ---: | ---: |
| 1 | 0.00 | 3.60 | 3.90 |
| 2 | 3.90 | 7.50 | 7.80 |
| 3 | 7.80 | 11.40 | 11.70 |

Each floor has one continuous 35.84 m pane per long wall and an 11.92 m east
window. All nine panes block movement.
The west wall leaves 0.13 m between its inside face and the decorative lift
door pivot. The lift, lights, furnishings, vehicles and rotating parts remain
separate runtime objects.

The generator checks closed edges, signed volume, bounds and collision overlap.
The tests compare ray hits against render and collision triangles, including
the lift landing, six turntable footprints, wall ends and window junctions
on every floor.

These are authoring files. A compatible RAGE9 exporter and in-game checks are
still required before using the shell as a streamed model.
