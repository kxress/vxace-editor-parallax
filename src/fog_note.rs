// Reads the fog tags of Victor Engine - Fog and Overlay from a map note,
// with the same patterns and defaults as that script's setup_fog.

use regex_lite::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub struct Fog {
    pub id: i32,
    pub name: String,
    pub opacity: i32,
    pub move_rate: i32,
    pub zoom: f64,
    pub hue: i32,
    pub blend: i32,
    pub depth: i32,
}

struct Patterns {
    block: Regex,
    no_fog: Regex,
    opacity_tag: Regex,
    id: Regex,
    name: Regex,
    opacity: Regex,
    move_rate: Regex,
    zoom: Regex,
    hue: Regex,
    blend: Regex,
    depth: Regex,
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| {
        let re = |s: &str| Regex::new(s).unwrap();
        Patterns {
            block: re(r"(?i)<FOG EFFECT>((?:[^<]|<[^/])*)</FOG EFFECT>"),
            no_fog: re(r"(?i)<NO[-_ ]FOGS?\s*>"),
            opacity_tag: re(r"(?i)<FOG OPACITY (\d+): (\d+) *, *(\d+)>"),
            id: re(r"(?i)ID: (\d+)"),
            name: re(r#"(?i)NAME: ["'“‘]([^"'”‘”’]+)["'”’]"#),
            opacity: re(r"(?i)OPACITY: (\d+)"),
            move_rate: re(r"(?i)MOVE: (\d+)"),
            zoom: re(r"(?i)ZOOM: (\d+)"),
            hue: re(r"(?i)HUE: (\d+)"),
            blend: re(r"(?i)BLEND: (\d+)"),
            depth: re(r"(?i)DEPTH: ([+-]?\d+)"),
        }
    })
}

fn number(re: &Regex, text: &str, default: i32) -> i32 {
    re.captures(text).and_then(|c| c[1].parse().ok()).unwrap_or(default)
}

/// Returns the fogs the note creates when the map loads, in note order.
/// `<fog opacity id: o, d>` sets the opacity the fog ends at.
pub fn parse(note: &str) -> Vec<Fog> {
    let p = patterns();
    if p.no_fog.is_match(note) {
        return Vec::new();
    }
    let mut fogs: Vec<Fog> = p
        .block
        .captures_iter(note)
        .map(|c| {
            let info = &c[1];
            Fog {
                id: number(&p.id, info, 0),
                name: p.name.captures(info).map(|c| c[1].to_string()).unwrap_or_default(),
                opacity: number(&p.opacity, info, 192),
                move_rate: number(&p.move_rate, info, 32),
                zoom: p.zoom.captures(info).and_then(|c| c[1].parse().ok()).unwrap_or(100.0),
                hue: number(&p.hue, info, 0),
                blend: number(&p.blend, info, 0),
                depth: number(&p.depth, info, 300),
            }
        })
        .collect();
    for c in p.opacity_tag.captures_iter(note) {
        let (Ok(id), Ok(opacity)) = (c[1].parse::<i32>(), c[2].parse::<i32>()) else { continue };
        for fog in fogs.iter_mut().filter(|f| f.id == id) {
            fog.opacity = opacity;
        }
    }
    fogs
}

#[cfg(test)]
mod tests {
    use super::*;

    // A map with a ground layer, a layer above the player and rain that scrolls.
    const NOTE: &str = "<fog effect>\r\nid: 1\r\nname: \"GroundBL\"\r\nopacity: 255\r\nmove: 32\r\nzoom: 100   \r\nhue: 0\r\nblend: 0\r\ndepth: 100\r\n</fog effect>\r\n\r\n<fog effect>\r\nid: 2\r\nname: \"RoofsAL\"\r\nopacity: 255\r\nmove: 32\r\nzoom: 100   \r\nhue: 0\r\nblend: 0\r\ndepth: 300\r\n</fog effect>\r\n\r\n<fog effect>\r\nid: 3\r\nname: \"Rain\"\r\nopacity: 170\r\nmove: 34\r\nzoom: 100   \r\nhue: 0\r\nblend: 1\r\ndepth: 300\r\n</fog effect>\r\n<fog move 3: -90, 90>\r\n";

    #[test]
    fn reads_every_fog_block() {
        let fogs = parse(NOTE);
        let names: Vec<_> = fogs.iter().map(|f| (f.id, f.name.as_str(), f.depth, f.move_rate, f.blend)).collect();
        assert_eq!(names, [(1, "GroundBL", 100, 32, 0), (2, "RoofsAL", 300, 32, 0), (3, "Rain", 300, 34, 1)]);
        assert_eq!(fogs[2].opacity, 170);
    }

    #[test]
    fn missing_values_take_the_script_defaults() {
        let fogs = parse("<FOG EFFECT>name: 'Fog2'</FOG EFFECT>");
        assert_eq!(fogs, [Fog { id: 0, name: "Fog2".into(), opacity: 192, move_rate: 32, zoom: 100.0, hue: 0, blend: 0, depth: 300 }]);
    }

    #[test]
    fn no_fog_tag_removes_every_fog() {
        assert!(parse(&format!("{NOTE}\n<no fogs>")).is_empty());
        assert_eq!(parse(&format!("{NOTE}\n<no fogs: 1>")).len(), 3);
    }

    #[test]
    fn opacity_tag_sets_the_final_opacity() {
        let fogs = parse(&format!("{NOTE}\n<fog opacity 2: 0, 60>"));
        assert_eq!(fogs.iter().map(|f| f.opacity).collect::<Vec<_>>(), [255, 0, 170]);
    }
}
