"""Asset Cooker - Milestone 04.

Converte assets de Game/Assets/ para formatos binários próprios junto ao executável:
- Texturas PNG -> EVTXQOI1 (magic + QOI RGBA) com resolução máxima de 512 px.
- Personagem FBX + Animações FBX -> EVCH0001 (malha skinada, ossos e clipes).
- Cooking incremental baseado em timestamp.
"""

from pathlib import Path
import struct
import sys


def encode_qoi(rgba_bytes: bytes, width: int, height: int) -> bytes:
    """Codifica buffer RGBA8 em formato QOI padrão."""
    out = bytearray()
    out.extend(b"qoif")
    out.extend(struct.pack(">IIBB", width, height, 4, 0))

    index = [(0, 0, 0, 0)] * 64
    pr, pg, pb, pa = 0, 0, 0, 255
    run = 0
    total_pixels = width * height

    for i in range(0, total_pixels * 4, 4):
        r = rgba_bytes[i]
        g = rgba_bytes[i + 1]
        b = rgba_bytes[i + 2]
        a = rgba_bytes[i + 3]

        if r == pr and g == pg and b == pb and a == pa:
            run += 1
            if run == 62 or i + 4 == total_pixels * 4:
                out.append(0xC0 | (run - 1))
                run = 0
            continue

        if run > 0:
            out.append(0xC0 | (run - 1))
            run = 0

        idx = (r * 3 + g * 5 + b * 7 + a * 11) % 64
        if index[idx] == (r, g, b, a):
            out.append(idx)
        else:
            index[idx] = (r, g, b, a)
            if a == pa:
                vr = (r - pr) & 0xFF
                vg = (g - pg) & 0xFF
                vb = (b - pb) & 0xFF
                sr = vr - 256 if vr > 127 else vr
                sg = vg - 256 if vg > 127 else vg
                sb = vb - 256 if vb > 127 else vb
                if -2 <= sr <= 1 and -2 <= sg <= 1 and -2 <= sb <= 1:
                    out.append(0x40 | ((sr + 2) << 4) | ((sg + 2) << 2) | (sb + 2))
                else:
                    vg_r = sr - sg
                    vg_b = sb - sg
                    if -32 <= sg <= 31 and -8 <= vg_r <= 7 and -8 <= vg_b <= 7:
                        out.append(0x80 | (sg + 32))
                        out.append(((vg_r + 8) << 4) | (vg_b + 8))
                    else:
                        out.extend((0xFE, r, g, b))
            else:
                out.extend((0xFF, r, g, b, a))

        pr, pg, pb, pa = r, g, b, a

    out.extend(b"\x00\x00\x00\x00\x00\x00\x00\x01")
    return bytes(out)


def cook_ui_textures(assets_src: Path, out_dir: Path, cooker_mtime: float) -> int:
    kenney_dir = assets_src / "kenney_fantasy-ui-borders"
    if not kenney_dir.exists():
        print(f"[AssetCooker] Pasta não encontrada (opcional por enquanto): {kenney_dir}")
        return 0

    try:
        from PIL import Image
    except ImportError:
        print("[AssetCooker] Pillow não instalado; pulando conversão de texturas UI.")
        return 0

    ui_out = out_dir / "ui"
    ui_out.mkdir(parents=True, exist_ok=True)
    cooked_count = 0

    for png_path in kenney_dir.rglob("*.png"):
        if "Default" in png_path.parts and (kenney_dir / "PNG" / "Double").exists():
            continue

        dst_path = ui_out / (png_path.stem + ".evtxqoi")
        src_mtime = max(png_path.stat().st_mtime, cooker_mtime)
        if dst_path.exists() and dst_path.stat().st_mtime >= src_mtime:
            continue

        with Image.open(png_path) as img:
            img = img.convert("RGBA")
            if img.width > 512 or img.height > 512:
                img.thumbnail((512, 512), Image.Resampling.LANCZOS)
            qoi_data = encode_qoi(img.tobytes(), img.width, img.height)

        dst_path.write_bytes(b"EVTXQOI1" + qoi_data)
        cooked_count += 1

    icons_dir = assets_src / "Ultimate RPG Items Pack" / "Icons"
    if icons_dir.exists():
        icon_map = [
            ("icon_sword.evtxqoi", "Sword.png"),
            ("icon_axe.evtxqoi", "Axe_Double.png"),
            ("icon_potion.evtxqoi", "Potion1_Filled_Red.png"),
            ("icon_ranger_armor.evtxqoi", "Armor_Leather.png"),
            ("icon_peasant_armor.evtxqoi", "Armor_Metal.png"),
        ]
        for dst_name, src_name in icon_map:
            src_png = icons_dir / src_name
            if not src_png.exists():
                continue
            dst_path = ui_out / dst_name
            src_mtime = max(src_png.stat().st_mtime, cooker_mtime)
            if dst_path.exists() and dst_path.stat().st_mtime >= src_mtime:
                continue
            with Image.open(src_png) as img:
                img = img.convert("RGBA")
                if img.width > 256 or img.height > 256:
                    img.thumbnail((256, 256), Image.Resampling.LANCZOS)
                qoi_data = encode_qoi(img.tobytes(), img.width, img.height)
            dst_path.write_bytes(b"EVTXQOI1" + qoi_data)
            cooked_count += 1

    return cooked_count


def _find_first(folder: Path, filename: str) -> Path | None:
    if not folder.exists():
        return None
    for p in folder.rglob(filename):
        return p
    return None


def _collect_nodes(node, parent_idx: int, nodes_out: list, name_to_idx: dict):
    import numpy as np

    idx = len(nodes_out)
    name = node.name if hasattr(node, "name") else (
        node.mName if hasattr(node, "mName") else f"node_{idx}"
    )
    if isinstance(name, bytes):
        name = name.decode("utf-8", errors="replace")
    name_to_idx[name] = idx
    tf = np.asarray(node.transformation, dtype=np.float32).reshape(4, 4)
    nodes_out.append((name, parent_idx, tf))
    for child in getattr(node, "children", []):
        _collect_nodes(child, idx, nodes_out, name_to_idx)


def _find_texture_file(tex_ref: str, search_roots: list[Path]) -> Path | None:
    if not tex_ref:
        return None
    name = tex_ref.replace("\\", "/").split("/")[-1]
    if not name:
        return None
    target_lower = name.lower()
    for root in search_roots:
        if not root.exists():
            continue
        direct = root / name
        if direct.exists():
            return direct
        for p in root.rglob("*"):
            if p.is_file() and p.name.lower() == target_lower:
                return p
    return None


