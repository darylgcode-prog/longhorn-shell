fn main() {
    println!("cargo:rerun-if-changed=arte");
    embed_resource::compile("longhorn.rc", embed_resource::NONE).manifest_required().unwrap();
}
