fn main() {
    // ONNX Runtime(글자 인식) 미리 빌드본은 DirectML(GPU)과 함께 컴파일되어 있다.
    // copymem은 CPU로만 돌리므로, 실제로 부를 때만 읽게 해서 이 DLL들이 없는 PC에서도 앱이 뜨게 한다.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        for dll in ["DirectML.dll", "d3d12.dll", "dxgi.dll"] {
            println!("cargo:rustc-link-arg=/DELAYLOAD:{dll}");
        }
        println!("cargo:rustc-link-arg=delayimp.lib");
    }
    tauri_build::build()
}