def _load_texture_rgba(tex_path: Path | None, tex_cache: dict[Path, tuple | None]):
    if tex_path is None:
        return None
    if tex_path in tex_cache:
        return tex_cache[tex_path]
    try:
        import numpy as np
        from PIL import Image

        img = Image.open(tex_path).convert("RGBA")
        px = np.asarray(img, dtype=np.uint8)
        opaque = px[px[:, :, 3] >= 128]
        if len(opaque) > 0:
            avg_rgb = (opaque[:, :3].mean(axis=0) / 255.0).astype(np.float32)
        else:
            avg_rgb = np.array([0.78, 0.74, 0.70], dtype=np.float32)
        data = (px, avg_rgb)
        tex_cache[tex_path] = data
        return data
    except Exception as exc:
        print(f"[AssetCooker] Falha ao carregar textura {tex_path}: {exc}")
        tex_cache[tex_path] = None
        return None


def _sample_mesh_colors(scene, mesh, v_count: int, search_roots: list[Path], tex_cache: dict):
    import numpy as np

    mat_idx = getattr(mesh, "material_index", -1)
    mat = scene.materials[mat_idx] if 0 <= mat_idx < len(getattr(scene, "materials", [])) else {}
    textures_dict = mat.get("TEXTURES", {}) if isinstance(mat, dict) else {}
    tex_list = textures_dict.get(1) or textures_dict.get("1") or []
    tex_ref = tex_list[0] if tex_list else ""
    tex_path = _find_texture_file(tex_ref, search_roots)
    tex_data = _load_texture_rgba(tex_path, tex_cache)

    uvs = None
    if getattr(mesh, "texcoords", None) and len(mesh.texcoords) > 0:
        raw_uv = np.asarray(mesh.texcoords[0], dtype=np.float32).flatten()
        if len(raw_uv) == v_count * 2:
            uvs = raw_uv.reshape(-1, 2)

    if tex_data is not None and uvs is not None:
        px, avg_rgb = tex_data
        h, w, _ = px.shape
        u = np.mod(uvs[:, 0], 1.0)
        # FBX/Assimp usa V=0 embaixo; PNG usa y=0 no topo
        v = np.mod(1.0 - uvs[:, 1], 1.0)
        ix = np.clip((u * (w - 1)).astype(np.int32), 0, w - 1)
        iy = np.clip((v * (h - 1)).astype(np.int32), 0, h - 1)
        sampled = px[iy, ix]
        cols = np.power(sampled[:, :3].astype(np.float32) / 255.0, 2.2)
        alpha_mask = sampled[:, 3] < 128
        if np.any(alpha_mask):
            cols[alpha_mask] = np.power(avg_rgb, 2.2)
        return cols

    diffuse = mat.get("COLOR_DIFFUSE") if isinstance(mat, dict) else None
    if diffuse and len(diffuse) >= 3 and sum(diffuse[:3]) > 0.01:
        return np.tile(diffuse[:3], (v_count, 1)).astype(np.float32)

    return np.tile([0.78, 0.74, 0.70], (v_count, 1)).astype(np.float32)


def _extract_fbx_bone_map_and_offsets(fbx_path: Path):
    import assimp_py
    import numpy as np

    sc = assimp_py.import_file(str(fbx_path), assimp_py.Process_Triangulate)
    nodes = []
    name_to_idx: dict[str, int] = {}
    _collect_nodes(sc.root_node, -1, nodes, name_to_idx)
    offsets: dict[str, np.ndarray] = {}
    for m in sc.meshes:
        for b in m.bones:
            if b.name not in offsets and b.num_weights > 0:
                offsets[b.name] = np.asarray(b.offset_matrix, dtype=np.float32).reshape(4, 4)
    return name_to_idx, offsets


