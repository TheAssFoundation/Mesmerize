// SPDX-License-Identifier: GPL-3.0-only
//! The still materials of Mineral Glass as draw shaders of the blurred ("glass") copy.
//!
//! One program per material, compiled when it is first drawn: the material is a constant in it, so the GPU
//! compiler keeps only that stone's code. The values are Mineral Glass' defaults (`effect/materialmodels.h`).
//! Only `std` here: `cosmic-comp-color/tests/material_shaders.rs` compiles and draws these on the GPU.

/// A material by its number in Mineral Glass (`GlassMaterials::ShaderModel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Material(u8);

/// Numbered as in Mineral Glass. `None`: drawn elsewhere (liquid: the lens in glass.rs) or not here (animated).
const KEYS: [Option<&str>; 48] = [
    Some("acrylic"), None, Some("milky-opal"), Some("black-opal"),
    Some("jade"), Some("patina"), Some("sapphire"), Some("amber"),
    Some("labradorite"), Some("obsidian"), Some("fluorite"), Some("agate"),
    Some("ruby"), None, None, None,
    Some("diamond"), Some("emerald"), Some("amethyst"), Some("aquamarine"),
    Some("topaz"), Some("garnet"), Some("tourmaline"), Some("alexandrite"),
    Some("citrine"), Some("quartz"), Some("rose-quartz"), Some("smoky-quartz"),
    Some("snowflake-obsidian"), Some("rainbow-obsidian"), Some("moldavite"), Some("tektite"),
    Some("libyan-desert-glass"), Some("pumice"), Some("granite"), Some("marble"),
    Some("basalt"), Some("slate"), Some("sandstone"), Some("travertine"),
    Some("onyx"), Some("malachite"), Some("lapis-lazuli"), Some("tiger-eye"),
    Some("jasper"), Some("geode"), Some("pyrite"), Some("bismuth"),
];

/// Stones that are light whatever is behind them (`GlassMaterials::materialLightness` 1).
const PALE: [&str; 11] = [
    "milky-opal", "jade", "fluorite", "agate", "rose-quartz", "libyan-desert-glass", "pumice", "granite",
    "marble", "sandstone", "travertine",
];

const FIRST_GEOLOGICAL: u8 = 16;

const HOST: &str = include_str!("shaders/materials/host.glsl");
const OPAL: &str = include_str!("shaders/materials/opal.glsl");
const MINERAL: &str = include_str!("shaders/materials/mineral.glsl");
const GEOLOGICAL: &str = include_str!("shaders/materials/geological.glsl");
const SHADE: &str = include_str!("shaders/materials/shade.glsl");

/// The parameter blocks of one material: optics, detail, surface, flecks, gemstone, extra.
type Parameters = [[f32; 4]; 6];

impl Material {
    pub fn from_key(key: &str) -> Option<Self> {
        KEYS.iter().position(|k| *k == Some(key)).map(|n| Material(n as u8))
    }

