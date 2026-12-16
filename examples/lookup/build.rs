fn main() {
    println!("cargo:rerun-if-changed=tests/migrations");
    println!("cargo:rerun-if-changed=resources/views");
}