def _cook_skinned_fbx(
    fbx_path: Path,
    dst_path: Path,
    search_roots: list[Path],
    cooker_mtime: float,
    anim_paths: list[Path] | None = None,
    base_name_to_idx: dict[str, int] | None = None,
    base_offsets: dict | None = None,
) -> tuple[bool, dict[str, int] | None]:
    anim_paths = anim_paths or []
    src_mtime = max([fbx_path.stat().st_mtime, cooker_mtime] + [p.stat().st_mtime for p in anim_paths])
    if dst_path.exists() and dst_path.stat().st_mtime >= src_mtime:
        return False, base_name_to_idx

    try:
        import assimp_py
        import numpy as np
    except Exception as exc:
        print(f"[AssetCooker] assimp_py/numpy indisponível ({exc}); pulando cooking FBX.")
        return False, base_name_to_idx

    flags = (
        assimp_py.Process_Triangulate
        | assimp_py.Process_GenSmoothNormals
        | assimp_py.Process_LimitBoneWeights
    )

    scene = assimp_py.import_file(str(fbx_path), flags)
    if base_name_to_idx is None:
        nodes = []
        name_to_idx: dict[str, int] = {}
        _collect_nodes(scene.root_node, -1, nodes, name_to_idx)
        num_bones = len(nodes)
        offset_matrices = [np.eye(4, dtype=np.float32) for _ in range(num_bones)]
        offset_filled = [False] * num_bones
    else:
        nodes = []
        name_to_idx = base_name_to_idx
        num_bones = 0
        offset_matrices = []
        offset_filled = []

    all_positions = []
    all_normals = []
    all_colors = []
    all_joints = []
    all_weights = []
    all_indices = []
    vertex_offset = 0

    tex_cache = {}

    for mesh in scene.meshes:
        verts = np.asarray(mesh.vertices, dtype=np.float32).reshape(-1, 3)
        v_count = len(verts)
        norms = (
            np.asarray(mesh.normals, dtype=np.float32).reshape(-1, 3)
            if mesh.normals is not None and len(mesh.normals) == v_count
            else np.tile([0.0, 1.0, 0.0], (v_count, 1)).astype(np.float32)
        )
        cols = _sample_mesh_colors(scene, mesh, v_count, search_roots, tex_cache)
        joints = np.zeros((v_count, 4), dtype=np.uint32)
        weights = np.zeros((v_count, 4), dtype=np.float32)
        outfit_deltas = {}

        if base_name_to_idx is None:
            mesh_fix = None
            for bone in mesh.bones:
                b_idx = name_to_idx.get(bone.name, -1)
                if b_idx >= 0 and offset_filled[b_idx] and bone.num_weights > 0:
                    om_cur = np.asarray(bone.offset_matrix, dtype=np.float32).reshape(4, 4)
                    cand = np.linalg.inv(offset_matrices[b_idx]) @ om_cur
                    if not np.allclose(cand, np.eye(4, dtype=np.float32), atol=1e-3):
                        mesh_fix = cand
                    break
            if mesh_fix is not None:
                v_h = np.hstack([verts, np.ones((v_count, 1), dtype=np.float32)])
                verts = (v_h @ mesh_fix.T)[:, :3].astype(np.float32)
                norms = (norms @ mesh_fix[:3, :3].T).astype(np.float32)
                n_len = np.linalg.norm(norms, axis=1, keepdims=True)
                n_len[n_len < 1e-6] = 1.0
                norms = norms / n_len

        for bone in mesh.bones:
            b_idx = name_to_idx.get(bone.name, -1)
            if b_idx < 0:
                continue
            if base_name_to_idx is None and not offset_filled[b_idx]:
                offset_matrices[b_idx] = np.asarray(bone.offset_matrix, dtype=np.float32).reshape(4, 4)
                offset_filled[b_idx] = True
            elif base_name_to_idx is not None and base_offsets is not None and bone.name in base_offsets and bone.num_weights > 0:
                om_cur = np.asarray(bone.offset_matrix, dtype=np.float32).reshape(4, 4)
                outfit_deltas[b_idx] = np.linalg.inv(base_offsets[bone.name]) @ om_cur
            if bone.num_weights > 0 and bone.weight_vertex_ids is not None and bone.weights is not None:
                vids = np.asarray(bone.weight_vertex_ids, dtype=np.uint32)
                b_weights = np.asarray(bone.weights, dtype=np.float32)
                for vid, val in zip(vids, b_weights):
                    vid_i = int(vid)
                    val_f = float(val)
                    for slot in range(4):
                        if weights[vid_i, slot] == 0.0:
                            joints[vid_i, slot] = b_idx
                            weights[vid_i, slot] = val_f
                            break

        w_sum = weights.sum(axis=1, keepdims=True)
        w_sum[w_sum == 0.0] = 1.0
        weights = weights / w_sum

        if base_name_to_idx is not None:
            if outfit_deltas:
                v_h = np.hstack([verts, np.ones((v_count, 1), dtype=np.float32)])
                new_verts = np.zeros_like(verts)
                new_norms = np.zeros_like(norms)
                for vi in range(v_count):
                    mat = np.zeros((4, 4), dtype=np.float32)
                    used = False
                    for slot in range(4):
                        w = float(weights[vi, slot])
                        if w > 0.0:
                            ji = int(joints[vi, slot])
                            if ji in outfit_deltas:
                                mat += w * outfit_deltas[ji]
                                used = True
                            else:
                                mat += w * np.eye(4, dtype=np.float32)
                    if used:
                        new_verts[vi] = (mat @ v_h[vi])[:3]
                        new_norms[vi] = mat[:3, :3] @ norms[vi]
                    else:
                        new_verts[vi] = verts[vi]
                        new_norms[vi] = norms[vi]
                verts = new_verts
                n_len = np.linalg.norm(new_norms, axis=1, keepdims=True)
                n_len[n_len < 1e-6] = 1.0
                norms = (new_norms / n_len).astype(np.float32)
            # Pequeno offset após o alinhamento de ossos para evitar z-fighting com a pele
            verts = verts + norms * 0.015

        all_positions.append(verts)
        all_normals.append(norms)
        all_colors.append(cols)
        all_joints.append(joints)
        all_weights.append(weights)

        idx_arr = np.asarray(mesh.indices, dtype=np.uint32).flatten()
        all_indices.extend((idx_arr + vertex_offset).tolist())
        vertex_offset += v_count

    positions = np.vstack(all_positions) if all_positions else np.zeros((0, 3), dtype=np.float32)
    normals = np.vstack(all_normals) if all_normals else np.zeros((0, 3), dtype=np.float32)
    colors = np.vstack(all_colors) if all_colors else np.zeros((0, 3), dtype=np.float32)
    joints = np.vstack(all_joints) if all_joints else np.zeros((0, 4), dtype=np.uint32)
    weights = np.vstack(all_weights) if all_weights else np.zeros((0, 4), dtype=np.float32)

    clips = []

    def _extract_anims(anim_scene):
        for anim in anim_scene.animations:
            channels = []
            for ch in anim.channels:
                b_idx = name_to_idx.get(ch.node_name, -1)
                if b_idx < 0:
                    continue
                pt = np.asarray(ch.position_key_times, dtype=np.float32) if ch.num_position_keys > 0 else []
                pv = np.asarray(ch.position_key_values, dtype=np.float32).reshape(-1, 3) if ch.num_position_keys > 0 else []
                pos_keys = [(float(pt[i]), [float(pv[i][0]), float(pv[i][1]), float(pv[i][2])]) for i in range(ch.num_position_keys)]

                rt = np.asarray(ch.rotation_key_times, dtype=np.float32) if ch.num_rotation_keys > 0 else []
                rv = np.asarray(ch.rotation_key_values, dtype=np.float32).reshape(-1, 4) if ch.num_rotation_keys > 0 else []
                # assimp_py já retorna quaternion na ordem (x, y, z, w)
                rot_keys = [(float(rt[i]), [float(rv[i][0]), float(rv[i][1]), float(rv[i][2]), float(rv[i][3])]) for i in range(ch.num_rotation_keys)]

                st = np.asarray(ch.scaling_key_times, dtype=np.float32) if ch.num_scaling_keys > 0 else []
                sv = np.asarray(ch.scaling_key_values, dtype=np.float32).reshape(-1, 3) if ch.num_scaling_keys > 0 else []
                scl_keys = [(float(st[i]), [float(sv[i][0]), float(sv[i][1]), float(sv[i][2])]) for i in range(ch.num_scaling_keys)]

                channels.append((b_idx, pos_keys, rot_keys, scl_keys))
            if channels:
                tps = float(anim.ticks_per_second) if anim.ticks_per_second > 0.0 else 24.0
                clips.append((anim.name or "clip", float(anim.duration), tps, channels))

    if base_name_to_idx is None:
        _extract_anims(scene)
        for anim_path in anim_paths:
            anim_scene = assimp_py.import_file(str(anim_path), assimp_py.Process_Triangulate)
            _extract_anims(anim_scene)

    buf = bytearray()
    buf.extend(b"EVCH0001")
    buf.extend(struct.pack("<IIII", len(positions), len(all_indices), num_bones, len(clips)))

    for i in range(len(positions)):
        buf.extend(struct.pack("<9f4I4f",
            *positions[i], *normals[i], *colors[i],
            *joints[i], *weights[i]
        ))

    if all_indices:
        buf.extend(struct.pack(f"<{len(all_indices)}I", *all_indices))

    for b_idx, (b_name, parent_idx, default_tf) in enumerate(nodes):
        name_bytes = b_name.encode("utf-8")
        col_major_offset = offset_matrices[b_idx].T.flatten()
        col_major_default = default_tf.T.flatten()
        buf.extend(
            struct.pack(
                "<i32fI",
                parent_idx,
                *col_major_offset,
                *col_major_default,
                len(name_bytes),
            )
        )
        buf.extend(name_bytes)

    for c_name, duration, tps, channels in clips:
        c_bytes = c_name.encode("utf-8")
        buf.extend(struct.pack("<I", len(c_bytes)))
        buf.extend(c_bytes)
        buf.extend(struct.pack("<ffI", duration, tps, len(channels)))
        for b_idx, pos_keys, rot_keys, scl_keys in channels:
            buf.extend(struct.pack("<iIII", b_idx, len(pos_keys), len(rot_keys), len(scl_keys)))
            for t, v in pos_keys:
                buf.extend(struct.pack("<4f", t, *v))
            for t, q in rot_keys:
                buf.extend(struct.pack("<5f", t, *q))
            for t, s in scl_keys:
                buf.extend(struct.pack("<4f", t, *s))

    dst_path.write_bytes(bytes(buf))
    return True, name_to_idx


