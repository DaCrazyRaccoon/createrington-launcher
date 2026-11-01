use std::collections::BTreeMap;

/// The numbers a corner takes in a group: x, y, z, u, v.
pub(crate) const CORNER: usize = 5;

/// The triangles of an OBJ model that show one texture.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Group {
    pub(crate) texture: String,
    /// Five numbers a corner and three corners a triangle: x, y and z in blocks, then u and v across the texture from its top left.
    pub(crate) corners: Vec<f32>,
}

/// The material library an OBJ file names, as written after `mtllib`.
pub(crate) fn library(obj: &str) -> Option<&str> {
    obj.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("mtllib")?;
        rest.starts_with(char::is_whitespace)
            .then(|| rest.trim())
            .filter(|name| !name.is_empty())
    })
}

/// The texture each material of an MTL file draws with, as written after `map_Kd`.
pub(crate) fn materials(mtl: &str) -> BTreeMap<String, String> {
    let mut materials = BTreeMap::new();
    let mut current = None;
    for line in mtl.lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("newmtl") => current = words.next().map(str::to_owned),
            Some("map_Kd") => {
                if let (Some(material), Some(texture)) = (&current, words.last()) {
                    materials.insert(material.clone(), texture.to_owned());
                }
            }
            _ => {}
        }
    }
    materials
}

/// The faces of an OBJ file as triangles, one group per material in the order the file first uses it, each with the texture `materials` gives that material. `flip_v` turns the texture's V upside down, as the model's `flip_v` asks. A face of a material without a texture, or with a corner the file does not have, is left out.
pub(crate) fn groups(obj: &str, materials: &BTreeMap<String, String>, flip_v: bool) -> Vec<Group> {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    let mut current: Option<usize> = None;
    for line in obj.lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => {
                if let Some(position) = numbers::<3>(words) {
                    positions.push(position);
                }
            }
            Some("vt") => {
                if let Some([u, v]) = numbers::<2>(words) {
                    uvs.push([u, if flip_v { 1.0 - v } else { v }]);
                }
            }
            Some("usemtl") => {
                current = words.next().and_then(|material| {
                    let texture = materials.get(material)?;
                    let at = groups
                        .iter()
                        .position(|group| &group.texture == texture)
                        .unwrap_or_else(|| {
                            groups.push(Group {
                                texture: texture.clone(),
                                corners: Vec::new(),
                            });
                            groups.len() - 1
                        });
                    Some(at)
                });
            }
            Some("f") => {
                let Some(group) = current else {
                    continue;
                };
                let corners: Option<Vec<[f32; CORNER]>> = words
                    .map(|corner| corner_of(corner, &positions, &uvs))
                    .collect();
                let Some(corners) = corners.filter(|corners| corners.len() >= 3) else {
                    continue;
                };
                let out = &mut groups[group].corners;
                for at in 1..corners.len() - 1 {
                    for corner in [corners[0], corners[at], corners[at + 1]] {
                        out.extend(corner);
                    }
                }
            }
            _ => {}
        }
    }
    groups.retain(|group| !group.corners.is_empty());
    groups
}

fn numbers<'a, const N: usize>(mut words: impl Iterator<Item = &'a str>) -> Option<[f32; N]> {
    let mut found = [0.0; N];
    for slot in &mut found {
        *slot = words.next()?.parse().ok().filter(|n: &f32| n.is_finite())?;
    }
    Some(found)
}

/// One corner of a face, `position`, `position/uv` or `position/uv/normal`, counted from 1 or, when negative, back from the last one read.
fn corner_of(corner: &str, positions: &[[f32; 3]], uvs: &[[f32; 2]]) -> Option<[f32; CORNER]> {
    let mut parts = corner.split('/');
    let [x, y, z] = *nth(parts.next()?, positions)?;
    let [u, v] = match parts.next().filter(|part| !part.is_empty()) {
        Some(part) => *nth(part, uvs)?,
        None => [0.0, 0.0],
    };
    Some([x, y, z, u, v])
}

fn nth<'a, T>(index: &str, items: &'a [T]) -> Option<&'a T> {
    let index: i64 = index.parse().ok()?;
    let at = match index {
        1.. => usize::try_from(index - 1).ok()?,
        ..0 => items
            .len()
            .checked_sub(usize::try_from(index.unsigned_abs()).ok()?)?,
        0 => return None,
    };
    items.get(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MTL: &str = "# Blender MTL File\nnewmtl Body\nKd 0.8 0.8 0.8\nmap_Kd #bogey\n\nnewmtl Wheel\nmap_Kd create:block/bogey/wheel\nnewmtl Bare\n";

    #[test]
    fn a_material_library_names_a_texture_per_material() {
        let materials = materials(MTL);
        assert_eq!(materials.len(), 2);
        assert_eq!(materials["Body"], "#bogey");
        assert_eq!(materials["Wheel"], "create:block/bogey/wheel");
        assert_eq!(
            library("# made by hand\nmtllib bogey_frame.mtl\no Cube\n"),
            Some("bogey_frame.mtl")
        );
        assert_eq!(library("mtllibrary x\nmtllib  \n"), None);
    }

    #[test]
    fn faces_become_triangles_by_texture_with_v_flipped() {
        let obj = "\
mtllib a.mtl
o Cube
v 0 0 0
v 1 0 0
v 1 1 0
v 0 1 0
vt 0 0
vt 1 0
vt 1 1
vt 0 1
vn 0 0 1
s off
usemtl Body
f 1/1/1 2/2/1 3/3/1 4/4/1
usemtl Wheel
f -4/-4 -3/-3 -2/-2
usemtl Body
f 1//1 3//1 4//1
usemtl Bare
f 1 2 3
usemtl Wheel
f 1/1 2/2 9/1
";
        let groups = groups(obj, &materials(MTL), true);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].texture, "#bogey");
        assert_eq!(
            groups[0].corners,
            [
                [0.0, 0.0, 0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0, 1.0, 1.0],
                [1.0, 1.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 1.0],
                [1.0, 1.0, 0.0, 1.0, 0.0],
                [0.0, 1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.0, 0.0],
                [1.0, 1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0, 0.0],
            ]
            .concat()
        );
        assert_eq!(groups[1].texture, "create:block/bogey/wheel");
        assert_eq!(
            groups[1].corners,
            [
                [0.0, 0.0, 0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0, 1.0, 1.0],
                [1.0, 1.0, 0.0, 1.0, 0.0],
            ]
            .concat()
        );
    }

    #[test]
    fn a_broken_line_is_left_out_without_a_panic() {
        let obj =
            "v 0 0\nv 0 0 0\nv x 0 0\nvt 0\nusemtl Body\nf 1 1\nf 0 1 1\nf 1/7 1 1\nf 1 1 1\n";
        let groups = groups(obj, &materials(MTL), false);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].corners, vec![0.0; 15]);
    }
}
