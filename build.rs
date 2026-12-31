fn main() {
    let win = std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows";
    let dir = std::env::var("MOTOR_LIB").expect("MOTOR_LIB: carpeta con libmotor.a (ver compilar.sh)");
    println!("cargo:rerun-if-env-changed=MOTOR_LIB");
    println!("cargo:rerun-if-changed={dir}/libmotor.a");
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-lib=static=motor");
    if win {
        println!("cargo:rerun-if-changed=recursos/app.o");
        println!("cargo:rustc-link-arg={}/recursos/app.o", std::env::var("CARGO_MANIFEST_DIR").unwrap());
        println!("cargo:rustc-link-lib=ws2_32");
    }
}