def cook_player_character(assets_src: Path, out_dir: Path, cooker_mtime: float) -> bool:
    char_fbx = _find_first(
        assets_src / "Universal Base Characters", "Superhero_Male_FullBody.fbx"
    )
    if char_fbx is None:
        print("[AssetCooker] Superhero_Male_FullBody.fbx não encontrado em Universal Base Characters.")
        return False

    anim_candidates = [
        _find_first(assets_src / "Universal Animation Library", "UAL1_Standard.fbx"),
        _find_first(assets_src / "Universal Animation Library 2", "UAL2_Standard.fbx"),
    ]
    existing_anims = [p for p in anim_candidates if p is not None]

    chars_out = out_dir / "characters"
    chars_out.mkdir(parents=True, exist_ok=True)
    dst_path = chars_out / "player.evch"

    search_roots = [char_fbx.parent.parent, assets_src / "Universal Base Characters"]
    cooked_any, base_bone_map = _cook_skinned_fbx(
        char_fbx, dst_path, search_roots, cooker_mtime, anim_paths=existing_anims
    )

    # Corpo feminino próprio (com suas próprias offset_matrices de dedos/mãos e animação)
    female_fbx = _find_first(
        assets_src / "Universal Base Characters", "Superhero_Female_FullBody.fbx"
    )
    female_bone_map = None
    if female_fbx is not None:
        female_dst = chars_out / "npc_female.evch"
        did_fem, female_bone_map = _cook_skinned_fbx(
            female_fbx,
            female_dst,
            search_roots,
            cooker_mtime,
            anim_paths=existing_anims[:1],
        )
        cooked_any = cooked_any or did_fem

    outfits_dir = assets_src / "Modular Character Outfits"
    outfit_specs = [
        ("outfit_peasant.evch", "Male_Peasant.fbx", False),
        ("outfit_ranger.evch", "Male_Ranger.fbx", False),
        ("outfit_female_peasant.evch", "Female_Peasant.fbx", True),
        ("outfit_female_ranger.evch", "Female_Ranger.fbx", True),
    ]
    male_offsets = None
    female_offsets = None

    if outfits_dir.exists():
        for out_name, fbx_name, is_female in outfit_specs:
            outfit_fbx = _find_first(outfits_dir, fbx_name)
            if outfit_fbx is None:
                continue
            outfit_dst = chars_out / out_name
            need_mtime = max(outfit_fbx.stat().st_mtime, cooker_mtime)
            if outfit_dst.exists() and outfit_dst.stat().st_mtime >= need_mtime:
                continue
            ref_fbx = female_fbx if (is_female and female_fbx is not None) else char_fbx
            if is_female:
                if female_bone_map is None or female_offsets is None:
                    female_bone_map, female_offsets = _extract_fbx_bone_map_and_offsets(ref_fbx)
                target_map, target_offsets = female_bone_map, female_offsets
            else:
                if base_bone_map is None or male_offsets is None:
                    base_bone_map, male_offsets = _extract_fbx_bone_map_and_offsets(ref_fbx)
                target_map, target_offsets = base_bone_map, male_offsets
            did_cook, _ = _cook_skinned_fbx(
                outfit_fbx,
                outfit_dst,
                [outfits_dir / "Textures", outfits_dir],
                cooker_mtime,
                base_name_to_idx=target_map,
                base_offsets=target_offsets,
            )
            cooked_any = cooked_any or did_cook

    return cooked_any


def cook_monsters(assets_src: Path, out_dir: Path, cooker_mtime: float) -> int:
    monsters_dir = assets_src / "Ultimate Monsters"
    if not monsters_dir.exists():
        return 0

    chars_out = out_dir / "characters"
    chars_out.mkdir(parents=True, exist_ok=True)
    search_roots = [monsters_dir]

    specs = [
        ("mob_blob.evch", monsters_dir / "Blob" / "FBX" / "PinkBlob.fbx"),
        ("mob_flying.evch", monsters_dir / "Flying" / "FBX" / "Dragon.fbx"),
        ("mob_big.evch", monsters_dir / "Big" / "FBX" / "Orc.fbx"),
    ]
    cooked = 0
    for out_name, fbx_path in specs:
        if not fbx_path.exists():
            continue
        did_cook, _ = _cook_skinned_fbx(
            fbx_path, chars_out / out_name, search_roots, cooker_mtime
        )
        if did_cook:
            cooked += 1
    return cooked


def _srgb_to_linear(rgb: list[float]) -> list[float]:
    return [float(min(1.0, max(0.0, c)) ** 2.2) for c in rgb]


def _item_material_color(mat: dict, fallback_rgb: list[float]) -> list[float]:
    name = str(mat.get("NAME", "")).lower()
    palette_srgb = {
        "liquid_red": [0.76, 0.08, 0.12],
        "liquid_yellow": [0.85, 0.68, 0.10],
        "liquid_blue": [0.12, 0.36, 0.85],
        "liquid_green": [0.14, 0.68, 0.22],
        "glass": [0.55, 0.72, 0.82],
        "darksteel": [0.24, 0.27, 0.32],
        "lightsteel": [0.56, 0.60, 0.66],
        "steel": [0.40, 0.44, 0.50],
        "gold": [0.85, 0.62, 0.14],
        "darkwood": [0.24, 0.13, 0.07],
        "lightwood": [0.44, 0.26, 0.12],
        "brown": [0.36, 0.21, 0.10],
        "leather": [0.34, 0.19, 0.09],
    }
    for key, col in palette_srgb.items():
        if key in name:
            return _srgb_to_linear(col)
    diffuse = mat.get("COLOR_DIFFUSE")
    if diffuse and len(diffuse) >= 3 and sum(diffuse[:3]) > 0.01:
        # COLOR_DIFFUSE do FBX já vem em espaço linear
        return [float(min(1.0, max(0.0, c))) for c in diffuse[:3]]
    return _srgb_to_linear(fallback_rgb)


