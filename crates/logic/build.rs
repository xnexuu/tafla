use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo names the crate"));
    let packed = manifest.join("../../assets/headphones/list.gz");
    embed::rerun_if_changed(&packed);
    let source = format!(
        "static PACKED: &[u8] = include_bytes!({});\n",
        embed::staged(&packed)
    );
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets the output"));
    fs::write(out.join("headphones.rs"), source).expect("cannot write the headphone list");
    println!("cargo:rerun-if-changed=build.rs");
}
