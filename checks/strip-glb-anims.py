#!/usr/bin/env python3
"""Strip unused animation clips from KayKit GLB models and repack buffers.

Retains only the exact clips referenced in apps/deadwatch/src/presentation/adapters.rs,
compacting JSON and BIN chunks while preserving 4-byte glTF 2.0 alignment.
"""

import json
import os
import struct
import sys

MODELS_DIR = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "apps",
    "deadwatch",
    "assets",
    "models",
)

KEEP_CLIPS = {
    "Knight.glb": {"Idle", "Running_A", "Death_A"},
    "Rogue.glb": {"Idle", "Running_A", "Death_A"},
    "Rogue_Hooded.glb": {"Idle", "Running_A", "Death_A"},
    "Mage.glb": {"Idle", "Running_A", "Death_A"},
    "Barbarian.glb": {"Idle", "Running_A", "Death_A"},
    "Skeleton_Minion.glb": {"Idle", "Walking_D_Skeletons", "Death_A"},
    "Skeleton_Warrior.glb": {"Idle", "Walking_A", "Death_A"},
    "Skeleton_Rogue.glb": {"Idle", "Running_A", "Death_A"},
}


def read_glb(path):
    with open(path, "rb") as f:
        data = f.read()
    magic, version, total_len = struct.unpack_from("<4sII", data, 0)
    assert magic == b"glTF" and version == 2, f"Invalid GLB header in {path}"
    offset = 12
    jlen, jtype = struct.unpack_from("<I4s", data, offset)
    assert jtype == b"JSON", f"Expected JSON chunk in {path}"
    offset += 8
    gltf = json.loads(data[offset : offset + jlen].decode("utf-8"))
    offset += jlen
    bin_data = b""
    if offset < total_len:
        blen, btype = struct.unpack_from("<I4s", data, offset)
        assert btype == b"BIN\x00", f"Expected BIN chunk in {path}"
        offset += 8
        bin_data = data[offset : offset + blen]
    return gltf, bin_data


