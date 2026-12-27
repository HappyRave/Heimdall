use geozero::mvt::{Message, Tile, tile};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const MAJOR: [&str; 5] = ["motorway", "trunk", "primary", "secondary", "tertiary"];

/// A point as `[lat, lon]`.
pub type Point = [f64; 2];
/// One drawable shape: a road is one line; an area is one or more rings, holes wound the other way.
pub type Shape = Vec<Vec<Point>>;

/// A named street, for labels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub name: String,
    pub major: bool,
    pub line: Vec<Point>,
}

/// Everything the minimap draws from one tile, sorted into layers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MapData {
    pub building: Vec<Shape>,
    pub park: Vec<Shape>,
    pub water: Vec<Shape>,
    pub major: Vec<Shape>,
    pub minor: Vec<Shape>,
    pub service: Vec<Shape>,
    pub foot: Vec<Shape>,
    pub names: Vec<Named>,
}

fn to_lat_lon(z: u32, x: u32, y: u32, px: i32, py: i32, extent: u32) -> Point {
    let n = f64::from(1u32 << z);
    let fx = (f64::from(x) + f64::from(px) / f64::from(extent)) / n;
    let fy = (f64::from(y) + f64::from(py) / f64::from(extent)) / n;
    let round = |v: f64| (v * 1e6).round() / 1e6;
    [
        round((PI * (1.0 - 2.0 * fy)).sinh().atan().to_degrees()),
        round(fx * 360.0 - 180.0),
    ]
}

fn zigzag(n: u32) -> i32 {
    ((n >> 1) as i32) ^ -((n & 1) as i32)
}