def cook_rpg_items(assets_src: Path, out_dir: Path, cooker_mtime: float) -> int:
    items_dir = assets_src / "Ultimate RPG Items Pack" / "FBX"
    if not items_dir.exists():
        return 0

    try:
        import assimp_py
        import numpy as np
    except Exception as exc:
        print(f"[AssetCooker] assimp_py/numpy indisponível ({exc}); pulando cooking de itens.")
        return 0

    items_out = out_dir / "items"
    items_out.mkdir(parents=True, exist_ok=True)

    # (out_name, fbx_name, target_height_m, fallback_rgb, center_at_base)
    specs = [
        ("iron_sword.evstmdl1", "Sword.fbx", 0.95, [0.78, 0.82, 0.90], False),
        ("battle_axe.evstmdl1", "Axe_Double.fbx", 1.00, [0.65, 0.45, 0.28], False),
        ("health_potion.evstmdl1", "Potion1_Filled.fbx", 0.50, [0.90, 0.18, 0.24], True),
        ("ranger_armor.evstmdl1", "Armor_Leather.fbx", 0.65, [0.22, 0.56, 0.30], True),
        ("peasant_armor.evstmdl1", "Armor_Metal.fbx", 0.65, [0.58, 0.42, 0.26], True),
    ]

    cooked = 0
    flags = assimp_py.Process_Triangulate | assimp_py.Process_GenSmoothNormals

    for out_name, fbx_name, target_h, fallback_rgb, center_at_base in specs:
        src = items_dir / fbx_name
        if not src.exists():
            continue
        dst = items_out / out_name
        src_mtime = max(src.stat().st_mtime, cooker_mtime)
        if dst.exists() and dst.stat().st_mtime >= src_mtime:
            continue

        scene = assimp_py.import_file(str(src), flags)
        all_pos = []
        all_norm = []
        all_col = []
        all_idx = []
        v_off = 0

        for mesh in scene.meshes:
            raw_v = np.asarray(mesh.vertices, dtype=np.float32).reshape(-1, 3)
            v_cnt = len(raw_v)
            if v_cnt == 0:
                continue
            raw_n = (
                np.asarray(mesh.normals, dtype=np.float32).reshape(-1, 3)
                if mesh.normals is not None and len(mesh.normals) == v_cnt
                else np.tile([0.0, 0.0, 1.0], (v_cnt, 1)).astype(np.float32)
            )
            # Z-up -> Y-up: (x, y, z) -> (x, z, -y)
            pos = np.stack([raw_v[:, 0], raw_v[:, 2], -raw_v[:, 1]], axis=1)
            norm = np.stack([raw_n[:, 0], raw_n[:, 2], -raw_n[:, 1]], axis=1)

            mat_idx = getattr(mesh, "material_index", -1)
            mat = scene.materials[mat_idx] if 0 <= mat_idx < len(getattr(scene, "materials", [])) else {}
            mat_name = str(mat.get("NAME", "")).lower() if isinstance(mat, dict) else ""
            if fbx_name == "Potion1_Filled.fbx" and "glass" in mat_name:
                # Sem transparência no shader opaco, o vidro sólido esconderia o líquido vermelho
                col = _srgb_to_linear([0.74, 0.10, 0.14])
            else:
                col = _item_material_color(mat, fallback_rgb)
            cols = np.tile(col, (v_cnt, 1)).astype(np.float32)

            all_pos.append(pos)
            all_norm.append(norm)
            all_col.append(cols)
            idx_arr = np.asarray(mesh.indices, dtype=np.uint32).flatten()
            all_idx.extend((idx_arr + v_off).tolist())
            v_off += v_cnt

        if not all_pos:
            continue

        positions = np.vstack(all_pos)
        normals = np.vstack(all_norm)
        colors = np.vstack(all_col)

        min_y = float(positions[:, 1].min())
        max_y = float(positions[:, 1].max())
        height = max(max_y - min_y, 1e-4)
        scale = target_h / height
        positions *= scale
        if center_at_base:
            positions[:, 1] -= min_y * scale

        buf = bytearray()
        buf.extend(b"EVSTMDL1")
        buf.extend(struct.pack("<II", len(positions), len(all_idx)))
        for i in range(len(positions)):
            buf.extend(struct.pack("<9f", *positions[i], *normals[i], *colors[i]))
        if all_idx:
            buf.extend(struct.pack(f"<{len(all_idx)}I", *all_idx))
        dst.write_bytes(bytes(buf))
        cooked += 1

    return cooked


def _sample_nature_colors(
    scene,
    mesh,
    v_count: int,
    tex_dir: Path,
    tex_cache: dict,
):
    import numpy as np

    mat_idx = getattr(mesh, "material_index", -1)
    mat = scene.materials[mat_idx] if 0 <= mat_idx < len(getattr(scene, "materials", [])) else {}
    textures_dict = mat.get("TEXTURES", {}) if isinstance(mat, dict) else {}
    tex_list = textures_dict.get(1) or textures_dict.get("1") or []
    tex_ref = tex_list[0] if tex_list else ""
    tex_path = _find_texture_file(tex_ref, [tex_dir])

    mat_name = str(mat.get("NAME", "")).strip() if isinstance(mat, dict) else ""
    if tex_path is None and mat_name:
        mat_key = mat_name.lower()
        mat_map = {
            "bark_normaltree": "Bark_NormalTree.png",
            "bark_deadtree": "Bark_DeadTree.png",
            "bark_twistedtree": "Bark_TwistedTree.png",
            "leaves_normaltree": "Leaves_NormalTree.png",
            "leaves_pine": "Leaf_Pine.png",
            "leaves_twistedtree": "Leaves_TwistedTree.png",
            "leaves": "Leaves.png",
            "rocks": "Rocks_Diffuse.png",
            "pathrocks": "PathRocks_Diffuse.png",
            "flowers": "Flowers.png",
            "mushrooms": "Mushrooms.png",
            "grass": "Grass.png",
        }
        mapped = mat_map.get(mat_key)
        if mapped and (tex_dir / mapped).exists():
            tex_path = tex_dir / mapped
        else:
            for cand in [f"{mat_name}.png", f"{mat_name}_Diffuse.png"]:
                if (tex_dir / cand).exists():
                    tex_path = tex_dir / cand
                    break

    tex_data = _load_texture_rgba(tex_path, tex_cache)
    uvs = None
    if getattr(mesh, "texcoords", None) and len(mesh.texcoords) > 0:
        raw_uv = np.asarray(mesh.texcoords[0], dtype=np.float32).flatten()
        if len(raw_uv) == v_count * 2:
            uvs = raw_uv.reshape(-1, 2)

    if tex_data is not None and uvs is not None:
        px, avg_rgb = tex_data
        h, w, _ = px.shape
        u = np.mod(uvs[:, 0], 1.0)
        v = np.mod(1.0 - uvs[:, 1], 1.0)
        ix = np.clip((u * (w - 1)).astype(np.int32), 0, w - 1)
        iy = np.clip((v * (h - 1)).astype(np.int32), 0, h - 1)
        sampled = px[iy, ix]
        cols = np.power(sampled[:, :3].astype(np.float32) / 255.0, 2.2)
        alpha_mask = sampled[:, 3] < 128
        if np.any(alpha_mask):
            cols[alpha_mask] = np.power(avg_rgb, 2.2)
        return cols

    fallback_map = {
        "bark": [0.32, 0.22, 0.14],
        "leaf": [0.16, 0.42, 0.14],
        "leaves": [0.16, 0.42, 0.14],
        "rock": [0.42, 0.42, 0.44],
        "flower": [0.85, 0.65, 0.25],
        "mushroom": [0.76, 0.32, 0.22],
    }
    mk = mat_name.lower()
    for key, col in fallback_map.items():
        if key in mk:
            return np.tile(_srgb_to_linear(col), (v_count, 1)).astype(np.float32)
    return np.tile(_srgb_to_linear([0.35, 0.50, 0.25]), (v_count, 1)).astype(np.float32)


