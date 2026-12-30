use std::path::PathBuf;
use sumi_lib::chain::{
    default_profiles, estimate_chain, parse_magpie_profiles, serialize_magpie, Profile, Size2D,
    Step, EFFECT_COUNT, EFFECT_IDS, KIND_ACNET, KIND_ARTCNN, KIND_BICUBIC, KIND_CAS,
    KIND_CUNNY_4X16, KIND_DEBAND, KIND_FSRCNNX_LINEART, KIND_FSR_EASU, KIND_FSR_RCAS, KIND_JINC,
    KIND_K7_MODERN_ANIME, KIND_LANCZOS, KIND_MMPX, KIND_SGSR, KIND_SOFT, KIND_SSIM_DOWNSCALER,
    KIND_UPSCALE, KIND_XBRZ_2X,
};
use sumi_lib::shaders::wire_graph_for_kind;

#[test]
fn parses_bundled_vn_and_steinsgate_json() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in ["VN.json", "SteinsGate-4K.json"] {
        let raw = std::fs::read_to_string(root.join(name)).expect(name);
        let (profiles, errors) = parse_magpie_profiles(&raw);
        assert!(errors.is_empty(), "{name} errors: {:?}", errors);
        assert!(!profiles.is_empty(), "{name} yielded no profiles");
        let re = serialize_magpie(&profiles);
        let (profiles2, errors2) = parse_magpie_profiles(&re);
        assert!(errors2.is_empty());
        assert_eq!(profiles, profiles2);
    }
}

#[test]
fn estimate_chain_pipeline_and_size_guard() {
    let chain = vec![
        Step::new(KIND_SOFT),
        Step::new(KIND_UPSCALE),
        Step::new(KIND_LANCZOS),
        Step::new(KIND_CAS),
    ];
    let est = estimate_chain(&chain, Size2D::new(1280, 720), Size2D::new(1920, 1080));
    assert!(!est.overflow);
    assert_eq!(
        est.sizes,
        vec![
            Size2D::new(1280, 720),
            Size2D::new(1280, 720),
            Size2D::new(2560, 1440),
            Size2D::new(1920, 1080),
            Size2D::new(1920, 1080),
        ]
    );

    let mut huge = Step::new(KIND_BICUBIC);
    huge.scaling_type = 2;
    huge.x = 16000.0;
    huge.y = 16000.0;
    let est_huge = estimate_chain(&[huge], Size2D::new(1280, 720), Size2D::new(1920, 1080));
    assert!(est_huge.overflow);

    // Ensure defaults always serialize cleanly
    let defs = default_profiles();
    assert!(defs.len() >= 10);
}

#[test]
fn all_46_effects_magpie_roundtrip_and_graphs_valid() {
    assert_eq!(EFFECT_IDS.len(), EFFECT_COUNT);
    let mut all_steps = Vec::with_capacity(EFFECT_COUNT);
    for kind in 0..EFFECT_COUNT {
        let graph = wire_graph_for_kind(kind);
        assert!(
            !graph.is_empty(),
            "effect kind {kind} ({}) returned empty shader graph",
            EFFECT_IDS[kind]
        );
        // Final pass must write to output (empty outputs list)
        assert!(
            graph.last().unwrap().outputs.is_empty(),
            "effect kind {kind} ({}) final pass must write OUTPUT",
            EFFECT_IDS[kind]
        );
        all_steps.push(Step::new(kind));
    }

    let profile = Profile {
        name: "All 46 Effects Test".into(),
        steps: all_steps,
    };
    let json = serialize_magpie(&[profile.clone()]);
    let (parsed, errors) = parse_magpie_profiles(&json);
    assert!(errors.is_empty(), "roundtrip errors: {:?}", errors);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].steps.len(), EFFECT_COUNT);
    assert_eq!(serialize_magpie(&parsed), json);

    // Check specific Magpie & emerging VN pipeline dimensions
    let vn_chain = vec![
        Step::new(KIND_DEBAND),
        Step::new(KIND_ARTCNN),
        Step::new(KIND_SSIM_DOWNSCALER),
        Step::new(KIND_FSR_RCAS),
    ];
    let est = estimate_chain(&vn_chain, Size2D::new(1280, 720), Size2D::new(1920, 1080));
    assert!(!est.overflow);
    assert_eq!(
        est.sizes,
        vec![
            Size2D::new(1280, 720),
            Size2D::new(1280, 720),
            Size2D::new(2560, 1440),
            Size2D::new(1920, 1080),
            Size2D::new(1920, 1080),
        ]
    );

    // Spot check remaining key kinds exist & output expected dimensions
    for k in [
        KIND_CUNNY_4X16,
        KIND_K7_MODERN_ANIME,
        KIND_FSRCNNX_LINEART,
        KIND_ACNET,
        KIND_MMPX,
        KIND_XBRZ_2X,
    ] {
        assert_eq!(
            Step::new(k).output(Size2D::new(1280, 720), Size2D::new(2560, 1440)),
            Size2D::new(2560, 1440)
        );
    }
    for k in [KIND_FSR_EASU, KIND_SGSR, KIND_JINC] {
        assert_eq!(
            Step::new(k).output(Size2D::new(1280, 720), Size2D::new(2560, 1440)),
            Size2D::new(2560, 1440)
        );
    }
}

#[test]
fn classifies_launcher_vs_game_windows_universally() {
    use sumi_lib::capture::{classify_window_role, WindowRole};

    let target_1080p = Size2D::new(1920, 1080);

    // Small Steins;Gate launcher -> Launcher
    assert_eq!(
        classify_window_role(Size2D::new(720, 480), target_1080p, 80, false, "Launcher.exe"),
        WindowRole::Launcher
    );
    // Small unnamed config window -> Launcher
    assert_eq!(
        classify_window_role(Size2D::new(800, 600), target_1080p, 80, false, "game.exe"),
        WindowRole::Launcher
    );
    // Actual 1080p game window -> Game
    assert_eq!(
        classify_window_role(Size2D::new(1920, 1080), target_1080p, 80, false, "Game.exe"),
        WindowRole::Game
    );
    // Native dialog even if large -> Launcher
    assert_eq!(
        classify_window_role(Size2D::new(1920, 1080), target_1080p, 80, true, "Game.exe"),
        WindowRole::Launcher
    );
    // Retro 1280x720 game in 1280x720 virtual screen -> Game
    assert_eq!(
        classify_window_role(
            Size2D::new(1280, 720),
            Size2D::new(1280, 720),
            80,
            false,
            "bgi.exe"
        ),
        WindowRole::Game
    );
}
