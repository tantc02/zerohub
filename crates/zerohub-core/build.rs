// protox compiles the proto in Rust, so building needs no protoc.
fn main() {
    println!("cargo:rerun-if-changed=proto/daemon.proto");
    let fds = protox::compile(["proto/daemon.proto"], ["proto"]).expect("compile daemon.proto");
    tonic_prost_build::configure()
        .build_server(false)
        .compile_fds(fds)
        .expect("generate gRPC client");
}
