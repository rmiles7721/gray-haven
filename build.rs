//! Compiles the OpenDoors toolkit (vendor/odoors) straight into the door.
fn main() {
    let dir = "vendor/odoors";
    let files = [
        "ODAuto", "ODBlock", "ODCFile", "ODCmdLn", "ODCom", "ODCore", "ODDrBox", "ODEdit", "ODEdStr", "ODEmu", "ODFormat", "ODFmtFB", "ODGetIn", "ODGraph", "ODInEx1", "ODInEx2", "ODInQue", "ODKrnl", "ODList", "ODLog", "ODMulti", "ODPlat", "ODPCB", "ODPopup", "ODPrntf", "ODRA", "ODSafe", "ODScrn", "ODSpawn", "ODStand", "ODStat", "ODStr", "ODUtil", "ODWCat", "ODWin", "ODFrame",
    ];
    let mut b = cc::Build::new();
    b.include(dir).define("OD_WIN32_STATIC", None).define("HAS_INTTYPES_H", None).define("OPENDOORS_HAVE_VSNPRINTF", "1").define("_CRT_SECURE_NO_WARNINGS", None).define("_WINSOCK_DEPRECATED_NO_WARNINGS", None).warnings(false);
    for f in files {
        b.file(format!("{dir}/{f}.c"));
    }
    b.file("src/od_shim.c");
    b.compile("odoors");
    for l in ["ws2_32", "user32", "gdi32", "advapi32", "shell32", "uuid", "comctl32"] {
        println!("cargo:rustc-link-lib={l}");
    }
    let _ = embed_resource::compile("vendor/odoors/ODRes.rc", embed_resource::NONE);
    println!("cargo:rerun-if-changed=vendor/odoors");
    println!("cargo:rerun-if-changed=src/od_shim.c");
}