def cook_nature(assets_src: Path, out_dir: Path, cooker_mtime: float) -> int:
    nature_root = assets_src / "Stylized Nature MegaKit"
    fbx_dir = nature_root / "FBX"
    tex_dir = nature_root / "Textures"
    if not fbx_dir.exists():
        return 0

    try:
        import assimp_py
        import numpy as np
    except Exception as exc:
        print(f"[AssetCooker] assimp_py/numpy indisponível ({exc}); pulando cooking de natureza.")
        return 0

    nature_out = out_dir / "nature"
    nature_out.mkdir(parents=True, exist_ok=True)

    # (out_name, fbx_name, target_height_m)
    specs = [
        ("common_tree_1.evstmdl1", "CommonTree_1.fbx", 6.5),
        ("common_tree_2.evstmdl1", "CommonTree_2.fbx", 6.8),
        ("common_tree_3.evstmdl1", "CommonTree_3.fbx", 6.2),
        ("pine_1.evstmdl1", "Pine_1.fbx", 7.6),
        ("pine_2.evstmdl1", "Pine_2.fbx", 8.0),
        ("twisted_tree_1.evstmdl1", "TwistedTree_1.fbx", 6.0),
        ("dead_tree_1.evstmdl1", "DeadTree_1.fbx", 5.8),
        ("rock_medium_1.evstmdl1", "Rock_Medium_1.fbx", 1.7),
        ("rock_medium_2.evstmdl1", "Rock_Medium_2.fbx", 1.5),
        ("rock_medium_3.evstmdl1", "Rock_Medium_3.fbx", 1.9),
        ("rock_path_1.evstmdl1", "RockPath_Round_Small_1.fbx", 0.28),
        ("bush_common.evstmdl1", "Bush_Common.fbx", 1.25),
        ("bush_flowers.evstmdl1", "Bush_Common_Flowers.fbx", 1.30),
        ("fern_1.evstmdl1", "Fern_1.fbx", 0.75),
        ("flower_group.evstmdl1", "Flower_3_Group.fbx", 0.55),
        ("flower_4_group.evstmdl1", "Flower_4_Group.fbx", 0.55),
        ("mushroom_common.evstmdl1", "Mushroom_Common.fbx", 0.38),
        ("grass_short.evstmdl1", "Grass_Common_Short.fbx", 0.42),
        ("clover_1.evstmdl1", "Clover_1.fbx", 0.28),
        ("plant_1.evstmdl1", "Plant_1.fbx", 0.60),
        ("pebble_round_1.evstmdl1", "Pebble_Round_1.fbx", 0.32),
    ]

    cooked = 0
    tex_cache = {}
    flags = assimp_py.Process_Triangulate | assimp_py.Process_GenSmoothNormals

    for out_name, fbx_name, target_h in specs:
        src = fbx_dir / fbx_name
        if not src.exists():
            continue
        dst = nature_out / out_name
        src_mtime = max(src.stat().st_mtime, cooker_mtime)
        if dst.exists() and dst.stat().st_mtime >= src_mtime:
            continue

        scene = assimp_py.import_file(str(src), flags)
        all_pos = []
        all_norm = []
        all_col = []
        all_idx = []
        v_off = 0

        for mesh in scene.meshes:
            raw_v = np.asarray(mesh.vertices, dtype=np.float32).reshape(-1, 3)
            v_cnt = len(raw_v)
            if v_cnt == 0:
                continue
            raw_n = (
                np.asarray(mesh.normals, dtype=np.float32).reshape(-1, 3)
                if mesh.normals is not None and len(mesh.normals) == v_cnt
                else np.tile([0.0, 0.0, 1.0], (v_cnt, 1)).astype(np.float32)
            )
            # Stylized Nature MegaKit FBX vem em Z-up -> Y-up
            pos = np.stack([raw_v[:, 0], raw_v[:, 2], -raw_v[:, 1]], axis=1)
            norm = np.stack([raw_n[:, 0], raw_n[:, 2], -raw_n[:, 1]], axis=1)
            cols = _sample_nature_colors(scene, mesh, v_cnt, tex_dir, tex_cache)

            all_pos.append(pos)
            all_norm.append(norm)
            all_col.append(cols)
            idx_arr = np.asarray(mesh.indices, dtype=np.uint32).flatten()
            all_idx.extend((idx_arr + v_off).tolist())
            v_off += v_cnt

        if not all_pos:
            continue

        positions = np.vstack(all_pos)
        normals = np.vstack(all_norm)
        colors = np.vstack(all_col)

        min_y = float(positions[:, 1].min())
        max_y = float(positions[:, 1].max())
        height = max(max_y - min_y, 1e-4)
        scale = target_h / height
        positions *= scale
        # Mantém pequena raiz enterrada (-0.08m) para não flutuar em declives
        positions[:, 1] -= min_y * scale + 0.08

        buf = bytearray()
        buf.extend(b"EVSTMDL1")
        buf.extend(struct.pack("<II", len(positions), len(all_idx)))
        for i in range(len(positions)):
            buf.extend(struct.pack("<9f", *positions[i], *normals[i], *colors[i]))
        if all_idx:
            buf.extend(struct.pack(f"<{len(all_idx)}I", *all_idx))
        dst.write_bytes(bytes(buf))
        cooked += 1

    return cooked


