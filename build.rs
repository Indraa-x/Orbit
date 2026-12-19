use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=assets");
    let mut code = String::from("pub fn source(id:&str)-> &'static [u8]{match id {\n");
    for f in fs::read_dir("assets/AppIcons").unwrap() {
        let p = f.unwrap().path();
        let key = p.file_stem().unwrap().to_str().unwrap();
        code.push_str(&format!(
            "{:?}=>include_bytes!({:?}),\n",
            key,
            fs::canonicalize(&p).unwrap()
        ));
    }
    code.push_str(
        "_=>include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/assets/Orbit.ico\"))}}",
    );
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("icons.rs"),
        code,
    )
    .unwrap();
}