    pub fn key(self) -> &'static str {
        KEYS[self.0 as usize].unwrap_or("")
    }

    #[allow(dead_code)] // for the GPU tests
    pub fn all() -> impl Iterator<Item = Self> {
        (0..KEYS.len()).filter(|n| KEYS[*n].is_some()).map(|n| Material(n as u8))
    }

    fn parameters(self) -> Parameters {
        let z = [0.0; 4];
        match self.key() {
            "milky-opal" | "black-opal" => {
                let flecks = if self.key() == "black-opal" { [1.0, 0.15, 0.30, 0.40] } else { [1.0, 0.12, 0.28, 0.35] };
                [
                    [1.0, 1.45, 0.86, 0.48],
                    [1.0, 0.84, 62.0, 0.78],
                    [0.80, 0.80, 0.0, 0.88],
                    flecks,
                    [1.0, 0.0, flecks[3], 0.0],
                    z,
                ]
            }
            "jade" => [
                z,
                [0.5, 0.5, 0.5, 0.42],
                [0.5, 0.5, 0.6, 0.62],
                [0.5, 0.6, 0.55, 0.5],
                [0.88, 1.0, 0.0, 0.0],
                [1.0, 0.6, 0.0, 0.0],
            ],
            "patina" => [
                z,
                [0.58, 0.5, 0.5, 0.45],
                [0.55, 2.6, 120.0, 0.72],
                [0.7, 0.55, 0.6, 0.7],
                [0.9, 1.0, 0.0, 0.0],
                z,
            ],
            "sapphire" => [z, z, z, [1.0, 0.34, 0.24, 0.24], [1.0, 0.0, 0.24, 0.0], z],
            "ruby" => [z, z, z, [1.0, 0.24, 0.26, 0.35], [1.0, 0.25, 0.35, 0.44], z],
            "amber" => [z, [1.0, 1.0, 0.72, 0.0], z, z, z, z],
            "obsidian" => [z, z, [0.0, 72.0, 0.5, 0.35], [0.5, 0.0, 0.0, 0.0], z, z],
            key if self.0 >= FIRST_GEOLOGICAL => {
                // scale (px), structure, polish; variant 0, translucency .5 and no fracture for all
                let (scale, structure, polish) = match key {
                    "quartz" => (72.0, 0.25, 0.5),
                    "snowflake-obsidian" => (80.0, 0.5, 0.5),
                    "moldavite" => (64.0, 0.5, 0.45),
                    "tektite" => (60.0, 0.5, 0.4),
                    "pumice" => (44.0, 0.5, 0.5),
                    "granite" => (60.0, 0.5, 0.55),
                    "marble" => (120.0, 0.5, 0.55),
                    "basalt" => (56.0, 0.4, 0.45),
                    "slate" => (80.0, 0.5, 0.45),
                    "sandstone" | "travertine" => (70.0, 0.5, 0.5),
                    "onyx" => (90.0, 0.5, 0.55),
                    "malachite" | "bismuth" => (110.0, 0.5, 0.55),
                    "lapis-lazuli" | "tiger-eye" => (80.0, 0.5, 0.55),
                    "jasper" => (80.0, 0.5, 0.5),
                    "geode" => (60.0, 0.5, 0.5),
                    "pyrite" => (56.0, 0.5, 0.55),
                    _ => (72.0, 0.5, 0.5),
                };
                [z, z, [0.0, scale, structure, 0.5], [polish, 0.0, 0.0, 0.0], z, z]
            }
            _ => [z; 6],
        }
    }

    /// The draw shader: `source` is clipped_surface.frag, `lens` glass.rs' stage (its uniforms are shared).
    pub fn shader(self, source: &str, uniforms: &str) -> String {
        const PRECISION: &str = "precision highp float;\n";
        const SAMPLE: &str = "    vec4 color = texture2D(tex, v_coords);\n";
        const MAIN: &str = "void main() {\n";
        for part in [PRECISION, SAMPLE, MAIN] {
            assert!(source.contains(part), "clipped_surface.frag changed: adapt the material stage");
        }
        let mut defines = format!("#define MATERIAL {}\n#define PALE {}\n", self.0, u8::from(PALE.contains(&self.key())));
        for (name, v) in ["P_OPTICS", "P_DETAIL", "P_SURFACE", "P_FLECKS", "P_GEMSTONE", "P_EXTRA"].iter().zip(self.parameters()) {
            defines += &format!("#define {name} vec4({:?}, {:?}, {:?}, {:?})\n", v[0], v[1], v[2], v[3]);
        }
        let family = match self.0 {
            0 => "".to_string(),
            2 | 3 => OPAL.to_string(),
            n if n >= FIRST_GEOLOGICAL => format!("{MINERAL}{GEOLOGICAL}"),
            _ => MINERAL.to_string(),
        };
        // smithay builds six variants of every program. The blurred copy is always a plain texture with
        // alpha, so only that variant carries the material; the others stay small and quick to compile.
        let functions = format!("{uniforms}#if {WANTED}\n{defines}{HOST}{family}{SHADE}#endif\n\n");
        source
            .replacen(PRECISION, &format!("#extension GL_OES_standard_derivatives : enable\n{PRECISION}"), 1)
            .replacen(MAIN, &format!("{functions}{MAIN}"), 1)
            .replacen(SAMPLE, &format!("    vec4 color;\n#if {WANTED}\n{STAGE}#else\n    color = texture2D(tex, v_coords);\n#endif\n{FINISH}"), 1)
    }
}

const WANTED: &str = "!defined(EXTERNAL) && !defined(NO_ALPHA) && !defined(DEBUG_FLAGS)";

const STAGE: &str = r"    {
        vec4 here = texture2D(tex, v_coords);
        mat_here = here.rgb / max(here.a, 0.02);
        vec2 g0 = (input_to_geo * vec3(0.0, 0.0, 1.0)).xy;
        vec2 g1 = (input_to_geo * vec3(1.0, 1.0, 1.0)).xy;
        vec2 extent = (g1 - g0) * geo_size;
        vec2 local = (input_to_geo * vec3(v_coords, 1.0)).xy * geo_size;
        vec2 p = local - 0.5 * geo_size;
        vec3 box = mat_box(p, 0.5 * geo_size, corner_radius);
        // Magnify and tilt, as for the lens: where the pane looks into the copy.
        vec2 tilt = vec2(tan(radians(lens2.y)), tan(radians(lens2.z))) * 0.05 * min(geo_size.x, geo_size.y);
        vec2 shift = p / lens2.x - p - tilt;
        float reach = length(shift);
        shift *= min(1.0, lens2.w / max(reach, 0.0001));
        color = vec4(mat_shade(local, geo_size, box.x, box.yz, v_coords * extent + shift, extent), 1.0);
    }
";

const FINISH: &str = r"    color.rgb = color.rgb * (1.0 - lens4.a) + lens4.rgb * color.a;
    color *= lens3.x;
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forty_four_still_materials() {
        assert_eq!(Material::all().count(), 44);
        for key in ["liquid", "slime", "riptide", "retro", "no-such", ""] {
            assert_eq!(Material::from_key(key), None, "{key}");
        }
        for material in Material::all() {
            assert_eq!(Material::from_key(material.key()), Some(material));
        }
        assert!(PALE.iter().all(|key| Material::from_key(key).is_some()));
    }

    #[test]
    fn numbers_are_those_of_mineral_glass() {
        for (key, n) in [("jade", 4), ("ruby", 12), ("diamond", 16), ("pumice", 33), ("bismuth", 47)] {
            assert_eq!(Material::from_key(key), Some(Material(n)));
        }
    }

    #[test]
    fn a_shader_holds_only_its_family() {
        let source = include_str!("shaders/clipped_surface.frag");
        let shader = |key: &str| Material::from_key(key).unwrap().shader(source, "");
        assert!(shader("marble").contains("shadeGeological") && !shader("marble").contains("struct OpalMaterial"));
        assert!(!shader("jade").contains("GEO_MARBLE"));
        assert!(!shader("acrylic").contains("mineralGrain"));
        assert!(shader("marble").contains("#define P_SURFACE vec4(0.0, 120.0, 0.5, 0.5)"));
    }
}