def _village_material_layer(mat_name: str) -> tuple[int, list[float]]:
    key = mat_name.strip().lower()
    mapping = {
        "mi_plaster": (0, [1.0, 1.0, 1.0]),
        "mi_brick": (1, [1.0, 1.0, 1.0]),
        "mi_redbrick": (2, [1.0, 1.0, 1.0]),
        "mi_unevenbrick": (3, [1.0, 1.0, 1.0]),
        "mi_rocktrim": (4, [1.0, 1.0, 1.0]),
        "mi_roundtiles": (5, [1.0, 1.0, 1.0]),
        "mi_woodtrim": (6, [1.0, 1.0, 1.0]),
        "mi_woodtrim_wear": (7, [0.92, 0.88, 0.84]),
        "mi_vine": (8, [1.0, 1.0, 1.0]),
        "mi_windowglass": (9, [0.95, 0.96, 1.0]),
        "mi_metalornaments": (10, [1.0, 1.0, 1.0]),
        "mauser_98k": (11, [1.0, 1.0, 1.0]),
    }
    if key in mapping:
        return mapping[key]
    for k, val in mapping.items():
        if k in key or key in k:
            return val
    return (6, [1.0, 1.0, 1.0])


def _village_subcat_and_name(stem: str) -> tuple[str, str]:
    if stem.startswith(("Wall_", "Corner_")):
        subcat = "Paredes"
    elif stem.startswith(("Floor_", "HoleCover_")):
        subcat = "Pisos"
    elif stem.startswith(("Roof_", "Overhang_")):
        subcat = "Telhados"
    elif stem.startswith(("Door", "Window")):
        subcat = "Portas/Jan"
    elif stem.startswith(("Stair", "Balcony_")):
        subcat = "Escadas"
    else:
        subcat = "Props"

    clean = stem.replace("_", " ")
    return subcat, clean