/// Decodes MVT geometry commands into lines (or rings) of tile coordinates.
fn decode_geometry(cmds: &[u32]) -> Vec<Vec<(i32, i32)>> {
    const MOVE_TO: u32 = 1;
    const LINE_TO: u32 = 2;
    const CLOSE_PATH: u32 = 7;
    let (mut x, mut y, mut i) = (0i32, 0i32, 0usize);
    let mut lines = Vec::new();
    let mut current: Vec<(i32, i32)> = Vec::new();
    while i < cmds.len() {
        let (id, count) = (cmds[i] & 7, cmds[i] >> 3);
        i += 1;
        match id {
            MOVE_TO | LINE_TO => {
                for _ in 0..count {
                    let (Some(&dx), Some(&dy)) = (cmds.get(i), cmds.get(i + 1)) else {
                        return lines;
                    };
                    x += zigzag(dx);
                    y += zigzag(dy);
                    i += 2;
                    if id == MOVE_TO && !current.is_empty() {
                        lines.push(std::mem::take(&mut current));
                    }
                    current.push((x, y));
                }
            }
            CLOSE_PATH => {
                if let Some(&first) = current.first() {
                    current.push(first);
                }
            }
            _ => break,
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn tag_value<'a>(layer: &'a tile::Layer, feature: &tile::Feature, key: &str) -> Option<&'a str> {
    feature.tags.as_chunks::<2>().0.iter().find_map(|&[k, v]| {
        (layer.keys.get(k as usize)? == key)
            .then(|| layer.values.get(v as usize)?.string_value.as_deref())?
    })
}

/// Brussels streets are named "French - Dutch"; the first name is enough on a small map.
fn short_name(name: &str) -> String {
    name.split(" - ").next().unwrap_or(name).trim().to_string()
}

/// Sorts one OpenMapTiles-schema vector tile `z/x/y` into map layers, in `[lat, lon]`.
///
/// # Errors
/// Fails when the bytes aren't a vector tile.
pub fn decode_tile(bytes: &[u8], z: u32, x: u32, y: u32) -> Result<MapData, String> {
    let tile = Tile::decode(bytes).map_err(|e| format!("Map tile unreadable: {e}"))?;
    let mut map = MapData::default();
    let place = |line: &[(i32, i32)], extent: u32| -> Vec<Point> {
        line.iter()
            .map(|&(px, py)| to_lat_lon(z, x, y, px, py, extent))
            .collect()
    };
    for layer in &tile.layers {
        let extent = layer.extent.unwrap_or(4096);
        for f in &layer.features {
            let class = tag_value(layer, f, "class").unwrap_or("");
            let polygon = f.r#type == Some(tile::GeomType::Polygon as i32);
            let target = match (layer.name.as_str(), polygon) {
                ("building", true) => &mut map.building,
                ("water", true) => &mut map.water,
                ("park", true) => &mut map.park,
                ("landcover", true) if matches!(class, "grass" | "wood") => &mut map.park,
                ("transportation", false) if MAJOR.contains(&class) => &mut map.major,
                ("transportation", false) if class == "minor" => &mut map.minor,
                ("transportation", false) if class == "service" => &mut map.service,
                ("transportation", false) if matches!(class, "path" | "track") => &mut map.foot,
                ("transportation_name", false) if !matches!(class, "path" | "track" | "") => {
                    if let Some(name) = tag_value(layer, f, "name") {
                        for line in decode_geometry(&f.geometry) {
                            map.names.push(Named {
                                name: short_name(name),
                                major: MAJOR.contains(&class),
                                line: place(&line, extent),
                            });
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            let rings: Shape = decode_geometry(&f.geometry)
                .into_iter()
                .filter(|l| l.len() > 1)
                .map(|l| place(&l, extent))
                .collect();
            if polygon {
                target.push(rings);
            } else {
                target.extend(rings.into_iter().map(|l| vec![l]));
            }
        }
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(id: u32, count: u32) -> u32 {
        (count << 3) | id
    }

    fn zz(v: i32) -> u32 {
        ((v << 1) ^ (v >> 31)) as u32
    }

    fn geometry(points: &[(i32, i32)], close: bool) -> Vec<u32> {
        let mut out = vec![
            cmd(1, 1),
            zz(points[0].0),
            zz(points[0].1),
            cmd(2, points.len() as u32 - 1),
        ];
        for w in points.windows(2) {
            out.extend([zz(w[1].0 - w[0].0), zz(w[1].1 - w[0].1)]);
        }
        if close {
            out.push(cmd(7, 1));
        }
        out
    }

    fn value(s: &str) -> tile::Value {
        tile::Value {
            string_value: Some(s.into()),
            ..Default::default()
        }
    }

    fn feature(kind: tile::GeomType, tags: Vec<u32>, geometry: Vec<u32>) -> tile::Feature {
        tile::Feature {
            id: None,
            tags,
            r#type: Some(kind as i32),
            geometry,
        }
    }

    fn layer(
        name: &str,
        keys: &[&str],
        values: &[&str],
        features: Vec<tile::Feature>,
    ) -> tile::Layer {
        tile::Layer {
            version: 2,
            name: name.into(),
            features,
            keys: keys.iter().map(|k| k.to_string()).collect(),
            values: values.iter().map(|v| value(v)).collect(),
            extent: Some(4096),
        }
    }

    fn sample_tile() -> Vec<u8> {
        use tile::GeomType::{Linestring, Polygon};
        let square = geometry(&[(0, 0), (100, 0), (100, 100), (0, 100)], true);
        let street = geometry(&[(0, 2048), (4096, 2048)], false);
        Tile {
            layers: vec![
                layer(
                    "transportation",
                    &["class"],
                    &["secondary", "minor", "service", "path", "rail"],
                    vec![
                        feature(Linestring, vec![0, 0], street.clone()),
                        feature(Linestring, vec![0, 1], street.clone()),
                        feature(Linestring, vec![0, 2], street.clone()),
                        feature(Linestring, vec![0, 3], street.clone()),
                        feature(Linestring, vec![0, 4], street.clone()),
                    ],
                ),
                layer(
                    "transportation_name",
                    &["class", "name"],
                    &[
                        "secondary",
                        "Chaussée de Vleurgat - Vleurgatsesteenweg",
                        "path",
                        "Promenade",
                    ],
                    vec![
                        feature(Linestring, vec![0, 0, 1, 1], street.clone()),
                        feature(Linestring, vec![0, 2, 1, 3], street),
                    ],
                ),
                layer(
                    "building",
                    &[],
                    &[],
                    vec![feature(Polygon, vec![], square.clone())],
                ),
                layer(
                    "water",
                    &["class"],
                    &["lake"],
                    vec![feature(Polygon, vec![0, 0], square.clone())],
                ),
                layer(
                    "park",
                    &["class"],
                    &["park"],
                    vec![feature(Polygon, vec![0, 0], square.clone())],
                ),
                layer(
                    "landcover",
                    &["class"],
                    &["grass", "sand"],
                    vec![
                        feature(Polygon, vec![0, 0], square.clone()),
                        feature(Polygon, vec![0, 1], square),
                    ],
                ),
            ],
        }
        .encode_to_vec()
    }

    #[test]
    fn decodes_geometry_commands() {
        assert_eq!(
            decode_geometry(&geometry(&[(1, 2), (4, 6), (4, 10)], false)),
            vec![vec![(1, 2), (4, 6), (4, 10)]]
        );
        let ring = decode_geometry(&geometry(&[(0, 0), (5, 0), (5, 5)], true));
        assert_eq!(
            ring[0].first(),
            ring[0].last(),
            "close path repeats the first point"
        );
        let two = [
            geometry(&[(0, 0), (1, 1)], false),
            geometry(&[(10, 10), (11, 11)], false),
        ]
        .concat();
        assert_eq!(decode_geometry(&two).len(), 2);
    }

    #[test]
    fn truncated_geometry_does_not_panic() {
        assert!(decode_geometry(&[cmd(1, 1), 4]).is_empty());
        assert!(decode_geometry(&[cmd(5, 1)]).is_empty());
    }

    #[test]
    fn sorts_a_tile_into_layers() {
        let m = decode_tile(&sample_tile(), 14, 8390, 5497).unwrap();
        assert_eq!(
            (m.major.len(), m.minor.len(), m.service.len(), m.foot.len()),
            (1, 1, 1, 1),
            "rail is left out"
        );
        assert_eq!((m.building.len(), m.water.len()), (1, 1));
        assert_eq!(m.park.len(), 2, "park plus grass, not sand");
        assert_eq!(m.names.len(), 1, "paths get no label");
        assert_eq!(m.names[0].name, "Chaussée de Vleurgat");
        assert!(m.names[0].major);
    }

    #[test]
    fn tile_coordinates_become_lat_lon_at_any_zoom() {
        // Tile 14/8390/5497 covers Ixelles, Brussels; the street runs along its middle.
        let m = decode_tile(&sample_tile(), 14, 8390, 5497).unwrap();
        let [lat, lon] = m.major[0][0][0];
        assert!((50.81..50.84).contains(&lat), "{lat}");
        assert!((4.35..4.38).contains(&lon), "{lon}");
        assert!(m.major[0][0][1][1] > lon, "east is to the right");
        // The zoom-12 tile holding it spans four times the width, starting at the same west edge.
        let wide = decode_tile(&sample_tile(), 12, 8390 / 4, 5497 / 4).unwrap();
        let [_, wide_west] = wide.major[0][0][0];
        let [_, wide_east] = wide.major[0][0][1];
        let [_, west] = m.major[0][0][0];
        let [_, east] = m.major[0][0][1];
        assert!(((wide_east - wide_west) / (east - west) - 4.0).abs() < 1e-3);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(decode_tile(&[0xff, 0xff, 0xff], 14, 0, 0).is_err());
    }
}