def strip_glb(path, keep_names):
    gltf, bin_data = read_glb(path)

    # 1. Filter animations
    orig_anims = gltf.get("animations", [])
    kept_anims = [a for a in orig_anims if a.get("name") in keep_names]
    found_names = {a.get("name") for a in kept_anims}
    missing = keep_names - found_names
    if missing:
        raise RuntimeError(f"{os.path.basename(path)} missing clips: {missing}")
    gltf["animations"] = kept_anims

    # 2. Collect referenced accessors
    used_accessors = set()
    for mesh in gltf.get("meshes", []):
        for prim in mesh.get("primitives", []):
            for acc_idx in prim.get("attributes", {}).values():
                used_accessors.add(acc_idx)
            if "indices" in prim:
                used_accessors.add(prim["indices"])
            for target in prim.get("targets", []):
                for acc_idx in target.values():
                    used_accessors.add(acc_idx)
    for skin in gltf.get("skins", []):
        if "inverseBindMatrices" in skin:
            used_accessors.add(skin["inverseBindMatrices"])
    for anim in gltf.get("animations", []):
        for sampler in anim.get("samplers", []):
            used_accessors.add(sampler["input"])
            used_accessors.add(sampler["output"])

    # Remap accessors
    old_accessors = gltf.get("accessors", [])
    new_accessors = []
    acc_map = {}
    for old_idx in sorted(used_accessors):
        acc_map[old_idx] = len(new_accessors)
        new_accessors.append(old_accessors[old_idx])
    gltf["accessors"] = new_accessors

    for mesh in gltf.get("meshes", []):
        for prim in mesh.get("primitives", []):
            prim["attributes"] = {
                k: acc_map[v] for k, v in prim.get("attributes", {}).items()
            }
            if "indices" in prim:
                prim["indices"] = acc_map[prim["indices"]]
            if "targets" in prim:
                prim["targets"] = [
                    {k: acc_map[v] for k, v in t.items()} for t in prim["targets"]
                ]
    for skin in gltf.get("skins", []):
        if "inverseBindMatrices" in skin:
            skin["inverseBindMatrices"] = acc_map[skin["inverseBindMatrices"]]
    for anim in gltf.get("animations", []):
        for sampler in anim.get("samplers", []):
            sampler["input"] = acc_map[sampler["input"]]
            sampler["output"] = acc_map[sampler["output"]]

    # 3. Collect referenced bufferViews
    used_bvs = set()
    for acc in gltf.get("accessors", []):
        if "bufferView" in acc:
            used_bvs.add(acc["bufferView"])
        if "sparse" in acc:
            used_bvs.add(acc["sparse"]["indices"]["bufferView"])
            used_bvs.add(acc["sparse"]["values"]["bufferView"])
    for img in gltf.get("images", []):
        if "bufferView" in img:
            used_bvs.add(img["bufferView"])

    # Remap bufferViews and repack BIN chunk
    old_bvs = gltf.get("bufferViews", [])
    new_bvs = []
    bv_map = {}
    new_bin = bytearray()
    for old_idx in sorted(used_bvs):
        bv = dict(old_bvs[old_idx])
        old_off = bv.get("byteOffset", 0)
        old_len = bv["byteLength"]
        # 4-byte align
        pad = (4 - (len(new_bin) % 4)) % 4
        if pad:
            new_bin.extend(b"\x00" * pad)
        bv["byteOffset"] = len(new_bin)
        new_bin.extend(bin_data[old_off : old_off + old_len])
        bv_map[old_idx] = len(new_bvs)
        new_bvs.append(bv)
    gltf["bufferViews"] = new_bvs

    for acc in gltf.get("accessors", []):
        if "bufferView" in acc:
            acc["bufferView"] = bv_map[acc["bufferView"]]
        if "sparse" in acc:
            acc["sparse"]["indices"]["bufferView"] = bv_map[
                acc["sparse"]["indices"]["bufferView"]
            ]
            acc["sparse"]["values"]["bufferView"] = bv_map[
                acc["sparse"]["values"]["bufferView"]
            ]
    for img in gltf.get("images", []):
        if "bufferView" in img:
            img["bufferView"] = bv_map[img["bufferView"]]

    # Pad BIN to 4-byte boundary
    bin_pad = (4 - (len(new_bin) % 4)) % 4
    if bin_pad:
        new_bin.extend(b"\x00" * bin_pad)
    if gltf.get("buffers"):
        gltf["buffers"][0]["byteLength"] = len(new_bin)

    # Encode JSON chunk (compact, padded with spaces to 4 bytes)
    json_bytes = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    json_pad = (4 - (len(json_bytes) % 4)) % 4
    if json_pad:
        json_bytes += b" " * json_pad

    total_len = 12 + 8 + len(json_bytes) + 8 + len(new_bin)
    out = bytearray()
    out += struct.pack("<4sII", b"glTF", 2, total_len)
    out += struct.pack("<I4s", len(json_bytes), b"JSON")
    out += json_bytes
    out += struct.pack("<I4s", len(new_bin), b"BIN\x00")
    out += new_bin
    return bytes(out), len(orig_anims), len(kept_anims)


def main():
    total_before = 0
    total_after = 0
    for name, keep in sorted(KEEP_CLIPS.items()):
        path = os.path.join(MODELS_DIR, name)
        before = os.path.getsize(path)
        new_bytes, n_before, n_after = strip_glb(path, keep)
        with open(path, "wb") as f:
            f.write(new_bytes)
        after = len(new_bytes)
        total_before += before
        total_after += after
        # Verify readable
        gltf, _ = read_glb(path)
        assert {a["name"] for a in gltf["animations"]} == keep
        print(
            f"{name:22s}: {before/1024:7.1f} KiB -> {after/1024:6.1f} KiB "
            f"(-{(1 - after/before)*100:4.1f}%) | anims {n_before} -> {n_after}"
        )
    print(
        f"TOTAL: {total_before/1024/1024:.2f} MiB -> {total_after/1024/1024:.2f} MiB "
        f"(-{(1 - total_after/total_before)*100:.1f}%)"
    )


if __name__ == "__main__":
    main()