def cook_village(assets_src: Path, out_dir: Path, cooker_mtime: float) -> int:
    village_root = assets_src / "Medieval Village MegaKit"
    fbx_dir = village_root / "FBX"
    tex_dir = village_root / "Textures"
    if not fbx_dir.exists():
        return 0

    try:
        import assimp_py
        import numpy as np
        from PIL import Image
    except Exception as exc:
        print(f"[AssetCooker] assimp_py/numpy/PIL indisponível ({exc}); pulando cooking de vila.")
        return 0

    village_out = out_dir / "village"
    village_out.mkdir(parents=True, exist_ok=True)

    # 1) Texture2DArray (11 layers 512x512) em EVTXARR1
    tex_layers = [
        ("T_Plaster_BaseColor.png", (218, 210, 194, 255), 1.0),
        ("T_Brick_BaseColor.png", (164, 152, 138, 255), 1.0),
        ("T_RedBrick_BaseColor.png", (170, 92, 74, 255), 1.0),
        ("T_UnevenBrick_BaseColor.png", (145, 135, 122, 255), 1.0),
        ("T_RockTrim_BaseColor.png", (128, 128, 132, 255), 1.0),
        ("T_RoundTiles_BaseColor.png", (158, 86, 62, 255), 1.0),
        ("T_WoodTrim_BaseColor.png", (122, 84, 52, 255), 1.0),
        ("T_WoodTrim_BaseColor.png", (98, 68, 44, 255), 0.78),
        ("T_VineLeaf.png", (68, 128, 48, 255), 1.0),
        ("T_WindowGradient.png", (128, 168, 206, 255), 1.0),
        ("__metal_fallback__", (58, 62, 68, 255), 1.0),
        ("__mauser_98k__", (120, 92, 66, 255), 1.0),
    ]
    tex_arr_dst = village_out / "textures.evtxarr1"
    tex_mtime = cooker_mtime
    mauser_diff = assets_src / "Mauser_98K" / "Mauser98K_Diffuse_1K.png"
    mauser_ao = assets_src / "Mauser_98K" / "Mauser98K_AO_1K.png"
    for fname, _, _ in tex_layers:
        p = tex_dir / fname
        if p.exists():
            tex_mtime = max(tex_mtime, p.stat().st_mtime)
    if mauser_diff.exists():
        tex_mtime = max(tex_mtime, mauser_diff.stat().st_mtime)

    if not tex_arr_dst.exists() or tex_arr_dst.stat().st_mtime < tex_mtime:
        layer_w, layer_h = 512, 512
        arr_buf = bytearray()
        arr_buf.extend(b"EVTXARR1")
        arr_buf.extend(struct.pack("<III", len(tex_layers), layer_w, layer_h))
        for fname, fallback_rgba, mul in tex_layers:
            if fname == "__mauser_98k__" and mauser_diff.exists():
                with Image.open(mauser_diff) as im:
                    im = im.convert("RGBA").resize((layer_w, layer_h), Image.Resampling.LANCZOS)
                    px = np.asarray(im, dtype=np.float32)
                    if mauser_ao.exists():
                        with Image.open(mauser_ao) as ao_im:
                            ao_im = ao_im.convert("L").resize((layer_w, layer_h), Image.Resampling.LANCZOS)
                            ao = np.asarray(ao_im, dtype=np.float32) / 255.0
                            px[:, :, :3] *= (0.35 + 0.65 * ao[:, :, None])
                    raw_bytes = np.clip(px, 0, 255).astype(np.uint8).tobytes()
            else:
                p = tex_dir / fname
                if p.exists():
                    with Image.open(p) as im:
                        im = im.convert("RGBA").resize((layer_w, layer_h), Image.Resampling.LANCZOS)
                        if mul < 0.999:
                            px = np.asarray(im, dtype=np.float32)
                            px[:, :, :3] *= mul
                            raw_bytes = np.clip(px, 0, 255).astype(np.uint8).tobytes()
                        else:
                            raw_bytes = im.tobytes()
                else:
                    raw_bytes = bytes(fallback_rgba) * (layer_w * layer_h)
            qoi_data = encode_qoi(raw_bytes, layer_w, layer_h)
            arr_buf.extend(struct.pack("<I", len(qoi_data)))
            arr_buf.extend(qoi_data)
        tex_arr_dst.write_bytes(bytes(arr_buf))

    # 2) Cozinhar todas as peças FBX da vila + assets avulsos (ex: Mauser_98K) para EVTXMDL1
    cooked = 0
    catalog_lines = []
    flags = assimp_py.Process_Triangulate | assimp_py.Process_GenSmoothNormals

    fbx_jobs = []
    for src in sorted(fbx_dir.glob("*.fbx")):
        slug = src.stem.lower()
        subcat, display_name = _village_subcat_and_name(src.stem)
        fbx_jobs.append((src, slug, subcat, display_name, None))

    mauser_fbx = assets_src / "Mauser_98K" / "Mauser_98K.fbx"
    if mauser_fbx.exists():
        fbx_jobs.append((mauser_fbx, "mauser_98k", "Props", "Mauser 98K", 1.12))

    for src, slug, subcat, display_name, target_max_len in fbx_jobs:
        dst = village_out / f"{slug}.evtxmdl1"
        src_mtime = max(src.stat().st_mtime, cooker_mtime)
        need_cook = not dst.exists() or dst.stat().st_mtime < src_mtime

        if need_cook:
            scene = assimp_py.import_file(str(src), flags)
            all_pos = []
            all_norm = []
            all_uv = []
            all_col = []
            all_layer = []
            all_idx = []
            v_off = 0

            for mesh in scene.meshes:
                raw_v = np.asarray(mesh.vertices, dtype=np.float32).reshape(-1, 3)
                v_cnt = len(raw_v)
                if v_cnt == 0:
                    continue
                raw_n = (
                    np.asarray(mesh.normals, dtype=np.float32).reshape(-1, 3)
                    if mesh.normals is not None and len(mesh.normals) == v_cnt
                    else np.tile([0.0, 0.0, 1.0], (v_cnt, 1)).astype(np.float32)
                )
                # FBX em Z-up -> Y-up
                pos = np.stack([raw_v[:, 0], raw_v[:, 2], -raw_v[:, 1]], axis=1)
                norm = np.stack([raw_n[:, 0], raw_n[:, 2], -raw_n[:, 1]], axis=1)

                uvs = np.zeros((v_cnt, 2), dtype=np.float32)
                if getattr(mesh, "texcoords", None) and len(mesh.texcoords) > 0:
                    raw_uv = np.asarray(mesh.texcoords[0], dtype=np.float32).flatten()
                    if len(raw_uv) == v_cnt * 2:
                        uv_reshaped = raw_uv.reshape(-1, 2)
                        uvs[:, 0] = uv_reshaped[:, 0]
                        uvs[:, 1] = 1.0 - uv_reshaped[:, 1]

                mat_idx = getattr(mesh, "material_index", -1)
                mat = scene.materials[mat_idx] if 0 <= mat_idx < len(getattr(scene, "materials", [])) else {}
                mat_name = str(mat.get("NAME", "")) if isinstance(mat, dict) else ""
                layer_idx, col_rgb = _village_material_layer(mat_name)
                cols = np.tile(np.array(col_rgb, dtype=np.float32), (v_cnt, 1))
                layers = np.full(v_cnt, layer_idx, dtype=np.uint32)

                all_pos.append(pos)
                all_norm.append(norm)
                all_uv.append(uvs)
                all_col.append(cols)
                all_layer.append(layers)

                idx_arr = np.asarray(mesh.indices, dtype=np.uint32).flatten()
                all_idx.extend((idx_arr + v_off).tolist())
                v_off += v_cnt

            if not all_pos:
                continue

            positions = np.vstack(all_pos)
            normals = np.vstack(all_norm)
            uvs = np.vstack(all_uv)
            colors = np.vstack(all_col)
            layers = np.concatenate(all_layer)

            if target_max_len is not None:
                ext = positions.max(axis=0) - positions.min(axis=0)
                max_ext = float(ext.max()) if ext.max() > 1e-4 else 1.0
                scale = target_max_len / max_ext
                positions *= scale
                # Centraliza em X/Z e apoia a base em Y = 0
                c_xz = (positions.min(axis=0) + positions.max(axis=0)) * 0.5
                positions[:, 0] -= c_xz[0]
                positions[:, 2] -= c_xz[2]
                positions[:, 1] -= positions[:, 1].min()

            min_b = positions.min(axis=0)
            max_b = positions.max(axis=0)
            center = (min_b + max_b) * 0.5
            radius = float(np.linalg.norm(positions - center, axis=1).max()) if len(positions) else 1.0

            buf = bytearray()
            buf.extend(b"EVTXMDL1")
            buf.extend(struct.pack("<IIf3f", len(positions), len(all_idx), radius, float(center[0]), float(center[1]), float(center[2])))
            for i in range(len(positions)):
                buf.extend(
                    struct.pack(
                        "<11fI",
                        float(positions[i, 0]),
                        float(positions[i, 1]),
                        float(positions[i, 2]),
                        float(normals[i, 0]),
                        float(normals[i, 1]),
                        float(normals[i, 2]),
                        float(uvs[i, 0]),
                        float(uvs[i, 1]),
                        float(colors[i, 0]),
                        float(colors[i, 1]),
                        float(colors[i, 2]),
                        int(layers[i]),
                    )
                )
            if all_idx:
                buf.extend(struct.pack(f"<{len(all_idx)}I", *all_idx))
            dst.write_bytes(bytes(buf))
            cooked += 1

        if dst.exists():
            catalog_lines.append(f"{slug}\t{subcat}\t{display_name}")

    catalog_path = village_out / "catalog.tsv"
    catalog_text = "\n".join(catalog_lines) + ("\n" if catalog_lines else "")
    if not catalog_path.exists() or catalog_path.read_text(encoding="utf-8") != catalog_text:
        catalog_path.write_text(catalog_text, encoding="utf-8")

    return cooked


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    assets_src = repo_root / "Game" / "Assets"
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else (repo_root / "Build" / "Debug" / "assets")
    out_dir.mkdir(parents=True, exist_ok=True)

    cooker_mtime = Path(__file__).resolve().stat().st_mtime
    cooked_ui = cook_ui_textures(assets_src, out_dir, cooker_mtime)
    cooked_char = cook_player_character(assets_src, out_dir, cooker_mtime)
    cooked_mobs = cook_monsters(assets_src, out_dir, cooker_mtime)
    cooked_items = cook_rpg_items(assets_src, out_dir, cooker_mtime)
    cooked_nature = cook_nature(assets_src, out_dir, cooker_mtime)
    cooked_village = cook_village(assets_src, out_dir, cooker_mtime)
    print(f"[AssetCooker] Concluído (UI={cooked_ui}, PlayerChar={cooked_char}, Mobs={cooked_mobs}, Items={cooked_items}, Nature={cooked_nature}, Village={cooked_village}, out={out_dir})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
