//! The one drawing, turned into the languages of each system. The real compilers judge it: Metal on this Mac (`Renderer`), and FXC or DXC on Windows.
use naga::{back, front, valid};

fn module() -> (naga::Module, valid::ModuleInfo) {
    let source = bruh_figure::SHADER;
    let module = front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{}", e.emit_to_string_with_path(source, "bruh.wgsl")));
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string_with_path(source, "bruh.wgsl")));
    (module, info)
}

#[test]
fn both_languages_come_out_of_one_source() {
    let (module, info) = module();
    let (metal, _) = back::msl::write_string(
        &module,
        &info,
        &back::msl::Options { lang_version: (2, 4), ..Default::default() },
        &back::msl::PipelineOptions::default(),
    )
    .unwrap();
    assert!(metal.contains("fragment_main") && metal.contains("rain_vertex"));
    for model in [back::hlsl::ShaderModel::V5_1, back::hlsl::ShaderModel::V6_0] {
        let options = back::hlsl::Options { shader_model: model, ..Default::default() };
        let mut text = String::new();
        let pipeline = back::hlsl::PipelineOptions::default();
        let names = back::hlsl::Writer::new(&mut text, &options, &pipeline).write(&module, &info, None).unwrap().entry_point_names;
        assert_eq!(names.len(), 4);
        assert!(names.iter().all(Result::is_ok), "{names:?}");
        if let Ok(folder) = std::env::var("BRUH_SHEETS") {
            std::fs::write(format!("{folder}/bruh-{model:?}.hlsl"), &text).unwrap()
        }
    }
    if let Ok(folder) = std::env::var("BRUH_SHEETS") {
        std::fs::write(format!("{folder}/bruh.metal"), metal).unwrap()
    }
}
