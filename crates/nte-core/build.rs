use std::path::{Path, PathBuf};
use std::{env, fs};

include!("src/maps/types.rs");
#[path = "src/maps/compile.rs"]
mod compile;

const ROOT: &str = "../nte-assets/resources/maps";

fn main() {
    println!("cargo:rerun-if-changed={ROOT}");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let (map, translations) = compile::compile(Path::new(ROOT)).unwrap();
    let save = |name: &str, data: Vec<u8>| {
        fs::write(out.join(name), nte_pack::deflate(&data)).unwrap();
    };
    save("maps.deflate", serde_json::to_vec(&map).unwrap());
    let mut index = String::from("const LOCALES: &[(&str, &[u8])] = &[\n");
    for (locale, text) in translations {
        let name = format!("maps.{locale}.deflate");
        save(&name, serde_json::to_vec(&text).unwrap());
        index.push_str(&format!("    ({locale:?}, include_bytes!({name:?})),\n"));
    }
    index.push_str("];\n");
    fs::write(out.join("maps.rs"), index).unwrap();
}
